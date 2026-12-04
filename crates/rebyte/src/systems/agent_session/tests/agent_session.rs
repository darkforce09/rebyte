//! Unit tests for agent-session tool parsing, read-only inspection tools, session state, and model resolution.

use super::super::session::{build_stateless_agent_prompt, persist_best};
use super::super::*;

use crate::engines::binary::orig_image::OrigImage;
use crate::engines::llm::model_reply as prompts;
use crate::systems::verify::unit_check as judge;

fn synthetic_pe(text_bytes: &[u8], rdata_bytes: &[u8]) -> OrigImage {
    // Minimal 64-bit PE with two sections: .text @ RVA 0x1000 (RX) and .rdata @ RVA 0x2000 (R).
    let mut pe = vec![0u8; 0x600];
    // DOS header -> e_lfanew = 0x80
    pe[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    // COFF header at 0x80: "PE\0\0", Machine=0x8664, NumberOfSections=2, SizeOfOptionalHeader=0x10
    pe[0x80..0x84].copy_from_slice(b"PE\0\0");
    pe[0x86..0x88].copy_from_slice(&2u16.to_le_bytes());
    pe[0x94..0x96].copy_from_slice(&0x10u16.to_le_bytes());
    let sec0 = 0x80 + 24 + 0x10;
    // .text: virtual_size=0x200, rva=0x1000, raw_size=0x200, raw=0x200, flags=0x60000020 (RX)
    pe[sec0 + 8..sec0 + 12].copy_from_slice(&0x200u32.to_le_bytes());
    pe[sec0 + 12..sec0 + 16].copy_from_slice(&0x1000u32.to_le_bytes());
    pe[sec0 + 16..sec0 + 20].copy_from_slice(&0x200u32.to_le_bytes());
    pe[sec0 + 20..sec0 + 24].copy_from_slice(&0x200u32.to_le_bytes());
    pe[sec0 + 36..sec0 + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes());
    // .rdata: virtual_size=0x200, rva=0x2000, raw_size=0x200, raw=0x400, flags=0x40000040 (R)
    let sec1 = sec0 + 40;
    pe[sec1 + 8..sec1 + 12].copy_from_slice(&0x200u32.to_le_bytes());
    pe[sec1 + 12..sec1 + 16].copy_from_slice(&0x2000u32.to_le_bytes());
    pe[sec1 + 16..sec1 + 20].copy_from_slice(&0x200u32.to_le_bytes());
    pe[sec1 + 20..sec1 + 24].copy_from_slice(&0x400u32.to_le_bytes());
    pe[sec1 + 36..sec1 + 40].copy_from_slice(&0x4000_0040u32.to_le_bytes());
    pe[0x200..0x200 + text_bytes.len()].copy_from_slice(text_bytes);
    pe[0x400..0x400 + rdata_bytes.len()].copy_from_slice(rdata_bytes);
    OrigImage::from_bytes(pe).unwrap()
}

#[test]
fn parse_tool_calls_extracts_explicit_and_attaches_cpp_blocks() {
    let reply = r#"Let me test a fast probe first.
```tool
{"tool": "check", "runs": 250}
```
```cpp
// HEADER
#pragma once
struct Foo { int x; };
```
```cpp
// UNIT
int Foo::FUN_140001000() { return x; }
```
"#;
    let calls = parse_tool_calls(reply);
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0],
        ToolCall::Check {
            runs: 250,
            header: Some(prompts::HeaderEdit::Full(
                "#pragma once\nstruct Foo { int x; };".to_string()
            )),
            code: Some("int Foo::FUN_140001000() { return x; }".to_string()),
        }
    );

    let patch_reply = r#"
```tool
{"tool": "check", "runs": 500}
```
```cpp
// HEADER_PATCH
<<<<<<< SEARCH
  int x;
=======
  float x;
>>>>>>> REPLACE
```
```cpp
// UNIT
float Foo::FUN_140001000() { return x; }
```
"#;
    let patch_calls = parse_tool_calls(patch_reply);
    assert_eq!(patch_calls.len(), 1);
    assert!(matches!(
        &patch_calls[0],
        ToolCall::Check {
            runs: 500,
            header: Some(prompts::HeaderEdit::Patch(p)),
            code: Some(c),
        } if p.contains("float x;") && c.contains("FUN_140001000")
    ));
}

#[test]
fn parse_tool_calls_promotes_bare_cpp_reply_to_full_check() {
    let reply = "```cpp\n// UNIT\nint FUN_140001000() { return 42; }\n```\n";
    let calls = parse_tool_calls(reply);
    assert_eq!(
        calls,
        vec![ToolCall::Check {
            runs: judge::RUNS,
            header: None,
            code: Some("int FUN_140001000() { return 42; }".to_string()),
        }]
    );
}

