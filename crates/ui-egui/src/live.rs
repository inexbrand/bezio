//! Live co-editing: a document opened from the cloud joins its file's room on the server
//! ([`vectorcraft_cloud::live`]). Everyone in the room sees the others' edits as they make them,
//! their cursors with their names, and cursor chat (`/` opens it at the pointer).
//!
//! The document goes back and forth as JSON patches. Each person's new objects get ids from their
//! own range ([`Document::claim_id_block`]), so two people adding art at once never clash. Undo
//! undoes only one's own steps: a step undone to comes back with the others' edits made since
//! applied to it.
//!
//! The host (the web app) opens the WebSocket ([`LiveService`]).

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Weak};

use craft_geom::Point;
use egui::{Color32, CornerRadius, Pos2, Shape, Stroke, pos2, vec2};
use serde_json::{Value, json};
use vectorcraft_cloud::CloudRef;
use vectorcraft_cloud::live::{self, ImageData, Images, LIVE_PATH, Peer, ToClient, ToServer};
use vectorcraft_doc::Document;

use crate::VectorcraftApp;

/// What a socket tells the app.
#[derive(Clone, Debug, PartialEq)]
pub enum SocketEvent {
    Open,
    Message(String),
    /// It closed (or never opened); why, when known.
    Closed(String),
}

/// A WebSocket the host opened.
pub trait LiveSocket {
    fn send(&mut self, text: &str);
    /// What happened since the last call.
    fn poll(&mut self) -> Vec<SocketEvent>;
}

/// Opens a WebSocket to a URL.
pub type ConnectFn = Box<dyn FnMut(&str) -> Option<Box<dyn LiveSocket>>>;

/// The host's side of live co-editing.
pub struct LiveService {
    /// Open a WebSocket to the URL.
    pub connect: ConnectFn,
    /// The name chosen before on this device.
    pub name: Option<String>,
    /// Remember the name chosen.
    pub save_name: Box<dyn FnMut(&str)>,
}

/// How often the pointer goes out at most (seconds).
const CURSOR_EVERY: f64 = 0.04;
/// How long a sent chat message stays up (seconds).
const CHAT_STAYS: f64 = 6.0;
/// How long before a dropped connection is tried again (seconds).
const RETRY_AFTER: f64 = 3.0;
/// How often the first editor in a room saves the document to the cloud while it changes.
const AUTOSAVE_EVERY: f64 = 20.0;
/// Each person's ids: `id << ID_BITS ..`.
const ID_BITS: u32 = 40;
/// Remote edits kept for undoing to older steps.
const LOG_MAX: usize = 5000;

/// The live side of the app.
#[derive(Default)]
pub struct LiveState {
    /// The name shown with this person's cursor (empty until chosen).
    pub name: String,
    /// The name dialog's text, while it is open.
    pub asking: Option<String>,
    pub room: Option<Room>,
    /// The cursor chat message being typed (`/`).
    pub chat: Option<String>,
    /// A sent chat message stays up until then.
    chat_until: Option<f64>,
    chat_sent: String,
    /// The pointer over the canvas: in document and screen coordinates.
    pointer: Option<(Point, Pos2)>,
    cursor_sent: Option<[f64; 2]>,
    cursor_at: f64,
    /// When to try the room of document `uid` again.
    retry: Option<(u64, f64)>,
    last_autosave: f64,
    autosaved: Option<Weak<Document>>,
    started: bool,
}

/// The room joined: the active document's.
pub struct Room {
    /// The document (`DocState::uid`) and its cloud file.
    pub uid: u64,
    pub file: CloudRef,
    socket: Box<dyn LiveSocket>,
    /// This person's number in the room, once welcomed.
    pub you: Option<u32>,
    pub color: [u8; 3],
    pub edit: bool,
    pub peers: Vec<Peer>,
    /// The room's document as of `seq`.
    base: Option<Value>,
    seq: u64,
    /// What the room knows of this document plus the edits on their way: the last synced state.
    local: Value,
    /// The document as last synced.
    seen: Option<Arc<Document>>,
    /// This person's edits not handed back yet.
    in_flight: VecDeque<(u64, Value)>,
    next_patch: u64,
    /// Others' edits held back while a drag is under way.
    held: Vec<ToClient>,
    /// The documents seen, with the room's number then: undoing to one applies others' edits since.
    snapshots: Vec<(Weak<Document>, u64)>,
    /// Others' edits, by number.
    log: VecDeque<(u64, Value)>,
    /// The images the room has (bytes by key).
    images: HashMap<String, (String, Arc<Vec<u8>>)>,
    sent_images: HashSet<String>,
}

