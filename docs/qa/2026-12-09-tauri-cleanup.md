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

完整 GPUI 链接随后报 `CVT1100: duplicate resource`。进一步检查确认：GPUI 默认的 `windows-manifest` 已嵌入 Common Controls v6 和 PerMonitorV2，额外的 `/MANIFEST:EMBED` 再次生成同编号清单，导致冲突。独立资源测试当时缺少 GPUI 清单，未覆盖这个组合。

提交 `792b602` 删除额外注入，显式启用 GPUI 的 `windows-manifest`；快速原生测试加入 GPUI 0.2.2 清单样例，与应用图标/版本资源一起链接，并检查 PerMonitorV2。Windows MSVC 测试代码交叉编译检查与本机 2 项可移植测试通过。新的完整平台编译结果见后续 Actions 运行。

最终清理提交 `a897f94` 对应的 [Actions 48256331603](https://github.com/theonegis/Aurora-Dict/actions/runs/48256331603) 中，Windows 的资源/窗口约束测试步骤已通过，覆盖补充后的双资源库链接；四个平台的打包/发布保护测试步骤均已通过。完整 GPUI 编译及安装包任务继续由该运行执行。

## 二次残留核查

- 核查全部 4 个工作流、3 个构建/打包脚本、第一方 Cargo 清单和锁文件，以及包含隐藏和忽略文件的本地项目目录；未发现 `src-tauri`、Node 项目清单、npm 锁文件、TypeScript/Vite 构建配置或 `node_modules`。
- 删除 `.gitignore` 中 npm/yarn/pnpm 日志、TypeScript、Playwright 以及已删除的 `MyDict` 工程例外规则，保留 GPUI 安装包、Rust 构建输出、私密配置和研究缓存规则。
- 另发现忽略目录 `aur/` 留有旧 0.1.1 的 GTK/WebKit 打包配置及两个安装包，已将 4 个文件移至项目外 `../RustDict-legacy-archive/2026-12-09/aur-tauri-0.1.1/` 并逐项核对 SHA-256。
- 将本地 AI 构建教程改为根目录 `binaries/`、Cargo 与 GPUI 打包器；更新 AUR 教程资产名及当前服务说明，移除对已删除源码路径的说明。
- 使用 Cargo 解析全部桌面目标的实际构建/运行依赖树，确认未启用 Tauri、Wry、Tao、WebKit 或 JavaScriptCore；保留上游组件的未启用可选接口与许可证。
- 保留现有用户数据目录与只读偏好迁移，核对私有 Flutter 工程仍通过原相对路径引用 `aurora-core`。拒绝旧标签的测试样例及历史验收记录保持可追溯。
- 本次重新运行 11 项打包/发布保护测试、全部工作流 actionlint 和 Shell 语法检查，均通过；实际 llama.cpp 引擎准备与独立运行校验通过。

以上界面检查均在后台执行，未激活桌面窗口，未播放音视频。
