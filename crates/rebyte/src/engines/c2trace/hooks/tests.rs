use super::*;

const BASE: u64 = 0x1_8000_0000;

fn spec(text: &str) -> Spec {
    Spec::parse(text, Radix::Engine).unwrap()
}

#[test]
fn engine_radix_reads_bare_offsets_as_decimal_and_renders_hex() {
    let parsed = spec("rcx>8>8>24$");
    assert_eq!(parsed.render().unwrap(), "rcx>0x8>0x8>0x18$");
    assert_eq!(spec("rcx>4:224:i").render().unwrap(), "rcx>4:0xe0:i");
    assert_eq!(
        spec("rcx>200>4:4~831d40$").render().unwrap(),
        "rcx>0xc8>4:0x4~831d40$"
    );
}

#[test]
fn strict_radix_rejects_multi_digit_bare_numbers() {
    assert!(Spec::parse("rcx>24", Radix::Strict).is_err());
    assert!(Spec::parse("rcx>0x18", Radix::Strict).is_ok());
    assert!(Spec::parse("rcx>8", Radix::Strict).is_ok());
}

#[test]
fn every_base_and_format_round_trips() {
    for text in [
        "rax",
        "r15>0x10:u",
        "xmm7:f",
        "xmm0:F",
        "s3>0x8",
        "a0>0x8>0x8>0x18$",
        "as2",
        "g831d40",
        "tfb20>0>0>0x18",
        "rbx>2:0x58",
        "rbx>1:0x61",
        "rcx+-0x10>0",
        "rcx~4:8d34b0",
        "rcx>0x28#4:8",
        "rcx>0x28#16",
        "rcx>0*80:0:q0:q0x58",
        "a0>0x10*16:0:q0x38:0x50:0x54",
        "rdx*4:0x18:b0x61",
    ] {
        let parsed = Spec::parse(text, Radix::Strict).unwrap();
        assert_eq!(parsed.render().unwrap(), text, "round trip of {text}");
        assert_eq!(
            Spec::parse(&parsed.render().unwrap(), Radix::Strict).unwrap(),
            parsed
        );
    }
}

#[test]
fn register_names_need_a_separator() {
    assert_eq!(spec("r10").base, Base::Gpr(10));
    assert_eq!(spec("r8>0").base, Base::Gpr(8));
    assert!(Spec::parse("r1", Radix::Engine).is_err());
    assert!(Spec::parse("xmm16", Radix::Engine).is_err());
}

#[test]
fn list_defaults_to_one_qword_field_at_eight() {
    let parsed = spec("rcx*5");
    assert_eq!(
        parsed.format,
        Format::List {
            count: 5,
            next: 0,
            fields: vec![ListField {
                width: Width::B8,
                offset: 8
            }]
        }
    );
}

#[test]
fn overlong_specs_are_refused() {
    let long = format!("rcx{}", ">0x7fffffff".repeat(16));
    let parsed = Spec::parse(&long, Radix::Strict).unwrap();
    assert!(parsed.render().is_err());
}

#[test]
fn hook_request_parses_site_offset_and_specs() {
    let request = HookRequest::parse("2a158+0x80=rdi,r14>4:8~8d34b0$", Radix::Engine).unwrap();
    assert_eq!(request.site, "2a158");
    assert_eq!(request.offset, 0x80);
    assert_eq!(request.entry.len(), 2);
    assert!(request.exit.is_empty());

    let exit = HookRequest::parse("22bf8=rcx/xa0,rax:i", Radix::Engine).unwrap();
    assert_eq!(exit.offset, 0);
    assert_eq!(exit.exit.len(), 2);

    assert!(HookRequest::parse("2a158+0x80=rdi/xrax", Radix::Engine).is_err());
    assert!(HookRequest::parse("2a158+80=rdi", Radix::Engine).is_err());
}

fn function(bytes: &[u8]) -> FunctionCode<'_> {
    FunctionCode {
        image_base: BASE,
        start_rva: 0x1000,
        bytes,
    }
}

