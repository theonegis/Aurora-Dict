//! Opt-in local inference smoke test. Uses isolated SQLite data and an existing model.
//! cargo run --example verify_ai -- /absolute/path/Qwen3-1.7B-Q8_0.gguf
use aurora_desktop_services::{dispatch::invoke, AppHandle};
use serde_json::json;
use std::path::PathBuf;
#[tokio::main]
async fn main() -> Result<(), String> {
    let model = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("Pass an existing Qwen3-1.7B-Q8_0.gguf path")?,
    );
    if !model.is_file() {
        return Err("Model file does not exist".into());
    }
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let models = dir.path().join("local-llm");
    std::fs::create_dir(&models).map_err(|e| e.to_string())?;
    let target = models.join("Qwen3-1.7B-Q8_0.gguf");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&model, &target).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    std::fs::hard_link(&model, &target).map_err(|e| e.to_string())?;
    let app = AppHandle::new(
        dir.path().into(),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
    )?;
    let mut events = app.subscribe();
    let prepared = invoke(&app, "prepare_llm", json!({"modelId":"qwen3-1.7b"})).await?;
    println!("Engine ready: {}", prepared["modelName"]);
    let result = invoke(
        &app,
        "lookup_llm",
        json!({"modelId":"qwen3-1.7b","query":"good","requestId":"smoke-lookup"}),
    )
    .await?;
    assert_eq!(result["word"], "good");
    assert!(result["content"].as_str().is_some_and(|s| s.len() > 20));
    let mut streamed = false;
    while let Ok((name, value)) = events.try_recv() {
        if name == "llm-stream-update" && value["requestId"] == "smoke-lookup" {
            streamed = true;
        }
    }
    assert!(streamed, "Lookup must emit native stream events");
    println!("Lookup + stream: passed");
    let translation = invoke(
        &app,
        "translate_llm",
        json!({"modelId":"qwen3-1.7b","text":"Good morning.","requestId":"smoke-translation"}),
    )
    .await?;
    assert!(translation["translation"]
        .as_str()
        .is_some_and(|s| s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))));
    println!("Translation: passed");
    invoke(&app, "lookup_local", json!({"query":"good"})).await?;
    let entry = invoke(
        &app,
        "add_vocabulary_entry",
        json!({"entry":{"word":"good","definitionMarkdown":"**adj.** 好的；优良的"}}),
    )
    .await?;
    let question = invoke(
        &app,
        "generate_vocabulary_quiz_question",
        json!({"modelId":"qwen3-1.7b","entryId":entry["id"]}),
    )
    .await?;
    assert_eq!(question["entryId"], entry["id"]);
    assert_eq!(question["options"].as_array().unwrap().len(), 4);
    assert!(question["sentence"].as_str().unwrap().contains("____"));
    let correct = question["correctIndex"].as_u64().unwrap() as usize;
    assert_eq!(question["options"][correct], "good");
    println!("AI cloze + four options + correct answer: passed");
    drop(app);
    drop(dir);
    Ok(())
}