#[test]
fn parse_tool_calls_handles_multi_tool_turn_and_invalid_json() {
    let reply = r#"
```tool
{"tool": "disasm", "offset": 64, "bytes": 128}
```
```tool
{"tool": "data", "address": "0x140002000", "bytes": 32}
```
```tool
{"tool": "read_file", "path": "include/engine/engine.h", "start_line": 1, "end_line": 40}
```
```tool
{"tool": "diagnose_seed", "seed": 17}
```
```tool
{"tool": "finish_review"}
```
```tool
{bad json
```
"#;
    let calls = parse_tool_calls(reply);
    assert_eq!(calls.len(), 6);
    assert_eq!(
        calls[0],
        ToolCall::Disasm {
            address: None,
            offset: Some(64),
            bytes: 128
        }
    );
    assert_eq!(
        calls[1],
        ToolCall::Data {
            address: 0x140002000,
            bytes: 32
        }
    );
    assert_eq!(
        calls[2],
        ToolCall::ReadFile {
            path: "include/engine/engine.h".to_string(),
            start_line: 1,
            end_line: 40
        }
    );
    assert_eq!(calls[3], ToolCall::DiagnoseSeed { seed: 17 });
    assert_eq!(calls[4], ToolCall::FinishReview);
    assert!(matches!(calls[5], ToolCall::Invalid(_)));
}

#[test]
fn tool_read_file_enforces_include_and_src_sandbox() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("engine/include/uav")).unwrap();
    std::fs::create_dir_all(dir.path().join("engine/src/uav")).unwrap();
    std::fs::create_dir_all(dir.path().join(".workstation")).unwrap();
    std::fs::create_dir_all(dir.path().join(".rebyte/config")).unwrap();
    std::fs::write(
        dir.path().join("engine/include/uav/Test.h"),
        "#pragma once\nstruct Test {\n    int a;\n};\n",
    )
    .unwrap();
    std::fs::write(dir.path().join(".workstation/secret.txt"), "nope").unwrap();
    std::fs::write(dir.path().join(".rebyte/config/config.json"), "nope").unwrap();

    let ok = tool_read_file(dir.path(), "include/uav/Test.h", 1, 10);
    assert!(ok.contains("struct Test"));
    assert!(ok.contains("   2: struct Test {"));

    let ok_prefixed = tool_read_file(dir.path(), "engine/include/uav/Test.h", 1, 10);
    assert!(ok_prefixed.contains("struct Test"));

    let escaped = tool_read_file(dir.path(), "include/../.workstation/secret.txt", 1, 10);
    assert!(escaped.contains("rejected"));

    let forbidden = tool_read_file(dir.path(), ".workstation/secret.txt", 1, 10);
    assert!(forbidden.contains("rejected"));

    let escaped_rebyte = tool_read_file(dir.path(), "include/../.rebyte/config/config.json", 1, 10);
    assert!(escaped_rebyte.contains("rejected"));

    let forbidden_rebyte = tool_read_file(dir.path(), ".rebyte/config/config.json", 1, 10);
    assert!(forbidden_rebyte.contains("rejected"));

    let abs = tool_read_file(dir.path(), "/etc/passwd", 1, 10);
    assert!(abs.contains("relative"));
}

#[test]
fn tool_disasm_and_tool_data_inspect_pe_bytes() {
    // `mov eax, 42; ret`
    let code = [0xb8, 0x2a, 0x00, 0x00, 0x00, 0xc3];
    // Float 1.5f (0x3fc00000) followed by ASCII "hello\0"
    let mut rdata = Vec::new();
    rdata.extend_from_slice(&1.5f32.to_bits().to_le_bytes());
    rdata.extend_from_slice(b"hello\0");
    let img = synthetic_pe(&code, &rdata);

    let dis = tool_disasm(&img, 0x1_4000_1000, None, Some(0), 6);
    assert!(dis.contains("mov eax, 0x2a"), "got: {dis}");
    assert!(dis.contains("ret"), "got: {dis}");

    let data_f = tool_data(&img, 0x1_4000_2000, 16);
    assert!(data_f.contains("read-only"), "got: {data_f}");
    assert!(data_f.contains("f32=1.5"), "got: {data_f}");

    let data_s = tool_data(&img, 0x1_4000_2004, 8);
    assert!(data_s.contains("cstr: \"hello\""), "got: {data_s}");

    let oob = tool_data(&img, 0x1_5000_0000, 8);
    assert!(oob.contains("outside"));
}

