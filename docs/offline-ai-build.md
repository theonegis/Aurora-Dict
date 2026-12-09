# 本地 AI 引擎构建

Aurora Dict 的 GPUI 安装包默认携带独立的 `llama-server`。模型由用户在设置页按需下载。桌面程序由 Cargo 编译，安装包由 `scripts/package-gpui.py` 生成；完整平台依赖与命令见 [BUILD.md](../BUILD.md)。

## 使用已有引擎

应用构建只消费目标平台对应的引擎二进制。准备和验证预编译文件：

```sh
AURORA_LLAMA_SERVER_PREBUILT=/absolute/path/to/llama-server \
  bash scripts/prepare-llama-sidecar.sh aarch64-apple-darwin
```

若文件已经位于 `binaries/llama-server-aarch64-apple-darwin`，直接执行：

```sh
bash scripts/prepare-llama-sidecar.sh aarch64-apple-darwin
```

准备脚本验证引擎的 `libllama/libggml` 动态依赖，并在本机目标匹配时静默执行 `--version`。验证通过后引擎保存在根目录 `binaries/`，作为打包输入。

## 显式编译引擎

维护者或 CI 从源码构建时设置 `AURORA_BUILD_LLAMA_FROM_SOURCE=1`：

```sh
AURORA_BUILD_LLAMA_FROM_SOURCE=1 \
  bash scripts/prepare-llama-sidecar.sh aarch64-apple-darwin
```

脚本固定下载 llama.cpp `b5401`，使用独立 CMake 构建目录和 `BUILD_SHARED_LIBS=OFF`。已有源码可通过 `AURORA_LLAMA_CPP_SOURCE=/absolute/path/to/llama.cpp` 指定，由维护者确认其版本。macOS 启用 Metal；Windows 使用静态 C/C++ 运行库。

准备脚本、Cargo 构建与打包命令使用同一目标，目标平台包括：

- macOS Apple Silicon：`aarch64-apple-darwin`
- macOS Intel：`x86_64-apple-darwin`
- Windows x64：`x86_64-pc-windows-msvc`
- Linux x64：`x86_64-unknown-linux-gnu`

## 构建与打包 GPUI

以下示例在 Apple Silicon Mac 上执行：

```sh
export MACOSX_DEPLOYMENT_TARGET=15.0
cargo build --locked --release --target aarch64-apple-darwin \
  --manifest-path crates/aurora-gpui/Cargo.toml
python3 scripts/package-gpui.py --target aarch64-apple-darwin \
  --executable crates/aurora-gpui/target/aarch64-apple-darwin/release/aurora-gpui \
  --sidecar binaries/llama-server-aarch64-apple-darwin \
  --out output/native
```

若自行设置 `CARGO_TARGET_DIR`，相应调整 `--executable`。其他平台应在对应操作系统构建，详见 [BUILD.md](../BUILD.md)。

GitHub 的 `Release desktop installers` 与手动 `Build offline AI installers` 都调用 GPUI 原生工作流，生成两个 macOS DMG、Windows 安装器、Linux DEB 和 RPM。

## 清理

保留最终安装包和验证日志后，删除本次生成的 Cargo 与 llama.cpp CMake 临时目录。`binaries/` 下的引擎可以留待下次使用；这些文件通过 `.gitignore` 排除提交。
