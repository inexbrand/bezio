//! Live rooms: everyone with a file open from the cloud joins its room over a WebSocket, sees the
//! others' cursors and cursor chat, and gets every edit in the order the room applied them
//! (protocol: [`vectorcraft_cloud::live`]).
//!
//! A room keeps its document in memory while anyone is in it; saving to the cloud stays the apps'
//! job. A connection is a thread reading its messages; what goes out to it is written under its
//! own lock.

use std::collections::HashMap;
use std::io::{BufReader, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use vectorcraft_cloud::live::{self, Images, LIVE_PATH, MAX_MESSAGE, Peer, ToClient, ToServer};

use crate::store::Store;
use crate::ws;

/// The rooms of a server.
pub struct Live {
    store: Arc<Store>,
    rooms: Mutex<HashMap<String, Room>>,
    next_peer: AtomicU32,
}

#[derive(Default)]
struct Room {
    state: Option<serde_json::Value>,
    images: Images,
    seq: u64,
    peers: Vec<Conn>,
}

struct Conn {
    peer: Peer,
    out: Arc<Mutex<TcpStream>>,
}

/// Cursor colours, one per person in turn.
const COLORS: [[u8; 3]; 10] = [
    [242, 78, 30],
    [13, 153, 255],
    [20, 174, 92],
    [151, 71, 255],
    [255, 159, 10],
    [230, 46, 140],
    [0, 181, 181],
    [196, 120, 64],
    [99, 102, 241],
    [132, 204, 22],
];

/// How long a new connection has to say who it is.
const HELLO_WAIT: Duration = Duration::from_secs(15);
/// How long a write to a connection may take before it is given up on.
const WRITE_WAIT: Duration = Duration::from_secs(10);

impl Live {
    pub fn new(store: Arc<Store>) -> Arc<Live> {
        Arc::new(Live { store, rooms: Mutex::default(), next_peer: AtomicU32::new(1) })
    }

    /// Answer connections on `listener` until it fails.
    pub fn serve(self: Arc<Self>, listener: TcpListener) {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let live = Arc::clone(&self);
            std::thread::spawn(move || {
                if let Err(e) = live.connection(stream) {
                    log::debug!("live connection ended: {e}");
                }
            });
        }
    }

    fn rooms(&self) -> MutexGuard<'_, HashMap<String, Room>> {
        self.rooms.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn connection(&self, stream: TcpStream) -> std::io::Result<()> {
        let _ = stream.set_nodelay(true); // Only latency: cursors move sooner without Nagle.
        stream.set_write_timeout(Some(WRITE_WAIT))?;
        let mut writer = stream.try_clone()?;
        let mut reader = BufReader::new(stream.try_clone()?);
        let opening = ws::accept(&mut reader, &mut writer)?;
        let Some(file) = opening.path.strip_prefix(LIVE_PATH).map(str::to_string) else {
            let _ = ws::send_close(&mut writer); // Closing anyway.
            return Ok(());
        };
        stream.set_read_timeout(Some(HELLO_WAIT))?;
        let ws::Message::Text(hello) = ws::read(&mut reader, 64 << 10)? else { return Ok(()) };
        stream.set_read_timeout(None)?;
        let Ok(ToServer::Hello { file: named, token, name }) = serde_json::from_str::<ToServer>(&hello) else { return Ok(()) };
        let access = match self.store.meta(&file, &token) {
            Ok(meta) if named == file => meta.access,
            _ => {
                send(&mut writer, &ToClient::Error { message: "This link doesn't open the file any more.".into() });
                let _ = ws::send_close(&mut writer); // Closing anyway.
                return Ok(());
            }
        };
        let id = self.next_peer.fetch_add(1, Ordering::Relaxed);
        let peer = Peer {
            id,
            name: live::clean_name(&name),
            color: COLORS[(id as usize).wrapping_sub(1) % COLORS.len()],
            edit: access.can_edit(),
            cursor: None,
            chat: String::new(),
        };
        let out = Arc::new(Mutex::new(writer));
        {
            let mut rooms = self.rooms();
            let room = rooms.entry(file.clone()).or_default();
            let welcome = ToClient::Welcome {
                you: id,
                color: peer.color,
                edit: peer.edit,
                seq: room.seq,
                state: room.state.clone(),
                images: room.images.clone(),
                peers: room.peers.iter().map(|c| c.peer.clone()).collect(),
            };
            send(&mut lock(&out), &welcome);
            room.broadcast(&ToClient::Joined { peer: peer.clone() }, Some(id));
            room.peers.push(Conn { peer, out: Arc::clone(&out) });
            log::info!("{} joined the room of {file} ({} in it)", name, room.peers.len());
        }
        let ended = self.read_messages(&file, id, &mut reader, &out);
        let mut rooms = self.rooms();
        if let Some(room) = rooms.get_mut(&file) {
            room.peers.retain(|c| c.peer.id != id);
            room.broadcast(&ToClient::Left { id }, None);
            if room.peers.is_empty() {
                rooms.remove(&file);
            }
        }
        ended
    }

    fn read_messages(&self, file: &str, id: u32, reader: &mut BufReader<TcpStream>, out: &Arc<Mutex<TcpStream>>) -> std::io::Result<()> {
        loop {
            let text = match ws::read(reader, MAX_MESSAGE)? {
                ws::Message::Text(t) => t,
                ws::Message::Ping(p) => {
                    ws::send_pong(&mut *lock(out), &p)?;
                    continue;
                }
                ws::Message::Close => {
                    let _ = ws::send_close(&mut *lock(out)); // The other side is going anyway.
                    return Ok(());
                }
                _ => continue,
            };
            let Ok(msg) = serde_json::from_str::<ToServer>(&text) else { continue };
            let mut rooms = self.rooms();
            let Some(room) = rooms.get_mut(file) else { return Ok(()) };
            room.handle(id, msg, out);
        }
    }
}

