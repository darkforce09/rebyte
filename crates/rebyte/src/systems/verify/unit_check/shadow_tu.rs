//! Minimal single-function Shadow TU generator for fast trial compilation of large units.
//!
//! When an existing unit `.cpp` file exceeds `SHADOW_TU_MIN_BYTES`, trial drafts first compile
//! against a stripped Shadow TU containing only the unit's file-level preamble (`#include`s and
//! declarations before the first `// ---- 0x...` section) plus the target candidate function.
//!
//! **Soundness invariant:** Passing candidates MUST ALWAYS be recompiled inside the full real
//! unit `.cpp` and re-verified (`judge_coff` + `check_settled_siblings`) before committing.

use rebyte_core::config::env as env_cfg;

/// Minimum existing unit `.cpp` size (bytes) at which Shadow TU trial compilation activates.
pub const SHADOW_TU_MIN_BYTES: usize = 2_000;

/// Builds a minimal Shadow TU containing the unit preamble before the first `// ---- 0x`
/// section (plus any top-level `extern`/`typedef`/`using` declarations emitted inside earlier
/// sections that the candidate may rely on) followed by the candidate function block.
///
/// Returns `None` when disabled (`REBYTE_NO_SHADOW_TU=1`), when `raw_source` is small enough
/// to compile directly, or when no `// ---- 0x` section marker is present.
pub fn build_shadow_source(raw_source: &str, address: u64, candidate_code: &str) -> Option<String> {
    let disabled = env_cfg().no_shadow_tu
        || rebyte_core::workspace::root()
            .ok()
            .is_some_and(|root| rebyte_core::config::effective_no_shadow_tu(&root));
    if disabled || raw_source.len() < SHADOW_TU_MIN_BYTES {
        return None;
    }
    let first_section = raw_source.find("// ---- 0x")?;
    let preamble = raw_source[..first_section].trim_end();
    if preamble.is_empty() {
        return None;
    }

    // Preserve file-scope `extern ...;` declarations that appeared in earlier sibling sections
    // so the candidate does not suffer false `C2065` when relying on a unit-wide extern.
    let mut hoisted_externs: Vec<&str> = Vec::new();
    let mut seen_externs = std::collections::HashSet::new();
    let mut brace_depth = 0i32;
    for line in raw_source[first_section..].lines() {
        let trimmed = line.trim();
        let opens = trimmed.bytes().filter(|&b| b == b'{').count() as i32;
        let closes = trimmed.bytes().filter(|&b| b == b'}').count() as i32;
        if brace_depth == 0
            && trimmed.starts_with("extern ")
            && trimmed.ends_with(';')
            && !preamble.contains(trimmed)
            && !candidate_code.contains(trimmed)
            && seen_externs.insert(trimmed)
        {
            hoisted_externs.push(trimmed);
        }
        brace_depth = (brace_depth + opens - closes).max(0);
    }

    let mut out = String::with_capacity(preamble.len() + candidate_code.len() + 256);
    out.push_str(preamble);
    if !hoisted_externs.is_empty() {
        out.push('\n');
        for decl in hoisted_externs {
            out.push_str(decl);
            out.push('\n');
        }
    }
    out.push_str(&format!("\n// ---- {address:#x}\n{candidate_code}\n"));
    Some(out)
}
