//! SPDX-License-Identifier: Apache-2.0
//! Bounded syntax-only review adapter. Provider identity and runtime binding are unknown.

use aiseeu_application::{code::full_oid, instrumentation::MAX_SITES};
use aiseeu_domain::{
    EvidenceError, InvocationHint, SourceLanguage, valid_identifier, valid_relative_path,
};
use std::collections::BTreeMap;
use tree_sitter::{Language, Node, Parser};

use crate::lexical_instrumentation::MAX_SOURCE_BYTES;

const MAX_NODES: usize = 100_000;

fn grammar(language: SourceLanguage) -> Result<Language, EvidenceError> {
    Ok(match language {
        SourceLanguage::Python => tree_sitter_python::LANGUAGE.into(),
        SourceLanguage::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        SourceLanguage::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
        SourceLanguage::Java => tree_sitter_java::LANGUAGE.into(),
        SourceLanguage::Swift => tree_sitter_swift::LANGUAGE.into(),
        SourceLanguage::CSharp => tree_sitter_c_sharp::LANGUAGE.into(),
        SourceLanguage::Go => return Err(EvidenceError::Invalid("use Go adapter")),
    })
}

fn selector(language: SourceLanguage, callee: &str) -> Option<&'static str> {
    let candidates: &[&str] = match language {
        SourceLanguage::Python => &[
            "chat.completions.create",
            "responses.create",
            "messages.create",
            "images.generate",
            "generate_content",
            "generate_images",
            "predictions.create",
        ],
        SourceLanguage::TypeScript | SourceLanguage::JavaScript => &[
            "chat.completions.create",
            "responses.create",
            "messages.create",
            "images.generate",
            "generateContent",
            "generateImages",
            "predictions.create",
        ],
        SourceLanguage::Java => &[
            "chat().completions().create",
            "responses().create",
            "messages().create",
            "generateContent",
            "generateContentAsync",
            "generateImages",
            "createChatCompletion",
        ],
        SourceLanguage::Swift => &[
            "generateContent",
            "generateImages",
            "createChatCompletion",
            "chat.completions.create",
            "responses.create",
        ],
        SourceLanguage::CSharp => &[
            "CompleteChat",
            "CompleteChatAsync",
            "CompleteChatStreaming",
            "CompleteChatStreamingAsync",
            "GenerateContent",
            "GenerateContentAsync",
            "GenerateImage",
            "GenerateImageAsync",
            "Messages.CreateAsync",
        ],
        SourceLanguage::Go => &[],
    };
    let compact: String = callee
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    if matches!(
        language,
        SourceLanguage::Python | SourceLanguage::JavaScript | SourceLanguage::TypeScript
    ) && compact == "replicate.run"
    {
        return Some("replicate.run");
    }
    candidates.iter().copied().find(|name| {
        compact
            .strip_suffix(name)
            .is_some_and(|prefix| prefix.ends_with('.'))
    })
}

fn invocation<'a>(node: Node<'a>) -> Option<Node<'a>> {
    if !matches!(
        node.kind(),
        "call" | "call_expression" | "method_invocation" | "invocation_expression"
    ) {
        return None;
    }
    let mut cursor = node.walk();
    node.named_children(&mut cursor).find(|child| {
        matches!(
            child.kind(),
            "arguments" | "argument_list" | "call_suffix" | "value_arguments"
        )
    })
}

