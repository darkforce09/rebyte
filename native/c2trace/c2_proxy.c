/* Native x64 zero-CRT hook engine & logger for MSVC 14.43.34808 c2.dll proxy.
 *
 * Config directives (%C2TRACE_CFG%, one per line, '#' comments):
 *   set tlsidx <rva-hex>               RVA of c2_real.dll __tls_index (default 96d1c8)
 *   curfunc <spec>                     spec yielding const char* decorated function name
 *   func <substring>                   repeatable (up to 4); log only when curfunc contains all
 *   max <dec>                          stop logging after N events
 *   flush                              flush after every event
 *   hook <id> <rva-hex> <steal> <exit> install hook at c2_base + rva
 *   i <len> <kind> <cc> <disp_off> <tgt_rva>   relocation descriptor for displaced insn
 *       kind 0: copy verbatim
 *       kind 1: jcc (cc=0..15) -> 0F (80+cc) rel32(c2_base + tgt_rva)
 *       kind 2: jmp -> E9 rel32(c2_base + tgt_rva)
 *       kind 3: call -> E8 rel32(c2_base + tgt_rva)
 *       kind 4: RIP-relative ModRM -> copy len bytes, patch INT32 at +disp_off
 *   e <spec>                           entry spec
 *   x <spec>                           exit spec
 *
 * Spec grammar:
 *   base := rax..r15 | xmm0..xmm15 | sN (stack qword N) | a0..a3 (saved entry rcx..r9)
 *           | asN (saved entry stack qword N) | gHEX (c2_base+HEX) | tHEX (tls_block+HEX)
 *   step := >OFF (u64) | >4:OFF (u32) | >2:OFF (u16) | >1:OFF (u8)
 *           | +OFF (add signed offset without deref)
 *           | ~RVA (u64 table[v]) | ~4:RVA (u32 table[v])
 *   fmt  := (empty: hex64) | :i (signed i32) | :u (hex32) | :f (f32:HEX) | :F (f64:HEX)
 *           | $ (C string <=127) | #N (N u64s) | #4:N (N u32s)
 *           | *N:NEXT:F1[:F2[:F3]]  (linked list, NEXT=u64 next offset, Fk=[q|b]offset)
 */

#include "c2_proxy.h"

/* --- Minimal zero-CRT string & number helpers --- */

static int c_strlen(const char *s) {
    int n = 0;
    while (s[n]) n++;
    return n;
}

static int c_strcmp(const char *a, const char *b) {
    while (*a && *a == *b) { a++; b++; }
    return (unsigned char)*a - (unsigned char)*b;
}

static int c_strncmp(const char *a, const char *b, int n) {
    int i;
    for (i = 0; i < n; i++) {
        if (a[i] != b[i] || !a[i]) return (unsigned char)a[i] - (unsigned char)b[i];
    }
    return 0;
}

static const char *c_strstr(const char *hay, const char *ndl) {
    int i;
    if (!*ndl) return hay;
    for (; *hay; hay++) {
        for (i = 0; ndl[i] && hay[i] == ndl[i]; i++) ;
        if (!ndl[i]) return hay;
    }
    return NULL;
}

