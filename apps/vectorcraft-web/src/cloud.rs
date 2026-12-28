//! Cloud files in the browser: requests go out with `fetch`, the files used are remembered in
//! `localStorage`, and a share link in the address (`#cloud=<id>.<token>`) opens its file at start.
//!
//! People sign in to the server the page came from, and new files go there, unless the page names
//! another: `<meta name="bezio-server" content="https://host:port">` ([`configured_server`]). The
//! address can name one (`?server=`) only between ports of this same machine, for development.

use std::sync::Arc;

use vectorcraft_cloud::account::{Session, session_key};
use vectorcraft_cloud::{CloudRef, META_HEADER, ShareLink, configured_server, valid_server};
use vectorcraft_ui_egui::cloud::{CloudService, HttpReply, HttpRequest, MAX_REMEMBERED, Replies};
use wasm_bindgen::JsCast as _;
use wasm_bindgen_futures::JsFuture;

/// Where the remembered files are kept in the browser.
const FILES_KEY: &str = "vectorcraft-cloud/files";
/// The page's `<meta>` that names the cloud server.
const SERVER_META: &str = "bezio-server";

/// The cloud service for an app running in `ctx`.
pub fn service(ctx: egui::Context) -> CloudService {
    let replies: Replies = Arc::default();
    let out = replies.clone();
    let server = server();
    let key = session_key(&server);
    CloudService {
        send: Box::new(move |req: HttpRequest| {
            let (out, ctx) = (out.clone(), ctx.clone());
            wasm_bindgen_futures::spawn_local(async move {
                let tag = req.tag;
                let reply = fetch(req).await.unwrap_or_else(|error| HttpReply { tag, status: 0, error, ..Default::default() });
                out.lock().unwrap_or_else(|e| e.into_inner()).push(reply);
                ctx.request_repaint();
            });
        }),
        replies,
        persist: Box::new(|files: &[CloudRef]| {
            let stored =
                serde_json::to_string(files).map_err(|e| e.to_string()).and_then(|json| local_storage()?.set_item(FILES_KEY, &json).map_err(js));
            if let Err(e) = stored {
                log::warn!("cloud files not remembered: {e}");
            }
        }),
        remembered: remembered(),
        app_url: app_url(),
        startup_link: location().and_then(|l| l.hash().ok()).and_then(|h| ShareLink::parse(&h)),
        remembered_session: local_storage().ok().and_then(|s| s.get_item(&key).ok().flatten()).and_then(|j| serde_json::from_str(&j).ok()),
        persist_session: Box::new(move |session: Option<&Session>| {
            let stored = local_storage().and_then(|s| match session.map(serde_json::to_string) {
                Some(Ok(json)) => s.set_item(&key, &json).map_err(js),
                Some(Err(e)) => Err(e.to_string()),
                None => s.remove_item(&key).map_err(js),
            });
            if let Err(e) = stored {
                log::warn!("session not remembered: {e}");
            }
        }),
        server,
    }
}

/// The server people sign in to: the page's own origin (empty), or the one the page names.
fn server() -> String {
    let origin = location().and_then(|l| l.origin().ok()).unwrap_or_default();
    let named = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector(&format!("meta[name='{SERVER_META}']")).ok().flatten())
        .and_then(|m| m.get_attribute("content"));
    let query = query_param("server");
    let server = configured_server(&origin, named.as_deref(), query.as_deref());
    if query.is_some_and(|q| q.trim_end_matches('/') != server) {
        log::warn!("?server= is ignored: only the page itself can name its cloud server");
    }
    server
}

/// Send `req` and wait for the whole answer.
async fn fetch(req: HttpRequest) -> Result<HttpReply, String> {
    let window = web_sys::window().ok_or("no window")?;
    let init = web_sys::RequestInit::new();
    init.set_method(req.method);
    let headers = web_sys::Headers::new().map_err(js)?;
    for (k, v) in &req.headers {
        headers.set(k, v).map_err(js)?;
    }
    init.set_headers(&headers);
    if !req.body.is_empty() {
        init.set_body(&js_sys::Uint8Array::from(req.body.as_slice()));
    }
    let response: web_sys::Response = JsFuture::from(window.fetch_with_str_and_init(&req.url, &init)).await.map_err(js)?.dyn_into().map_err(js)?;
    let meta = response.headers().get(META_HEADER).ok().flatten();
    let buffer = JsFuture::from(response.array_buffer().map_err(js)?).await.map_err(js)?;
    Ok(HttpReply { tag: req.tag, status: response.status(), meta, body: js_sys::Uint8Array::new(&buffer).to_vec(), error: String::new() })
}

/// The files remembered before, or none when there are none or they can't be read.
fn remembered() -> Vec<CloudRef> {
    let text = local_storage().ok().and_then(|s| s.get_item(FILES_KEY).ok().flatten()).unwrap_or_default();
    let mut files: Vec<CloudRef> = serde_json::from_str(&text).unwrap_or_default();
    files.retain(|f| vectorcraft_cloud::valid_secret(&f.id) && (f.server.is_empty() || valid_server(&f.server)));
    files.truncate(MAX_REMEMBERED);
    files
}

/// The page's address without query or fragment: where share links point.
fn app_url() -> String {
    let Some(l) = location() else { return String::new() };
    format!("{}{}", l.origin().unwrap_or_default(), l.pathname().unwrap_or_default())
}

fn query_param(name: &str) -> Option<String> {
    let search = location().and_then(|l| l.search().ok()).unwrap_or_default();
    search
        .trim_start_matches('?')
        .split('&')
        .find_map(|kv| kv.strip_prefix(name)?.strip_prefix('=').and_then(vectorcraft_cloud::decode_header))
        .filter(|v| !v.is_empty())
}

fn location() -> Option<web_sys::Location> {
    web_sys::window().map(|w| w.location())
}

fn local_storage() -> Result<web_sys::Storage, String> {
    web_sys::window().ok_or("no window")?.local_storage().map_err(js)?.ok_or_else(|| "browser storage is turned off".into())
}

fn js(e: wasm_bindgen::JsValue) -> String {
    format!("{e:?}")
}
