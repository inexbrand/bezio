//! Cloud files: documents kept on a `bezio-server`, saved there, opened from there and shared
//! by link (protocol: [`vectorcraft_cloud`]).
//!
//! The host does the HTTP ([`CloudService`]): this module says what to send, and what the answers
//! mean when they come back a few frames later ([`poll`], every frame). A document opened from or
//! saved to the cloud remembers its file by [`DocState::uid`](vectorcraft_engine::DocState); File ›
//! Save then saves a new version there, refused when someone saved one since (the user is asked
//! whether to replace it). The files used are remembered on the device ([`CloudService::persist`])
//! for the Cloud Files dialog and the Home screen.
//!
//! Commands: `cloud.save`, `cloud.files`, `cloud.share` (menus.rs).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use vectorcraft_cloud::{
    API, Access, ApiError, BASE_VERSION_HEADER, CloudRef, CreateLink, FILE_NAME_HEADER, FileMeta, LinkInfo, NewLink, Rename, ShareLink, Uploaded,
    encode_header,
};
use vectorcraft_engine::doc::Document;

use crate::VectorcraftApp;
use crate::dialogs::confirm;

/// Most files the device remembers.
pub const MAX_REMEMBERED: usize = 200;

/// One HTTP request for the host to send.
#[derive(Clone, Debug, PartialEq)]
pub struct HttpRequest {
    /// Given back with the reply.
    pub tag: u64,
    pub method: &'static str,
    /// Absolute, or relative to the page (`/api/files/…`) when the server is the page's own.
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// What came back for [`HttpRequest`] `tag`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HttpReply {
    pub tag: u64,
    /// The HTTP status; 0 when no answer came (network error, server down).
    pub status: u16,
    /// The `X-File-Meta` header, when there was one.
    pub meta: Option<String>,
    pub body: Vec<u8>,
    /// Why no answer came (status 0).
    pub error: String,
}

/// Replies the host pushes as they arrive (then requests a repaint).
pub type Replies = Arc<Mutex<Vec<HttpReply>>>;

/// Keeps the remembered files where the host keeps them.
pub type PersistFn = Box<dyn FnMut(&[CloudRef])>;

/// Keeps the signed-in session where the host keeps it (`None`: signed out).
pub type PersistSessionFn = Box<dyn FnMut(Option<&vectorcraft_cloud::account::Session>)>;

/// The host's side of cloud files.
pub struct CloudService {
    /// Send a request; its reply goes into [`Self::replies`].
    pub send: Box<dyn FnMut(HttpRequest)>,
    pub replies: Replies,
    /// Keep the remembered files (browser storage).
    pub persist: PersistFn,
    /// The files remembered from before (read once, on the first frame).
    pub remembered: Vec<CloudRef>,
    /// The server people sign in to and new files go to: its base URL without a final `/`, or empty
    /// for the page's own origin. The only one that gets the session, so never one a link names.
    pub server: String,
    /// The web app's address, which share links point at.
    pub app_url: String,
    /// A share link the app was started with: opened on the first frame.
    pub startup_link: Option<ShareLink>,
    /// The session signed in before (read once, on the first frame).
    pub remembered_session: Option<vectorcraft_cloud::account::Session>,
    /// Keep the session (browser storage).
    pub persist_session: PersistSessionFn,
}

/// What the app knows about cloud files.
#[derive(Default)]
pub struct CloudState {
    /// Remembered files, most recent first.
    pub files: Vec<CloudRef>,
    /// The cloud file of each open document, by `DocState::uid`.
    pub docs: HashMap<u64, CloudRef>,
    /// The Share dialog's links, for the file with this id, once they came.
    pub links: Option<(String, Vec<LinkInfo>)>,
    /// The share link made last (shown in the Share dialog), for the file with this id.
    pub new_link: Option<(String, String)>,
    /// Open Share for this document (`DocState::uid`) once its upload is answered.
    share_after: Option<u64>,
    /// The address other people reach the web app at (the server's `/api/info`): share links
    /// use it, so a link copied on the server's own machine (`localhost`) opens elsewhere too.
    pub public_url: Option<String>,
    /// Where the server's live rooms are (`/api/info`).
    pub live_url: Option<String>,
    pending: HashMap<u64, Pending>,
    next_tag: u64,
    started: bool,
}

impl CloudState {
    /// Requests sent and not answered yet.
    pub fn busy(&self) -> bool {
        !self.pending.is_empty()
    }
}

