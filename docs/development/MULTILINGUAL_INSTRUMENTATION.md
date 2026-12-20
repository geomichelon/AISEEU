# Multilingual instrumentation adapters (development increment)

The Rust core now uses one language-neutral invocation-hint contract and one read-only agent review plan. Go retains its structural Tree-sitter adapter and existing narrow retry-cost correlation. Six new first-pass lexical adapters cover Python, TypeScript, JavaScript, Java, Swift and C#. No new dependencies, provider calls, cloud access or application changes are required.

| Language | Extensions | Representative selector hints |
|---|---|---|
| Go | .go | GenerateContent, GenerateImage, CreateChatCompletion; structural marker and same-block hints |
| Python | .py | chat.completions.create, responses.create, messages.create, generate_content, replicate.run |
| TypeScript | .ts, .mts, .cts | chat.completions.create, responses.create, messages.create, generateContent, replicate.run |
| JavaScript | .js, .mjs, .cjs | Same script-family patterns |
| Java | .java | chat().completions().create, responses().create, generateContent, createChatCompletion |
| Swift | .swift | generateContent, generateImages, createChatCompletion |
| C# | .cs | CompleteChatAsync, CompleteChatStreamingAsync, GenerateContentAsync, GenerateImageAsync, Messages.CreateAsync |

These are static, case-sensitive patterns, not verified provider SDK signatures or exhaustive call coverage. A same-name method may be unrelated to AI. Other selectors, wrappers, chained calls split over lines, aliased calls and computed dispatch may be missed.

## Existing application

```sh
aiseeu discover
aiseeu instrument --preview
aiseeu instrument --preview --language python
aiseeu instrument --preview --language typescript --format json
aiseeu instrument --preview --file backend/gateway.go --file services/model.py
```

Substitute actual committed paths. The language filter accepts go, python, typescript, javascript, java, swift and csharp. Explicit files and filter must agree. Automatic selection is bounded to 16 files across the selected scope; use a language or file filter for large repositories.

The report is extended additively with language, inspection_mode, language_guidance, language_filter and repository_supported_coverage_complete. Existing Go evidence fields are retained. Lexical rows set runtime_instrumentation to unknown and return null for marker proposal, retry syntax, same-block hints and required-key hints: this is a **review-only** candidate, not a claim of missing telemetry or a source-correlated finding. The report points to the full committed revision, blob and file/line so the owner can review the exact code. Instructions describe a safe staging-only instrumentation change with the customer's existing tracer.

## Safety and limits

- The Go adapter remains the only structural parser and the only supported source correlation rule in this increment. Full non-Go AST/semantic rules and verified provider bindings are future work. Non-Go data can still use the language-neutral OTLP attempt contract, but the current configured retry-cost source scanner requires supported Go source.
- Lexical adapters only match supported same-line selector sequences outside recognized comments and literal forms. They do not resolve types, aliases, expression/control flow, span boundaries, attribute coverage or valid program syntax.
- Ambiguous interpolation and raw literal forms fail closed: Python f-strings; JS/TS interpolated templates and ambiguous slash/regex constructs; Swift interpolation, raw strings and ambiguous slash/regex constructs; C# interpolated/raw strings; Java Unicode escapes in code. Ordinary quoted literals (including supported triple-quote and C# verbatim forms) and comments are skipped. JSX/TSX are not scanned. Unsupported files are reported as partial or explicit selection failures, not silently classified as no usage.
- A maximum of 256 KiB per file, 100,000 lexical tokens and 256 invocation hints per plan. Only regular committed local blobs are read; symlinks, path traversal, untracked/dirty source, secrets and source literal values are not used as output. File paths and explicit Go markers can themselves be sensitive; review before sharing.
- No automatic patch, exporter setup, dependency install, provider invocation, cost estimate from source or new release. Continue using the [Instrumentation Advisor](INSTRUMENTATION_ADVISOR.md) and [OTLP contract](OTLP_RECEIVER.md) for staging review.

## Validation

Library tests cover known selectors for all languages, ordinary literals/comments and ambiguous syntax rejection. The existing onboarding smoke includes mixed-language committed files, language filters, scope restrictions, privacy, dirty source isolation, no-write behavior, null unsupported hints and backward-compatible Go analysis. Real project/SDK compatibility, AST expansion and end-to-end non-Go source correlation are distinct future gates.
