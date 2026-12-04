//! Variant specification parsing and deterministic target dataset loading for `rebyte trial`.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use rebyte_core::config::ContextSpec;
use rebyte_core::units::{self as recipe, FunctionState};
use rebyte_core::{db_access as store, workspace as paths};

use crate::engines::binary::orig_image::OrigImage;
use crate::engines::ghidra_data::orig_image;
use crate::engines::llm::catalog::ModelRef;
use crate::systems::model_loop::function_listing;

/// Default model used by `rebyte trial` when neither `--model` nor `model:...` is set.
pub const DEFAULT_TRIAL_MODEL: &str = "agy/gemini-4-hydrogen:low";

/// One A/B benchmark configuration variant.
#[derive(Debug, Clone, PartialEq)]
pub struct VariantSpec {
    pub name: String,
    pub model: ModelRef,
    pub tries: u64,
    pub context: ContextSpec,
}

/// One resolved benchmark function target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialTarget {
    pub address: u64,
    pub bytes: u64,
    pub area: String,
    pub stem: String,
    pub unit_name: String,
    pub state: String,
}

/// Parses one `--variant` spec (`name` or `name=k:v,k:v,...`).
pub fn parse_variant(
    raw: &str,
    default_model: ModelRef,
    default_tries: u64,
) -> Result<VariantSpec, crate::Error> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(crate::Error::Service(
            "empty --variant specification".to_string(),
        ));
    }
    let (name_raw, kv_part) = match trimmed.split_once('=') {
        Some((n, rest)) => (n.trim(), Some(rest.trim())),
        None => (trimmed, None),
    };
    if name_raw.is_empty()
        || !name_raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(crate::Error::Service(format!(
            "invalid variant name `{name_raw}` (use [A-Za-z0-9._-])"
        )));
    }
    let mut model = default_model;
    let mut tries = default_tries;
    let mut context = match name_raw {
        "t3_large_fn" => ContextSpec::t3_large_fn(),
        _ => ContextSpec::default(),
    };

    if let Some(pairs) = kv_part
        && !pairs.is_empty()
    {
        for item in pairs.split(',') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            let Some((key, val)) = item.split_once(':') else {
                return Err(crate::Error::Service(format!(
                    "variant `{name_raw}`: expected `key:value`, got `{item}`"
                )));
            };
            let key = key.trim();
            let val = val.trim();
            match key {
                "profile" => match val {
                    "kuna_full" => context = ContextSpec::default(),
                    "t3_large_fn" => context = ContextSpec::t3_large_fn(),
                    other => {
                        return Err(crate::Error::Service(format!(
                            "variant `{name_raw}`: unknown profile `{other}` (valid: kuna_full, t3_large_fn)"
                        )));
                    }
                },
                "pseudoc" => {
                    if !matches!(val, "kuna" | "ghidra" | "both") {
                        return Err(crate::Error::Service(format!(
                            "variant `{name_raw}`: pseudoc must be kuna, ghidra, or both (got `{val}`)"
                        )));
                    }
                    context.pseudoc_source = val.to_string();
                }
                "obj_diff" => context.kuna_obj_diff = parse_bool_toggle(name_raw, key, val)?,
                "examples" => context.examples = parse_bool_toggle(name_raw, key, val)?,
                "arity" => context.arity_census = parse_bool_toggle(name_raw, key, val)?,
                "insights" => context.compiler_insights = parse_bool_toggle(name_raw, key, val)?,
                "skeleton_split" => context.skeleton_split = parse_bool_toggle(name_raw, key, val)?,
                "loop_collapse" => context.loop_collapse = parse_bool_toggle(name_raw, key, val)?,
                "eh_skeleton" => context.eh_skeleton = parse_bool_toggle(name_raw, key, val)?,
                "inlined_helpers" => {
                    context.inlined_helpers = parse_bool_toggle(name_raw, key, val)?
                }
                "checkpoint_feedback" => {
                    context.checkpoint_feedback = parse_bool_toggle(name_raw, key, val)?
                }
                "model" => model = ModelRef::parse(val)?,
                "tries" => {
                    tries = val.parse::<u64>().map_err(|_| {
                        crate::Error::Service(format!(
                            "variant `{name_raw}`: invalid tries `{val}`"
                        ))
                    })?;
                    if tries == 0 {
                        return Err(crate::Error::Service(format!(
                            "variant `{name_raw}`: tries must be >= 1"
                        )));
                    }
                }
                other => {
                    return Err(crate::Error::Service(format!(
                        "variant `{name_raw}`: unknown key `{other}` (valid: profile, pseudoc, obj_diff, examples, arity, insights, skeleton_split, loop_collapse, eh_skeleton, inlined_helpers, checkpoint_feedback, model, tries)"
                    )));
                }
            }
        }
    }

    Ok(VariantSpec {
        name: name_raw.to_string(),
        model,
        tries,
        context,
    })
}

