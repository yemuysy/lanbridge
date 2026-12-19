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

## Start a session

![Select a network and nearby visibility](docs/screenshots/en/start.png)

<!-- /gallery -->

## Choose a nearby device

![Two sample addresses with Pair in browser and Copy buttons](docs/screenshots/en/nearby.png)

On the receiving computer, select the network that connects both devices and choose **Find nearby devices**. Compare the address with the host screen. **Pair in browser** asks the system to open the selected HTTPS address. The browser request contains no pairing code. You still need to verify the certificate and approve the connection as described below.

Up to 32 unverified results are available for 30 seconds after a search. Each search allows one browser launch attempt. Close the list or search again to discard the results. If the browser fails to open, copy the matching address. If the network changes or the host restarts, search again even if the address looks the same. An unavailable adapter or overlapping local subnets can prevent discovery. In that case use the host’s QR code or manually enter its address.

## Settings

![Language, transfer history and updates](docs/screenshots/en/settings.png)

- Open **Settings…** in the desktop sidebar or press **Ctrl+,** on Windows and Linux. On macOS choose **LanBridge → Settings…** or press **⌘,**. Press Escape to return to your task. In the guest browser, use the language menu at the top.
- Choose **Follow system**, **简体中文** or **English**. Desktop preferences apply immediately. Existing language choices and history stay in place. If the app cannot save a change, check local storage permissions and free space, then try again. Browser language applies to the current page when storage is unavailable.
- **Keep addresses and transfer history** is off by default. It saves time, direction, IP and size for up to 50 shares on this computer. Turning it off stops new records. Review or clear existing records in **Devices & history**. Sharing, nearby visibility, pairing and saving files still require your decisions each time.

## Pair and share

1. Windows requires the WebView2 runtime. Extract the full portable archive. Use the same trusted private IPv4 subnet on both devices. Select a reachable address and click **Start sharing**. Nothing listens by default. Use `127.0.0.1` for local testing only.
2. **Optional discovery.** If enabled, the host broadcasts only a protocol identifier and HTTPS port on the selected subnet while waiting for the first pairing request. The other desktop listens on UDP 46739 for about three seconds when you search. Broadcasts are unauthenticated. Check the network adapter and wireless isolation if discovery fails. LanBridge does not change firewall settings. On Linux, opening a browser requires `/usr/bin/xdg-open`.
3. **Verify the certificate first.** Each new host session generates a temporary self-signed certificate in memory. The transfer uses TLS 1.3. Browsers may show a trust warning. Compare the full SHA-256 fingerprint in the browser’s certificate details with the host display. Stop if the fingerprint is unavailable, differs or the device is unfamiliar. Do not install a root certificate, disable security checks or expose the port to the internet.
4. Enter the six-digit code or scan to fill it in. Keep the QR code private. The invitation accepts one device and expires after five minutes or five incorrect attempts. Compare the new confirmation code on both screens. The host must approve before the guest can see or transfer shared items. Matching codes alone cannot verify the certificate.
5. Selecting a file starts preparing the transfer. Large uploads may need approval on the receiving computer. For text, paste from the clipboard and review before sending. Paste manually if permission is unavailable. LanBridge never reads the clipboard in the background. Open **Received** to save files or copy text. The info button shows SHA-256. Removal cannot recall data already transferred.
6. The session lasts 30 minutes from approval. Ending a share clears the in-memory list. Saving to disk requires a destination you choose. Saved copies remain on disk. The browser may retain history and downloads. Optional local desktop history keeps time, IP, direction and size for up to 50 items. Clearing it also clears frequent addresses.

## Receive files from a browser

![Desktop save, memory and decline options with sample data](docs/screenshots/en/receive.png)

- For files over 8 MiB, the desktop app shows the file name and size first. Choose **Save As…**, **Keep in Memory** or **Decline File**. Closing the save dialog returns to these choices. The sender can cancel while waiting.
- After you choose a destination, LanBridge writes chunks to a temporary file in that directory. It checks the full SHA-256 digest and reads the file back before publishing it under the chosen name. Existing files are never overwritten, even if one appears during the transfer. Choose another name if needed.
- **Keep in Memory** holds the file for this session. Save it from **Received** before disconnecting. Incoming files can occupy up to 64 MiB of staging memory in total. When the buffer is full, chunked uploads wait for a save destination or a decline. If a direct small upload fails, remove saved items from the desktop list and retry.
- If the destination is full, over quota or read-only, free up space or choose a writable folder. If the save dialog has just returned to the offer, choose another destination there. If a write fails during transfer, the host drops the partial file and keeps the session open. In the same tab, the sender can choose **Resume upload** to restart from byte zero. Choose a destination again on the host. A failed save from memory leaves the item in **Received** for another attempt before disconnecting.
- Canceling reception or disconnecting clears unfinished uploads. Saved copies remain in place. An unexpected app termination may leave a temporary file in the destination directory.

## Resume after an interruption

Files larger than 1 MiB use 1 MiB chunks. Keep the same tab and session. Choose **Resume upload** or save the file again. One partial transfer per direction is retained. After an interruption, resume or choose **Discard** before selecting another file. Discarding removes the unfinished upload. Completed files are checked against their full SHA-256 digest.

**Pair again** revokes the old token, clears text, incoming files and unfinished uploads, and shares outgoing files with the next peer. Review these files first. Pair again within five minutes in the same tab to resume downloading the same file. Refreshing or closing the tab, session expiry or closing the host may lose progress.

Limits are 64 MiB per file, 32 KiB per message, 40 items and 128 MiB per room. The browser reads uploads in chunks of at most 1 MiB. Transfer limits do not cap total process memory, which also includes the UI, downloads and verification.

Ctrl+B or Command+B toggles the desktop sidebar. Each device has its own language selector. Addresses, codes and files require no external service.

## Build and test

Use stable Rust and the platform prerequisites for Tauri 2. Linux requires GTK 3 and WebKitGTK 4.1.

~~~sh
cargo test --no-default-features --locked
node --check ui/app.js
node --check ui/settings.js
node scripts/check.cjs
node tests/messages.cjs
cargo build --release --locked
~~~

Optional loopback test for the UDP adapter filter. It uses only temporary ports on 127.0.0.1 and requires an active loopback interface.

~~~sh
cargo test --locked --no-default-features --lib -- --ignored --exact nearby::tests::loopback_adapter_socket
~~~

Tests use loopback and disposable files only. Test builds simulate out-of-space, quota and permission failures without filling a drive. The restricted examples/loopback.rs fixture is for browser tests using synthetic data. tests/desktop.js mocks desktop APIs. Never run these scripts against a real session. The browser uses a local copy of js-sha256 0.11.1 under the license in THIRD-PARTY.txt.

## Updates and recovery

In **Settings… → Version & updates**, choose **Check for updates** to contact GitHub on demand. The Windows x64 portable updater checks the archive against the SHA-256 digest published by GitHub. The digest is not a code signature. Finish active tasks, close the app, check the destination and type YES to replace the executable. Extract a full release separately when dependencies change.

The previous executable is kept under Versions. Select **Restore previous** in Settings. If startup fails, exit all instances, save the current executable separately and copy the desired version back under its original filename. Rollback covers the main binary only. User files and settings are separate. No rollback exists on a fresh install.

Main branch builds produce test packages. Push a matching vX.Y.Z tag to publish after required checks pass. Windows packages are unsigned. macOS packages use ad hoc signing without notarization.
