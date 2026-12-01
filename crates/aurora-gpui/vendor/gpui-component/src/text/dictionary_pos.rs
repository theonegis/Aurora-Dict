//! Opt-in dictionary typography without changing Markdown or selection offsets.
use gpui::{FontStyle, FontWeight, SharedString, TextRun};
use regex::Regex;
use std::{ops::Range, sync::OnceLock};

/// Byte ranges of standalone POS labels and explicit line-leading abbreviations.
pub fn dictionary_pos_ranges(text: &str) -> Vec<Range<usize>> {
    static LABEL: OnceLock<Regex> = OnceLock::new();
    static PREFIX: OnceLock<Regex> = OnceLock::new();
    let abbreviation = "adj|adv|aux|prep|pron|conj|interj|int|art|num|det|modal|phr|vt|vi|v|n|a";
    let label = LABEL.get_or_init(|| Regex::new(&format!(r"(?i)^(?:(?:{abbreviation})\.?|noun|verb|adjective|adverb|pronoun|preposition|conjunction|interjection|determiner|article|numeral|auxiliary verb|modal verb|transitive verb|intransitive verb|r|s)(?:\s*(?:[,;/&+]|and)\s*(?:(?:{abbreviation})\.?|noun|verb|adjective|adverb))*$")).unwrap());
    let trimmed = text.trim();
    if !trimmed.is_empty() && label.is_match(trimmed) {
        let start = text.find(trimmed).unwrap();
        return vec![start..start + trimmed.len()];
    }
    let prefix = PREFIX.get_or_init(|| Regex::new(&format!(r"(?im)^[\t ]*((?:{abbreviation})\.(?:[\t ]*[,;/&+]?[\t ]*(?:{abbreviation})\.)*)(?:\s|[^A-Za-z]|$)")).unwrap());
    prefix
        .captures_iter(text)
        .filter_map(|c| c.get(1).map(|m| m.range()))
        .collect()
}

pub(super) fn style_runs(text: &str, runs: Vec<TextRun>, family: &SharedString) -> Vec<TextRun> {
    let ranges = dictionary_pos_ranges(text);
    if ranges.is_empty() {
        return runs;
    }
    let mut styled = Vec::new();
    let mut offset = 0;
    for run in runs {
        let end = offset + run.len;
        let mut cuts = vec![offset, end];
        for range in &ranges {
            for boundary in [range.start, range.end] {
                if boundary > offset && boundary < end {
                    cuts.push(boundary);
                }
            }
        }
        cuts.sort_unstable();
        cuts.dedup();
        for segment in cuts.windows(2) {
            let mut part = run.clone();
            part.len = segment[1] - segment[0];
            if ranges.iter().any(|r| r.contains(&segment[0])) {
                part.font.family = family.clone();
                part.font.weight = FontWeight::BOLD;
                part.font.style = FontStyle::Italic;
            }
            styled.push(part);
        }
        offset = end;
    }
    styled
}
