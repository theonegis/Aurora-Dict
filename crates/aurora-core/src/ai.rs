//! Platform-independent local-AI contracts shared by desktop and mobile.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub fn visible_content(content: &str) -> String {
    let content = content.trim();
    let answer = if let Some((_, answer)) = content.rsplit_once("</think>") {
        answer
    } else if "<think>".starts_with(content) || content.starts_with("<think>") {
        return String::new();
    } else {
        content
    };
    answer
        .trim()
        .trim_start_matches("```text")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim()
        .to_string()
}

pub fn known_english_only(content: &str, word: &str, evidence: &str) -> bool {
    let allowed = evidence
        .split(|c: char| !c.is_ascii_alphabetic())
        .chain(std::iter::once(word))
        .map(str::to_ascii_lowercase)
        .collect::<HashSet<_>>();
    content
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|s| !s.is_empty())
        .all(|s| allowed.contains(&s.to_ascii_lowercase()))
}

pub fn validate_generated(content: &str) -> Result<(), String> {
    let (mut last, mut run) = (None, 0);
    for c in content.chars() {
        run = if last == Some(c) { run + 1 } else { 1 };
        last = Some(c);
        if run >= 32 && !c.is_whitespace() {
            return Err("模型输出重复异常，请重试。".into());
        }
    }
    Ok(())
}

pub fn is_han(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{323af}')
}
fn chinese(text: &str) -> bool {
    text.chars().any(is_han)
}

pub fn translation_needs_retry(source: &str, translation: &str, to_english: bool) -> bool {
    let comparable = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let a = comparable(source);
    let b = comparable(translation);
    if a.is_empty() || b.is_empty() || a == b {
        return true;
    }
    if to_english {
        source.chars().filter(|c| is_han(*c)).count() >= 2
            && translation
                .chars()
                .filter(|c| c.is_ascii_alphabetic())
                .count()
                < 2
    } else {
        source.chars().filter(|c| c.is_ascii_alphabetic()).count() >= 2 && !chinese(translation)
    }
}

pub fn mobile_prompt(
    kind: &str,
    input: &str,
    system: &str,
    evidence: &str,
    options: &[String],
) -> Result<String, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("请输入要处理的内容。".into());
    }
    if input.chars().count() > 4000
        || system.chars().count() > 4000
        || evidence.chars().count() > 2000
    {
        return Err("输入过长，请缩短内容后重试。".into());
    }
    let (system, user) = match kind {
        "lookup" => (system.to_owned(), format!("请查询：{input}\n本地词典参考（释义、词性与音标以此为准）：{evidence}\n/no_think")),
        "translate" => (format!("{system}\nYou are a translator. Translate the text inside <source> into {}. Never copy the source. Return only the translation.", if chinese(input) {"English"} else {"Simplified Chinese"}),
            format!("Translate into {}.\n<source>{input}</source>\n/no_think", if chinese(input) {"English"} else {"Simplified Chinese（简体中文）"})),
        "mnemonic" => (
            "把给定的构词或词义资料改写成一句易记的中文提示。只使用资料中的关联，不得新增词根、词源或近义关系。不重复字段名，不列清单，直接说如何记住这个词。没有资料才说资料不足。".into(),
            format!("{input}\n{evidence}\n用一句自然中文说明如何记住上面的单词。\n/no_think")),
        "quiz" => (
            "Write a vocabulary exercise. Return ONLY JSON: {\"sentence\":\"one short English sentence containing the exact target word\",\"translation\":\"该句的完整中文翻译\",\"explanation\":\"用中文说明目标词在句中的含义\"}. The translation and explanation MUST be Chinese. Example for target learn: {\"sentence\":\"We can learn a new skill every day.\",\"translation\":\"我们每天都能学会一项新技能。\",\"explanation\":\"这里表示学会新技能，情态动词后使用动词原形。\"}.".into(),
            format!("为英文单词 {input} 写一句自然英文例句，必须包含该单词原形且仅一次，不要挖空。Use the EXACT word {input}; do not change its spelling or inflection. If it is a verb, use can {input}.\n不能包含其他选项：{}。sentence 为完整英文句；translation 是仅中文的完整译文；explanation 是仅中文的简短选词解释，译文不能出现目标英文单词。\nReference meaning and required context:\n{evidence}\n/no_think", options.iter().filter(|s| !s.eq_ignore_ascii_case(input)).cloned().collect::<Vec<_>>().join(", "))),
        _ => return Err("不支持的 AI 任务。".into()),
    };
    // Qwen3's non-thinking assistant prefix also prevents long hidden reasoning.
    let safe = |s: String| s.replace("<|im_start|>", "").replace("<|im_end|>", "");
    Ok(format!("<|im_start|>system\n{}<|im_end|>\n<|im_start|>user\n{}<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n", safe(system), safe(user)))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizContent {
    pub sentence: String,
    pub translation: String,
    pub explanation: String,
}

