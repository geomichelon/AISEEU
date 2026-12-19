//! SPDX-License-Identifier: Apache-2.0
//! Git-backed registry of instrumentation adapters, bound to committed blobs.

use super::onboarding::git;
use aiseeu_application::{code::full_oid, instrumentation::InstrumentationSource};
use aiseeu_domain::{EvidenceError, InvocationHint, Scope, SourceLanguage, valid_relative_path};
use aiseeu_go::GitGoSource;
use aiseeu_infrastructure::lexical_instrumentation::{MAX_SOURCE_BYTES, inspect};
use std::path::Path;

pub(super) struct SourceAdapters<'a> {
    root: &'a Path,
    structural: bool,
}

impl<'a> SourceAdapters<'a> {
    pub fn new(root: &'a Path) -> Self {
        Self {
            root,
            structural: false,
        }
    }

    pub fn with_structural(mut self, enabled: bool) -> Self {
        self.structural = enabled;
        self
    }
}

impl InstrumentationSource for SourceAdapters<'_> {
    fn invocation_hints(
        &self,
        scope: &Scope,
        file: &str,
    ) -> Result<Vec<InvocationHint>, EvidenceError> {
        scope.validate()?;
        let unavailable = || EvidenceError::Invalid("committed source unavailable");
        let language = SourceLanguage::from_path(file).ok_or_else(unavailable)?;
        if !valid_relative_path(file) || !full_oid(&scope.revision) {
            return Err(unavailable());
        }
        if language == SourceLanguage::Go {
            return GitGoSource::new(self.root).invocation_hints(scope, file);
        }
        let commit_type =
            git(self.root, &["cat-file", "-t", &scope.revision], 32).map_err(|_| unavailable())?;
        if commit_type != "commit\n" {
            return Err(unavailable());
        }
        let entry = git(
            self.root,
            &["ls-tree", "--full-tree", "-z", &scope.revision, "--", file],
            1024,
        )
        .map_err(|_| unavailable())?;
        let (metadata, name) = entry
            .strip_suffix('\0')
            .and_then(|s| s.split_once('\t'))
            .ok_or_else(unavailable)?;
        let parts: Vec<_> = metadata.split(' ').collect();
        let [mode, "blob", blob] = parts.as_slice() else {
            return Err(unavailable());
        };
        if !matches!(*mode, "100644" | "100755") || !full_oid(blob) || name != file {
            return Err(unavailable());
        }
        let code = git(self.root, &["cat-file", "blob", blob], MAX_SOURCE_BYTES)
            .map_err(|_| unavailable())?;
        if self.structural {
            aiseeu_infrastructure::structural_instrumentation::inspect(language, file, blob, &code)
        } else {
            inspect(language, file, blob, &code)
        }
    }
}