/// What a request was for.
pub(crate) enum Pending {
    Upload {
        uid: u64,
        snapshot: Arc<Document>,
        server: String,
    },
    Save {
        uid: u64,
        snapshot: Arc<Document>,
        file: CloudRef,
    },
    Open {
        file: CloudRef,
    },
    Meta {
        file: CloudRef,
    },
    Links {
        file: CloudRef,
    },
    CreateLink {
        file: CloudRef,
    },
    Revoke {
        file: CloudRef,
        link: String,
    },
    Rename {
        file: CloudRef,
    },
    Remove {
        file: CloudRef,
    },
    Info,
    /// A workspace request (accounts, teams, listings): answered in `workspace`.
    Workspace(crate::home::Req),
}

/// Whether the host offers cloud files.
pub fn available(app: &VectorcraftApp) -> bool {
    app.services.cloud.is_some()
}

/// The cloud file of the active document.
pub fn active_file(app: &VectorcraftApp) -> Option<&CloudRef> {
    app.session.active().and_then(|d| app.cloud.docs.get(&d.uid))
}

/// `cloud.save`: save the active document's new version to its cloud file, or, for a document that
/// has none (or one this device may only view), upload it as a new cloud file. `{force?}` saves
/// even over a version someone else saved since.
pub fn save(app: &mut VectorcraftApp, p: &Value) -> Result<Value, String> {
    if !available(app) {
        return Err("Cloud files aren't available in this version of the app".into());
    }
    let st = app.session.active().ok_or("Open a document first")?;
    let (uid, snapshot, title) = (st.uid, st.doc.clone(), st.doc.title.clone());
    let bytes = encode(&snapshot)?;
    match app.cloud.docs.get(&uid).filter(|f| f.access.can_edit()).cloned() {
        Some(file) => {
            let mut headers = auth(app, &file);
            // In a live room everyone has the same document: a version saved meanwhile is theirs too.
            if !p["force"].as_bool().unwrap_or(false) && !crate::live::in_room(app, uid) {
                headers.push((BASE_VERSION_HEADER.into(), file.version.to_string()));
            }
            let req = HttpRequest { tag: 0, method: "PUT", url: file.url(""), headers, body: bytes };
            send(app, req, Pending::Save { uid, snapshot, file });
        }
        None => {
            let server = app.services.cloud.as_ref().map(|c| c.server.clone()).unwrap_or_default();
            let name = file_name(&title);
            let mut headers = vec![(FILE_NAME_HEADER.into(), encode_header(&name))];
            if let Some(s) = &app.home.session {
                headers.push((vectorcraft_cloud::account::SESSION_HEADER.into(), s.token.clone()));
                if let Some(project) = app.home.doc_project.get(&uid) {
                    headers.push((vectorcraft_cloud::account::PROJECT_HEADER.into(), project.clone()));
                }
            }
            let req = HttpRequest { tag: 0, method: "POST", url: format!("{server}{API}"), headers, body: bytes };
            send(app, req, Pending::Upload { uid, snapshot, server });
        }
    }
    if !p["quiet"].as_bool().unwrap_or(false) {
        app.status("Saving to the cloud…");
    }
    Ok(Value::Null)
}

/// The Share button: Share for the active document's cloud file. A document not in the cloud yet
/// is saved there first (Share opens once it is); one opened from someone else's link gets that
/// link copied, to pass on with the same access.
pub fn share(app: &mut VectorcraftApp) {
    let Some(uid) = app.session.active().map(|d| d.uid) else {
        app.status("Open a document first");
        return;
    };
    match app.cloud.docs.get(&uid).cloned() {
        Some(file) if file.access.is_owner() => {
            if let Err(e) = crate::dialogs::cloud_share::open(app) {
                app.status(e);
            }
        }
        Some(file) => {
            let url = link_url(app, &file, &file.token);
            app.clipboard_out = Some(url);
            app.status("Share link copied to the clipboard");
        }
        None => {
            app.cloud.share_after = Some(uid);
            if let Err(e) = save(app, &json!({})) {
                app.cloud.share_after = None;
                app.status(e);
            }
        }
    }
}

