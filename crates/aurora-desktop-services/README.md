# Aurora desktop services

从桌面 Tauri 适配层提取的独立 Rust 服务。路径和后台状态由 `AppHandle` 持有，通知通过 Tokio broadcast 发送；不依赖窗口或 WebView。

`dispatch::invoke` 保留原有 29 项服务命令与 JSON 字段，另提供 `restore_services` 恢复已启用的 LAN 服务。查询/词库/生词本复用 `aurora-core`，局域网主机复用 `aurora-sync`，本地 AI 通过随安装包提供的 llama.cpp 引擎执行。

`AppHandle::new(data, resources)` 接收显式路径；集成测试使用临时目录，覆盖真实内置词库、SQLite 增删改/修订冲突/导入导出、参数校验和事件。

```sh
cargo test --locked --manifest-path crates/aurora-desktop-services/Cargo.toml
```

显式联网验证：

```sh
cargo run --locked --manifest-path crates/aurora-desktop-services/Cargo.toml --example verify_online
cargo run --locked --manifest-path crates/aurora-desktop-services/Cargo.toml --example verify_ai -- /absolute/path/to/Qwen3-1.7B-Q8_0.gguf
```

模型验证在临时数据目录只读引用提供的模型，验证查词、流式更新、翻译和四选一练习；结束后清理测试数据和测试推理进程。不播放音视频。
