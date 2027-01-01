//! SPDX-License-Identifier: Apache-2.0
//! Committed declarations and opt-in assertions. No gateway execution or credentials.
mod data;
use super::{git, models};
use aiseeu_application::discovery::configuration::{
    MAX_ENTRIES, MAX_MAPPINGS, MAX_REFERENCES, file_kind, modality, provider, public_alias,
};
use aiseeu_domain::{Scope, valid_identifier};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io::Read, path::Path};

const MAX_BYTES: usize = 32 * 1024;
const MAP_BYTES: usize = 8 * 1024;
const MAX_FILES: usize = 12;
const INVALID_MAP: &str = "invalid private model map or workspace scope";
type Assertions = BTreeMap<(String, String), usize>;

fn allowed(v: &Value, keys: &[&str]) -> Option<()> {
    v.as_object()?
        .keys()
        .all(|key| keys.contains(&key.as_str()))
        .then_some(())
}

fn parse_map(text: &str, scope: &Scope) -> Option<Assertions> {
    let v = data::json(text)?;
    allowed(
        &v,
        &["schema", "project", "revision", "owner_reviewed", "models"],
    )?;
    if v["schema"] != "aiseeu.model-map.v1"
        || v["project"] != scope.project
        || v["revision"] != scope.revision
        || v["owner_reviewed"] != true
    {
        return None;
    }
    let entries = v["models"].as_array()?;
    if entries.is_empty() || entries.len() > MAX_MAPPINGS {
        return None;
    }
    let mut map = Assertions::new();
    for (i, row) in entries.iter().enumerate() {
        allowed(row, &["provider", "identity_sha256"])?;
        let id = row["provider"].as_str().filter(|s| provider(s))?;
        let digest = row["identity_sha256"].as_str()?;
        if digest.len() != 64
            || !digest
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            || map.insert((id.into(), digest.into()), i + 1).is_some()
        {
            return None;
        }
    }
    Some(map)
}

fn load_map(path: &Path, root: &Path, revision: &str) -> Result<Assertions, String> {
    // One fixed private file. Never open arbitrary paths supplied by a user,
    // a repository, an MCP client or a dashboard request.
    let (workspace, scope) = super::super::onboarding::connector_workspace()?;
    let expected = workspace.join("model-map.json");
    let supplied = std::env::current_dir().map_err(|_| INVALID_MAP)?.join(path);
    if supplied != expected
        || workspace.parent() != Some(root)
        || scope.revision != revision
        || !git(root, &["ls-files", "-z", "--", ".aiseeu"], 1024)?.is_empty()
    {
        return Err(INVALID_MAP.into());
    }
    super::super::onboarding::regular(&expected).map_err(|_| INVALID_MAP)?;
    let file = fs::File::open(&expected).map_err(|_| INVALID_MAP)?;
    let meta = file.metadata().map_err(|_| INVALID_MAP)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.mode() & 0o077 != 0 || meta.nlink() != 1 {
            return Err(INVALID_MAP.into());
        }
    }
    if !meta.is_file() || meta.len() > MAP_BYTES as u64 {
        return Err(INVALID_MAP.into());
    }
    let mut text = String::new();
    file.take((MAP_BYTES + 1) as u64)
        .read_to_string(&mut text)
        .map_err(|_| INVALID_MAP)?;
    if text.len() > MAP_BYTES {
        return Err(INVALID_MAP.into());
    }
    parse_map(&text, &scope).ok_or_else(|| INVALID_MAP.into())
}

struct Declaration {
    alias: Option<String>,
    target: Option<(String, String)>,
    modality: Option<String>,
    ambiguous: bool,
}

fn identity(id: &str, name: &str) -> Option<(String, String)> {
    if !provider(id)
        || name.is_empty()
        || name.len() > 128
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.:/".contains(&c))
        || name.contains("//")
        || name.starts_with("os.environ/")
        || name.starts_with("env/")
    {
        return None;
    }
    Some((id.into(), name.into()))
}