fn doc_of(app: &VectorcraftApp, uid: u64) -> Option<&vectorcraft_engine::DocState> {
    app.session.documents().iter().find(|d| d.uid == uid)
}

/// Whether document `uid` is in a live room.
pub fn in_room(app: &VectorcraftApp, uid: u64) -> bool {
    app.live.room.as_ref().is_some_and(|r| r.uid == uid && r.you.is_some())
}

/// Once a frame, before the shortcuts: join or leave the active document's room, send this
/// person's edits and pointer, take in the others'.
pub fn poll(app: &mut VectorcraftApp, ctx: &egui::Context) {
    let Some(service) = app.services.live.as_ref() else { return };
    if !app.live.started {
        app.live.started = true;
        app.live.name = service.name.clone().map(|n| live::clean_name(&n)).unwrap_or_default();
    }
    let now = ctx.input(|i| i.time);
    let target = target(app);
    // Leave a room whose document closed or went to the back.
    if app.live.room.as_ref().is_some_and(|r| target.as_ref().map(|(uid, _, _)| *uid) != Some(r.uid)) {
        leave(app);
    }
    if app.live.room.is_none()
        && let Some((uid, file, url)) = target
    {
        if app.live.name.is_empty()
            && let Some(s) = &app.home.session
        {
            // Signed in: the cursor carries the account's name.
            app.live.name = s.user.name.clone();
        }
        if app.live.name.is_empty() {
            if app.live.asking.is_none() {
                app.live.asking = Some(String::new());
            }
        } else if app.live.retry.is_none_or(|(u, at)| u != uid || now >= at) {
            join(app, uid, file, &url);
        }
    }
    // This person's edit goes out before others' come in, which rebuild the document.
    sync_local(app);
    let events = app.live.room.as_mut().map(|r| r.socket.poll()).unwrap_or_default();
    for e in events {
        match e {
            SocketEvent::Open => {
                let name = app.live.name.clone();
                let session = app.home.session.as_ref().map(|s| s.token.clone());
                if let Some(r) = app.live.room.as_mut() {
                    let token = if r.file.token.is_empty() { session.clone().unwrap_or_default() } else { r.file.token.clone() };
                    let hello = ToServer::Hello { file: r.file.id.clone(), token, name };
                    send(r, &hello);
                }
            }
            SocketEvent::Message(text) => match serde_json::from_str::<ToClient>(&text) {
                Ok(msg) => received(app, msg),
                Err(e) => log::warn!("live: a message not understood: {e}"),
            },
            SocketEvent::Closed(why) => {
                let uid = app.live.room.as_ref().map(|r| r.uid).unwrap_or_default();
                app.live.room = None;
                app.live.retry = Some((uid, now + RETRY_AFTER));
                log::info!("live: the room closed ({why})");
            }
        }
        ctx.request_repaint();
    }
    if !app.session.in_interaction() {
        let held = app.live.room.as_mut().map(|r| std::mem::take(&mut r.held)).unwrap_or_default();
        for msg in held {
            received(app, msg);
        }
    }
    send_pointer(app, now);
    chat_keys(app, ctx, now);
    autosave(app, now);
    if app.live.room.as_ref().is_some_and(|r| r.you.is_some()) {
        // Others' cursors move without input here.
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    name_dialog(app, ctx);
}

/// The active document's cloud file and room address, when it has them.
pub(crate) fn target(app: &VectorcraftApp) -> Option<(u64, CloudRef, String)> {
    let uid = app.session.active()?.uid;
    let file = app.cloud.docs.get(&uid)?.clone();
    // The rooms are the ones of the server people sign in to, which gets the session on joining.
    let base = app.cloud.live_url.clone().filter(|_| crate::cloud::on_own_server(app, &file))?;
    let url = format!("{}{LIVE_PATH}{}", base.trim_end_matches('/'), file.id);
    Some((uid, file, url))
}

fn join(app: &mut VectorcraftApp, uid: u64, file: CloudRef, url: &str) {
    let Some(service) = app.services.live.as_mut() else { return };
    let Some(socket) = (service.connect)(url) else {
        app.live.retry = Some((uid, f64::INFINITY));
        return;
    };
    app.live.retry = None;
    app.live.room = Some(Room {
        uid,
        file,
        socket,
        you: None,
        color: [242, 78, 30],
        edit: false,
        peers: Vec::new(),
        base: None,
        seq: 0,
        local: Value::Null,
        seen: None,
        in_flight: VecDeque::new(),
        next_patch: 1,
        held: Vec::new(),
        snapshots: Vec::new(),
        log: VecDeque::new(),
        images: HashMap::new(),
        sent_images: HashSet::new(),
    });
}

fn leave(app: &mut VectorcraftApp) {
    app.live.room = None;
    app.live.chat = None;
    app.live.chat_until = None;
    app.live.chat_sent.clear();
    app.live.cursor_sent = None;
}

fn send(room: &mut Room, msg: &ToServer) {
    if let Ok(text) = serde_json::to_string(msg) {
        room.socket.send(&text);
    }
}

fn received(app: &mut VectorcraftApp, msg: ToClient) {
    let interacting = app.session.in_interaction();
    let Some(room) = app.live.room.as_mut() else { return };
    match msg {
        ToClient::Welcome { you, color, edit, seq, state, images, peers } => {
            room.you = Some(you);
            room.color = color;
            room.edit = edit;
            room.peers = peers;
            take_images(room, images);
            match state {
                Some(state) => adopt(app, seq, state),
                None => init(app),
            }
        }
        ToClient::State { seq, state, images } => {
            take_images(room, images);
            adopt(app, seq, state);
        }
        ToClient::Patch { .. } if interacting => room.held.push(msg),
        ToClient::Patch { seq, from, id, patch, images, hash } => {
            take_images(room, images);
            let Some(base) = room.base.as_mut() else { return };
            if seq != room.seq + 1 {
                send(room, &ToServer::Resync);
                return;
            }
            live::apply(base, &patch);
            room.seq = seq;
            if live::hash(base) != hash {
                log::warn!("live: out of step with the room; asking for the document again");
                send(room, &ToServer::Resync);
                return;
            }
            if Some(from) == room.you {
                if room.in_flight.front().is_some_and(|(n, _)| *n == id) {
                    room.in_flight.pop_front();
                }
            } else {
                room.log.push_back((seq, patch));
                if room.log.len() > LOG_MAX {
                    room.log.pop_front();
                }
                // The room's document with this person's edits on their way on top.
                let mut local = base.clone();
                for (_, p) in &room.in_flight {
                    live::apply(&mut local, p);
                }
                room.local = local.clone();
                show(app, &local);
            }
        }
        ToClient::Joined { peer } => {
            room.peers.retain(|p| p.id != peer.id);
            room.peers.push(peer);
        }
        ToClient::Left { id } => room.peers.retain(|p| p.id != id),
        ToClient::Cursor { id, at } => {
            if let Some(p) = room.peers.iter_mut().find(|p| p.id == id) {
                p.cursor = at;
            }
        }
        ToClient::Chat { id, text } => {
            if let Some(p) = room.peers.iter_mut().find(|p| p.id == id) {
                p.chat = text;
            }
        }
        ToClient::Renamed { id, name } => {
            if let Some(p) = room.peers.iter_mut().find(|p| p.id == id) {
                p.name = name;
            }
        }
        ToClient::Error { message } => {
            let uid = room.uid;
            app.live.room = None;
            app.live.retry = Some((uid, f64::INFINITY));
            app.status(message);
        }
    }
}

fn take_images(room: &mut Room, images: Images) {
    for (key, img) in images {
        if let Some(bytes) = vectorcraft_format::base64_decode(&img.data) {
            room.sent_images.insert(key.clone());
            room.images.insert(key, (img.mime, Arc::new(bytes)));
        }
    }
}

/// Take the room's document as it is (joining a room, or after going out of step).
fn adopt(app: &mut VectorcraftApp, seq: u64, state: Value) {
    let Some(room) = app.live.room.as_mut() else { return };
    room.base = Some(state.clone());
    room.seq = seq;
    room.local = state.clone();
    room.in_flight.clear();
    room.log.clear();
    room.held.clear();
    show(app, &state);
}

/// Give a new room this document.
fn init(app: &mut VectorcraftApp) {
    let Some(doc) = app.live.room.as_ref().and_then(|r| doc_of(app, r.uid)).map(|d| d.doc.clone()) else { return };
    let Some(state) = value_of(&doc) else { return };
    let Some(room) = app.live.room.as_mut() else { return };
    let images = new_images(room, &doc, &state);
    send(room, &ToServer::Init { state: state.clone(), images });
    room.base = Some(state.clone());
    room.seq = 0;
    room.local = state;
    claim_ids(app);
    mark_seen(app);
}

/// The document as the room keeps it: without what is this person's own (the id counter, pattern
/// editing).
fn value_of(doc: &Document) -> Option<Value> {
    let mut v = serde_json::to_value(doc).ok()?;
    if let Value::Object(m) = &mut v {
        m.remove("next_id");
        m.remove("pattern_edit");
    }
    Some(v)
}

/// The images of `doc` the room doesn't have yet, which `state` uses.
fn new_images(room: &mut Room, doc: &Document, state: &Value) -> Images {
    let mut out = Images::new();
    if let Some(Value::Object(keys)) = state.get("images") {
        for key in keys.keys() {
            if room.sent_images.contains(key) {
                continue;
            }
            if let Some(blob) = doc.images.get(key) {
                out.insert(key.clone(), ImageData { mime: blob.mime.clone(), data: vectorcraft_format::base64_encode(&blob.bytes) });
                room.sent_images.insert(key.clone());
            }
        }
    }
    out
}

/// Show `state` as the active document, keeping the view, the selection that is still there and
/// this person's own parts.
fn show(app: &mut VectorcraftApp, state: &Value) {
    let Some(room) = app.live.room.as_ref() else { return };
    let uid = room.uid;
    let images = room.images.clone();
    let Some(st) = app.session.document_mut(uid) else { return };
    let mut v = state.clone();
    if let Value::Object(m) = &mut v {
        m.insert("next_id".into(), json!(st.doc.peek_next_id()));
    }
    let mut doc: Document = match serde_json::from_value(v) {
        Ok(d) => d,
        Err(e) => {
            log::warn!("live: the room's document doesn't read: {e}");
            return;
        }
    };
    for (key, blob) in doc.images.iter_mut() {
        if let Some(old) = st.doc.images.get(key) {
            blob.bytes = old.bytes.clone();
            blob.proxy = old.proxy.clone();
        } else if let Some((_, bytes)) = images.get(key) {
            blob.bytes = bytes.clone();
        }
    }
    doc.pattern_edit = st.doc.pattern_edit.clone();
    st.doc = Arc::new(doc);
    st.selection.prune(&st.doc);
    if st.active_layer.is_some_and(|l| st.doc.node(l).is_none()) {
        st.active_layer = None;
    }
    st.revision += 1;
    claim_ids(app);
    mark_seen(app);
}

/// New objects get ids from this person's range.
fn claim_ids(app: &mut VectorcraftApp) {
    let Some((uid, Some(you))) = app.live.room.as_ref().map(|r| (r.uid, r.you)) else { return };
    let start = u64::from(you) << ID_BITS;
    let Some(st) = app.session.document_mut(uid) else { return };
    if st.doc.id_block_next(start, start.saturating_add(1 << ID_BITS)) != st.doc.peek_next_id() {
        Arc::make_mut(&mut st.doc).claim_id_block(start, start.saturating_add(1 << ID_BITS));
    }
}

/// Note the active document as synced at the room's number now.
fn mark_seen(app: &mut VectorcraftApp) {
    let Some(uid) = app.live.room.as_ref().map(|r| r.uid) else { return };
    let Some(doc) = doc_of(app, uid).map(|d| d.doc.clone()) else { return };
    let Some(room) = app.live.room.as_mut() else { return };
    room.snapshots.push((Arc::downgrade(&doc), room.seq));
    if room.snapshots.len() > 512 {
        room.snapshots.retain(|(w, _)| w.strong_count() > 0);
    }
    room.seen = Some(doc);
}

/// Send this person's edit since the last sync, if any (not in the middle of a drag).
fn sync_local(app: &mut VectorcraftApp) {
    let Some(room) = app.live.room.as_ref().filter(|r| r.base.is_some()) else { return };
    let Some(st) = doc_of(app, room.uid) else { return };
    if st.interaction.is_some() || room.seen.as_ref().is_some_and(|s| Arc::ptr_eq(s, &st.doc)) {
        return;
    }
    let doc = st.doc.clone();
    let Some(mut now) = value_of(&doc) else { return };
    // Undo or redo went back to a document from before others' edits: those stay.
    let back_to = room.snapshots.iter().find(|(w, _)| w.upgrade().is_some_and(|d| Arc::ptr_eq(&d, &doc))).map(|(_, s)| *s);
    let mut redraw = false;
    if let Some(at) = back_to.filter(|s| *s < room.seq) {
        for (_, p) in room.log.iter().filter(|(s, _)| *s > at) {
            live::apply(&mut now, p);
        }
        redraw = true;
    }
    let Some(room) = app.live.room.as_mut() else { return };
    if !room.edit {
        // Watching only: what was changed here goes back to the room's document.
        let local = room.local.clone();
        show(app, &local);
        return;
    }
    if let Some(patch) = live::diff(&room.local, &now) {
        let images = new_images(room, &doc, &now);
        let id = room.next_patch;
        room.next_patch += 1;
        send(room, &ToServer::Patch { id, patch: patch.clone(), images });
        room.in_flight.push_back((id, patch));
        room.local = now.clone();
    }
    if redraw {
        show(app, &now);
    } else {
        claim_ids(app);
        mark_seen(app);
    }
}

/// The first editor in the room keeps the cloud file up to date.
fn autosave(app: &mut VectorcraftApp, now: f64) {
    let Some(room) = app.live.room.as_ref() else { return };
    let (Some(you), true) = (room.you, room.edit) else { return };
    if room.peers.iter().any(|p| p.edit && p.id < you) || now - app.live.last_autosave < AUTOSAVE_EVERY || app.cloud.busy() {
        return;
    }
    let Some(doc) = doc_of(app, room.uid).map(|d| d.doc.clone()) else { return };
    if app.live.autosaved.as_ref().and_then(Weak::upgrade).is_some_and(|d| Arc::ptr_eq(&d, &doc)) {
        return;
    }
    app.live.last_autosave = now;
    if app.session.active().is_some_and(|d| d.uid == room.uid) && crate::cloud::save(app, &json!({ "force": true, "quiet": true })).is_ok() {
        app.live.autosaved = Some(Arc::downgrade(&doc));
    }
}

/// Send the pointer when it moved (at most every [`CURSOR_EVERY`]).
fn send_pointer(app: &mut VectorcraftApp, now: f64) {
    let at = app.live.pointer.map(|(p, _)| [p.x, p.y]);
    if at == app.live.cursor_sent || now - app.live.cursor_at < CURSOR_EVERY {
        return;
    }
    let Some(room) = app.live.room.as_mut().filter(|r| r.you.is_some()) else { return };
    send(room, &ToServer::Cursor { at });
    app.live.cursor_sent = at;
    app.live.cursor_at = now;
}

/// `/` opens cursor chat; what is typed goes out as it is typed.
fn chat_keys(app: &mut VectorcraftApp, ctx: &egui::Context, now: f64) {
    let joined = app.live.room.as_ref().is_some_and(|r| r.you.is_some());
    if !joined {
        return;
    }
    if app.live.chat.is_none() && app.live.pointer.is_some() && !ctx.egui_wants_keyboard_input() {
        let slash = ctx.input(|i| {
            i.events.iter().any(|e| match e {
                egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } => {
                    !modifiers.command && !modifiers.alt && (*key == egui::Key::Slash || *physical_key == Some(egui::Key::Slash))
                }
                egui::Event::Text(t) => t == "/",
                _ => false,
            })
        });
        if slash {
            // The key is the chat's: no tool or shortcut gets it (nor the character it typed).
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    !matches!(
                        e,
                        egui::Event::Key { key: egui::Key::Slash, .. }
                            | egui::Event::Key { physical_key: Some(egui::Key::Slash), .. }
                            | egui::Event::Text(_)
                    )
                });
            });
            app.live.chat = Some(String::new());
            app.live.chat_until = None;
        }
    }
    if app.live.chat.is_none() && app.live.chat_until.is_some_and(|t| now >= t) {
        app.live.chat_until = None;
        app.live.chat_sent.clear();
        if let Some(room) = app.live.room.as_mut() {
            send(room, &ToServer::Chat { text: String::new() });
        }
    }
    let text = app.live.chat.clone().unwrap_or_else(|| if app.live.chat_until.is_some() { app.live.chat_sent.clone() } else { String::new() });
    if text != app.live.chat_sent {
        app.live.chat_sent.clone_from(&text);
        if let Some(room) = app.live.room.as_mut() {
            send(room, &ToServer::Chat { text });
        }
    }
}

