//! SPDX-License-Identifier: Apache-2.0
//! Go syntax adapter. Scans only approved Git blobs; never executes source code.

mod git;

use aiseeu_application::code::{CodeSource, full_oid};
use aiseeu_domain::{
    CodeScan, EvidenceError, GoCandidate, Scope, valid_identifier, valid_relative_path,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use tree_sitter::{Node, Parser};

const MAX_FILES: usize = 16;
const MAX_BYTES: usize = 256 * 1024;
const MAX_NODES: usize = 100_000;
const MAX_MARKERS: usize = 1024;
const RULE_METHODS: &[&str] = &[
    "GenerateContent",
    "GenerateImage",
    "GenerateImages",
    "CreateChatCompletion",
    "ChatCompletion",
];

pub struct GitGoSource {
    root: PathBuf,
}

impl GitGoSource {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }
}

impl CodeSource for GitGoSource {
    fn scan(&self, scope: &Scope, files: &[String]) -> Result<CodeScan, EvidenceError> {
        scope.validate()?;
        if !full_oid(&scope.revision) || files.is_empty() || files.len() > MAX_FILES {
            return Err(EvidenceError::Invalid(
                "full commit ID and selected files required",
            ));
        }
        let mut selected = BTreeSet::new();
        for file in files {
            if !valid_relative_path(file)
                || !file.ends_with(".go")
                || !selected.insert(file.clone())
            {
                return Err(EvidenceError::Invalid("Go file selection"));
            }
        }
        git::verify_commit(&self.root, &scope.revision)?;
        let mut result = CodeScan {
            scope: scope.clone(),
            files: selected.into_iter().collect(),
            candidates: Vec::new(),
            unmarked_invocations: 0,
        };
        for file in &result.files {
            let (blob, text) = git::read_blob(&self.root, &scope.revision, file)?;
            let (mut candidates, unmarked) = scan_blob(file, &blob, &text)?;
            if result.candidates.len() + candidates.len() > MAX_MARKERS {
                return Err(EvidenceError::Invalid("scan marker limit"));
            }
            result.candidates.append(&mut candidates);
            result.unmarked_invocations += unmarked;
        }
        Ok(result)
    }
}

fn text<'a>(node: Node<'_>, code: &'a str) -> Result<&'a str, EvidenceError> {
    node.utf8_text(code.as_bytes())
        .map_err(|_| EvidenceError::Invalid("Go syntax encoding"))
}

fn enclosing_block(mut node: Node<'_>) -> Option<Node<'_>> {
    while let Some(parent) = node.parent() {
        if parent.kind() == "block" {
            return Some(parent);
        }
        if matches!(
            parent.kind(),
            "func_literal" | "function_declaration" | "method_declaration"
        ) {
            return None;
        }
        node = parent;
    }
    None
}

fn line(node: Node<'_>) -> u32 {
    (node.start_position().row + 1) as u32
}

fn loop_line(block: Node<'_>) -> Option<u32> {
    let parent = block.parent()?;
    if parent.kind() == "for_statement" && parent.child_by_field_name("body") == Some(block) {
        Some(line(parent))
    } else {
        None
    }
}

fn selector<'a>(
    node: Node<'_>,
    code: &'a str,
) -> Result<Option<(&'a str, &'a str)>, EvidenceError> {
    let Some(function) = node
        .child_by_field_name("function")
        .filter(|f| f.kind() == "selector_expression")
    else {
        return Ok(None);
    };
    let (Some(operand), Some(field)) = (
        function.child_by_field_name("operand"),
        function.child_by_field_name("field"),
    ) else {
        return Ok(None);
    };
    Ok(Some((text(operand, code)?, text(field, code)?)))
}

struct Call {
    method: String,
    line: u32,
    loop_line: Option<u32>,
}

struct Marker {
    callsite: String,
    line: u32,
    block: Option<usize>,
}