fn parse(text: &str, path: &str) -> Option<Vec<Declaration>> {
    let v = if path.ends_with(".json") {
        data::json(text)?
    } else {
        data::yaml(text)?
    };
    let gateway = file_kind(path)? == "gateway_candidate";
    let rows = if gateway {
        allowed(&v, &["model_list", "fallbacks", "router_settings"])?;
        v["model_list"].as_array()?
    } else {
        allowed(&v, &["schema", "models"])?;
        if v["schema"] != "aiseeu.models.v1" {
            return None;
        }
        v["models"].as_array()?
    };
    if rows.is_empty() || rows.len() > MAX_ENTRIES {
        return None;
    }
    let mut result = vec![];
    for row in rows {
        let (alias, target, declared, ambiguous) = if gateway {
            allowed(
                row,
                &[
                    "model_name",
                    "litellm_params",
                    "model_info",
                    "weight",
                    "fallbacks",
                ],
            )?;
            let alias = row["model_name"].as_str().filter(|s| valid_identifier(s))?;
            let params = &row["litellm_params"];
            allowed(params, &["model", "weight", "fallbacks"])?;
            let target = params["model"]
                .as_str()?
                .split_once('/')
                .and_then(|(p, m)| identity(p, m));
            let info = row.get("model_info");
            if let Some(info) = info {
                allowed(info, &["modality"])?
            }
            let routing = [row, params]
                .iter()
                .any(|r| r.get("weight").is_some() || r.get("fallbacks").is_some())
                || v.get("fallbacks").is_some()
                || v.get("router_settings").is_some();
            (
                Some(alias.to_owned()),
                target,
                info.and_then(|i| i.get("modality")),
                routing,
            )
        } else {
            allowed(row, &["provider", "model", "modality"])?;
            (
                None,
                identity(row["provider"].as_str()?, row["model"].as_str()?),
                row.get("modality"),
                false,
            )
        };
        let declared = match declared {
            Some(value) => Some(value.as_str().filter(|s| modality(s))?.to_owned()),
            None => None,
        };
        result.push(Declaration {
            alias,
            target,
            modality: declared,
            ambiguous,
        });
    }
    Some(result)
}

fn reference(declaration: Declaration, assertions: &Assertions, repeated: bool) -> Value {
    let mut row = json!({
        "status":"unresolved","provider_hint":null,"model":null,
        "alias":declaration.alias.as_deref().filter(|s|public_alias(s)),
        "modality":declaration.modality.as_deref().unwrap_or("unknown"),
        "modality_source":if declaration.modality.is_some(){"declared_metadata"}else{"unknown"},
        "assertion_index":null
    });
    if repeated || declaration.ambiguous {
        row["status"] = json!("ambiguous");
        return row;
    }
    let Some((id, name)) = declaration.target else {
        return row;
    };
    if let Some((known, model)) = models::known(&name) {
        if id == known {
            row["status"] = json!("configured");
            row["provider_hint"] = json!(known);
            row["model"] = json!(model);
        }
    } else if !assertions.is_empty() {
        let hash = format!("{:x}", Sha256::digest(format!("{id}/{name}")));
        if let Some(index) = assertions.get(&(id.clone(), hash)) {
            row["status"] = json!("reviewed_custom_identity");
            row["assertion_index"] = json!(index);
            row["provider_hint"] = json!(id);
        }
    }
    row
}

// Always rescan the small configuration budget, even on checkpoint hits.
// A route or mapping can invalidate an assertion from a different blob.
pub(super) fn inspect(
    root: &Path,
    revision: &str,
    files: &[(&str, &str)],
    skipped: usize,
    mut incomplete_gateway: bool,
    changed_only: bool,
    map_path: Option<&Path>,
) -> Result<Value, String> {
    let assertions = map_path
        .map(|p| load_map(p, root, revision))
        .transpose()?
        .unwrap_or_default();
    let mut declarations = Vec::new();
    let mut aliases = BTreeMap::new();
    let mut unsupported = 0;
    for &(path, blob) in files.iter().take(MAX_FILES) {
        let Some(entries) = git(root, &["cat-file", "blob", blob], MAX_BYTES)
            .ok()
            .and_then(|s| parse(&s, path))
        else {
            unsupported += 1;
            // An unreadable route may shadow any other alias in this scope.
            incomplete_gateway |= file_kind(path) == Some("gateway_candidate");
            continue;
        };
        for (index, entry) in entries.into_iter().enumerate() {
            if let Some(alias) = entry.alias.as_ref() {
                *aliases.entry(alias.clone()).or_insert(0usize) += 1;
            }
            declarations.push((path, blob, index, entry));
        }
    }
    let truncated = declarations.len() > MAX_REFERENCES || files.len() > MAX_FILES;
    let mut references = Vec::new();
    let mut unresolved = 0;
    let mut ambiguous = 0;
    for (path, blob, index, item) in declarations.into_iter().take(MAX_REFERENCES) {
        let repeated = item
            .alias
            .as_ref()
            .is_some_and(|a| aliases[a] > 1 || incomplete_gateway || files.len() > MAX_FILES);
        let mut row = reference(item, &assertions, repeated);
        row["file"] = json!(path);
        row["blob"] = json!(blob);
        row["entry"] = json!(index);
        row["kind"] = json!(file_kind(path));
        if row["status"] == "unresolved" {
            unresolved += 1
        }
        if row["status"] == "ambiguous" {
            ambiguous += 1
        }
        references.push(row);
    }
    let partial = changed_only || truncated || unsupported + skipped + unresolved + ambiguous > 0;
    Ok(json!({
        "schema":"aiseeu.model-configuration.v1","revision":revision,"references":references,
        "coverage":{"eligible_files":files.len(),"attempted_files":files.len().min(MAX_FILES),
        "unsupported_files":unsupported,"skipped_entries":skipped,"truncated":truncated,
        "unresolved":unresolved,"ambiguous":ambiguous,"partial":partial},
        "limitations":"Static declarations and owner assertions only. No effective route, execution, availability, entitlement or cost attribution. An unknown modality is not inferred from identity."
    }))
}
