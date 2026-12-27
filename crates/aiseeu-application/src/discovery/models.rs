//! SPDX-License-Identifier: Apache-2.0
//! Bounded literal-reference hints, not language parsing, usage or a provider catalog.
//! Only reviewed known identifiers are returned; arbitrary strings never leave this scanner.

// Bound scanning to at most 16 MiB of source across large committed trees.
pub const MAX_FILES: usize = 256;
pub const MAX_FILE_BYTES: usize = 64 * 1024;
pub const MAX_REFERENCES: usize = 512;
const MAX_PER_FILE: usize = 32;

#[derive(Debug, PartialEq, Eq)]
pub struct ModelReference {
    pub provider: &'static str,
    pub model: &'static str,
    pub line: u32,
}

// Deliberately finite: an unfamiliar value may be a private identifier or a secret.
// This registry recognizes syntax only; membership does NOT establish availability.
const KNOWN: &[(&str, &[&str])] = &[
    (
        "openai",
        &[
            "gpt-3.5-turbo",
            "gpt-4",
            "gpt-4-turbo",
            "gpt-4o",
            "gpt-4o-mini",
            "gpt-4.1",
            "gpt-4.1-mini",
            "gpt-4.1-nano",
            "gpt-5",
            "gpt-5-mini",
            "gpt-5-nano",
            "gpt-5.1",
            "gpt-5.2",
            "o1",
            "o1-mini",
            "o3",
            "o3-mini",
            "o4-mini",
            "text-embedding-3-small",
            "text-embedding-3-large",
            "gpt-image-1",
            "gpt-image-1-mini",
            "gpt-image-1.5",
            "dall-e-3",
            "whisper-1",
            "gpt-4o-transcribe",
            "gpt-4o-mini-transcribe",
            "gpt-4o-mini-tts",
            "sora-2",
            "sora-2-pro",
        ],
    ),
    (
        "anthropic",
        &[
            "claude-3-haiku-20240307",
            "claude-3-5-sonnet-20241022",
            "claude-3-5-haiku-20241022",
            "claude-3-7-sonnet-20250219",
            "claude-sonnet-4-20250514",
            "claude-opus-4-20250514",
            "claude-sonnet-4-5",
            "claude-sonnet-4-5-20250929",
            "claude-haiku-4-5",
            "claude-haiku-4-5-20251001",
            "claude-opus-4-5",
            "claude-opus-4-5-20251101",
            "claude-opus-4-6",
            "claude-sonnet-4-6",
        ],
    ),
    (
        "google",
        &[
            "gemini-2.0-flash",
            "gemini-2.0-flash-lite",
            "gemini-2.5-pro",
            "gemini-2.5-flash",
            "gemini-2.5-flash-lite",
            "gemini-2.5-flash-image",
            "gemini-3-pro-preview",
            "gemini-3-flash-preview",
            "gemini-3-pro-image-preview",
            "gemini-3.1-pro-preview",
            "gemini-3.1-flash-image-preview",
            "gemini-3.1-flash-lite-preview",
            "imagen-3.0-generate-001",
            "imagen-4.0-generate-001",
            "imagen-4.0-fast-generate-001",
            "imagen-4.0-ultra-generate-001",
            "veo-3.0-generate-001",
            "veo-3.0-fast-generate-001",
            "veo-3.1-generate-preview",
            "veo-3.1-fast-generate-preview",
            "gemini-embedding-001",
            "text-embedding-004",
        ],
    ),
    (
        "replicate",
        &[
            "black-forest-labs/flux-schnell",
            "black-forest-labs/flux-dev",
            "black-forest-labs/flux-1.1-pro",
            "black-forest-labs/flux-kontext-pro",
            "black-forest-labs/flux-kontext-max",
            "stability-ai/sdxl",
        ],
    ),
    (
        "mistral",
        &[
            "mistral-large-latest",
            "mistral-small-latest",
            "codestral-latest",
        ],
    ),
    ("deepseek", &["deepseek-chat", "deepseek-reasoner"]),
    (
        "cohere",
        &["command-r", "command-r-plus", "embed-english-v3.0"],
    ),
];

pub fn known(value: &str) -> Option<(&'static str, &'static str)> {
    for &(provider, models) in KNOWN {
        if let Some(&model) = models.iter().find(|&&model| model == value) {
            return Some((provider, model));
        }
    }
    None
}

