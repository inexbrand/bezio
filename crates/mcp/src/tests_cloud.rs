//! The cloud tools against a scripted HTTP server on a loopback port: what they send (session
//! header, paths, bodies) and how they read answers and refusals. The real server is exercised end
//! to end in `apps/vectorcraft-cli/tests/it/cloud_mcp.rs`.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;

use serde_json::{Value, json};

use super::*;
use crate::{Headless, Server};

/// One request the fake server saw.
#[derive(Debug)]
struct Seen {
    line: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// A server answering each connection with the next of `replies` (raw HTTP), reporting what it got.
fn fake(replies: Vec<Vec<u8>>) -> (String, mpsc::Receiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for reply in replies {
            let Ok((stream, _)) = listener.accept() else { return };
            let mut r = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            let mut headers = vec![];
            loop {
                let mut h = String::new();
                r.read_line(&mut h).unwrap();
                let h = h.trim_end().to_string();
                if h.is_empty() {
                    break;
                }
                let (k, v) = h.split_once(':').unwrap();
                headers.push((k.trim().to_string(), v.trim().to_string()));
            }
            let len: usize = headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("content-length")).map_or(0, |(_, v)| v.parse().unwrap());
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let mut w = stream;
            w.write_all(&reply).unwrap();
            let _ = tx.send(Seen { line: line.trim_end().to_string(), headers, body });
        }
    });
    (url, rx)
}

