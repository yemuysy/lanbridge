#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(target_os = "macos")]
mod settings_menu;
mod versions;
use lanbridge::{Item, Network, Result, Session, View, Welcome};
use std::{net::Ipv4Addr, sync::Mutex};

#[derive(Default)]
struct Manager(Mutex<Option<Session>>);
impl Manager {
    fn active(&self) -> Result<Session> {
        self.0
            .lock()
            .map_err(|_| "failed")?
            .clone()
            .ok_or("disconnected")
    }
}
async fn background<T: Send + 'static>(
    job: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|_| "failed")?
}
#[tauri::command]
async fn networks() -> Result<Vec<Network>> {
    background(lanbridge::networks).await
}
#[tauri::command]
async fn begin(ip: Ipv4Addr, visible: bool, m: tauri::State<'_, Manager>) -> Result<Welcome> {
    let (session, welcome) = Session::begin(ip).await?;
    if visible {
        if let Err(e) = session.advertise().await {
            session.end();
            return Err(e);
        }
    }
    if let Some(old) = m.0.lock().map_err(|_| "failed")?.replace(session) {
        old.end();
    }
    Ok(welcome)
}
#[tauri::command]
fn stop(m: tauri::State<'_, Manager>) -> Result<()> {
    if let Some(s) = m.0.lock().map_err(|_| "failed")?.take() {
        s.end()
    }
    Ok(())
}
#[tauri::command]
fn view(m: tauri::State<'_, Manager>) -> Result<View> {
    m.active()?.view()
}
#[tauri::command]
fn send_text(text: String, m: tauri::State<'_, Manager>) -> Result<Item> {
    m.active()?.send_text(text)
}
#[tauri::command]
async fn send_file(m: tauri::State<'_, Manager>) -> Result<Option<Item>> {
    let s = m.active()?;
    background(move || {
        let Some(p) = rfd::FileDialog::new().pick_file() else {
            return Ok(None);
        };
        s.send_file(&p).map(Some)
    })
    .await
}
#[tauri::command]
fn read_text(id: u64, m: tauri::State<'_, Manager>) -> Result<String> {
    let (meta, bytes) = m.active()?.read(id)?;
    if meta.file {
        return Err("invalid");
    }
    String::from_utf8(bytes.to_vec()).map_err(|_| "invalid")
}
#[tauri::command]
async fn receive_file(key: String, action: String, m: tauri::State<'_, Manager>) -> Result<bool> {
    let s = m.active()?;
    background(move || {
        match action.as_str() {
            "reject" => s.decline_file(&key)?,
            "memory" => s.hold_in_memory(&key)?,
            "save" => {
                let name = s.offer_name(&key)?;
                let Some(path) = rfd::FileDialog::new().set_file_name(&name).save_file() else {
                    return Ok(false);
                };
                s.receive_to(&key, &path)?;
            }
            _ => return Err("invalid"),
        }
        Ok(true)
    })
    .await
}
#[tauri::command]
async fn save(id: u64, m: tauri::State<'_, Manager>) -> Result<bool> {
    let s = m.active()?;
    background(move || {
        let (meta, _) = s.read(id)?;
        if !meta.file || !meta.guest {
            return Err("invalid");
        }
        let Some(p) = rfd::FileDialog::new().set_file_name(&meta.name).save_file() else {
            return Ok(false);
        };
        s.save(id, &p)?;
        Ok(true)
    })
    .await
}
#[tauri::command]
fn remove(id: u64, m: tauri::State<'_, Manager>) -> Result<()> {
    m.active()?.remove(id)
}
#[tauri::command]
fn renew(m: tauri::State<'_, Manager>) -> Result<Welcome> {
    m.active()?.renew()
}
#[tauri::command]
fn approve(code: String, m: tauri::State<'_, Manager>) -> Result<()> {
    m.active()?.approve(&code)
}
#[tauri::command]
async fn discover(
    ip: Ipv4Addr,
    peers: tauri::State<'_, lanbridge::PeerPicker>,
    window: tauri::WebviewWindow,
) -> Result<lanbridge::Discovery> {
    if window.label() != "main" {
        return Err("discoveryFailed");
    }
    peers.scan(ip).await
}
#[tauri::command]
fn discard_peers(
    batch: u32,
    peers: tauri::State<'_, lanbridge::PeerPicker>,
    window: tauri::WebviewWindow,
) {
    if window.label() == "main" {
        peers.discard(batch);
    }
}
#[tauri::command]
async fn open_peer(
    batch: u32,
    index: usize,
    peers: tauri::State<'_, lanbridge::PeerPicker>,
    window: tauri::WebviewWindow,
) -> Result<()> {
    if window.label() != "main" {
        return Err("peerExpired");
    }
    let picker = peers.inner().clone();
    background(move || open_pairing_page(&picker.select(batch, index)?)).await
}

#[cfg(windows)]
fn open_pairing_page(url: &str) -> Result<()> {
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: isize,
            op: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    let encoded = url.encode_utf16().chain([0]).collect::<Vec<_>>();
    let null = std::ptr::null();
    // SAFETY: the terminated string lives through the call. It contains a
    // numeric HTTPS origin selected by the Rust discovery cache, no arguments.
    let result = unsafe { ShellExecuteW(0, null, encoded.as_ptr(), null, null, 1) };
    if result <= 32 {
        Err("openFailed")
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn open_pairing_page(url: &str) -> Result<()> {
    use std::process::{Command, Stdio};
    let opener = if cfg!(target_os = "macos") {
        "/usr/bin/open"
    } else {
        "/usr/bin/xdg-open"
    };
    let status = Command::new(opener)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| "openFailed")?;
    if status.success() {
        Ok(())
    } else {
        Err("openFailed")
    }
}
fn main() {
    let builder = tauri::Builder::default()
        .manage(Manager::default())
        .manage(lanbridge::PeerPicker::default());
    #[cfg(target_os = "macos")]
    let builder = builder.setup(|app| {
        settings_menu::install(app)?;
        Ok(())
    });
    builder
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                use tauri::Manager as _;
                let _ = stop(window.state::<Manager>());
            }
            #[cfg(target_os = "macos")]
            settings_menu::cleanup(window, event);
        })
        .invoke_handler(tauri::generate_handler![
            #[cfg(target_os = "macos")]
            settings_menu::settings_language,
            #[cfg(target_os = "macos")]
            settings_menu::dismiss_settings,
            versions::release_info,
            versions::release_task,
            networks,
            discover,
            discard_peers,
            open_peer,
            approve,
            renew,
            begin,
            stop,
            view,
            send_text,
            send_file,
            receive_file,
            read_text,
            save,
            remove
        ])
        .run(tauri::generate_context!())
        .expect("LanBridge failed to start / 局域网设备中心启动失败");
}
