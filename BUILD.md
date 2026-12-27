# 编译 Aurora Dict 原生桌面版

桌面 UI 使用 GPUI，业务使用 Rust，端侧推理使用 llama.cpp。移动端继续使用独立目录中的 Flutter 工程，通过共享 `crates/aurora-core` 接入；桌面构建不需要 Flutter、Node.js 或 WebView。

## 准备源码与词库

安装 Git LFS、Rust 1.100.0（与 CI 一致）和 Python 3。macOS 需要 Xcode Command Line Tools，Windows 需要 Visual Studio 2022 的 C++ 桌面工具和 Windows SDK，Linux 需要下方开发库。

```sh
git lfs install
git clone https://github.com/theonegis/Aurora-Dict.git
cd Aurora-Dict
git lfs pull
```

`resources/ecdict-sqlite-28.zip` 应约为 207 MB；Git LFS 指针文本不能替代实际词库。词库、许可证、应用图标分别位于 `resources/`、`assets/icons/`；下载或编译的推理引擎存放在忽略提交的 `binaries/`。

复用预编译引擎或显式编译 llama.cpp 的步骤见[本地 AI 引擎构建](docs/offline-ai-build.md)。

## 开发与测试

```sh
cargo test --locked --manifest-path crates/aurora-desktop-services/Cargo.toml
cargo test --locked --manifest-path crates/aurora-gpui/Cargo.toml --lib --bin aurora-gpui
python3 -B -m unittest discover -s tests -p 'test_gpui_*.py' -v
cargo run --locked --manifest-path crates/aurora-gpui/Cargo.toml
```

设置 `AURORA_DATA_DIR` 可使用隔离目录测试，保护日常词本。未设置时沿用 `com.aurora.dictionary` 应用数据目录、SQLite 词本及模型。普通测试不打开音频输出；实际网络查询和模型验证另有 `aurora-desktop-services/examples` 示例。

GPUI 的测试窗口支持在锁屏时运行布局、模拟点击与键盘、导航、状态和 SQLite 测试；macOS 原生窗口合成、真实截图和最小化恢复仍由实际桌面验收。测试窗口不等同于屏幕截图。

## macOS 15 及以上

Apple Silicon 使用 `aarch64-apple-darwin`，Intel 将下列目标替换为 `x86_64-apple-darwin`。设置部署目标后，在对应架构机器上执行：

```sh
export MACOSX_DEPLOYMENT_TARGET=15.0
rustup target add aarch64-apple-darwin
AURORA_BUILD_LLAMA_FROM_SOURCE=1 bash scripts/prepare-llama-sidecar.sh aarch64-apple-darwin
cargo build --locked --release --target aarch64-apple-darwin --manifest-path crates/aurora-gpui/Cargo.toml
python3 scripts/package-gpui.py --target aarch64-apple-darwin \
  --executable crates/aurora-gpui/target/aarch64-apple-darwin/release/aurora-gpui \
  --sidecar binaries/llama-server-aarch64-apple-darwin --out output/native
```

产物为 DMG。加 `--app-only` 生成本机测试 `.app`。打包器进行 ad-hoc 签名；公开分发的开发者签名与 Apple 公证需要发布者配置自己的证书。

## Windows x64

在 Visual Studio 开发环境中安装 CMake、Git Bash、Python 和 NSIS。以下使用 Git Bash；将 NSIS 安装目录加入 PATH。

```sh
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS='-C target-feature=+crt-static'
AURORA_BUILD_LLAMA_FROM_SOURCE=1 bash scripts/prepare-llama-sidecar.sh x86_64-pc-windows-msvc
cargo build --locked --release --target x86_64-pc-windows-msvc --manifest-path crates/aurora-gpui/Cargo.toml
python scripts/package-gpui.py --target x86_64-pc-windows-msvc \
  --executable crates/aurora-gpui/target/x86_64-pc-windows-msvc/release/aurora-gpui.exe \
  --sidecar binaries/llama-server-x86_64-pc-windows-msvc.exe --out output/native
```

生成当前用户安装的 NSIS 安装器；卸载只移除程序文件，保留用户词本和模型。

## Linux x64

Ubuntu 22.04 开发依赖：

```sh
sudo apt-get update
sudo apt-get install -y clang cmake pkg-config libclang-dev libssl-dev \
  libfontconfig1-dev libfreetype6-dev libx11-dev libx11-xcb-dev \
  libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libvulkan-dev libasound2-dev espeak-ng fonts-noto-core fonts-noto-cjk rpm
AURORA_BUILD_LLAMA_FROM_SOURCE=1 bash scripts/prepare-llama-sidecar.sh x86_64-unknown-linux-gnu
cargo build --locked --release --target x86_64-unknown-linux-gnu --manifest-path crates/aurora-gpui/Cargo.toml
python3 scripts/package-gpui.py --target x86_64-unknown-linux-gnu \
  --executable crates/aurora-gpui/target/x86_64-unknown-linux-gnu/release/aurora-gpui \
  --sidecar binaries/llama-server-x86_64-unknown-linux-gnu --out output/native
```

生成 DEB 与 RPM。GPUI 使用 X11/Wayland 和 Vulkan，文件选择器通过桌面 portal；安装器声明相应运行依赖。AUR 辅助脚本 `scripts/generate-aur-package.sh` 使用同版本 DEB 生成本地 PKGBUILD。

## CI、版本与清理

`crates/aurora-gpui/Cargo.toml` 是桌面版本来源，与 `aurora-desktop-services` 版本保持一致。相关提交运行四个平台的测试与安装包构建；正式发布使用与源码版本匹配的新标签，所有五个桌面安装包齐全后发布草稿。已发布标签保持原样。macOS 补发流程仅支持 GPUI 标签，核对版本、标签源码和草稿状态后构建；历史版本可从 Git 标签取回当时的源码与工作流。

GitHub ARM runner 容量不足时，可使用 `Recover GPUI macOS release installer` 在 Intel runner 上交叉编译 ARM64。要一起发布已完成的其他平台，填写 `source-run-id` 并开启 `publish`。流程校验该运行的源码提交与标签一致，且 Windows、Linux、macOS Intel 三个任务均已成功，然后收集对应云端产物，核对五个安装包完整后发布草稿。

正式发布当前通过 Intel runner 交叉编译 macOS ARM64，服务与界面测试由同一流水线的 macOS Intel 任务执行。发布仍要求全部平台任务通过。打包前使用 `lipo` 检查应用和 AI 引擎均为目标架构。手动运行 `GPUI desktop checks` 时，可通过 `macos-arm64-runner` 选择原生 ARM runner 或 Intel 交叉编译。

打包器自动删除暂存目录。保存所需安装包后可执行下列命令清理编译缓存；AI 引擎文件可保留供下一次构建使用：

```sh
cargo clean --manifest-path crates/aurora-gpui/Cargo.toml
cargo clean --manifest-path crates/aurora-desktop-services/Cargo.toml
```
