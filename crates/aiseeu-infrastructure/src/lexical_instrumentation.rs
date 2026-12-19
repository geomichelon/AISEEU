//! SPDX-License-Identifier: Apache-2.0
//! Conservative lexical adapters for additional languages. Not AST parsers,
//! provider resolution, span analysis or runtime evidence.

use aiseeu_application::{code::full_oid, instrumentation::MAX_SITES};
use aiseeu_domain::{EvidenceError, InvocationHint, SourceLanguage, valid_relative_path};
use std::collections::BTreeMap;

pub const MAX_SOURCE_BYTES: usize = 256 * 1024;
const MAX_TOKENS: usize = 100_000;
type Rule = (&'static str, &'static [&'static str]);

const PYTHON: &[Rule] = &[
    (
        "chat.completions.create",
        &[".", "chat", ".", "completions", ".", "create", "("],
    ),
    ("responses.create", &[".", "responses", ".", "create", "("]),
    ("messages.create", &[".", "messages", ".", "create", "("]),
    ("images.generate", &[".", "images", ".", "generate", "("]),
    ("generate_content", &[".", "generate_content", "("]),
    (
        "generate_content_async",
        &[".", "generate_content_async", "("],
    ),
    ("generate_images", &[".", "generate_images", "("]),
    ("replicate.run", &["replicate", ".", "run", "("]),
    (
        "predictions.create",
        &[".", "predictions", ".", "create", "("],
    ),
];
const SCRIPT: &[Rule] = &[
    (
        "chat.completions.create",
        &[".", "chat", ".", "completions", ".", "create", "("],
    ),
    ("responses.create", &[".", "responses", ".", "create", "("]),
    ("messages.create", &[".", "messages", ".", "create", "("]),
    ("images.generate", &[".", "images", ".", "generate", "("]),
    ("generateContent", &[".", "generateContent", "("]),
    ("generateImages", &[".", "generateImages", "("]),
    ("replicate.run", &["replicate", ".", "run", "("]),
    (
        "predictions.create",
        &[".", "predictions", ".", "create", "("],
    ),
];
const JAVA: &[Rule] = &[
    (
        "chat().completions().create",
        &[
            ".",
            "chat",
            "(",
            ")",
            ".",
            "completions",
            "(",
            ")",
            ".",
            "create",
            "(",
        ],
    ),
    (
        "responses().create",
        &[".", "responses", "(", ")", ".", "create", "("],
    ),
    (
        "messages().create",
        &[".", "messages", "(", ")", ".", "create", "("],
    ),
    ("generateContent", &[".", "generateContent", "("]),
    ("generateContentAsync", &[".", "generateContentAsync", "("]),
    ("generateImages", &[".", "generateImages", "("]),
    ("createChatCompletion", &[".", "createChatCompletion", "("]),
];
const SWIFT: &[Rule] = &[
    ("generateContent", &[".", "generateContent", "("]),
    ("generateImages", &[".", "generateImages", "("]),
    ("createChatCompletion", &[".", "createChatCompletion", "("]),
    (
        "chat.completions.create",
        &[".", "chat", ".", "completions", ".", "create", "("],
    ),
    ("responses.create", &[".", "responses", ".", "create", "("]),
];
const CSHARP: &[Rule] = &[
    ("CompleteChat", &[".", "CompleteChat", "("]),
    ("CompleteChatAsync", &[".", "CompleteChatAsync", "("]),
    (
        "CompleteChatStreaming",
        &[".", "CompleteChatStreaming", "("],
    ),
    (
        "CompleteChatStreamingAsync",
        &[".", "CompleteChatStreamingAsync", "("],
    ),
    ("GenerateContent", &[".", "GenerateContent", "("]),
    ("GenerateContentAsync", &[".", "GenerateContentAsync", "("]),
    ("GenerateImage", &[".", "GenerateImage", "("]),
    ("GenerateImageAsync", &[".", "GenerateImageAsync", "("]),
    (
        "Messages.CreateAsync",
        &[".", "Messages", ".", "CreateAsync", "("],
    ),
];

#[derive(Clone, Copy)]
struct Token<'a> {
    value: &'a str,
    line: u32,
}

fn invalid() -> EvidenceError {
    EvidenceError::Invalid("unsupported or malformed lexical source")
}

fn script(language: SourceLanguage) -> bool {
    matches!(
        language,
        SourceLanguage::TypeScript | SourceLanguage::JavaScript
    )
}

fn identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')
}

