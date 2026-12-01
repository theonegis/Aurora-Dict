//! Opt-in acceptance host for the actual Flutter client. Disposable data only.
//! Control via request.json -> reply.json; stop via a `stop` file. Never touches normal app data.
use aurora_desktop_services::{dispatch::invoke, AppHandle};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
#[tokio::main]
async fn main() -> Result<(), String> {
    let root = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("Provide a temporary acceptance directory")?,
    );
    if !root.is_absolute()
        || root
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        || !(root.starts_with("/private/tmp") || root.starts_with("/tmp"))
    {
        return Err("Disposable temporary data only".into());
    }
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
    }
    let app = AppHandle::new(
        root.clone(),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
    )?;
    let book = root.join("desktop.sqlite3");
    if !book.exists() {
        invoke(
            &app,
            "move_vocabulary_book",
            json!({"destinationPath":book}),
        )
        .await?;
    }
    invoke(&app, "lan_sync_enable", json!({"enabled":true})).await?;
    let started = Instant::now();
    let mut refresh = true;
    while started.elapsed() < Duration::from_secs(1200) && !root.join("stop").exists() {
        if refresh || root.join("refresh").exists() {
            refresh = false;
            let _ = std::fs::remove_file(root.join("refresh"));
            let pair = invoke(&app, "lan_sync_pairing", json!({"host":"127.0.0.1"})).await?;
            std::fs::write(
                root.join("invitation.json"),
                serde_json::to_vec(&pair["pairing"]).unwrap(),
            )
            .map_err(|e| e.to_string())?;
            println!("Native desktop service ready for Flutter client");
        }
        if let Ok(bytes) = std::fs::read(root.join("request.json")) {
            std::fs::remove_file(root.join("request.json")).map_err(|e| e.to_string())?;
            let request: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            let command = request["command"].as_str().ok_or("Missing command")?;
            if !matches!(
                command,
                "add_vocabulary_entry"
                    | "save_vocabulary_entry"
                    | "delete_vocabulary_entry"
                    | "list_vocabulary_entries"
                    | "lan_sync_status"
                    | "lan_sync_conflicts"
                    | "lan_sync_resolve"
                    | "lan_sync_revoke"
                    | "lan_sync_enable"
            ) {
                return Err("Unsupported acceptance action".into());
            }
            let response = match invoke(&app, command, request["args"].clone()).await {
                Ok(v) => json!({"result":v}),
                Err(e) => json!({"error":e}),
            };
            std::fs::write(
                root.join("reply.json"),
                serde_json::to_vec(&response).unwrap(),
            )
            .map_err(|e| e.to_string())?;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    invoke(&app, "lan_sync_enable", json!({"enabled":false})).await?;
    Ok(())
}
