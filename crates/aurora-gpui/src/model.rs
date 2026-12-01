use serde_json::Value;

#[derive(Default)]
pub struct Navigation {
    pub query: String,
    pub source: usize,
    pub result: Value,
    pub history: Vec<(String, usize, Value)>,
}
impl Navigation {
    pub fn follow(&mut self, word: String) {
        if word.trim().is_empty() || word == self.query {
            return;
        }
        self.history
            .push((self.query.clone(), self.source, self.result.clone()));
        if self.history.len() > 100 {
            self.history.remove(0);
        }
        self.query = word;
        self.result = Value::Null;
    }
    pub fn back(&mut self) {
        if let Some((query, source, result)) = self.history.pop() {
            self.query = query;
            self.source = source;
            self.result = result;
        }
    }
}
pub fn quiz_queue(entries: &[Value], count: usize, mut draw: impl FnMut() -> f64) -> Vec<Value> {
    let mut pool: Vec<_> = entries
        .iter()
        .filter(|e| {
            let word = e["word"].as_str().unwrap_or("").trim();
            !word.is_empty()
                && word.len() <= 40
                && word.split('\'').count() <= 2
                && word
                    .split('\'')
                    .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphabetic()))
        })
        .cloned()
        .collect();
    pool.sort_by_key(|v| {
        (
            std::cmp::Reverse(v["createdAt"].as_i64().unwrap_or(0)),
            std::cmp::Reverse(v["id"].as_i64().unwrap_or(0)),
        )
    });
    let length = pool.len();
    let mut pool: Vec<_> = pool
        .into_iter()
        .enumerate()
        .map(|(i, e)| {
            (
                e,
                if length <= 1 {
                    5.0
                } else {
                    5.0 - 4.0 * i as f64 / (length - 1) as f64
                },
            )
        })
        .collect();
    let mut queue = vec![];
    while queue.len() < count.clamp(1, 50).min(length) {
        let mut value = draw().clamp(0.0, 0.999999999) * pool.iter().map(|p| p.1).sum::<f64>();
        let index = pool
            .iter()
            .position(|p| {
                value -= p.1;
                value < 0.0
            })
            .unwrap_or(pool.len() - 1);
        queue.push(pool.remove(index).0);
    }
    queue
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn graph_navigation_restores_source_and_result() {
        let mut nav = Navigation {
            query: "still".into(),
            source: 2,
            result: json!({"word":"still"}),
            ..Default::default()
        };
        nav.follow("quiet".into());
        assert_eq!(nav.query, "quiet");
        assert_eq!(nav.history.len(), 1);
        nav.back();
        assert_eq!(nav.query, "still");
        assert_eq!(nav.source, 2);
        assert_eq!(nav.result["word"], "still");
        assert!(nav.history.is_empty());
    }
    #[test]
    fn long_graph_history_keeps_the_most_recent_word() {
        let mut nav = Navigation {
            query: "word0".into(),
            ..Default::default()
        };
        for i in 1..=105 {
            nav.follow(format!("word{i}"));
        }
        assert_eq!(nav.history.len(), 100);
        nav.back();
        assert_eq!(nav.query, "word104");
    }
    #[test]
    fn quiz_excludes_words_rejected_by_the_generator() {
        let entries = vec![
            serde_json::json!({"word":"a".repeat(41)}),
            serde_json::json!({"word":"good"}),
        ];
        let queue = quiz_queue(&entries, 50, || 0.);
        assert_eq!(queue.len(), 1);
        assert_eq!(queue[0]["word"], "good");
    }
    #[test]
    fn quiz_queue_prefers_new_words_and_never_repeats() {
        let entries = vec![
            json!({"id":1,"word":"old","createdAt":1}),
            json!({"id":2,"word":"new","createdAt":2}),
            json!({"id":3,"word":"two words","createdAt":3}),
        ];
        let queue = quiz_queue(&entries, 50, || 0.0);
        assert_eq!(queue.len(), 2);
        assert_eq!(queue[0]["word"], "new");
        assert_eq!(queue[1]["word"], "old");
    }
}

/// Preserve dictionary POS groups and individual definitions for the numbered UI.
pub fn local_senses(entry: &Value) -> Vec<(String, Vec<String>)> {
    const POS: &[&str] = &[
        "n", "v", "vt", "vi", "a", "adj", "adv", "prep", "pron", "conj", "art", "aux", "int",
        "num", "phr",
    ];
    let translation = entry["translation"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| entry["definition"].as_str())
        .unwrap_or("");
    let fallback = entry["pos"]
        .as_str()
        .filter(|s| POS.contains(&s.trim().trim_end_matches('.').to_ascii_lowercase().as_str()))
        .unwrap_or("释义");
    let mut groups: Vec<(String, Vec<String>)> = vec![];
    for chunk in translation
        .split(['；', ';', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let mut body = chunk;
        let mut label = String::new();
        while let Some((prefix, rest)) = body.split_once('.') {
            if !POS.contains(&prefix.trim().to_ascii_lowercase().as_str()) {
                break;
            }
            label.push_str(prefix.trim());
            label.push('.');
            body = rest.trim_start();
        }
        if !label.is_empty() {
            groups.push((label, vec![]));
        }
        if groups.is_empty() {
            groups.push((fallback.to_owned(), vec![]));
        }
        if !body.is_empty() {
            groups.last_mut().unwrap().1.push(body.to_owned());
        }
    }
    groups
}

/// A one-line summary; Markdown headings and whitespace are presentation only.
pub fn note_preview(markdown: &str) -> String {
    markdown
        .lines()
        .map(str::trim)
        .filter(|s| !s.starts_with('#'))
        .collect::<Vec<_>>()
        .join(" ")
        .replace("**", "")
        .replace("__", "")
        .replace('`', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
