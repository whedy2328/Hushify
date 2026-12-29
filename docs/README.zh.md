# Hushify · v1.0.0

[English](../README.md) · 简体中文

使用 Rust 编写的轻量原生 Windows 工具：其他应用播放声音时自动暂停 Spotify，安静后恢复播放。紧凑界面、应用筛选、系统托盘、多语言和 EcoQoS。无需账户、遥测或额外运行时。

## 下载

[Hushify v1.0.0 Windows x64](../dist/Hushify-v1.0.0-Windows-x64.zip)（Windows 10/11）

解压到可写入的文件夹并运行 `hushify.exe`。更新前通过托盘退出旧版本，再替换文件。设置会保留。可执行文件未签名。

ZIP 仅包含可执行文件，图标及翻译已内置。保存设置时会创建配置文件。

## 使用

- **自动暂停：** 启用并应用。Hushify 只恢复自己触发的暂停，音频过渡由 Spotify 处理。
- **自启动：** Hushify 可隐藏启动。自动播放会等待已运行的 Spotify；请单独配置 Spotify 自启动。
- **筛选：** 用逗号分隔 EXE 名称。排除规则优先，允许列表留空时允许其他应用。灰色示例不是规则。
- **频繁中断：** 同一应用在一秒内触发三次暂停，会弹出置顶确认窗口。由你决定是否排除。
- **语言：** 首次启动检测 Windows 界面语言，不支持时使用英语。两个窗口均可选择 14 种语言并保存手动选择。
- **退出：** 在窗口或托盘中选择退出；隐藏窗口不会停止监控。
- **主题：** 界面和语言菜单自动跟随 Windows 应用的浅色或深色设置。

固定阈值 0.01%，每 50 ms 采样，无额外等待。实际响应取决于 Windows 和 Spotify。启用 EcoQoS 和低优先级；延迟排查时可使用 `hushify.exe --normal-priority`。需要具有 Windows 媒体会话的本地 Spotify 桌面版。不支持网页版或远程 Spotify Connect。不会录制、传输或修改音频。

## 构建

Windows 上安装 Rust stable：`cargo test --locked`、`cargo build --locked --release`。[翻译目录](../locales/catalog.txt)。
