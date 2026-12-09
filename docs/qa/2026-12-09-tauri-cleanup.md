# 桌面构建遗留清理（2026-12-09）

## 变更

- 删除已失效的 `tsconfig.review.json`。桌面程序仅使用 Rust GPUI，现有源文件和构建流程均无需 Node.js。
- macOS 补发流程仅支持 GPUI 标签，删除旧 Tauri、Node.js 和 npm 构建分支；校验标签、版本、提交及草稿状态后才允许构建和上传。
- Windows 构建依赖从 `tauri-winres` 替换为独立的 `winresource 0.1.34`。继续嵌入图标资源 1、产品名、文件说明、公司名和 Cargo 包版本；保留 Common Controls v6 清单。
- 独立 Windows 测试程序使用与正式应用相同的资源编译模块，检查自身可执行文件中的图标、版本字符串及清单，覆盖实际资源链接。
- 旧界面归档包含此前未提交的改动，已校验 SHA-256 并移至项目外的 `../RustDict-legacy-archive/2026-12-09/`，保留恢复材料。
- 共享 Rust 核心和私有 Flutter 项目的接口、路径保持原样。

## 本地验证

- GPUI release 配置编译检查通过。
- GPUI 后台测试：17 项库测试和 60 项界面布局、事件测试通过；1 项音频测试按既有配置跳过。
- 打包和发布流程：11 项 Python 测试通过，包括真实 NSIS 安装脚本编译及 6 项发布保护用例。
- 两个工作流的 actionlint 检查通过。
- 独立窗口尺寸测试：macOS 上 2 项通过；Windows MSVC 目标的测试代码交叉编译检查通过。
- 活跃 Cargo 清单和锁文件中已无 Tauri 依赖。

## Windows 原生验证

[GitHub Actions 48253478088](https://github.com/theonegis/Aurora-Dict/actions/runs/48253478088) 使用提交 `a94f245`，Windows runner 上的资源及窗口尺寸验证步骤已通过，覆盖 5 项测试；打包与发布保护测试步骤也已通过。

旧资源工具与链接器均嵌入 manifest，会导致 `CVT1100: duplicate resource`。更换工具后，同一原生测试程序成功链接并验证图标、版本字符串和 Common Controls v6 清单。完整 GPUI 编译及安装包任务仍由该运行继续执行。

以上界面检查均在后台执行，未激活桌面窗口，未播放音视频。
