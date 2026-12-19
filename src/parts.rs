use super::*;
use std::{io::Seek, path::PathBuf};
use tempfile::NamedTempFile;

pub(super) const BLOCK: usize = 1024 * 1024;
const ASK_OVER: usize = 8 * BLOCK;
#[derive(Deserialize, PartialEq, Clone)]
pub(super) struct Spec {
    id: String,
    name: String,
    digest: String,
    size: usize,
}
#[derive(Serialize, Debug)]
pub struct Offer {
    pub key: String,
    pub name: String,
    pub size: usize,
    pub offset: usize,
    pub waiting: bool,
    pub buffering: bool,
    pub can_buffer: bool,
}
pub(super) struct Pending {
    spec: Spec,
    // A fresh local identity protects delayed dialog answers, even for a
    // replay of the same client-supplied transfer ID after a cancellation.
    key: String,
    at: usize,
    sink: Sink,
}
enum Sink {
    Ask,
    Memory(Vec<u8>),
    Disk(Box<Staged>),
    Writing,
    Rejected,
}
#[cfg(test)]
pub(super) enum Fault {
    PartialWrite,
    Sync,
    Publish,
}
struct Staged {
    #[cfg(test)]
    fault: Option<Fault>,
    file: NamedTempFile,
    target: PathBuf,
    hash: Sha256,
}
impl Staged {
    fn create(path: &FilePath) -> Result<Self> {
        if !path.is_absolute() || path.file_name().is_none() {
            return Err("write");
        }
        if path.try_exists().map_err(save_error)? {
            return Err("exists");
        }
        let file = NamedTempFile::new_in(path.parent().ok_or("write")?).map_err(save_error)?;
        Ok(Self {
            file,
            target: path.to_owned(),
            hash: Sha256::new(),
            #[cfg(test)]
            fault: None,
        })
    }
    fn push(&mut self, body: &[u8]) -> Result<()> {
        #[cfg(test)]
        if matches!(self.fault, Some(Fault::PartialWrite)) {
            self.file
                .write_all(&body[..body.len() / 2])
                .map_err(save_error)?;
            return Err(save_error(std::io::ErrorKind::StorageFull.into()));
        }
        self.file.write_all(body).map_err(save_error)?;
        self.hash.update(body);
        Ok(())
    }
    fn check(&mut self, spec: &Spec) -> Result<()> {
        if hex(&self.hash.clone().finalize()) != spec.digest {
            return Err("hash");
        }
        #[cfg(test)]
        if matches!(self.fault, Some(Fault::Sync)) {
            return Err(save_error(std::io::ErrorKind::QuotaExceeded.into()));
        }
        self.file.as_file().sync_all().map_err(save_error)?;
        self.file.rewind().map_err(|_| "read")?;
        let mut buf = vec![0u8; 128 * 1024];
        let mut hash = Sha256::new();
        let mut total = 0;
        loop {
            let n = self.file.read(&mut buf).map_err(|_| "read")?;
            if n == 0 {
                break;
            }
            total += n;
            if total > spec.size {
                return Err("hash");
            }
            hash.update(&buf[..n]);
        }
        if total != spec.size || hex(&hash.finalize()) != spec.digest {
            return Err("hash");
        }
        Ok(())
    }
    fn publish(self) -> Result<()> {
        #[cfg(test)]
        if matches!(self.fault, Some(Fault::Publish)) {
            return Err(save_error(std::io::ErrorKind::PermissionDenied.into()));
        }
        self.file
            .persist_noclobber(self.target)
            .map_err(|e| save_error(e.error))?;
        Ok(())
    }
}
impl Pending {
    #[cfg(test)]
    pub(super) fn inject(&mut self, fault: Fault) {
        let Sink::Disk(file) = &mut self.sink else {
            panic!("expected disk sink")
        };
        file.fault = Some(fault);
    }
    pub(super) fn reserve(&self) -> usize {
        if matches!(self.sink, Sink::Rejected) {
            0
        } else {
            self.spec.size
        }
    }
    fn accepts(&self, key: &str) -> bool {
        self.key == key && matches!(self.sink, Sink::Ask)
    }
}
impl Room {
    pub(super) fn offer(&self) -> Option<Offer> {
        let p = self.incoming.as_ref()?;
        if matches!(p.sink, Sink::Rejected) {
            return None;
        }
        Some(Offer {
            key: p.key.clone(),
            name: p.spec.name.clone(),
            size: p.spec.size,
            offset: p.at,
            waiting: matches!(p.sink, Sink::Ask),
            buffering: matches!(p.sink, Sink::Memory(_)),
            can_buffer: self.can_buffer(p.spec.size),
        })
    }
    pub(super) fn can_buffer(&self, n: usize) -> bool {
        self.entries
            .iter()
            .filter(|e| e.meta.guest && e.meta.file)
            .map(|e| e.content.len())
            .sum::<usize>()
            + n
            <= MAX_FILE
    }
    pub(super) fn has_room(&self, extra: usize) -> bool {
        let held = self.incoming.as_ref().map_or(0, Pending::reserve);
        self.entries.len() + usize::from(held != 0) < 40
            && self.entries.iter().map(|e| e.meta.size).sum::<usize>() + held + extra <= MAX_TOTAL
    }
}
impl Session {
    pub fn offer_name(&self, key: &str) -> Result<String> {
        let r = self.lock()?;
        let p = r
            .incoming
            .as_ref()
            .filter(|p| p.accepts(key))
            .ok_or("removed")?;
        Ok(p.spec.name.clone())
    }
    pub fn receive_to(&self, key: &str, path: &FilePath) -> Result<()> {
        self.offer_name(key)?;
        let file = Staged::create(path)?;
        let mut r = self.lock()?;
        let p = r
            .incoming
            .as_mut()
            .filter(|p| p.accepts(key))
            .ok_or("removed")?;
        p.sink = Sink::Disk(Box::new(file));
        Ok(())
    }
    pub fn hold_in_memory(&self, key: &str) -> Result<()> {
        let mut r = self.lock()?;
        let size = r
            .incoming
            .as_ref()
            .filter(|p| p.accepts(key))
            .ok_or("removed")?
            .spec
            .size;
        if !r.can_buffer(size) {
            return Err("bufferFull");
        }
        r.incoming.as_mut().unwrap().sink = Sink::Memory(Vec::with_capacity(size));
        Ok(())
    }
    pub fn decline_file(&self, key: &str) -> Result<()> {
        let mut r = self.lock()?;
        let p = r
            .incoming
            .as_mut()
            .filter(|p| p.key == key)
            .ok_or("removed")?;
        p.sink = Sink::Rejected;
        Ok(())
    }
}
pub(super) async fn resume(
    State(s): State<Session>,
    headers: HeaderMap,
    Json(spec): Json<Spec>,
) -> Response {
    if !filename_ok(&spec.name) {
        return fail("filename");
    }
    if spec.size == 0 || spec.size > MAX_FILE {
        return fail("size");
    }
    if spec.id.len() != 32
        || spec.digest.len() != 64
        || !spec
            .id
            .bytes()
            .chain(spec.digest.bytes())
            .all(|x| x.is_ascii_hexdigit())
    {
        return fail("invalid");
    }
    let Ok(mut r) = s.lock() else {
        return fail("disconnected");
    };
    if !authenticated(&r, &headers) {
        return fail("disconnected");
    }
    if r.completed.as_ref() == Some(&spec) {
        return Json(json!({"offset":spec.size})).into_response();
    }
    if let Some(p) = &r.incoming {
        if p.spec == spec {
            return match p.sink {
                Sink::Rejected => fail("declinedFile"),
                Sink::Ask => Json(json!({"waiting":true})).into_response(),
                Sink::Writing => fail("busy"),
                _ => Json(json!({"offset":p.at})).into_response(),
            };
        }
        if !matches!(p.sink, Sink::Rejected) {
            return fail("busy");
        }
    }
    if !r.has_room(spec.size) {
        return fail("full");
    }
    let ask = spec.size > ASK_OVER || !r.can_buffer(spec.size);
    let sink = if ask {
        Sink::Ask
    } else {
        Sink::Memory(Vec::with_capacity(spec.size))
    };
    r.receive_error = None;
    r.incoming = Some(Pending {
        spec,
        key: format!("{:032x}", rand::random::<u128>()),
        at: 0,
        sink,
    });
    if ask {
        Json(json!({"waiting":true})).into_response()
    } else {
        Json(json!({"offset":0})).into_response()
    }
}
fn advance(mut sink: Sink, body: &[u8], spec: &Spec, last: bool) -> Result<Sink> {
    match &mut sink {
        Sink::Memory(bytes) => {
            bytes.extend_from_slice(body);
            if last && digest(bytes) != spec.digest {
                return Err("hash");
            }
        }
        Sink::Disk(file) => {
            file.push(body)?;
            if last {
                file.check(spec)?;
            }
        }
        _ => return Err("invalid"),
    }
    Ok(sink)
}
fn process(s: &Session, headers: &HeaderMap, body: Bytes) -> Result<usize> {
    let id = header(headers, "x-transfer");
    let offset = header(headers, "x-offset")
        .parse::<usize>()
        .map_err(|_| "invalid")?;
    let (key, spec, sink) = {
        let mut r = s.lock()?;
        if !authenticated(&r, headers) {
            return Err("disconnected");
        }
        let p = r.incoming.as_mut().ok_or("invalid")?;
        if p.spec.id != id
            || p.at != offset
            || body.is_empty()
            || body.len() > BLOCK
            || body.len() > p.spec.size - p.at
        {
            return Err("invalid");
        }
        match p.sink {
            Sink::Rejected => return Err("declinedFile"),
            Sink::Ask => return Err("awaitHost"),
            Sink::Writing => return Err("busy"),
            _ => {}
        }
        (
            p.key.clone(),
            p.spec.clone(),
            std::mem::replace(&mut p.sink, Sink::Writing),
        )
    };
    // Never hold the room lock while writing, syncing or reading back a file.
    let at = offset + body.len();
    let result = advance(sink, &body, &spec, at == spec.size);
    let mut r = s.lock()?;
    if !authenticated(&r, headers) {
        return Err("disconnected");
    }
    let p = r
        .incoming
        .as_mut()
        .filter(|p| p.key == key)
        .ok_or("removed")?;
    if !matches!(p.sink, Sink::Writing) {
        return Err("declinedFile");
    }
    let sink = match result {
        Ok(s) => s,
        Err(e) => {
            r.incoming = None;
            r.receive_error = Some(e);
            return Err(e);
        }
    };
    if at < spec.size {
        p.sink = sink;
        p.at = at;
        return Ok(at);
    }
    // The reservation covers the item count and bytes through final publication.
    r.incoming = None;
    if !r.has_room(spec.size) {
        return Err("full");
    }
    let (content, saved) = match sink {
        Sink::Disk(file) => {
            file.publish().inspect_err(|e| r.receive_error = Some(*e))?;
            (Bytes::new(), true)
        }
        Sink::Memory(bytes) => (bytes.into(), false),
        _ => return Err("invalid"),
    };
    r.seq += 1;
    let meta = Item {
        id: r.seq,
        name: spec.name.clone(),
        size: spec.size,
        digest: spec.digest.clone(),
        file: true,
        guest: true,
        saved,
    };
    r.entries.push(Entry { meta, content });
    r.completed = Some(spec);
    Ok(at)
}
pub(super) async fn chunk(State(s): State<Session>, headers: HeaderMap, body: Bytes) -> Response {
    match tokio::task::spawn_blocking(move || process(&s, &headers, body)).await {
        Ok(Ok(at)) => Json(json!({"offset":at})).into_response(),
        Ok(Err(e)) => fail(e),
        Err(_) => fail("failed"),
    }
}
pub(super) async fn discard(State(s): State<Session>, headers: HeaderMap) -> Response {
    let Ok(mut r) = s.lock() else {
        return fail("disconnected");
    };
    if !authenticated(&r, &headers) {
        return fail("disconnected");
    }
    if r.incoming
        .as_ref()
        .is_some_and(|p| p.spec.id == header(&headers, "x-transfer"))
    {
        r.incoming = None;
    }
    StatusCode::NO_CONTENT.into_response()
}