/// The share link to `file` with `token`, at the address other people reach the app at.
pub(crate) fn link_url(app: &VectorcraftApp, file: &CloudRef, token: &str) -> String {
    let page = app.services.cloud.as_ref().map(|c| c.app_url.clone()).unwrap_or_default();
    let base = app.cloud.public_url.clone().filter(|_| file.server.is_empty()).map(|u| format!("{u}/")).unwrap_or(page);
    ShareLink { server: Some(file.server.clone()).filter(|s| !s.is_empty()), id: file.id.clone(), token: token.to_string() }.url(&base)
}

/// Open the cloud file `file` (a remembered one, or one a share link names), with the token that may
/// do the most among the ones this device knows for it.
pub fn open(app: &mut VectorcraftApp, mut file: CloudRef) {
    if let Some(known) = app.cloud.files.iter().find(|f| f.same_file(&file) && f.access > file.access) {
        file.token = known.token.clone();
        file.access = known.access;
    }
    // Already open: show it.
    let open = app.cloud.docs.iter().find(|(_, f)| f.same_file(&file)).map(|(uid, _)| *uid);
    if let Some(index) = open.and_then(|uid| app.session.documents().iter().position(|d| d.uid == uid)) {
        let _ = app.run("document.activate", json!({ "index": index }));
        return;
    }
    let req = HttpRequest { tag: 0, method: "GET", url: file.url(""), headers: auth(app, &file), body: Vec::new() };
    send(app, req, Pending::Open { file });
    app.status("Opening from the cloud…");
}

/// Open the file a share link (or its fragment) names.
pub fn open_link(app: &mut VectorcraftApp, text: &str) -> Result<(), String> {
    let link = ShareLink::parse(text.trim()).ok_or("That isn't a cloud file link")?;
    let file = CloudRef {
        server: link.server.unwrap_or_default(),
        id: link.id,
        token: link.token,
        name: String::new(),
        access: Access::View,
        version: 0,
        updated: 0,
    };
    open(app, file);
    Ok(())
}

/// Ask for the current name, version and access of each remembered file.
pub fn refresh(app: &mut VectorcraftApp) {
    for file in app.cloud.files.clone() {
        let req = HttpRequest { tag: 0, method: "GET", url: file.url("/meta"), headers: auth(app, &file), body: Vec::new() };
        send(app, req, Pending::Meta { file });
    }
}

/// Ask for the share links of `file` (its owner only).
pub fn load_links(app: &mut VectorcraftApp, file: &CloudRef) {
    app.cloud.links = None;
    let req = HttpRequest { tag: 0, method: "GET", url: file.url("/links"), headers: auth(app, file), body: Vec::new() };
    send(app, req, Pending::Links { file: file.clone() });
}

/// Make a share link to `file` giving `access`; it is copied once it comes.
pub fn create_link(app: &mut VectorcraftApp, file: &CloudRef, access: Access) {
    let body = serde_json::to_vec(&CreateLink { access }).unwrap_or_default();
    let mut headers = auth(app, file);
    headers.push(("Content-Type".into(), "application/json".into()));
    let req = HttpRequest { tag: 0, method: "POST", url: file.url("/links"), headers, body };
    send(app, req, Pending::CreateLink { file: file.clone() });
}

pub fn revoke_link(app: &mut VectorcraftApp, file: &CloudRef, link: &str) {
    let req = HttpRequest { tag: 0, method: "DELETE", url: file.url(&format!("/links/{link}")), headers: auth(app, file), body: Vec::new() };
    send(app, req, Pending::Revoke { file: file.clone(), link: link.to_string() });
}

pub fn rename(app: &mut VectorcraftApp, file: &CloudRef, name: &str) {
    let body = serde_json::to_vec(&Rename { name: name.to_string() }).unwrap_or_default();
    let mut headers = auth(app, file);
    headers.push(("Content-Type".into(), "application/json".into()));
    let req = HttpRequest { tag: 0, method: "PATCH", url: file.url(""), headers, body };
    send(app, req, Pending::Rename { file: file.clone() });
}

/// Remove `file` from the cloud (its owner only): every link to it stops opening it.
pub fn remove(app: &mut VectorcraftApp, file: &CloudRef) {
    let req = HttpRequest { tag: 0, method: "DELETE", url: file.url(""), headers: auth(app, file), body: Vec::new() };
    send(app, req, Pending::Remove { file: file.clone() });
}

/// Stop remembering `file` on this device (it stays in the cloud).
pub fn forget(app: &mut VectorcraftApp, file: &CloudRef) {
    app.cloud.files.retain(|f| !f.same_file(file));
    persist(app);
}

