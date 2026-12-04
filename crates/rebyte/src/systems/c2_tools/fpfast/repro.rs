//! The eight-case reproducer of the `/fp:fast` fold rule, and the listing of what each case
//! compiled to (the compares, negations and the constants they load).

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::Error;
use crate::engines::binary::disasm;
use crate::engines::binary::object_file::ObjectFile;

/// Case functions, in source order.
pub const REPRO_CASES: [&str; 8] = [
    "case1_single_use",
    "case2_two_cmp_users",
    "case3_extra_nonfold_user",
    "case4_cmp_nonconst_user",
    "case5_const_lhs",
    "case5b_single_const_lhs",
    "case5c_mixed_lhs_rhs",
    "case6_phi_user",
];

/// Reproducer source: each case negates a dot product and compares it against `200.0f`.
pub const REPRO_SOURCE: &str = r#"
// /fp:fast compare-negation fold: when does `-dot < 200.0f` become `dot > -200.0f`?
extern void sink_i(int);

struct Vec3 { float x, y, z; };

// One user of the negation: folds.
__declspec(noinline)
void case1_single_use(const Vec3& a, const Vec3& d) {
    float dist = -(a.x*d.x + a.y*d.y + a.z*d.z);
    if (dist < 200.0f) sink_i(1);
}

// Two compare users with the constant on the right: SimplifyMultiUserInstruction folds both.
__declspec(noinline)
void case2_two_cmp_users(const Vec3& a, const Vec3& d, int cond, int flaps) {
    float dist = -(a.x*d.x + a.y*d.y + a.z*d.z);
    if (cond || dist < 200.0f) {
        sink_i(1);
        if (dist < 200.0f && flaps) sink_i(2);
    }
}

// A second user that cannot be rewritten (a store): the negation stays.
__declspec(noinline)
void case3_extra_nonfold_user(const Vec3& a, const Vec3& d, int cond, float* out) {
    float dist = -(a.x*d.x + a.y*d.y + a.z*d.z);
    if (cond || dist < 200.0f) {
        sink_i(1);
        *out = dist;
    }
}

// A second compare against a non-constant: the negation stays.
__declspec(noinline)
void case4_cmp_nonconst_user(const Vec3& a, const Vec3& d, int cond, float lim) {
    float dist = -(a.x*d.x + a.y*d.y + a.z*d.z);
    if (cond || dist < 200.0f) {
        sink_i(1);
        if (dist < lim) sink_i(2);
    }
}

// Constant on the left in both compares: never matched (only the right operand is checked).
__declspec(noinline)
void case5_const_lhs(const Vec3& a, const Vec3& d, int cond, int flaps) {
    float dist = -(a.x*d.x + a.y*d.y + a.z*d.z);
    if (cond || 200.0f > dist) {
        sink_i(1);
        if (200.0f > dist && flaps) sink_i(2);
    }
}

// One user with the constant on the left: never matched.
__declspec(noinline)
void case5b_single_const_lhs(const Vec3& a, const Vec3& d) {
    float dist = -(a.x*d.x + a.y*d.y + a.z*d.z);
    if (200.0f > dist) sink_i(1);
}

// Left constant first, right constant second: the multi-user fold fails on the first user.
__declspec(noinline)
void case5c_mixed_lhs_rhs(const Vec3& a, const Vec3& d, int cond, int flaps) {
    float dist = -(a.x*d.x + a.y*d.y + a.z*d.z);
    if (cond || 200.0f > dist) {
        sink_i(1);
        if (dist < 200.0f && flaps) sink_i(2);
    }
}

// The negation reaches the compares through a phi: not matched.
__declspec(noinline)
void case6_phi_user(const Vec3& a, const Vec3& d, int cond, int flaps, int flag) {
    float dot = a.x*d.x + a.y*d.y + a.z*d.z;
    float dist = flag ? -dot : 0.0f;
    if (cond || dist < 200.0f) {
        sink_i(1);
        if (dist < 200.0f && flaps) sink_i(2);
    }
}
"#;

const SHOWN: [&str; 6] = ["xorps", "comiss", "jb", "jbe", "ja", "jae"];

/// For each case, the compares, negations, unsigned branches and constant loads it compiled to,
/// with the constant symbol of each RIP-relative operand.
pub fn emitted_code(obj: &[u8]) -> Result<String, Error> {
    let coff = ObjectFile::from_bytes(obj)?;
    let mut out = String::from("\n=== Emitted x64 code for the reproducer cases ===\n");
    for case in REPRO_CASES {
        let Some((symbol, section)) = coff.all_functions().into_iter().find(|(s, _)| {
            coff.symbols[*s]
                .as_ref()
                .is_some_and(|sym| sym.name.contains(case))
        }) else {
            continue;
        };
        let start = coff.symbols[symbol].as_ref().map_or(0, |s| s.value);
        let relocs: HashMap<u32, String> = coff.sections[section]
            .relocs
            .iter()
            .map(|r| {
                let name = coff
                    .symbols
                    .get(r.symbol as usize)
                    .and_then(Option::as_ref)
                    .map_or_else(String::new, |s| s.name.clone());
                (r.offset, name)
            })
            .collect();
        let code = coff.code_of_any(symbol, section);
        let _ = writeln!(out, "\n--- {case} ---");
        disasm::with_engine(|engine| {
            for insn in engine.disasm_all(&code, 0)?.iter() {
                let offset = insn.address() as u32;
                let constant = (offset..offset + insn.len() as u32)
                    .find_map(|at| relocs.get(&(start + at)))
                    .filter(|name| name.starts_with("__real@") || name.starts_with("__xmm@"));
                let mnemonic = insn.mnemonic().unwrap_or("");
                if SHOWN.contains(&mnemonic) || constant.is_some() {
                    let _ = writeln!(
                        out,
                        "  {offset:x}: {mnemonic} {}{}",
                        insn.op_str().unwrap_or(""),
                        constant.map_or_else(String::new, |c| format!("    ; {c}"))
                    );
                }
            }
            Ok::<(), Error>(())
        })?;
    }
    Ok(out)
}

/// Writes the reproducer under `.rebyte/tmp/c2trace/` and returns it as a trace target
/// (`/O2 /GS- /fp:fast`, every `case…` function).
pub fn repro_target(
    root: &std::path::Path,
) -> Result<crate::systems::c2_tools::target::TraceTarget, Error> {
    let dir = rebyte_core::workspace::tmp_for(root).join("c2trace");
    std::fs::create_dir_all(&dir).map_err(|source| Error::Io {
        op: "creating",
        path: dir.clone(),
        source,
    })?;
    let source = dir.join("fpfast_repro.cpp");
    std::fs::write(&source, REPRO_SOURCE).map_err(|source_error| Error::Io {
        op: "writing",
        path: source.clone(),
        source: source_error,
    })?;
    Ok(crate::systems::c2_tools::target::TraceTarget {
        label: "fp:fast reproducer (8 cases)".to_string(),
        address: None,
        unit: None,
        symbol: None,
        game_bytes: None,
        functions: vec!["case".to_string()],
        input: crate::engines::c2trace::run::CompileInput {
            source,
            includes: Vec::new(),
            flags: "/O2 /GS- /fp:fast".to_string(),
        },
        checkout: root.to_path_buf(),
    })
}
