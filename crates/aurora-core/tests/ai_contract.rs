use aurora_core::ai::{known_english_only, mobile_prompt, quiz_content, visible_content};

#[test]
fn reasoning_is_hidden_until_answer() {
    assert_eq!(visible_content("<think>private"), "");
    assert_eq!(visible_content("<think>x</think>\n你好"), "你好");
}

#[test]
fn mnemonic_cannot_add_unknown_relations() {
    assert!(known_english_only(
        "由 un 和 happy 联想",
        "unhappy",
        "un happy"
    ));
    assert!(!known_english_only("来自 Latin", "unhappy", "un happy"));
}

#[test]
fn quiz_has_one_gap_and_keeps_answer_out_of_hint() {
    let raw = r#"{"sentence":"The good news made her smile.","translation":"好消息让她微笑。","explanation":"这里需要表示好的形容词。"}"#;
    let options = vec!["good".into(), "book".into(), "run".into(), "cold".into()];
    let q = quiz_content("good", &options, raw).unwrap();
    assert_eq!(q.sentence, "The ____ news made her smile.");
    assert!(quiz_content("bad", &options, raw).is_err());
    assert!(quiz_content("good", &options, &raw.replace("news", "消息")).is_err());
    assert!(quiz_content(
        "good",
        &options,
        &raw.replace("good news", "good good news")
    )
    .is_err());
    assert!(quiz_content("good", &options, &raw.replace("好消息", "good消息")).is_err());
}

#[test]
fn prompts_choose_translation_direction_and_disable_thinking() {
    let p = mobile_prompt("translate", "你好", "Translate", "", &[]).unwrap();
    assert!(p.contains("English"));
    assert!(p.ends_with("<think>\n\n</think>\n\n"));
    assert!(mobile_prompt("lookup", " ", "", "", &[]).is_err());
}

#[test]
fn translation_must_change_language_and_quiz_blanks_whole_words() {
    use aurora_core::ai::translation_needs_retry;
    assert!(translation_needs_retry("Hello.", "hello!", false));
    assert!(translation_needs_retry("Hello world", "Hi world", false));
    assert!(!translation_needs_retry("Hello world", "你好世界", false));
    assert!(translation_needs_retry("你好", "您好", true));
    assert!(!translation_needs_retry("你好", "Hello", true));
    let options = vec!["he".into(), "she".into(), "we".into(), "they".into()];
    let raw = r#"{"sentence":"The cat sleeps.","translation":"猫在睡觉。","explanation":"这里需要主语。"}"#;
    assert!(quiz_content("he", &options, raw).is_err());
    let raw = r#"{"sentence":"He found the key.","translation":"他找到了钥匙。","explanation":"he 是表示他的主格代词。"}"#;
    assert_eq!(
        quiz_content("he", &options, raw).unwrap().sentence,
        "____ found the key."
    );
}

#[test]
fn quiz_retry_prefix_preserves_the_exact_target() {
    use aurora_core::ai::quiz_completion_prefix;
    assert_eq!(
        quiz_completion_prefix("discover", "We can discover ").unwrap(),
        "{\"sentence\":\"We can discover "
    );
    assert!(quiz_completion_prefix("discover", "We discovered ").is_err());
    assert!(quiz_completion_prefix("good", "Good good ").is_err());
    assert!(quiz_completion_prefix("good", "Good\" ").is_err());
}