/// Each frame: take in the replies that came, and on the first frame the remembered files and the
/// link the app was started with.
pub fn poll(app: &mut VectorcraftApp) {
    let Some(service) = app.services.cloud.as_mut() else { return };
    let startup = if app.cloud.started {
        None
    } else {
        app.cloud.started = true;
        app.cloud.files = std::mem::take(&mut service.remembered);
        app.cloud.files.truncate(MAX_REMEMBERED);
        let req = HttpRequest {
            tag: 0,
            method: "GET",
            url: format!("{}{}", service.server, vectorcraft_cloud::INFO),
            headers: Vec::new(),
            body: Vec::new(),
        };
        let link = service.startup_link.take();
        let session = service.remembered_session.take();
        send(app, req, Pending::Info);
        crate::home::start(app, session);
        link
    };
    let Some(service) = app.services.cloud.as_mut() else { return };
    let replies = std::mem::take(&mut *service.replies.lock().unwrap_or_else(|e| e.into_inner()));
    if let Some(link) = startup {
        open(app, CloudRef { server: link.server.unwrap_or_default(), id: link.id, token: link.token, ..blank() });
    }
    if !replies.is_empty() {
        app.home.repaint = true;
    }
    for reply in replies {
        if let Some(pending) = app.cloud.pending.remove(&reply.tag) {
            answered(app, pending, reply);
        }
    }
}

fn answered(app: &mut VectorcraftApp, pending: Pending, reply: HttpReply) {
    let ok = (200..300).contains(&reply.status);
    match pending {
        // An older server without it: links use the page's own address.
        Pending::Workspace(req) => crate::home::answered(app, req, reply),
        Pending::Info => {
            let info = parse::<vectorcraft_cloud::ServerInfo>(&reply).filter(|_| ok).unwrap_or_default();
            app.cloud.public_url = info.public_url.filter(|u| vectorcraft_cloud::valid_server(u));
            app.cloud.live_url = info.live_url.filter(|u| u.starts_with("ws://") || u.starts_with("wss://"));
        }
        Pending::Upload { uid, snapshot, server } => match parse::<Uploaded>(&reply).filter(|_| ok) {
            Some(up) => {
                let file = CloudRef::new(&server, &up.token, &up.meta);
                saved(app, uid, &snapshot, file);
                if app.cloud.share_after.take() == Some(uid) && app.session.active().is_some_and(|d| d.uid == uid) {
                    let _ = crate::dialogs::cloud_share::open(app);
                }
            }
            None => failed(app, &reply),
        },
        Pending::Save { uid, snapshot, mut file } => {
            if reply.status == 409 {
                let theirs = parse::<ApiError>(&reply).and_then(|e| e.version);
                app.status("The file was changed in the cloud since you opened it");
                confirm::ask(
                    app,
                    tl!("The file was changed in the cloud since you opened it"),
                    &format!("{} (v{})", tl!("Replace the cloud version with yours?"), theirs.unwrap_or_default()),
                    "cloud.save",
                    json!({"force": true}),
                );
                return;
            }
            match parse::<FileMeta>(&reply).filter(|_| ok) {
                Some(meta) => {
                    file.update(&meta);
                    saved(app, uid, &snapshot, file);
                }
                None => failed(app, &reply),
            }
        }
        Pending::Open { mut file } => {
            let meta = reply.meta.as_deref().and_then(vectorcraft_cloud::decode_header).and_then(|m| serde_json::from_str::<FileMeta>(&m).ok());
            let Some(meta) = meta.filter(|_| ok) else { return failed(app, &reply) };
            file.update(&meta);
            let before: Vec<u64> = app.session.documents().iter().map(|d| d.uid).collect();
            let name = file_name(&meta.name);
            match crate::io::open_document(app, &name, &reply.body, None, &json!({})) {
                Ok(_) => {
                    let new = app.session.documents().iter().map(|d| d.uid).find(|u| !before.contains(u));
                    if let Some(uid) = new {
                        app.cloud.docs.insert(uid, file.clone());
                    }
                    remember(app, file);
                    app.status(format!("Opened from the cloud: {}", meta.name));
                }
                Err(e) => crate::io::report_open_error(app, &name, &e),
            }
        }
        Pending::Meta { mut file } => {
            if reply.status == 404 {
                // Removed, or the link was revoked: it stays listed until forgotten, marked gone.
                file.version = 0;
            } else if let Some(meta) = parse::<FileMeta>(&reply).filter(|_| ok) {
                file.update(&meta);
            } else {
                return;
            }
            for f in app.cloud.files.iter_mut().filter(|f| f.same_file(&file)) {
                *f = file.clone();
            }
            persist(app);
        }
        Pending::Links { file } => match parse::<Vec<LinkInfo>>(&reply).filter(|_| ok) {
            Some(links) => app.cloud.links = Some((file.id, links)),
            None => failed(app, &reply),
        },
        Pending::CreateLink { file } => match parse::<NewLink>(&reply).filter(|_| ok) {
            Some(link) => {
                let url = link_url(app, &file, &link.token);
                app.clipboard_out = Some(url.clone());
                app.cloud.new_link = Some((file.id.clone(), url));
                if let Some((id, links)) = app.cloud.links.as_mut().filter(|(id, _)| *id == file.id) {
                    let _ = id;
                    links.push(link.info);
                }
                app.status("Share link copied to the clipboard");
            }
            None => failed(app, &reply),
        },
        Pending::Revoke { file, link } => {
            if ok {
                if let Some((_, links)) = app.cloud.links.as_mut().filter(|(id, _)| *id == file.id) {
                    links.retain(|l| l.id != link);
                }
                app.status("The link no longer opens the file");
            } else {
                failed(app, &reply);
            }
        }
        Pending::Rename { mut file } => match parse::<FileMeta>(&reply).filter(|_| ok) {
            Some(meta) => {
                file.update(&meta);
                for f in app.cloud.files.iter_mut().chain(app.cloud.docs.values_mut()).filter(|f| f.same_file(&file)) {
                    f.name = meta.name.clone();
                }
                persist(app);
            }
            None => failed(app, &reply),
        },
        Pending::Remove { file } => {
            if ok {
                app.cloud.files.retain(|f| !f.same_file(&file));
                app.cloud.docs.retain(|_, f| !f.same_file(&file));
                persist(app);
                app.status(format!("Removed from the cloud: {}", file.name));
            } else {
                failed(app, &reply);
            }
        }
    }
}

