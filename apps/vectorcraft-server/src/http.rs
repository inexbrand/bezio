//! Requests to answers: the API (see `vectorcraft_cloud` for the table) and, with a web
//! directory, the web app's files.
//!
//! [`handle`] is pure apart from the store and the web directory, so it is tested without sockets;
//! [`serve`] is the thin layer over tiny_http.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use vectorcraft_cloud::account::{
    AUTH, COMMUNITY, CreateProject, CreateTeam, Invite, ME, MoveFile, PROJECT_HEADER, Publish, SESSION_HEADER, SignIn, SignUp, TEAMS, View,
};
use vectorcraft_cloud::{
    API, ApiError, BASE_VERSION_HEADER, CreateLink, FILE_NAME_HEADER, INFO, META_HEADER, Rename, ServerInfo, decode_header, encode_header,
};

use crate::store::{Store, StoreError, Who};

/// Headers a browser on another origin may send and read (tokens travel in `Authorization`, never
/// in cookies, so any origin may call the API).
const CORS: [(&str, &str); 4] = [
    ("Access-Control-Allow-Origin", "*"),
    ("Access-Control-Allow-Methods", "GET, POST, PUT, PATCH, DELETE, OPTIONS"),
    ("Access-Control-Allow-Headers", "Authorization, Content-Type, X-File-Name, X-Base-Version, X-Session, X-Project"),
    ("Access-Control-Expose-Headers", "X-File-Meta"),
];

/// Longest JSON request body (rename, new link).
const MAX_JSON_BODY: usize = 64 * 1024;

/// What the server serves besides the API.
#[derive(Clone, Debug, Default)]
pub struct Site {
    /// The web app's files.
    pub web: Option<PathBuf>,
    /// The address other people reach the server at, given in `/api/info` for share links.
    pub public_url: Option<String>,
    /// Where the live rooms are, given in `/api/info`.
    pub live_url: Option<String>,
}

/// One request, as [`handle`] reads it.
pub struct Request<'a> {
    pub method: &'a str,
    /// Path and query, as sent (`/api/files/…?x`).
    pub url: &'a str,
    /// `(name, value)` pairs; names compare without case.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request<'_> {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    fn token(&self) -> &str {
        self.header("Authorization").and_then(|v| v.strip_prefix("Bearer ")).map(str::trim).unwrap_or_default()
    }

    fn session(&self) -> &str {
        self.header(SESSION_HEADER).map(str::trim).unwrap_or_default()
    }

    /// The value of `key` in the query string, decoded (`+` is a space).
    fn query(&self, key: &str) -> String {
        let q = self.url.split_once('?').map(|(_, q)| q.split('#').next().unwrap_or_default()).unwrap_or_default();
        q.split('&')
            .filter_map(|kv| kv.split_once('='))
            .find(|(k, _)| *k == key)
            .and_then(|(_, v)| decode_header(&v.replace('+', " ")))
            .unwrap_or_default()
    }
}

/// An answer.
#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Body,
}

#[derive(Debug)]
pub enum Body {
    Bytes(Vec<u8>),
    File(PathBuf),
}

impl Reply {
    fn new(status: u16, content_type: &str, body: Vec<u8>) -> Reply {
        Reply { status, headers: vec![("Content-Type".into(), content_type.into())], body: Body::Bytes(body) }
    }

    fn json(status: u16, value: &impl Serialize) -> Reply {
        match serde_json::to_vec(value) {
            Ok(body) => Reply::new(status, "application/json", body),
            Err(e) => Reply::error(500, &e.to_string()),
        }
    }

    fn error(status: u16, text: &str) -> Reply {
        let body = serde_json::to_vec(&ApiError { error: text.to_string(), version: None }).unwrap_or_default();
        Reply::new(status, "application/json", body)
    }

    fn empty(status: u16) -> Reply {
        Reply { status, headers: Vec::new(), body: Body::Bytes(Vec::new()) }
    }

    fn with(mut self, name: &str, value: &str) -> Reply {
        self.headers.push((name.into(), value.into()));
        self
    }
}

