//! Verify resources from an assembled installer payload, using disposable data.
use aurora_desktop_services::{dispatch::invoke, AppHandle};
use serde_json::json;
use std::path::PathBuf;
#[tokio::main]
async fn main() -> Result<(), String> {
    let root = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("Provide the installed resource directory")?,
    );
    if !root.join("resources/ecdict-sqlite-28.zip").is_file() {
        return Err("Installed dictionary archive is missing".into());
    }
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let app = AppHandle::new(temp.path().to_owned(), root)?;
    let engine = invoke(&app, "llm_status", json!({})).await?;
    assert_eq!(
        engine["engineAvailable"], true,
        "Missing packaged AI engine: {engine}"
    );
    let found = invoke(&app, "lookup_local", json!({"query":"good"})).await?;
    assert_eq!(found["entries"][0]["word"], "good");
    let suggestions = invoke(&app, "suggest_local_words", json!({"query":"goo"})).await?;
    assert!(!suggestions["suggestions"].as_array().unwrap().is_empty());
    let entry = invoke(
        &app,
        "add_vocabulary_entry",
        json!({"entry":{"word":"good","definitionMarkdown":"**adj.** 良好的"}}),
    )
    .await?;
    let export = temp.path().join("copy.sqlite3");
    invoke(
        &app,
        "export_vocabulary_book",
        json!({"destinationPath":export}),
    )
    .await?;
    invoke(&app, "delete_vocabulary_entry", json!({"id":entry["id"]})).await?;
    invoke(&app, "import_vocabulary_book", json!({"sourcePath":export})).await?;
    let entries = invoke(&app, "list_vocabulary_entries", json!({})).await?;
    assert_eq!(entries[0]["word"], "good");
    println!("Installed resources: engine, offline lookup, suggestions, bookmark, SQLite export/import passed");
    Ok(())
}