fn parse_bool_toggle(variant: &str, key: &str, val: &str) -> Result<bool, crate::Error> {
    match val {
        "on" | "true" | "1" => Ok(true),
        "off" | "false" | "0" => Ok(false),
        _ => Err(crate::Error::Service(format!(
            "variant `{variant}`: `{key}` expects on/off or true/false (got `{val}`)"
        ))),
    }
}

/// Parses newline/comma/whitespace-delimited hex addresses from a `--suite` file (`#` comments ignored).
pub fn parse_suite_text(text: &str) -> Result<Vec<u64>, crate::Error> {
    let mut addrs = Vec::new();
    let mut seen = BTreeSet::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        for tok in line.split(|c: char| c.is_whitespace() || c == ',') {
            let tok = tok.trim();
            if tok.is_empty() {
                continue;
            }
            let hex = tok
                .strip_prefix("0x")
                .or_else(|| tok.strip_prefix("0X"))
                .unwrap_or(tok);
            let va = u64::from_str_radix(hex, 16).map_err(|_| {
                crate::Error::Service(format!(
                    "suite line {}: invalid hex address `{tok}`",
                    idx + 1
                ))
            })?;
            if seen.insert(va) {
                addrs.push(va);
            }
        }
    }
    Ok(addrs)
}

/// Deterministically selects `sample_n` targets stratified across byte-size buckets (`<64`,
/// `64..256`, `256..512`, `512..1024`, `1024+`) in round-robin order.
pub(super) fn stratify_sample(candidates: &[TrialTarget], sample_n: usize) -> Vec<TrialTarget> {
    if sample_n == 0 || candidates.is_empty() {
        return Vec::new();
    }
    let mut buckets: [Vec<TrialTarget>; 5] = Default::default();
    for item in candidates {
        let idx = match item.bytes {
            0..64 => 0,
            64..256 => 1,
            256..512 => 2,
            512..1024 => 3,
            _ => 4,
        };
        buckets[idx].push(item.clone());
    }
    for bucket in &mut buckets {
        bucket.sort_by_key(|t| (t.bytes, t.address));
    }
    let mut picked = Vec::with_capacity(sample_n.min(candidates.len()));
    let mut offsets = [0usize; 5];
    while picked.len() < sample_n {
        let mut progressed = false;
        for b in 0..5 {
            if picked.len() >= sample_n {
                break;
            }
            if offsets[b] < buckets[b].len() {
                picked.push(buckets[b][offsets[b]].clone());
                offsets[b] += 1;
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }
    picked
}

/// Resolves target functions from explicit `--fn` addresses, `--suite` file, or stratified `--sample`.
pub(super) fn resolve_targets(
    root: &Path,
    explicit_fns: &[u64],
    suite_path: Option<&Path>,
    sample: Option<usize>,
    area_filter: Option<&str>,
    include_states: &[FunctionState],
) -> Result<Vec<TrialTarget>, crate::Error> {
    let (db, worktree) = store::open_ro_fresh(root)?;
    let mut requested_vas: Vec<u64> = Vec::new();
    let mut seen = BTreeSet::new();
    for &va in explicit_fns {
        if seen.insert(va) {
            requested_vas.push(va);
        }
    }
    if let Some(path) = suite_path {
        let text = paths::read_text(path)?;
        for va in parse_suite_text(&text)? {
            if seen.insert(va) {
                requested_vas.push(va);
            }
        }
    }

    if !requested_vas.is_empty() {
        let mut out = Vec::with_capacity(requested_vas.len());
        for va in requested_vas {
            let Some((area, stem, row)) = db.units().find_function(&worktree, va)? else {
                return Err(crate::Error::Service(format!(
                    "trial target {va:#x} not found in worktree `{worktree}`"
                )));
            };
            let unit_name = db
                .units()
                .load_doc(&worktree, &area, &stem)?
                .map(|u| u.class_name)
                .unwrap_or_else(|| stem.clone());
            out.push(TrialTarget {
                address: va,
                bytes: row.bytes,
                area,
                stem,
                unit_name,
                state: row.state.as_str().to_string(),
            });
        }
        return Ok(out);
    }

    let sample_n = sample.unwrap_or(10);
    let wanted: BTreeSet<&str> = include_states.iter().map(|s| s.as_str()).collect();
    let docs = db.units().load_all_docs(&worktree, area_filter)?;
    let mut pool = Vec::new();
    for doc in docs {
        for row in doc.rows {
            if row.bytes == 0 || !wanted.contains(row.state.as_str()) {
                continue;
            }
            pool.push(TrialTarget {
                address: row.address,
                bytes: row.bytes,
                area: doc.area.clone(),
                stem: doc.stem.clone(),
                unit_name: doc.class_name.clone(),
                state: row.state.as_str().to_string(),
            });
        }
    }
    let sampled = stratify_sample(&pool, sample_n);
    if sampled.is_empty() {
        return Err(crate::Error::Service(
            "no matching functions found for trial sample".to_string(),
        ));
    }
    Ok(sampled)
}

/// Strips any existing `// ---- 0x<address>` section from `source` so A/B runs on `review`
/// or `done` functions remain completely leak-free.
pub(super) fn strip_target_section(source: &str, address: u64) -> String {
    let marker = format!("// ---- {address:#x}");
    if !source.contains(&marker) {
        return source.to_string();
    }
    let mut kept = Vec::new();
    let mut skipping = false;
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("// ---- 0x") {
            skipping = trimmed == marker || trimmed.starts_with(&format!("{marker} "));
        }
        if !skipping {
            kept.push(line);
        }
    }
    let mut joined = kept.join("\n");
    if source.ends_with('\n') && !joined.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

/// Immutable baseline inputs captured once before running any variant so every variant sees
/// byte-identical starting headers, source files, and listings.
pub(super) struct TargetSnapshot {
    pub(super) target: TrialTarget,
    pub(super) unit: recipe::UnitFile,
    pub(super) raw_header: String,
    pub(super) raw_source: String,
    pub(super) listing: String,
    pub(super) references: Vec<u64>,
    pub(super) settled: Vec<u64>,
    pub(super) image: Arc<OrigImage>,
}

/// Captures immutable snapshots for every target, stripping any existing section for the target
/// VA from `raw_source` so benchmarking `review` or `done` targets never leaks the prior body.
pub(super) fn load_snapshots(
    root: &Path,
    targets: &[TrialTarget],
) -> Result<Vec<TargetSnapshot>, crate::Error> {
    let image = orig_image()?;
    let mut out = Vec::with_capacity(targets.len());
    for target in targets {
        let unit = recipe::load_unit(&target.area, &target.stem)?;
        let header_name = format!("{}/{}.h", unit.area, unit.stem);
        let relative = format!("src/{}/{}.cpp", unit.area, unit.stem);
        let source_path = unit.source_path(root);
        let raw_source_disk = if source_path.exists() {
            paths::read_text(&source_path)?
        } else {
            format!("#include \"{header_name}\"\n")
        };
        let raw_source = strip_target_section(&raw_source_disk, target.address);
        let header_path = unit.header_path(root);
        let raw_header = if header_path.exists() {
            paths::read_text(&header_path)?
        } else {
            format!(
                "// {} and the types its functions use.\n#pragma once\n#include \"engine/engine.h\"\n",
                unit.name
            )
        };
        let (listing, references) = function_listing(&image, target.address, target.bytes)?;
        let settled: Vec<u64> = unit
            .rows
            .iter()
            .filter(|row| row.source == relative && row.address != target.address)
            .map(|row| row.address)
            .collect();
        out.push(TargetSnapshot {
            target: target.clone(),
            unit,
            raw_header,
            raw_source,
            listing,
            references,
            settled,
            image: Arc::clone(&image),
        });
    }
    Ok(out)
}
