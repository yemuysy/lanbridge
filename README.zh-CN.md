# LanBridge 局域网设备中心

简体中文 · [English](README.md) · Rust + Tauri 2 · MIT

电脑按需开启临时共享。另一台电脑或手机用浏览器配对后，双方可以发送文件和文字。无需注册，不要求在手机安装客户端。界面可选简体中文、英文或跟随系统，支持浅色与深色外观。

<!-- gallery -->

[下载成品](https://github.com/yemuysy/lanbridge/releases/latest) · [全部版本](https://github.com/yemuysy/lanbridge/releases)

[![CI](https://github.com/yemuysy/lanbridge/actions/workflows/check.yml/badge.svg)](https://github.com/yemuysy/lanbridge/actions) [![Release](https://img.shields.io/github/v/release/yemuysy/lanbridge)](https://github.com/yemuysy/lanbridge/releases) [![MIT](https://img.shields.io/badge/license-MIT-25805f)](LICENSE)

![桌面收发清单](docs/screenshots/zh-CN/overview.png)

桌面与手机浏览器界面使用示例数据。

## 手机浏览器接收文件

![手机浏览器接收文件](docs/screenshots/zh-CN/detail.png)

<!-- /gallery -->

浏览器下载超过 1 MiB 的文件时，按 1 MiB 分块。中断后在同一标签重试。电脑端“设备连接 → 重新配对”会撤销旧凭证、清空文字和收到的文件，并向新设备重新共享所有已发送文件。请核对设备，在原标签页五分钟内输入新码，继续保存。仅在内存保留一个未完成下载，关闭标签、结束共享或下载其他大文件后丢失。上传中断需重新发送。桌面端可选保留最近 50 条共享记录，仅含时间、IP、方向和大小。清除记录也会清空常用地址，地址不作为可信身份。

**仅在可信的私人网络传输非敏感内容。** 本版使用未加密的 HTTP，同网段观察者可能读取或篡改传输，包括配对码和会话凭证。一次性码与 SHA-256 校验不能提供传输加密或抵御主动篡改。不要将端口映射到公网，不要在公共 Wi-Fi 共享，不要发送口令、密钥或私人资料。

## 开始使用

1. Windows 便携版需要 WebView2 运行时。完整解压，保持 LanBridge.exe 和随附的 WebView2Loader.dll 在一起。预览版未签名。
2. 两台设备连接到同一个可信的 IPv4 子网。在电脑上选对方能访问的网卡地址，点击「开启临时共享」。初始不监听任何端口。选择 127.0.0.1 只能在这台电脑测试。
3. 用手机相机扫描二维码，或在浏览器打开电脑显示的 HTTP 地址并输入六位码，点击「连接」。二维码包含本次配对码，请不要转发或分享截图。五分钟内仅允许一台设备配对，五次错误会关闭入口。
4. 选择「发送文件」后所选内容即进入共享区，或使用「发送文字」手动粘贴和发送。程序不会自动同步剪贴板。接收方到「收到」中保存文件或复制文字。浏览器传输进度条旁可点击取消。电脑端使用信息按钮查看 SHA-256，移除按钮撤回共享区里的内容。已下载或正在下载的数据无法收回。
5. 会话从配对成功起持续 30 分钟。请在断开前保存内容。浏览器在普通刷新后不保留凭证，若刷新或关闭标签页，请在电脑端断开并重新配对。电脑关闭共享后不再提供下载，内存列表清空。不会自动写入收到的文件。浏览器可能在本机保留历史记录或下载文件。
6. 单文件不超过 64 MiB，单条文字不超过 32 KiB。双方共享区合计最多 40 项、128 MiB。文件整块读入内存，实际峰值高于该限制。无法连接时核对网卡、访客网络隔离和系统防火墙。程序不会修改路由器或防火墙设置。

电脑端 Ctrl+B 或 Command+B 折叠侧栏。双方均可手动选择语言。设备地址、配对码和文件均不需要外部服务。

## 构建与测试

安装稳定版 Rust 和对应系统的 Tauri 2 依赖。Linux 构建需 GTK 3、WebKitGTK 4.1。执行以下命令。

~~~sh
cargo test --no-default-features --locked
node --check ui/app.js
node tests/messages.cjs
cargo build --release --locked
~~~

测试仅使用本机回环网络和临时文件。examples/loopback.rs 是供浏览器测试的受限样例，使用合成数据。tests/desktop.js 使用模拟桌面接口。不要将测试脚本用于真实共享。浏览器端本地提供 js-sha256 0.11.1，许可见 THIRD-PARTY.txt。

## 版本、下载与恢复

点击侧栏的“版本与更新”，按需访问 GitHub 稳定版。Windows x64 便携版可以启动版本管理窗口。确认路径，完成任务并退出应用，输入 YES 后才更换主程序。下载包使用 GitHub 发布附件提供的 SHA-256 核验。摘要检查不等于代码签名。若第三方依赖变化，请单独解压完整包。

上次的可执行文件会保留在 Versions 目录。可在版本窗口选择回退。如果程序无法启动，先退出所有实例，把当前主程序另存，再将 Versions 下所需的文件复制回应用目录并恢复原文件名。此回退仅覆盖主程序，不迁移或恢复用户数据。首次安装没有旧版本。

主分支运行打包检查。推送与源码版本匹配的 vX.Y.Z 标签，所有必需平台测试、构建成功后自动发布正式附件。Windows 程序未签名，macOS 使用临时签名且未经公证。