/// Consume a quoted literal. Interpolations that could contain nested code
/// fail closed; raw literal bodies and comments never become selector tokens.
fn quoted(
    bytes: &[u8],
    start: usize,
    line: &mut u32,
    language: SourceLanguage,
    verbatim: bool,
) -> Result<usize, EvidenceError> {
    let quote = bytes[start];
    let triple = bytes.get(start..start + 3).is_some_and(|s| s == [quote; 3]);
    if triple && language == SourceLanguage::CSharp {
        return Err(invalid());
    }
    let width = if triple
        && matches!(
            language,
            SourceLanguage::Python | SourceLanguage::Java | SourceLanguage::Swift
        ) {
        3
    } else {
        1
    };
    let mut i = start + width;
    while i < bytes.len() {
        let byte = bytes[i];
        if script(language) && quote == b'`' && bytes.get(i..i + 2) == Some(b"${") {
            return Err(invalid());
        }
        if byte == quote {
            if verbatim && bytes.get(i + 1) == Some(&quote) {
                i += 2;
                continue;
            }
            if width == 1 || bytes.get(i..i + width).is_some_and(|s| s == [quote; 3]) {
                return Ok(i + width);
            }
        }
        if byte == b'\\' && !verbatim {
            let next = *bytes.get(i + 1).ok_or_else(invalid)?;
            if language == SourceLanguage::Swift && next == b'(' {
                return Err(invalid());
            }
            if next == b'\n' {
                *line += 1;
            }
            i += 2;
            continue;
        }
        if byte == b'\n' {
            if width == 1 && quote != b'`' && !verbatim {
                return Err(invalid());
            }
            *line += 1;
        }
        i += 1;
    }
    Err(invalid())
}