fn ok_json(status: u16, v: &Value) -> Vec<u8> {
    let body = v.to_string();
    format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

fn text(r: &ToolResult) -> String {
    r.content[0]["text"].as_str().unwrap().to_string()
}

fn payload(r: &ToolResult) -> Value {
    assert!(!r.is_error, "{}", text(r));
    serde_json::from_str(&text(r)).unwrap()
}

const ID: &str = "0123456789abcdef0123456789abcdef";
const TEAM_ID: &str = "fedcba9876543210fedcba9876543210";

fn user() -> Value {
    json!({"id": "u1", "name": "Ada Agent", "email": "ada@example.com", "color": 2})
}

fn meta(version: u64) -> Value {
    json!({"id": ID, "name": "Poster.vectorcraft", "size": 10, "version": version, "updated": 1, "access": "owner"})
}

#[test]
fn every_tool_needs_a_session_except_status_and_community() {
    let mut cloud = Cloud::new("http://127.0.0.1:9");
    let mut b = Headless::with_document();
    let args = json!({"team": TEAM_ID, "name": "x", "email": "a@b.co", "id": ID, "public": true, "project": "drafts", "view": "recent"});
    for name in TOOLS.iter().filter(|n| !matches!(**n, "cloud_status" | "cloud_sign_in" | "cloud_sign_out")) {
        let a: Map<String, Value> = args
            .as_object()
            .unwrap()
            .iter()
            .filter(|(k, _)| definitions().iter().any(|d| d["name"] == *name && d["inputSchema"]["properties"].get(k.as_str()).is_some()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let r = cloud.call(&mut b, name, &Value::Object(a));
        assert!(r.is_error, "{name}");
        assert!(text(&r).contains("sign in first with cloud_sign_in"), "{name}: {}", text(&r));
    }
    // Signed out, signing out is a no-op; status says where and that nobody is signed in.
    assert_eq!(payload(&cloud.call(&mut b, "cloud_sign_out", &json!({})))["signedIn"], false);
    let st = payload(&cloud.call(&mut b, "cloud_status", &json!({})));
    assert_eq!((st["server"].clone(), st["signedIn"].clone(), st["reachable"].clone()), (json!("http://127.0.0.1:9"), json!(false), json!(false)));
}

#[test]
fn arguments_are_checked_before_anything_is_sent() {
    let mut cloud = Cloud::new("http://127.0.0.1:9").with_session("tok").unwrap();
    let mut b = Headless::with_document();
    for (name, args, why) in [
        ("cloud_sign_in", json!({"email": "nope", "password": "longenough"}), "email"),
        ("cloud_sign_in", json!({"email": "a@b.co", "password": "short"}), "8 to 256"),
        ("cloud_sign_in", json!({"email": "a@b.co"}), "password"),
        ("open_cloud_file", json!({"id": "../../etc/passwd"}), "isn't a file id"),
        ("trash_file", json!({"id": 7}), "missing string"),
        ("publish_file", json!({"id": ID}), "public"),
        ("publish_file", json!({"id": ID, "public": "yes"}), "true or false"),
        ("create_team", json!({"name": "  "}), "missing string argument `name`"),
        ("create_team", json!({"name": "T", "slug": "Not A Slug"}), "team address"),
        ("invite_member", json!({"team": TEAM_ID, "email": "a@b.co", "role": "owner"}), "editor or viewer"),
        ("list_files", json!({"view": "everything"}), "unknown view"),
        ("list_files", json!({"view": "project"}), "needs `project`"),
        ("list_files", json!({"query": "q".repeat(300)}), "longer"),
        ("move_file", json!({"id": ID}), "project"),
        ("save_to_cloud", json!({"new": "yes"}), "true or false"),
    ] {
        let r = cloud.call(&mut b, name, &args);
        assert!(r.is_error && text(&r).contains(why), "{name} {args}: {}", text(&r));
    }
    // A password never shows in what comes back, even when sign-in fails.
    let r = cloud.call(&mut b, "cloud_sign_in", &json!({"email": "a@b.co", "password": "hunter2-secret"}));
    assert!(r.is_error && !text(&r).contains("hunter2"), "{}", text(&r));
    assert!(Cloud::new("x").with_session("a\r\nb").is_err());
    assert!(Cloud::new("x").with_session("  ").is_err());
}

#[test]
fn sign_in_keeps_the_session_and_sends_it_on_every_request() {
    let (url, seen) = fake(vec![
        ok_json(200, &json!({"token": "sess-1", "user": user()})),
        ok_json(200, &json!([{"id": TEAM_ID, "name": "Studio", "slug": "studio", "role": "owner", "members": [], "invites": [], "projects": []}])),
        ok_json(200, &json!([])),
        HTTP_204.to_vec(),
    ]);
    let mut cloud = Cloud::new(&url);
    let mut b = Headless::with_document();
    let r = payload(&cloud.call(&mut b, "cloud_sign_in", &json!({"email": " Ada@Example.com ", "password": "correct horse"})));
    assert_eq!(r["user"]["name"], "Ada Agent");
    assert!(!r.to_string().contains("sess-1"), "the token isn't handed out");
    let req = seen.recv().unwrap();
    assert_eq!(req.line, "POST /api/auth/signin HTTP/1.1");
    let body: Value = serde_json::from_slice(&req.body).unwrap();
    assert_eq!(body, json!({"email": "ada@example.com", "password": "correct horse"}));
    assert!(cloud.signed_in());

    // A team by its address resolves to its id, then lists its projects.
    let r = payload(&cloud.call(&mut b, "list_projects", &json!({"team": "studio"})));
    assert_eq!(r, json!([]));
    let teams = seen.recv().unwrap();
    assert_eq!((teams.line.as_str(), teams.header(SESSION_HEADER)), ("GET /api/teams HTTP/1.1", Some("sess-1")));
    let projects = seen.recv().unwrap();
    assert_eq!(projects.line, format!("GET /api/teams/{TEAM_ID}/projects HTTP/1.1"));
    assert_eq!(projects.header(SESSION_HEADER), Some("sess-1"));

    assert_eq!(payload(&cloud.call(&mut b, "cloud_sign_out", &json!({})))["signedIn"], false);
    let out = seen.recv().unwrap();
    assert_eq!((out.line.as_str(), out.header(SESSION_HEADER)), ("POST /api/auth/signout HTTP/1.1", Some("sess-1")));
    assert!(!cloud.signed_in());
}

const HTTP_204: &[u8] = b"HTTP/1.1 204 No Content\r\n\r\n";

#[test]
fn a_refused_session_is_forgotten_and_named() {
    let (url, _seen) = fake(vec![ok_json(401, &json!({"error": "Sign in again"}))]);
    let mut cloud = Cloud::new(&url).with_session("old").unwrap();
    let r = cloud.call(&mut Headless::with_document(), "list_teams", &json!({}));
    assert!(r.is_error);
    assert!(text(&r).contains("sign in first with cloud_sign_in") && text(&r).contains("Sign in again (HTTP 401)"), "{}", text(&r));
    assert!(!cloud.signed_in());
}

#[test]
fn files_list_by_view_with_the_query_encoded() {
    let entry = json!({"meta": meta(3), "owner": {"id": "u1", "name": "Ada Agent", "color": 2}, "viewed": 0, "public": false, "thumb": true});
    let (url, seen) = fake(vec![ok_json(200, &json!([entry])), ok_json(200, &json!([])), ok_json(200, &json!([]))]);
    let mut cloud = Cloud::new(&url).with_session("s").unwrap();
    let mut b = Headless::with_document();
    let r = payload(&cloud.call(&mut b, "list_files", &json!({"view": "drafts", "query": "афиша 2026&x"})));
    assert_eq!((r["count"].clone(), r["files"][0]["meta"]["id"].clone()), (json!(1), json!(ID)));
    assert_eq!(seen.recv().unwrap().line, "GET /api/me/files?view=drafts&q=%D0%B0%D1%84%D0%B8%D1%88%D0%B0%202026%26x HTTP/1.1");
    payload(&cloud.call(&mut b, "list_files", &json!({"view": "project", "project": ID})));
    assert_eq!(seen.recv().unwrap().line, format!("GET /api/me/files?view=project%3A{ID}&q= HTTP/1.1"));
    // Community works signed out.
    let mut anon = Cloud::new(&url);
    payload(&anon.call(&mut b, "list_files", &json!({"view": "community"})));
    let c = seen.recv().unwrap();
    assert_eq!((c.line.as_str(), c.header(SESSION_HEADER)), ("GET /api/community?q= HTTP/1.1", None));
}

#[test]
fn open_then_save_sends_a_new_version_and_a_stale_save_explains_itself() {
    // A document to download: what the headless session serializes.
    let mut src = Headless::with_document();
    src.call("engine.execute", json!({"command": "shape.rectangle", "params": {"x": 10, "y": 10, "width": 50, "height": 30}})).unwrap();
    let doc = src.call("engine.execute", json!({"command": "document.serialize", "params": {"format": "bezio"}})).unwrap();
    let bytes = vectorcraft_format::base64_decode(doc["dataBase64"].as_str().unwrap()).unwrap();
    let mut download = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nX-File-Meta: {}\r\nContent-Length: {}\r\n\r\n",
        encode_header(&meta(4).to_string()),
        bytes.len()
    )
    .into_bytes();
    download.extend_from_slice(&bytes);
    let (url, seen) = fake(vec![
        download,
        ok_json(200, &meta(5)),
        HTTP_204.to_vec(),
        ok_json(409, &json!({"error": "the file was changed in the cloud since you opened it", "version": 7})),
    ]);
    let mut cloud = Cloud::new(&url).with_session("s").unwrap();
    let mut b = Headless::with_document();
    let r = payload(&cloud.call(&mut b, "open_cloud_file", &json!({"id": ID})));
    assert_eq!(r["file"]["version"], 4);
    assert_eq!(seen.recv().unwrap().line, format!("GET /api/files/{ID} HTTP/1.1"));
    // The downloaded document is the active one: the source's layers and rectangle.
    let ids = |v: &Value| v["layers"].to_string().matches("\"id\"").count();
    let inspect = b.call("document.inspect", json!({})).unwrap();
    let source = src.call("document.inspect", json!({})).unwrap();
    assert_eq!(ids(&inspect), ids(&source), "{inspect}");
    assert!(ids(&inspect) >= 2, "a layer and the rectangle: {inspect}");

    let r = payload(&cloud.call(&mut b, "save_to_cloud", &json!({})));
    assert_eq!((r["result"].clone(), r["file"]["version"].clone(), r["thumbnail"].clone()), (json!("saved"), json!(5), json!(true)));
    let put = seen.recv().unwrap();
    assert_eq!(
        (put.line.as_str(), put.header(BASE_VERSION_HEADER), put.header(SESSION_HEADER)),
        (format!("PUT /api/files/{ID} HTTP/1.1").as_str(), Some("4"), Some("s"))
    );
    assert!(!put.body.is_empty());
    let thumb = seen.recv().unwrap();
    assert_eq!(thumb.line, format!("PUT /api/files/{ID}/thumb HTTP/1.1"));
    assert!(thumb.body.starts_with(b"\x89PNG"));

    let r = cloud.call(&mut b, "save_to_cloud", &json!({}));
    assert!(r.is_error && text(&r).contains("version 7") && text(&r).contains("new: true"), "{}", text(&r));
    assert_eq!(seen.recv().unwrap().header(BASE_VERSION_HEADER), Some("5"));
}

#[test]
fn a_new_document_uploads_into_a_project_with_its_name() {
    let (url, seen) = fake(vec![ok_json(201, &json!({"meta": meta(1), "token": "owner-token"})), HTTP_204.to_vec()]);
    let mut cloud = Cloud::new(&url).with_session("s").unwrap();
    let mut b = Headless::with_document();
    let r = payload(&cloud.call(&mut b, "save_to_cloud", &json!({"project": ID, "name": "Афиша"})));
    assert_eq!(r["result"], "uploaded");
    assert!(!r.to_string().contains("owner-token"));
    let up = seen.recv().unwrap();
    assert_eq!(up.line, "POST /api/files HTTP/1.1");
    assert_eq!(up.header(PROJECT_HEADER), Some(ID));
    assert_eq!(up.header(FILE_NAME_HEADER).and_then(decode_header).as_deref(), Some("Афиша.bezio"));
    let st = payload(&cloud.call(&mut b, "cloud_status", &json!({})));
    assert_eq!(st["file"]["id"], ID);
}

#[test]
fn junk_answers_are_errors_not_panics() {
    let replies = vec![
        b"garbage".to_vec(),
        b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nnull".to_vec(),
        b"HTTP/1.1 200 OK\r\nContent-Length: 99999999999\r\n\r\n".to_vec(),
        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}".to_vec(),
        b"HTTP/1.1 500 Oops\r\nContent-Length: 3\r\n\r\n<x>".to_vec(),
    ];
    let n = replies.len();
    let (url, _seen) = fake(replies);
    let mut cloud = Cloud::new(&url).with_session("s").unwrap();
    let mut b = Headless::with_document();
    for name in ["list_teams", "list_teams", "cloud_me", "open_cloud_file", "list_teams"].iter().take(n) {
        let args = if *name == "open_cloud_file" { json!({"id": ID}) } else { json!({}) };
        let r = cloud.call(&mut b, name, &args);
        assert!(r.is_error, "{name}: {}", text(&r));
    }
}

#[test]
fn the_server_routes_cloud_tools_to_its_session() {
    let mut s = Server::new(Box::new(Headless::with_document())).with_cloud(Cloud::new("http://127.0.0.1:9"));
    let r = s.handle(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "list_teams", "arguments": {}}})).unwrap();
    assert_eq!(r["result"]["isError"], true);
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("sign in first"));
    let tools = crate::tool_definitions();
    for name in TOOLS {
        let t = tools.iter().find(|t| t["name"] == *name).unwrap_or_else(|| panic!("{name} listed"));
        assert_eq!(t["annotations"]["openWorldHint"], true, "{name}");
    }
    // Without the server, the plain tool entry point says where they run.
    let r = crate::call_tool(&mut Headless::with_document(), "list_teams", &json!({}));
    assert!(r.is_error && text(&r).contains("through the MCP server"));
    assert_eq!(s.cloud().server(), "http://127.0.0.1:9");
}

#[test]
fn the_address_comes_from_the_flag_and_must_be_http() {
    assert_eq!(Cloud::from_env(Some("http://10.0.0.5:47910/")).unwrap().server(), "http://10.0.0.5:47910");
    assert!(Cloud::from_env(Some("https://bezio.app")).unwrap_err().contains("http:// only"));
    assert!(Cloud::from_env(Some("nonsense")).is_err());
}
