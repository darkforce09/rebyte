//! `NColor`, the 14.43 x64 register allocator, and its duplicate-spill pass (RVAs and offsets).
//!
//! Names come from `c2.pdb` publics where it has them. Static helpers it leaves unnamed are named
//! by the role live traces confirmed (listed in `UNNAMED_ENTRY_POINTS`).

/// `NColor(FUNC*)`: allocator driver.
pub const NCOLOR: u32 = 0x0002_aa18;
/// `NColFoldTooCheap`.
pub const FOLD_TOO_CHEAP: u32 = 0x0002_472c;
/// `NColMdIsFoldableDef`.
pub const IS_FOLDABLE_DEF: u32 = 0x0002_4f90;
/// `NColCanRecalc(lifetime, tupNum)`.
pub const CAN_RECALC: u32 = 0x0002_2bf8;
/// Interference check called by `NColCanRecalc` (memory and symbol aliasing).
pub const CAN_RECALC_INTERFERENCE: u32 = 0x0002_2eec;
/// Definition check called by `NColCanRecalc`.
pub const CAN_RECALC_DEF_CHECK: u32 = 0x000f_2ba4;
/// `MscAvoidGlobalRefetching`.
pub const AVOID_GLOBAL_REFETCHING: u32 = 0x0002_2ea8;
/// `MdmDefCost`.
pub const DEF_COST: u32 = 0x0002_3280;
/// `NColMdNoFoldBenefit`.
pub const NO_FOLD_BENEFIT: u32 = 0x0002_bb80;
/// `NColPrioritizeCandidates`.
pub const PRIORITIZE_CANDIDATES: u32 = 0x002a_f944;
/// `NColProcessCandidate(lifetime)`: one candidate, in priority order.
pub const PROCESS_CANDIDATE: u32 = 0x0002_a158;
/// `NColProcessCandidateRegion`.
pub const PROCESS_CANDIDATE_REGION: u32 = 0x0002_9610;
/// `NColDeterminePhysregAvail`.
pub const DETERMINE_PHYSREG_AVAIL: u32 = 0x0005_18dc;
/// `NColMdGetRegOrder`.
pub const GET_REG_ORDER: u32 = 0x0012_cb9c;
/// `NColMdGetPrefRegOrder`: used callee-saved registers first, then volatiles, then the
/// unused callee-saved registers in table order.
pub const GET_PREF_REG_ORDER: u32 = 0x0012_cdc0;
/// `NColBenefitOfUsesInRange`.
pub const BENEFIT_OF_USES_IN_RANGE: u32 = 0x000f_a630;
/// `NColFoldAwayRegion(region, lifetime, defTuple)`.
pub const FOLD_AWAY_REGION: u32 = 0x0002_e544;
/// `NColSeparateProcessedRegion`.
pub const SEPARATE_PROCESSED_REGION: u32 = 0x000f_8eac;
/// `NColCalcFixupCodeForLifetime`.
pub const CALC_FIXUP_CODE: u32 = 0x0002_af58;
/// `NColUpdateRegisterUsage`.
pub const UPDATE_REGISTER_USAGE: u32 = 0x0002_a88c;
/// `NColPostspill`.
pub const POSTSPILL: u32 = 0x0026_2c10;
/// `NColRewriteCandidate`.
pub const REWRITE_CANDIDATE: u32 = 0x000e_1f68;
/// `NColTryFoldUses(region, lifetime)`.
pub const TRY_FOLD_USES: u32 = 0x002d_b030;
/// `NColMdCanReplaceCandWithMem`.
pub const CAN_REPLACE_WITH_MEM: u32 = 0x0002_cba4;
/// `NColMdInsertCandStore(tuple, sym, regSym)`: inserts a spill store.
pub const INSERT_CAND_STORE: u32 = 0x001d_b414;
/// `NColMdInsertCandLoad(tuple, sym, regSym)`: inserts a reload.
pub const INSERT_CAND_LOAD: u32 = 0x001d_b520;
/// `NColSinkStores`.
pub const SINK_STORES: u32 = 0x0032_ff8c;
/// `NColSubsumption`: merges lifetimes before coloring.
pub const SUBSUMPTION: u32 = 0x0002_7450;
/// `NColCombineLifetimes(kept, absorbed)`: one merge of two lifetimes.
pub const COMBINE_LIFETIMES: u32 = 0x002a_2140;
/// Interference test consulted by subsumption.
pub const SUBSUMPTION_INTERFERENCE: u32 = 0x002d_8750;
/// `GrgNewGlobreg`: creates a global register candidate (constant hoisting).
pub const GRG_NEW_GLOBREG: u32 = 0x0019_e1a4;

