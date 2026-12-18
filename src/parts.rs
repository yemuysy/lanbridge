use super::*;

#[derive(Deserialize, PartialEq, Clone)]
pub(super) struct Spec {
    id: String,
    name: String,
    digest: String,
    size: usize,
}
pub(super) struct Pending {
    spec: Spec,
    bytes: Vec<u8>,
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
    if r.entries.len() >= 40
        || r.entries.iter().map(|e| e.meta.size).sum::<usize>() + spec.size > MAX_TOTAL
    {
        return fail("full");
    }
    if let Some(p) = &r.incoming {
        if p.spec == spec {
            return Json(json!({"offset":p.bytes.len()})).into_response();
        }
    }
    r.incoming = Some(Pending {
        spec,
        bytes: Vec::new(),
    });
    Json(json!({"offset":0})).into_response()
}
pub(super) async fn chunk(State(s): State<Session>, headers: HeaderMap, body: Bytes) -> Response {
    let id = header(&headers, "x-transfer");
    let offset = header(&headers, "x-offset").parse::<usize>().ok();
    let pending = {
        let Ok(mut r) = s.lock() else {
            return fail("disconnected");
        };
        if !authenticated(&r, &headers) {
            return fail("disconnected");
        }
        let Some(p) = r.incoming.as_mut() else {
            return fail("invalid");
        };
        if p.spec.id != id
            || offset != Some(p.bytes.len())
            || body.is_empty()
            || p.bytes.len() + body.len() > p.spec.size
        {
            return fail("invalid");
        }
        p.bytes.extend_from_slice(&body);
        if p.bytes.len() < p.spec.size {
            return Json(json!({"offset":p.bytes.len()})).into_response();
        }
        r.incoming.take().unwrap()
    };
    let Ok((pending, hash)) = tokio::task::spawn_blocking(move || {
        let hash = digest(&pending.bytes);
        (pending, hash)
    })
    .await
    else {
        return fail("failed");
    };
    let spec = pending.spec;
    if hash != spec.digest {
        return fail("hash");
    }
    let Ok(mut r) = s.lock() else {
        return fail("disconnected");
    };
    if !authenticated(&r, &headers) {
        return fail("disconnected");
    }
    match r.add(true, spec.name.clone(), pending.bytes.into(), true, hash) {
        Ok(meta) => {
            r.completed = Some(spec);
            Json(json!({"offset":meta.size})).into_response()
        }
        Err(k) => fail(k),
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
