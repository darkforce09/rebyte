; Native x64 5-export tail-jump forwarders + full-state entry/exit hook stubs.
; Preserves all 16 GPRs, all 16 XMM registers (xmm0..xmm15), and RFLAGS.
; Calls C handlers with exact Win64 16-byte stack alignment + 32-byte shadow space.

EXTERN __imp_DllGetObjHandler:QWORD
EXTERN __imp_AbortCompilerPass:QWORD
EXTERN __imp_CloseTypeServerPDB:QWORD
EXTERN __imp_InvokeCompilerPass:QWORD
EXTERN __imp_InvokeCompilerPassW:QWORD

EXTERN on_entry_c:PROC
EXTERN on_exit_c:PROC

PUBLIC common_entry_stub
PUBLIC common_exit_stub

REGS_SIZE EQU 190h

.code

; --- Transparent 5-export forwarders to c2_real.dll ---

proxy_DllGetObjHandler PROC
    jmp qword ptr [__imp_DllGetObjHandler]
proxy_DllGetObjHandler ENDP

proxy_AbortCompilerPass PROC
    jmp qword ptr [__imp_AbortCompilerPass]
proxy_AbortCompilerPass ENDP

proxy_CloseTypeServerPDB PROC
    jmp qword ptr [__imp_CloseTypeServerPDB]
proxy_CloseTypeServerPDB ENDP

proxy_InvokeCompilerPass PROC
    jmp qword ptr [__imp_InvokeCompilerPass]
proxy_InvokeCompilerPass ENDP

proxy_InvokeCompilerPassW PROC
    jmp qword ptr [__imp_InvokeCompilerPassW]
proxy_InvokeCompilerPassW ENDP

; --- Common entry stub ---
; Arrived via per-hook trampoline:
;   push imm32 (hook_idx)
;   call pool_entry_relay -> jmp [common_entry_stub]
; Stack on entry:
;   [rsp + 0]  = trampoline tail address (relocated displaced instructions)
;   [rsp + 8]  = hook_idx
;   rsp + 16   = original RSP at hooked instruction