#[test]
fn steal_copies_plain_instructions_until_five_bytes() {
    // push rbx; sub rsp, 0x20; mov rbx, rcx; ret
    let code = [0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0xd9, 0xc3];
    let plan = plan_steal(function(&code), 0x1000).unwrap();
    assert_eq!(plan.steal, 6);
    assert_eq!(plan.instructions.len(), 2);
    assert!(
        plan.instructions
            .iter()
            .all(|i| i.relocation == Relocation::Copy)
    );
}

#[test]
fn steal_relocates_rip_relative_operands() {
    // mov rax, [rip+0x10]; ret
    let code = [0x48, 0x8b, 0x05, 0x10, 0x00, 0x00, 0x00, 0xc3];
    let plan = plan_steal(function(&code), 0x1000).unwrap();
    assert_eq!(
        plan.instructions[0].relocation,
        Relocation::RipRelative {
            displacement_offset: 3,
            target_rva: 0x1000 + 7 + 0x10
        }
    );
    assert_eq!(plan.instructions[0].descriptor(), "i 7 4 0 3 1017");
}

#[test]
fn steal_relocates_branches_and_calls() {
    // je +0x20; call +0x100; ret ... padding
    let mut code = vec![0x74, 0x20, 0xe8, 0x00, 0x01, 0x00, 0x00, 0xc3];
    code.resize(0x40, 0xcc);
    let plan = plan_steal(function(&code), 0x1000).unwrap();
    assert_eq!(
        plan.instructions[0].relocation,
        Relocation::Jcc {
            condition: 4,
            target_rva: 0x1022
        }
    );
    assert_eq!(
        plan.instructions[1].relocation,
        Relocation::Call {
            target_rva: 0x1007 + 0x100
        }
    );
}

#[test]
fn steal_refuses_unsafe_sites() {
    // ret at the hook site
    assert!(plan_steal(function(&[0xc3, 0x90, 0x90, 0x90, 0x90, 0x90]), 0x1000).is_err());
    // indirect jmp rax
    assert!(plan_steal(function(&[0xff, 0xe0, 0x90, 0x90, 0x90, 0x90]), 0x1000).is_err());
    // not an instruction boundary (inside the 4-byte sub)
    let code = [0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0xd9, 0x90, 0x90, 0xc3];
    assert!(plan_steal(function(&code), 0x1001).is_err());
    // detour runs past the function end
    assert!(plan_steal(function(&[0x90, 0x90, 0x90]), 0x1000).is_err());
}

#[test]
fn steal_refuses_branches_into_displaced_bytes() {
    // 0: mov rbx, rcx (3) ; 3: mov rax, rdx (3) ; 6: jmp 3 (short, back into stolen range)
    let code = [0x48, 0x8b, 0xd9, 0x48, 0x8b, 0xc2, 0xeb, 0xfb, 0xc3];
    let error = plan_steal(function(&code), 0x1000).unwrap_err();
    assert!(
        error.contains("branches into the displaced bytes"),
        "{error}"
    );
}

#[test]
fn config_renders_proxy_grammar() {
    let code = [0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0xc3];
    let steal = plan_steal(function(&code), 0x1000).unwrap();
    let config = TraceConfig {
        tls_index_rva: 0x96d1c8,
        current_function: Some(spec("tfb20>0>0>24")),
        functions: vec!["FUN_1406aa1a0".to_string()],
        max_events: None,
        flush_each: false,
        hooks: vec![PlannedHook {
            label: "?NColor@@YAXPEAUtagFUNC@@@Z".to_string(),
            steal,
            log_exit: true,
            entry: vec![spec("rcx")],
            exit: vec![spec("rax:i")],
        }],
    };
    let text = config.render().unwrap();
    assert_eq!(
        text,
        "set tlsidx 96d1c8\ncurfunc tfb20>0>0>0x18\nfunc FUN_1406aa1a0\n\
         # ?NColor@@YAXPEAUtagFUNC@@@Z\nhook 0 1000 6 1\ni 2 0 0 0 0\ni 4 0 0 0 0\n\
         e rcx\nx rax:i\n"
    );
}

#[test]
fn config_refuses_filters_with_spaces() {
    let config = TraceConfig {
        tls_index_rva: 1,
        current_function: Some(spec("rcx")),
        functions: vec!["two words".to_string()],
        max_events: None,
        flush_each: false,
        hooks: Vec::new(),
    };
    assert!(config.render().is_err());
}