/// A save or upload of document `uid` (as `snapshot`) went through as `file`.
fn saved(app: &mut VectorcraftApp, uid: u64, snapshot: &Arc<Document>, file: CloudRef) {
    if let Some(st) = app.session.document_mut(uid) {
        st.mark_saved_as(snapshot);
    }
    app.status(format!("Saved to the cloud: {}", file.name));
    app.cloud.docs.insert(uid, file.clone());
    crate::home::saved(app, snapshot, &file);
    remember(app, file);
}

/// Put `file` first among the remembered files. A token that may do more, remembered before (the
/// owner's, when the owner opens their file from a view link), is kept.
fn remember(app: &mut VectorcraftApp, mut file: CloudRef) {
    if let Some(known) = app.cloud.files.iter().find(|f| f.same_file(&file) && f.access > file.access) {
        file.token = known.token.clone();
        file.access = known.access;
    }
    app.cloud.files.retain(|f| !f.same_file(&file));
    app.cloud.files.insert(0, file);
    app.cloud.files.truncate(MAX_REMEMBERED);
    persist(app);
}

fn persist(app: &mut VectorcraftApp) {
    if let Some(c) = app.services.cloud.as_mut() {
        (c.persist)(&app.cloud.files);
    }
}

/// Tell the user what went wrong with a request.
fn failed(app: &mut VectorcraftApp, reply: &HttpReply) {
    let why = match reply.status {
        0 => format!("Can't reach the cloud server: {}", reply.error),
        403 => "This link doesn't allow that".to_string(),
        404 => "The file isn't in the cloud, or the link no longer opens it".to_string(),
        413 => "The document is larger than the cloud server keeps".to_string(),
        s => format!("The cloud server answered with error {s}"),
    };
    app.status(why.clone());
    confirm::tell(app, &crate::i18n::msg(&why), "");
}

pub(crate) fn send(app: &mut VectorcraftApp, mut req: HttpRequest, pending: Pending) {
    let Some(service) = app.services.cloud.as_mut() else { return };
    app.cloud.next_tag = app.cloud.next_tag.wrapping_add(1);
    req.tag = app.cloud.next_tag;
    app.cloud.pending.insert(req.tag, pending);
    (service.send)(req);
}