common_entry_stub PROC
    pushfq                          ; [rsp+0]=rflags, [rsp+8]=tail, [rsp+16]=hook_idx, rsp+24=orig_rsp
    lea rsp, [rsp - REGS_SIZE]

    mov [rsp + 000h], rax
    mov [rsp + 008h], rcx
    mov [rsp + 010h], rdx
    mov [rsp + 018h], rbx
    lea rax, [rsp + REGS_SIZE + 24] ; original RSP
    mov [rsp + 020h], rax
    mov [rsp + 028h], rbp
    mov [rsp + 030h], rsi
    mov [rsp + 038h], rdi
    mov [rsp + 040h], r8
    mov [rsp + 048h], r9
    mov [rsp + 050h], r10
    mov [rsp + 058h], r11
    mov [rsp + 060h], r12
    mov [rsp + 068h], r13
    mov [rsp + 070h], r14
    mov [rsp + 078h], r15
    mov rax, [rsp + REGS_SIZE]      ; saved rflags
    mov [rsp + 080h], rax
    mov rax, [rsp + REGS_SIZE + 16] ; hook_idx
    mov [rsp + 088h], rax

    movdqu xmmword ptr [rsp + 090h], xmm0
    movdqu xmmword ptr [rsp + 0A0h], xmm1
    movdqu xmmword ptr [rsp + 0B0h], xmm2
    movdqu xmmword ptr [rsp + 0C0h], xmm3
    movdqu xmmword ptr [rsp + 0D0h], xmm4
    movdqu xmmword ptr [rsp + 0E0h], xmm5
    movdqu xmmword ptr [rsp + 0F0h], xmm6
    movdqu xmmword ptr [rsp + 100h], xmm7
    movdqu xmmword ptr [rsp + 110h], xmm8
    movdqu xmmword ptr [rsp + 120h], xmm9
    movdqu xmmword ptr [rsp + 130h], xmm10
    movdqu xmmword ptr [rsp + 140h], xmm11
    movdqu xmmword ptr [rsp + 150h], xmm12
    movdqu xmmword ptr [rsp + 160h], xmm13
    movdqu xmmword ptr [rsp + 170h], xmm14
    movdqu xmmword ptr [rsp + 180h], xmm15

    mov rbx, rsp                    ; rbx = &Regs64 (preserved across call)
    and rsp, -16                    ; 16-byte align before call
    sub rsp, 32                     ; Win64 shadow space
    mov rcx, rbx
    call on_entry_c
    mov rsp, rbx

    movdqu xmm0,  xmmword ptr [rsp + 090h]
    movdqu xmm1,  xmmword ptr [rsp + 0A0h]
    movdqu xmm2,  xmmword ptr [rsp + 0B0h]
    movdqu xmm3,  xmmword ptr [rsp + 0C0h]
    movdqu xmm4,  xmmword ptr [rsp + 0D0h]
    movdqu xmm5,  xmmword ptr [rsp + 0E0h]
    movdqu xmm6,  xmmword ptr [rsp + 0F0h]
    movdqu xmm7,  xmmword ptr [rsp + 100h]
    movdqu xmm8,  xmmword ptr [rsp + 110h]
    movdqu xmm9,  xmmword ptr [rsp + 120h]
    movdqu xmm10, xmmword ptr [rsp + 130h]
    movdqu xmm11, xmmword ptr [rsp + 140h]
    movdqu xmm12, xmmword ptr [rsp + 150h]
    movdqu xmm13, xmmword ptr [rsp + 160h]
    movdqu xmm14, xmmword ptr [rsp + 170h]
    movdqu xmm15, xmmword ptr [rsp + 180h]

    mov rax, [rsp + 080h]
    mov [rsp + REGS_SIZE], rax      ; rflags slot

    mov r15, [rsp + 078h]
    mov r14, [rsp + 070h]
    mov r13, [rsp + 068h]
    mov r12, [rsp + 060h]
    mov r11, [rsp + 058h]
    mov r10, [rsp + 050h]
    mov r9,  [rsp + 048h]
    mov r8,  [rsp + 040h]
    mov rdi, [rsp + 038h]
    mov rsi, [rsp + 030h]
    mov rbp, [rsp + 028h]
    mov rbx, [rsp + 018h]
    mov rdx, [rsp + 010h]
    mov rcx, [rsp + 008h]
    mov rax, [rsp + 000h]

    lea rsp, [rsp + REGS_SIZE]      ; [rsp+0]=rflags, [rsp+8]=tail, [rsp+16]=hook_idx
    popfq                           ; restores rflags; [rsp+0]=tail, [rsp+8]=hook_idx
    ret 8                           ; RIP <- tail, RSP <- orig_rsp; flags untouched!
common_entry_stub ENDP

; --- Common exit stub ---
; Arrived via per-slot exit stub:
;   push imm32 (slot_idx)
;   jmp pool_exit_relay -> jmp [common_exit_stub]
; Stack on entry:
;   [rsp + 0] = slot_idx (overwritten by on_exit_c with saved real return address)
;   rsp + 8   = caller's post-call RSP