pub fn language(path: &str) -> Option<&'static str> {
    match path.rsplit_once('.')?.1 {
        "go" => Some("go"),
        "py" => Some("python"),
        "ts" | "tsx" | "mts" | "cts" => Some("typescript"),
        "js" | "jsx" | "mjs" | "cjs" => Some("javascript"),
        "rs" => Some("rust"),
        "java" => Some("java"),
        "swift" => Some("swift"),
        "cs" => Some("csharp"),
        _ => None,
    }
}

pub fn excluded(path: &str) -> bool {
    path.split('/').any(|part| {
        matches!(
            part,
            ".aiseeu"
                | ".git"
                | "node_modules"
                | "vendor"
                | "target"
                | "dist"
                | "build"
                | ".venv"
                | "venv"
                | "__pycache__"
                | ".next"
        )
    })
}

/// Prefer likely production model/gateway paths, followed by other source.
pub fn path_priority(path: &str) -> (bool, bool) {
    let lower = path.to_ascii_lowercase();
    let stem = lower
        .rsplit_once('.')
        .map_or(lower.as_str(), |(stem, _)| stem);
    let test = lower.split('/').any(|part| {
        matches!(
            part,
            "test" | "tests" | "__tests__" | "fixtures" | "testdata"
        )
    }) || ["_test", ".test", ".spec", "tests"]
        .iter()
        .any(|&suffix| stem.ends_with(suffix));
    let likely = ["model", "gateway", "llm", "provider", "generat"]
        .iter()
        .any(|word| lower.contains(word));
    (test, !likely)
}

fn key(value: &str) -> bool {
    // Normalize common casing without interpreting arbitrary variable names or values.
    let normalized = value.to_ascii_lowercase().replace('_', "");
    matches!(
        normalized.as_str(),
        "model"
            | "modelid"
            | "modelname"
            | "defaultmodel"
            | "defaultmodelid"
            | "llmmodel"
            | "imagemodel"
            | "videomodel"
            | "embeddingmodel"
            | "audiomodel"
            | "speechmodel"
    )
}

#[derive(Clone, Copy)]
enum State {
    None,
    Key,
    Assignment,
}

// Recognize the explicit Go model-map header token by token, rather than
// searching arbitrary strings. Other languages and map shapes remain unsupported.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ModelMap {
    None,
    Name,
    Equal,
    Map,
    Bracket,
    KeyType,
    CloseBracket,
    ValueType,
    Active,
}

impl ModelMap {
    fn word(self, word: &str) -> Self {
        match (self, word) {
            (Self::Equal, "map") => Self::Map,
            (Self::Bracket, "string") => Self::KeyType,
            (Self::CloseBracket, "string") => Self::ValueType,
            (Self::Active, _) => Self::Active,
            _ => {
                if matches!(
                    word.to_ascii_lowercase().replace('_', "").as_str(),
                    "models" | "defaultmodels" | "modelaliases" | "modelids" | "modelmap"
                ) {
                    Self::Name
                } else {
                    Self::None
                }
            }
        }
    }

    fn punct(self, c: u8) -> Self {
        match (self, c) {
            (Self::Name, b'=') => Self::Equal,
            (Self::Map, b'[') => Self::Bracket,
            (Self::KeyType, b']') => Self::CloseBracket,
            (Self::ValueType, b'{') => Self::Active,
            (Self::Active, b'{' | b'}') => Self::None,
            (Self::Active, _) => Self::Active,
            _ => Self::None,
        }
    }
}

/// Only these reviewed environment variable names may leave the scanner.
/// The optional provider is a constraint on a reviewed mapping, not usage evidence.
pub fn env_binding(name: &str) -> Option<(&'static str, Option<&'static str>)> {
    const NAMES: &[(&str, Option<&str>)] = &[
        ("OPENAI_MODEL", Some("openai")),
        ("ANTHROPIC_MODEL", Some("anthropic")),
        ("GEMINI_MODEL", Some("google")),
        ("GOOGLE_MODEL", Some("google")),
        ("REPLICATE_MODEL", Some("replicate")),
        ("MISTRAL_MODEL", Some("mistral")),
        ("DEEPSEEK_MODEL", Some("deepseek")),
        ("COHERE_MODEL", Some("cohere")),
        ("LLM_MODEL", None),
        ("AI_MODEL", None),
        ("MODEL_NAME", None),
        ("MODEL_ID", None),
        ("DEFAULT_MODEL", None),
        ("IMAGE_MODEL", None),
        ("VIDEO_MODEL", None),
        ("EMBEDDING_MODEL", None),
    ];
    NAMES.iter().find(|(key, _)| *key == name).copied()
}

