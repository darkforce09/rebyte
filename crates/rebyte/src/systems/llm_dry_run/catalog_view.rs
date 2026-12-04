//! Text and JSON views of the compiled model catalog, one resolved profile, and one local
//! ladder.

use std::path::Path;

use serde_json::{Value, json};

use crate::engines::llm::catalog::{self, Ladder, LadderStep, ModelRef, ProviderId};

/// Providers, their models and efforts, and the local ladder names.
pub fn catalog_list() -> Result<String, crate::Error> {
    let pipeline = &catalog::active_pipeline()?;
    let mut out = String::from("providers:\n");
    for provider in ProviderId::ALL {
        let models = provider.models();
        if models.is_empty() {
            out.push_str(&format!("  {provider}  (no models)\n"));
            continue;
        }
        out.push_str(&format!("  {provider}\n"));
        for model in models {
            out.push_str(&format!(
                "    {provider}/{}  backend `{}`  efforts: {}\n",
                model.name,
                model.backend_id,
                model.effort_names().join(", ")
            ));
        }
    }
    out.push_str(&format!(
        "ladders (default: {}):\n",
        pipeline.default_ladder.as_deref().unwrap_or("none")
    ));
    if pipeline.ladders.is_empty() {
        out.push_str("  (none)\n");
    }
    for ladder in catalog::ladders(pipeline)? {
        out.push_str(&format!(
            "  {}  {} steps  agent {}\n",
            ladder.name,
            ladder.steps.len(),
            ladder.agent.model
        ));
    }
    Ok(out)
}

/// Resolved profile of `model_ref`, each field with the layer it came from.
pub fn catalog_show(model_ref: &str, as_json: bool) -> Result<String, crate::Error> {
    let model_ref = ModelRef::parse(model_ref)?;
    let (profile, sources) = catalog::resolve_with_sources(&model_ref);
    let fields = profile.field_sources(&sources);
    let hash = profile.sha256();
    if as_json {
        let report = json!({
            "model": model_ref.to_string(),
            "backend_model": model_ref.backend_model(),
            "profile_sha256": hash,
            "fields": fields,
        });
        return Ok(serde_json::to_string_pretty(&report).unwrap_or_default());
    }
    let width = fields
        .iter()
        .map(|field| field.name.len())
        .max()
        .unwrap_or(0);
    let mut out = format!(
        "model: {model_ref}\nbackend model: {}\nprofile sha256: {hash}\n",
        model_ref.backend_model()
    );
    for field in &fields {
        out.push_str(&format!(
            "  {:width$}  {:8}  {}\n",
            field.name,
            field.layer.as_str(),
            field.value
        ));
    }
    Ok(out)
}

/// The steps of `ladder` for a function of `size` bytes (every step when `size` is `None`),
/// its header and agent stages and its switches.
pub fn ladder_view(ladder: &Ladder, size: Option<u64>, as_json: bool) -> String {
    let steps: Vec<&LadderStep> = match size {
        Some(size) => ladder.steps_for_size(size),
        None => ladder.steps.iter().collect(),
    };
    if as_json {
        serde_json::to_string_pretty(&ladder_json(ladder, &steps, size)).unwrap_or_default()
    } else {
        ladder_text(ladder, &steps, size)
    }
}

fn bytes_text(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "none".to_string(), |bytes| bytes.to_string())
}

