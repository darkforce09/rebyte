//! Interactive inspection of top-ranked similar verified functions for `inspect similar`.

use std::collections::HashMap;
use std::path::Path;

use rebyte_storage::Database;

use super::ranked_retrieval::retrieve_ranked;
use super::structural_features::{
    EMBEDDING_DIM, EMBEDDING_MODELS, RankedExample, RankingMode, TOP_K_EXAMPLES,
};
use super::verified_corpus::read_embedding_meta;
use crate::engines::binary::disasm;
use crate::engines::ghidra_data::{self, GhidraFn};
use rebyte_core::db_access as store;
use rebyte_core::job_context::emit_stdout;

/// Loads byte size, Ghidra pseudo-C, and disassembly listing for one query function address.
pub(super) fn load_query_context(
    address: u64,
    export_map: &HashMap<u64, GhidraFn>,
) -> Result<(u64, String, String), crate::Error> {
    let size = export_map.get(&address).map(|f| f.bytes).unwrap_or(0);
    let pseudo = ghidra_data::pseudo_c(address)?;
    if pseudo == "(no pseudo-C)" {
        return Err(crate::Error::Service(format!(
            "no pseudo-C found in ghidra.db for {address:#x}"
        )));
    }
    let listing = if size > 0 {
        ghidra_data::orig_image()
            .ok()
            .and_then(|img| disasm::listing(&img, address, size as usize).ok())
            .map(|(text, _)| text)
            .unwrap_or_default()
    } else {
        String::new()
    };
    Ok((size, pseudo, listing))
}

/// Prints side-by-side Top-5 and selected Top-2 (`min_score = 0.45` and `0.70`) for
/// `rebyte inspect similar <0x14...> [--compare-ranking]`.
pub fn inspect_similar_cmd(
    root: &Path,
    address: u64,
    compare_ranking: bool,
    json: bool,
) -> Result<(), crate::Error> {
    let export_map = ghidra_data::ghidra_functions()?;
    let (size, pseudo, listing) = load_query_context(address, &export_map)?;
    let modes: &[RankingMode] = if compare_ranking {
        &[
            RankingMode::Prefilter75_25,
            RankingMode::FullCorpus75_25,
            RankingMode::FullCorpus65_35,
        ]
    } else {
        &[RankingMode::FullCorpus75_25]
    };
    let db_path = store::db_path_for(root);
    let (model, dim, stored_count) = if db_path.is_file() {
        let db = Database::open_ro(&db_path)?;
        let (m, d) = read_embedding_meta(&db);
        let cnt = db.embeddings().count(Some(&m), Some(d)).unwrap_or(0);
        (m, d, cnt)
    } else {
        (EMBEDDING_MODELS[0].to_string(), EMBEDDING_DIM, 0)
    };

    let mut mode_rows = Vec::new();
    for &mode in modes {
        let ranked = retrieve_ranked(address, size, &pseudo, &listing, mode, 5);
        let items: Vec<RankedExample> = ranked.into_iter().map(|(r, _)| r).collect();
        mode_rows.push((mode, items));
    }

    if json {
        let payload = serde_json::json!({
            "address": format!("{address:#x}"),
            "bytes": size,
            "model": model,
            "dim": dim,
            "stored_embeddings": stored_count,
            "top_k": TOP_K_EXAMPLES,
            "min_scores": [0.45, 0.70],
            "modes": mode_rows.iter().map(|(m, items)| {
                serde_json::json!({
                    "mode": m.label(),
                    "top5": items,
                    "selected_045": items.iter().take(TOP_K_EXAMPLES).filter(|r| r.score >= 0.45).collect::<Vec<_>>(),
                    "selected_070": items.iter().take(TOP_K_EXAMPLES).filter(|r| r.score >= 0.70).collect::<Vec<_>>(),
                })
            }).collect::<Vec<_>>(),
        });
        emit_stdout(serde_json::to_string_pretty(&payload).unwrap_or_default());
        return Ok(());
    }

    emit_stdout(format!(
        "Similar verified functions for {address:#x} ({size} B) [model={model}, dim={dim}, stored_vectors={stored_count}]"
    ));
    for (mode, items) in &mode_rows {
        emit_stdout(format!("\n=== {} ===", mode.label()));
        for (i, item) in items.iter().enumerate() {
            let pick = if i < TOP_K_EXAMPLES && item.score >= 0.70 {
                " [TOP2 >=0.70]"
            } else if i < TOP_K_EXAMPLES && item.score >= 0.45 {
                " [TOP2 >=0.45]"
            } else {
                ""
            };
            emit_stdout(format!(
                "  #{}: {:#x} {:24} ({:>4} B) score={:.4} (cos={}, struct={:.4}){pick}",
                i + 1,
                item.address,
                item.unit_name,
                item.size,
                item.score,
                item.cosine
                    .map(|c| format!("{c:.4}"))
                    .unwrap_or_else(|| "-".to_string()),
                item.structural,
            ));
        }
    }
    Ok(())
}
