use serde_json::Value;
use std::{
    collections::{HashSet, VecDeque},
    path::Path,
};
#[derive(Default)]
pub struct QueryCache {
    entries: VecDeque<(String, Value)>,
}
impl QueryCache {
    pub fn load(path: &Path) -> Self {
        let entries: VecDeque<(String, Value)> = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut cache = Self::default();
        for (key, value) in entries {
            cache.insert(key, value, 500);
        }
        cache
    }
    pub fn get(&mut self, key: &str) -> Option<Value> {
        let index = self.entries.iter().position(|e| e.0 == key)?;
        let item = self.entries.remove(index)?;
        let value = item.1.clone();
        let word = key_parts(key).0;
        self.touch_word(&word);
        self.entries.push_back(item);
        Some(value)
    }
    pub fn insert(&mut self, key: String, value: Value, limit: usize) {
        let identity = key_parts(&key);
        self.entries.retain(|e| key_parts(&e.0) != identity);
        self.entries.push_back((key, value));
        self.touch_word(&identity.0);
        self.trim(limit);
    }
    fn touch_word(&mut self, word: &str) {
        let mut siblings = VecDeque::new();
        self.entries.retain(|entry| {
            if key_parts(&entry.0).0 == word {
                siblings.push_back(entry.clone());
                false
            } else {
                true
            }
        });
        self.entries.append(&mut siblings);
    }
    pub fn trim(&mut self, limit: usize) {
        while self.len() > limit.min(500) {
            let Some(oldest) = self.entries.front().map(|e| key_parts(&e.0).0) else {
                break;
            };
            self.entries.retain(|e| key_parts(&e.0).0 != oldest);
        }
    }
    pub fn snapshot(&self) -> Value {
        serde_json::to_value(&self.entries).unwrap_or(Value::Null)
    }
    pub fn len(&self) -> usize {
        self.entries
            .iter()
            .map(|e| key_parts(&e.0).0)
            .collect::<HashSet<_>>()
            .len()
    }
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}
// JSON avoids ambiguity when a query or prompt contains a pipe. Read older native keys too.
fn key_parts(key: &str) -> (String, Option<String>) {
    if let Ok(Value::Array(parts)) = serde_json::from_str::<Value>(key) {
        if let (Some(word), Some(source)) = (parts.first().and_then(Value::as_str), parts.get(1)) {
            return (word.to_owned(), Some(source.to_string()));
        }
    }
    let mut parts = key.splitn(3, '|');
    (
        parts.next().unwrap_or(key).to_owned(),
        parts.next().map(str::to_owned),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn lru_is_bounded_and_access_refreshes_recency() {
        let mut cache = QueryCache::default();
        cache.insert("A".into(), json!(1), 2);
        cache.insert("B".into(), json!(2), 2);
        assert_eq!(cache.get("A"), Some(json!(1)));
        cache.insert("C".into(), json!(3), 2);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.get("B"), None);
        assert_eq!(cache.get("A"), Some(json!(1)));
    }
    #[test]
    fn cache_restores_exact_case_sensitive_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache.json");
        let mut cache = QueryCache::default();
        cache.insert("Polish".into(), json!("language"), 50);
        cache.insert("polish".into(), json!("shine"), 50);
        std::fs::write(&path, cache.snapshot().to_string()).unwrap();
        let mut restored = QueryCache::load(&path);
        assert_eq!(restored.get("Polish"), Some(json!("language")));
        assert_eq!(restored.get("polish"), Some(json!("shine")));
    }

    #[test]
    fn capacity_counts_words_and_keeps_all_enabled_sources() {
        let mut cache = QueryCache::default();
        for word in ["good", "kind"] {
            for source in 0..4 {
                cache.insert(
                    json!([word, source, null]).to_string(),
                    json!({"word":word}),
                    2,
                );
            }
        }
        assert_eq!(cache.len(), 2);
        assert!(cache.get(&json!(["good", 0, null]).to_string()).is_some());
        cache.insert(
            json!(["new", 0, null]).to_string(),
            json!({"word":"new"}),
            2,
        );
        for source in 0..4 {
            assert!(cache
                .get(&json!(["good", source, null]).to_string())
                .is_some());
            assert!(cache
                .get(&json!(["kind", source, null]).to_string())
                .is_none());
        }
    }
    #[test]
    fn changing_ai_prompt_replaces_only_that_words_ai_variant() {
        let mut cache = QueryCache::default();
        let local = json!(["a|b", 0, null]).to_string();
        let old = json!(["a|b", 1, [0, "old"]]).to_string();
        let new = json!(["a|b", 1, [0, "new"]]).to_string();
        cache.insert(local.clone(), json!("local"), 50);
        cache.insert(old.clone(), json!("old"), 50);
        cache.insert(new.clone(), json!("new"), 50);
        assert_eq!(cache.len(), 1);
        assert!(cache.get(&old).is_none());
        assert_eq!(cache.get(&local), Some(json!("local")));
        assert_eq!(cache.get(&new), Some(json!("new")));
    }

    #[test]
    fn receiving_another_source_refreshes_the_whole_words_recency() {
        let mut cache = QueryCache::default();
        cache.insert(json!(["good", 0, null]).to_string(), json!(0), 2);
        cache.insert(json!(["kind", 0, null]).to_string(), json!(0), 2);
        cache.insert(json!(["good", 2, null]).to_string(), json!(2), 2);
        cache.insert(json!(["new", 0, null]).to_string(), json!(0), 2);
        assert!(cache.get(&json!(["good", 0, null]).to_string()).is_some());
        assert!(cache.get(&json!(["good", 2, null]).to_string()).is_some());
        assert!(cache.get(&json!(["kind", 0, null]).to_string()).is_none());
    }
}