/// `NColDetectDuplicateSpills`: renames spilled constants back to their `.rdata` source.
pub mod dds {
    /// Pass entry.
    pub const DETECT_DUPLICATE_SPILLS: u32 = 0x002a_c8a8;
    /// Scans tuples and assigns one bit per candidate pair.
    pub const SCAN_AND_ASSIGN_BITS: u32 = 0x002a_c9a8;
    /// Inside the bit loop: `ebp` holds `1 << k`, or 0 once 32 bits are used.
    pub const BIT_LOOP: u32 = 0x002a_cb0b;
    /// Cold block reached when the 32-bit mask overflows; truncates the rest of the list.
    pub const TRUNCATE_32: u32 = 0x0046_9a45;
    /// Start of the cold function holding [`TRUNCATE_32`].
    pub const TRUNCATE_BLOCK: u32 = 0x0046_9a2e;
    /// Checks whether a load and a store form a candidate pair.
    pub const IS_CANDIDATE_PAIR: u32 = 0x002a_cc24;
    /// Rewrites uses of a renamed candidate.
    pub const RENAME_CANDIDATES: u32 = 0x002a_d014;
    /// The rename point inside [`RENAME_CANDIDATES`].
    pub const RENAME_POINT: u32 = 0x002a_d0a4;
    /// Returns a symbol's assigned bits.
    pub const GET_SYM_BITS: u32 = 0x002a_c85c;
    /// Head of the LIFO candidate list, relative to the thread data.
    pub const LIST_HEAD_THREAD_DATA: u32 = 0x12a48;
    /// Number of candidates one pass can rename.
    pub const MASK_BITS: u32 = 32;
}

/// Thread-data offsets the allocator reads.
pub mod tls {
    /// Lifetime array base.
    pub const LIFETIMES: u32 = 0x12a70;
    /// Tuple number to block map.
    pub const TUP_TO_BLOCK: u32 = 0x12a90;
    /// Tuple number to tuple pointer map.
    pub const TUP_TO_PTR: u32 = 0x12a98;
    /// Candidate count.
    pub const CANDIDATE_COUNT: u32 = 0x12b50;
    /// Register symbol array.
    pub const REG_SYMS: u32 = 0x159a8;
}

/// Size of one lifetime record.
pub const LIFETIME_STRIDE: u32 = 0xf8;
/// Size of one register symbol record.
pub const REG_SYM_STRIDE: u32 = 0xa8;

/// Lifetime (candidate) field offsets.
pub mod lifetime {
    /// Symbol pointer.
    pub const SYM: u32 = 0x8;
    /// Definition tuple numbers (list).
    pub const DEFS: u32 = 0x28;
    /// Use tuple numbers (list).
    pub const USES: u32 = 0x30;
    /// Preferred register symbol.
    pub const PREF_REG: u32 = 0xc8;
    /// First tuple number of the span.
    pub const FIRST_TUPLE: u32 = 0xd8;
    /// Last tuple number of the span.
    pub const LAST_TUPLE: u32 = 0xdc;
    /// Priority (i32).
    pub const PRIORITY: u32 = 0xe0;
    /// Final flags.
    pub const FLAGS: u32 = 0xe4;
    /// A u32 the subsumption probe logs beside each merge (meaning not yet confirmed).
    pub const SUBSUMPTION_WORD: u32 = 0xe8;
}

/// Region (a candidate's colored sub-range) field offsets.
pub mod region {
    /// Assigned physical register symbol.
    pub const PHYSREG: u32 = 0x38;
    /// First tuple number.
    pub const FIRST_TUPLE: u32 = 0x48;
    /// Last tuple number.
    pub const LAST_TUPLE: u32 = 0x4c;
    /// First allocated tuple number.
    pub const ALLOC_FIRST: u32 = 0x50;
    /// Last allocated tuple number.
    pub const ALLOC_LAST: u32 = 0x54;
    /// Net benefit (i32).
    pub const NET_BENEFIT: u32 = 0x58;
}

/// Symbol field offsets.
pub mod sym {
    /// Symbol type word.
    pub const TYPE: u32 = 0x0;
    /// Symbol number.
    pub const NUM: u32 = 0x4;
    /// Pointer to the symbol's source record (whose `+0x18` is the name).
    pub const SOURCE: u32 = 0x8;
    /// Kind byte.
    pub const KIND: u32 = 0x10;
    /// Name pointer inside the source record.
    pub const NAME: u32 = 0x18;
}

/// Tuple field offsets used by the allocator probes.
pub mod tuple {
    /// Opcode number (u32), an index into the opcode-name table.
    pub const OPCODE: u32 = 0x8;
    /// First source operand leaf.
    pub const SRC0: u32 = 0x48;
    /// Destination operand leaf.
    pub const DST: u32 = 0x50;
}

/// Decision points inside [`SUBSUMPTION`] (one iteration per copy between lifetimes `A` and `B`).
pub mod subsumption {
    /// `mov eax, [B + 0xe8]` before the word equality test (`rbx` = A, `r13` = B, `r12d` = tuple).
    pub const WORD_COMPARE: u32 = 0x0002_75a8;
    /// `test al, al` after `interference(A, B, tuple, 1)`.
    pub const AFTER_FIRST_TEST: u32 = 0x0002_75cf;
    /// `test al, al` after `interference(B, A, 0, 1)`.
    pub const AFTER_SECOND_TEST: u32 = 0x0002_75eb;
    /// `mov rcx, rdi` right before `NColCombineLifetimes(A, B)` (`rdi` = A, `r9` = B).
    pub const BEFORE_MERGE: u32 = 0x0002_766d;
}
