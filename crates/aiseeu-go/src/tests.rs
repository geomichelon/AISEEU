//! SPDX-License-Identifier: Apache-2.0
use super::*;
use aiseeu_application::code::{Link, resolve};

const BLOB: &str = "1111111111111111111111111111111111111111";
const GOOD: &str = include_str!("../../../examples/go/retry.go");

fn scope() -> Scope {
    Scope {
        project: "pilot".into(),
        revision: BLOB.into(),
    }
}

fn candidates(code: &str) -> Vec<GoCandidate> {
    scan_blob("retry.go", BLOB, code).unwrap().0
}

#[test]
fn explicit_marker_loop_and_timeout_are_linked() {
    let c = candidates(GOOD);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].callsite, "generate");
    assert_eq!(c[0].method.as_deref(), Some("GenerateContent"));
    assert_eq!(c[0].invocation_line, Some(c[0].marker_line + 1));
    assert!(c[0].loop_line.is_some());
    assert!(c[0].timeout_line.is_some());
    let scan = CodeScan {
        scope: scope(),
        files: vec!["retry.go".into()],
        candidates: c,
        unmarked_invocations: 0,
    };
    assert!(matches!(
        resolve(&scan, &scope(), "generate").unwrap(),
        Link::Matched(_)
    ));
}

#[test]
fn no_marker_no_claim_and_strings_not_comments() {
    let code = GOOD.replace("// aiseeu:callsite generate", "// not a marker");
    let (c, unmarked) = scan_blob("retry.go", BLOB, &code).unwrap();
    assert!(c.is_empty());
    assert_eq!(unmarked, 1);
    let code = "package p\nfunc f(){ _ = \"// aiseeu:callsite generate\" }";
    assert!(candidates(code).is_empty());
}

#[test]
fn unsupported_or_ambiguous_same_line_is_incomplete() {
    let unsupported = GOOD.replace("GenerateContent", "OtherMethod");
    assert!(candidates(&unsupported)[0].invocation_line.is_none());
    let multiple = GOOD.replace(
        "client.GenerateContent(attemptCtx)",
        "client.GenerateContent(client.GenerateContent(attemptCtx))",
    );
    assert!(candidates(&multiple)[0].invocation_line.is_none());
    let no_timeout = GOOD.replace("context.WithTimeout", "context.WithCancel");
    assert!(candidates(&no_timeout)[0].timeout_line.is_none());
    let two_timeouts = GOOD.replace(
        "// aiseeu:callsite generate",
        "_, _ = context.WithTimeout(ctx, time.Second)\n        // aiseeu:callsite generate",
    );
    assert!(candidates(&two_timeouts)[0].timeout_line.is_none());
}

#[test]
fn syntax_error_oversize_and_invalid_marker_fail_closed() {
    assert!(scan_blob("retry.go", BLOB, "package p\nfunc f( {").is_err());
    assert!(scan_blob("retry.go", BLOB, &" ".repeat(MAX_BYTES + 1)).is_err());
    assert!(
        scan_blob(
            "retry.go",
            BLOB,
            &GOOD.replace("callsite generate", "callsite invalid id")
        )
        .is_err()
    );
}

#[test]
fn advisor_locates_unmarked_calls_and_allowlisted_hints() {
    let code = GOOD.replace(
        "// aiseeu:callsite generate",
        "_, span := tracer.Start(ctx, \"private-span\")\n        span.SetAttributes(attribute.String(\"aiseeu.project_id\", \"private-value\"), attribute.String(\"private-field\", \"private-payload\"))",
    ).replace("cancel()", "span.End()\n        cancel()");
    let parsed = parse_blob("retry.go", BLOB, &code, true).unwrap();
    assert_eq!(parsed.unmarked, 1);
    assert_eq!(parsed.sites.len(), 1);
    let site = &parsed.sites[0];
    assert_eq!(site.method, "GenerateContent");
    assert!(site.callsite.is_none());
    assert!(site.loop_line.is_some() && site.timeout_line.is_some());
    assert!(site.start_hint && site.end_hint && site.attributes_hint);
    assert_eq!(site.attribute_keys, vec!["aiseeu.project_id"]);
}

#[test]
fn advisor_does_not_resolve_ambiguous_same_line() {
    let code = GOOD.replace(
        "client.GenerateContent(attemptCtx)",
        "client.GenerateContent(client.GenerateContent(attemptCtx))",
    );
    let parsed = parse_blob("retry.go", BLOB, &code, true).unwrap();
    assert_eq!(parsed.sites.len(), 2);
    assert!(
        parsed
            .sites
            .iter()
            .all(|s| s.same_line_calls == 2 && s.callsite.is_none())
    );
    let fake = "package p\nfunc f(){ _ = \"client.GenerateContent(ctx)\" }";
    assert!(
        parse_blob("retry.go", BLOB, fake, true)
            .unwrap()
            .sites
            .is_empty()
    );
}
