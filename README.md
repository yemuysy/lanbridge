# LanBridge

English · [简体中文](README.zh-CN.md) · Rust + Tauri 2 · MIT

Start an on-demand session on a computer. One phone or another computer joins in a browser to exchange files and manually entered text. No account or mobile install is required. Choose Simplified Chinese, English or the system language. Both light and dark appearances are supported.

<!-- gallery -->

[Download](https://github.com/yemuysy/lanbridge/releases/latest) · [All releases](https://github.com/yemuysy/lanbridge/releases)

[![CI](https://github.com/yemuysy/lanbridge/actions/workflows/check.yml/badge.svg)](https://github.com/yemuysy/lanbridge/actions) [![Release](https://img.shields.io/github/v/release/yemuysy/lanbridge)](https://github.com/yemuysy/lanbridge/releases) [![MIT](https://img.shields.io/badge/license-MIT-25805f)](LICENSE)

![Desktop transfer list](docs/screenshots/en/overview.png)

Desktop and mobile browser views shown with sample data.

## Receive files in a mobile browser

![Receive files in a mobile browser](docs/screenshots/en/detail.png)

<!-- /gallery -->

Browser downloads over 1 MiB resume in 1 MiB chunks. Retry in the same tab. On the desktop Connection page, Pair again revokes the old token, clears text and incoming files and re-shares all outgoing files. Enter the new code in the original tab within five minutes and resume. Always verify the new peer. One partial download lives in memory. Closing the tab, ending sharing or choosing another large download loses the partial data. Uploads restart from zero. Optional desktop history stores up to 50 shared entries (time, IP, direction, size) locally. Clear history also clears frequent addresses. These are labels only, never trusted identities.

**Use only for non-sensitive data on a trusted private network.** HTTP is unencrypted. Someone on the network may read or alter traffic, including the pairing code and session credential. Neither a one-time code nor SHA-256 checksums provide transport encryption or protection from active tampering. Avoid public Wi-Fi, never forward this port to the internet and do not send passwords, keys or private records.

## Getting started

1. Windows requires WebView2. Extract the portable archive and keep the supplied WebView2Loader.dll beside LanBridge.exe. Preview binaries are unsigned.
2. Connect both devices to the same trusted IPv4 subnet. Pick a reachable adapter and click Start sharing on the host. Nothing listens by default. Choose 127.0.0.1 for same-computer testing only.
3. Scan the QR code or open the displayed HTTP address and enter the six-digit code. Click Connect. The QR contains the code. Do not share it or its screenshot. Only one device can join. The invitation expires after five minutes or five incorrect attempts.
4. Picking a file shares it immediately. Use Send text to paste and send manually. No automatic clipboard sync. Open Received on the other device to save or copy. Cancel an active browser transfer next to the progress bar. Use the information button to view SHA-256. The host can remove items. Removal cannot recall data already downloaded or in flight.
5. A session lasts 30 minutes from pairing. Save items before disconnecting. Reloading the browser loses the credential. If you reload or close the tab, end the old session on the host and pair again. Ending sharing clears the in-memory list and stops new downloads. Incoming files are not automatically saved. Browsers may retain local history or downloads.
6. Up to 64 MiB per file, 32 KiB per text and 40 items or 128 MiB total per room. Files are buffered in memory so peak usage is higher. If unreachable, check the selected adapter, wireless client isolation and firewall. The app does not modify router or firewall settings.

Ctrl+B or Command+B toggles the desktop sidebar. Each device has its own language selector. Addresses, codes and files require no external service.

## Build and test

Use stable Rust and the platform prerequisites for Tauri 2. Linux requires GTK 3 and WebKitGTK 4.1.

~~~sh
cargo test --no-default-features --locked
node --check ui/app.js
node tests/messages.cjs
cargo build --release --locked
~~~

Tests use loopback and disposable files only. The restricted examples/loopback.rs fixture is for browser tests using synthetic data. tests/desktop.js mocks desktop APIs. Never run these scripts against a real session. The browser uses a local copy of js-sha256 0.11.1 under the license in THIRD-PARTY.txt.

## Updates and recovery

Open **Version & updates** in the sidebar to check stable releases on demand. The Windows x64 portable updater checks the archive against the SHA-256 digest published by GitHub. The digest is not a code signature. Finish active tasks, close the app, check the destination and type YES to replace the executable. Extract a full release separately when dependencies change.

The previous executable is kept under Versions. Select Restore previous in the version dialog. If startup fails, exit all instances, save the current executable separately and copy the desired version back under its original filename. Rollback covers the main binary only. User files and settings are separate. No rollback exists on a fresh install.

Main branch builds produce test packages. Push a matching vX.Y.Z tag to publish after required checks pass. Windows packages are unsigned. macOS packages use ad hoc signing without notarization.