/// The colour of a person.
fn color32(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// On the canvas, after the art: note the pointer, draw the others' cursors and chat, and this
/// person's chat box.
pub fn canvas(app: &mut VectorcraftApp, ui: &mut egui::Ui, painter: &egui::Painter, xf: &craft::behavior::CanvasView) {
    let joined = app.live.room.as_ref().is_some_and(|r| r.you.is_some());
    if !joined {
        app.live.pointer = None;
        return;
    }
    let hover = ui.input(|i| i.pointer.hover_pos()).filter(|p| xf.rect.contains(*p));
    app.live.pointer = match hover {
        Some(p) => Some((xf.to_doc(p), p)),
        // Typing a message keeps it where it was opened.
        None if app.live.chat.is_some() => app.live.pointer,
        None => None,
    };
    let Some(room) = app.live.room.as_ref() else { return };
    for p in &room.peers {
        let Some([x, y]) = p.cursor else { continue };
        let at = xf.to_screen(Point::new(x, y));
        if xf.rect.expand(40.0).contains(at) {
            paint_cursor(painter, at, color32(p.color), &p.name, &p.chat);
        }
    }
    let color = color32(room.color);
    let Some((_, at)) = app.live.pointer else { return };
    if app.live.chat.is_none() {
        if let Some(until) = app.live.chat_until.filter(|_| !app.live.chat_sent.is_empty()) {
            let fade = ((until - ui.input(|i| i.time)) / 1.0).clamp(0.0, 1.0) as f32;
            bubble(painter, at + vec2(14.0, 18.0), color.gamma_multiply(fade.max(0.3)), &app.live.chat_sent);
        }
        return;
    }
    let mut text = app.live.chat.clone().unwrap_or_default();
    let mut done = false;
    let mut close = false;
    egui::Area::new(egui::Id::unique("live-chat")).fixed_pos(at + vec2(14.0, 16.0)).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
        egui::Frame::new().fill(color).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
            ui.visuals_mut().override_text_color = Some(Color32::WHITE);
            ui.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
            ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
            ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
            ui.visuals_mut().selection.stroke = Stroke::NONE;
            let edit = egui::TextEdit::singleline(&mut text)
                .hint_text(egui::RichText::new(tl!("Say something")).color(Color32::from_white_alpha(170)))
                .desired_width(220.0)
                .char_limit(live::MAX_CHAT)
                .frame(egui::Frame::NONE);
            let resp = ui.add(edit);
            resp.request_focus();
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                done = true;
            }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
        });
    });
    let now = ui.input(|i| i.time);
    if close || (done && text.trim().is_empty()) {
        app.live.chat = None;
        app.live.chat_until = Some(now);
    } else if done {
        app.live.chat = None;
        app.live.chat_sent = live::clean_chat(&text);
        app.live.chat_until = Some(now + CHAT_STAYS);
        if let Some(room) = app.live.room.as_mut() {
            send(room, &ToServer::Chat { text: app.live.chat_sent.clone() });
        }
    } else {
        app.live.chat = Some(text);
    }
}