pub fn inspect(
    language: SourceLanguage,
    path: &str,
    blob: &str,
    code: &str,
) -> Result<Vec<InvocationHint>, EvidenceError> {
    if code.len() > MAX_SOURCE_BYTES
        || !valid_relative_path(path)
        || SourceLanguage::from_path(path) != Some(language)
        || !full_oid(blob)
    {
        return Err(EvidenceError::Invalid("structural source selection"));
    }
    let mut parser = Parser::new();
    parser
        .set_language(&grammar(language)?)
        .map_err(|_| EvidenceError::Invalid("grammar ABI"))?;
    let started = std::time::Instant::now();
    let mut expired =
        |_: &tree_sitter::ParseState| started.elapsed() >= std::time::Duration::from_secs(2);
    let tree = parser
        .parse_with_options(
            &mut |offset, _| code.as_bytes().get(offset..).unwrap_or_default(),
            None,
            Some(tree_sitter::ParseOptions::new().progress_callback(&mut expired)),
        )
        .ok_or(EvidenceError::Invalid("syntax parse"))?;
    let root = tree.root_node();
    if root.has_error() {
        return Err(EvidenceError::Invalid("invalid or unsupported syntax"));
    }
    let mut stack = vec![root];
    let mut visited = 0usize;
    let mut sites = Vec::new();
    let mut markers = BTreeMap::new();
    while let Some(node) = stack.pop() {
        visited += 1;
        if visited > MAX_NODES || stack.len() > MAX_NODES {
            return Err(EvidenceError::Invalid("syntax node limit"));
        }
        if matches!(node.kind(), "comment" | "line_comment") {
            let prefix = if language == SourceLanguage::Python {
                "# aiseeu:callsite "
            } else {
                "// aiseeu:callsite "
            };
            let text = node
                .utf8_text(code.as_bytes())
                .map_err(|_| EvidenceError::Invalid("marker encoding"))?;
            if let Some(id) = text.strip_prefix(prefix) {
                let pos = node.start_position();
                let leading = code
                    .as_bytes()
                    .get(node.start_byte() - pos.column..node.start_byte())
                    .ok_or(EvidenceError::Invalid("marker position"))?;
                if !valid_identifier(id)
                    || !leading.iter().all(|b| matches!(b, b' ' | b'\t'))
                    || markers
                        .insert(id.to_owned(), (pos.row + 1) as u32)
                        .is_some()
                    || markers.len() > MAX_SITES
                {
                    return Err(EvidenceError::Invalid("invalid or duplicate source marker"));
                }
            }
        }
        if let Some(args) = invocation(node) {
            let prefix = code
                .get(node.start_byte()..args.start_byte())
                .ok_or(EvidenceError::Invalid("syntax encoding"))?;
            if let Some(method) = selector(language, prefix) {
                if sites.len() >= MAX_SITES {
                    return Err(EvidenceError::Invalid("instrumentation site limit"));
                }
                sites.push(InvocationHint {
                    language,
                    relative_path: path.into(),
                    blob: blob.into(),
                    line: (node.start_position().row + 1) as u32,
                    method: method.into(),
                    callsite: None,
                    same_line_calls: 0,
                    in_block: false,
                    loop_line: None,
                    timeout_line: None,
                    start_hint: false,
                    end_hint: false,
                    attributes_hint: false,
                    attribute_keys: Vec::new(),
                });
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    sites.sort_by_key(|site| site.line);
    let mut counts = BTreeMap::new();
    for site in &sites {
        *counts.entry(site.line).or_insert(0usize) += 1;
    }
    for site in &mut sites {
        site.same_line_calls = counts[&site.line];
    }
    for (id, line) in markers {
        let mut matches = sites.iter_mut().filter(|site| site.line == line + 1);
        let site = matches
            .next()
            .ok_or(EvidenceError::Invalid("unresolved source marker"))?;
        if site.same_line_calls != 1 || matches.next().is_some() || site.callsite.is_some() {
            return Err(EvidenceError::Invalid("ambiguous source marker"));
        }
        site.callsite = Some(id);
    }
    Ok(sites)
}

#[cfg(test)]
mod tests {
    use super::*;
    const BLOB: &str = "1111111111111111111111111111111111111111";

    #[test]
    fn parses_calls_not_literal_text_in_each_grammar() {
        for (path, source, method) in [
            (
                "a.py",
                "s = 'client.responses.create(x)'\nclient.responses.create(x)",
                "responses.create",
            ),
            (
                "a.ts",
                "const s = 'client.responses.create(x)';\nclient.responses.create(x);",
                "responses.create",
            ),
            (
                "a.js",
                "const s = /client.responses.create(x)/;\nclient.responses.create(x);",
                "responses.create",
            ),
            (
                "a.java",
                "class A { void f() { String s = \"client.generateContent(x)\"; client.generateContent(x); }}",
                "generateContent",
            ),
            (
                "a.swift",
                "let s = \"model.generateContent(x)\"\nmodel.generateContent(x)",
                "generateContent",
            ),
            (
                "a.cs",
                "class A { void F() { var s = \"client.CompleteChat(x)\"; client.CompleteChat(x); }}",
                "CompleteChat",
            ),
        ] {
            let sites = inspect(SourceLanguage::from_path(path).unwrap(), path, BLOB, source)
                .unwrap_or_else(|e| panic!("{path}: {e}"));
            assert_eq!(sites.len(), 1, "{path}");
            assert_eq!(sites[0].method, method);
            assert!(sites[0].callsite.is_none());
        }
    }

    #[test]
    fn explicit_marker_matches_unique_call_and_rejects_orphan() {
        for (path, code) in [
            (
                "a.py",
                "# aiseeu:callsite generate\nclient.responses.create(x)",
            ),
            (
                "a.js",
                "// aiseeu:callsite generate\nclient.responses.create(x);",
            ),
            (
                "a.ts",
                "// aiseeu:callsite generate\nclient.responses.create(x);",
            ),
            (
                "a.java",
                "class A { void f() {\n// aiseeu:callsite generate\nclient.generateContent(x); }}",
            ),
            (
                "a.swift",
                "// aiseeu:callsite generate\nmodel.generateContent(x)",
            ),
            (
                "a.cs",
                "class A { void F() {\n// aiseeu:callsite generate\nclient.CompleteChat(x); }}",
            ),
        ] {
            let sites =
                inspect(SourceLanguage::from_path(path).unwrap(), path, BLOB, code).unwrap();
            assert_eq!(sites[0].callsite.as_deref(), Some("generate"), "{path}");
        }
        assert!(
            inspect(
                SourceLanguage::Python,
                "a.py",
                BLOB,
                "# aiseeu:callsite generate\npass"
            )
            .is_err()
        );
        assert!(inspect(SourceLanguage::Python, "a.py", BLOB, "# aiseeu:callsite generate\nclient.responses.create(x)\n# aiseeu:callsite generate\nclient.responses.create(x)").is_err());
    }

    #[test]
    fn supports_multiline_and_rejects_parse_errors() {
        let sites = inspect(
            SourceLanguage::Python,
            "a.py",
            BLOB,
            "result = (client\n    .responses\n    .create(x))",
        )
        .unwrap();
        assert_eq!(sites.len(), 1);
        assert!(inspect(SourceLanguage::Python, "a.py", BLOB, "def (").is_err());
    }
}
