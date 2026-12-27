# Aurora Dict 3.1

Aurora Dict 是一款为 Linux 用户而做、也同样适用于 macOS 与 Windows 的中英桌面词典。macOS 版本最低支持 macOS 15 Sequoia。

许多 Linux 上可用的词典要么界面陈旧，要么必须依赖网页或复杂的导入流程。这个项目希望提供另一种体验：打开即可使用的离线词库、清晰可靠的中英查询，以及一个安静、精致、不打扰阅读的桌面界面。桌面版采用 GPUI 原生渲染和 Rust 业务核心，保留清晰的卡片层次、青色渐变与轻盈的材质效果；查词、生词本、记忆图谱和本地 AI 均在应用中完成。移动端继续采用 Flutter，与桌面共享 Rust 业务核心。

## 一分钟了解 Aurora Dict

https://github.com/user-attachments/assets/c6b2e15c-7b0e-4599-8178-a265ff665b6c

离线查词、本地 AI 翻译、AI 复习，以及无需账号的电脑与手机生词本同步。免费使用，无内置广告。

[下载桌面宣传视频](https://github.com/theonegis/Aurora-Dict/releases/download/v2.2.0/aurora-dict_2.2.0_desktop-demo.mp4) · [视频制作与音乐来源](assets/videos/README.md)

## 下载与安装

[下载桌面版](https://github.com/theonegis/Aurora-Dict/releases/latest) · **[Android / iOS 下载与安装教程](MOBILE-INSTALL.md)**

桌面版当前为 **3.1.0**，安装包见 [v3.1.0 Release](https://github.com/theonegis/Aurora-Dict/releases/tag/v3.1.0)。移动版继续提供 **3.0.1**：[Android APK](https://github.com/theonegis/Aurora-Dict/releases/download/v3.0.1/aurora-dict_3.0.1_android_universal.apk) 可直接安装；[iOS IPA](https://github.com/theonegis/Aurora-Dict/releases/download/v3.0.1/aurora-dict_3.0.1_ios_arm64_unsigned.ipa) 需要用自己的 Apple 账号签名，请先阅读安装教程。移动端支持平台返回手势，并可与桌面同步生词本。本仓库仅发布移动端编译产物，移动端源码保持私有。

## 桌面 3.1 更新

- 完善三平台标题栏交互，Linux 使用 GTK/Adwaita 风格的窗口按钮，Windows 使用 Fluent 风格控件，macOS 使用系统窗口按钮。
- 模型下载失败时显示可选择、复制的详细说明，支持一键复制下载地址，设置页保留简短错误摘要。
- 完善模型断点续传的中英文提示，继续使用已保存进度重试下载。
- 清理旧桌面构建配置，修复 Windows 窗口句柄调用和资源清单链接问题。

完整更新与平台安装包见 [3.1.0 发布说明](docs/releases/3.1.0.md)。

## 桌面 3.0 更新

- 桌面改用 GPUI 原生渲染，继续使用共享 Rust 业务核心和 llama.cpp 本地推理引擎。
- 顶部主导航在查询、生词详情、编辑和返回状态下保持一致，优化字号、候选框接缝与按钮间距。
- 生词本默认展示汇总卡片，点击后进入完整详情；保留 Markdown 编辑、右键操作、双击编辑和 Del 删除确认。
- 模型名称和安装状态同行展示，下载、加载、删除按钮固定在右侧，继续支持断点续传。
- 保留离线查词、AI 翻译与复习、记忆图谱、SQLite 文件迁移和无需账号的局域网同步。

## 特性

- Windows、macOS 与 Linux 的原生桌面窗口，自定义标题栏和统一的窗体圆角。
- 安装包内置 ECDICT SQLite 离线词库；首次启动自动准备完成，无需用户导入。
- 中文查英文、英文查中文、英文拼写建议，以及英式/美式音标与发音。
- 五个可配置来源：本地 ECDICT、本地 LLM、有道词典、[FreeDictionaryAPI.com](https://freedictionaryapi.com/) 与 [Merriam-Webster API](https://dictionaryapi.com/)；最多同时启用四个，默认启用前四个。
- 每次查询并行获取并缓存启用的非 AI 来源，切换到本地 AI 时才启动推理；默认保存最近 100 个单词，可在设置中调整。
- 独立 SQLite 生词本：查询结果或选中文本可加入，释义、例句与笔记可在生词本中使用 Markdown 编辑；支持自定义保存路径、打开、导入和导出，方便跨设备拷贝使用。
- 局域网生词本同步：电脑与 iOS / Android 首次扫码配对，手机打开或回到前台后自动同步；支持双向增删改、断线重试、设备撤销及冲突版本保留。
- 单词记忆图谱：结合在线词源、词义关系和本地拼写相似词，帮助建立记忆联系；本地 AI 可辅助生成记忆提示。
- 本地 AI 背单词：用生词本生成中英句子填空和四选一练习，支持题量设置、答题解释与错词回顾。
- 中英文界面、九种主题色、系统字体与界面缩放；记住窗口尺寸，保护未保存笔记。

有道词典与 FreeDictionaryAPI.com 不需要 API Key；Merriam-Webster 需要用户在设置页填写自己的 API Key。FreeDictionaryAPI.com 使用 English Wiktionary 的结构化数据（CC BY-SA 4.0）；网络不可用时，本地词典仍可独立工作。

## 手机与电脑同步

1. 电脑打开「设置 → 词典 → 设备与同步」，启用局域网同步并生成二维码。
2. 手机与电脑连接同一局域网，在移动版「设置 → 设备与同步」扫码，也可以粘贴配对信息。
3. 保持电脑应用运行，手机开启「打开 App 自动同步」。之后打开或恢复手机应用即可同步，也可手动点「立即同步」。

配对码有效期为 5 分钟，一次邀请仅绑定一台设备。传输使用 HTTPS 和配对时固定的证书指纹，不需要云端账户。双方同时修改同一单词时保留两个版本，由用户选择；删除也会同步。导入或切换生词本后需重新配对。

如果自动发现失败，可在电脑填写本机局域网 IP 后重新生成配对码。Windows/macOS 防火墙需要允许 Aurora Dict 在**专用局域网**接收入站连接；访客 Wi-Fi 或设备隔离可能阻止互通。手机退出后不承诺常驻后台同步。此版本不包含桌面视频例句功能。

## 开发

桌面入口位于 `crates/aurora-gpui`，独立业务服务位于 `crates/aurora-desktop-services`，复用 `aurora-core`、`aurora-sync` 和 llama.cpp。运行原生应用无需 Node.js 或 WebView。

使用 Rust 1.100.0（与 CI 一致），macOS 需要 Xcode 命令行工具；Linux 需要 Clang/CMake、Fontconfig、FreeType、X11/XKB、Wayland、Vulkan 和 ALSA 开发包；Windows 使用 MSVC 构建工具及 Windows SDK。具体系统依赖见[构建工作流](.github/workflows/gpui-check.yml)。

```bash
cargo run --locked --manifest-path crates/aurora-gpui/Cargo.toml
```

原生入口沿用现有生词本和模型目录；开发测试可设置 `AURORA_DATA_DIR` 指向临时目录。显示设置与查询缓存分别保存在 `gpui-preferences.json`、`gpui-query-cache.json`。首次使用会准备安装包自带的离线词库，并显示初始化状态。

```bash
cargo test --locked --manifest-path crates/aurora-gpui/Cargo.toml --lib --bin aurora-gpui
cargo test --locked --manifest-path crates/aurora-desktop-services/Cargo.toml
python3 -B -m unittest discover -s tests -p test_gpui_packaging.py -v
```

桌面界面、后台服务和安装包均由原生 Rust 工程构建；移动端仍使用独立 Flutter 工程。更多数据兼容、页面功能和打包说明见[原生桌面开发说明](crates/aurora-gpui/README.md)。

界面文案与本地 AI 默认提示词已从代码中分离：

- `config/locales.json`：原界面及共用的简体中文、英文文案；原生补充文案位于 `crates/aurora-gpui/src/native-en.json`。
- `config/prompts.json`：词典查询和中英翻译的默认 System Prompt。原生界面与 Rust 后端兜底值读取同一文件。

修改这些配置后需要重新构建应用。用户在设置中自行编辑并保存的提示词仍会优先于内置默认值。

## 许可证

Aurora Dict 的代码采用 [PolyForm Noncommercial License 1.0.0](LICENSE)：允许许可证所定义的非商业使用，但传播代码或衍生作品时必须保留许可证和其中的 `Required Notice` 署名声明。商业使用必须事先取得版权所有者的书面授权，详情见 [商业授权说明](COMMERCIAL-LICENSE.md)。此前已经依照 GPL-3.0 发布的版本仍受其原许可证约束。

## 离线词库许可证

`resources/ecdict-sqlite-28.zip` 是随安装包分发的 ECDICT SQLite 资源。应用首次启动会将它解压到系统应用数据目录并建立全文索引。完整的 ECDICT 许可证位于 [resources/ECDICT-LICENSE.txt](resources/ECDICT-LICENSE.txt)。

## 打包与发布

```bash
cargo build --release --locked --manifest-path crates/aurora-gpui/Cargo.toml
bash scripts/prepare-llama-sidecar.sh aarch64-apple-darwin
python3 scripts/package-gpui.py --target aarch64-apple-darwin \
  --executable crates/aurora-gpui/target/release/aurora-gpui \
  --sidecar binaries/llama-server-aarch64-apple-darwin \
  --out /tmp/aurora-installers
```

以上为 Apple Silicon 示例；各目标需在对应系统构建。macOS 打包需 `codesign` 和 `hdiutil`；Windows 需 NSIS；Linux 需 `dpkg-deb` 和 RPM 工具。Linux 安装包同时声明系统文件选择器所需的桌面门户及 GTK 后端依赖，支持生词本文件选择和导入导出。临时打包目录自动清理，安装器保留在指定输出目录。

[原生桌面检查](.github/workflows/gpui-check.yml)在相关提交后构建四个平台，提供预览安装包。也可手动运行[离线 AI 安装包流程](.github/workflows/build-offline-ai.yml)，使用同一套原生构建配置。推送与代码版本一致的新 Git tag 后，[发布工作流](.github/workflows/release.yml)先创建草稿 Release，只有五种安装包全部构建成功才会公开发布；既有版本标签保持原样。手动重试发布时请选择对应标签，避免将新二进制附到旧版本源码。[macOS 补发流程](.github/workflows/recover-macos-release.yml)仅构建指定标签中的 GPUI 工程，核对版本与源码后向未发布的草稿补充安装包。

- macOS ARM64 与 x64 `.dmg`；
- Windows x64 NSIS `.exe`；
- Linux x64 `.deb` 与 `.rpm`。

所有安装包默认包含 llama.cpp 本地推理引擎；Qwen 模型会由用户在设置页按需下载，因此不会增大初始安装包数百 MB。侧车二进制由 `scripts/prepare-llama-sidecar.sh` 准备。

Arch Linux 用户包使用 `aurora-dict-bin`。发布后可通过 `paru -S aurora-dict-bin` 安装。

工作流默认产生未经过开发者证书签名和公证的产物；macOS 安装包使用 ad-hoc 签名。

macOS下提示：“Aurora Dict”已损坏，无法打开。 你应该将它移到废纸篓，可在终端执行如下命令解决：

```Shell
xattr -rd com.apple.quarantine "/Applications/Aurora Dict.app"
```

## 支持作者

创作不易，如果您觉得该软件对您的工作学习有所帮助，请考虑打赏作者支持他继续完善该工具。您可以使用微信或支付宝扫码支持：

<p>
  <img src="assets/support/IMG_2816.JPG" alt="微信付款码" width="260">
  <img src="assets/support/IMG_2817.JPG" alt="支付宝付款码" width="260">
</p>

## 在线来源说明

FreeDictionaryAPI.com 数据源通过以下无需 API Key 的接口获取 English Wiktionary 结构化数据：

```text
https://freedictionaryapi.com/api/v1/entries/en/<word>
```

返回内容遵循其响应中标注的 CC BY-SA 4.0 许可；应用会保留 Wiktionary 来源说明。

有道内容会在 Rust 后端完成结构化提取；其免 Key 发音端点为：

```text
http://dict.youdao.com/dictvoice?type=0&audio=<word>  # 美式
http://dict.youdao.com/dictvoice?type=1&audio=<word>  # 英式
```

在线页面结构、访问策略或限流发生变化时，应用会明确显示错误，且不会影响本地查询。