pub fn word_spans(text: &str, word: &str) -> Vec<(usize, usize)> {
    if word.is_empty() {
        return vec![];
    }
    let lower = text.to_ascii_lowercase();
    lower
        .match_indices(&word.to_ascii_lowercase())
        .filter_map(|(start, _)| {
            let end = start + word.len();
            let before = start == 0 || !lower.as_bytes()[start - 1].is_ascii_alphabetic();
            let after = end == lower.len() || !lower.as_bytes()[end].is_ascii_alphabetic();
            (before && after).then_some((start, end))
        })
        .collect()
}

pub fn quiz_content(word: &str, options: &[String], raw: &str) -> Result<QuizContent, String> {
    if options.len() != 4
        || options
            .iter()
            .map(|s| s.to_lowercase())
            .collect::<HashSet<_>>()
            .len()
            != 4
        || options
            .iter()
            .filter(|s| s.eq_ignore_ascii_case(word))
            .count()
            != 1
    {
        return Err("题目需要四个不同的选项且包含目标词。".into());
    }
    let visible = visible_content(raw);
    let (start, end) = (
        visible.find('{').ok_or("模型未返回题目 JSON。")?,
        visible.rfind('}').ok_or("题目 JSON 不完整。")?,
    );
    if end <= start {
        return Err("题目 JSON 无效。".into());
    }
    let mut q: QuizContent =
        serde_json::from_str(&visible[start..=end]).map_err(|_| "题目 JSON 格式无效。")?;
    q.sentence = q.sentence.trim().to_owned();
    q.translation = q.translation.trim().to_owned();
    q.explanation = q.explanation.trim().to_owned();
    if !(10..=500).contains(&q.sentence.len())
        || q.translation.len() > 500
        || q.explanation.len() > 600
        || !chinese(&q.translation)
        || !chinese(&q.explanation)
        || chinese(&q.sentence)
        || !word_spans(&q.translation, word).is_empty()
    {
        return Err("题目译文或解释不符合要求，请重新生成。".into());
    }
    let spans = word_spans(&q.sentence, word);
    if spans.len() != 1
        || q.sentence.contains("____")
        || options
            .iter()
            .filter(|s| !s.eq_ignore_ascii_case(word))
            .any(|s| !word_spans(&q.sentence, s).is_empty())
    {
        return Err("例句须包含一次目标词且不能泄露其他选项。".into());
    }
    let (start, end) = spans[0];
    q.sentence.replace_range(start..end, "____");
    Ok(q)
}

/// On a rejected quiz, anchor the exact target before the model continues.
/// Only a short, validated sentence opening is fixed; the model writes the
/// remainder, Chinese translation and explanation. No inflected answer slips in.
pub fn quiz_completion_prefix(word: &str, prefix: &str) -> Result<String, String> {
    if prefix.is_empty() {
        return Ok(String::new());
    }
    if prefix.len() > 100
        || !prefix.ends_with(' ')
        || word_spans(prefix, word).len() != 1
        || prefix
            .chars()
            .any(|c| !c.is_ascii_alphabetic() && c != ' ' && c != '-' && c != '\'')
    {
        return Err("题目句首不符合目标单词要求。".into());
    }
    let quoted = serde_json::to_string(prefix).map_err(|e| e.to_string())?;
    Ok(format!(
        "{{\"sentence\":{}",
        quoted.strip_suffix('"').unwrap()
    ))
}

/// Constrain the model to the three quiz fields. English stays English even
/// when a small bilingual model tries to switch languages mid-sentence.
/// When a sentence opening is prefilled, constrain only its continuation.
pub fn quiz_grammar(prefilled: bool) -> String {
    let opening = if prefilled {
        ""
    } else {
        r#""{\"sentence\":\"" "#
    };
    format!(
        r#"root ::= {opening}english "\",\"translation\":\"" text "\",\"explanation\":\"" text "\"}}"
english ::= [A-Za-z0-9 ,.!?;:'()/-]+
text ::= [^"\\\x7F\x00-\x1F]+
"#
    )
}
