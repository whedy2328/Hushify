<p align="center">
  <img src="../assets/hushify.svg" width="112" alt="Hushify logo">
</p>

# Hushify · v1.0.0

[English](../README.md) · 简体中文

使用 Rust 编写的轻量原生 Windows 工具：其他应用播放声音时自动暂停 Spotify，安静后恢复播放。紧凑界面、应用筛选、系统托盘、多语言和 EcoQoS。无需账户、遥测或额外运行时。

> [!NOTE]
> **由 AI 辅助的 Vibe Coding 项目。** Hushify 由 [whedy2328](https://github.com/whedy2328) 构思、指导和测试，并借助 **ChatGPT** 开发完成。

## 下载

[Hushify v1.0.0 Windows x64](https://github.com/whedy2328/Hushify/releases/latest)（Windows 10/11）

将 `hushify.exe` 下载到可写入的文件夹并运行。更新前通过托盘退出旧版本，再替换 EXE 文件。设置会保留。可执行文件未签名。

图标及翻译已内置于 EXE。保存设置时会创建配置文件。

## 使用

- **自动暂停：** Hushify 自动暂停 Spotify，忽略 Windows 系统声音，并且只恢复自己触发的暂停。
- **自启动：** Hushify 可隐藏启动。自动播放会无限期等待 Spotify，即使之后手动启动也可以；Hushify 不会自行启动 Spotify。
- **筛选：** 用逗号分隔 EXE 名称。排除规则优先，允许列表留空时允许其他应用。灰色示例不是规则。
- **选择应用：** 点击任一筛选框旁的 `+`，即可搜索正在运行的 EXE 并添加多个应用。仍支持手动输入；点击应用保存选择。
- **重置设置：** 确认后恢复默认设置，包括筛选和自启动选项，保留语言和现有日志。
- **频繁中断：** 同一应用快速触发四次暂停时，立即弹出置顶确认窗口。检测时间窗口随延迟设置调整。在你决定之前暂时忽略该应用；未经同意不会永久排除。
- **语言：** 首次启动检测 Windows 界面语言，不支持时使用英语。两个窗口均可选择 14 种语言并保存手动选择。
- **退出：** 可通过窗口或托盘退出。启用关闭时最小化到托盘，X 隐藏窗口；否则退出 Hushify。
- **主题：** 界面和语言菜单自动跟随 Windows 应用的浅色或深色设置。
- **更新：** 启动时检查一次 GitHub，也可手动检查；通过 Windows 通知新版本。自动更新默认关闭，启用后会校验 EXE 的 SHA-256，并在窗口最小化或隐藏时安装。

在高级设置中调整灵敏度、最短声音时长、静音等待和应用筛选。默认：0%，最短声音 0 毫秒，静音等待 0 毫秒；采样 50 毫秒。实际响应取决于 Windows 和 Spotify。启用 EcoQoS 和低优先级；延迟排查时可使用 `hushify.exe --normal-priority`。需要具有 Windows 媒体会话的本地 Spotify 桌面版。不支持网页版或远程 Spotify Connect。不会录制、传输或修改音频。

诊断日志默认关闭。可在高级设置中启用，以目标 20 毫秒间隔在本地记录 EXE 名称、设置、音频峰值和媒体控制事件。最多保留两个 8 MiB 文件：Hushify.log 和 Hushify.previous.log。请先检查日志，再自愿附加到 Issue。不会记录实际音频、曲名、网址或完整路径。

## 构建

Windows 上安装 Rust stable：`cargo test --locked`、`cargo build --locked --release`。[翻译目录](../locales/catalog.txt)。

## 许可证与隐私

[MIT 许可证](../LICENSE) · [隐私](../PRIVACY.md)