impl From<StoreError> for Reply {
    fn from(e: StoreError) -> Reply {
        match e {
            StoreError::NotFound => Reply::error(404, "no such file, or the link no longer opens it"),
            StoreError::Forbidden(why) => Reply::error(403, why),
            StoreError::Stale { current } => {
                let body = ApiError { error: "the file was changed in the cloud since you opened it".into(), version: Some(current) };
                Reply::json(409, &body)
            }
            StoreError::Invalid(why) => Reply::error(400, &why),
            StoreError::Unauthorized(why) => Reply::error(401, &why),
            StoreError::Conflict(why) => Reply::error(409, &why),
            StoreError::Limited => Reply::error(429, "Too many wrong passwords. Try again in 15 minutes."),
            StoreError::TooLarge => Reply::error(413, "the document is larger than this server keeps"),
            StoreError::Io(why) => {
                log::error!("storage: {why}");
                Reply::error(500, "the server couldn't read or write its storage")
            }
        }
    }
}

/// Answer `req`: the API, `/healthz`, or a file of the web app in `web`.
pub fn handle(store: &Store, site: &Site, req: &Request) -> Reply {
    let web = site.web.as_deref();
    let path = req.url.split(['?', '#']).next().unwrap_or_default();
    let mut reply = if req.method == "OPTIONS" {
        Reply::empty(204)
    } else if path == "/healthz" {
        Reply::new(200, "text/plain", b"ok".to_vec())
    } else if path == INFO {
        Reply::json(200, &ServerInfo { public_url: site.public_url.clone(), live_url: site.live_url.clone() })
    } else if let Some(rest) = path.strip_prefix(API) {
        api(store, req, rest)
    } else if let Some(rest) = path.strip_prefix(AUTH) {
        auth(store, req, rest)
    } else if let Some(rest) = path.strip_prefix(ME).filter(|r| r.is_empty() || r.starts_with('/')) {
        me(store, req, rest)
    } else if let Some(rest) = path.strip_prefix(TEAMS) {
        teams(store, req, rest)
    } else if path == COMMUNITY && req.method == "GET" {
        let user = store.accounts.session_user(req.session());
        store.community(&req.query("q"), user.as_deref()).map_or_else(Reply::from, |l| Reply::json(200, &l))
    } else if let Some(web) = web.filter(|_| req.method == "GET" || req.method == "HEAD") {
        static_file(web, path)
    } else {
        Reply::error(404, "not found")
    };
    for (k, v) in CORS {
        reply.headers.push((k.into(), v.into()));
    }
    reply
}

fn api(store: &Store, req: &Request, rest: &str) -> Reply {
    let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
    let who = Who { token: req.token().to_string(), user: store.accounts.session_user(req.session()) };
    let result = match (req.method, parts.as_slice()) {
        ("POST", []) => {
            let name = req.header(FILE_NAME_HEADER).and_then(decode_header).unwrap_or_default();
            let project = req.header(PROJECT_HEADER).map(str::trim).filter(|p| !p.is_empty());
            store.upload_as(&name, &req.body, who.user.as_deref(), project).map(|up| Reply::json(201, &up))
        }
        ("GET", [id]) => store.read_who(id, &who).map(|(meta, bytes)| {
            let meta = serde_json::to_string(&meta).unwrap_or_default();
            Reply::new(200, "application/octet-stream", bytes).with(META_HEADER, &encode_header(&meta))
        }),
        ("GET", [id, "meta"]) => store.meta_who(id, &who).map(|m| Reply::json(200, &m)),
        ("PUT", [id]) => match req.header(BASE_VERSION_HEADER).map(|v| v.trim().parse::<u64>()) {
            Some(Err(_)) => Err(StoreError::Invalid(format!("{BASE_VERSION_HEADER} is not a number"))),
            base => store.save_who(id, &who, base.and_then(Result::ok), &req.body).map(|m| Reply::json(200, &m)),
        },
        ("PATCH", [id]) => json_body::<Rename>(req).and_then(|r| store.rename_who(id, &who, &r.name)).map(|m| Reply::json(200, &m)),
        ("DELETE", [id]) => store.remove_who(id, &who).map(|()| Reply::empty(204)),
        ("POST", [id, "trash"]) => store.trash(id, &who, true).map(|e| Reply::json(200, &e)),
        ("POST", [id, "restore"]) => store.trash(id, &who, false).map(|e| Reply::json(200, &e)),
        ("POST", [id, "publish"]) => json_body::<Publish>(req).and_then(|p| store.publish(id, &who, p.public)).map(|e| Reply::json(200, &e)),
        ("POST", [id, "move"]) => {
            json_body::<MoveFile>(req).and_then(|m| store.move_to(id, &who, m.project.as_deref())).map(|e| Reply::json(200, &e))
        }
        ("PUT", [id, "thumb"]) => store.put_thumb(id, &who, &req.body).map(|()| Reply::empty(204)),
        ("GET", [id, "thumb"]) => store.thumb(id, &who).map(|png| Reply::new(200, "image/png", png).with("Cache-Control", "no-cache")),
        ("GET", [id, "links"]) => store.links_who(id, &who).map(|l| Reply::json(200, &l)),
        ("POST", [id, "links"]) => json_body::<CreateLink>(req).and_then(|c| store.create_link_who(id, &who, c.access)).map(|l| Reply::json(201, &l)),
        ("DELETE", [id, "links", link]) => store.revoke_link_who(id, &who, link).map(|()| Reply::empty(204)),
        _ => return Reply::error(405, "no such request"),
    };
    result.unwrap_or_else(Reply::from)
}

