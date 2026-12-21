//! SPDX-License-Identifier: Apache-2.0
//! Explicitly opted-in macOS Keychain lookup; environment remains portable.
fn valid_token(value: &str) -> bool {
    !value.is_empty() && value.len() <= 8192 && value.bytes().all(|b| (33..=126).contains(&b))
}

pub(super) fn read(name: &str) -> Result<String, String> {
    if name.is_empty()
        || name.len() > 96
        || !name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
    {
        return Err("invalid credential name".into());
    }
    // An explicitly supplied but invalid environment value must not silently use another credential.
    if let Some(value) = std::env::var_os(name) {
        return value
            .into_string()
            .ok()
            .filter(|v| valid_token(v))
            .ok_or_else(|| format!("invalid {name} environment value"));
    }
    #[cfg(target_os = "macos")]
    if std::env::var("AISEEU_KEYCHAIN").as_deref() == Ok("1") {
        let service = format!("org.aiseeu.credentials.{name}");
        let output = std::process::Command::new("/usr/bin/security")
            .args([
                "find-generic-password",
                "-s",
                &service,
                "-a",
                "aiseeu",
                "-w",
            ])
            .output()
            .map_err(|_| "Keychain lookup unavailable")?;
        if output.status.success() && output.stdout.len() <= 8193 {
            if let Ok(value) = String::from_utf8(output.stdout) {
                let value = value.strip_suffix('\n').unwrap_or(&value);
                if valid_token(value) {
                    return Ok(value.to_owned());
                }
            }
        }
        return Err(format!("Keychain credential {name} unavailable or invalid"));
    }
    Err(format!(
        "provide {name} via your local credential manager or environment"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_empty_whitespace_and_control_values() {
        assert!(valid_token("test-token"));
        assert!(!valid_token(""));
        assert!(!valid_token("secret\n"));
        assert!(!valid_token("two words"));
        assert!(!valid_token(&"x".repeat(8193)));
    }
}