/// Someone's cursor: an arrow in their colour, their name, and what they are saying.
fn paint_cursor(p: &egui::Painter, at: Pos2, color: Color32, name: &str, chat: &str) {
    let arrow: Vec<Pos2> = [(0.0, 0.0), (0.0, 17.0), (4.6, 13.0), (12.0, 12.4)].iter().map(|(x, y)| at + vec2(*x, *y)).collect();
    p.add(Shape::convex_polygon(arrow, color, Stroke::new(1.5, Color32::WHITE)));
    let font = egui::FontId::proportional(12.0);
    let label = p.layout_no_wrap(name.to_string(), font, Color32::WHITE);
    let r = egui::Rect::from_min_size(at + vec2(12.0, 16.0), label.size() + vec2(12.0, 6.0));
    p.rect_filled(r, CornerRadius::same(4), color);
    p.galley(r.min + vec2(6.0, 3.0), label, Color32::WHITE);
    if !chat.is_empty() {
        bubble(p, pos2(r.left(), r.bottom() + 3.0), color, chat);
    }
}

/// A chat message in its bubble.
fn bubble(p: &egui::Painter, at: Pos2, color: Color32, text: &str) {
    let galley = p.layout(text.to_string(), egui::FontId::proportional(13.0), Color32::WHITE, 240.0);
    let r = egui::Rect::from_min_size(at, galley.size() + vec2(20.0, 12.0));
    p.rect_filled(r, CornerRadius { nw: 2, ne: 12, sw: 12, se: 12 }, color);
    p.galley(r.min + vec2(10.0, 6.0), galley, Color32::WHITE);
}

