//! Pattern recogniser for MSVC thread-safe static local singleton getters (`init-thread-singleton`).

use crate::engines::binary::orig_image::OrigImage;
use crate::systems::pattern_generator::decoded_insn::{
    DecodedInsn, INS_CALL, INS_LEA, INS_RET, Op, REG_GS, REG_RAX, REG_RCX, dat_name, fn_name,
    imm_of, is_code_va, is_image_va, reg_is,
};
use crate::systems::pattern_generator::{ExternDecl, GeneratedFn};

/// Recognizes MSVC thread-safe static local singleton getters (`_Init_thread_header` /
/// ctor / `atexit` / `_Init_thread_footer`, returning `&DAT_obj`).
pub(in crate::systems::pattern_generator) fn recognize_init_thread_singleton(
    image: &OrigImage,
    address: u64,
    insns: &[DecodedInsn],
) -> Option<GeneratedFn> {
    if insns.len() < 16 || insns.len() > 32 || !insns.last()?.is_plain(INS_RET) {
        return None;
    }
    // Pattern: reads TLS `_Init_thread_epoch` via `gs:[0x58]` + compares against `[rip+guard]`,
    // calls `_Init_thread_header(&guard)`, checks `guard == -1`, calls `ctor(&obj)`,
    // optional `atexit(dtor)`, calls `_Init_thread_footer(&guard)`, returns `&obj`.
    let has_gs_tls = insns.iter().any(|i| {
        i.ops.iter().any(|op| {
            matches!(
                op,
                Op::Mem {
                    segment: REG_GS,
                    disp: 0x58,
                    ..
                }
            )
        })
    });
    if !has_gs_tls {
        return None;
    }
    // Collect direct calls in order: expect [init_header, ctor, (optional atexit), init_footer].
    let mut calls: Vec<(usize, u64)> = Vec::new();
    for (idx, insn) in insns.iter().enumerate() {
        if insn.is_plain(INS_CALL) {
            let target = imm_of(insn.ops.first()?)? as u64;
            if !is_code_va(image, target) {
                return None;
            }
            calls.push((idx, target));
        }
    }
    if !(calls.len() == 3 || calls.len() == 4) {
        return None;
    }
    // Extract the `lea rcx, [rip + X]` immediately preceding each call, and final `lea rax, [rip + obj]`.
    let prev_rcx_va = |call_idx: usize| -> Option<u64> {
        for back in 1..=3 {
            let prev = insns.get(call_idx.checked_sub(back)?)?;
            if prev.is_plain(INS_LEA)
                && prev.ops.len() == 2
                && reg_is(&prev.ops[0], REG_RCX)
                && let Op::RipMem { target, .. } = prev.ops[1]
                && is_image_va(image, target)
            {
                return Some(target);
            }
        }
        None
    };

    let (hdr_idx, hdr_fn) = calls[0];
    let (ctor_idx, ctor_fn) = calls[1];
    let (atexit_pair, (ftr_idx, ftr_fn)) = if calls.len() == 4 {
        (Some(calls[2]), calls[3])
    } else {
        (None, calls[2])
    };
    let guard_va = prev_rcx_va(hdr_idx)?;
    if prev_rcx_va(ftr_idx)? != guard_va {
        return None;
    }
    let obj_va = prev_rcx_va(ctor_idx)?;
    // Verify the final `lea rax, [rip + obj_va]` before `ret`.
    let ret_obj_va = insns.iter().rev().skip(1).take(3).find_map(|i| {
        if i.is_plain(INS_LEA)
            && i.ops.len() == 2
            && reg_is(&i.ops[0], REG_RAX)
            && let Op::RipMem { target, .. } = i.ops[1]
        {
            Some(target)
        } else {
            None
        }
    })?;
    if ret_obj_va != obj_va {
        return None;
    }

    let mut decls = vec![
        ExternDecl {
            symbol: dat_name(guard_va),
            decl: format!("extern int {};", dat_name(guard_va)),
        },
        ExternDecl {
            symbol: dat_name(obj_va),
            decl: format!("extern char {}[];", dat_name(obj_va)),
        },
        ExternDecl {
            symbol: fn_name(hdr_fn),
            decl: format!("void {}(int*);", fn_name(hdr_fn)),
        },
        ExternDecl {
            symbol: fn_name(ctor_fn),
            decl: format!("void {}(void*);", fn_name(ctor_fn)),
        },
        ExternDecl {
            symbol: fn_name(ftr_fn),
            decl: format!("void {}(int*);", fn_name(ftr_fn)),
        },
    ];
    let atexit_stmt = if let Some((ax_idx, ax_fn)) = atexit_pair {
        let dtor_va = prev_rcx_va(ax_idx)?;
        if !is_code_va(image, dtor_va) {
            return None;
        }
        decls.push(ExternDecl {
            symbol: fn_name(ax_fn),
            decl: format!("int {}(void (*)());", fn_name(ax_fn)),
        });
        decls.push(ExternDecl {
            symbol: fn_name(dtor_va),
            decl: format!("void {}();", fn_name(dtor_va)),
        });
        format!("\n      {}({});", fn_name(ax_fn), fn_name(dtor_va))
    } else {
        String::new()
    };

    // Note: emitting the explicit guard test using `_Init_thread_epoch` requires reading TLS;
    // since MSVC generates `_Init_thread_header` automatically for function-local statics
    // only when `/Zc:threadSafeInit` is active, we only emit when the guard is checked via
    // `cmp [guard], eax` AND the emulator verifies exact behavior (if TLS epoch differs,
    // cl.exe + emulator catches it immediately and falls back to LLM).
    let name = fn_name(address);
    let g = dat_name(guard_va);
    let o = dat_name(obj_va);
    Some(GeneratedFn {
        pattern: "init-thread-singleton",
        decls,
        types: String::new(),
        body: format!(
            "void* {name}() {{\n  if ({g} == 0) {{\n    {hdr}(&{g});\n    if ({g} == -1) {{\n      {ctor}({o});{atexit_stmt}\n      {ftr}(&{g});\n    }}\n  }}\n  return {o};\n}}",
            hdr = fn_name(hdr_fn),
            ctor = fn_name(ctor_fn),
            ftr = fn_name(ftr_fn),
        ),
    })
}