/// `/api/auth/…`: sign up, in and out.
fn auth(store: &Store, req: &Request, rest: &str) -> Reply {
    let result = match (req.method, rest) {
        ("POST", "/signup") => json_body::<SignUp>(req).and_then(|s| store.accounts.sign_up(&s)).map(|s| Reply::json(201, &s)),
        ("POST", "/signin") => json_body::<SignIn>(req).and_then(|s| store.accounts.sign_in(&s)).map(|s| Reply::json(200, &s)),
        ("POST", "/signout") => store.accounts.sign_out(req.session()).map(|()| Reply::empty(204)),
        _ => return Reply::error(405, "no such request"),
    };
    result.unwrap_or_else(Reply::from)
}

/// The signed-in person, or 401.
fn signed_in(store: &Store, req: &Request) -> Result<String, StoreError> {
    store.accounts.session_user(req.session()).ok_or_else(|| StoreError::Unauthorized("Sign in again".into()))
}

/// `/api/me…`: the person, their files and notifications.
fn me(store: &Store, req: &Request, rest: &str) -> Reply {
    let result = signed_in(store, req).and_then(|user| match (req.method, rest) {
        ("GET", "") => store.accounts.me(&user).map(|mut me| {
            let ids: Vec<String> = me.teams.iter().map(|t| t.id.clone()).collect();
            let counts = store.project_counts(&ids);
            for p in me.teams.iter_mut().flat_map(|t| t.projects.iter_mut()) {
                p.files = counts.get(&p.id).copied().unwrap_or(0);
            }
            Reply::json(200, &me)
        }),
        ("GET", "/files") => match View::parse(&req.query("view")) {
            Some(view) => store.list(&user, &view, &req.query("q")).map(|l| Reply::json(200, &l)),
            None => Err(StoreError::Invalid("no such view".into())),
        },
        ("GET", "/notifications") => store.accounts.notifications(&user).map(|n| Reply::json(200, &n)),
        ("POST", "/notifications/read") => store.accounts.read_notifications(&user).map(|()| Reply::empty(204)),
        _ => Ok(Reply::error(405, "no such request")),
    });
    result.unwrap_or_else(Reply::from)
}

/// `/api/teams…`: teams, invitations and projects.
fn teams(store: &Store, req: &Request, rest: &str) -> Reply {
    let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
    let result = signed_in(store, req).and_then(|user| match (req.method, parts.as_slice()) {
        ("GET", []) => store.accounts.teams(&user).map(|t| Reply::json(200, &t)),
        ("POST", []) => json_body::<CreateTeam>(req).and_then(|c| store.accounts.create_team(&user, &c)).map(|t| Reply::json(201, &t)),
        ("POST", [id, "invites"]) => json_body::<Vec<Invite>>(req).and_then(|i| store.accounts.invite(&user, id, &i)).map(|t| Reply::json(200, &t)),
        ("GET", [id, "projects"]) => {
            let counts = store.project_counts(&[id.to_string()]);
            store.accounts.team_view(id, &user, Some(&counts)).map(|t| Reply::json(200, &t.projects))
        }
        ("POST", [id, "projects"]) => {
            json_body::<CreateProject>(req).and_then(|c| store.accounts.create_project(&user, id, &c)).map(|p| Reply::json(201, &p))
        }
        _ => Ok(Reply::error(405, "no such request")),
    });
    result.unwrap_or_else(Reply::from)
}