/// The people in the room, in the app bar left of Share (right-to-left layout): this person
/// first, whose circle renames them.
pub fn avatars(app: &mut VectorcraftApp, ui: &mut egui::Ui) {
    let Some(room) = app.live.room.as_ref().filter(|r| r.you.is_some()) else { return };
    let mut people: Vec<(String, [u8; 3], bool)> = room.peers.iter().rev().take(6).map(|p| (p.name.clone(), p.color, false)).collect();
    people.push((app.live.name.clone(), room.color, true));
    let extra = room.peers.len().saturating_sub(6);
    ui.add_space(6.0);
    if extra > 0 {
        let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), egui::Sense::hover());
        let v = ui.visuals();
        let (fill, text) = (v.widgets.inactive.bg_fill, v.text_color());
        ui.painter().circle_filled(r.center(), 12.0, fill);
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("+{extra}"), egui::FontId::proportional(11.0), text);
    }
    for (name, color, me) in people {
        let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), if me { egui::Sense::click() } else { egui::Sense::hover() });
        ui.painter().circle(r.center(), 12.0, color32(color), Stroke::new(2.0, ui.visuals().panel_fill));
        let initial: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, initial, egui::FontId::proportional(12.0), Color32::WHITE);
        let tip = if me { format!("{name} · {}", tl!("You (click to change your name)")) } else { name };
        if resp.on_hover_text(tip).clicked() && me {
            app.live.asking = Some(app.live.name.clone());
        }
        ui.add_space(-6.0);
    }
}

