use aurora_desktop_services::{dispatch::invoke, AppHandle};
use serde_json::{json, Value};
use std::path::PathBuf;
fn host(dir: &tempfile::TempDir) -> AppHandle {
    AppHandle::new(
        dir.path().to_path_buf(),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
    )
    .unwrap()
}
#[tokio::test]
async fn vocabulary_crud_export_import_and_optimistic_revision() {
    let dir = tempfile::tempdir().unwrap();
    let app = host(&dir);
    let entry = invoke(
        &app,
        "add_vocabulary_entry",
        json!({"entry":{"word":"serendipity","definitionMarkdown":"**n.** 意外的幸运"}}),
    )
    .await
    .unwrap();
    let mut modified = entry.clone();
    modified["definitionMarkdown"] = json!("## 释义\n偶然发现美好事物");
    let saved = invoke(
        &app,
        "save_vocabulary_entry",
        json!({"entry":modified,"expectedVersion":entry["syncVersion"]}),
    )
    .await
    .unwrap();
    assert_eq!(saved["id"], entry["id"]);
    assert!(invoke(
        &app,
        "save_vocabulary_entry",
        json!({"entry":entry,"expectedVersion":"stale-version"})
    )
    .await
    .is_err());
    let export = dir.path().join("portable.sqlite3");
    invoke(
        &app,
        "export_vocabulary_book",
        json!({"destinationPath":export}),
    )
    .await
    .unwrap();
    invoke(&app, "delete_vocabulary_entry", json!({"id":saved["id"]}))
        .await
        .unwrap();
    assert_eq!(
        invoke(&app, "list_vocabulary_entries", json!({}))
            .await
            .unwrap(),
        json!([])
    );
    invoke(&app, "import_vocabulary_book", json!({"sourcePath":export}))
        .await
        .unwrap();
    let all = invoke(
        &app,
        "list_vocabulary_entries",
        json!({"search":"serendipity"}),
    )
    .await
    .unwrap();
    assert_eq!(all[0]["definitionMarkdown"], saved["definitionMarkdown"]);
}
#[tokio::test]
async fn native_events_preserve_stream_payloads() {
    let dir = tempfile::tempdir().unwrap();
    let app = host(&dir);
    let mut events = app.subscribe();
    app.emit("llm-stream", json!({"requestId":"test","content":"释义"}))
        .unwrap();
    let (name, payload) = events.recv().await.unwrap();
    assert_eq!(name, "llm-stream");
    assert_eq!(payload["content"], "释义");
}
#[tokio::test]
async fn bad_commands_and_arguments_return_errors() {
    let dir = tempfile::tempdir().unwrap();
    let app = host(&dir);
    assert!(invoke(&app, "not_a_command", Value::Null).await.is_err());
    assert!(
        invoke(&app, "delete_vocabulary_entry", json!({"id":"invalid"}))
            .await
            .is_err()
    );
}
#[tokio::test]
async fn bundled_dictionary_good_and_prefix_lookup() {
    let dir = tempfile::tempdir().unwrap();
    let app = host(&dir);
    let result = invoke(&app, "lookup_local", json!({"query":"good"}))
        .await
        .unwrap();
    assert_eq!(result["entries"][0]["word"], "good");
    let result = invoke(&app, "suggest_local_words", json!({"query":"goo"}))
        .await
        .unwrap();
    assert!(!result["suggestions"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn persisted_sync_restores_and_switching_books_stops_the_old_host() {
    let dir = tempfile::tempdir().unwrap();
    let app = host(&dir);
    invoke(&app, "lan_sync_enable", json!({"enabled":true}))
        .await
        .unwrap();
    let before = invoke(&app, "lan_sync_status", json!({})).await.unwrap();
    assert_eq!(before["enabled"], true);
    let pairing = invoke(&app, "lan_sync_pairing", json!({"host":"192.168.1.123"}))
        .await
        .unwrap();
    assert_eq!(pairing["pairing"]["host"], "192.168.1.123");
    assert_eq!(pairing["pairing"]["serverId"], before["serverId"]);
    drop(app);

    let restored = host(&dir);
    invoke(&restored, "restore_services", json!({}))
        .await
        .unwrap();
    let after = invoke(&restored, "lan_sync_status", json!({}))
        .await
        .unwrap();
    assert_eq!(after["enabled"], true);
    assert_eq!(after["serverId"], before["serverId"]);
    assert_eq!(after["bookId"], before["bookId"]);

    let other = dir.path().join("another.sqlite3");
    drop(aurora_core::vocabulary::connect(&other).unwrap());
    invoke(
        &restored,
        "open_vocabulary_book",
        json!({"sourcePath":other}),
    )
    .await
    .unwrap();
    assert_eq!(
        invoke(&restored, "lan_sync_status", json!({}))
            .await
            .unwrap()["enabled"],
        false
    );
    assert!(invoke(&restored, "lan_sync_pairing", json!({}))
        .await
        .is_err());
    drop(restored);

    let reopened = host(&dir);
    invoke(&reopened, "restore_services", json!({}))
        .await
        .unwrap();
    assert_eq!(
        invoke(&reopened, "lan_sync_status", json!({}))
            .await
            .unwrap()["enabled"],
        false
    );
    invoke(&reopened, "lan_sync_enable", json!({"enabled":true}))
        .await
        .unwrap();
    let active = invoke(&reopened, "lan_sync_status", json!({}))
        .await
        .unwrap();
    assert_ne!(active["bookId"], before["bookId"]);
    invoke(&reopened, "lan_sync_enable", json!({"enabled":false}))
        .await
        .unwrap();
}