fn json_body<T: serde::de::DeserializeOwned>(req: &Request) -> Result<T, StoreError> {
    if req.body.len() > MAX_JSON_BODY {
        return Err(StoreError::TooLarge);
    }
    serde_json::from_slice(&req.body).map_err(|e| StoreError::Invalid(format!("bad request body: {e}")))
}

/// A file of the web app; `/` and paths that aren't files are its `index.html`.
fn static_file(web: &Path, path: &str) -> Reply {
    let rel = path.trim_start_matches('/');
    let safe = rel.split('/').all(|s| s != ".." && s != "." && !s.contains(['\\', ':']) && !s.starts_with('.'));
    if !safe {
        return Reply::error(404, "not found");
    }
    let mut file = web.join(rel);
    if rel.is_empty() || !file.is_file() {
        // A web app link (`/#cloud=…`) lands on the index.
        if rel.contains('.') {
            return Reply::error(404, "not found");
        }
        file = web.join("index.html");
    }
    if !file.is_file() {
        return Reply::error(404, "the web app isn't built (trunk build --release in apps/vectorcraft-web)");
    }
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // Trunk names the wasm and JS after their hash: they never change; the index always may.
    let cache = if name == "index.html" { "no-cache" } else { "public, max-age=31536000, immutable" };
    Reply { status: 200, headers: vec![("Content-Type".into(), content_type(&name).into())], body: Body::File(file) }.with("Cache-Control", cache)
}

