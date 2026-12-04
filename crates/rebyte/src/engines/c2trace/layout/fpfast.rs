//! The `/fp:fast` float-compare simplifier in the SSA optimizer (RVAs).
//!
//! `SSAOptimizer::SimplifyFloatCmp` folds `-x CMP c` into `x CMP' -c` only when the right-hand
//! operand is the constant: at the cold check it tests `rhs.kind == FCONST` and never the mirrored
//! `c CMP -x`. A negation with several users folds only if every user simplifies
//! (`SimplifyMultiUserInstruction`).

/// `SSAOptimizer::SimplifyFloatCmp`.
pub const SIMPLIFY_FLOAT_CMP: u32 = 0x0035_6024;
/// Cold body of [`SIMPLIFY_FLOAT_CMP`].
pub const SIMPLIFY_FLOAT_CMP_COLD: u32 = 0x004b_27fc;
/// The negation operand check inside the cold body.
pub const SIMPLIFY_FLOAT_CMP_NEG_CHECK: u32 = 0x004b_29d3;
/// Return of `IsProfitableReplacement` inside the cold body.
pub const SIMPLIFY_FLOAT_CMP_PROFITABLE_RET: u32 = 0x004b_29e9;
/// Return of `IsSafeReplacement` inside the cold body.
pub const SIMPLIFY_FLOAT_CMP_SAFE_RET: u32 = 0x004b_2a03;
/// The committed negation fold.
pub const SIMPLIFY_FLOAT_CMP_NEG_FOLD: u32 = 0x004b_2a0b;
/// The right-hand-operand-only constant test (`cmp byte ptr [rax+0xc], 8`).
pub const SIMPLIFY_FLOAT_CMP_RHS_CHECK: u32 = 0x004b_2964;
/// `SSAOptimizer::SimplifyFloatMathCmp`.
pub const SIMPLIFY_FLOAT_MATH_CMP: u32 = 0x0073_4a18;
/// `SSAOptimizer::SimplifyMultiUserInstruction`.
pub const SIMPLIFY_MULTI_USER: u32 = 0x0003_9388;
/// `SSAOptimizer::ValidateActualUsers`.
pub const VALIDATE_ACTUAL_USERS: u32 = 0x0003_8c00;
/// `SSAOptimizer::IsProfitableReplacement`.
pub const IS_PROFITABLE_REPLACEMENT: u32 = 0x0016_e2d8;
/// `SSAOptimizer::IsSafeReplacement`.
pub const IS_SAFE_REPLACEMENT: u32 = 0x004d_22e8;
/// `InstructionBuilder::Negate`.
pub const NEGATE: u32 = 0x0001_14d4;
/// Operand kind value of a float constant.
pub const KIND_FCONST: u8 = 8;
/// Opcode number of a negation.
pub const OP_NEG: u32 = 0x7da;
