# Aurora Dict GPUI

GPUI 原生桌面入口；共享服务位于 `../aurora-desktop-services`，复用 `aurora-core`、`aurora-sync` 和 llama.cpp。此入口直接绘制原生控件，运行时不依赖 WebView、React 或 Node.js。

原 Tauri 功能已迁移到独立桌面服务与 GPUI 页面，旧 WebView 程序从当前源码树移除；历史版本保留于 Git 历史。移动端保持 Flutter，继续引用原路径的共享 Rust 核心。实际 macOS 页面与恢复检查、无界面交互回归及平台编译结果记录在迁移文档中。

## 运行与数据

```sh
cargo run --locked --manifest-path crates/aurora-gpui/Cargo.toml
```

开发测试应设置 `AURORA_DATA_DIR` 为临时目录。未设置时沿用 `com.aurora.dictionary` 数据目录、现有 SQLite 生词本和模型文件。原生显示配置与查询缓存另存为 `gpui-preferences.json`、`gpui-query-cache.json`。macOS 会读取原 WebKit 显示配置；Windows/Linux 首次使用原生显示默认值，可在设置调整。三平台原 WebView 查询缓存均可重新生成。

默认 650×700。Windows 与 macOS 使用系统原生约束，拖动范围为 600×500 至 800×1000（逻辑像素）；Linux 保留合成器的缩放行为。尺寸变化通知只记录结果，停止拖动 500 ms 后保存尺寸，关闭或退出前补写。支持 macOS 15+、Windows x64、Linux x64。

## 页面与交互

- 查询：离线英汉/汉英、键盘建议、最多四个启用来源、有道简明与柯林斯、FreeDictionaryAPI、Merriam-Webster、UK/US 发音、收藏及选词菜单。普通查询并行预取非 AI 来源，选择 AI 来源后才启动本地推理。
- 图谱：构词、义项/近义词、拼写相近词、来源证据与 AI 记忆提示；点击单词后可返回之前的词条及来源。
- 生词本：默认展示汇总卡片，单击进入全宽详情，顶部返回汇总；Markdown 编辑与预览、右键/双击/Del、保存快捷键、显式删除确认、SQLite 打开/迁移/导入/导出；保护未保存草稿及保存过程中继续输入的内容。
- AI：流式查词/翻译、按新词加权的四选一练习、逐题解释及错词回顾；模型下载、校验、断点续传与状态显示。
- 设置：中英文、主题、系统字体、缩放、来源顺序、提示词、缓存、支持作者、LAN 配对二维码、设备撤销、冲突版本选择。

词性使用粗斜体衬线字体，包括 Markdown 笔记。组件源码的局部扩展见 `vendor/gpui-component/AURORA-PATCH.md`。Linux 的 xattr/libc 兼容修复见 `vendor/xattr/AURORA-PATCH.md`，保留原依赖 API 与 macOS 行为。

## 测试

```sh
cargo test --locked --manifest-path crates/aurora-gpui/Cargo.toml --lib --bin aurora-gpui
cargo test --locked --manifest-path crates/aurora-desktop-services/Cargo.toml
python3 -B -m unittest discover -s tests -p test_gpui_packaging.py -v
```

真实网络、模型推理和发音解码验证需要显式运行，普通测试不访问音频输出设备。后台测试不播放音视频，也不弹出原生窗口或发送系统鼠标键盘操作；实际材质与最小化恢复另外安排可见桌面检查。

## 打包

先构建目标平台执行文件并准备 `scripts/prepare-llama-sidecar.sh` 对应引擎，然后调用：

```sh
python3 scripts/package-gpui.py --target aarch64-apple-darwin \
  --executable crates/aurora-gpui/target/release/aurora-gpui \
  --sidecar binaries/llama-server-aarch64-apple-darwin \
  --out /tmp/aurora-installers
```

macOS 生成 ad-hoc 签名 DMG，Windows 使用 NSIS，Linux 生成 DEB/RPM。各平台需在对应系统构建。临时打包目录自动清理，安装包保留在 `--out`。本机 macOS 测试可加 `--app-only`。

完整迁移与验收记录见 `../../docs/plan/2026-11-30-gpui-rewrite.md`。
