//! Agent `audit` tool: one part of the structural diff of the last compiled candidate
//! against the game (regions, calls, frame, opcodes, constants, or Kuna), within a size cap.

use std::sync::Arc;

use crate::engines::binary::object_file::ObjectFile;
use crate::engines::binary::orig_image::OrigImage;
use crate::systems::function_diff::{
    self, AUDIT_PARTS, RegionSpec, WindowRequest, target_from_object,
};
use rebyte_core::number_text;
use rebyte_core::units as recipe;

/// Most characters one `audit` reply returns.
pub(in crate::systems::agent_session) const MAX_AUDIT_CHARS: usize = 6_000;

/// Every part name the tool accepts (the audit's parts plus `kuna`).
pub(in crate::systems::agent_session) fn audit_parts() -> Vec<&'static str> {
    let mut parts = AUDIT_PARTS.to_vec();
    parts.push("kuna");
    parts
}

fn capped(text: String) -> String {
    if text.chars().count() <= MAX_AUDIT_CHARS {
        return text;
    }
    format!(
        "{}\n... (cut at {MAX_AUDIT_CHARS} chars; ask for one `region` to narrow it)",
        number_text::head(&text, MAX_AUDIT_CHARS)
    )
}

/// Runs `audit` on the last compiled candidate (`coff`, its object bytes `obj`).
#[allow(clippy::too_many_arguments)]
pub(in crate::systems::agent_session) fn tool_audit(
    image: &Arc<OrigImage>,
    unit: &recipe::UnitFile,
    address: u64,
    size: u64,
    coff: Option<&ObjectFile>,
    obj: Option<&Arc<[u8]>>,
    part: &str,
    region: Option<usize>,
) -> String {
    let (Some(coff), Some(obj)) = (coff, obj) else {
        return "`audit`: no compiled candidate yet — run `check` first.".to_string();
    };
    let class_name = (!unit.free()).then(|| unit.name.clone());
    let Some(target) = target_from_object(
        image.clone(),
        address,
        size as usize,
        format!("{}/{}", unit.area, unit.stem),
        class_name,
        coff.clone(),
        obj.clone(),
    ) else {
        return format!("`audit`: FUN_{address:x} is not in the last compiled object.");
    };
    let analysis = function_diff::analyze(&target, &RegionSpec::Auto);
    let text = match (part, region) {
        ("kuna", _) => match function_diff::kuna_report(
            address,
            target.class_name.as_deref(),
            &target.obj_bytes,
            &analysis,
            region,
        ) {
            Ok(report) => function_diff::kuna_text(&report),
            Err(err) => format!("`audit` kuna failed: {err}"),
        },
        ("regions", Some(k)) => {
            let report = function_diff::fn_report(
                &target,
                &analysis,
                WindowRequest {
                    region: Some(k),
                    ..WindowRequest::default()
                },
            );
            function_diff::fn_text(&report)
        }
        _ => {
            let report = function_diff::audit_report(&target, &analysis);
            function_diff::audit_part_text(&report, part).unwrap_or_else(|| {
                format!(
                    "`audit`: unknown part `{part}` (valid: {})",
                    audit_parts().join(", ")
                )
            })
        }
    };
    capped(text)
}
