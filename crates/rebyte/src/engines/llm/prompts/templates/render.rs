//! Placeholder substitution and static/dynamic prompt splitting for system-prompt caching.

/// Replaces every `{name}` placeholder in `template` in a single pass so substituted
/// values containing `{other}` are never re-expanded and literal JSON `{...}` stays verbatim.
pub fn render(template: &str, values: &[(&str, &str)]) -> String {
    let extra: usize = values.iter().map(|(_, v)| v.len()).sum();
    let mut out = String::with_capacity(template.len() + extra);
    let bytes = template.as_bytes();
    let mut chunk_start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            let mut j = i + 1;
            let mut matched: Option<&str> = None;
            while j < bytes.len() {
                match bytes[j] {
                    b'}' => {
                        let key = &template[i + 1..j];
                        if let Some((_, val)) = values.iter().find(|(k, _)| *k == key) {
                            matched = Some(val);
                        }
                        break;
                    }
                    b'{' | b'\n' => break,
                    _ => j += 1,
                }
            }
            if let Some(val) = matched {
                out.push_str(&template[chunk_start..i]);
                out.push_str(val);
                i = j + 1;
                chunk_start = i;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&template[chunk_start..]);
    out
}

/// Splits a rendered `PAGE`, `HEADER_PAGE`, or `AGENT_PAGE` into an invariant
/// `(system_prompt, dynamic_user_body)` pair so callers can cache `# Rules` plus
/// `# engine/engine.h` in the system prompt across parallel workers.
pub fn split_for_system_cache(
    rendered: &str,
    is_agent: bool,
    base_system: &str,
) -> Option<(String, String)> {
    let marker = if is_agent {
        "\n# Class & Unit Context\n"
    } else if rendered.contains("\n# Class context\n") {
        "\n# Class context\n"
    } else if rendered.starts_with("# Rules\n") && rendered.contains("\n# Task\n") {
        "\n# Task\n"
    } else {
        return None;
    };
    let idx = rendered.find(marker)?;
    let static_prefix = rendered[..idx].trim_end();
    if static_prefix.is_empty() {
        return None;
    }
    let dynamic_body = rendered[idx + 1..].to_string();
    Some((format!("{base_system}\n\n{static_prefix}"), dynamic_body))
}
