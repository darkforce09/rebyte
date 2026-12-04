#ifndef C2_PROXY_H
#define C2_PROXY_H

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <intrin.h>

#define MAX_HOOKS      128
#define MAX_SPECS      64
#define MAX_DEREF      16
#define MAX_INSNS      12
#define MAX_DEPTH      4096
#define MAX_FUNC_FILT  4
#define MAX_THREADS    64
#define NSAVE_STK      8

/* Exact layout shared with c2_proxy.asm (total size = 0x190 = 400 bytes). */
typedef struct {
    UINT64 rax, rcx, rdx, rbx, rsp, rbp, rsi, rdi; /* 0x00 .. 0x38 */
    UINT64 r8, r9, r10, r11, r12, r13, r14, r15;   /* 0x40 .. 0x78 */
    UINT64 rflags;                                  /* 0x80 */
    UINT64 id;                                      /* 0x88 (entry: hook_idx; exit: frame_slot) */
    UINT64 xmm[16][2];                              /* 0x90 .. 0x188 */
} Regs64;

/* Assembly stubs defined in c2_proxy.asm */
extern void common_entry_stub(void);
extern void common_exit_stub(void);

/* C handlers called from c2_proxy.asm */
void on_entry_c(Regs64 *r);
void on_exit_c(Regs64 *r, UINT64 *slot_ptr);

#endif /* C2_PROXY_H */
