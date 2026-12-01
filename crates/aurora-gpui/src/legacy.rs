//! Read-only migration of this application's WebKit display preferences on macOS.
//! WebView query caches are disposable; SQLite vocabulary and model files are reused.
use crate::preferences::{Preferences, MODELS, SOURCES};
use serde_json::Value;
use std::path::Path;
#[cfg(target_os = "macos")]
use std::path::PathBuf;
pub fn from_display_settings(value: &Value) -> Preferences {
    let mut prefs = Preferences::default();
    if value["language"] == "en" {
        prefs.language = "en".into();
    }
    if let Some(scale) = value["scale"].as_f64() {
        prefs.scale = (scale as f32).clamp(0.5, 2.);
    }
    if let Some(font) = value["font"]
        .as_str()
        .filter(|s| !s.trim().is_empty() && *s != "system")
    {
        prefs.font = font.to_owned();
    }
    if let Some(model) = value["localModel"]
        .as_str()
        .and_then(|id| MODELS.iter().position(|m| *m == id))
    {
        prefs.model = model;
    }
    if value["llmDownloadSource"] == "official" {
        prefs.download_source = "official".into();
    }
    if let Some(key) = value["merriamWebsterApiKey"].as_str() {
        prefs.api_key = key.trim().chars().take(128).collect();
    }
    let prompts: Value =
        serde_json::from_str(include_str!("../../../config/prompts.json")).unwrap();
    for (key, legacy, target) in [
        (
            "dictionarySystemPrompt",
            "legacyDictionarySystemPrompts",
            &mut prefs.dictionary_prompt,
        ),
        (
            "translationSystemPrompt",
            "legacyTranslationSystemPrompts",
            &mut prefs.translation_prompt,
        ),
    ] {
        if let Some(text) = value[key].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            if !prompts[legacy]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(text)))
            {
                *target = text.chars().take(8000).collect();
            }
        }
    }
    if let Some(count) = value["cacheLimit"]
        .as_u64()
        .filter(|n| [50, 100, 200, 500].contains(n))
    {
        prefs.cache_limit = count as usize;
    }
    for (key, target) in [
        ("enabledSources", &mut prefs.enabled_sources),
        ("sourceOrder", &mut prefs.source_order),
    ] {
        if let Some(list) = value[key].as_array() {
            let mut next = vec![];
            for source in list.iter().filter_map(Value::as_str) {
                if let Some(i) = SOURCES.iter().position(|s| *s == source) {
                    if !next.contains(&i) {
                        next.push(i);
                    }
                }
            }
            if !next.is_empty() {
                *target = next;
            }
        }
    }
    prefs.theme = match value["theme"].as_str() {
        Some("red") => 0xdf5d68,
        Some("orange") => 0xeb8c43,
        Some("yellow") => 0xd9a91c,
        Some("green") => 0x49a86e,
        Some("blue") => 0x4e86d8,
        Some("purple") => 0x706bdd,
        Some("violet") => 0x9a67cd,
        Some("black") => 0x112831,
        _ => 0x087977,
    };
    prefs.dark = value["theme"] == "black";
    prefs
}
pub fn load_default_profile(native_path: &Path) -> Option<Preferences> {
    #[cfg(target_os = "macos")]
    {
        let base = directories::BaseDirs::new()?;
        // Isolated QA data must never read real application settings.
        if native_path.parent()? != base.data_dir().join("com.aurora.dictionary") {
            return None;
        }
        let root = base
            .home_dir()
            .join("Library/WebKit/com.aurora.dictionary/WebsiteData/Default");
        let mut databases = vec![];
        find_databases(&root, 0, &mut databases);
        for path in databases {
            let Ok(db) = rusqlite::Connection::open_with_flags(
                path,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
                    | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
            ) else {
                continue;
            };
            let value = read_key(&db, "aurora-dictionary-display-settings");
            if let Some(value) = value.and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
                let mut prefs = from_display_settings(&value);
                if let Some(count) = read_key(&db, "aurora-vocabulary-quiz-count")
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    prefs.quiz_count = count.clamp(1, 50);
                }
                return Some(prefs);
            }
        }
    }
    let _ = native_path;
    None
}
#[cfg(target_os = "macos")]
fn find_databases(root: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    if depth > 6 || found.len() >= 20 {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                find_databases(&path, depth + 1, found);
            } else if path
                .file_name()
                .is_some_and(|n| n == "localstorage.sqlite3")
            {
                found.push(path);
            }
        }
    }
}
#[cfg(target_os = "macos")]
fn read_key(db: &rusqlite::Connection, key: &str) -> Option<String> {
    let value: rusqlite::types::Value = db
        .query_row(
            "SELECT value FROM ItemTable WHERE key=?1 LIMIT 1",
            [key],
            |r| r.get(0),
        )
        .ok()?;
    match value {
        rusqlite::types::Value::Text(text) => Some(text),
        rusqlite::types::Value::Blob(bytes) => {
            if let Ok(text) = String::from_utf8(bytes.clone()) {
                if !text.contains('\0') {
                    return Some(text);
                }
            }
            String::from_utf16(
                &bytes
                    .chunks_exact(2)
                    .map(|p| u16::from_le_bytes([p[0], p[1]]))
                    .collect::<Vec<_>>(),
            )
            .ok()
        }
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn legacy_settings_keep_model_sources_prompts_and_language() {
        let prefs = from_display_settings(
            &json!({"theme":"black","language":"en","enabledSources":["youdao","local","youdao"],"sourceOrder":["youdao","local"],"localModel":"qwen3-1.7b","dictionarySystemPrompt":"custom prompt","cacheLimit":200}),
        );
        assert!(prefs.dark);
        assert_eq!(prefs.model, 1);
        assert_eq!(prefs.enabled_sources, vec![2, 0]);
        assert_eq!(prefs.dictionary_prompt, "custom prompt");
        assert_eq!(prefs.language, "en");
        assert_eq!(prefs.cache_limit, 200);
    }
    #[test]
    fn isolated_test_data_never_loads_real_profile() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_default_profile(&dir.path().join("gpui-preferences.json")).is_none());
    }
}
