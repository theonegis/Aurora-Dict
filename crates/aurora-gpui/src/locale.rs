use serde_json::Value;
use std::{collections::HashMap, sync::OnceLock};
pub fn text(language: &str, value: &str) -> String {
    if language != "en" {
        return value.to_owned();
    }
    static EN: OnceLock<HashMap<String, String>> = OnceLock::new();
    let map = EN.get_or_init(|| {
        let original: Value = serde_json::from_str(include_str!("../../../config/locales.json"))
            .expect("bundled locales");
        let mut map = HashMap::new();
        for (key, zh) in original["zh"].as_object().unwrap() {
            if let (Some(zh), Some(en)) = (zh.as_str(), original["en"][key].as_str()) {
                map.insert(zh.into(), en.into());
            }
        }
        let extra: HashMap<String, String> =
            serde_json::from_str(include_str!("native-en.json")).expect("native locales");
        map.extend(extra);
        map
    });
    map.get(value).cloned().unwrap_or_else(|| value.to_owned())
}
pub fn format(language: &str, template: &str, values: &[&str]) -> String {
    let mut result = text(language, template);
    for (i, value) in values.iter().enumerate() {
        result = result.replace(&std::format!("{{{i}}}"), value);
    }
    result
}
#[cfg(test)]
mod tests {
    #[test]
    fn languages_share_the_same_semantic_labels() {
        assert_eq!(super::text("en", "生词汇总"), "Word list");
        assert_eq!(super::text("zh", "生词汇总"), "生词汇总");
        assert_eq!(super::text("en", "serendipity"), "serendipity");
    }
}