#[test]
fn best_attempt_ranking_orders_progress_monotonically() {
    let no_build = BestAttempt::rank_of("no-build", 0, 0);
    let no_fn = BestAttempt::rank_of("no-function", 0, 0);
    let breaks = BestAttempt::rank_of("breaks-accepted", 5000, 100);
    let diff_low = BestAttempt::rank_of("differs", 12, 80);
    let diff_hi = BestAttempt::rank_of("differs", 200, 40);
    let diff_hi_same = BestAttempt::rank_of("differs", 200, 90);
    let not_cov = BestAttempt::rank_of("not-covered", 5000, 70);

    assert!(no_build < no_fn);
    assert!(no_fn < breaks);
    assert!(breaks < diff_low);
    assert!(diff_low < diff_hi);
    assert!(diff_hi < diff_hi_same);
    assert!(diff_hi_same < not_cov);
    let equiv = BestAttempt::rank_of("equivalent", 5000, 70);
    let ident = BestAttempt::rank_of("identical", 5000, 70);
    assert!(not_cov < equiv);
    assert!(equiv < ident);
}

#[test]
fn l3_edge_cases_empty_tool_fence_read_file_oob_and_stateless_dedup() {
    // Empty tool block must not swallow subsequent valid tool blocks.
    let reply = "```tool\n```\n```tool\n{\"tool\": \"finish_review\"}\n```\n";
    let calls = parse_tool_calls(reply);
    assert_eq!(calls.len(), 2);
    assert!(matches!(calls[0], ToolCall::Invalid(_)));
    assert_eq!(calls[1], ToolCall::FinishReview);

    // `tool_read_file` with start_line past EOF must not panic when end_line < start_line.
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("engine/include/uav")).unwrap();
    std::fs::write(
        dir.path().join("engine/include/uav/Short.h"),
        "line1\nline2\n",
    )
    .unwrap();
    let res = tool_read_file(dir.path(), "include/uav/Short.h", 10, 1);
    assert!(res.contains("lines 2-2 of 2"), "got: {res}");

    // `persist_best` removes stale `best.h` when a newer best has no header diff.
    let folder = dir.path().join("fn");
    let first = BestAttempt {
        rank: BestAttempt::rank_of("differs", 10, 20),
        verdict: "differs".to_string(),
        code: "int f() { return 1; }".to_string(),
        header: Some("struct S { int x; };".to_string()),
        runs: 10,
        same: 20,
        bytes: 32,
        check_num: 1,
    };
    persist_best(&folder, &first).unwrap();
    assert!(folder.join("l3/best.h").exists());
    let second = BestAttempt {
        rank: BestAttempt::rank_of("differs", 200, 20),
        header: None,
        check_num: 2,
        ..first
    };
    persist_best(&folder, &second).unwrap();
    assert!(!folder.join("l3/best.h").exists());

    // `build_stateless_agent_prompt` does not duplicate `latest_output` when it's at the tail of history.
    let history = vec![
        ("disasm".to_string(), "turn-1-output".to_string()),
        ("check".to_string(), "latest-check-output".to_string()),
    ];
    let prompt = build_stateless_agent_prompt("BASE", &history, None, "latest-check-output", 1, 10);
    assert_eq!(prompt.matches("latest-check-output").count(), 1, "{prompt}");
    assert!(prompt.contains("turn-1-output"), "{prompt}");
}

#[test]
fn parse_tool_calls_parses_give_up_with_and_without_reason() {
    let reply = r#"
```tool
{"tool": "give_up", "reason": "LTCG callee clobbers volatile r9 in emulator stub"}
```
```tool
{"tool": "give_up"}
```
"#;
    let calls = parse_tool_calls(reply);
    assert_eq!(
        calls,
        vec![
            ToolCall::GiveUp {
                reason: "LTCG callee clobbers volatile r9 in emulator stub".to_string(),
            },
            ToolCall::GiveUp {
                reason: "no reason provided".to_string(),
            },
        ]
    );
}

#[test]
fn parse_tool_calls_reads_c2_why_as_an_action() {
    let calls = parse_tool_calls("```tool\n{\"tool\": \"c2_why\"}\n```\n");
    assert_eq!(calls, vec![ToolCall::C2Why]);
    assert!(super::super::tools::read_only_key_from_call(0x1400_0100, &calls[0]).is_none());
    assert_eq!(super::super::tools::tool_call_label(&calls[0]), "c2_why");
}

#[test]
fn parse_tool_calls_parses_audit_parts_and_rejects_unknown_parts() {
    let reply = r#"
```tool
{"tool": "audit"}
```
```tool
{"tool": "audit", "part": "Constants"}
```
```tool
{"tool": "audit", "part": "kuna", "region": 3}
```
```tool
{"tool": "audit", "part": "everything"}
```
"#;
    let calls = parse_tool_calls(reply);
    assert_eq!(
        calls[..3],
        [
            ToolCall::Audit {
                part: "regions".to_string(),
                region: None,
            },
            ToolCall::Audit {
                part: "constants".to_string(),
                region: None,
            },
            ToolCall::Audit {
                part: "kuna".to_string(),
                region: Some(3),
            },
        ]
    );
    assert!(matches!(&calls[3], ToolCall::Invalid(msg) if msg.contains("everything")));
}