fn tokens(code: &str, language: SourceLanguage) -> Result<Vec<Token<'_>>, EvidenceError> {
    let bytes = code.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut line = 1u32;
    while i < bytes.len() {
        if out.len() >= MAX_TOKENS {
            return Err(EvidenceError::Invalid("lexical token limit"));
        }
        let ch = bytes[i];
        let next = bytes.get(i + 1).copied();
        if ch == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if ch.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let python = language == SourceLanguage::Python;
        if (python && ch == b'#') || (!python && ch == b'/' && next == Some(b'/')) {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if !python && ch == b'/' && next == Some(b'*') {
            i += 2;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if language == SourceLanguage::Swift && bytes.get(i..i + 2) == Some(b"/*") {
                    depth += 1;
                    i += 2;
                } else if bytes.get(i..i + 2) == Some(b"*/") {
                    depth -= 1;
                    i += 2;
                } else {
                    if bytes[i] == b'\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
            if depth != 0 {
                return Err(invalid());
            }
            continue;
        }
        // Slash can introduce a regex in JS/TS/Swift. Without a grammar,
        // refuse ambiguous files instead of scanning a regex as source.
        if ch == b'/' && (script(language) || language == SourceLanguage::Swift) {
            return Err(invalid());
        }
        if language == SourceLanguage::Java && ch == b'\\' && next == Some(b'u') {
            return Err(invalid());
        }
        if language == SourceLanguage::Swift && ch == b'#' && matches!(next, Some(b'#' | b'"')) {
            return Err(invalid());
        }
        if language == SourceLanguage::CSharp
            && ((ch == b'$' && matches!(next, Some(b'"' | b'@' | b'$')))
                || (ch == b'@' && next == Some(b'$')))
        {
            return Err(invalid());
        }
        let verbatim = language == SourceLanguage::CSharp && ch == b'@' && next == Some(b'"');
        if matches!(ch, b'\'' | b'"') || (script(language) && ch == b'`') || verbatim {
            let original = line;
            if python && i > 0 {
                let mut p = i;
                while p > 0 && identifier_byte(bytes[p - 1]) {
                    p -= 1;
                }
                if matches!(code[p..i].to_ascii_lowercase().as_str(), "f" | "fr" | "rf") {
                    return Err(invalid());
                }
            }
            i = quoted(
                bytes,
                i + if verbatim { 1 } else { 0 },
                &mut line,
                language,
                verbatim,
            )?;
            out.push(Token {
                value: "",
                line: original,
            });
            continue;
        }
        if identifier_byte(ch) {
            let start = i;
            i += 1;
            while i < bytes.len() && identifier_byte(bytes[i]) {
                i += 1;
            }
            out.push(Token {
                value: &code[start..i],
                line,
            });
            continue;
        }
        let value = match ch {
            b'.' => ".",
            b'(' => "(",
            b')' => ")",
            _ => "",
        };
        out.push(Token { value, line });
        i += 1;
    }
    Ok(out)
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
        return Err(EvidenceError::Invalid("lexical source selection"));
    }
    let rules = match language {
        SourceLanguage::Go => return Err(EvidenceError::Invalid("use Go structural adapter")),
        SourceLanguage::Python => PYTHON,
        SourceLanguage::TypeScript | SourceLanguage::JavaScript => SCRIPT,
        SourceLanguage::Java => JAVA,
        SourceLanguage::Swift => SWIFT,
        SourceLanguage::CSharp => CSHARP,
    };
    let tokens = tokens(code, language)?;
    let mut sites = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.value != "(" {
            continue;
        }
        let matching = rules.iter().find(|(_, parts)| {
            i + 1 >= parts.len()
                && tokens[i + 1 - parts.len()..=i]
                    .iter()
                    .zip(parts.iter())
                    .all(|(word, part)| word.value == *part && word.line == token.line)
        });
        if let Some((selector, _)) = matching {
            if sites.len() >= MAX_SITES {
                return Err(EvidenceError::Invalid("instrumentation site limit"));
            }
            sites.push(InvocationHint {
                language,
                relative_path: path.into(),
                blob: blob.into(),
                line: token.line,
                method: (*selector).into(),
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
    let mut counts = BTreeMap::new();
    for site in &sites {
        *counts.entry(site.line).or_insert(0usize) += 1;
    }
    for site in &mut sites {
        site.same_line_calls = counts[&site.line];
    }
    Ok(sites)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOB: &str = "1111111111111111111111111111111111111111";

    #[test]
    fn finds_supported_selectors_in_each_language() {
        for (path, code, expected) in [
            (
                "gateway.py",
                "client.chat.completions.create(model=x)",
                "chat.completions.create",
            ),
            (
                "gateway.ts",
                "await client.responses.create({model})",
                "responses.create",
            ),
            (
                "gateway.js",
                "await client.messages.create({model})",
                "messages.create",
            ),
            (
                "gateway.java",
                "client.chat().completions().create(params);",
                "chat().completions().create",
            ),
            (
                "gateway.swift",
                "try await model.generateContent(input)",
                "generateContent",
            ),
            (
                "gateway.cs",
                "await client.CompleteChatAsync(messages);",
                "CompleteChatAsync",
            ),
        ] {
            let language = SourceLanguage::from_path(path).unwrap();
            let rows = inspect(language, path, BLOB, code).unwrap();
            assert_eq!(rows.len(), 1, "{path}");
            assert_eq!(rows[0].language, language);
            assert_eq!(rows[0].method, expected);
            assert_eq!(rows[0].line, 1);
            assert!(rows[0].callsite.is_none());
        }
    }

    #[test]
    fn excludes_strings_comments_and_generic_create() {
        for (path, code) in [
            (
                "a.py",
                "# client.responses.create(x)\ns = '''client.responses.create(x)'''\nobj.create(x)",
            ),
            (
                "a.ts",
                "// client.responses.create(x)\nconst s = `client.responses.create(x)`; obj.create(x)",
            ),
            (
                "a.java",
                "/* client.generateContent(x) */ String s = \"client.generateContent(x)\";",
            ),
            (
                "a.swift",
                "/* /* nested */ model.generateContent(x) */ let s = \"model.generateContent(x)\"",
            ),
            (
                "a.cs",
                "/* client.CompleteChat(x) */ var s = @\"client.CompleteChat(x)\";",
            ),
        ] {
            let language = SourceLanguage::from_path(path).unwrap();
            assert!(
                inspect(language, path, BLOB, code).unwrap().is_empty(),
                "{path}"
            );
        }
    }

    #[test]
    fn ambiguous_literals_fail_closed() {
        for (path, code) in [
            ("a.py", "f\"{client.responses.create(x)}\""),
            ("a.ts", "`${client.responses.create(x)}`"),
            ("a.js", "/client.responses.create(x)/"),
            ("a.swift", "#\"model.generateContent(x)\"#"),
            ("a.cs", "$\"{client.CompleteChat(x)}\""),
            ("a.java", "\"missing end"),
        ] {
            assert!(
                inspect(SourceLanguage::from_path(path).unwrap(), path, BLOB, code).is_err(),
                "{path}"
            );
        }
    }
}
