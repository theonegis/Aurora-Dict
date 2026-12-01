//! Opt-in network checks against the real desktop providers, using isolated data.
use aurora_desktop_services::{dispatch::invoke, AppHandle};
use serde_json::json;
use std::path::PathBuf;
#[tokio::main]
async fn main() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let app = AppHandle::new(
        dir.path().into(),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
    )?;
    let (youdao, free) = tokio::join!(
        invoke(
            &app,
            "lookup_online",
            json!({"provider":"youdao","query":"good"})
        ),
        invoke(
            &app,
            "lookup_online",
            json!({"provider":"dictionary","query":"good"})
        )
    );
    let youdao = youdao?;
    assert_eq!(youdao["word"], "good");
    assert!(!youdao["senses"].as_array().unwrap().is_empty());
    assert!(youdao["sections"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["id"] == "collins"));
    println!("Youdao concise + Collins: passed");
    let free = free?;
    assert_eq!(free["word"], "good");
    assert!(!free["senses"].as_array().unwrap().is_empty());
    println!("FreeDictionary: passed");
    assert!(invoke(
        &app,
        "lookup_online",
        json!({"provider":"merriam_webster","query":"good","apiKey":""})
    )
    .await
    .is_err());
    println!("Merriam missing-key validation: passed");
    let graph = invoke(&app, "lookup_word_graph", json!({"query":"good"})).await?;
    println!(
        "Graph: {} senses, {} morphology, {} spelling, {} source warnings",
        graph["senses"].as_array().unwrap().len(),
        graph["morphology"].as_array().unwrap().len(),
        graph["spelling"].as_array().unwrap().len(),
        graph["warnings"].as_array().unwrap().len()
    );
    assert_eq!(graph["word"], "good");
    assert!(!graph["spelling"].as_array().unwrap().is_empty());
    Ok(())
}
