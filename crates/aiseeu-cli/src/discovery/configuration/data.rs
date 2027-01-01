//! SPDX-License-Identifier: Apache-2.0
//! Small data-only language for the two reviewed declaration shapes.
use aiseeu_application::discovery::configuration::MAX_ENTRIES;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

const MAX_DEPTH: usize = 6;
const MAX_NODES: usize = 512;

fn key(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 48
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

// serde_json's Value keeps the last duplicate. Before deserializing, reject
// duplicate keys at every depth, escaped strings, excessive containers and
// large scalars. serde_json still verifies the complete JSON grammar.
pub(super) fn json(text: &str) -> Option<Value> {
    let mut stack: Vec<BTreeSet<&str>> = Vec::new();
    let mut nodes = 0;
    let mut bytes = text.as_bytes().iter().copied().enumerate().peekable();
    while let Some((i, b)) = bytes.next() {
        match b {
            b'{' | b'[' => {
                if stack.len() >= MAX_DEPTH {
                    return None;
                }
                stack.push(BTreeSet::new());
                nodes += 1;
            }
            b'}' | b']' => {
                stack.pop()?;
            }
            b'"' => {
                let end = loop {
                    let (j, n) = bytes.next()?;
                    if n == b'\\' || j - i > 193 {
                        return None;
                    }
                    if n == b'"' {
                        break j;
                    }
                };
                let name = &text[i + 1..end];
                while bytes.peek().is_some_and(|(_, b)| b.is_ascii_whitespace()) {
                    bytes.next();
                }
                if matches!(bytes.peek(), Some((_, b':')))
                    && (!key(name) || !stack.last_mut()?.insert(name))
                {
                    return None;
                }
                nodes += 1;
            }
            b',' => nodes += 1,
            _ => {}
        }
        if nodes > MAX_NODES {
            return None;
        }
    }
    if !stack.is_empty() {
        return None;
    }
    serde_json::from_str(text).ok()
}

fn scalar(s: &str) -> Option<Value> {
    let s = s.trim_matches(' ');
    let v = match s.as_bytes().first()? {
        b'"' => s.strip_prefix('"')?.strip_suffix('"')?,
        b'\'' => s.strip_prefix('\'')?.strip_suffix('\'')?,
        _ => {
            if matches!(
                s.to_ascii_lowercase().as_str(),
                "null" | "true" | "false" | "yes" | "no" | "on" | "off"
            ) {
                return None;
            }
            s
        }
    };
    if v.is_empty()
        || v.len() > 192
        || !v
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-/:".contains(&b))
        || v.ends_with(':')
    {
        return None;
    }
    Some(Value::String(v.into()))
}

fn insert(obj: &mut Map<String, Value>, name: &str, value: Value) -> Option<()> {
    if !key(name) || obj.insert(name.to_owned(), value).is_some() {
        return None;
    }
    Some(())
}

// No general-purpose YAML parser. An exact two-space block list with at
// most one subordinate mapping per field. No flow documents, escaping,
// alias/tag semantics, directives, includes, multiline values or expansion.
pub(super) fn yaml(text: &str) -> Option<Value> {
    if !text.is_ascii()
        || text.bytes().enumerate().any(|(i, b)| match b {
            b'\n' => false,
            b'\r' => text.as_bytes().get(i + 1) != Some(&b'\n'),
            _ => b.is_ascii_control(),
        })
    {
        return None;
    }
    let mut top = Map::new();
    let mut list: Option<&str> = None;
    let mut entries = Vec::<Value>::new();
    let mut nested = None;
    for (line_no, raw) in text.lines().enumerate() {
        if line_no >= MAX_NODES || raw.len() > 256 {
            return None;
        }
        let line = raw.trim_start_matches(' ');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let depth = raw.len() - line.len();
        let field = if depth == 2 {
            if entries.len() >= MAX_ENTRIES {
                return None;
            }
            entries.push(Value::Object(Map::new()));
            line.strip_prefix("- ")?
        } else {
            line
        };
        let (name, tail) = field.split_once(':')?;
        if !tail.is_empty() && !tail.starts_with(' ') {
            return None;
        }
        if depth == 0 {
            if list.is_some() {
                return None;
            }
            if matches!(name, "model_list" | "models") && tail.trim().is_empty() {
                list = Some(name);
            } else if name == "schema" {
                insert(&mut top, name, scalar(tail)?)?;
            } else {
                return None;
            }
            continue;
        }
        list?;
        let item = entries.last_mut()?.as_object_mut()?;
        match depth {
            2 | 4 => {
                nested = None;
                if matches!(name, "litellm_params" | "model_info") && tail.trim().is_empty() {
                    insert(item, name, Value::Object(Map::new()))?;
                    nested = Some(name);
                } else {
                    insert(item, name, scalar(tail)?)?;
                }
            }
            6 => insert(item.get_mut(nested?)?.as_object_mut()?, name, scalar(tail)?)?,
            _ => return None,
        }
    }
    insert(&mut top, list?, Value::Array(entries))?;
    Some(Value::Object(top))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_controls_even_inside_yaml_comments() {
        let clean = "model_list:\r\n  - model_name: chat\r\n    litellm_params:\r\n      model: openai/gpt-4o\r\n";
        assert!(yaml(clean).is_some());
        for control in ['\r', '\x0b', '\x0c', '\t', '\0', '\x7f'] {
            assert!(yaml(&format!("{clean}# comment{control}fallbacks: other\n")).is_none());
        }
    }

    #[test]
    fn duplicate_keys_depth_and_malformed_data_are_refused() {
        for s in [
            r#"{"models":[{"model":"x","model":"y"}]}"#,
            r#"{"model":"x","mo\u0064el":"y"}"#,
            r#"{"models":[],}"#,
            "[[[[[[[]]]]]]]",
        ] {
            assert!(json(s).is_none());
        }
        for s in [
            "models:\n  - model: value\n    model: again",
            "models:\n  - provider: !include secret",
            "models:\n  - provider: &one value",
            "models:\n  - provider: *one",
            "models:\n  - x: ${secret}",
            "models:\n  - x: |\n    ok: text",
            "models:\n - model: a",
            "---\nmodels:",
        ] {
            assert!(yaml(s).is_none())
        }
    }
}