fn content_type(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "wasm" => "application/wasm",
        "css" => "text/css",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

/// Answer requests on `server` with `threads` workers until the process ends.
pub fn serve(server: tiny_http::Server, store: Arc<Store>, site: Site, threads: usize) {
    let server = Arc::new(server);
    let shared = Arc::new((store, site));
    let workers: Vec<_> = (0..threads.max(1))
        .map(|_| {
            let (server, shared) = (Arc::clone(&server), Arc::clone(&shared));
            std::thread::spawn(move || {
                for request in server.incoming_requests() {
                    answer(&shared.0, &shared.1, request);
                }
            })
        })
        .collect();
    for w in workers {
        let _ = w.join();
    }
}

fn answer(store: &Store, site: &Site, mut request: tiny_http::Request) {
    let method = request.method().as_str().to_ascii_uppercase();
    let url = request.url().to_string();
    let headers: Vec<(String, String)> =
        request.headers().iter().map(|h| (h.field.as_str().as_str().to_string(), h.value.as_str().to_string())).collect();
    // Read at most one byte past what may be kept, to tell an oversized body.
    let cap = store.max_bytes().saturating_add(1);
    let too_long = request.body_length().is_some_and(|n| n as u64 >= cap);
    let mut body = Vec::new();
    let reply = if too_long {
        Reply::error(413, "the document is larger than this server keeps")
    } else if let Err(e) = request.as_reader().take(cap).read_to_end(&mut body) {
        Reply::error(400, &format!("couldn't read the request: {e}"))
    } else if body.len() as u64 >= cap {
        Reply::error(413, "the document is larger than this server keeps")
    } else {
        handle(store, site, &Request { method: &method, url: &url, headers, body })
    };
    log::info!("{method} {} → {}", url.split('?').next().unwrap_or_default(), reply.status);
    let headers: Vec<tiny_http::Header> =
        reply.headers.iter().filter_map(|(k, v)| tiny_http::Header::from_bytes(k.as_bytes(), v.as_bytes()).ok()).collect();
    let status = tiny_http::StatusCode(reply.status);
    let sent = match reply.body {
        Body::Bytes(bytes) => {
            let len = bytes.len();
            request.respond(tiny_http::Response::new(status, headers, &bytes[..], Some(len), None))
        }
        Body::File(path) => match fs::File::open(&path) {
            Ok(f) => {
                let len = f.metadata().ok().and_then(|m| usize::try_from(m.len()).ok());
                request.respond(tiny_http::Response::new(status, headers, f, len, None))
            }
            Err(e) => request.respond(tiny_http::Response::from_string(format!("can't read {}: {e}", path.display())).with_status_code(500)),
        },
    };
    if let Err(e) = sent {
        log::debug!("answer not sent: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vectorcraft_cloud::{Access, FileMeta, NewLink, Uploaded};

    fn req<'a>(method: &'a str, url: &'a str, token: &str, body: &[u8]) -> Request<'a> {
        Request { method, url, headers: vec![("authorization".into(), format!("Bearer {token}"))], body: body.to_vec() }
    }

    fn body(r: &Reply) -> &[u8] {
        match &r.body {
            Body::Bytes(b) => b,
            Body::File(_) => &[],
        }
    }

    #[test]
    fn upload_share_open_and_save_over_http() {
        let dir = std::env::temp_dir().join(format!("vectorcraft-http-test-{}", std::process::id()));
        let store = Store::open(&dir, 1 << 20).unwrap();
        let mut up = req("POST", "/api/files", "", b"doc-v1");
        up.headers.push((FILE_NAME_HEADER.into(), encode_header("Афиша.vectorcraft")));
        let r = handle(&store, &Site::default(), &up);
        assert_eq!(r.status, 201);
        let up: Uploaded = serde_json::from_slice(body(&r)).unwrap();
        assert_eq!(up.meta.name, "Афиша.vectorcraft");
        let file = format!("/api/files/{}", up.meta.id);

        let r = handle(&store, &Site::default(), &req("POST", &format!("{file}/links"), &up.token, br#"{"access":"view"}"#));
        assert_eq!(r.status, 201);
        let link: NewLink = serde_json::from_slice(body(&r)).unwrap();

        let r = handle(&store, &Site::default(), &req("GET", &file, &link.token, b""));
        assert_eq!((r.status, body(&r)), (200, &b"doc-v1"[..]));
        let meta = r.headers.iter().find(|(k, _)| k == META_HEADER).and_then(|(_, v)| decode_header(v)).unwrap();
        assert_eq!(serde_json::from_str::<FileMeta>(&meta).unwrap().access, Access::View);
        assert!(r.headers.iter().any(|(k, v)| k == "Access-Control-Allow-Origin" && v == "*"));

        assert_eq!(handle(&store, &Site::default(), &req("PUT", &file, &link.token, b"x")).status, 403);
        let mut save = req("PUT", &file, &up.token, b"doc-v2");
        save.headers.push((BASE_VERSION_HEADER.into(), "1".into()));
        assert_eq!(handle(&store, &Site::default(), &save).status, 200);
        let stale = handle(&store, &Site::default(), &save);
        assert_eq!(stale.status, 409);
        assert_eq!(serde_json::from_slice::<ApiError>(body(&stale)).unwrap().version, Some(2));

        assert_eq!(handle(&store, &Site::default(), &req("GET", &file, "0".repeat(32).as_str(), b"")).status, 404);
        assert_eq!(handle(&store, &Site::default(), &req("GET", "/api/files/x/y/z/w", &up.token, b"")).status, 405);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_web_app_is_served_without_leaving_its_directory() {
        let dir = std::env::temp_dir().join(format!("vectorcraft-web-test-{}", std::process::id()));
        let web = dir.join("web");
        fs::create_dir_all(&web).unwrap();
        fs::write(web.join("index.html"), "<html>").unwrap();
        fs::write(web.join("app-1a2b.wasm"), "wasm").unwrap();
        fs::write(dir.join("secret.txt"), "no").unwrap();
        let store = Store::open(&dir.join("data"), 10).unwrap();
        let site = Site { web: Some(web.clone()), public_url: Some("http://192.168.1.20:47910".into()), live_url: None };
        let get = |url| handle(&store, &site, &req("GET", url, "", b""));
        assert_eq!(serde_json::from_slice::<ServerInfo>(body(&get("/api/info"))).unwrap().public_url.as_deref(), Some("http://192.168.1.20:47910"));
        assert!(matches!(get("/").body, Body::File(ref p) if p.ends_with("index.html")));
        let wasm = get("/app-1a2b.wasm");
        assert!(wasm.headers.iter().any(|(k, v)| k == "Content-Type" && v == "application/wasm"));
        for bad in ["/../secret.txt", "/..%2fsecret.txt", "/.hidden", "/missing.js"] {
            assert_eq!(get(bad).status, 404, "{bad}");
        }
        assert_eq!(handle(&store, &site, &req("POST", "/", "", b"")).status, 404);
        let _ = fs::remove_dir_all(dir);
    }
}