/// Whether `file` is on the server the person signs in to. A share link can name any other server.
pub(crate) fn on_own_server(app: &VectorcraftApp, file: &CloudRef) -> bool {
    app.services.cloud.as_ref().is_some_and(|c| c.server == file.server)
}

/// The headers that let a request at `file` through: its token, and the session when signed in
/// (a file the person owns or their team shares needs no token of its own). Only the server that
/// gave the session gets it: any other one could act as the person with it.
pub(crate) fn auth(app: &VectorcraftApp, file: &CloudRef) -> Vec<(String, String)> {
    let session = app.home.session.as_ref().filter(|_| on_own_server(app, file)).map(|s| s.token.clone());
    let token = if file.token.is_empty() { session.clone() } else { Some(file.token.clone()) };
    let mut h: Vec<(String, String)> = token.map(|t| ("Authorization".into(), format!("Bearer {t}"))).into_iter().collect();
    if let Some(s) = session {
        h.push((vectorcraft_cloud::account::SESSION_HEADER.into(), s));
    }
    h
}

pub(crate) fn parse<T: serde::de::DeserializeOwned>(reply: &HttpReply) -> Option<T> {
    serde_json::from_slice(&reply.body).ok()
}

/// The document in the native format.
fn encode(doc: &Document) -> Result<Vec<u8>, String> {
    let enc = vectorcraft_engine::cmd::fileio::encode_all(doc, "bezio", &json!({})).map_err(|e| e.to_string())?;
    enc.files.into_iter().next().map(|(_, bytes)| bytes).ok_or_else(|| "The document couldn't be encoded".to_string())
}

/// `title` as a native file name (`.bezio`; a name with a former native extension, `.vectorcraft`
/// or `.drawcraft`, stays as it is: it still opens).
fn file_name(title: &str) -> String {
    if vectorcraft_format::is_native_name(title) { title.to_string() } else { format!("{title}.{}", vectorcraft_format::EXTENSION) }
}

fn blank() -> CloudRef {
    CloudRef { server: String::new(), id: String::new(), token: String::new(), name: String::new(), access: Access::View, version: 0, updated: 0 }
}