#[derive(Debug, PartialEq, Eq)]
pub struct DynamicReference {
    pub variable: &'static str,
    pub provider_hint: Option<&'static str>,
    pub line: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Word(&'a str),
    Quoted(&'a str),
    Punct(&'a str),
    Other,
}

fn dynamic_references(
    tokens: &[(u32, Token<'_>)],
    language: &str,
) -> (Vec<DynamicReference>, bool) {
    use Token::{Punct as P, Quoted as Q, Word as W};
    let mut refs = Vec::new();
    let mut truncated = false;
    for (i, &(line, token)) in tokens.iter().enumerate() {
        if !matches!(token, W(name) | Q(name) if key(name) || env_binding(name).is_some()) {
            continue;
        }
        let same_line: Vec<_> = tokens[i + 1..]
            .iter()
            .take(12)
            .take_while(|(token_line, _)| *token_line == line)
            .map(|&(_, t)| t)
            .collect();
        let [P("=" | ":" | ":="), rhs @ ..] = same_line.as_slice() else {
            continue;
        };
        let found = match (language, rhs) {
            (
                "go",
                [
                    W("os"),
                    P("."),
                    W("Getenv"),
                    P("("),
                    Q(name),
                    P(")"),
                    tail @ ..,
                ],
            )
            | (
                "python",
                [
                    W("os"),
                    P("."),
                    W("getenv"),
                    P("("),
                    Q(name),
                    P(")"),
                    tail @ ..,
                ],
            )
            | (
                "python",
                [
                    W("os"),
                    P("."),
                    W("environ"),
                    P("["),
                    Q(name),
                    P("]"),
                    tail @ ..,
                ],
            )
            | (
                "python",
                [
                    W("os"),
                    P("."),
                    W("environ"),
                    P("."),
                    W("get"),
                    P("("),
                    Q(name),
                    P(")"),
                    tail @ ..,
                ],
            )
            | (
                "javascript" | "typescript",
                [W("process"), P("."), W("env"), P("."), W(name), tail @ ..],
            )
            | (
                "javascript" | "typescript",
                [
                    W("process"),
                    P("."),
                    W("env"),
                    P("["),
                    Q(name),
                    P("]"),
                    tail @ ..,
                ],
            ) => {
                if tail.is_empty() || matches!(tail[0], P("," | ";" | ")" | "}")) {
                    env_binding(name)
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some((variable, provider_hint)) = found
            && !refs
                .iter()
                .any(|r: &DynamicReference| r.line == line && r.variable == variable)
        {
            if refs.len() == MAX_PER_FILE {
                truncated = true;
            } else {
                refs.push(DynamicReference {
                    variable,
                    provider_hint,
                    line,
                });
            }
        }
    }
    (refs, truncated)
}

pub struct ModelScan {
    pub references: Vec<ModelReference>,
    pub truncated: bool,
    pub dynamic: Vec<DynamicReference>,
    pub dynamic_truncated: bool,
}

/// Recognize simple key = "known-id" or key: "known-id" pairs and explicit
/// Go model alias maps on committed source. Skip comments and multiline/escaped
/// or template strings; do not
/// evaluate code, follow aliases, read environment values or return unknowns.
pub fn scan(text: &str, language: &str) -> (Vec<ModelReference>, bool) {
    let result = scan_with_bindings(text, language);
    (result.references, result.truncated)
}

pub fn scan_with_bindings(text: &str, language: &str) -> ModelScan {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut line = 1_u32;
    let mut state = State::None;
    let mut model_map = ModelMap::None;
    let mut refs = Vec::new();
    let mut truncated = false;
    let mut tokens = Vec::new();
    while i < bytes.len() {
        let start = i;
        let c = bytes[i];
        let next = bytes.get(i + 1).copied();
        if c.is_ascii_whitespace() {
            if c == b'\n' {
                line = line.saturating_add(1);
            }
            i += 1;
            continue;
        }
        if (c == b'/' && next == Some(b'/')) || (language == "python" && c == b'#') {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'/' && next == Some(b'*') {
            i += 2;
            let mut depth = 1_usize;
            while i < bytes.len() && depth > 0 {
                if bytes.get(i..i + 2) == Some(b"*/") {
                    depth -= 1;
                    i += 2;
                } else if bytes.get(i..i + 2) == Some(b"/*") {
                    depth += 1;
                    i += 2;
                } else {
                    if bytes[i] == b'\n' {
                        line = line.saturating_add(1);
                    }
                    i += 1;
                }
            }
            continue;
        }
        if matches!(c, b'\'' | b'"' | b'`') {
            let literal_line = line;
            let triple = bytes.get(i + 1) == Some(&c) && bytes.get(i + 2) == Some(&c);
            let delimiter = if triple { 3 } else { 1 };
            i += delimiter;
            let content_start = i;
            let mut end = None;
            let mut valid = !triple && c != b'`';
            while i < bytes.len() {
                if bytes[i] == c
                    && (!triple || (bytes.get(i + 1) == Some(&c) && bytes.get(i + 2) == Some(&c)))
                {
                    end = Some(i);
                    i += delimiter;
                    break;
                }
                if bytes[i] == b'\\' {
                    valid = false;
                    i += 1;
                    if i >= bytes.len() {
                        break;
                    }
                }
                if bytes[i] == b'\n' {
                    line = line.saturating_add(1);
                    valid = false;
                }
                i += 1;
            }
            let value = end.filter(|_| valid).map(|n| &text[content_start..n]);
            tokens.push((literal_line, value.map_or(Token::Other, Token::Quoted)));
            if matches!(state, State::Assignment)
                && let Some((provider, model)) = value.and_then(known)
                && !refs
                    .iter()
                    .any(|r: &ModelReference| r.line == literal_line && r.model == model)
            {
                if refs.len() < MAX_PER_FILE {
                    refs.push(ModelReference {
                        provider,
                        model,
                        line: literal_line,
                    });
                } else {
                    truncated = true;
                }
            }
            // Only literal keys inside explicit string-to-string model maps may
            // act as model aliases; their text is never returned.
            if model_map != ModelMap::Active {
                model_map = ModelMap::None;
            }
            state = if value.is_some_and(key)
                || (value.is_some()
                    && model_map == ModelMap::Active
                    && !matches!(state, State::Assignment))
            {
                State::Key
            } else {
                State::None
            };
            continue;
        }
        if c.is_ascii_alphanumeric() || c == b'_' {
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &text[start..i];
            tokens.push((line, Token::Word(word)));
            if language == "go" {
                model_map = model_map.word(word);
            }
            state = if key(word) { State::Key } else { State::None };
            continue;
        }
        if language == "go" {
            model_map = model_map.punct(c);
        }
        state = if matches!(state, State::Key) && (c == b':' || (c == b'=' && next != Some(b'='))) {
            State::Assignment
        } else {
            State::None
        };
        i += if c == b':' && next == Some(b'=') {
            2
        } else {
            1
        };
        let token = if c.is_ascii() {
            Token::Punct(&text[start..i])
        } else {
            Token::Other
        };
        tokens.push((line, token));
    }
    let (dynamic, dynamic_truncated) = dynamic_references(&tokens, language);
    ModelScan {
        references: refs,
        truncated,
        dynamic,
        dynamic_truncated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_hints_recognize_only_reviewed_model_environment_names() {
        let go = scan_with_bindings(
            r#"model := os.Getenv("GEMINI_MODEL")
model = os.Getenv("API_KEY")
model = os.Getenv("GEMINI_MODEL") + suffix
// model = os.Getenv("OPENAI_MODEL")
message := "model = os.Getenv('ANTHROPIC_MODEL')"
"#,
            "go",
        );
        assert_eq!(go.dynamic.len(), 1);
        assert_eq!(go.dynamic[0].variable, "GEMINI_MODEL");
        assert_eq!(go.dynamic[0].provider_hint, Some("google"));
        assert_eq!(go.dynamic[0].line, 1);
        assert!(go.references.is_empty());

        let python = scan_with_bindings(
            r#"model = os.getenv("OPENAI_MODEL")
model = os.environ["LLM_MODEL"]
model = os.environ.get("MODEL_NAME")
model = os.getenv("API_KEY")
model = os.getenv("GEMINI_MODEL", "unknown")
# model = os.getenv("ANTHROPIC_MODEL")
model = os.getenv("OPENAI_MODEL") or "fallback"
"#,
            "python",
        );
        assert_eq!(python.dynamic.len(), 3);
        assert_eq!(python.dynamic[1].provider_hint, None);
        let js = scan_with_bindings(
            r#"const model = process.env.ANTHROPIC_MODEL;
const config = {model: process.env["IMAGE_MODEL"]};
const model = process.env.SECRET_TOKEN;
const model = process.env.GEMINI_MODEL ?? fallback;
/* model = process.env.OPENAI_MODEL; */
"#,
            "typescript",
        );
        assert_eq!(js.dynamic.len(), 2);
        assert_eq!(js.dynamic[1].variable, "IMAGE_MODEL");
        assert!(!js.dynamic_truncated);
    }

    #[test]
    fn dynamic_hints_are_bounded_separately_from_literals() {
        let text = "model = os.getenv(\"OPENAI_MODEL\")\n".repeat(MAX_PER_FILE + 1);
        let scan = scan_with_bindings(&text, "python");
        assert_eq!(scan.dynamic.len(), MAX_PER_FILE);
        assert!(scan.dynamic_truncated);
        assert!(!scan.truncated);
    }

    #[test]
    fn prioritizes_production_in_large_trees() {
        let mut paths: Vec<String> = (0..200)
            .map(|i| format!("a/tests/model_{i:03}.go"))
            .chain((0..150).map(|i| format!("z/providers/adapter_{i:03}.go")))
            .chain((0..100).map(|i| format!("b/src/module_{i:03}.go")))
            .collect();
        paths.sort_by(|a, b| path_priority(a).cmp(&path_priority(b)).then(a.cmp(b)));
        assert_eq!(
            paths
                .iter()
                .take(MAX_FILES)
                .filter(|p| p.starts_with("z/"))
                .count(),
            150
        );
        assert_eq!(path_priority("backend/model_test.go"), (true, false));
        assert_eq!(path_priority("web/model.spec.ts"), (true, false));
        assert_eq!(path_priority("backend/model.go"), (false, false));
        assert_eq!(path_priority("backend/main.go"), (false, true));
    }

    #[test]
    fn detects_only_known_literal_references() {
        let source = r#"
// model = "gpt-4o"
const ignored = "gpt-4o";
const request = {model: "gpt-4o", imageModel: "gemini-3-pro-image-preview"};
const secret = {model: "gpt-4o-private-secret"};
const dynamic = {model: process.env.MODEL};
const text = 'model: "o3"';
const json = {"model_id": "black-forest-labs/flux-dev"};
/* model: "o1" */
"#;
        let (refs, truncated) = scan(source, "typescript");
        assert!(!truncated);
        assert_eq!(
            refs.iter()
                .map(|r| (r.provider, r.model, r.line))
                .collect::<Vec<_>>(),
            [
                ("openai", "gpt-4o", 4),
                ("google", "gemini-3-pro-image-preview", 4),
                ("replicate", "black-forest-labs/flux-dev", 8),
            ]
        );
    }

    #[test]
    fn recognizes_explicit_go_model_alias_maps_only() {
        let source = r#"
// DefaultModels = map[string]string{"fake": "o3"}
var unrelated = map[string]string{"alias": "gpt-4o"}
var DefaultModels = map[string]string{
    "custom-alias": "gemini-3-pro-image-preview",
    "another-alias": "gpt-4o-mini",
    "private-alias": "sk-private-secret",
    "dynamic": modelFromEnv,
}
var unrelatedAgain = map[string]string{"alias": "o3"}
"#;
        let (refs, _) = scan(source, "go");
        assert_eq!(
            refs.iter().map(|r| r.model).collect::<Vec<_>>(),
            ["gemini-3-pro-image-preview", "gpt-4o-mini"]
        );
        assert!(scan(source, "typescript").0.is_empty());
    }

    #[test]
    fn skips_comments_multiline_and_escaped_strings() {
        let source = r#"
# model = "o3"
doc = """model = "o3" """
model = "claude-sonnet-4-5"
model = "gpt-4o\u0020"
model = "deepseek-chat"
"#;
        let (refs, _) = scan(source, "python");
        assert_eq!(
            refs.iter().map(|r| r.model).collect::<Vec<_>>(),
            ["claude-sonnet-4-5", "deepseek-chat"]
        );
    }

    #[test]
    fn caps_references_and_never_returns_arbitrary_values() {
        let source = "model = \"gpt-4o\";\n".repeat(MAX_PER_FILE + 5);
        let (refs, truncated) = scan(&source, "go");
        assert_eq!(refs.len(), MAX_PER_FILE);
        assert!(truncated);
        assert!(scan("model: \"sk-private-secret\"", "go").0.is_empty());
    }
}