impl Room {
    fn handle(&mut self, id: u32, msg: ToServer, out: &Arc<Mutex<TcpStream>>) {
        let Some(me) = self.peers.iter_mut().find(|c| c.peer.id == id) else { return };
        match msg {
            ToServer::Hello { .. } => {}
            ToServer::Init { state, images } => {
                if self.state.is_none() {
                    self.state = Some(state);
                    self.images = images;
                } else {
                    self.send_state(out);
                }
            }
            ToServer::Patch { id: patch_id, patch, images } => {
                let edit = me.peer.edit;
                let Some(state) = self.state.as_mut().filter(|_| edit) else { return };
                live::apply(state, &patch);
                let hash = live::hash(state);
                self.seq += 1;
                self.images.extend(images.clone());
                self.broadcast(&ToClient::Patch { seq: self.seq, from: id, id: patch_id, patch, images, hash }, None);
            }
            ToServer::Cursor { at } => {
                let at = at.filter(|p| p.iter().all(|v| v.is_finite()));
                me.peer.cursor = at;
                self.broadcast(&ToClient::Cursor { id, at }, Some(id));
            }
            ToServer::Chat { text } => {
                let text = live::clean_chat(&text);
                me.peer.chat.clone_from(&text);
                self.broadcast(&ToClient::Chat { id, text }, Some(id));
            }
            ToServer::Name { name } => {
                let name = live::clean_name(&name);
                me.peer.name.clone_from(&name);
                self.broadcast(&ToClient::Renamed { id, name }, Some(id));
            }
            ToServer::Resync => self.send_state(out),
        }
    }

    fn send_state(&self, out: &Arc<Mutex<TcpStream>>) {
        if let Some(state) = &self.state {
            send(&mut lock(out), &ToClient::State { seq: self.seq, state: state.clone(), images: self.images.clone() });
        }
    }

    /// Send `msg` to everyone in the room but `except`.
    fn broadcast(&self, msg: &ToClient, except: Option<u32>) {
        let Ok(text) = serde_json::to_string(msg) else { return };
        for c in self.peers.iter().filter(|c| Some(c.peer.id) != except) {
            let mut w = lock(&c.out);
            if ws::send_text(&mut *w, &text).is_err() {
                // A connection that can't take more is dropped; its reader then leaves the room.
                let _ = w.shutdown(std::net::Shutdown::Both);
            }
        }
    }
}

fn lock(out: &Arc<Mutex<TcpStream>>) -> MutexGuard<'_, TcpStream> {
    out.lock().unwrap_or_else(|e| e.into_inner())
}

