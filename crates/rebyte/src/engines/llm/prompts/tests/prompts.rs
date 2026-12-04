//! Unit tests for prompt placeholder rendering, static-first layout, and system-cache splitting.

use super::super::*;

#[test]
fn render_replaces_every_placeholder() {
    let page = render(
        HEADER_PAGE,
        &[
            ("cls", "C"),
            ("ident", "C"),
            ("engine", "E"),
            ("layout", "L"),
            ("fields", "F"),
            ("functions", "N"),
            ("constructors", "K"),
            ("callees", "X"),
        ],
    );
    for placeholder in [
        "cls",
        "ident",
        "engine",
        "layout",
        "fields",
        "functions",
        "constructors",
        "callees",
    ] {
        assert!(
            !page.contains(&format!("{{{placeholder}}}")),
            "placeholder {{{placeholder}}} survived rendering"
        );
    }
    let page = render(
        PAGE,
        &[
            ("address", "A"),
            ("hexaddr", "H"),
            ("size", "S"),
            ("belongs", "B"),
            ("flags", "F"),
            ("engine", "E"),
            ("header_name", "N"),
            ("header", "R"),
            ("source_name", "O"),
            ("source", "U"),
            ("layout", "L"),
            ("pseudo", "P"),
            ("listing", "I"),
            ("data", "D"),
            ("callees", "X"),
        ],
    );
    assert!(!page.contains('{'), "a placeholder survived rendering");
}

#[test]
fn templates_put_static_prefix_before_per_target_placeholders() {
    let engine_at = PAGE.find("{engine}").unwrap();
    let header_at = PAGE.find("{header}").unwrap();
    let source_at = PAGE.find("{source}").unwrap();
    let addr_at = PAGE.find("{address}").unwrap();
    let pseudo_at = PAGE.find("{pseudo}").unwrap();
    assert!(engine_at < header_at && header_at < source_at && source_at < addr_at);
    assert!(addr_at < pseudo_at);

    let hdr_engine_at = HEADER_PAGE.find("{engine}").unwrap();
    let hdr_cls_at = HEADER_PAGE.find("{cls}").unwrap();
    assert!(hdr_engine_at < hdr_cls_at);

    let agent_engine_at = AGENT_PAGE.find("{engine}").unwrap();
    let agent_header_at = AGENT_PAGE.find("{header}").unwrap();
    let agent_source_at = AGENT_PAGE.find("{source}").unwrap();
    let agent_addr_at = AGENT_PAGE.find("{address}").unwrap();
    let agent_pseudo_at = AGENT_PAGE.find("{pseudo}").unwrap();
    assert!(
        agent_engine_at < agent_header_at
            && agent_header_at < agent_source_at
            && agent_source_at < agent_addr_at
            && agent_addr_at < agent_pseudo_at
    );
}

#[test]
fn split_for_system_cache_splits_page_header_page_and_agent_page() {
    let page = render(
        PAGE,
        &[
            ("address", "0x140001000"),
            ("hexaddr", "140001000"),
            ("size", "64"),
            ("belongs", "a function of `Foo`"),
            ("flags", "/O2 /GS- /fp:fast"),
            ("engine", "struct EngineBase {};"),
            ("header_name", "a/Foo.h"),
            ("header", "#pragma once"),
            ("source_name", "src/a/Foo.cpp"),
            ("source", ""),
            ("layout", ""),
            ("pseudo", ""),
            ("listing", ""),
            ("data", ""),
            ("callees", ""),
        ],
    );
    let (sys, body) = split_for_system_cache(&page, false, SYSTEM).expect("PAGE splits");
    assert!(sys.starts_with(SYSTEM));
    assert!(sys.contains("# Rules"));
    assert!(sys.contains("struct EngineBase {};"));
    assert!(!sys.contains("0x140001000"));
    assert!(body.starts_with("# Class context\n"));
    assert!(body.contains("0x140001000"));

    let hdr_page = render(
        HEADER_PAGE,
        &[
            ("cls", "Foo"),
            ("ident", "Foo"),
            ("engine", "struct EngineBase {};"),
            ("layout", ""),
            ("fields", ""),
            ("functions", ""),
            ("constructors", ""),
            ("callees", ""),
        ],
    );
    let (hsys, hbody) =
        split_for_system_cache(&hdr_page, false, SYSTEM).expect("HEADER_PAGE splits");
    assert!(hsys.contains("struct EngineBase {};"));
    assert!(!hsys.contains("identifier `Foo`"));
    assert!(hbody.starts_with("# Task\n"));

    let agent = render(
        AGENT_PAGE,
        &[
            ("budget", "60"),
            ("flags", "/O2"),
            ("engine", "struct EngineBase {};"),
            ("belongs", "Foo"),
            ("header_name", "a/Foo.h"),
            ("header", ""),
            ("layout", ""),
            ("source_name", "src/a/Foo.cpp"),
            ("source", ""),
            ("address", "0x140001000"),
            ("size", "64"),
            ("hexaddr", "140001000"),
            ("prior", ""),
            ("pseudo", ""),
            ("listing", ""),
            ("data", ""),
            ("callees", ""),
        ],
    );
    let (asys, abody) =
        split_for_system_cache(&agent, true, AGENT_SYSTEM).expect("AGENT_PAGE splits");
    assert!(asys.starts_with(AGENT_SYSTEM));
    assert!(asys.contains("struct EngineBase {};"));
    assert!(!asys.contains("0x140001000"));
    assert!(abody.starts_with("# Class & Unit Context\n"));
}

#[test]
fn render_is_single_pass_and_preserves_json_braces() {
    let template = "SRC={source}\nJSON={\"tool\": \"check\", \"runs\": 5000}\nDATA={data}\nNEST={{data}}\nUTF8=café {source}";
    let rendered = render(
        template,
        &[
            ("source", "const char* s = \"{data} and {source}\";"),
            ("data", "ACTUAL_DATA"),
        ],
    );
    assert_eq!(
        rendered,
        "SRC=const char* s = \"{data} and {source}\";\n\
         JSON={\"tool\": \"check\", \"runs\": 5000}\n\
         DATA=ACTUAL_DATA\n\
         NEST={ACTUAL_DATA}\n\
         UTF8=café const char* s = \"{data} and {source}\";"
    );

    let agent = render(
        AGENT_PAGE,
        &[
            ("budget", "60"),
            ("flags", "/O2"),
            ("engine", "struct EngineBase {};"),
            ("belongs", "Foo"),
            ("header_name", "a/Foo.h"),
            ("header", "// literal {data} and {source}"),
            ("layout", ""),
            ("source_name", "src/a/Foo.cpp"),
            ("source", "const char* fmt = \"{data}\";"),
            ("address", "0x140001000"),
            ("size", "64"),
            ("hexaddr", "140001000"),
            ("prior", ""),
            ("pseudo", ""),
            ("listing", ""),
            ("data", "SECRET_RODATA"),
            ("callees", ""),
        ],
    );
    assert!(agent.contains("// literal {data} and {source}"));
    assert!(agent.contains("const char* fmt = \"{data}\";"));
    assert!(agent.contains("{\"tool\": \"check\", \"runs\": 5000}"));
    assert!(agent.contains("SECRET_RODATA"));
}