fn ladder_text(ladder: &Ladder, steps: &[&LadderStep], size: Option<u64>) -> String {
    let mut out = format!(
        "ladder: {}\nsize: {}\nsteps:\n",
        ladder.name,
        size.map_or_else(|| "any".to_string(), |size| format!("{size} B"))
    );
    if steps.is_empty() {
        out.push_str("  (none)\n");
    }
    for step in steps {
        out.push_str(&format!(
            "  {}  {}  backend `{}`  tries {}  min_bytes {}  max_bytes {}",
            step.stored_label,
            step.model,
            step.model.backend_model(),
            step.tries,
            bytes_text(step.min_bytes),
            bytes_text(step.max_bytes)
        ));
        if !step.samples.is_empty() {
            let samples: Vec<String> = step.samples.iter().map(ToString::to_string).collect();
            out.push_str(&format!("  samples {}", samples.join(", ")));
        }
        out.push('\n');
    }
    out.push_str(&format!(
        "header: {}  backend `{}`  tries {}\nagent: {}  backend `{}`  budget {}  park_on_exhaust {}\n",
        ladder.header.model,
        ladder.header.model.backend_model(),
        ladder.header.tries,
        ladder.agent.model,
        ladder.agent.model.backend_model(),
        ladder.agent.budget,
        ladder.agent.park_on_exhaust
    ));
    out.push_str(&format!(
        "pattern: enabled {}  clones {}\nchecks: auto_repair {}  shadow_tu {}  synth_header {}  nmrewrite {}\ncontext: pseudoc {}  kuna_obj_diff {}  examples {}  arity_census {}  compiler_insights {}\n",
        ladder.pattern.enabled,
        ladder.pattern.clones,
        ladder.checks.auto_repair,
        ladder.checks.shadow_tu,
        ladder.checks.synth_header,
        ladder.checks.nmrewrite,
        ladder.context.pseudoc_source,
        ladder.context.kuna_obj_diff,
        ladder.context.examples,
        ladder.context.arity_census,
        ladder.context.compiler_insights,
    ));
    out
}

fn model_json(model: &ModelRef) -> Value {
    json!({ "model": model.to_string(), "backend_model": model.backend_model() })
}

fn ladder_json(ladder: &Ladder, steps: &[&LadderStep], size: Option<u64>) -> Value {
    json!({
        "ladder": ladder.name,
        "size": size,
        "steps": steps.iter().map(|step| json!({
            "stored_label": step.stored_label,
            "model": step.model.to_string(),
            "backend_model": step.model.backend_model(),
            "tries": step.tries,
            "min_bytes": step.min_bytes,
            "max_bytes": step.max_bytes,
            "min_difficulty": step.min_difficulty,
            "max_difficulty": step.max_difficulty,
            "samples": step.samples.iter().map(model_json).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "header": {
            "model": ladder.header.model.to_string(),
            "backend_model": ladder.header.model.backend_model(),
            "tries": ladder.header.tries,
        },
        "agent": {
            "model": ladder.agent.model.to_string(),
            "backend_model": ladder.agent.model.backend_model(),
            "budget": ladder.agent.budget,
            "park_on_exhaust": ladder.agent.park_on_exhaust,
        },
        "pattern": ladder.pattern,
        "checks": ladder.checks,
        "context": ladder.context,
    })
}

/// Replaces this machine's `.rebyte/config/pipeline.json` from `file` and/or changes its
/// `default_ladder`, validating every ladder against the compiled catalog before saving.
pub fn set_ladders(
    file: Option<&Path>,
    default_ladder: Option<String>,
) -> Result<String, crate::Error> {
    let mut pipeline = match file {
        Some(path) => read_pipeline(path)?,
        None => catalog::active_pipeline()?,
    };
    if default_ladder.is_some() {
        pipeline.default_ladder = default_ladder;
    }
    save_checked_pipeline(&pipeline)
}

/// Overwrites this machine's `.rebyte/config/pipeline.json` with the compiled default ladders.
pub fn reset_ladders() -> Result<String, crate::Error> {
    save_checked_pipeline(&catalog::default_pipeline())
}

fn read_pipeline(path: &Path) -> Result<rebyte_core::config::PipelineConfig, crate::Error> {
    let text = std::fs::read_to_string(path).map_err(|source| crate::Error::Io {
        op: "reading",
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_str(&text)
        .map_err(|error| crate::Error::Service(format!("reading {}: {error}", path.display())))
}

fn save_checked_pipeline(
    pipeline: &rebyte_core::config::PipelineConfig,
) -> Result<String, crate::Error> {
    let ladders = catalog::ladders(pipeline)?;
    let default = catalog::ladder(pipeline, None)?;
    let root = rebyte_core::workspace::root()?;
    let path = rebyte_core::config::save_pipeline(&root, pipeline)?;
    Ok(format!(
        "wrote {} ({} ladders, default {})",
        path.display(),
        ladders.len(),
        default.name
    ))
}
