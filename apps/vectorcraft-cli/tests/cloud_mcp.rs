//! The MCP server's Bezio cloud tools end to end: a real `bezio-server` on a loopback port,
//! the built `bezio-cli mcp --headless --cloud URL` on stdio, and an agent's session —
//! sign in, make a team and a project, draw, save, find, reopen, save a new version, trash,
//! restore, publish, move, sign out.
// Integration tests: unwrapping and panicking on failure is fine here, unlike in shipped code (AGENTS.md › Robustness).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;

use serde_json::{Value, json};
use vectorcraft_cloud::account::SignUp;
use vectorcraft_server::{http, store::Store};

const BIN: &str = env!("CARGO_BIN_EXE_bezio-cli");

/// A cloud server in this process, with one person signed up; its base URL.
fn server() -> String {
    let dir = vectorcraft_testkit::temp_dir("cli-cloud-mcp").join("data");
    let _ = std::fs::remove_dir_all(&dir);
    // Few password rounds: a debug build would spend seconds on the real count.
    let store = Store::open_with(&dir, 64 << 20, 1000).unwrap();
    store.accounts.sign_up(&SignUp { name: "Ada Agent".into(), email: "ada@example.com".into(), password: "correct horse".into() }).unwrap();
    // A free port, then the server on it.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let addr = format!("127.0.0.1:{port}");
    let srv = tiny_http::Server::http(&addr).unwrap();
    std::thread::spawn(move || http::serve(srv, Arc::new(store), http::Site::default(), 2));
    format!("http://{addr}")
}

struct Mcp {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next: u64,
}

impl Mcp {
    fn spawn(cloud: &str) -> Self {
        let mut child = Command::new(BIN)
            .args(["mcp", "--headless", "--cloud", cloud])
            .env_remove("BEZIO_SESSION")
            .env_remove("BEZIO_CLOUD_URL")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn bezio-cli");
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Self { child, stdin, stdout, next: 1 }
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        writeln!(self.stdin, "{}", json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).unwrap();
        self.stdin.flush().unwrap();
        let mut line = String::new();
        assert!(self.stdout.read_line(&mut line).unwrap() > 0, "server closed stdout");
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["id"], id, "{v}");
        v
    }

    /// A tool's result: `(isError, its JSON or text)`.
    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let v = self.request("tools/call", json!({"name": name, "arguments": args}));
        assert!(v.get("error").is_none(), "{name}: {v}");
        let text = v["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();
        (v["result"]["isError"] == true, serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, v) = self.call(name, args.clone());
        assert!(!err, "{name} {args}: {v}");
        v
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

#[test]
fn an_agent_works_in_the_cloud_workspace() {
    let url = server();
    let mut m = Mcp::spawn(&url);
    m.request("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "e2e", "version": "0"}}));
    let tools = m.request("tools/list", json!({}));
    for name in ["cloud_sign_in", "list_files", "open_cloud_file", "save_to_cloud"] {
        assert!(tools["result"]["tools"].as_array().unwrap().iter().any(|t| t["name"] == name), "{name}");
    }

    let st = m.ok("cloud_status", json!({}));
    assert_eq!((st["server"].as_str(), st["reachable"].clone(), st["signedIn"].clone()), (Some(url.as_str()), json!(true), json!(false)));
    let (err, why) = m.call("list_teams", json!({}));
    assert!(err && why.as_str().unwrap().contains("sign in first"), "{why}");
    let (err, why) = m.call("cloud_sign_in", json!({"email": "ada@example.com", "password": "not-the-password-42"}));
    assert!(err && !why.to_string().contains("not-the-password-42"), "{why}");

    let me = m.ok("cloud_sign_in", json!({"email": "ada@example.com", "password": "correct horse"}));
    assert_eq!(me["user"]["name"], "Ada Agent");
    let team = m.ok("create_team", json!({"name": "Agent Studio"}));
    assert_eq!((team["slug"].as_str(), team["role"].as_str()), (Some("agent-studio"), Some("owner")));
    let invited = m.ok("invite_member", json!({"team": "agent-studio", "email": "bo@example.com", "role": "viewer"}));
    assert_eq!(invited["invites"][0]["email"], "bo@example.com");
    let project = m.ok("create_project", json!({"team": "Agent Studio", "name": "Posters"}));
    let project_id = project["id"].as_str().unwrap().to_string();
    assert_eq!(m.ok("list_projects", json!({"team": "agent-studio"}))[0]["name"], "Posters");

    // Draw, save into the project by name, find it there.
    m.ok("run_command", json!({"command": "shape.rectangle", "params": {"x": 20, "y": 20, "width": 100, "height": 60}}));
    let saved = m.ok("save_to_cloud", json!({"project": "Posters", "name": "Spring poster"}));
    assert_eq!((saved["result"].as_str(), saved["thumbnail"].clone()), (Some("uploaded"), json!(true)), "{saved}");
    let id = saved["file"]["id"].as_str().unwrap().to_string();
    assert_eq!(saved["file"]["name"], "Spring poster.bezio");
    let listed = m.ok("list_files", json!({"view": "project", "project": project_id}));
    assert_eq!((listed["count"].clone(), listed["files"][0]["meta"]["id"].as_str()), (json!(1), Some(id.as_str())));
    assert_eq!(listed["files"][0]["thumb"], true);
    assert_eq!(m.ok("list_files", json!({"view": "team", "team": "agent-studio", "query": "spring"}))["count"], 1);

    // A fresh document, then the cloud file opened into it, edited and saved as version 2.
    m.ok("run_command", json!({"command": "file.new", "params": {}}));
    let opened = m.ok("open_cloud_file", json!({"id": id}));
    assert_eq!(opened["file"]["version"], 1);
    m.ok("run_command", json!({"command": "shape.ellipse", "params": {"x": 150, "y": 20, "width": 40, "height": 40}}));
    let v2 = m.ok("save_to_cloud", json!({}));
    assert_eq!((v2["result"].as_str(), v2["file"]["version"].clone()), (Some("saved"), json!(2)), "{v2}");

    // Trash, restore, publish, move to Drafts.
    m.ok("trash_file", json!({"id": id}));
    assert_eq!(m.ok("list_files", json!({"view": "trash"}))["count"], 1);
    m.ok("restore_file", json!({"id": id}));
    assert_eq!(m.ok("list_files", json!({"view": "trash"}))["count"], 0);
    assert_eq!(m.ok("publish_file", json!({"id": id, "public": true}))["public"], true);
    assert_eq!(m.ok("list_files", json!({"view": "community"}))["count"], 1);
    m.ok("move_file", json!({"id": id, "project": "drafts"}));
    assert_eq!(m.ok("list_files", json!({"view": "drafts"}))["files"][0]["meta"]["id"].as_str(), Some(id.as_str()));
    assert_eq!(m.ok("cloud_me", json!({}))["teams"][0]["name"], "Agent Studio");

    m.ok("cloud_sign_out", json!({}));
    let (err, why) = m.call("list_files", json!({}));
    assert!(err && why.as_str().unwrap().contains("sign in first"), "{why}");
    // Community still lists published files signed out.
    assert_eq!(m.ok("list_files", json!({"view": "community"}))["count"], 1);
}
