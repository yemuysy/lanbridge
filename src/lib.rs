mod nearby;
mod peer_picker;
pub use peer_picker::{Discovery, PeerPicker};
mod parts;
pub use nearby::discover;
pub use parts::Offer;
mod tls;
use axum::serve::ListenerExt;
use axum::{
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, Path, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use if_addrs::IfAddr;
use qrcodegen::{QrCode, QrCodeEcc};
use rand::Rng;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr},
    path::Path as FilePath,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    net::TcpListener,
    sync::{watch, Semaphore},
};
pub type Result<T> = std::result::Result<T, &'static str>;
const MAX_FILE: usize = 64 * 1024 * 1024;
const MAX_TOTAL: usize = 2 * MAX_FILE;
const MAX_TEXT: usize = 32 * 1024;
const LIFE: Duration = Duration::from_secs(1800);
const PAIR_TIME: Duration = Duration::from_secs(300);

#[derive(Clone, Serialize, Debug, PartialEq, Eq)]
pub struct Network {
    pub ip: Ipv4Addr,
    pub name: String,
    #[serde(skip)]
    mask: Ipv4Addr,
    // Internal discovery identity. Do not include adapter identifiers in the UI.
    #[serde(skip)]
    interface: Option<u32>,
}
// The selector identifies its row by IP. If different interfaces expose
// that same IP, keep the existing manual host option but disable discovery.
fn unique_addresses(rows: &mut Vec<Network>) {
    rows.sort_by_key(|r| (r.ip.octets()[0] != 192, r.ip));
    rows.dedup_by(|duplicate, first| {
        if first.ip != duplicate.ip {
            return false;
        }
        if first != duplicate {
            first.interface = None;
        }
        true
    });
}
pub fn networks() -> Result<Vec<Network>> {
    let mut rows = Vec::new();
    for nic in if_addrs::get_if_addrs().map_err(|_| "noNetwork")? {
        let active = nic.is_oper_up();
        if let IfAddr::V4(a) = nic.addr {
            if a.ip.is_private() && !a.netmask.is_unspecified() {
                rows.push(Network {
                    ip: a.ip,
                    name: nic.name,
                    mask: a.netmask,
                    interface: nic.index.filter(|&i| active && i != 0),
                });
            }
        }
    }
    unique_addresses(&mut rows);
    rows.push(Network {
        ip: Ipv4Addr::LOCALHOST,
        mask: Ipv4Addr::new(255, 255, 255, 255),
        name: "loopback".into(),
        interface: None,
    });
    Ok(rows)
}
#[derive(Clone, Serialize, Debug)]
pub struct Item {
    pub id: u64,
    pub file: bool,
    pub name: String,
    pub size: usize,
    pub digest: String,
    pub guest: bool,
    pub saved: bool,
}
struct Entry {
    meta: Item,
    content: Bytes,
}
impl Network {
    fn contains(&self, ip: Ipv4Addr) -> bool {
        let mask = u32::from(self.mask);
        u32::from(ip) & mask == u32::from(self.ip) & mask
    }
}
struct Peer {
    ip: Ipv4Addr,
    token: String,
}
fn save_error(error: std::io::Error) -> &'static str {
    use std::io::ErrorKind::*;
    // Quota, delayed allocation and read-only mounts can fail after creation.
    #[cfg(windows)]
    match error.raw_os_error() {
        Some(39 | 112 | 1295) => return "diskFull",
        Some(19) => return "writeDenied",
        _ => {}
    }
    match error.kind() {
        StorageFull | QuotaExceeded => "diskFull",
        PermissionDenied | ReadOnlyFilesystem => "writeDenied",
        AlreadyExists => "exists",
        _ => "write",
    }
}
struct Room {
    receive_error: Option<&'static str>,
    started: Instant,
    code: String,
    peer: Option<Peer>,
    pending: Option<(Peer, String)>,
    incoming: Option<parts::Pending>,
    completed: Option<parts::Spec>,
    failed: u8,
    entries: Vec<Entry>,
    seq: u64,
    open: bool,
}
impl Room {
    fn valid(&self) -> bool {
        self.open && self.started.elapsed() < if self.peer.is_some() { LIFE } else { PAIR_TIME }
    }
    fn add(
        &mut self,
        file: bool,
        name: String,
        data: Bytes,
        guest: bool,
        hash: String,
    ) -> Result<Item> {
        if !self.valid() || self.peer.is_none() {
            return Err("disconnected");
        }
        if data.len() > MAX_FILE || (!file && data.len() > MAX_TEXT) {
            return Err("size");
        }
        if !file
            && (std::str::from_utf8(&data)
                .map_err(|_| "invalid")?
                .trim()
                .is_empty())
        {
            return Err("invalid");
        }
        if file && !filename_ok(&name) {
            return Err("filename");
        }
        if file
            && guest
            && (self.incoming.as_ref().is_some_and(|p| p.reserve() > 0)
                || !self.can_buffer(data.len()))
        {
            return Err("bufferFull");
        }
        if !self.has_room(data.len()) {
            return Err("full");
        }
        if file && guest {
            self.receive_error = None;
        }
        self.seq += 1;
        let meta = Item {
            id: self.seq,
            file,
            name,
            size: data.len(),
            digest: hash,
            guest,
            saved: false,
        };
        self.entries.push(Entry {
            meta: meta.clone(),
            content: data,
        });
        Ok(meta)
    }
    fn snapshot(&self) -> View {
        View {
            connected: self.peer.is_some(),
            pending: self.pending.as_ref().map(|(_, code)| code.clone()),
            peer: self
                .peer
                .as_ref()
                .or_else(|| self.pending.as_ref().map(|p| &p.0))
                .map(|p| p.ip.to_string()),
            remaining: (if self.peer.is_some() { LIFE } else { PAIR_TIME })
                .saturating_sub(self.started.elapsed())
                .as_secs(),
            offer: None,
            receive_error: None,
            items: self.entries.iter().rev().map(|e| e.meta.clone()).collect(),
        }
    }
}
#[derive(Serialize, Debug)]
pub struct View {
    pub connected: bool,
    pub pending: Option<String>,
    pub peer: Option<String>,
    pub remaining: u64,
    pub items: Vec<Item>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offer: Option<Offer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receive_error: Option<&'static str>,
}
#[derive(Serialize)]
pub struct Welcome {
    pub url: String,
    pub pin: String,
    pub qr: Vec<String>,
    pub fingerprint: String,
    #[cfg(test)]
    #[serde(skip)]
    certificate: Vec<u8>,
}
#[derive(Clone)]
pub struct Session {
    room: Arc<Mutex<Room>>,
    net: Network,
    host: String,
    certificate: Vec<u8>,
    stop: watch::Sender<bool>,
    uploads: Arc<Semaphore>,
}
fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}
fn digest(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}
fn filename_ok(name: &str) -> bool {
    if name.is_empty()
        || name.len() > 240
        || name.trim() != name
        || name.starts_with('.')
        || name.ends_with('.')
        || name.chars().any(|c| {
            c.is_control()
                || "\\/:*?\"<>|".contains(c)
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
    ) && !(stem.len() == 4
        && (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.ends_with(|c: char| c.is_ascii_digit()))
}
fn qr_rows(url: &str) -> Result<Vec<String>> {
    let q = QrCode::encode_text(url, QrCodeEcc::Medium).map_err(|_| "failed")?;
    Ok((0..q.size())
        .map(|y| {
            (0..q.size())
                .map(|x| if q.get_module(x, y) { '1' } else { '0' })
                .collect()
        })
        .collect())
}
impl Session {
    pub async fn begin(ip: Ipv4Addr) -> Result<(Self, Welcome)> {
        let net = networks()?
            .into_iter()
            .find(|n| n.ip == ip)
            .ok_or("noNetwork")?;
        let listener = TcpListener::bind((ip, 0)).await.map_err(|_| "bind")?;
        let host = listener.local_addr().map_err(|_| "bind")?.to_string();
        let (listener, certificate) = tls::SecureListener::new(listener, net.clone())?;
        let url = format!("https://{host}");
        let pin = format!("{:06}", rand::rng().random_range(0..1_000_000u32));
        let qr = qr_rows(&format!("{url}/#{pin}"))?;
        let (stop, mut quit) = watch::channel(false);
        let s = Self {
            net,
            host,
            certificate: certificate.clone(),
            stop,
            uploads: Arc::new(Semaphore::new(1)),
            room: Arc::new(Mutex::new(Room {
                started: Instant::now(),
                code: pin.clone(),
                peer: None,
                pending: None,
                incoming: None,
                receive_error: None,
                completed: None,
                failed: 0,
                entries: vec![],
                seq: 0,
                open: true,
            })),
        };
        let app = router(s.clone());
        let watch_session = s.clone();
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(1));
            loop {
                tokio::select! {
                    _=quit.changed()=>break,
                    _=tick.tick()=>{if watch_session.lock().is_err(){break;}}
                }
            }
            watch_session.end();
        });
        let mut closed = s.stop.subscribe();
        let handle = s.clone();
        tokio::spawn(async move {
            let server = axum::serve(
                listener.tap_io(|_| {}),
                app.into_make_service_with_connect_info::<SocketAddr>(),
            );
            tokio::select! {_=server.into_future()=>(),_=closed.changed()=>()}
            handle.end();
        });
        Ok((
            s,
            Welcome {
                url,
                pin,
                qr,
                fingerprint: digest(&certificate),
                #[cfg(test)]
                certificate,
            },
        ))
    }
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Room>> {
        let r = self.room.lock().map_err(|_| "failed")?;
        if !r.valid() {
            return Err("disconnected");
        }
        Ok(r)
    }
    pub fn end(&self) {
        if let Ok(mut r) = self.room.lock() {
            r.open = false;
            r.peer = None;
            r.pending = None;
            r.entries.clear();
            r.incoming = None;
            r.completed = None;
            r.receive_error = None;
            r.code.clear();
        }
        self.stop.send_replace(true);
    }
    pub fn renew(&self) -> Result<Welcome> {
        let mut r = self.lock()?;
        if r.peer.is_none() {
            return Err("disconnected");
        }
        let pin = format!("{:06}", rand::rng().random_range(0..1_000_000u32));
        let url = format!("https://{}", self.host);
        let qr = qr_rows(&format!("{url}/#{pin}"))?;
        r.peer = None;
        r.incoming = None;
        r.completed = None;
        r.receive_error = None;
        r.code = pin.clone();
        r.failed = 0;
        r.started = Instant::now();
        r.entries.retain(|e| !e.meta.guest && e.meta.file);
        Ok(Welcome {
            url,
            pin,
            qr,
            fingerprint: digest(&self.certificate),
            #[cfg(test)]
            certificate: self.certificate.clone(),
        })
    }
    pub fn approve(&self, code: &str) -> Result<()> {
        let mut r = self.lock()?;
        if !r
            .pending
            .as_ref()
            .is_some_and(|(_, expected)| expected == code)
        {
            return Err("disconnected");
        }
        r.peer = r.pending.take().map(|(peer, _)| peer);
        r.started = Instant::now();
        Ok(())
    }
    pub fn view(&self) -> Result<View> {
        let r = self.lock()?;
        let mut v = r.snapshot();
        v.offer = r.offer();
        v.receive_error = r.receive_error;
        Ok(v)
    }
    pub fn send_text(&self, text: String) -> Result<Item> {
        if text.len() > MAX_TEXT {
            return Err("size");
        }
        let hash = digest(text.as_bytes());
        self.lock()?
            .add(false, String::new(), Bytes::from(text), false, hash)
    }
    pub fn send_file(&self, p: &FilePath) -> Result<Item> {
        let meta = p.symlink_metadata().map_err(|_| "read")?;
        if !meta.is_file() || meta.len() > MAX_FILE as u64 {
            return Err("size");
        }
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("filename")?
            .to_owned();
        let mut bytes = Vec::new();
        std::fs::File::open(p)
            .map_err(|_| "read")?
            .take(MAX_FILE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "read")?;
        let hash = digest(&bytes);
        self.lock()?.add(true, name, bytes.into(), false, hash)
    }
    pub fn read(&self, id: u64) -> Result<(Item, Bytes)> {
        let r = self.lock()?;
        let entry = r
            .entries
            .iter()
            .find(|e| e.meta.id == id && !e.meta.saved)
            .ok_or("removed")?;
        Ok((entry.meta.clone(), entry.content.clone()))
    }
    pub fn save(&self, id: u64, p: &FilePath) -> Result<()> {
        let (meta, data) = self.read(id)?;
        if !meta.file || !meta.guest {
            return Err("invalid");
        }
        if p.try_exists().map_err(save_error)? {
            return Err("exists");
        }
        if digest(&data) != meta.digest {
            return Err("hash");
        }
        let mut tmp =
            tempfile::NamedTempFile::new_in(p.parent().ok_or("write")?).map_err(save_error)?;
        tmp.write_all(&data)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(save_error)?;
        // Revalidate after I/O and serialize publication with removal and stop.
        let r = self.lock()?;
        if !r.entries.iter().any(|e| e.meta.id == id && !e.meta.saved) {
            return Err("removed");
        }
        tmp.persist_noclobber(p).map_err(|e| save_error(e.error))?;
        Ok(())
    }
    pub fn remove(&self, id: u64) -> Result<()> {
        self.lock()?.entries.retain(|e| e.meta.id != id);
        Ok(())
    }
}
use std::future::IntoFuture;
#[derive(Deserialize)]
struct Join {
    pin: String,
}
fn failure(status: StatusCode, k: &str) -> Response {
    (status, Json(json!({"error":k}))).into_response()
}
fn fail(k: &str) -> Response {
    failure(StatusCode::BAD_REQUEST, k)
}
fn peer(req: &Request) -> Option<Ipv4Addr> {
    match req.extensions().get::<ConnectInfo<SocketAddr>>()?.0 {
        SocketAddr::V4(addr) => Some(*addr.ip()),
        _ => None,
    }
}
fn header<'a>(h: &'a HeaderMap, key: &str) -> &'a str {
    h.get(key).and_then(|s| s.to_str().ok()).unwrap_or("")
}
async fn guard(State(s): State<Session>, req: Request, next: Next) -> Response {
    let Some(ip) = peer(&req) else {
        return fail("invalid");
    };

    let path = req.uri().path();
    let origin = header(req.headers(), "origin");
    let permitted = s.net.contains(ip)
        && header(req.headers(), "host") == s.host
        && (origin.is_empty() || origin == format!("https://{}", s.host));
    if !permitted {
        return failure(StatusCode::FORBIDDEN, "blocked");
    }
    let protected = !matches!(
        path,
        "/" | "/join" | "/style.css" | "/messages.js" | "/app.js" | "/digest.js"
    );
    {
        let Ok(room) = s.lock() else {
            return failure(StatusCode::GONE, "disconnected");
        };
        if protected
            && !room
                .peer
                .as_ref()
                .or_else(|| {
                    if matches!(path, "/items" | "/leave") {
                        room.pending.as_ref().map(|(p, _)| p)
                    } else {
                        None
                    }
                })
                .is_some_and(|p| {
                    p.ip == ip
                        && header(req.headers(), "authorization").strip_prefix("Bearer ")
                            == Some(p.token.as_str())
                })
        {
            return failure(
                StatusCode::UNAUTHORIZED,
                if room.peer.is_none() {
                    "rejoin"
                } else {
                    "disconnected"
                },
            );
        }
    }
    let _permit = if matches!(path, "/upload" | "/resume" | "/chunk" | "/discard") {
        match s.uploads.try_acquire() {
            Ok(p) => Some(p),
            Err(_) => return fail("busy"),
        }
    } else {
        None
    };
    let mut res = match tokio::time::timeout(Duration::from_secs(180), next.run(req)).await {
        Ok(r) => r,
        Err(_) => return fail("timeout"),
    };
    let h = res.headers_mut();
    h.insert("cache-control", "no-store".parse().unwrap());
    h.insert("x-content-type-options", "nosniff".parse().unwrap());
    h.insert("referrer-policy", "no-referrer".parse().unwrap());
    h.insert("content-security-policy","default-src 'self'; img-src 'self' data:; connect-src 'self'; script-src 'self'; style-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'; object-src 'none'".parse().unwrap());
    res
}
async fn join(
    State(s): State<Session>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    Json(input): Json<Join>,
) -> Response {
    let Ok(mut r) = s.lock() else {
        return fail("disconnected");
    };
    if r.peer.is_some() || r.pending.is_some() {
        return fail("occupied");
    }
    if r.code != input.pin {
        r.failed += 1;
        if r.failed >= 5 {
            r.open = false;
            return fail("locked");
        }
        return fail("wrongPin");
    }
    let SocketAddr::V4(addr) = remote else {
        return fail("invalid");
    };
    let token = hex(&rand::random::<[u8; 32]>());
    let code = format!("{:06}", rand::rng().random_range(0..1_000_000u32));
    r.pending = Some((
        Peer {
            ip: *addr.ip(),
            token: token.clone(),
        },
        code,
    ));
    r.code.clear();
    Json(json!({"token":token})).into_response()
}
async fn upload(State(s): State<Session>, headers: HeaderMap, bytes: Bytes) -> Response {
    let file = match header(&headers, "x-kind") {
        "file" => true,
        "text" => false,
        _ => return fail("invalid"),
    };
    let name = if file {
        match percent_encoding::percent_decode_str(header(&headers, "x-name")).decode_utf8() {
            Ok(n) => n.into_owned(),
            Err(_) => return fail("filename"),
        }
    } else {
        String::new()
    };
    let expected = header(&headers, "x-digest").to_owned();
    let Ok((bytes, hash)) = tokio::task::spawn_blocking(move || {
        let h = digest(&bytes);
        (bytes, h)
    })
    .await
    else {
        return fail("failed");
    };
    if expected != hash {
        return fail("hash");
    }
    let Ok(mut room) = s.lock() else {
        return fail("disconnected");
    };
    if !authenticated(&room, &headers) {
        return failure(StatusCode::UNAUTHORIZED, "disconnected");
    }
    match room.add(file, name, bytes, true, hash) {
        Ok(meta) => Json(meta).into_response(),
        Err(k) => fail(k),
    }
}
fn authenticated(room: &Room, headers: &HeaderMap) -> bool {
    room.peer.as_ref().is_some_and(|p| {
        header(headers, "authorization").strip_prefix("Bearer ") == Some(p.token.as_str())
    })
}
fn waiting(room: &Room, headers: &HeaderMap) -> bool {
    room.pending.as_ref().is_some_and(|(p, _)| {
        header(headers, "authorization").strip_prefix("Bearer ") == Some(p.token.as_str())
    })
}
async fn download(State(s): State<Session>, Path(id): Path<u64>, headers: HeaderMap) -> Response {
    let Ok(r) = s.lock() else {
        return fail("disconnected");
    };
    if !authenticated(&r, &headers) {
        return failure(StatusCode::UNAUTHORIZED, "disconnected");
    }
    let Some(entry) = r.entries.iter().find(|e| e.meta.id == id && !e.meta.guest) else {
        return failure(StatusCode::NOT_FOUND, "removed");
    };
    let data = &entry.content;
    let mut status = StatusCode::OK;
    let mut range = None;
    let mut body = data.clone();
    if let Some(spec) = headers.get("range") {
        let bounds = spec
            .to_str()
            .ok()
            .and_then(|x| x.strip_prefix("bytes="))
            .and_then(|s| s.split_once('-'))
            .and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)));
        let Some((a, b)) = bounds.filter(|(a, b)| a <= b && *b < data.len()) else {
            return failure(StatusCode::RANGE_NOT_SATISFIABLE, "invalid");
        };
        body = data.slice(a..=b);
        status = StatusCode::PARTIAL_CONTENT;
        range = Some(format!("bytes {a}-{b}/{}", data.len()));
    }
    let mut result = (
        status,
        [
            ("content-type", "application/octet-stream"),
            ("content-disposition", "attachment"),
            ("accept-ranges", "bytes"),
        ],
        body,
    )
        .into_response();
    if let Some(range) = range {
        result
            .headers_mut()
            .insert("content-range", range.parse().unwrap());
    }
    result
}
fn router(s: Session) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../ui/index.html")) }),
        )
        .route(
            "/style.css",
            get(|| async {
                (
                    [("content-type", "text/css; charset=utf-8")],
                    include_str!("../ui/style.css"),
                )
            }),
        )
        .route(
            "/messages.js",
            get(|| async {
                (
                    [("content-type", "text/javascript; charset=utf-8")],
                    include_str!("../ui/messages.js"),
                )
            }),
        )
        .route(
            "/digest.js",
            get(|| async {
                (
                    [("content-type", "text/javascript; charset=utf-8")],
                    include_str!("../ui/digest.js"),
                )
            }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [("content-type", "text/javascript; charset=utf-8")],
                    include_str!("../ui/app.js"),
                )
            }),
        )
        .route("/join", post(join).layer(DefaultBodyLimit::max(512)))
        .route(
            "/upload",
            post(upload).layer(DefaultBodyLimit::max(parts::BLOCK)),
        )
        .route(
            "/resume",
            post(parts::resume).layer(DefaultBodyLimit::max(2048)),
        )
        .route(
            "/chunk",
            post(parts::chunk).layer(DefaultBodyLimit::max(parts::BLOCK)),
        )
        .route("/discard", post(parts::discard))
        .route("/data/{id}", get(download))
        .route(
            "/items",
            get(|State(s): State<Session>, headers: HeaderMap| async move {
                match s.lock().and_then(|r| {
                    if authenticated(&r, &headers) {
                        Ok(r.snapshot())
                    } else if waiting(&r, &headers) {
                        let mut v = r.snapshot();
                        v.items.clear();
                        Ok(v)
                    } else {
                        Err("disconnected")
                    }
                }) {
                    Ok(v) => Json(v).into_response(),
                    Err(k) => fail(k),
                }
            }),
        )
        .route(
            "/leave",
            post(|State(s): State<Session>, headers: HeaderMap| async move {
                if let Ok(mut r) = s.lock() {
                    if !authenticated(&r, &headers) && !waiting(&r, &headers) {
                        return StatusCode::UNAUTHORIZED;
                    }
                    r.open = false;
                }
                s.end();
                StatusCode::NO_CONTENT
            }),
        )
        .layer(middleware::from_fn_with_state(s.clone(), guard))
        .with_state(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::net::TcpStream;
    async fn local() -> (Session, Welcome) {
        Session::begin(Ipv4Addr::LOCALHOST).await.unwrap()
    }
    fn request(
        w: &Welcome,
        method: &str,
        path: &str,
        token: &str,
        headers: &str,
        body: &[u8],
    ) -> (u16, Vec<u8>) {
        let host = w.url.strip_prefix("https://").unwrap();
        use tokio_rustls::rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
        let mut roots = RootCertStore::empty();
        roots.add(w.certificate.clone().into()).unwrap();
        let config = ClientConfig::builder_with_provider(
            tokio_rustls::rustls::crypto::ring::default_provider().into(),
        )
        .with_protocol_versions(&[&tokio_rustls::rustls::version::TLS13])
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
        let conn = ClientConnection::new(config.into(), "127.0.0.1".try_into().unwrap()).unwrap();
        let c = TcpStream::connect(host).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut c = StreamOwned::new(conn, c);
        // A rejected request can be answered before the server reads the body.
        let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Type: application/json\r\nAuthorization: Bearer {token}\r\n{headers}Content-Length: {}\r\n\r\n",body.len()).into_bytes();
        req.extend_from_slice(body);
        c.write_all(&req).unwrap();
        read_response(c).unwrap()
    }

    // All endpoints exercised here send fixed-length responses. Do not wait
    // for TCP shutdown once the entire HTTP message has arrived.
    fn read_response(stream: impl Read) -> std::io::Result<(u16, Vec<u8>)> {
        use std::io::{BufRead, BufReader, Error, ErrorKind};
        let invalid = || Error::from(ErrorKind::InvalidData);
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let code = line
            .strip_prefix("HTTP/1.1 ")
            .and_then(|s| s.split_whitespace().next())
            .and_then(|s| s.parse().ok())
            .ok_or_else(invalid)?;
        let mut size = None;
        loop {
            line.clear();
            reader.read_line(&mut line)?;
            if line == "\r\n" {
                break;
            }
            let (name, value) = line.split_once(':').ok_or_else(invalid)?;
            if name.eq_ignore_ascii_case("content-length") {
                if size.is_some() {
                    return Err(invalid());
                }
                size = Some(value.trim().parse::<usize>().map_err(|_| invalid())?);
            }
        }
        if code == 204 {
            return Ok((code, Vec::new()));
        }
        let mut body = vec![0; size.filter(|n| *n <= MAX_FILE).ok_or_else(invalid)?];
        reader.read_exact(&mut body)?;
        Ok((code, body))
    }

    #[test]
    fn response_requires_complete_headers_and_body() {
        let sample = b"HTTP/1.1 403 Forbidden\r\nContent-Length: 2\r\n\r\n{}";
        for n in 0..sample.len() {
            assert!(read_response(&sample[..n]).is_err(), "prefix {n}");
        }
        assert_eq!(read_response(&sample[..]).unwrap(), (403, b"{}".to_vec()));
        assert!(read_response(&b"HTTP/1.1 403 Forbidden\r\n\r\n{}"[..]).is_err());
    }
    fn pair(s: &Session, w: &Welcome) -> String {
        let (code, v) = request(
            w,
            "POST",
            "/join",
            "",
            "",
            json!({"pin":w.pin}).to_string().as_bytes(),
        );
        assert_eq!(code, 200);
        let check = s.view().unwrap().pending.unwrap();
        s.approve(&check).unwrap();
        serde_json::from_slice::<Value>(&v).unwrap()["token"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    #[test]
    fn filenames() {
        for v in [
            "",
            ".env",
            "..",
            "../abc",
            "tmp\\test",
            "NUL.txt",
            "c:test",
            "COM1.log",
            "a\u{202e}txt",
            "file.",
        ] {
            assert!(!filename_ok(v), "{v}")
        }
        assert!(filename_ok("测试文件 1.txt"));
    }
    #[test]
    fn known_hash() {
        assert_eq!(
            digest(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn auth() {
        let (s, w) = local().await;
        assert_eq!(request(&w, "GET", "/items", "", "", b"").0, 401);
        assert_eq!(
            request(&w, "POST", "/join", "", "Origin: http://invalid\r\n", b"{}").0,
            403
        );
        let t = pair(&s, &w);
        assert_eq!(request(&w, "GET", "/items", &t, "", b"").0, 200);
        assert_eq!(request(&w, "GET", "/items", "bad", "", b"").0, 401);
        assert_eq!(
            request(
                &w,
                "POST",
                "/join",
                "",
                "",
                json!({"pin":w.pin}).to_string().as_bytes()
            )
            .0,
            400
        );
        s.end();
        assert!(s.view().is_err());
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(TcpStream::connect(w.url.strip_prefix("https://").unwrap()).is_err());
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn lockout() {
        let (s, w) = local().await;
        for _ in 0..5 {
            assert_eq!(
                request(&w, "POST", "/join", "", "", br#"{"pin":"bad"}"#).0,
                400
            );
        }
        assert!(!s.room.lock().unwrap().valid());
        s.end();
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn rejoin_chunks() {
        let (s, w) = local().await;
        let a = pair(&s, &w);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fixture.bin");
        let data = (0..=255u8).cycle().take(2100000).collect::<Vec<_>>();
        std::fs::write(&path, &data).unwrap();
        let m = s.send_file(&path).unwrap();
        s.send_text("temporary".into()).unwrap();
        let url = format!("/data/{}", m.id);
        let (st, mut bytes) = request(&w, "GET", &url, &a, "Range: bytes=0-1048575\r\n", b"");
        assert_eq!(st, 206);
        let next = s.renew().unwrap();
        assert_eq!(request(&w, "GET", &url, &a, "", b"").0, 401);
        let b = pair(&s, &next);
        assert_ne!(a, b);
        assert_eq!(request(&w, "GET", &url, &a, "", b"").0, 401);
        assert_eq!(
            request(&w, "GET", &url, &b, "Range: bytes=1-999999999\r\n", b"").0,
            416
        );
        let (st, rest) = request(&w, "GET", &url, &b, "Range: bytes=1048576-2099999\r\n", b"");
        assert_eq!(st, 206);
        bytes.extend(rest);
        assert_eq!(digest(&bytes), m.digest);
        assert_eq!(s.view().unwrap().items.len(), 1);
        s.end()
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn file_roundtrip() {
        let (s, w) = local().await;
        let t = pair(&s, &w);
        let bytes = (0u8..=255).cycle().take(1048576).collect::<Vec<_>>();
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("sample.bin");
        std::fs::write(&src, &bytes).unwrap();
        let m = s.send_file(&src).unwrap();
        let (status, received) = request(&w, "GET", &format!("/data/{}", m.id), &t, "", b"");
        assert_eq!(status, 200);
        assert_eq!(digest(&received), m.digest);
        let h = format!(
            "X-Kind: file\r\nX-Name: %E6%B5%8B%E8%AF%95.bin\r\nX-Digest: {}\r\n",
            m.digest
        );
        let (status, _) = request(&w, "POST", "/upload", &t, &h, &bytes);
        assert_eq!(status, 200);
        let v = s.view().unwrap();
        let x = &v.items[0];
        assert_eq!(x.name, "测试.bin");
        assert!(x.guest);
        assert_eq!(s.save(x.id, &src), Err("exists"));
        let dst = dir.path().join(&x.name);
        s.save(x.id, &dst).unwrap();
        assert_eq!(std::fs::read(dst).unwrap(), bytes);
        s.remove(m.id).unwrap();
        assert_eq!(
            request(&w, "GET", &format!("/data/{}", m.id), &t, "", b"").0,
            404
        );
        s.end();
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn text_and_limits() {
        let (s, w) = local().await;
        assert_eq!(s.send_text("before".into()).unwrap_err(), "disconnected");
        let t = pair(&s, &w);
        let text = "中英文 Hello 🌏";
        let m = s.send_text(text.into()).unwrap();
        let (_, bytes) = request(&w, "GET", &format!("/data/{}", m.id), &t, "", b"");
        assert_eq!(bytes, text.as_bytes());
        let h = format!("X-Kind: text\r\nX-Digest: {}\r\n", m.digest);
        assert_eq!(request(&w, "POST", "/upload", &t, &h, b"corrupt").0, 400);
        assert_eq!(request(&w, "POST", "/upload", &t, &h, &bytes).0, 200);
        assert_eq!(s.read(2).unwrap().1.as_ref(), bytes.as_slice());
        assert_eq!(s.send_text("a".repeat(MAX_TEXT + 1)).unwrap_err(), "size");
        for _ in 2..40 {
            s.send_text("a".into()).unwrap();
        }
        assert_eq!(s.send_text("limit".into()).unwrap_err(), "full");
        s.end();
    }
    #[tokio::test]
    async fn expiry() {
        let (s, _) = local().await;
        s.room.lock().unwrap().started = Instant::now() - PAIR_TIME;
        assert!(s.view().is_err());
        s.end();
    }
    #[tokio::test]
    async fn no_wildcard() {
        assert!(Session::begin(Ipv4Addr::UNSPECIFIED).await.is_err());
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn approval_and_transport() {
        let (s, w) = local().await;
        assert!(w.url.starts_with("https://"));
        assert_eq!(w.fingerprint, digest(&w.certificate));
        let mut clear = TcpStream::connect(w.url.strip_prefix("https://").unwrap()).unwrap();
        clear
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        clear.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        let mut header = [0; 4];
        assert!(clear.read_exact(&mut header).is_err() || &header != b"HTTP");
        let t = pair(&s, &w);
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("private.txt");
        std::fs::write(&f, b"private").unwrap();
        s.send_file(&f).unwrap();
        let next = s.renew().unwrap();
        assert_eq!(request(&next, "GET", "/items", &t, "", b"").0, 401);
        let (_, v) = request(
            &next,
            "POST",
            "/join",
            "",
            "",
            json!({"pin":next.pin}).to_string().as_bytes(),
        );
        let token = serde_json::from_slice::<Value>(&v).unwrap()["token"]
            .as_str()
            .unwrap()
            .to_string();
        let (status, body) = request(&next, "GET", "/items", &token, "", b"");
        assert_eq!(status, 200);
        let snapshot: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(snapshot["items"], json!([]));
        assert_eq!(snapshot["connected"], false);
        assert_eq!(snapshot["pending"], s.view().unwrap().pending.unwrap());
        assert!(s.approve("incorrect").is_err());
        assert_eq!(request(&next, "GET", "/data/1", &token, "", b"").0, 401);
        assert_eq!(request(&next, "POST", "/upload", &token, "", b"x").0, 401);
        assert_eq!(
            request(
                &next,
                "POST",
                "/join",
                "",
                "",
                json!({"pin":next.pin}).to_string().as_bytes()
            )
            .0,
            400
        );
        s.end();
        assert!(s.approve(snapshot["pending"].as_str().unwrap()).is_err());
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn resume_and_commit_once() {
        let (s, w) = local().await;
        let token = pair(&s, &w);
        let id = "0123456789abcdef0123456789abcdef";
        let data = b"abcdefgh";
        let start = |hash: String| {
            let meta = json!({"id":id,"size":8,"digest":hash,"name":"中 文.txt"});
            let (status, v) = request(
                &w,
                "POST",
                "/resume",
                &token,
                "",
                meta.to_string().as_bytes(),
            );
            assert_eq!(status, 200);
            serde_json::from_slice::<Value>(&v).unwrap()["offset"]
                .as_u64()
                .unwrap()
        };
        let push = |offset: usize, bytes: &[u8]| {
            request(
                &w,
                "POST",
                "/chunk",
                &token,
                &format!("X-Transfer: {id}\r\nX-Offset: {offset}\r\n"),
                bytes,
            )
            .0
        };
        assert_eq!(start(digest(b"wrong")), 0);
        assert_eq!(push(0, data), 400);
        assert_eq!(start(digest(data)), 0);
        assert_eq!(push(0, &data[..4]), 200);
        assert_eq!(push(0, &data[..4]), 400);
        assert_eq!(start(digest(data)), 4);
        assert!(s.view().unwrap().items.is_empty());
        assert_eq!(
            request(
                &w,
                "POST",
                "/discard",
                &token,
                &format!("X-Transfer: {id}\r\n"),
                b""
            )
            .0,
            204
        );
        assert_eq!(start(digest(data)), 0);
        assert_eq!(push(0, &data[..4]), 200);
        assert_eq!(start(digest(data)), 4);
        assert_eq!(push(4, &data[4..]), 200);
        assert_eq!(start(digest(data)), 8);
        assert_eq!(s.view().unwrap().items.len(), 1);
        assert_eq!(s.read(1).unwrap().1.as_ref(), data);
        s.renew().unwrap();
        assert_eq!(push(0, data), 401);
        assert!(s.lock().unwrap().incoming.is_none());
        s.end();
    }

    const CHUNK: usize = 1024 * 1024;
    const BIG: usize = 8 * CHUNK + 57;

    fn manifest(id: u8, size: usize, hash: &str) -> Vec<u8> {
        json!({"id":format!("{id:032x}"),"size":size,"digest":hash,"name":"资料.bin"})
            .to_string()
            .into_bytes()
    }
    fn offer(w: &Welcome, t: &str, data: &[u8]) -> Value {
        let (_, b) = request(w, "POST", "/resume", t, "", data);
        serde_json::from_slice(&b).unwrap()
    }
    fn post_chunk(w: &Welcome, t: &str, id: u8, offset: usize, body: &[u8]) -> Value {
        let (_, b) = request(
            w,
            "POST",
            "/chunk",
            t,
            &format!("X-Transfer: {id:032x}\r\nX-Offset: {offset}\r\n"),
            body,
        );
        serde_json::from_slice(&b).unwrap()
    }
    fn stream_to_end(w: &Welcome, t: &str, id: u8, data: &[u8], from: usize) -> Value {
        let mut last = Value::Null;
        for offset in (from..data.len()).step_by(CHUNK) {
            let next = (offset + CHUNK).min(data.len());
            last = post_chunk(w, t, id, offset, &data[offset..next]);
            if next < data.len() {
                assert_eq!(last["offset"], next);
            }
        }
        last
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn confirmed_save_resume_readback_once() {
        let (s, w) = local().await;
        let t = pair(&s, &w);
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("result.bin");
        let data = vec![21u8; BIG];
        let spec = manifest(1, BIG, &digest(&data));
        assert_eq!(offer(&w, &t, &spec)["waiting"], true);
        assert_eq!(post_chunk(&w, &t, 1, 0, b"pending")["error"], "awaitHost");
        let o = s.view().unwrap().offer.unwrap();
        assert!(o.waiting && o.can_buffer && o.offset == 0);
        let (_, b) = request(&w, "GET", "/items", &t, "", b"");
        assert!(serde_json::from_slice::<Value>(&b)
            .unwrap()
            .get("offer")
            .is_none());
        assert_eq!(
            s.receive_to(&o.key, FilePath::new("relative.bin")),
            Err("write")
        );
        s.receive_to(&o.key, &target).unwrap();
        assert!(s.hold_in_memory(&o.key).is_err());
        assert_eq!(post_chunk(&w, &t, 1, 0, &data[..CHUNK])["offset"], CHUNK);
        assert!(!target.exists());
        assert_eq!(offer(&w, &t, &spec)["offset"], CHUNK);
        assert_eq!(post_chunk(&w, &t, 1, 0, b"duplicate")["error"], "invalid");
        assert_eq!(stream_to_end(&w, &t, 1, &data, CHUNK)["offset"], BIG);
        assert_eq!(offer(&w, &t, &spec)["offset"], BIG);
        let view = s.view().unwrap();
        assert_eq!(view.items.len(), 1);
        let entry = &view.items[0];
        assert!(entry.saved && entry.guest && view.offer.is_none());
        assert!(s.read(entry.id).is_err());
        assert!(s.lock().unwrap().entries[0].content.is_empty());
        assert_eq!(digest(&std::fs::read(&target).unwrap()), entry.digest);
        s.remove(entry.id).unwrap();
        s.end();
        assert_eq!(std::fs::read(&target).unwrap(), data);
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn stale_dialog_decline_discard_renew_disconnect() {
        let (s, w) = local().await;
        let t = pair(&s, &w);
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("never.bin");
        let spec = manifest(2, BIG, &"a".repeat(64));
        assert_eq!(offer(&w, &t, &spec)["waiting"], true);
        let old = s.view().unwrap().offer.unwrap().key;
        s.decline_file(&old).unwrap();
        assert_eq!(offer(&w, &t, &spec)["error"], "declinedFile");
        assert!(s.view().unwrap().connected);
        let discard = || {
            request(
                &w,
                "POST",
                "/discard",
                &t,
                &format!("X-Transfer: {:032x}\r\n", 2),
                b"",
            )
            .0
        };
        assert_eq!(discard(), 204);
        for action in 0..3 {
            assert_eq!(offer(&w, &t, &spec)["waiting"], true);
            let new = s.view().unwrap().offer.unwrap().key;
            assert_ne!(new, old);
            assert_eq!(s.receive_to(&old, &target), Err("removed"));
            s.receive_to(&new, &target).unwrap();
            assert_eq!(post_chunk(&w, &t, 2, 0, b"partial")["offset"], 7);
            assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 1);
            match action {
                0 => {
                    s.decline_file(&new).unwrap();
                    assert_eq!(discard(), 204);
                }
                1 => {
                    assert_eq!(discard(), 204);
                }
                _ => {
                    let next = s.renew().unwrap();
                    assert!(s.decline_file(&new).is_err());
                    let other = pair(&s, &next);
                    assert_eq!(offer(&next, &other, &spec)["waiting"], true);
                    let key = s.view().unwrap().offer.unwrap().key;
                    s.receive_to(&key, &target).unwrap();
                    s.end();
                }
            }
            assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
        }
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn disk_digest_mismatch_and_late_conflict() {
        let (s, w) = local().await;
        let t = pair(&s, &w);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("result.bin");
        let data = vec![15; BIG];
        for id in 1..=2 {
            let hash = if id == 1 {
                digest(b"wrong")
            } else {
                digest(&data)
            };
            let spec = manifest(id, BIG, &hash);
            assert_eq!(offer(&w, &t, &spec)["waiting"], true);
            let key = s.view().unwrap().offer.unwrap().key;
            s.receive_to(&key, &path).unwrap();
            if id == 2 {
                std::fs::write(&path, b"keep").unwrap();
            }
            let last = stream_to_end(&w, &t, id, &data, 0);
            assert_eq!(last["error"], if id == 1 { "hash" } else { "exists" });
            assert_eq!(
                std::fs::read_dir(dir.path()).unwrap().count(),
                usize::from(id == 2)
            );
            assert!(s.view().unwrap().items.is_empty());
        }
        assert_eq!(std::fs::read(&path).unwrap(), b"keep");
        s.end();
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn approved_memory_transfer_can_be_saved_once_without_overwrite() {
        let (s, w) = local().await;
        let t = pair(&s, &w);
        let data = vec![0x61; BIG];
        let spec = manifest(5, BIG, &digest(&data));
        assert_eq!(offer(&w, &t, &spec)["waiting"], true);
        let key = s.view().unwrap().offer.unwrap().key;
        s.hold_in_memory(&key).unwrap();
        assert!(s.view().unwrap().offer.unwrap().buffering);
        assert_eq!(offer(&w, &t, &spec)["offset"], 0);
        assert_eq!(stream_to_end(&w, &t, 5, &data, 0)["offset"], BIG);
        let view = s.view().unwrap();
        assert!(view.offer.is_none());
        assert_eq!(view.items.len(), 1);
        let item = &view.items[0];
        assert!(item.guest && !item.saved);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("received.bin");
        assert_eq!(
            s.save(item.id, &dir.path().join("absent/fail.bin")),
            Err("write")
        );
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        assert_eq!(s.read(item.id).unwrap().1.as_ref(), data);
        s.save(item.id, &path).unwrap();
        assert!(s.save(item.id, &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), data);
        assert_eq!(offer(&w, &t, &spec)["offset"], BIG);
        assert_eq!(s.view().unwrap().items.len(), 1);
        s.end();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn buffer_budget_and_threshold() {
        let (s, w) = local().await;
        let t = pair(&s, &w);
        let boundary = manifest(1, 8 * CHUNK, &"0".repeat(64));
        assert_eq!(offer(&w, &t, &boundary)["offset"], 0);
        assert!(s.view().unwrap().offer.unwrap().buffering);
        assert_eq!(
            request(
                &w,
                "POST",
                "/discard",
                &t,
                &format!("X-Transfer: {:032x}\r\n", 1),
                b""
            )
            .0,
            204
        );
        let data = vec![7; BIG];
        let spec = manifest(2, BIG, &digest(&data));
        assert_eq!(offer(&w, &t, &spec)["waiting"], true);
        let key = s.view().unwrap().offer.unwrap().key;
        s.hold_in_memory(&key).unwrap();
        assert_eq!(stream_to_end(&w, &t, 2, &data, 0)["offset"], BIG);
        let id = s.view().unwrap().items[0].id;
        assert_eq!(s.read(id).unwrap().1.as_ref(), data);
        let next = manifest(3, MAX_FILE, &"0".repeat(64));
        assert_eq!(offer(&w, &t, &next)["waiting"], true);
        let o = s.view().unwrap().offer.unwrap();
        assert!(!o.can_buffer);
        assert_eq!(s.hold_in_memory(&o.key), Err("bufferFull"));
        s.remove(id).unwrap();
        assert!(s.view().unwrap().offer.unwrap().can_buffer);
        s.decline_file(&o.key).unwrap();
        s.end();
    }
    #[test]
    fn disk_error_categories() {
        use std::io::ErrorKind::*;
        for (kind, code) in [
            (AlreadyExists, "exists"),
            (StorageFull, "diskFull"),
            (QuotaExceeded, "diskFull"),
            (PermissionDenied, "writeDenied"),
            (ReadOnlyFilesystem, "writeDenied"),
            (NotFound, "write"),
        ] {
            assert_eq!(save_error(kind.into()), code);
        }
        #[cfg(target_os = "linux")]
        let raw = [
            (28, "diskFull"),
            (122, "diskFull"),
            (13, "writeDenied"),
            (30, "writeDenied"),
        ];
        #[cfg(windows)]
        let raw = [
            (39, "diskFull"),
            (112, "diskFull"),
            (1295, "diskFull"),
            (5, "writeDenied"),
            (19, "writeDenied"),
        ];
        #[cfg(any(target_os = "linux", windows))]
        for (n, code) in raw {
            assert_eq!(save_error(std::io::Error::from_raw_os_error(n)), code);
        }
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn disk_failures_drop_partial_release_budget_and_require_new_consent() {
        let (s, w) = local().await;
        let t = pair(&s, &w);
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("safe.bin");
        let data = vec![42; BIG];
        let spec = manifest(23, BIG, &digest(&data));
        for (fault, code) in [
            (parts::Fault::PartialWrite, "diskFull"),
            (parts::Fault::Sync, "diskFull"),
            (parts::Fault::Publish, "writeDenied"),
        ] {
            assert_eq!(offer(&w, &t, &spec)["waiting"], true);
            let key = s.view().unwrap().offer.unwrap().key;
            assert_eq!(
                s.receive_to(&key, &dir.path().join("absent/none")),
                Err("write")
            );
            assert!(s.view().unwrap().offer.unwrap().waiting);
            s.receive_to(&key, &target).unwrap();
            assert_eq!(post_chunk(&w, &t, 23, 0, &data[..CHUNK])["offset"], CHUNK);
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
            s.lock().unwrap().incoming.as_mut().unwrap().inject(fault);
            let mut reply = Value::Null;
            for pos in (CHUNK..BIG).step_by(CHUNK) {
                reply = post_chunk(&w, &t, 23, pos, &data[pos..(pos + CHUNK).min(BIG)]);
                if reply.get("error").is_some() {
                    break;
                }
            }
            assert_eq!(reply, json!({"error":code}));
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
            let host = s.view().unwrap();
            assert!(host.connected && host.offer.is_none() && host.items.is_empty());
            assert_eq!(host.receive_error, Some(code));
            assert!(s.lock().unwrap().has_room(MAX_TOTAL));
            let (_, body) = request(&w, "GET", "/items", &t, "", b"");
            assert!(serde_json::from_slice::<Value>(&body)
                .unwrap()
                .get("receive_error")
                .is_none());
            assert_eq!(offer(&w, &t, &spec)["waiting"], true);
            let fresh = s.view().unwrap();
            assert!(fresh.receive_error.is_none());
            assert_eq!(fresh.offer.unwrap().offset, 0);
            assert_eq!(s.receive_to(&key, &target), Err("removed"));
            assert_eq!(post_chunk(&w, &t, 23, 0, b"x")["error"], "awaitHost");
        }
        let key = s.view().unwrap().offer.unwrap().key;
        s.receive_to(&key, &target).unwrap();
        assert_eq!(stream_to_end(&w, &t, 23, &data, 0)["offset"], BIG);
        assert_eq!(std::fs::read(&target).unwrap(), data);
        assert_eq!(s.view().unwrap().items.len(), 1);
        s.end();
    }
}
