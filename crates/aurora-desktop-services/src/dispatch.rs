use super::*;
/// Typed service dispatch shared by UI tasks and headless parity tests.
pub async fn invoke(
    app: &AppHandle,
    command: &str,
    args: serde_json::Value,
) -> Result<serde_json::Value, String> {
    match command {
        "restore_services" => {
            app.restore_background_services().await?;
            Ok(serde_json::Value::Null)
        }
        "lookup_local" => serde_json::to_value(lookup_local(
            app.state::<aurora_core::dictionary::Dictionary>(),
            serde_json::from_value(
                args.get("query")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            )
            .map_err(|e| format!("参数 query: {e}"))?,
        )?)
        .map_err(|e| e.to_string()),
        "suggest_local_words" => serde_json::to_value(suggest_local_words(
            app.state::<aurora_core::dictionary::Dictionary>(),
            serde_json::from_value(
                args.get("query")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            )
            .map_err(|e| format!("参数 query: {e}"))?,
        )?)
        .map_err(|e| e.to_string()),
        "dictionary_status" => serde_json::to_value(dictionary_status(
            app.state::<aurora_core::dictionary::Dictionary>(),
        )?)
        .map_err(|e| e.to_string()),
        "lookup_online" => serde_json::to_value(
            lookup_online(
                serde_json::from_value(
                    args.get("provider")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 provider: {e}"))?,
                serde_json::from_value(
                    args.get("query")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 query: {e}"))?,
                serde_json::from_value(
                    args.get("apiKey")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 apiKey: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "youdao_is_available" => {
            serde_json::to_value(youdao_is_available().await).map_err(|e| e.to_string())
        }
        "llm_status" => {
            serde_json::to_value(llm::llm_status(app.clone())?).map_err(|e| e.to_string())
        }
        "download_llm_model" => serde_json::to_value(
            llm::download_llm_model(
                app.clone(),
                app.state::<llm::LlmManager>(),
                serde_json::from_value(
                    args.get("modelId")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 modelId: {e}"))?,
                serde_json::from_value(
                    args.get("downloadSource")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 downloadSource: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "delete_llm_model" => serde_json::to_value(
            llm::delete_llm_model(
                app.clone(),
                app.state::<llm::LlmManager>(),
                serde_json::from_value(
                    args.get("modelId")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 modelId: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "prepare_llm" => serde_json::to_value(
            llm::prepare_llm(
                app.clone(),
                app.state::<llm::LlmManager>(),
                serde_json::from_value(
                    args.get("modelId")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 modelId: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "lookup_llm" => serde_json::to_value(
            llm::lookup_llm(
                app.clone(),
                app.state::<llm::LlmManager>(),
                serde_json::from_value(
                    args.get("modelId")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 modelId: {e}"))?,
                serde_json::from_value(
                    args.get("query")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 query: {e}"))?,
                serde_json::from_value(
                    args.get("systemPrompt")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 systemPrompt: {e}"))?,
                serde_json::from_value(
                    args.get("requestId")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 requestId: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "generate_graph_mnemonic" => serde_json::to_value(
            llm::generate_graph_mnemonic(
                app.clone(),
                app.state::<llm::LlmManager>(),
                serde_json::from_value(
                    args.get("modelId")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 modelId: {e}"))?,
                serde_json::from_value(
                    args.get("word").cloned().unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 word: {e}"))?,
                serde_json::from_value(
                    args.get("evidence")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 evidence: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "translate_llm" => serde_json::to_value(
            llm::translate_llm(
                app.clone(),
                app.state::<llm::LlmManager>(),
                serde_json::from_value(
                    args.get("modelId")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 modelId: {e}"))?,
                serde_json::from_value(
                    args.get("text").cloned().unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 text: {e}"))?,
                serde_json::from_value(
                    args.get("systemPrompt")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 systemPrompt: {e}"))?,
                serde_json::from_value(
                    args.get("requestId")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 requestId: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "list_vocabulary_entries" => serde_json::to_value(vocabulary::list_vocabulary_entries(
            app.state::<vocabulary::DesktopVocabulary>(),
            serde_json::from_value(
                args.get("search")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            )
            .map_err(|e| format!("参数 search: {e}"))?,
        )?)
        .map_err(|e| e.to_string()),
        "add_vocabulary_entry" => serde_json::to_value(vocabulary::add_vocabulary_entry(
            app.state::<vocabulary::DesktopVocabulary>(),
            serde_json::from_value(
                args.get("entry")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            )
            .map_err(|e| format!("参数 entry: {e}"))?,
        )?)
        .map_err(|e| e.to_string()),
        "save_vocabulary_entry" => serde_json::to_value(vocabulary::save_vocabulary_entry(
            app.state::<vocabulary::DesktopVocabulary>(),
            serde_json::from_value(
                args.get("entry")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            )
            .map_err(|e| format!("参数 entry: {e}"))?,
            serde_json::from_value(
                args.get("expectedVersion")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            )
            .map_err(|e| format!("参数 expectedVersion: {e}"))?,
        )?)
        .map_err(|e| e.to_string()),
        "delete_vocabulary_entry" => serde_json::to_value(vocabulary::delete_vocabulary_entry(
            app.state::<vocabulary::DesktopVocabulary>(),
            serde_json::from_value(args.get("id").cloned().unwrap_or(serde_json::Value::Null))
                .map_err(|e| format!("参数 id: {e}"))?,
        )?)
        .map_err(|e| e.to_string()),
        "vocabulary_book_status" => serde_json::to_value(vocabulary::vocabulary_book_status(
            app.state::<vocabulary::DesktopVocabulary>(),
        )?)
        .map_err(|e| e.to_string()),
        "export_vocabulary_book" => serde_json::to_value(vocabulary::export_vocabulary_book(
            app.state::<vocabulary::DesktopVocabulary>(),
            serde_json::from_value(
                args.get("destinationPath")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            )
            .map_err(|e| format!("参数 destinationPath: {e}"))?,
        )?)
        .map_err(|e| e.to_string()),
        "import_vocabulary_book" => serde_json::to_value(
            vocabulary::import_vocabulary_book(
                app.clone(),
                app.state::<vocabulary::DesktopVocabulary>(),
                serde_json::from_value(
                    args.get("sourcePath")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 sourcePath: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "move_vocabulary_book" => serde_json::to_value(
            vocabulary::move_vocabulary_book(
                app.clone(),
                app.state::<vocabulary::DesktopVocabulary>(),
                serde_json::from_value(
                    args.get("destinationPath")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 destinationPath: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "open_vocabulary_book" => serde_json::to_value(
            vocabulary::open_vocabulary_book(
                app.clone(),
                app.state::<vocabulary::DesktopVocabulary>(),
                serde_json::from_value(
                    args.get("sourcePath")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 sourcePath: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "generate_vocabulary_quiz_question" => serde_json::to_value(
            vocabulary_quiz::generate_vocabulary_quiz_question(
                app.clone(),
                app.state::<llm::LlmManager>(),
                serde_json::from_value(
                    args.get("entryId")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 entryId: {e}"))?,
                serde_json::from_value(
                    args.get("modelId")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 modelId: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "lookup_word_graph" => serde_json::to_value(
            word_graph::lookup_word_graph(
                app.clone(),
                serde_json::from_value(
                    args.get("query")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 query: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "lan_sync_status" => serde_json::to_value(
            lan_sync::lan_sync_status(app.state::<lan_sync::DesktopSync>()).await?,
        )
        .map_err(|e| e.to_string()),
        "lan_sync_enable" => serde_json::to_value(
            lan_sync::lan_sync_enable(
                app.clone(),
                app.state::<lan_sync::DesktopSync>(),
                serde_json::from_value(
                    args.get("enabled")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 enabled: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "lan_sync_pairing" => serde_json::to_value(
            lan_sync::lan_sync_pairing(
                app.state::<lan_sync::DesktopSync>(),
                serde_json::from_value(
                    args.get("host").cloned().unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 host: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "lan_sync_revoke" => serde_json::to_value(
            lan_sync::lan_sync_revoke(
                app.state::<lan_sync::DesktopSync>(),
                serde_json::from_value(
                    args.get("device")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null),
                )
                .map_err(|e| format!("参数 device: {e}"))?,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        "lan_sync_conflicts" => serde_json::to_value(lan_sync::lan_sync_conflicts(
            app.state::<vocabulary::DesktopVocabulary>(),
        )?)
        .map_err(|e| e.to_string()),
        "lan_sync_resolve" => serde_json::to_value(lan_sync::lan_sync_resolve(
            app.clone(),
            app.state::<vocabulary::DesktopVocabulary>(),
            serde_json::from_value(args.get("id").cloned().unwrap_or(serde_json::Value::Null))
                .map_err(|e| format!("参数 id: {e}"))?,
            serde_json::from_value(
                args.get("useCandidate")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            )
            .map_err(|e| format!("参数 useCandidate: {e}"))?,
            serde_json::from_value(
                args.get("expectedVersion")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            )
            .map_err(|e| format!("参数 expectedVersion: {e}"))?,
        )?)
        .map_err(|e| e.to_string()),
        _ => Err(format!("未知服务：{command}")),
    }
}
