# Structural instrumentation preview (development)

`aiseeu instrument --preview --syntax tree-sitter --language python` opts into a native Tree-sitter syntax pass for Python, JavaScript, TypeScript, Java, Swift and C#. The existing Go parser and legacy lexical mode remain unchanged. The CLI reads only the selected committed regular blobs. Syntax errors fail closed; the output is a review-only candidate, not a proof of provider binding, timeout semantics, missing tracing or cost attribution. Invalid and unsupported files are identified in coverage. JSX and TSX remain excluded in this increment.

The scanner uses explicit invocation node kinds and fixed method-selector suffixes; it never displays literal values or the call arguments. Multiline expressions are supported where the grammar recognizes a supported invocation. The node/file/site bounds remain in effect. A future per-language rule must separately establish the stable marker, actual callsite, retry and timeout policy before source correlation can be enabled. All non-Go runtime correlation is still intentionally disabled. No code is edited.

Pinned dependencies: Tree-sitter 0.25.10 and six language grammar crates. Run locked build/test, formatting, Clippy, dependency review, native packaging and official client acceptance before release. The optional AST mode is experimental, not a semantic analyzer.