/// Pure parser for a single, already-authorized Go blob. Explicit marker must
/// be a standalone comment immediately before a supported selector call,
/// and share its nearest lexical block. No type/data-flow analysis.
fn scan_blob(
    path: &str,
    blob: &str,
    code: &str,
) -> Result<(Vec<GoCandidate>, usize), EvidenceError> {
    if code.len() > MAX_BYTES || !full_oid(blob) || !valid_relative_path(path) {
        return Err(EvidenceError::Invalid("Go blob"));
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .map_err(|_| EvidenceError::Invalid("Go parser"))?;
    parser.set_timeout_micros(2_000_000);
    let tree = parser
        .parse(code, None)
        .ok_or(EvidenceError::Invalid("Go parse timeout"))?;
    if tree.root_node().has_error() {
        return Err(EvidenceError::Invalid("Go syntax error"));
    }
    let mut stack = vec![tree.root_node()];
    let mut visited = 0;
    let mut markers = Vec::new();
    let mut calls: BTreeMap<(Option<usize>, u32), Vec<Call>> = BTreeMap::new();
    let mut timeouts: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
    while let Some(node) = stack.pop() {
        visited += 1;
        if visited > MAX_NODES {
            return Err(EvidenceError::Invalid("Go node limit"));
        }
        match node.kind() {
            "comment" => {
                if let Some(id) = text(node, code)?.strip_prefix("// aiseeu:callsite ") {
                    let start = node.start_byte();
                    let col = node.start_position().column;
                    if !valid_identifier(id)
                        || !code.as_bytes()[start - col..start]
                            .iter()
                            .all(|b| matches!(b, b' ' | b'\t'))
                    {
                        return Err(EvidenceError::Invalid("Go callsite marker"));
                    }
                    if markers.len() >= MAX_MARKERS {
                        return Err(EvidenceError::Invalid("scan marker limit"));
                    }
                    markers.push(Marker {
                        callsite: id.into(),
                        line: line(node),
                        block: enclosing_block(node).map(|b| b.id()),
                    });
                }
            }
            "call_expression" => {
                if let Some((operand, method)) = selector(node, code)? {
                    let block = enclosing_block(node);
                    if RULE_METHODS.contains(&method) {
                        calls
                            .entry((block.map(|b| b.id()), line(node)))
                            .or_default()
                            .push(Call {
                                method: method.into(),
                                line: line(node),
                                loop_line: block.and_then(loop_line),
                            });
                    } else if let Some(block) =
                        block.filter(|_| operand == "context" && method == "WithTimeout")
                    {
                        timeouts.entry(block.id()).or_default().push(line(node));
                    }
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
        if stack.len() > MAX_NODES {
            return Err(EvidenceError::Invalid("Go node limit"));
        }
    }
    markers.sort_by_key(|m| m.line);
    for rows in timeouts.values_mut() {
        rows.sort_unstable();
    }
    let mut linked = BTreeSet::new();
    let mut candidates = Vec::new();
    for marker in markers {
        let key = (marker.block, marker.line + 1);
        let matching = marker
            .block
            .and_then(|_| calls.get(&key))
            .filter(|v| v.len() == 1);
        let mut result = GoCandidate {
            callsite: marker.callsite,
            relative_path: path.into(),
            blob: blob.into(),
            marker_line: marker.line,
            method: None,
            invocation_line: None,
            loop_line: None,
            timeout_line: None,
        };
        if let Some(matching) = matching {
            let call = &matching[0];
            linked.insert(key);
            result.method = Some(call.method.clone());
            result.invocation_line = Some(call.line);
            result.loop_line = call.loop_line;
            if let (Some(loop_row), Some(rows)) = (
                call.loop_line,
                marker.block.and_then(|block| timeouts.get(&block)),
            ) {
                let prior = rows.partition_point(|r| *r < marker.line);
                if prior == 1 && rows[0] > loop_row {
                    result.timeout_line = Some(rows[0]);
                }
            }
        }
        candidates.push(result);
    }
    let count: usize = calls.values().map(Vec::len).sum();
    Ok((candidates, count - linked.len()))
}

#[cfg(test)]
mod tests;