/// Asks for the name shown with this person's cursor (before joining, or to change it).
fn name_dialog(app: &mut VectorcraftApp, ctx: &egui::Context) {
    let Some(mut text) = app.live.asking.clone() else { return };
    // After a dialog that is open (Share): a modal under it would take its clicks.
    let host_modal = app.dialogs().is_some_and(|d| d.with(|h| h.shows_modal()));
    if host_modal || crate::dialogs::cloud_share::is_open(ctx) || crate::dialogs::cloud_files::is_open(ctx) {
        return;
    }
    let mut chosen = None;
    let can_cancel = !app.live.name.is_empty();
    let modal = egui::Modal::new(egui::Id::unique("live-name")).show(ctx, |ui| {
        ui.set_width(300.0);
        ui.heading(tl!("What's your name?"));
        ui.label(tl!("Others see it next to your cursor"));
        ui.add_space(6.0);
        let resp = ui.add(egui::TextEdit::singleline(&mut text).char_limit(live::MAX_NAME).desired_width(f32::INFINITY));
        resp.request_focus();
        let name = live::clean_name(&text);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let ok = ui.add_enabled(!name.is_empty(), egui::Button::new(tl!("Join the file")));
            if (ok.clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter))) && !name.is_empty() {
                chosen = Some(name);
            }
            if can_cancel && ui.button(tl!("Cancel")).clicked() {
                chosen = Some(app.live.name.clone());
            }
        });
    });
    if modal.should_close() && can_cancel && chosen.is_none() {
        chosen = Some(app.live.name.clone());
    }
    match chosen {
        Some(name) => {
            app.live.asking = None;
            if name != app.live.name {
                app.live.name.clone_from(&name);
                if let Some(s) = app.services.live.as_mut() {
                    (s.save_name)(&name);
                }
                if let Some(room) = app.live.room.as_mut() {
                    send(room, &ToServer::Name { name });
                }
            }
        }
        None => app.live.asking = Some(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_survives_the_trip_through_the_room() {
        let mut doc = Document::new(100.0, 100.0);
        let id = doc.alloc_id();
        let layer = doc.layers.first().map(|l| l.id);
        let mut node = vectorcraft_doc::Node::group(id, vec![]);
        node.name = Some("box".into());
        doc.children_mut(layer).unwrap().push(Arc::new(node));
        let v = value_of(&doc).unwrap();
        let mut back = v.clone();
        if let Value::Object(m) = &mut back {
            m.insert("next_id".into(), json!(doc.peek_next_id()));
        }
        let read: Document = serde_json::from_value(back).unwrap();
        assert_eq!(value_of(&read).unwrap(), v);
        assert!(read.node(id).is_some());
    }
}
