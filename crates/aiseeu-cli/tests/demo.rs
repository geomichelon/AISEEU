//! SPDX-License-Identifier: Apache-2.0

use std::process::Command;

#[test]
fn demo_has_synthetic_provenance_and_unknown_savings() {
    let binary = env!("CARGO_BIN_EXE_aiseeu");
    let output = Command::new(binary).arg("demo").output().unwrap();
    assert!(output.status.success());
    let report = String::from_utf8(output.stdout).unwrap();
    for expected in [
        "synthetic fixture only",
        "Observed unique attempts: 3",
        "Timeout-related retries: 1",
        "Known-cost attempts: 2/3",
        "Known estimated cost subtotal: USD 0.020000",
        "Known confirmed-retry cost subtotal: USD 0.010000",
        "Savings: unknown until measured",
    ] {
        assert!(report.contains(expected), "missing {expected}");
    }
}

#[test]
fn unrecognized_arguments_fail_without_execution() {
    let status = Command::new(env!("CARGO_BIN_EXE_aiseeu"))
        .arg("ingest")
        .output()
        .unwrap()
        .status;
    assert_eq!(status.code(), Some(2));
}
