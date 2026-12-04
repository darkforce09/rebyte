//! Verified addresses, structure offsets and tables of the pinned MSVC 14.43.34808 `c2.dll`.
//!
//! Every value here was read from Microsoft's public `c2.pdb` and the disassembly of exactly one
//! build of `c2.dll` (SHA-256 [`C2_SHA256`]), then confirmed by live traces. Setup and every traced
//! compile refuse to run against any other build, because each offset would silently be wrong.

pub mod emission;
pub mod fpfast;
pub mod ncolor;
pub mod scheduler;
pub mod stackpack;

#[cfg(test)]
mod tests;

/// SHA-256 of the only `c2.dll` these constants describe (`HostX64/x64` of MSVC 14.43.34808).
pub const C2_SHA256: &str = "40511f8285bfdbf4cd159b6352f2aed44a09202e41a457b5c557c1b32c9ac2f2";

/// Signature GUID of the matching `c2.pdb`, in the symbol-server form (Data1..Data4 as hex).
pub const PDB_GUID: &str = "1B2DC36D0839957CEF5686BA3FB70237";

/// Age of the matching `c2.pdb`.
pub const PDB_AGE: u32 = 1;

/// File name Microsoft's symbol server uses for the back end's symbol file.
pub const PDB_NAME: &str = "c2.pdb";

/// Preferred image base of `c2.dll` (all RVAs below are relative to it).
pub const IMAGE_BASE: u64 = 0x1_8000_0000;

/// RVA of `c2.dll`'s `_tls_index`, used to find the compiler's per-thread state.
pub const TLS_INDEX_RVA: u32 = 0x0096_d1c8;

/// Offset of the back end's thread data inside the TLS block.
pub const THREAD_DATA_TLS: u32 = 0x130;

/// Offset of the current-function pointer inside the TLS block.
pub const CURFUNC_TLS: u32 = 0xfb20;

/// Offset of the current `allotemp` frame cursor inside the TLS block.
pub const ALLOTEMP_CURSOR_TLS: u32 = 0xfb7c;

/// Spec yielding the decorated name of the function being compiled:
/// `[[[TLS + 0xfb20] + 0] + 0x18]`. The proxy compares it against the `func` filters.
pub const CURFUNC_SPEC: &str = "tfb20>0>0>0x18";

/// The five exports of `c2.dll`, which the proxy forwards unchanged.
pub const EXPORTS: [&str; 5] = [
    "AbortCompilerPass",
    "CloseTypeServerPDB",
    "DllGetObjHandler",
    "InvokeCompilerPass",
    "InvokeCompilerPassW",
];

/// Global tables of `c2.dll` (RVAs).
pub mod tables {
    /// `RegName`: register number to name string pointer (8-byte entries).
    pub const REG_NAME: u32 = 0x0083_1d40;
    /// `RegAttrib`: register attribute table.
    pub const REG_ATTRIB: u32 = 0x0083_2b60;
    /// Opcode number to name string pointer (8-byte entries).
    pub const OPCODE_NAME: u32 = 0x008d_34b0;
    /// Condition-code reversal table used by tuple comparisons.
    pub const TUP_CC_REVERSE: u32 = 0x0083_1948;
    /// Preferred order of 4-byte float registers.
    pub const REG_ORDER_FLOAT4: u32 = 0x0080_c600;
    /// Preferred order of 8-byte float registers.
    pub const REG_ORDER_FLOAT8: u32 = 0x0080_c650;
    /// Preferred order of 16-byte XMM registers.
    pub const REG_ORDER_XMM16: u32 = 0x0080_c6a0;
    /// Preferred order of 8-byte XMM registers.
    pub const REG_ORDER_XMM8: u32 = 0x0080_c6f0;
    /// Callee-saved GPR order, first group: `rbx, rdi, rsi, rbp`.
    pub const REG_ORDER_INT_LOW: u32 = 0x008b_8a20;
    /// Callee-saved GPR order, second group: `r14, r15, r12, r13`.
    pub const REG_ORDER_INT_HIGH: u32 = 0x008b_8a40;
}

/// Static functions `c2.pdb` leaves unnamed, known by the role traces confirmed. Setup and doctor
/// check each is a `.pdata` function start, so an entry hook lands on a real prologue.
pub const UNNAMED_ENTRY_POINTS: &[(&str, u32)] = &[
    ("NColCanRecalc", ncolor::CAN_RECALC),
    ("NColProcessCandidate", ncolor::PROCESS_CANDIDATE),
    (
        "NColProcessCandidateRegion",
        ncolor::PROCESS_CANDIDATE_REGION,
    ),
    ("NColFoldAwayRegion", ncolor::FOLD_AWAY_REGION),
    (
        "NColDetectDuplicateSpills",
        ncolor::dds::DETECT_DUPLICATE_SPILLS,
    ),
    ("NColSubsumption", ncolor::SUBSUMPTION),
];

/// Function entry points whose `c2.pdb` public name must match, checked by setup and doctor so a
/// wrong RVA can never silently hook the wrong function. Names are the plain qualified names
/// decoded from the decorated public symbol at each RVA.
pub const ENTRY_POINTS: &[(&str, u32)] = &[
    ("Schedule", scheduler::SCHEDULE),
    (
        "SchComputeStaticPriority",
        scheduler::COMPUTE_STATIC_PRIORITY,
    ),
    ("SchSchedGraph", scheduler::SCHED_GRAPH),
    ("SchSelectInstrs", scheduler::SELECT_INSTRS),
    ("SchAddToReadyList", scheduler::ADD_TO_READY_LIST),
    ("SchRemoveFromReadyList", scheduler::REMOVE_FROM_READY_LIST),
    ("SchmdDepIsBreakable", scheduler::DEP_IS_BREAKABLE),
    ("DagBuildGraph", scheduler::DAG_BUILD_GRAPH),
    ("DagMakeDep", scheduler::DAG_MAKE_DEP),
    ("DagRemoveDep", scheduler::DAG_REMOVE_DEP),
    ("NColor", ncolor::NCOLOR),
    ("NColMdGetPrefRegOrder", ncolor::GET_PREF_REG_ORDER),
    ("NColTryFoldUses", ncolor::TRY_FOLD_USES),
    ("NColMdInsertCandStore", ncolor::INSERT_CAND_STORE),
    ("NColMdInsertCandLoad", ncolor::INSERT_CAND_LOAD),
    ("GrgNewGlobreg", ncolor::GRG_NEW_GLOBREG),
    (
        "StackPack::ColorStackElements",
        stackpack::COLOR_STACK_ELEMENTS,
    ),
    ("StackPack::colorElemental", stackpack::COLOR_ELEMENTAL),
    ("MdmCalculateFrameInfo", stackpack::CALCULATE_FRAME_INFO),
    ("allotemp", stackpack::ALLOTEMP),
    ("SSAOptimizer::SimplifyFloatCmp", fpfast::SIMPLIFY_FLOAT_CMP),
    (
        "SSAOptimizer::SimplifyMultiUserInstruction",
        fpfast::SIMPLIFY_MULTI_USER,
    ),
    ("EncEmitFunc", emission::ENC_EMIT_FUNC),
    ("LiPrintInstr", emission::LI_PRINT_INSTR),
];
