//! Static RTTI miners: transitive inheritance closure (`rtti_inheritance`) and exact enclosing
//! C++ method signatures parsed from backtick-quoted lambda/local-class descriptors (`rtti_lambdas`).

use std::collections::{HashMap, HashSet, VecDeque};

use rusqlite::{Connection, params};

use super::rows::GhidraBuildStats;
use crate::error::Result;

/// Splits a comma-separated `direct_bases` string at top-level commas (outside `<...>`).
pub(crate) fn parse_direct_bases(raw: &str) -> Vec<String> {
    let mut bases = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in raw.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let item = raw[start..idx].trim();
                if !item.is_empty() {
                    bases.push(item.to_string());
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    let tail = raw[start..].trim();
    if !tail.is_empty() {
        bases.push(tail.to_string());
    }
    bases
}

/// Computes transitive RTTI inheritance pairs `(class_name, ancestor_name, depth)` and extracts
/// exact C++ enclosing method signatures from lambda/local-class RTTI descriptors.
pub(crate) fn mine_rtti_tables(tx: &Connection, stats: &mut GhidraBuildStats) -> Result<()> {
    let mut direct: HashMap<String, Vec<String>> = HashMap::new();
    let mut all_classes: Vec<String> = Vec::new();
    {
        let mut stmt = tx.prepare("SELECT class_name, direct_bases FROM rtti_classes")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let class_name: String = r.get(0)?;
            let raw_bases: String = r.get(1)?;
            let bases = parse_direct_bases(&raw_bases);
            all_classes.push(class_name.clone());
            direct.insert(class_name, bases);
        }
    }

    // 1. Transitive inheritance closure via BFS per class.
    {
        let mut ins_inh = tx.prepare(
            "INSERT OR IGNORE INTO rtti_inheritance (class_name, ancestor_name, depth)
             VALUES (?1, ?2, ?3)",
        )?;
        for class_name in &all_classes {
            let mut visited: HashSet<String> = HashSet::new();
            visited.insert(class_name.clone());
            let mut queue: VecDeque<(String, u32)> = VecDeque::new();
            if let Some(bases) = direct.get(class_name) {
                for base in bases {
                    if visited.insert(base.clone()) {
                        queue.push_back((base.clone(), 1));
                    }
                }
            }
            while let Some((anc, depth)) = queue.pop_front() {
                let inserted = ins_inh.execute(params![class_name, anc, i64::from(depth)])?;
                if inserted > 0 {
                    stats.rtti_inheritance += 1;
                }
                if depth < 32
                    && let Some(parents) = direct.get(&anc)
                {
                    for parent in parents {
                        if visited.insert(parent.clone()) {
                            queue.push_back((parent.clone(), depth + 1));
                        }
                    }
                }
            }
        }
    }

    // 2. Parse enclosing C++ signatures from backtick-quoted RTTI lambda/local-class names.
    {
        let mut ins_lam = tx.prepare(
            "INSERT OR REPLACE INTO rtti_lambdas
             (lambda_class, enclosing_sig, enclosing_class, is_const, is_template)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for class_name in &all_classes {
            if let Some(parsed) = parse_rtti_lambda_descriptor(class_name) {
                ins_lam.execute(params![
                    class_name,
                    parsed.enclosing_sig,
                    parsed.enclosing_class,
                    i64::from(parsed.is_const),
                    i64::from(parsed.is_template),
                ])?;
                stats.rtti_lambdas += 1;
            }
        }
    }
    Ok(())
}

pub(crate) struct ParsedLambdaDescriptor {
    pub(crate) enclosing_sig: String,
    pub(crate) enclosing_class: String,
    pub(crate) is_const: bool,
    pub(crate) is_template: bool,
}

/// Extracts the normalized C++ enclosing method signature from a Ghidra-demangled RTTI lambda or
/// local-class name, e.g.:
/// ``ForEachCrewF<`public:_void___cdecl_EntityDynamicSimulation::Simulate(void)___ptr64'::`12'::<lambda_1>_>``
/// -> `public: void EntityDynamicSimulation::Simulate(void)`, owner `EntityDynamicSimulation`.
pub(crate) fn parse_rtti_lambda_descriptor(class_name: &str) -> Option<ParsedLambdaDescriptor> {
    let start = class_name.find('`')?;
    let rest = &class_name[start + 1..];
    let end = rest.find("':")?;
    let raw_sig = &rest[..end];
    if !raw_sig.contains('(') || !raw_sig.contains(')') {
        return None;
    }
    // Normalize Ghidra's `_`-encoded spaces and MSVC x64 pointer/calling-convention noise.
    let cleaned = raw_sig
        .replace("___ptr64", "")
        .replace("__ptr64", "")
        .replace("___cdecl_", " ")
        .replace("__cdecl_", " ")
        .replace("___cdecl", "")
        .replace("__cdecl", "")
        .replace(":_", ": ")
        .replace(")_const", ") const")
        .replace("_const_", " const ")
        .replace("_const&", " const&")
        .replace("_const*", " const*");
    let normalized = normalize_sig_spaces(&cleaned);
    let is_const = normalized.ends_with("const") || raw_sig.contains(")_const");
    let is_template = normalized.contains('<') && normalized.contains('>');
    let enclosing_class = extract_enclosing_class(&normalized);
    Some(ParsedLambdaDescriptor {
        enclosing_sig: normalized,
        enclosing_class,
        is_const,
        is_template,
    })
}

fn normalize_sig_spaces(raw: &str) -> String {
    // Only split `_` after C++ keywords/specifiers when preceded by a token boundary so
    // identifiers such as `point_2d` or `double_click` are never mangled.
    const STRIP_PREFIXES: &[&str] = &["class_", "struct_", "enum_"];
    const SPACE_KEYWORDS: &[&str] = &[
        "virtual_",
        "static_",
        "const_",
        "void_",
        "bool_",
        "int_",
        "float_",
        "double_",
        "char_",
        "unsigned_",
        "signed_",
        "long_",
        "short_",
    ];
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let at_boundary = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if at_boundary {
            if let Some(kw) = STRIP_PREFIXES.iter().find(|k| raw[i..].starts_with(**k)) {
                i += kw.len();
                continue;
            }
            if let Some(kw) = SPACE_KEYWORDS.iter().find(|k| raw[i..].starts_with(**k)) {
                out.push_str(&kw[..kw.len() - 1]);
                out.push(' ');
                i += kw.len();
                continue;
            }
        }
        let ch = raw[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extract_enclosing_class(sig: &str) -> String {
    let before_paren = sig.split('(').next().unwrap_or(sig).trim();
    let fn_part = before_paren.rsplit(' ').next().unwrap_or(before_paren);
    if let Some((owner, _method)) = fn_part.rsplit_once("::") {
        owner.trim().to_string()
    } else {
        String::new()
    }
}