common_exit_stub PROC
    pushfq                          ; [rsp+0]=rflags, [rsp+8]=slot_idx, rsp+16=post_call_rsp
    lea rsp, [rsp - REGS_SIZE]

    mov [rsp + 000h], rax
    mov [rsp + 008h], rcx
    mov [rsp + 010h], rdx
    mov [rsp + 018h], rbx
    lea rax, [rsp + REGS_SIZE + 16] ; post-call RSP
    mov [rsp + 020h], rax
    mov [rsp + 028h], rbp
    mov [rsp + 030h], rsi
    mov [rsp + 038h], rdi
    mov [rsp + 040h], r8
    mov [rsp + 048h], r9
    mov [rsp + 050h], r10
    mov [rsp + 058h], r11
    mov [rsp + 060h], r12
    mov [rsp + 068h], r13
    mov [rsp + 070h], r14
    mov [rsp + 078h], r15
    mov rax, [rsp + REGS_SIZE]      ; saved rflags
    mov [rsp + 080h], rax
    mov rax, [rsp + REGS_SIZE + 8]  ; slot_idx
    mov [rsp + 088h], rax

    movdqu xmmword ptr [rsp + 090h], xmm0
    movdqu xmmword ptr [rsp + 0A0h], xmm1
    movdqu xmmword ptr [rsp + 0B0h], xmm2
    movdqu xmmword ptr [rsp + 0C0h], xmm3
    movdqu xmmword ptr [rsp + 0D0h], xmm4
    movdqu xmmword ptr [rsp + 0E0h], xmm5
    movdqu xmmword ptr [rsp + 0F0h], xmm6
    movdqu xmmword ptr [rsp + 100h], xmm7
    movdqu xmmword ptr [rsp + 110h], xmm8
    movdqu xmmword ptr [rsp + 120h], xmm9
    movdqu xmmword ptr [rsp + 130h], xmm10
    movdqu xmmword ptr [rsp + 140h], xmm11
    movdqu xmmword ptr [rsp + 150h], xmm12
    movdqu xmmword ptr [rsp + 160h], xmm13
    movdqu xmmword ptr [rsp + 170h], xmm14
    movdqu xmmword ptr [rsp + 180h], xmm15

    mov rbx, rsp
    and rsp, -16
    sub rsp, 32
    mov rcx, rbx                    ; arg1 = Regs64 *r
    lea rdx, [rbx + REGS_SIZE + 8]  ; arg2 = UINT64 *slot_ptr
    call on_exit_c
    mov rsp, rbx

    movdqu xmm0,  xmmword ptr [rsp + 090h]
    movdqu xmm1,  xmmword ptr [rsp + 0A0h]
    movdqu xmm2,  xmmword ptr [rsp + 0B0h]
    movdqu xmm3,  xmmword ptr [rsp + 0C0h]
    movdqu xmm4,  xmmword ptr [rsp + 0D0h]
    movdqu xmm5,  xmmword ptr [rsp + 0E0h]
    movdqu xmm6,  xmmword ptr [rsp + 0F0h]
    movdqu xmm7,  xmmword ptr [rsp + 100h]
    movdqu xmm8,  xmmword ptr [rsp + 110h]
    movdqu xmm9,  xmmword ptr [rsp + 120h]
    movdqu xmm10, xmmword ptr [rsp + 130h]
    movdqu xmm11, xmmword ptr [rsp + 140h]
    movdqu xmm12, xmmword ptr [rsp + 150h]
    movdqu xmm13, xmmword ptr [rsp + 160h]
    movdqu xmm14, xmmword ptr [rsp + 170h]
    movdqu xmm15, xmmword ptr [rsp + 180h]

    mov rax, [rsp + 080h]
    mov [rsp + REGS_SIZE], rax

    mov r15, [rsp + 078h]
    mov r14, [rsp + 070h]
    mov r13, [rsp + 068h]
    mov r12, [rsp + 060h]
    mov r11, [rsp + 058h]
    mov r10, [rsp + 050h]
    mov r9,  [rsp + 048h]
    mov r8,  [rsp + 040h]
    mov rdi, [rsp + 038h]
    mov rsi, [rsp + 030h]
    mov rbp, [rsp + 028h]
    mov rbx, [rsp + 018h]
    mov rdx, [rsp + 010h]
    mov rcx, [rsp + 008h]
    mov rax, [rsp + 000h]

    lea rsp, [rsp + REGS_SIZE]      ; [rsp+0]=rflags, [rsp+8]=real_ret
    popfq                           ; restores rflags; [rsp+0]=real_ret
    ret                             ; RIP <- real_ret, RSP <- post_call_rsp
common_exit_stub ENDP

END