static int hex_val(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

static UINT64 parse_u64(const char *s, const char **end, int base) {
    UINT64 v = 0;
    int d;
    if (base == 0) {
        if (s[0] == '0' && (s[1] == 'x' || s[1] == 'X')) { base = 16; s += 2; }
        else base = 10;
    } else if (base == 16 && s[0] == '0' && (s[1] == 'x' || s[1] == 'X')) {
        s += 2;
    }
    while (*s) {
        d = hex_val(*s);
        if (d < 0 || d >= base) break;
        v = v * (UINT64)base + (UINT64)d;
        s++;
    }
    if (end) *end = s;
    return v;
}

static INT64 parse_i64(const char *s, const char **end, int base) {
    int neg = 0;
    UINT64 u;
    if (*s == '-') { neg = 1; s++; }
    else if (*s == '+') { s++; }
    u = parse_u64(s, end, base);
    return neg ? -(INT64)u : (INT64)u;
}

static const char *skip_ws(const char *s) {
    while (*s == ' ' || *s == '\t' || *s == '\r' || *s == '\n') s++;
    return s;
}

static int next_tok(const char **ps, char *out, int cap) {
    const char *s = skip_ws(*ps);
    int n = 0;
    if (!*s) { *ps = s; out[0] = 0; return 0; }
    while (*s && *s != ' ' && *s != '\t' && *s != '\r' && *s != '\n') {
        if (n < cap - 1) out[n++] = *s;
        s++;
    }
    out[n] = 0;
    *ps = s;
    return n;
}

/* --- Buffered log writer (64 KiB static buffer, zero heap) --- */

static HANDLE g_log = INVALID_HANDLE_VALUE;
static char g_buf[1 << 16];
static int g_blen = 0;
static int g_each_flush = 0;

static void log_flush(void) {
    DWORD written = 0;
    if (g_blen > 0 && g_log != INVALID_HANDLE_VALUE) {
        WriteFile(g_log, g_buf, (DWORD)g_blen, &written, NULL);
    }
    g_blen = 0;
}

static void log_ensure(int need) {
    if (g_blen + need >= (int)sizeof(g_buf) - 16) log_flush();
}

static void log_ch(char c) {
    log_ensure(2);
    g_buf[g_blen++] = c;
}

static void log_str(const char *s) {
    int n = c_strlen(s);
    if (n >= (int)sizeof(g_buf) - 64) {
        log_flush();
        if (g_log != INVALID_HANDLE_VALUE) {
            DWORD w = 0;
            WriteFile(g_log, s, (DWORD)n, &w, NULL);
        }
        return;
    }
    log_ensure(n + 2);
    memcpy(g_buf + g_blen, s, (size_t)n);
    g_blen += n;
}

static void log_hex64(UINT64 v) {
    static const char hd[] = "0123456789abcdef";
    char tmp[20];
    int n = 0;
    if (v == 0) { log_ch('0'); return; }
    while (v) { tmp[n++] = hd[v & 15]; v >>= 4; }
    log_ensure(n + 2);
    while (n > 0) g_buf[g_blen++] = tmp[--n];
}

static void log_hex_pad(UINT64 v, int digits) {
    static const char hd[] = "0123456789abcdef";
    int i;
    log_ensure(digits + 2);
    for (i = digits - 1; i >= 0; i--) {
        g_buf[g_blen++] = hd[(v >> (4 * i)) & 15];
    }
}

static void log_u64_dec(UINT64 v) {
    char tmp[24];
    int n = 0;
    if (v == 0) { log_ch('0'); return; }
    while (v) { tmp[n++] = (char)('0' + (v % 10)); v /= 10; }
    log_ensure(n + 2);
    while (n > 0) g_buf[g_blen++] = tmp[--n];
}

static void log_i64_dec(INT64 v) {
    if (v < 0) {
        log_ch('-');
        log_u64_dec((UINT64)(-(v + 1)) + 1ULL);
    } else {
        log_u64_dec((UINT64)v);
    }
}

/* --- SEH + NULL-page guarded memory readers (Wine fast-fail per c2scope c7360b1) --- */

static int valid_user_addr(UINT64 a) {
    return a >= 0x10000ULL && a <= 0x00007FFFFFFFFFFFULL;
}

static int read_u8(UINT64 a, UINT8 *out) {
    if (!valid_user_addr(a)) return 0;
    __try {
        *out = *(volatile UINT8 *)(uintptr_t)a;
        return 1;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return 0;
    }
}

static int read_u16(UINT64 a, UINT16 *out) {
    if (!valid_user_addr(a)) return 0;
    __try {
        *out = *(volatile UINT16 *)(uintptr_t)a;
        return 1;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return 0;
    }
}

static int read_u32(UINT64 a, UINT32 *out) {
    if (!valid_user_addr(a)) return 0;
    __try {
        *out = *(volatile UINT32 *)(uintptr_t)a;
        return 1;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return 0;
    }
}

static int read_u64(UINT64 a, UINT64 *out) {
    if (!valid_user_addr(a)) return 0;
    __try {
        *out = *(volatile UINT64 *)(uintptr_t)a;
        return 1;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return 0;
    }
}

static int read_cstr(UINT64 a, char *dst, int cap, int sanitize) {
    int n = 0;
    UINT8 ch = 0;
    if (!valid_user_addr(a)) { dst[0] = 0; return 0; }
    while (n < cap - 1) {
        if (!read_u8(a + (UINT64)n, &ch)) { dst[n] = 0; return n > 0; }
        if (ch == 0) break;
        if (sanitize && (ch <= ' ' || ch > '~' || ch == '"' || ch == '[' || ch == ']' || ch == '|')) {
            dst[n++] = '.';
        } else {
            dst[n++] = (char)ch;
        }
    }
    dst[n] = 0;
    return 1;
}

/* --- Spec data model --- */

enum {
    BASE_GPR   = 0,  /* idx 0..15: rax..r15 */
    BASE_XMM   = 1,  /* idx 0..15: xmm0..xmm15 (lo64) */
    BASE_STK   = 2,  /* sN: [regs->rsp + 8*N] */
    BASE_ARG   = 3,  /* a0..a3: saved entry rcx, rdx, r8, r9 */
    BASE_ASTK  = 4,  /* asN: saved entry [rsp + 8*N] */
    BASE_GLOB  = 5,  /* gHEX: c2_base + HEX */
    BASE_TLS   = 6   /* tHEX: tls_block() + HEX */
};

enum {
    STEP_DEREF64 = 0,
    STEP_DEREF32 = 1,
    STEP_DEREF16 = 2,
    STEP_DEREF8  = 3,
    STEP_ADD     = 4,
    STEP_TBL64   = 5,
    STEP_TBL32   = 6
};

enum {
    FMT_HEX64 = 0,
    FMT_I32   = 1,
    FMT_HEX32 = 2,
    FMT_F32   = 3,
    FMT_F64   = 4,
    FMT_STR   = 5,
    FMT_ARR64 = 6,
    FMT_ARR32 = 7,
    FMT_LIST  = 8
};

typedef struct {
    UINT8 kind;
    INT64 val;
} Step;

typedef struct {
    UINT8 base_kind;
    UINT64 idx;
    int nsteps;
    Step steps[MAX_DEREF];
    UINT8 fmt;
    int count;          /* #N or *N */
    int list_next;      /* next pointer offset */
    int list_nf;        /* 1..3 fields */
    int list_foff[3];
    UINT8 list_fw[3];   /* 1, 4, or 8 bytes */
} Spec;

typedef struct {
    int len;
    int kind;
    int cc;
    int disp_off;
    UINT32 tgt_rva;
} DisplacedInsn;

typedef struct {
    int id;
    UINT32 rva;
    int steal;
    int exitp;
    int ni;
    DisplacedInsn insns[MAX_INSNS];
    int ne, nx;
    Spec e[MAX_SPECS];
    Spec x[MAX_SPECS];
} Hook;

typedef struct {
    int hook_idx;
    DWORD tid;
    int depth;
    UINT64 rsp;
    UINT64 ret;
    UINT64 save_reg[4];       /* entry rcx, rdx, r8, r9 */
    UINT64 save_stk[NSAVE_STK];
} Frame64;

/* --- Global tracer state --- */

static BYTE *g_c2_base = NULL;
static UINT32 g_tlsidx_rva = 0x96d1c8; /* c2.dll 14.43.34808 PE TLS index RVA */
static Hook g_hooks[MAX_HOOKS];
static int g_nhooks = 0;

static int g_has_curfunc = 0;
static Spec g_curfunc_spec;
static char g_ffilt[MAX_FUNC_FILT][256];
static int g_nffilt = 0;

static Frame64 g_frames[MAX_DEPTH];
static int g_frame_hint = 0;

static DWORD g_tids[MAX_THREADS];
static int g_tdep[MAX_THREADS];
static int g_ntids = 0;
static int g_last_thr = -1;

static CRITICAL_SECTION g_lock;
static int g_lock_init = 0;

static UINT64 g_seq = 0;
static UINT64 g_max_ev = 0xFFFFFFFFFFFFFFFFULL;

static BYTE *g_pool = NULL;
static BYTE *g_exits = NULL;

/* --- TLS helper (x64 TEB gs:[0x58]) --- */

static UINT64 tls_block(void) {
    UINT32 idx = 0;
    UINT64 tls_array = __readgsqword(0x58);
    UINT64 blk = 0;
    if (!g_c2_base || !g_tlsidx_rva) return 0;
    if (!read_u32((UINT64)(uintptr_t)(g_c2_base + g_tlsidx_rva), &idx)) return 0;
    if (!read_u64(tls_array + 8ULL * (UINT64)idx, &blk)) return 0;
    return blk;
}

/* --- Spec parser --- */

static const char *g_gpr_names[16] = {
    "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi",
    "r8",  "r9",  "r10", "r11", "r12", "r13", "r14", "r15"
};

static int parse_spec(const char *t, Spec *s) {
    int i;
    const char *e = NULL;
    memset(s, 0, sizeof(*s));

    /* Check GPR names (longest first for r10..r15 vs r1) */
    for (i = 15; i >= 0; i--) {
        int ln = c_strlen(g_gpr_names[i]);
        if (c_strncmp(t, g_gpr_names[i], ln) == 0) {
            char nxt = t[ln];
            if (nxt == 0 || nxt == '>' || nxt == '+' || nxt == '~' ||
                nxt == ':' || nxt == '$' || nxt == '#' || nxt == '*') {
                s->base_kind = BASE_GPR;
                s->idx = (UINT64)i;
                t += ln;
                goto parse_steps;
            }
        }
    }

    if (c_strncmp(t, "xmm", 3) == 0 && t[3] >= '0' && t[3] <= '9') {
        UINT64 xi = parse_u64(t + 3, &e, 10);
        if (xi < 16) {
            s->base_kind = BASE_XMM;
            s->idx = xi;
            t = e;
            goto parse_steps;
        }
        return 0;
    }

    if (t[0] == 'a' && t[1] == 's' && t[2] >= '0' && t[2] <= '9') {
        s->base_kind = BASE_ASTK;
        s->idx = parse_u64(t + 2, &e, 10);
        t = e;
    } else if (t[0] == 'a' && t[1] >= '0' && t[1] <= '3') {
        s->base_kind = BASE_ARG;
        s->idx = (UINT64)(t[1] - '0');
        t += 2;
    } else if (t[0] == 's' && t[1] >= '0' && t[1] <= '9') {
        s->base_kind = BASE_STK;
        s->idx = parse_u64(t + 1, &e, 10);
        t = e;
    } else if (t[0] == 'g') {
        s->base_kind = BASE_GLOB;
        s->idx = parse_u64(t + 1, &e, 16);
        t = e;
    } else if (t[0] == 't') {
        s->base_kind = BASE_TLS;
        s->idx = parse_u64(t + 1, &e, 16);
        t = e;
    } else {
        return 0;
    }

parse_steps:
    while ((*t == '>' || *t == '+' || *t == '~') && s->nsteps < MAX_DEREF) {
        Step *st = &s->steps[s->nsteps];
        if (*t == '>') {
            t++;
            if (t[0] == '4' && t[1] == ':') { st->kind = STEP_DEREF32; t += 2; }
            else if (t[0] == '2' && t[1] == ':') { st->kind = STEP_DEREF16; t += 2; }
            else if (t[0] == '1' && t[1] == ':') { st->kind = STEP_DEREF8; t += 2; }
            else { st->kind = STEP_DEREF64; }
            st->val = parse_i64(t, &e, 0);
            t = e;
            s->nsteps++;
        } else if (*t == '+') {
            t++;
            st->kind = STEP_ADD;
            st->val = parse_i64(t, &e, 0);
            t = e;
            s->nsteps++;
        } else if (*t == '~') {
            t++;
            if (t[0] == '4' && t[1] == ':') { st->kind = STEP_TBL32; t += 2; }
            else { st->kind = STEP_TBL64; }
            st->val = (INT64)parse_u64(t, &e, 16);
            t = e;
            s->nsteps++;
        }
    }

    if (*t == ':') {
        t++;
        if (*t == 'i') { s->fmt = FMT_I32; t++; }
        else if (*t == 'u') { s->fmt = FMT_HEX32; t++; }
        else if (*t == 'f') { s->fmt = FMT_F32; t++; }
        else if (*t == 'F') { s->fmt = FMT_F64; t++; }
    } else if (*t == '$') {
        s->fmt = FMT_STR;
    } else if (*t == '#') {
        t++;
        if (t[0] == '4' && t[1] == ':') {
            s->fmt = FMT_ARR32;
            s->count = (int)parse_u64(t + 2, &e, 0);
        } else {
            s->fmt = FMT_ARR64;
            s->count = (int)parse_u64(t, &e, 0);
        }
    } else if (*t == '*') {
        /* *N:NEXT:F1[:F2[:F3]] where Fk is [q|b]offset (default u32) */
        s->fmt = FMT_LIST;
        s->count = (int)parse_u64(t + 1, &e, 0);
        t = e;
        s->list_next = 0;
        s->list_nf = 0;
        if (*t == ':') {
            s->list_next = (int)parse_i64(t + 1, &e, 0);
            t = e;
        }
        while (*t == ':' && s->list_nf < 3) {
            UINT8 w = 4;
            t++;
            if (*t == 'q') { w = 8; t++; }
            else if (*t == 'b') { w = 1; t++; }
            s->list_fw[s->list_nf] = w;
            s->list_foff[s->list_nf] = (int)parse_i64(t, &e, 0);
            s->list_nf++;
            t = e;
        }
        if (s->list_nf == 0) {
            s->list_nf = 1;
            s->list_fw[0] = 8;
            s->list_foff[0] = 8;
        }
    }

    return 1;
}

/* --- Spec evaluator --- */

static int eval_spec_val(const Spec *s, const Regs64 *r, const Frame64 *f, UINT64 *out_v) {
    UINT64 v = 0;
    int ok = 1;
    int i;

    switch (s->base_kind) {
    case BASE_GPR:
        if (!r) return 0;
        v = (&r->rax)[s->idx];
        break;
    case BASE_XMM:
        if (!r) return 0;
        v = r->xmm[s->idx][0];
        break;
    case BASE_STK:
        if (!r) return 0;
        ok = read_u64(r->rsp + 8ULL * s->idx, &v);
        break;
    case BASE_ARG:
        if (f) v = f->save_reg[s->idx];
        else if (r) {
            static const int arg_map[4] = { 1, 2, 8, 9 }; /* rcx, rdx, r8, r9 */
            v = (&r->rax)[arg_map[s->idx]];
        } else return 0;
        break;
    case BASE_ASTK:
        if (!f || s->idx >= NSAVE_STK) return 0;
        v = f->save_stk[s->idx];
        break;
    case BASE_GLOB:
        v = (UINT64)(uintptr_t)g_c2_base + s->idx;
        break;
    case BASE_TLS:
        v = tls_block();
        if (!v) return 0;
        v += s->idx;
        break;
    default:
        return 0;
    }

    for (i = 0; ok && i < s->nsteps; i++) {
        const Step *st = &s->steps[i];
        UINT32 u32 = 0;
        UINT16 u16 = 0;
        UINT8 u8 = 0;
        switch (st->kind) {
        case STEP_DEREF64:
            ok = read_u64(v + (UINT64)st->val, &v);
            break;
        case STEP_DEREF32:
            ok = read_u32(v + (UINT64)st->val, &u32);
            v = (UINT64)u32;
            break;
        case STEP_DEREF16:
            ok = read_u16(v + (UINT64)st->val, &u16);
            v = (UINT64)u16;
            break;
        case STEP_DEREF8:
            ok = read_u8(v + (UINT64)st->val, &u8);
            v = (UINT64)u8;
            break;
        case STEP_ADD:
            v = v + (UINT64)st->val;
            break;
        case STEP_TBL64:
            ok = read_u64((UINT64)(uintptr_t)g_c2_base + (UINT64)st->val + 8ULL * v, &v);
            break;
        case STEP_TBL32:
            ok = read_u32((UINT64)(uintptr_t)g_c2_base + (UINT64)st->val + 4ULL * v, &u32);
            v = (UINT64)u32;
            break;
        default:
            ok = 0;
            break;
        }
    }

    if (ok) *out_v = v;
    return ok;
}

static void emit_specs(const Spec *specs, int n, const Regs64 *r, const Frame64 *f) {
    int i, k;
    for (i = 0; i < n; i++) {
        const Spec *s = &specs[i];
        UINT64 v = 0;
        log_ch(' ');
        if (!eval_spec_val(s, r, f, &v)) {
            log_ch('?');
            continue;
        }
        switch (s->fmt) {
        case FMT_HEX64:
            log_hex64(v);
            break;
        case FMT_I32:
            log_i64_dec((INT64)(INT32)(UINT32)v);
            break;
        case FMT_HEX32:
            log_hex64(v & 0xFFFFFFFFULL);
            break;
        case FMT_F32:
            log_str("f32:");
            log_hex_pad(v & 0xFFFFFFFFULL, 8);
            break;
        case FMT_F64:
            log_str("f64:");
            log_hex_pad(v, 16);
            break;
        case FMT_STR: {
            char tmp[128];
            if (!read_cstr(v, tmp, sizeof(tmp), 1)) {
                log_ch('?');
            } else {
                log_ch('"');
                log_str(tmp);
                log_ch('"');
            }
            break;
        }
        case FMT_ARR64:
            log_ch('[');
            for (k = 0; k < s->count; k++) {
                UINT64 w = 0;
                if (k) log_ch(' ');
                if (read_u64(v + 8ULL * (UINT64)k, &w)) log_hex64(w);
                else log_ch('?');
            }
            log_ch(']');
            break;
        case FMT_ARR32:
            log_ch('[');
            for (k = 0; k < s->count; k++) {
                UINT32 w = 0;
                if (k) log_ch(' ');
                if (read_u32(v + 4ULL * (UINT64)k, &w)) log_hex64((UINT64)w);
                else log_ch('?');
            }
            log_ch(']');
            break;
        case FMT_LIST: {
            UINT64 cur = v;
            int m = 0;
            log_ch('[');
            while (cur && m < s->count) {
                UINT64 nxt = 0;
                int fi;
                int ok_node = 1;
                UINT64 fvals[3];
                for (fi = 0; fi < s->list_nf; fi++) {
                    UINT64 a = cur + (UINT64)(INT64)s->list_foff[fi];
                    if (s->list_fw[fi] == 8) {
                        ok_node = read_u64(a, &fvals[fi]);
                    } else if (s->list_fw[fi] == 1) {
                        UINT8 b = 0;
                        ok_node = read_u8(a, &b);
                        fvals[fi] = b;
                    } else {
                        UINT32 d = 0;
                        ok_node = read_u32(a, &d);
                        fvals[fi] = d;
                    }
                    if (!ok_node) break;
                }
                if (!ok_node) break;
                for (fi = 0; fi < s->list_nf; fi++) {
                    if (m > 0 || fi > 0) log_ch(' ');
                    log_hex64(fvals[fi]);
                }
                m++;
                if (!read_u64(cur + (UINT64)(INT64)s->list_next, &nxt)) break;
                cur = nxt;
            }
            log_ch(']');
            break;
        }
        }
    }
}

/* --- Thread tracking & per-function filter --- */

static int get_thr_ordinal(DWORD tid) {
    int i;
    for (i = 0; i < g_ntids; i++) {
        if (g_tids[i] == tid) return i;
    }
    if (g_ntids < MAX_THREADS) {
        g_tids[g_ntids] = tid;
        g_tdep[g_ntids] = 0;
        return g_ntids++;
    }
    return MAX_THREADS - 1;
}

static void mark_thr(int ord) {
    if ((g_last_thr < 0 && ord != 0) || (g_last_thr >= 0 && ord != g_last_thr)) {
        log_str("# thread ");
        log_i64_dec(ord);
        log_ch('\n');
    }
    g_last_thr = ord;
}

static char g_fn_name_buf[1024];

static int in_filtered_func(const Regs64 *r) {
    UINT64 name_ptr = 0;
    int i;
    if (g_nffilt == 0) return 1;
    if (!g_has_curfunc) return 1;
    if (!eval_spec_val(&g_curfunc_spec, r, NULL, &name_ptr)) return 0;
    if (!read_cstr(name_ptr, g_fn_name_buf, sizeof(g_fn_name_buf), 0)) return 0;
    for (i = 0; i < g_nffilt; i++) {
        if (!c_strstr(g_fn_name_buf, g_ffilt[i])) return 0;
    }
    return 1;
}

/* --- Entry and exit C handlers --- */

static void on_entry_locked(Regs64 *r) {
    int idx = (int)r->id;
    Hook *h;
    DWORD tid = GetCurrentThreadId();
    int me = get_thr_ordinal(tid);
    int k, depth;
    Frame64 *f = NULL;

    if (idx < 0 || idx >= g_nhooks) return;
    h = &g_hooks[idx];

    /* Reap any frames abandoned by longjmp/SEH unwind on this thread */
    for (k = 0; k < MAX_DEPTH; k++) {
        if (g_frames[k].tid == tid && g_frames[k].rsp <= r->rsp) {
            g_frames[k].tid = 0;
            if (g_tdep[me] > 0) g_tdep[me]--;
        }
    }
    depth = g_tdep[me];

    if (h->exitp) {
        UINT64 orig_ret = 0;
        if (read_u64(r->rsp, &orig_ret)) {
            for (k = 0; k < MAX_DEPTH; k++) {
                int slot = (g_frame_hint + k) % MAX_DEPTH;
                if (g_frames[slot].tid == 0) {
                    int s;
                    g_frame_hint = (slot + 1) % MAX_DEPTH;
                    f = &g_frames[slot];
                    f->hook_idx = idx;
                    f->tid = tid;
                    f->depth = depth;
                    f->rsp = r->rsp;
                    f->ret = orig_ret;
                    f->save_reg[0] = r->rcx;
                    f->save_reg[1] = r->rdx;
                    f->save_reg[2] = r->r8;
                    f->save_reg[3] = r->r9;
                    for (s = 0; s < NSAVE_STK; s++) {
                        if (!read_u64(r->rsp + 8ULL * (UINT64)s, &f->save_stk[s])) {
                            f->save_stk[s] = 0;
                        }
                    }
                    *(UINT64 *)(uintptr_t)r->rsp = (UINT64)(uintptr_t)(g_exits + 10 * slot);
                    g_tdep[me]++;
                    break;
                }
            }
        }
    }

    if (!in_filtered_func(r)) return;

    if (g_seq < g_max_ev) {
        mark_thr(me);
        log_str("E ");
        log_u64_dec(g_seq);
        log_ch(' ');
        log_i64_dec(depth);
        log_ch(' ');
        log_i64_dec(h->id);
        log_ch(' ');
        log_hex64(r->rax); log_ch(' ');
        log_hex64(r->rcx); log_ch(' ');
        log_hex64(r->rdx); log_ch(' ');
        log_hex64(r->r8);  log_ch(' ');
        log_hex64(r->r9);  log_ch(' ');
        log_hex64(r->rsp);
        log_str(" |");
        emit_specs(h->e, h->ne, r, f);
        log_ch('\n');
        if (g_each_flush) log_flush();
    }
    g_seq++;
}

void on_entry_c(Regs64 *r) {
    if (g_lock_init) EnterCriticalSection(&g_lock);
    on_entry_locked(r);
    if (g_lock_init) LeaveCriticalSection(&g_lock);
}

static void on_exit_locked(Regs64 *r, UINT64 *slot_ptr) {
    int slot = (int)(*slot_ptr);
    Frame64 *f;
    Hook *h;
    int me, d;
    DWORD tid;

    if (slot < 0 || slot >= MAX_DEPTH) return;
    f = &g_frames[slot];
    *slot_ptr = f->ret; /* restore real return address for common_exit_stub's ret */

    tid = GetCurrentThreadId();
    me = get_thr_ordinal(tid);
    d = f->depth;
    h = &g_hooks[f->hook_idx];

    if (g_seq < g_max_ev && in_filtered_func(r)) {
        mark_thr(me);
        log_str("X ");
        log_u64_dec(g_seq);
        log_ch(' ');
        log_i64_dec(d);
        log_ch(' ');
        log_i64_dec(h->id);
        log_ch(' ');
        log_hex64(r->rax); log_ch(' ');
        log_hex64(r->xmm[0][0]);
        log_str(" |");
        emit_specs(h->x, h->nx, r, f);
        log_ch('\n');
        if (g_each_flush) log_flush();
        g_seq++;
    } else if (in_filtered_func(r)) {
        g_seq++;
    }

    if (f->tid) {
        f->tid = 0;
        g_tdep[me] = d;
    }
}

void on_exit_c(Regs64 *r, UINT64 *slot_ptr) {
    if (g_lock_init) EnterCriticalSection(&g_lock);
    on_exit_locked(r, slot_ptr);
    if (g_lock_init) LeaveCriticalSection(&g_lock);
}

/* --- Near-memory RWX pool allocator (±1.75 GiB of c2_real.dll) --- */

static BYTE *alloc_near_rwx(BYTE *center, SIZE_T size) {
    UINT64 base = (UINT64)(uintptr_t)center;
    UINT64 min_addr = (base > 0x70000000ULL) ? (base - 0x70000000ULL) : 0x10000ULL;
    UINT64 max_addr = base + 0x70000000ULL;
    UINT64 cur;
    MEMORY_BASIC_INFORMATION mbi;

    /* Search upward from center + 32 MiB first */
    cur = (base + 0x02000000ULL) & ~0xFFFFULL;
    while (cur < max_addr) {
        if (!VirtualQuery((LPCVOID)(uintptr_t)cur, &mbi, sizeof(mbi))) break;
        if (mbi.State == MEM_FREE && mbi.RegionSize >= size) {
            UINT64 cand = ((UINT64)(uintptr_t)mbi.BaseAddress + 0xFFFFULL) & ~0xFFFFULL;
            if (cand + size <= (UINT64)(uintptr_t)mbi.BaseAddress + mbi.RegionSize && cand < max_addr) {
                BYTE *p = (BYTE *)VirtualAlloc((LPVOID)(uintptr_t)cand, size,
                                               MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
                if (p) return p;
            }
        }
        cur = (UINT64)(uintptr_t)mbi.BaseAddress + mbi.RegionSize;
        if (cur <= (UINT64)(uintptr_t)mbi.BaseAddress) break;
    }

    /* Search downward from center - 64 KiB */
    cur = (base - 0x10000ULL) & ~0xFFFFULL;
    while (cur >= min_addr) {
        if (!VirtualQuery((LPCVOID)(uintptr_t)cur, &mbi, sizeof(mbi))) break;
        if (mbi.State == MEM_FREE && mbi.RegionSize >= size) {
            UINT64 end = (UINT64)(uintptr_t)mbi.BaseAddress + mbi.RegionSize;
            UINT64 cand = (end - size) & ~0xFFFFULL;
            if (cand >= (UINT64)(uintptr_t)mbi.BaseAddress && cand >= min_addr) {
                BYTE *p = (BYTE *)VirtualAlloc((LPVOID)(uintptr_t)cand, size,
                                               MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
                if (p) return p;
            }
        }
        if ((UINT64)(uintptr_t)mbi.BaseAddress <= min_addr + 0x10000ULL) break;
        cur = (UINT64)(uintptr_t)mbi.BaseAddress - 0x10000ULL;
    }

    return NULL;
}

static int fits_rel32(BYTE *from_next, BYTE *to, INT32 *out_disp) {
    INT64 diff = (INT64)((UINT64)(uintptr_t)to - (UINT64)(uintptr_t)from_next);
    if (diff < -0x80000000LL || diff > 0x7FFFFFFFLL) return 0;
    *out_disp = (INT32)diff;
    return 1;
}

static BYTE *emit_rel32(BYTE *p, BYTE op, BYTE *to, int *ok) {
    INT32 d = 0;
    if (!fits_rel32(p + 5, to, &d)) { *ok = 0; return p; }
    *p++ = op;
    *(INT32 *)p = d;
    return p + 4;
}

static BYTE *emit_abs_jmp_relay(BYTE *p, void *target) {
    /* FF 25 00 00 00 00 <u64 abs> (14 bytes, zero regs/flags touched) */
    p[0] = 0xFF; p[1] = 0x25;
    p[2] = 0; p[3] = 0; p[4] = 0; p[5] = 0;
    *(UINT64 *)(p + 6) = (UINT64)(uintptr_t)target;
    return p + 14;
}

/* --- Config parser & hook installer --- */

static char g_cfg_buf[1 << 18]; /* 256 KiB static config buffer */

static void parse_config_text(const char *txt) {
    const char *p = txt;
    while (*p) {
        const char *eol = p;
        char line[512];
        int ln = 0;
        const char *q;
        char cmd[64];
        Hook *cur;

        while (*eol && *eol != '\n') eol++;
        ln = (int)(eol - p);
        if (ln >= (int)sizeof(line)) ln = (int)sizeof(line) - 1;
        memcpy(line, p, (size_t)ln);
        line[ln] = 0;
        p = (*eol == '\n') ? (eol + 1) : eol;

        q = line;
        if (!next_tok(&q, cmd, sizeof(cmd)) || cmd[0] == '#') continue;

        cur = g_nhooks > 0 ? &g_hooks[g_nhooks - 1] : NULL;

        if (c_strcmp(cmd, "hook") == 0 && g_nhooks < MAX_HOOKS) {
            char t1[32], t2[32], t3[32], t4[32];
            if (next_tok(&q, t1, sizeof(t1)) &&
                next_tok(&q, t2, sizeof(t2)) &&
                next_tok(&q, t3, sizeof(t3)) &&
                next_tok(&q, t4, sizeof(t4))) {
                Hook *h = &g_hooks[g_nhooks++];
                memset(h, 0, sizeof(*h));
                h->id = (int)parse_i64(t1, NULL, 10);
                h->rva = (UINT32)parse_u64(t2, NULL, 16);
                h->steal = (int)parse_i64(t3, NULL, 10);
                h->exitp = (int)parse_i64(t4, NULL, 10);
            }
        } else if (c_strcmp(cmd, "i") == 0 && cur && cur->ni < MAX_INSNS) {
            char t1[32], t2[32], t3[32], t4[32], t5[32];
            if (next_tok(&q, t1, sizeof(t1)) &&
                next_tok(&q, t2, sizeof(t2)) &&
                next_tok(&q, t3, sizeof(t3)) &&
                next_tok(&q, t4, sizeof(t4)) &&
                next_tok(&q, t5, sizeof(t5))) {
                DisplacedInsn *di = &cur->insns[cur->ni++];
                di->len = (int)parse_i64(t1, NULL, 10);
                di->kind = (int)parse_i64(t2, NULL, 10);
                di->cc = (int)parse_i64(t3, NULL, 10);
                di->disp_off = (int)parse_i64(t4, NULL, 10);
                di->tgt_rva = (UINT32)parse_u64(t5, NULL, 16);
            }
        } else if (c_strcmp(cmd, "e") == 0 && cur && cur->ne < MAX_SPECS) {
            char tok[128];
            if (next_tok(&q, tok, sizeof(tok)) && parse_spec(tok, &cur->e[cur->ne])) {
                cur->ne++;
            }
        } else if (c_strcmp(cmd, "x") == 0 && cur && cur->nx < MAX_SPECS) {
            char tok[128];
            if (next_tok(&q, tok, sizeof(tok)) && parse_spec(tok, &cur->x[cur->nx])) {
                cur->nx++;
            }
        } else if (c_strcmp(cmd, "set") == 0) {
            char nm[64], val[64];
            if (next_tok(&q, nm, sizeof(nm)) && next_tok(&q, val, sizeof(val))) {
                if (c_strcmp(nm, "tlsidx") == 0) {
                    g_tlsidx_rva = (UINT32)parse_u64(val, NULL, 16);
                }
            }
        } else if (c_strcmp(cmd, "curfunc") == 0) {
            char tok[128];
            if (next_tok(&q, tok, sizeof(tok)) && parse_spec(tok, &g_curfunc_spec)) {
                g_has_curfunc = 1;
            }
        } else if (c_strcmp(cmd, "func") == 0 && g_nffilt < MAX_FUNC_FILT) {
            char tok[256];
            if (next_tok(&q, tok, sizeof(tok))) {
                memcpy(g_ffilt[g_nffilt], tok, (size_t)c_strlen(tok) + 1);
                g_nffilt++;
            }
        } else if (c_strcmp(cmd, "max") == 0) {
            char tok[64];
            if (next_tok(&q, tok, sizeof(tok))) {
                g_max_ev = parse_u64(tok, NULL, 10);
            }
        } else if (c_strcmp(cmd, "flush") == 0) {
            g_each_flush = 1;
        }
    }
}

static void install_hooks(BYTE *c2_base) {
    char cfg_path[MAX_PATH];
    char log_path[MAX_PATH];
    HANDLE hf;
    DWORD nread = 0;
    SIZE_T pool_size;
    BYTE *p, *entry_relay, *exit_relay;
    int i, k, installed = 0;

    if (!GetEnvironmentVariableA("C2TRACE_CFG", cfg_path, sizeof(cfg_path))) return;

    hf = CreateFileA(cfg_path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL);
    if (hf == INVALID_HANDLE_VALUE) return;
    if (!ReadFile(hf, g_cfg_buf, sizeof(g_cfg_buf) - 1, &nread, NULL)) nread = 0;
    CloseHandle(hf);
    g_cfg_buf[nread] = 0;

    g_c2_base = c2_base;
    parse_config_text(g_cfg_buf);

    if (GetEnvironmentVariableA("C2TRACE_LOG", log_path, sizeof(log_path))) {
        g_log = CreateFileA(log_path, GENERIC_WRITE, FILE_SHARE_READ, NULL, CREATE_ALWAYS, 0, NULL);
    }

    InitializeCriticalSection(&g_lock);
    g_lock_init = 1;

    log_str("# c2trace64 base ");
    log_hex64((UINT64)(uintptr_t)c2_base);
    log_str(" hooks ");
    log_i64_dec(g_nhooks);
    log_str(" tlsidx ");
    log_hex64((UINT64)g_tlsidx_rva);
    log_ch('\n');
    if (g_nffilt > 0) {
        log_str("# func_filters ");
        log_i64_dec(g_nffilt);
        log_ch('\n');
    }

    if (g_nhooks == 0) {
        log_flush();
        return;
    }

    /* Allocate near RWX pool within ±1.75 GiB of c2_real.dll */
    pool_size = 64 + (SIZE_T)MAX_DEPTH * 10 + (SIZE_T)MAX_HOOKS * 128;
    pool_size = (pool_size + 0xFFFF) & ~(SIZE_T)0xFFFF;
    g_pool = alloc_near_rwx(c2_base, pool_size);
    if (!g_pool) {
        log_str("# error alloc_near_rwx failed\n");
        log_flush();
        return;
    }

    /* Emit absolute jump relays at pool+0 and pool+16 */
    entry_relay = g_pool;
    emit_abs_jmp_relay(entry_relay, (void *)(uintptr_t)common_entry_stub);
    exit_relay = g_pool + 16;
    emit_abs_jmp_relay(exit_relay, (void *)(uintptr_t)common_exit_stub);

    /* Emit 4096 per-slot exit stubs: push imm32(k); jmp rel32(exit_relay) */
    g_exits = g_pool + 32;
    for (k = 0; k < MAX_DEPTH; k++) {
        int ok = 1;
        p = g_exits + 10 * k;
        p[0] = 0x68;
        *(UINT32 *)(p + 1) = (UINT32)k;
        emit_rel32(p + 5, 0xE9, exit_relay, &ok);
    }

    p = g_exits + 10 * MAX_DEPTH;
    p = (BYTE *)(((uintptr_t)p + 15) & ~(uintptr_t)15);

    for (i = 0; i < g_nhooks; i++) {
        Hook *h = &g_hooks[i];
        BYTE *tgt = c2_base + h->rva;
        BYTE *tr = p;
        int ok = 1;
        INT32 detour_disp = 0;
        DWORD old_prot = 0;

        if (h->steal < 5 || h->steal > 48) {
            log_str("# error hook "); log_i64_dec(h->id); log_str(" invalid steal\n");
            continue;
        }
        if (!fits_rel32(tgt + 5, tr, &detour_disp)) {
            log_str("# error hook "); log_i64_dec(h->id); log_str(" trampoline out of rel32 range\n");
            continue;
        }

        /* Trampoline header: push imm32(i); call rel32(entry_relay) */
        *p++ = 0x68;
        *(UINT32 *)p = (UINT32)i;
        p += 4;
        p = emit_rel32(p, 0xE8, entry_relay, &ok);

        /* Relocate displaced instructions */
        if (h->ni == 0) {
            memcpy(p, tgt, (size_t)h->steal);
            p += h->steal;
        } else {
            BYTE *src = tgt;
            int j;
            for (j = 0; j < h->ni && ok; j++) {
                DisplacedInsn *di = &h->insns[j];
                BYTE *to = c2_base + di->tgt_rva;
                if (di->kind == 0) {
                    memcpy(p, src, (size_t)di->len);
                    p += di->len;
                } else if (di->kind == 1) {
                    /* jcc rel32: 0F (80 + cc) rel32 */
                    INT32 d = 0;
                    if (!fits_rel32(p + 6, to, &d)) { ok = 0; break; }
                    *p++ = 0x0F;
                    *p++ = (BYTE)(0x80 + (di->cc & 0xF));
                    *(INT32 *)p = d;
                    p += 4;
                } else if (di->kind == 2) {
                    p = emit_rel32(p, 0xE9, to, &ok);
                } else if (di->kind == 3) {
                    p = emit_rel32(p, 0xE8, to, &ok);
                } else if (di->kind == 4) {
                    /* RIP-relative ModRM instruction: copy verbatim, patch disp32 at +disp_off */
                    INT32 d = 0;
                    if (di->disp_off < 0 || di->disp_off + 4 > di->len) { ok = 0; break; }
                    if (!fits_rel32(p + di->len, to, &d)) { ok = 0; break; }
                    memcpy(p, src, (size_t)di->len);
                    *(INT32 *)(p + di->disp_off) = d;
                    p += di->len;
                } else {
                    ok = 0;
                }
                src += di->len;
            }
        }

        /* Jump back to tgt + steal */
        p = emit_rel32(p, 0xE9, tgt + h->steal, &ok);
        if (!ok) {
            log_str("# error hook "); log_i64_dec(h->id); log_str(" reloc failed\n");
            continue;
        }

        /* Patch c2_real.dll target site with 5-byte JMP rel32 + int3 padding */
        if (VirtualProtect(tgt, (SIZE_T)h->steal, PAGE_EXECUTE_READWRITE, &old_prot)) {
            tgt[0] = 0xE9;
            *(INT32 *)(tgt + 1) = detour_disp;
            for (k = 5; k < h->steal; k++) tgt[k] = 0xCC;
            VirtualProtect(tgt, (SIZE_T)h->steal, old_prot, &old_prot);
            installed++;
        } else {
            log_str("# error hook "); log_i64_dec(h->id); log_str(" VirtualProtect failed\n");
        }

        /* 16-byte align next trampoline */
        p = (BYTE *)(((uintptr_t)p + 15) & ~(uintptr_t)15);
    }

    FlushInstructionCache(GetCurrentProcess(), NULL, 0);
    log_str("# installed ");
    log_i64_dec(installed);
    log_str(" pool ");
    log_hex64((UINT64)(uintptr_t)g_pool);
    log_ch('\n');
    log_flush();
}

BOOL WINAPI DllMain(HINSTANCE hi, DWORD reason, LPVOID reserved) {
    (void)reserved;
    if (reason == DLL_PROCESS_ATTACH) {
        HMODULE c2_real;
        DisableThreadLibraryCalls(hi);
        c2_real = GetModuleHandleA("c2_real.dll");
        if (!c2_real) return FALSE;
        install_hooks((BYTE *)c2_real);
    } else if (reason == DLL_PROCESS_DETACH) {
        if (g_log != INVALID_HANDLE_VALUE) {
            log_str("# end seq ");
            log_u64_dec(g_seq);
            log_ch('\n');
            log_flush();
            FlushFileBuffers(g_log);
            CloseHandle(g_log);
            g_log = INVALID_HANDLE_VALUE;
        }
    }
    return TRUE;
}
