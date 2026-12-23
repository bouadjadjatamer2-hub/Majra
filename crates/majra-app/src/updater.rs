//! Self-updates from the project's GitHub releases, verified with the project's minisign key.
//!
//! The manifest is the same `latest.json` the 2.0.4 Tauri shell read (version, notes and a
//! `platforms` map with a signed installer URL), so the existing release pipeline keeps
//! working. Nothing is downloaded or installed until the window asks for it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;

pub const DEFAULT_ENDPOINT: &str =
    "https://github.com/bouadjadjatamer2-hub/Majra/releases/latest/download/latest.json";

/// Base64 of the minisign public key file, byte for byte the key `tauri.conf.json` shipped.
pub const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDlCRDA1QjM3QTYzMEIyQTYKUldTbXNqQ21OMXZRbXp5dUJlQlo2cE8rams0SjV5VElwQ2E1YW5sWDdhQWYwbXl5Z0dHRUlMRSsK";

#[derive(Debug, Clone, Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    pub_date: Option<String>,
    #[serde(default)]
    platforms: HashMap<String, PlatformAsset>,
    /// Flat url/signature pair some older manifests used.
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    signature: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct PlatformAsset {
    signature: String,
    url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRelease {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub signature: String,
    pub pub_date: Option<String>,
}

fn normalize_version(raw: &str) -> &str {
    raw.trim().trim_start_matches(['v', 'V'])
}

/// The key `latest.json` uses for this build. Majra ships 64-bit Windows builds; the other
/// names only exist so a source build on another OS can still parse a manifest.
pub fn platform_key() -> &'static str {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "windows-x86_64"
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        "windows-aarch64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "darwin-aarch64"
    } else if cfg!(target_os = "macos") {
        "darwin-x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "linux-aarch64"
    } else {
        "linux-x86_64"
    }
}

fn select_asset(manifest: &Manifest, platform: &str) -> Option<(String, String)> {
    let usable =
        |asset: &PlatformAsset| !asset.url.trim().is_empty() && !asset.signature.trim().is_empty();
    if let Some(asset) = manifest
        .platforms
        .get(platform)
        .filter(|asset| usable(asset))
    {
        return Some((
            asset.url.trim().to_string(),
            asset.signature.trim().to_string(),
        ));
    }
    // e.g. `windows-x86_64-nsis`: a platform-qualified variant of the exact key.
    let prefix = format!("{platform}-");
    let variant = manifest
        .platforms
        .iter()
        .filter(|(key, asset)| key.starts_with(&prefix) && usable(asset))
        .min_by(|a, b| a.0.cmp(b.0))
        .map(|(_, asset)| {
            (
                asset.url.trim().to_string(),
                asset.signature.trim().to_string(),
            )
        });
    variant.or_else(|| match (&manifest.url, &manifest.signature) {
        (Some(url), Some(signature)) if !url.trim().is_empty() && !signature.trim().is_empty() => {
            Some((url.trim().to_string(), signature.trim().to_string()))
        }
        _ => None,
    })
}

/// Decide whether `json` offers something newer than `current` for `platform`.
pub fn evaluate(
    json: &str,
    current: &str,
    platform: &str,
) -> Result<Option<UpdateRelease>, String> {
    let manifest: Manifest =
        serde_json::from_str(json).map_err(|error| format!("invalid update manifest: {error}"))?;
    let remote = semver::Version::parse(normalize_version(&manifest.version))
        .map_err(|error| format!("invalid version in update manifest: {error}"))?;
    let local = semver::Version::parse(normalize_version(current))
        .map_err(|error| format!("invalid current version: {error}"))?;
    if remote <= local {
        return Ok(None);
    }
    let Some((url, signature)) = select_asset(&manifest, platform) else {
        return Err(format!("the update manifest has no build for {platform}"));
    };
    Ok(Some(UpdateRelease {
        version: normalize_version(&manifest.version).to_string(),
        notes: manifest.notes.trim().to_string(),
        url,
        signature,
        pub_date: manifest.pub_date,
    }))
}

/// Ask the release endpoint for the manifest and compare it with this build.
pub async fn check(endpoint: &str, current: &str) -> Result<Option<UpdateRelease>, String> {
    let client = majra_core::probe::client_builder()
        .timeout(Duration::from_secs(30))
        .user_agent(format!("Majra/{current}"))
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get(endpoint)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|error| format!("could not reach the update server: {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "the update server answered HTTP {}",
            response.status().as_u16()
        ));
    }
    let body = response.text().await.map_err(|error| error.to_string())?;
    evaluate(&body, current, platform_key())
}

fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
    let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    STANDARD
        .decode(cleaned.as_bytes())
        .map_err(|error| error.to_string())
}

/// Accepts either the base64 of a `minisign.pub` file (how Tauri stored the key) or the
/// key file text itself.
pub fn parse_public_key(encoded: &str) -> Result<PublicKey, String> {
    if let Ok(bytes) = decode_base64(encoded) {
        if let Ok(text) = String::from_utf8(bytes) {
            if let Ok(key) = PublicKey::decode(text.trim()) {
                return Ok(key);
            }
        }
    }
    PublicKey::decode(encoded.trim()).map_err(|error| format!("invalid update public key: {error}"))
}

/// Accepts either the base64 of a minisign `.sig` file (how Tauri stored the signature in
/// `latest.json`) or the four-line signature text itself.
pub fn parse_signature(encoded: &str) -> Result<Signature, String> {
    if let Ok(bytes) = decode_base64(encoded) {
        if let Ok(text) = String::from_utf8(bytes) {
            if let Ok(signature) = Signature::decode(&text) {
                return Ok(signature);
            }
        }
    }
    Signature::decode(encoded.trim()).map_err(|error| format!("invalid update signature: {error}"))
}

pub fn verify_bytes(public_key: &PublicKey, data: &[u8], signature: &str) -> Result<(), String> {
    let signature = parse_signature(signature)?;
    public_key
        .verify(data, &signature, false)
        .map_err(|error| format!("update signature rejected: {error}"))
}

/// Where a downloaded installer waits for the user's "Update now".
pub fn update_dir() -> PathBuf {
    std::env::temp_dir().join("majra-update")
}

fn installer_name(url: &str, version: &str) -> String {
    let last = url
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .split(['?', '#'])
        .next()
        .unwrap_or_default();
    let safe: String = last
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if safe.is_empty() || safe.chars().all(|c| c == '.') {
        format!("Majra_{version}_setup.exe")
    } else {
        safe
    }
}

/// Download the signed installer into `directory`, report progress in whole percents and
/// verify the minisign signature over the finished bytes. A file that fails verification is
/// deleted and never run.
pub async fn download_verified(
    release: &UpdateRelease,
    public_key: &PublicKey,
    directory: &Path,
    mut on_progress: impl FnMut(u8),
) -> Result<PathBuf, String> {
    let client = majra_core::probe::client_builder()
        .timeout(Duration::from_secs(900))
        .user_agent("Majra-updater")
        .build()
        .map_err(|error| error.to_string())?;
    let mut response = client
        .get(&release.url)
        .send()
        .await
        .map_err(|error| format!("could not download the update: {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "the update download answered HTTP {}",
            response.status().as_u16()
        ));
    }
    let total = response.content_length().filter(|length| *length > 0);

    tokio::fs::create_dir_all(directory)
        .await
        .map_err(|error| error.to_string())?;
    let target = directory.join(installer_name(&release.url, &release.version));
    let mut file = tokio::fs::File::create(&target)
        .await
        .map_err(|error| error.to_string())?;

    use tokio::io::AsyncWriteExt;
    let mut done: u64 = 0;
    let mut reported: i16 = -1;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("the update download was interrupted: {error}"))?
    {
        file.write_all(&chunk)
            .await
            .map_err(|error| error.to_string())?;
        done += chunk.len() as u64;
        if let Some(total) = total {
            let percent = (done.min(total) * 100 / total) as u8;
            let percent = percent.min(99);
            if i16::from(percent) != reported {
                reported = i16::from(percent);
                on_progress(percent);
            }
        }
    }
    file.flush().await.map_err(|error| error.to_string())?;
    drop(file);

    let bytes = tokio::fs::read(&target)
        .await
        .map_err(|error| error.to_string())?;
    if let Err(error) = verify_bytes(public_key, &bytes, &release.signature) {
        let _ = tokio::fs::remove_file(&target).await;
        return Err(error);
    }
    on_progress(100);
    Ok(target)
}

