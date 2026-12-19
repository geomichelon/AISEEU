//! SPDX-License-Identifier: Apache-2.0
//! Read exact committed blobs through local Git, not the mutable working tree.

use aiseeu_application::code::full_oid;
use aiseeu_domain::EvidenceError;
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
};

fn read(root: &Path, args: &[&str], limit: usize) -> Result<Vec<u8>, EvidenceError> {
    let fail = || EvidenceError::Invalid("local Git source unavailable or oversized");
    let mut cmd = Command::new("git");
    // Avoid inheriting environment overrides that select a different repository.
    for (key, _) in std::env::vars_os().filter(|(key, _)| key.to_string_lossy().starts_with("GIT_"))
    {
        cmd.env_remove(key);
    }
    cmd.env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .args([
            "--no-pager",
            "--no-replace-objects",
            "--literal-pathspecs",
            "--no-optional-locks",
            "-C",
        ])
        .arg(root)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|_| fail())?;
    let mut data = Vec::new();
    let read = child
        .stdout
        .take()
        .ok_or_else(fail)?
        .take((limit + 1) as u64)
        .read_to_end(&mut data);
    if read.is_err() || data.len() > limit {
        let _ = child.kill();
        let _ = child.wait();
        return Err(fail());
    }
    if !child.wait().map_err(|_| fail())?.success() {
        return Err(fail());
    }
    Ok(data)
}

pub(super) fn verify_commit(root: &Path, revision: &str) -> Result<(), EvidenceError> {
    if !full_oid(revision) || read(root, &["cat-file", "-t", revision], 32)? != b"commit\n" {
        return Err(EvidenceError::Invalid(
            "revision is not a full local commit",
        ));
    }
    // Prevent abbreviated SHA-256 or other ambiguous identifiers from being accepted.
    let actual = read(root, &["rev-parse", "--verify", revision], 128)?;
    if actual != format!("{revision}\n").as_bytes() {
        return Err(EvidenceError::Invalid("revision mismatch"));
    }
    Ok(())
}

pub(super) fn read_blob(
    root: &Path,
    revision: &str,
    file: &str,
) -> Result<(String, String), EvidenceError> {
    let entry = read(
        root,
        &["ls-tree", "--full-tree", "-z", revision, "--", file],
        1024,
    )?;
    let entry =
        std::str::from_utf8(&entry).map_err(|_| EvidenceError::Invalid("Git tree entry"))?;
    let Some((metadata, name)) = entry.strip_suffix('\0').and_then(|s| s.split_once('\t')) else {
        return Err(EvidenceError::Invalid("file absent from commit"));
    };
    let parts: Vec<_> = metadata.split(' ').collect();
    let [mode, "blob", blob] = parts.as_slice() else {
        return Err(EvidenceError::Invalid("Git blob required"));
    };
    if !matches!(*mode, "100644" | "100755") || !full_oid(blob) || name != file {
        return Err(EvidenceError::Invalid("regular committed Go file required"));
    }
    let bytes = read(root, &["cat-file", "blob", blob], super::MAX_BYTES)?;
    let code = String::from_utf8(bytes).map_err(|_| EvidenceError::Invalid("Go blob UTF-8"))?;
    Ok(((*blob).to_string(), code))
}
