//! Window-only preferences that are not part of the download settings file.

use std::path::PathBuf;

use majra_app::settings::data_dir;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UiPrefs {
    pub theme: String,
    pub lang: String,
    pub low_ram: bool,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            lang: "en".into(),
            low_ram: true,
        }
    }
}

fn path() -> PathBuf {
    data_dir().join("ui.json")
}

pub fn load() -> UiPrefs {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save(prefs: &UiPrefs) -> Result<(), String> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let target = path();
    let staging = target.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(prefs).map_err(|error| error.to_string())?;
    std::fs::write(&staging, text).map_err(|error| error.to_string())?;
    std::fs::rename(&staging, &target).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_original_ui() {
        let prefs = UiPrefs::default();
        assert_eq!(prefs.theme, "dark");
        assert_eq!(prefs.lang, "en");
        assert!(prefs.low_ram);
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let prefs: UiPrefs = serde_json::from_str(r#"{"theme":"light"}"#).unwrap();
        assert_eq!(prefs.theme, "light");
        assert_eq!(prefs.lang, "en");
        assert!(prefs.low_ram);
    }
}