/// A remembered file's access, in the UI language.
pub fn access_label(access: Access) -> &'static str {
    match access {
        Access::Owner => tl!("Owner"),
        Access::Edit => tl!("Can edit"),
        Access::View => tl!("Can view"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef0123456789abcdef";
    const OWNER: &str = "fedcba9876543210fedcba9876543210";

    type Sent = Arc<Mutex<Vec<HttpRequest>>>;
    type Kept = Arc<Mutex<Vec<Vec<CloudRef>>>>;

    /// An app whose cloud requests are kept in the returned list, to be answered by hand.
    fn app() -> (VectorcraftApp, Sent, Kept) {
        app_on("")
    }

    /// [`app`], signing in to `server`.
    fn app_on(server: &str) -> (VectorcraftApp, Sent, Kept) {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::new(Mutex::new(Vec::new()));
        let (s, k) = (sent.clone(), kept.clone());
        let services = crate::Services {
            cloud: Some(CloudService {
                send: Box::new(move |r| s.lock().unwrap().push(r)),
                replies: Arc::default(),
                persist: Box::new(move |f| k.lock().unwrap().push(f.to_vec())),
                remembered: Vec::new(),
                server: server.into(),
                app_url: "http://localhost:47910/".into(),
                startup_link: None,
                remembered_session: None,
                persist_session: Box::new(|_| {}),
            }),
            ..Default::default()
        };
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), services);
        // The window's dialog host, as the first frame gives it (the conflict question opens there).
        app.ui_ctx = Some(crate::testing::ui_context());
        poll(&mut app);
        (app, sent, kept)
    }

    fn answer(app: &mut VectorcraftApp, reply: HttpReply) {
        app.services.cloud.as_ref().unwrap().replies.lock().unwrap().push(reply);
        poll(app);
    }

    fn meta(version: u64, access: Access) -> FileMeta {
        FileMeta { id: ID.into(), name: "Poster.vectorcraft".into(), size: 10, version, updated: 1, access }
    }

    #[test]
    fn save_to_cloud_uploads_then_saves_versions_and_asks_on_a_conflict() {
        let (mut app, sent, kept) = app();
        app.run("file.new", json!({})).unwrap();
        app.run("shape.rectangle", json!({"x": 0, "y": 0, "width": 10, "height": 10})).unwrap();
        assert!(app.session.active().unwrap().is_dirty());

        app.run("cloud.save", json!({})).unwrap();
        let up = sent.lock().unwrap().pop().unwrap();
        assert_eq!((up.method, up.url.as_str()), ("POST", "/api/files"));
        assert!(vectorcraft_format::sniff(&up.body), "native bytes");
        let body = serde_json::to_vec(&Uploaded { meta: meta(1, Access::Owner), token: OWNER.into() }).unwrap();
        answer(&mut app, HttpReply { tag: up.tag, status: 201, body, ..Default::default() });
        assert!(!app.session.active().unwrap().is_dirty());
        assert_eq!(active_file(&app).map(|f| (f.version, f.token.as_str())), Some((1, OWNER)));
        assert_eq!(kept.lock().unwrap().last().map(Vec::len), Some(1));

        // File › Save now saves a version based on the one opened.
        app.run("shape.rectangle", json!({"x": 20, "y": 0, "width": 10, "height": 10})).unwrap();
        app.run("file.save", json!({})).unwrap();
        let put = sent.lock().unwrap().pop().unwrap();
        assert_eq!((put.method, put.url.as_str()), ("PUT", &*format!("/api/files/{ID}")));
        assert!(put.headers.contains(&(BASE_VERSION_HEADER.into(), "1".into())));
        assert!(put.headers.contains(&("Authorization".into(), format!("Bearer {OWNER}"))));

        // Someone saved meanwhile: the user is asked, and OK saves without the base version.
        let body = serde_json::to_vec(&ApiError { error: "stale".into(), version: Some(2) }).unwrap();
        answer(&mut app, HttpReply { tag: put.tag, status: 409, body, ..Default::default() });
        assert!(app.session.active().unwrap().is_dirty());
        let (_, _, command) = confirm::open_question(&app).expect("the user is asked");
        assert_eq!(command, "cloud.save");
        let ctx = app.ui_ctx.clone().unwrap_or_default();
        let dialogs = app.dialogs().unwrap();
        let id = dialogs.with(|host| host.open_dialogs()).last().map(|d| d.id).unwrap();
        dialogs.with(|host| host.confirm_by_id(&ctx, id));
        crate::dialogs::host::pump(&mut app, &ctx);
        let forced = sent.lock().unwrap().pop().unwrap();
        assert!(!forced.headers.iter().any(|(k, _)| k == BASE_VERSION_HEADER));
        let body = serde_json::to_vec(&meta(3, Access::Owner)).unwrap();
        answer(&mut app, HttpReply { tag: forced.tag, status: 200, body, ..Default::default() });
        assert!(!app.session.active().unwrap().is_dirty());
        assert_eq!(active_file(&app).map(|f| f.version), Some(3));
    }

    #[test]
    fn a_share_link_opens_the_file_and_view_only_saves_upload_a_copy() {
        let (mut app, sent, _) = app();
        // A document to send as the cloud file's bytes.
        app.run("file.new", json!({})).unwrap();
        let bytes = encode(&app.session.active().unwrap().doc).unwrap();
        app.run("file.close", json!({})).unwrap();

        let link = ShareLink { server: None, id: ID.into(), token: OWNER.into() }.url("http://localhost:47910/");
        open_link(&mut app, &link).unwrap();
        let get = sent.lock().unwrap().pop().unwrap();
        assert_eq!((get.method, get.url.as_str()), ("GET", &*format!("/api/files/{ID}")));
        let header = encode_header(&serde_json::to_string(&meta(4, Access::View)).unwrap());
        answer(&mut app, HttpReply { tag: get.tag, status: 200, meta: Some(header), body: bytes, ..Default::default() });
        assert_eq!(app.session.documents().len(), 1);
        assert_eq!(active_file(&app).map(|f| (f.access, f.version)), Some((Access::View, 4)));
        assert_eq!(app.cloud.files.len(), 1);

        // A view link can't save over the file: Save to Cloud uploads the user's own copy.
        app.run("cloud.save", json!({})).unwrap();
        assert_eq!(sent.lock().unwrap().pop().map(|r| r.method), Some("POST"));

        assert!(open_link(&mut app, "#cloud=nope").is_err());
    }

    /// The owner opening their own file from a view link keeps owning it on this device.
    #[test]
    fn a_weaker_link_never_replaces_a_stronger_token() {
        let (mut app, sent, _) = app();
        app.cloud.files.push(CloudRef::new("", OWNER, &meta(1, Access::Owner)));
        let view = "b".repeat(32);
        open_link(&mut app, &format!("#cloud={ID}.{view}")).unwrap();
        let get = sent.lock().unwrap().pop().unwrap();
        assert!(get.headers.contains(&("Authorization".into(), format!("Bearer {OWNER}"))));
        remember(&mut app, CloudRef::new("", &view, &meta(2, Access::View)));
        assert_eq!(app.cloud.files.iter().map(|f| (f.access, f.token.as_str(), f.version)).collect::<Vec<_>>(), [(Access::Owner, OWNER, 2)]);
    }

    /// A link to another server opens its file with the link's token alone: the session would let that
    /// server act as the person.
    #[test]
    fn only_the_server_people_sign_in_to_gets_the_session() {
        use vectorcraft_cloud::account::{SESSION_HEADER, Session, User};
        const SESSION: &str = "cccccccccccccccccccccccccccccccc";
        let user = User { id: "d".repeat(32), name: "Aziz".into(), email: "aziz@example.com".into(), color: 1 };
        let evil = "https://evil.example";
        for own in ["", "https://cloud.example"] {
            let (mut app, sent, _) = app_on(own);
            app.home.session = Some(Session { token: SESSION.into(), user: user.clone() });
            sent.lock().unwrap().clear();

            let link = ShareLink { server: Some(evil.into()), id: ID.into(), token: OWNER.into() };
            open_link(&mut app, &link.url("http://localhost:47910/")).unwrap();
            let file = CloudRef::new(evil, OWNER, &meta(1, Access::Owner));
            app.cloud.files = vec![file.clone(), CloudRef { token: String::new(), ..file.clone() }];
            refresh(&mut app);
            load_links(&mut app, &file);
            create_link(&mut app, &file, Access::View);
            rename(&mut app, &file, "New");
            remove(&mut app, &file);
            let foreign = std::mem::take(&mut *sent.lock().unwrap());
            assert_eq!(foreign.len(), 7);
            for r in &foreign {
                assert!(r.url.starts_with(evil), "{}", r.url);
                assert!(!r.headers.iter().any(|(k, v)| k == SESSION_HEADER || v.contains(SESSION)), "{} {}: {:?}", r.method, r.url, r.headers);
            }
            assert!(foreign[0].headers.contains(&("Authorization".into(), format!("Bearer {OWNER}"))), "the link's own token opens it");

            // The person's own files still open with the session.
            let mine = CloudRef::new(own, "", &meta(1, Access::Owner));
            let headers = auth(&app, &mine);
            assert!(headers.contains(&(SESSION_HEADER.into(), SESSION.into())));
            assert!(headers.contains(&("Authorization".into(), format!("Bearer {SESSION}"))));

            // Live rooms are the own server's: a file from elsewhere doesn't join them.
            app.cloud.live_url = Some("wss://live.example".into());
            app.run("file.new", json!({})).unwrap();
            let uid = app.session.active().unwrap().uid;
            app.cloud.docs.insert(uid, file);
            assert!(crate::live::target(&app).is_none());
            app.cloud.docs.insert(uid, mine);
            assert!(crate::live::target(&app).is_some());
        }
    }

    #[test]
    fn failures_are_told_and_links_are_copied() {
        let (mut app, sent, _) = app();
        let file = CloudRef::new("", OWNER, &meta(1, Access::Owner));
        create_link(&mut app, &file, Access::Edit);
        let req = sent.lock().unwrap().pop().unwrap();
        let link = NewLink { info: LinkInfo { id: "l1".into(), access: Access::Edit, created: 1 }, token: "a".repeat(32) };
        answer(&mut app, HttpReply { tag: req.tag, status: 201, body: serde_json::to_vec(&link).unwrap(), ..Default::default() });
        let url = format!("http://localhost:47910/#cloud={ID}.{}", "a".repeat(32));
        assert_eq!(app.cloud.new_link, Some((ID.to_string(), url.clone())));
        assert_eq!(app.clipboard_out.as_deref(), Some(url.as_str()));

        open(&mut app, file);
        let req = sent.lock().unwrap().pop().unwrap();
        answer(&mut app, HttpReply { tag: req.tag, status: 0, error: "refused".into(), ..Default::default() });
        assert_eq!(app.ui.status, "Can't reach the cloud server: refused");
        assert!(app.session.documents().is_empty());
    }
}