/// Run a verified installer and return immediately; the caller exits so the installer can
/// replace the running files. NSIS installers run silently with `/S` (the same switch the
/// Tauri updater used); MSI packages go through `msiexec`.
pub fn install_verified(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("update installer not found: {}", path.display()));
    }
    #[cfg(target_os = "windows")]
    {
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .map(|value| value.to_ascii_lowercase())
            .unwrap_or_default();
        if extension == "msi" {
            std::process::Command::new("msiexec")
                .arg("/i")
                .arg(path)
                .args(["/passive", "/norestart"])
                .spawn()
                .map(|_| ())
                .map_err(|error| error.to_string())
        } else {
            std::process::Command::new(path)
                .arg("/S")
                .spawn()
                .map(|_| ())
                .map_err(|error| error.to_string())
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("automatic install is only wired on Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(version: &str) -> String {
        format!(
            r#"{{
  "version": "{version}",
  "notes": "  fixes things  ",
  "pub_date": "2026-11-14T18:47:07Z",
  "platforms": {{
    "windows-x86_64": {{ "signature": "c2ln", "url": "https://example.test/Majra_{version}_x64-setup.exe" }}
  }}
}}"#
        )
    }

    #[test]
    fn a_newer_manifest_offers_the_windows_installer() {
        let found = evaluate(&manifest("3.1.0"), "3.0.0", "windows-x86_64")
            .expect("parse")
            .expect("newer release");
        assert_eq!(found.version, "3.1.0");
        assert_eq!(found.notes, "fixes things");
        assert_eq!(found.url, "https://example.test/Majra_3.1.0_x64-setup.exe");
        assert_eq!(found.signature, "c2ln");
    }

    #[test]
    fn a_leading_v_is_tolerated() {
        let found = evaluate(&manifest("v3.1.0"), "3.0.0", "windows-x86_64")
            .expect("parse")
            .expect("newer release");
        assert_eq!(found.version, "3.1.0");
    }

    #[test]
    fn equal_or_older_versions_are_not_offered() {
        assert!(evaluate(&manifest("3.0.0"), "3.0.0", "windows-x86_64")
            .expect("parse")
            .is_none());
        assert!(evaluate(&manifest("2.9.9"), "3.0.0", "windows-x86_64")
            .expect("parse")
            .is_none());
    }

    #[test]
    fn a_platform_variant_and_a_flat_manifest_are_both_understood() {
        let variant = r#"{
          "version": "4.0.0",
          "platforms": { "windows-x86_64-nsis": { "signature": "c2ln", "url": "https://example.test/setup.exe" } }
        }"#;
        let found = evaluate(variant, "3.0.0", "windows-x86_64")
            .expect("parse")
            .expect("newer");
        assert_eq!(found.url, "https://example.test/setup.exe");

        let flat = r#"{ "version": "4.0.0", "url": "https://example.test/flat.exe", "signature": "c2ln" }"#;
        let found = evaluate(flat, "3.0.0", "windows-x86_64")
            .expect("parse")
            .expect("newer");
        assert_eq!(found.url, "https://example.test/flat.exe");
    }

    #[test]
    fn a_manifest_without_this_platform_or_with_bad_json_is_an_error() {
        let other = r#"{ "version": "4.0.0", "platforms": { "darwin-aarch64": { "signature": "c2ln", "url": "https://example.test/a.dmg" } } }"#;
        assert!(evaluate(other, "3.0.0", "windows-x86_64").is_err());
        assert!(evaluate("{ nope", "3.0.0", "windows-x86_64").is_err());
    }

    #[test]
    fn installer_file_names_cannot_escape_the_update_folder() {
        assert_eq!(
            installer_name(
                "https://example.test/Majra_3.1.0_x64-setup.exe?token=1",
                "3.1.0"
            ),
            "Majra_3.1.0_x64-setup.exe"
        );
        assert_eq!(
            installer_name("https://example.test/../../evil.exe", "3.1.0"),
            "evil.exe"
        );
        assert_eq!(
            installer_name("https://example.test/", "3.1.0"),
            "Majra_3.1.0_setup.exe"
        );
    }

    #[test]
    fn the_shipped_public_key_decodes() {
        let key = parse_public_key(PUBLIC_KEY).expect("public key");
        assert_eq!(
            key.untrusted_comment(),
            Some("untrusted comment: minisign public key: 9BD05B37A630B2A6")
        );
        assert!(parse_public_key("not a key").is_err());
    }

    #[test]
    fn a_well_formed_signature_from_another_key_is_refused() {
        let key = parse_public_key(PUBLIC_KEY).expect("public key");
        let mut local = vec![0u8; 74];
        local[0] = b'E';
        local[1] = b'd';
        let global = vec![0u8; 64];
        let text = format!(
            "untrusted comment: test\n{}\ntrusted comment: test\n{}\n",
            STANDARD.encode(&local),
            STANDARD.encode(&global)
        );
        let encoded = STANDARD.encode(text.as_bytes());
        assert!(parse_signature(&encoded).is_ok());
        assert!(verify_bytes(&key, b"installer bytes", &encoded).is_err());
        assert!(verify_bytes(&key, b"installer bytes", "garbage").is_err());
    }
}
