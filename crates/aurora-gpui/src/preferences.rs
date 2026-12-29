//! Native preference file. Existing vocabulary files are owned by the shared service.
use crate::window_size;
use serde::{Deserialize, Serialize};
use std::path::Path;
pub const SOURCES: [&str; 5] = [
    "local",
    "local_llm",
    "youdao",
    "dictionary",
    "merriam_webster",
];
pub const SOURCE_NAMES: [&str; 5] = [
    "本地查询",
    "本地 AI",
    "有道词典",
    "维基词典",
    "Merriam-Webster",
];
pub const MODELS: [&str; 3] = ["qwen3-0.6b", "qwen3-1.7b", "qwen3-4b"];
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub enabled_sources: Vec<usize>,
    pub source_order: Vec<usize>,
    pub model: usize,
    pub download_source: String,
    pub api_key: String,
    pub dictionary_prompt: String,
    pub translation_prompt: String,
    pub theme: u32,
    pub dark: bool,
    pub language: String,
    pub font: String,
    pub scale: f32,
    pub width: f32,
    pub height: f32,
    pub suggestions: bool,
    pub close_to_tray: bool,
    pub cache_limit: usize,
    pub quiz_count: usize,
}
impl Default for Preferences {
    fn default() -> Self {
        let prompts: serde_json::Value =
            serde_json::from_str(include_str!("../../../config/prompts.json"))
                .expect("bundled prompts");
        Self {
            enabled_sources: vec![0, 1, 2, 3],
            source_order: vec![0, 1, 2, 3, 4],
            model: 0,
            download_source: "mirror".into(),
            api_key: String::new(),
            dictionary_prompt: prompts["dictionarySystemPrompt"].as_str().unwrap().into(),
            translation_prompt: prompts["translationSystemPrompt"].as_str().unwrap().into(),
            theme: 0x087977,
            dark: false,
            language: "zh".into(),
            font: if cfg!(target_os = "macos") {
                ".SystemUIFont"
            } else if cfg!(target_os = "windows") {
                "Segoe UI"
            } else {
                "Noto Sans"
            }
            .into(),
            scale: 1.0,
            width: window_size::DEFAULT_WIDTH,
            height: window_size::DEFAULT_HEIGHT,
            suggestions: true,
            close_to_tray: true,
            cache_limit: 100,
            quiz_count: 10,
        }
    }
}
impl Preferences {
    /// Keep colored labels legible on dark surfaces, including custom themes.
    pub fn accent(&self) -> u32 {
        if !self.dark {
            return self.theme;
        }
        let channel = |shift: u32| -> u32 {
            let n = (self.theme >> shift) & 255u32;
            n + (255 - n) * 55 / 100
        };
        (channel(16) << 16) | (channel(8) << 8) | channel(0)
    }
    pub fn load(path: &Path) -> Self {
        let mut value: Self = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .or_else(|| crate::legacy::load_default_profile(path))
            .unwrap_or_default();
        value.model = value.model.min(2);
        value.language = if value.language == "en" { "en" } else { "zh" }.into();
        if value.download_source != "official" {
            value.download_source = "mirror".into();
        }
        value.api_key = value.api_key.trim().chars().take(128).collect();
        let mut seen = std::collections::HashSet::new();
        value.enabled_sources.retain(|i| *i < 5 && seen.insert(*i));
        value.enabled_sources.truncate(4);
        if value.enabled_sources.is_empty() {
            value.enabled_sources.push(0);
        }
        let mut seen = std::collections::HashSet::new();
        value.source_order.retain(|i| *i < 5 && seen.insert(*i));
        for i in 0..5 {
            if !value.source_order.contains(&i) {
                value.source_order.push(i);
            }
        }
        value.scale = if value.scale.is_finite() {
            value.scale.clamp(0.5, 2.0)
        } else {
            1.0
        };
        (value.width, value.height) = window_size::clamp(value.width, value.height);
        value.quiz_count = value.quiz_count.clamp(1, 50);
        if ![50, 100, 200, 500].contains(&value.cache_limit) {
            value.cache_limit = 100;
        }
        value
    }
    pub fn restore_legacy_size(&mut self, path: &Path, scale: f32) -> bool {
        let value: serde_json::Value = match std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
        {
            Some(v) => v,
            None => return false,
        };
        let (Some(width), Some(height)) = (
            value["main"]["width"].as_f64(),
            value["main"]["height"].as_f64(),
        ) else {
            return false;
        };
        let scale = if scale.is_finite() && scale > 0. {
            scale
        } else {
            1.
        };
        (self.width, self.height) = window_size::clamp(width as f32 / scale, height as f32 / scale);
        true
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let content = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        // UI is the only writer. Keep the last complete document if a write fails.
        let staging = path.with_extension("json.tmp");
        std::fs::write(&staging, content).map_err(|e| e.to_string())?;
        std::fs::rename(staging, path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_configuration_is_unique_and_bounded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prefs.json");
        std::fs::write(&path,r#"{"enabledSources":[0,1,0,1,2],"sourceOrder":[2,0,2,1],"width":9999,"height":1,"scale":3}"#).unwrap();
        let prefs = Preferences::load(&path);
        assert_eq!(prefs.enabled_sources, vec![0, 1, 2]);
        assert_eq!(prefs.source_order, vec![2, 0, 1, 3, 4]);
        assert_eq!(prefs.width, 800.);
        assert_eq!(prefs.height, 500.);
        assert_eq!(prefs.scale, 2.);
    }
    #[test]
    fn legacy_window_size_uses_physical_pixel_scale() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(".window-state.json");
        std::fs::write(&file, r#"{"main":{"width":1600,"height":1440}}"#).unwrap();
        let mut prefs = Preferences::default();
        assert!(prefs.restore_legacy_size(&file, 2.));
        assert_eq!((prefs.width, prefs.height), (800., 720.));
    }
}

#[cfg(test)]
mod window_limit_tests {
    use super::*;
    #[test]
    fn saved_and_legacy_dimensions_respect_both_maximums() {
        let dir = tempfile::tempdir().unwrap();
        let prefs_file = dir.path().join("prefs.json");
        std::fs::write(&prefs_file, r#"{"width":730,"height":2400}"#).unwrap();
        let mut prefs = Preferences::load(&prefs_file);
        assert_eq!((prefs.width, prefs.height), (730., 1000.));
        let legacy = dir.path().join(".window-state.json");
        std::fs::write(&legacy, r#"{"main":{"width":1460,"height":2400}}"#).unwrap();
        assert!(prefs.restore_legacy_size(&legacy, 2.));
        assert_eq!((prefs.width, prefs.height), (730., 1000.));
    }
}