fn send(w: &mut TcpStream, msg: &ToClient) {
    if let Ok(text) = serde_json::to_string(msg) {
        // A failed write shows as the reader's error next.
        let _ = ws::send_text(w, &text);
        let _ = w.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;

    /// A client: handshake, then masked text frames out, plain frames in.
    struct Client(TcpStream);

    impl Client {
        fn connect(addr: std::net::SocketAddr, file: &str) -> Client {
            let mut s = TcpStream::connect(addr).unwrap();
            write!(s, "GET /live/{file} HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n").unwrap();
            let mut head = Vec::new();
            let mut b = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                s.read_exact(&mut b).unwrap();
                head.push(b[0]);
            }
            assert!(String::from_utf8_lossy(&head).starts_with("HTTP/1.1 101"));
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            Client(s)
        }
        fn send(&mut self, msg: &ToServer) {
            let text = serde_json::to_vec(msg).unwrap();
            let mask = [1u8, 2, 3, 4];
            let mut frame = vec![0x81];
            assert!(text.len() < 65536);
            if text.len() < 126 {
                frame.push(0x80 | text.len() as u8);
            } else {
                frame.push(0x80 | 126);
                frame.extend_from_slice(&(text.len() as u16).to_be_bytes());
            }
            frame.extend_from_slice(&mask);
            frame.extend(text.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
            self.0.write_all(&frame).unwrap();
        }
        fn recv(&mut self) -> ToClient {
            match ws::read(&mut self.0, MAX_MESSAGE).unwrap() {
                ws::Message::Text(t) => serde_json::from_str(&t).unwrap(),
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn a_room_shares_edits_cursors_and_chat() {
        let dir = std::env::temp_dir().join(format!("vc-live-{}", std::process::id()));
        let store = Arc::new(Store::open(&dir, 1 << 20).unwrap());
        let up = store.upload("a.vectorcraft", b"{}").unwrap();
        let view = store.create_link(&up.meta.id, &up.token, vectorcraft_cloud::Access::View).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let live = Live::new(store);
        std::thread::spawn(move || live.serve(listener));
        let file = up.meta.id.clone();

        let mut a = Client::connect(addr, &file);
        a.send(&ToServer::Hello { file: file.clone(), token: up.token.clone(), name: "Ann".into() });
        let ToClient::Welcome { you: ann, edit: true, state: None, .. } = a.recv() else { panic!() };
        let doc = serde_json::json!({"layers": [{"id": 1, "children": []}]});
        a.send(&ToServer::Init { state: doc.clone(), images: Images::new() });

        let mut b = Client::connect(addr, &file);
        b.send(&ToServer::Hello { file: file.clone(), token: view.token.clone(), name: "Bob".into() });
        let ToClient::Welcome { you: bob, edit: false, state: Some(state), peers, .. } = b.recv() else { panic!() };
        assert_eq!((state, peers.len()), (doc.clone(), 1));
        let ToClient::Joined { peer } = a.recv() else { panic!() };
        assert_eq!((peer.id, peer.name.as_str()), (bob, "Bob"));

        let new = serde_json::json!({"layers": [{"id": 1, "children": [{"id": 5}]}]});
        a.send(&ToServer::Patch { id: 1, patch: live::diff(&doc, &new).unwrap(), images: Images::new() });
        for c in [&mut a, &mut b] {
            let ToClient::Patch { seq: 1, from, id: 1, patch, hash, .. } = c.recv() else { panic!() };
            let mut got = doc.clone();
            live::apply(&mut got, &patch);
            assert_eq!((from, got.clone(), hash), (ann, new.clone(), live::hash(&new)));
        }
        // A view-only person's edits are ignored; their cursor and chat go to the others.
        b.send(&ToServer::Patch { id: 1, patch: serde_json::json!({"=": {}}), images: Images::new() });
        b.send(&ToServer::Cursor { at: Some([10.0, 20.0]) });
        b.send(&ToServer::Chat { text: "hi\n".into() });
        assert_eq!(a.recv(), ToClient::Cursor { id: bob, at: Some([10.0, 20.0]) });
        assert_eq!(a.recv(), ToClient::Chat { id: bob, text: "hi".into() });
        drop(b);
        assert_eq!(a.recv(), ToClient::Left { id: bob });

        // A wrong token gets an error.
        let mut c = Client::connect(addr, &file);
        c.send(&ToServer::Hello { file: file.clone(), token: "0".repeat(32), name: "Eve".into() });
        assert!(matches!(c.recv(), ToClient::Error { .. }));
        let _ = std::fs::remove_dir_all(dir);
    }
}
