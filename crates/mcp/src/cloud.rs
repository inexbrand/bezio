//! The Bezio cloud tools: an agent signs in to a `vectorcraft-server`, lists and makes teams and
//! projects, finds files, opens one into the current document and saves the document back
//! (protocol: [`vectorcraft_cloud`] and [`vectorcraft_cloud::account`]).
//!
//! The session lives in this MCP process only ([`Cloud`]): it is never written anywhere, and the
//! password given to `cloud_sign_in` is sent once and then dropped (never logged, never echoed).
//! A token can also come from `BEZIO_SESSION`, so an agent reuses a session without a password.
//!
//! Documents move through the backend's engine commands, so remote and headless work alike:
//! `document.open {name, dataBase64}` loads a download, `document.serialize {format: vectorcraft}`
//! gives the bytes to upload and the preview renderer the thumbnail.

use serde_json::{Map, Value, json};
use vectorcraft_cloud::account::{
    AUTH, COMMUNITY, CreateProject, CreateTeam, FileEntry, Invite, MAX_PASSWORD, MAX_THUMB_BYTES, ME, MIN_PASSWORD, Me, MoveFile, PROJECT_HEADER,
    Project, Publish, Role, SESSION_HEADER, Session, SignIn, TEAMS, Team, User, View, clean_email, clean_label, valid_slug,
};
use vectorcraft_cloud::{
    API, ApiError, BASE_VERSION_HEADER, FILE_NAME_HEADER, FileMeta, INFO, META_HEADER, ServerInfo, Uploaded, decode_header, encode_header,
    valid_secret,
};

use crate::backend::Backend;
use crate::cloud_http::{self, Base, Reply};
use crate::tools::ToolResult;

/// The server the desktop and web apps use when none is named (`vectorcraft-server`'s default
/// `--listen`).
pub const DEFAULT_CLOUD_URL: &str = "http://127.0.0.1:47910";
/// Environment variable naming the server (the `--cloud URL` flag wins).
pub const CLOUD_URL_ENV: &str = "BEZIO_CLOUD_URL";
/// Environment variable holding a session token to start signed in with.
pub const SESSION_ENV: &str = "BEZIO_SESSION";

/// Largest JSON answer read (listings, teams).
const MAX_JSON_REPLY: usize = 16 << 20;
/// Largest document downloaded (the server's default limit).
const MAX_DOCUMENT: usize = 256 << 20;
/// Side of the thumbnail sent with a save, in pixels.
const THUMB_SIDE: u64 = 256;
/// Longest search query sent.
const MAX_QUERY_CHARS: usize = 200;

const SIGN_IN_FIRST: &str = "not signed in to the Bezio cloud: sign in first with cloud_sign_in (or start the MCP server with BEZIO_SESSION set)";

/// The cloud file this process last opened or saved: `save_to_cloud` saves a new version of it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Current {
    id: String,
    name: String,
    version: u64,
}

/// One MCP process's connection to a Bezio cloud server: its address, the session and the file in
/// hand.
#[derive(Clone)]
pub struct Cloud {
    server: String,
    token: Option<String>,
    user: Option<User>,
    current: Option<Current>,
}

/// Never shows the session token.
impl std::fmt::Debug for Cloud {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cloud").field("server", &self.server).field("signed_in", &self.token.is_some()).field("user", &self.user).finish()
    }
}

impl Default for Cloud {
    fn default() -> Self {
        Self::new(DEFAULT_CLOUD_URL)
    }
}

impl Cloud {
    /// Signed out, talking to `server` (`http://host:port`, checked when a tool runs).
    pub fn new(server: &str) -> Self {
        Self { server: server.trim().trim_end_matches('/').to_string(), token: None, user: None, current: None }
    }

    /// From the `--cloud` flag (else `BEZIO_CLOUD_URL`, else [`DEFAULT_CLOUD_URL`]), signed in with
    /// `BEZIO_SESSION` when it is set.
    pub fn from_env(flag: Option<&str>) -> Result<Self, String> {
        let env = std::env::var(CLOUD_URL_ENV).ok().filter(|s| !s.trim().is_empty());
        let url = flag.map(str::to_string).or(env).unwrap_or_else(|| DEFAULT_CLOUD_URL.to_string());
        cloud_http::parse_base(&url)?;
        let cloud = Self::new(&url);
        Ok(match std::env::var(SESSION_ENV).ok().filter(|s| !s.trim().is_empty()) {
            Some(token) => cloud.with_session(&token)?,
            None => cloud,
        })
    }

    /// Signed in with an existing session token (checked on the first request).
    pub fn with_session(mut self, token: &str) -> Result<Self, String> {
        let token = token.trim();
        if token.is_empty() || token.len() > 512 || !cloud_http::header_safe(token) || token.contains(' ') {
            return Err(format!("{SESSION_ENV} doesn't hold a session token"));
        }
        self.token = Some(token.to_string());
        Ok(self)
    }

    /// The server's address.
    pub fn server(&self) -> &str {
        &self.server
    }

    /// Whether a session token is held.
    pub fn signed_in(&self) -> bool {
        self.token.is_some()
    }

    /// Run cloud tool `name`. Failures come back as `isError` results, as for the drawing tools.
    pub fn call(&mut self, b: &mut dyn Backend, name: &str, args: &Value) -> ToolResult {
        let empty = Map::new();
        let a = match args {
            Value::Object(o) => o,
            Value::Null => &empty,
            _ => return ToolResult::error("tool arguments must be a JSON object"),
        };
        match vectorcraft_engine::guard::catch_panic(|| self.dispatch(b, name, a)) {
            Ok(Ok(v)) => ToolResult::json(&v),
            Ok(Err(e)) => ToolResult::error(format!("{name}: {e}")),
            Err(e) => ToolResult::error(format!("internal error in `{name}`: {e} (please report this bug)")),
        }
    }

    fn dispatch(&mut self, b: &mut dyn Backend, name: &str, a: &Args) -> Result<Value, String> {
        match name {
            "cloud_status" => Ok(self.status()),
            "cloud_sign_in" => self.sign_in(a),
            "cloud_sign_out" => self.sign_out(),
            "cloud_me" => {
                let me: Me = self.get_json(ME)?;
                self.user = Some(me.user.clone());
                to_value(&me)
            }
            "list_teams" => to_value(&self.get_json::<Vec<Team>>(TEAMS)?),
            "create_team" => {
                let name = clean_label(req_str(a, "name")?).ok_or("`name` is empty")?;
                let slug = match opt_str(a, "slug")? {
                    Some(s) if !valid_slug(s) => return Err(format!("`slug` {s:?} isn't a team address: 2–40 of a–z, 0–9 and inner dashes")),
                    s => s.unwrap_or_default().to_string(),
                };
                let team: Team = self.send_json("POST", TEAMS, &CreateTeam { name, slug, invites: vec![] }, 201)?;
                to_value(&team)
            }
            "invite_member" => {
                let team = self.team_id(req_str(a, "team")?)?;
                let email = clean_email(req_str(a, "email")?).ok_or("`email` isn't an email address")?;
                let role = match opt_str(a, "role")?.unwrap_or("editor") {
                    "editor" => Role::Editor,
                    "viewer" => Role::Viewer,
                    other => return Err(format!("`role` must be editor or viewer, not {other:?} (nobody becomes an owner by invitation)")),
                };
                let team: Team = self.send_json("POST", &format!("{TEAMS}/{team}/invites"), &[Invite { email, role }], 200)?;
                to_value(&team)
            }
            "list_projects" => {
                let team = self.team_id(req_str(a, "team")?)?;
                to_value(&self.get_json::<Vec<Project>>(&format!("{TEAMS}/{team}/projects"))?)
            }
            "create_project" => {
                let team = self.team_id(req_str(a, "team")?)?;
                let name = clean_label(req_str(a, "name")?).ok_or("`name` is empty")?;
                let preset = opt_str(a, "preset")?.unwrap_or_default().to_string();
                let shared = opt_bool(a, "shared")?.unwrap_or(true);
                let p: Project = self.send_json("POST", &format!("{TEAMS}/{team}/projects"), &CreateProject { name, preset, shared }, 201)?;
                to_value(&p)
            }
            "list_files" => self.list_files(a),
            "open_cloud_file" => self.open_file(b, a),
            "save_to_cloud" => self.save(b, a),
            "trash_file" | "restore_file" => {
                let id = file_id(a)?;
                let what = if name == "trash_file" { "trash" } else { "restore" };
                to_value(&self.send_json::<FileEntry>("POST", &format!("{API}/{id}/{what}"), &json!({}), 200)?)
            }
            "publish_file" => {
                let id = file_id(a)?;
                let public = opt_bool(a, "public")?.ok_or("missing boolean argument `public`")?;
                to_value(&self.send_json::<FileEntry>("POST", &format!("{API}/{id}/publish"), &Publish { public }, 200)?)
            }
            "move_file" => {
                let id = file_id(a)?;
                let project = match a.get("project") {
                    None | Some(Value::Null) => return Err("missing argument `project` (a project id or name, or \"drafts\")".into()),
                    Some(Value::String(s)) if s.eq_ignore_ascii_case("drafts") || s.is_empty() => None,
                    Some(Value::String(s)) => Some(self.project_id(s)?),
                    Some(_) => return Err("`project` must be a project id or name, or \"drafts\"".into()),
                };
                to_value(&self.send_json::<FileEntry>("POST", &format!("{API}/{id}/move"), &MoveFile { project }, 200)?)
            }
            other => Err(format!("unknown cloud tool `{other}`")),
        }
    }

    // ---------- tools ----------

    fn status(&self) -> Value {
        let mut out = json!({"server": self.server, "signedIn": self.token.is_some()});
        if let Some(u) = &self.user {
            out["user"] = json!({"id": u.id, "name": u.name, "email": u.email});
        }
        if let Some(c) = &self.current {
            out["file"] = json!({"id": c.id, "name": c.name, "version": c.version});
        }
        match self.request("GET", INFO, &[], b"", MAX_JSON_REPLY) {
            Ok(r) if r.status == 200 => {
                out["reachable"] = json!(true);
                if let Ok(info) = serde_json::from_slice::<ServerInfo>(&r.body) {
                    out["publicUrl"] = json!(info.public_url);
                    out["liveUrl"] = json!(info.live_url);
                }
            }
            Ok(r) => {
                out["reachable"] = json!(false);
                out["problem"] = json!(format!("{INFO} answered HTTP {}: is this a Bezio cloud server?", r.status));
            }
            Err(e) => {
                out["reachable"] = json!(false);
                out["problem"] = json!(e);
            }
        }
        out
    }

    fn sign_in(&mut self, a: &Args) -> Result<Value, String> {
        let email = clean_email(req_str(a, "email")?).ok_or("`email` isn't an email address")?;
        // The password is checked for length only and never appears in a message.
        let password = a.get("password").and_then(Value::as_str).ok_or("missing string argument `password`")?;
        if !(MIN_PASSWORD..=MAX_PASSWORD).contains(&password.chars().count()) {
            return Err(format!("`password` must be {MIN_PASSWORD} to {MAX_PASSWORD} characters"));
        }
        let body = serde_json::to_vec(&SignIn { email, password: password.to_string() }).map_err(|e| e.to_string())?;
        let reply = self.request("POST", &format!("{AUTH}/signin"), &[("Content-Type", "application/json".into())], &body, MAX_JSON_REPLY)?;
        if reply.status != 200 {
            return Err(api_error(&reply));
        }
        let session: Session = parse(&reply)?;
        if !cloud_http::header_safe(&session.token) || session.token.is_empty() {
            return Err("the server's session token can't be sent back".into());
        }
        self.token = Some(session.token);
        self.user = Some(session.user.clone());
        self.current = None;
        Ok(json!({"signedIn": true, "server": self.server, "user": session.user}))
    }

    fn sign_out(&mut self) -> Result<Value, String> {
        let Some(token) = self.token.take() else {
            return Ok(json!({"signedIn": false, "server": self.server}));
        };
        self.user = None;
        self.current = None;
        // Forgetting the session here is what matters; a server that can't be reached keeps it
        // until it expires, which the answer says.
        let ended = self.request("POST", &format!("{AUTH}/signout"), &[(SESSION_HEADER, token)], b"", MAX_JSON_REPLY);
        Ok(match ended {
            Ok(r) if r.status < 300 || r.status == 401 => json!({"signedIn": false, "server": self.server}),
            Ok(r) => {
                json!({"signedIn": false, "server": self.server, "warning": format!("forgotten here; the server didn't end the session: {}", api_error(&r))})
            }
            Err(e) => {
                json!({"signedIn": false, "server": self.server, "warning": format!("forgotten here; the server wasn't reached to end the session: {e}")})
            }
        })
    }

    fn list_files(&mut self, a: &Args) -> Result<Value, String> {
        let query = opt_str(a, "query")?.unwrap_or_default();
        if query.chars().count() > MAX_QUERY_CHARS {
            return Err(format!("`query` is longer than {MAX_QUERY_CHARS} characters"));
        }
        let q = encode_header(query);
        let view = opt_str(a, "view")?.unwrap_or("recent");
        let path = match view {
            "community" => format!("{COMMUNITY}?q={q}"),
            "recent" | "shared" | "drafts" | "trash" => format!("{ME}/files?view={view}&q={q}"),
            "project" => {
                let p = self.project_id(opt_str(a, "project")?.ok_or("view project needs `project` (an id or name)")?)?;
                format!("{ME}/files?view={}&q={q}", encode_header(&View::Project(p).query()))
            }
            "team" => {
                let t = self.team_id(opt_str(a, "team")?.ok_or("view team needs `team` (an id, address or name)")?)?;
                format!("{ME}/files?view={}&q={q}", encode_header(&View::Team(t).query()))
            }
            other => return Err(format!("unknown view {other:?} (recent, shared, drafts, project, team, trash, community)")),
        };
        let files: Vec<FileEntry> = if view == "community" { self.get_json_maybe_anonymous(&path)? } else { self.get_json(&path)? };
        Ok(json!({"view": view, "count": files.len(), "files": files}))
    }

    fn open_file(&mut self, b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
        let id = file_id(a)?;
        let token = self.token.clone().ok_or(SIGN_IN_FIRST)?;
        let reply = self.request("GET", &format!("{API}/{id}"), &[(SESSION_HEADER, token)], b"", MAX_DOCUMENT)?;
        if reply.status != 200 {
            return Err(self.failed(&reply));
        }
        let meta: FileMeta = reply
            .header(META_HEADER)
            .and_then(decode_header)
            .and_then(|m| serde_json::from_str(&m).ok())
            .ok_or("the server sent the file without its X-File-Meta")?;
        if meta.id != id {
            return Err("the server sent a different file than the one asked for".into());
        }
        let name = native_name(&meta.name);
        let opened = b.call(
            "engine.execute",
            json!({"command": "document.open", "params": {"name": name, "dataBase64": vectorcraft_format::base64_encode(&reply.body)}}),
        )?;
        self.current = Some(Current { id: meta.id.clone(), name: meta.name.clone(), version: meta.version });
        Ok(json!({"file": meta, "opened": opened}))
    }

    fn save(&mut self, b: &mut dyn Backend, a: &Args) -> Result<Value, String> {
        let token = self.token.clone().ok_or(SIGN_IN_FIRST)?;
        let project = match opt_str(a, "project")? {
            Some(p) if p.eq_ignore_ascii_case("drafts") => Some(None),
            Some(p) => Some(Some(self.project_id(p)?)),
            None => None,
        };
        let new = opt_bool(a, "new")?.unwrap_or(false);
        let name = opt_str(a, "name")?.map(vectorcraft_cloud::clean_name);
        let serialized = b.call("engine.execute", json!({"command": "document.serialize", "params": {"format": vectorcraft_format::EXTENSION}}))?;
        let bytes = serialized
            .get("dataBase64")
            .and_then(Value::as_str)
            .and_then(vectorcraft_format::base64_decode)
            .ok_or("the document couldn't be serialized")?;
        let session = || -> Vec<(&'static str, String)> { vec![(SESSION_HEADER, token.clone())] };
        let (meta, how) = match self.current.clone().filter(|_| !new && project.is_none()) {
            Some(cur) => {
                let mut headers = session();
                headers.push((BASE_VERSION_HEADER, cur.version.to_string()));
                headers.push(("Content-Type", "application/octet-stream".into()));
                let reply = self.request("PUT", &format!("{API}/{}", cur.id), &headers, &bytes, MAX_JSON_REPLY)?;
                if reply.status == 409 {
                    let current = serde_json::from_slice::<ApiError>(&reply.body).ok().and_then(|e| e.version);
                    return Err(format!(
                        "someone saved {} since version {} was opened here: open_cloud_file {} again to get theirs, or save_to_cloud with new: true to keep yours as a new file",
                        current.map_or_else(|| "a newer version".to_string(), |v| format!("version {v}")),
                        cur.version,
                        cur.id
                    ));
                }
                if reply.status != 200 {
                    return Err(self.failed(&reply));
                }
                let mut meta: FileMeta = parse(&reply)?;
                if let Some(n) = name.as_ref().filter(|n| **n != meta.name) {
                    let r = self.request(
                        "PATCH",
                        &format!("{API}/{}", cur.id),
                        &[(SESSION_HEADER, token.clone()), ("Content-Type", "application/json".into())],
                        &serde_json::to_vec(&json!({"name": n})).map_err(|e| e.to_string())?,
                        MAX_JSON_REPLY,
                    )?;
                    if r.status == 200 {
                        meta = parse(&r)?;
                    }
                }
                (meta, "saved")
            }
            None => {
                let title = b.call("document.inspect", json!({"depth": 0})).ok().and_then(|d| d.get("title")?.as_str().map(str::to_string));
                let name = native_name(&name.or(title).unwrap_or_else(|| "Untitled".into()));
                let mut headers = session();
                headers.push((FILE_NAME_HEADER, encode_header(&name)));
                headers.push(("Content-Type", "application/octet-stream".into()));
                if let Some(Some(p)) = &project {
                    headers.push((PROJECT_HEADER, p.clone()));
                }
                let reply = self.request("POST", API, &headers, &bytes, MAX_JSON_REPLY)?;
                if reply.status != 201 && reply.status != 200 {
                    return Err(self.failed(&reply));
                }
                let up: Uploaded = parse(&reply)?;
                (up.meta, "uploaded")
            }
        };
        self.current = Some(Current { id: meta.id.clone(), name: meta.name.clone(), version: meta.version });
        let thumbnail = self.send_thumbnail(b, &meta.id, &token);
        let mut out = json!({"result": how, "file": meta, "thumbnail": thumbnail.is_ok()});
        if let Err(e) = thumbnail {
            out["thumbnailProblem"] = json!(e);
        }
        Ok(out)
    }

    /// The thumbnail Home shows; a failure leaves the save as it is.
    fn send_thumbnail(&self, b: &mut dyn Backend, id: &str, token: &str) -> Result<(), String> {
        let png = crate::tools::preview_png(b, THUMB_SIDE, 0)?;
        if png.len() > MAX_THUMB_BYTES {
            return Err("the thumbnail is larger than the server keeps".into());
        }
        let r = self.request(
            "PUT",
            &format!("{API}/{id}/thumb"),
            &[(SESSION_HEADER, token.to_string()), ("Content-Type", "image/png".into())],
            &png,
            MAX_JSON_REPLY,
        )?;
        if r.status < 300 { Ok(()) } else { Err(api_error(&r)) }
    }

    // ---------- names to ids ----------

    /// A team's id from its id, address (slug) or name.
    fn team_id(&mut self, team: &str) -> Result<String, String> {
        let team = team.trim();
        if valid_secret(team) {
            return Ok(team.to_string());
        }
        let teams: Vec<Team> = self.get_json(TEAMS)?;
        let found: Vec<&Team> = teams.iter().filter(|t| t.slug == team.to_lowercase() || t.name.eq_ignore_ascii_case(team)).collect();
        match found.as_slice() {
            [t] => Ok(t.id.clone()),
            [] => Err(format!("no team {team:?} (list_teams lists yours: {})", names(teams.iter().map(|t| &t.slug)))),
            _ => Err(format!("{} teams are called {team:?}: give its id or address", found.len())),
        }
    }

    /// A project's id from its id or name (over all the person's teams).
    fn project_id(&mut self, project: &str) -> Result<String, String> {
        let project = project.trim();
        if valid_secret(project) {
            return Ok(project.to_string());
        }
        let me: Me = self.get_json(ME)?;
        let all: Vec<&Project> = me.teams.iter().flat_map(|t| t.projects.iter()).collect();
        let found: Vec<&&Project> = all.iter().filter(|p| p.name.eq_ignore_ascii_case(project)).collect();
        match found.as_slice() {
            [p] => Ok(p.id.clone()),
            [] => Err(format!("no project {project:?} (yours: {})", names(all.iter().map(|p| &p.name)))),
            _ => Err(format!("{} projects are called {project:?}: give its id (list_projects)", found.len())),
        }
    }

    // ---------- requests ----------

    fn base(&self) -> Result<Base, String> {
        cloud_http::parse_base(&self.server)
    }

    fn request(&self, method: &str, path: &str, headers: &[(&str, String)], body: &[u8], max: usize) -> Result<Reply, String> {
        let base = self.base()?;
        cloud_http::send(&base, method, path, headers, body, max).map_err(|e| format!("Bezio cloud at {} didn't answer: {e}", self.server))
    }

    /// A refusal as a message; a 401 also forgets the session it refused.
    fn failed(&mut self, reply: &Reply) -> String {
        if reply.status == 401 {
            self.token = None;
            self.user = None;
            return format!("{SIGN_IN_FIRST} ({})", api_error(reply));
        }
        api_error(reply)
    }

    fn get_json<T: serde::de::DeserializeOwned>(&mut self, path: &str) -> Result<T, String> {
        let token = self.token.clone().ok_or(SIGN_IN_FIRST)?;
        let reply = self.request("GET", path, &[(SESSION_HEADER, token)], b"", MAX_JSON_REPLY)?;
        if reply.status != 200 {
            return Err(self.failed(&reply));
        }
        parse(&reply)
    }

    /// Community is open to everyone; a session only marks what the person may edit.
    fn get_json_maybe_anonymous<T: serde::de::DeserializeOwned>(&mut self, path: &str) -> Result<T, String> {
        let headers: Vec<(&str, String)> = self.token.clone().map(|t| (SESSION_HEADER, t)).into_iter().collect();
        let reply = self.request("GET", path, &headers, b"", MAX_JSON_REPLY)?;
        if reply.status != 200 {
            return Err(self.failed(&reply));
        }
        parse(&reply)
    }

    fn send_json<T: serde::de::DeserializeOwned>(&mut self, method: &str, path: &str, body: &impl serde::Serialize, ok: u16) -> Result<T, String> {
        let token = self.token.clone().ok_or(SIGN_IN_FIRST)?;
        let body = serde_json::to_vec(body).map_err(|e| e.to_string())?;
        let reply = self.request(method, path, &[(SESSION_HEADER, token), ("Content-Type", "application/json".into())], &body, MAX_JSON_REPLY)?;
        if reply.status != ok && reply.status != 200 {
            return Err(self.failed(&reply));
        }
        parse(&reply)
    }
}

type Args = Map<String, Value>;

fn req_str<'a>(a: &'a Args, k: &str) -> Result<&'a str, String> {
    a.get(k).and_then(Value::as_str).filter(|s| !s.trim().is_empty()).ok_or_else(|| format!("missing string argument `{k}`"))
}

fn opt_str<'a>(a: &'a Args, k: &str) -> Result<Option<&'a str>, String> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(format!("`{k}` must be a string")),
    }
}

fn opt_bool(a: &Args, k: &str) -> Result<Option<bool>, String> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(v)) => Ok(Some(*v)),
        Some(_) => Err(format!("`{k}` must be true or false")),
    }
}

/// The `id` argument, checked to be a file id (so it can't reach another path).
fn file_id(a: &Args) -> Result<String, String> {
    let id = req_str(a, "id")?.trim();
    if valid_secret(id) {
        Ok(id.to_string())
    } else {
        Err(format!("`id` {id:?} isn't a file id (32 hex digits; list_files lists them as file.meta.id)"))
    }
}

/// `name` with the native extension (`.bezio`; a former native extension, `.vectorcraft` or
/// `.drawcraft`, stays: such a file still opens).
fn native_name(name: &str) -> String {
    let name = vectorcraft_cloud::clean_name(name);
    if vectorcraft_format::is_native_name(&name) { name } else { format!("{name}.{}", vectorcraft_format::EXTENSION) }
}

fn names<'a>(it: impl Iterator<Item = &'a String>) -> String {
    let v: Vec<&str> = it.take(20).map(String::as_str).collect();
    if v.is_empty() { "none".into() } else { v.join(", ") }
}

fn parse<T: serde::de::DeserializeOwned>(reply: &Reply) -> Result<T, String> {
    serde_json::from_slice(&reply.body).map_err(|e| format!("the server's answer isn't what a Bezio cloud server sends: {e}"))
}

fn to_value(v: &impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

/// The server's reason, from its [`ApiError`] body when it sent one.
fn api_error(reply: &Reply) -> String {
    let why = serde_json::from_slice::<ApiError>(&reply.body).ok().map(|e| e.error.chars().take(300).collect::<String>());
    match why {
        Some(why) => format!("{why} (HTTP {})", reply.status),
        None => format!("the server answered HTTP {}", reply.status),
    }
}

// ---------- definitions ----------

/// The cloud tools' names.
pub(crate) const TOOLS: &[&str] = &[
    "cloud_status",
    "cloud_sign_in",
    "cloud_sign_out",
    "cloud_me",
    "list_teams",
    "create_team",
    "invite_member",
    "list_projects",
    "create_project",
    "list_files",
    "open_cloud_file",
    "save_to_cloud",
    "trash_file",
    "restore_file",
    "publish_file",
    "move_file",
];

pub(crate) fn is_cloud_tool(name: &str) -> bool {
    TOOLS.contains(&name)
}

fn s(desc: &str) -> Value {
    json!({"type": "string", "description": desc})
}

fn schema(props: Value, required: &[&str]) -> Value {
    let mut o = json!({"type": "object", "properties": props, "additionalProperties": false});
    if !required.is_empty() {
        o["required"] = json!(required);
    }
    o
}

fn def(name: &str, title: &str, desc: &str, props: Value, required: &[&str], read_only: bool) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": desc,
        "inputSchema": schema(props, required),
        "annotations": {"title": title, "readOnlyHint": read_only, "destructiveHint": !read_only && matches!(name, "trash_file" | "save_to_cloud" | "move_file" | "publish_file"), "idempotentHint": read_only, "openWorldHint": true},
    })
}

const TEAM: &str = "The team's id, address (slug) or name";
const FILE: &str = "The file's id (32 hex digits: list_files gives it as file.meta.id)";
const PROJECT: &str = "view project: the project's id or name";

/// The cloud tools, in `tools/list` order.
pub(crate) fn definitions() -> Vec<Value> {
    vec![
        def(
            "cloud_status",
            "Cloud status",
            "The Bezio cloud server this MCP server talks to (--cloud / BEZIO_CLOUD_URL), whether it answers, who is signed in and the cloud file in hand (the one save_to_cloud saves a new version of).",
            json!({}),
            &[],
            true,
        ),
        def(
            "cloud_sign_in",
            "Sign in to the cloud",
            "Sign in to the Bezio cloud with email and password. The session stays in this MCP process's memory only; the password is sent once and never kept or logged.",
            json!({"email": s("Account email"), "password": s("Account password (8 to 256 characters)")}),
            &["email", "password"],
            false,
        ),
        def("cloud_sign_out", "Sign out of the cloud", "End the cloud session and forget it here.", json!({}), &[], false),
        def(
            "cloud_me",
            "Who am I",
            "The signed-in person with their teams (members, invitations, projects with file counts) and unread notifications.",
            json!({}),
            &[],
            true,
        ),
        def(
            "list_teams",
            "List teams",
            "The signed-in person's teams: id, name, address (slug), their role, members, invitations and projects.",
            json!({}),
            &[],
            true,
        ),
        def(
            "create_team",
            "Create team",
            "Make a team (you become its owner). Its address bezio.app/<slug> is made from the name unless `slug` is given.",
            json!({"name": s("Team name"), "slug": s("Team address: 2–40 of a–z, 0–9 and inner dashes (default: from the name)")}),
            &["name"],
            false,
        ),
        def(
            "invite_member",
            "Invite to team",
            "Invite someone to a team by email (owners only). Someone with an account joins at once, anyone else when they sign up with that email.",
            json!({"team": s(TEAM), "email": s("Their email"), "role": {"type": "string", "enum": ["editor", "viewer"], "description": "editor (can edit, default) or viewer (can view)"}}),
            &["team", "email"],
            false,
        ),
        def(
            "list_projects",
            "List projects",
            "A team's projects: id, name, canvas preset, shared with the team or private, file count.",
            json!({"team": s(TEAM)}),
            &["team"],
            true,
        ),
        def(
            "create_project",
            "Create project",
            "Make a project in a team (editors and owners).",
            json!({"team": s(TEAM), "name": s("Project name"), "preset": s("The New Document preset its files start from (\"Desktop\", \"A4\"…)"), "shared": {"type": "boolean", "description": "Everyone on the team sees its files (default true); false: only each file's owner"}}),
            &["team", "name"],
            false,
        ),
        def(
            "list_files",
            "List cloud files",
            "Cloud files, as Bezio Home lists them: recent (opened or owned, last first), shared (with you), drafts (yours in no project), project, team, trash, or community (published by their owners; works signed out). Each entry: meta {id, name, size, version, updated, access}, owner, team, project, trashed, public, thumb.",
            json!({
                "view": {"type": "string", "enum": ["recent", "shared", "drafts", "project", "team", "trash", "community"], "description": "Which files (default recent)"},
                "project": s(PROJECT),
                "team": s("view team: the team's id, address or name"),
                "query": s("Only files whose name contains this"),
            }),
            &[],
            true,
        ),
        def(
            "open_cloud_file",
            "Open cloud file",
            "Download a cloud file and open it as the current document (in the running app, or the headless session). save_to_cloud then saves a new version of it.",
            json!({"id": s(FILE)}),
            &["id"],
            false,
        ),
        def(
            "save_to_cloud",
            "Save to cloud",
            "Save the current document to the cloud, with a thumbnail. After open_cloud_file or an earlier save it saves a new version of that file (refused when someone saved since); otherwise, or with `project` or new: true, it uploads a new file (in the project, else Drafts).",
            json!({
                "project": s("Upload into this project (id or name; \"drafts\" for none)"),
                "name": s("File name (default: the document's title); renames the file on a new version"),
                "new": {"type": "boolean", "description": "Upload as a new file even after open_cloud_file (default false)"},
            }),
            &[],
            false,
        ),
        def(
            "trash_file",
            "Move file to trash",
            "Move a file you own to the trash (restore_file brings it back).",
            json!({"id": s(FILE)}),
            &["id"],
            false,
        ),
        def("restore_file", "Restore file", "Bring a file you own back from the trash.", json!({"id": s(FILE)}), &["id"], false),
        def(
            "publish_file",
            "Publish to Community",
            "List a file you own in Community (anyone may open it to view), or take it out.",
            json!({"id": s(FILE), "public": {"type": "boolean", "description": "true: publish; false: unpublish"}}),
            &["id", "public"],
            false,
        ),
        def(
            "move_file",
            "Move file",
            "Move a file you own into a project, or to Drafts.",
            json!({"id": s(FILE), "project": s("The project's id or name, or \"drafts\"")}),
            &["id", "project"],
            false,
        ),
    ]
}

#[cfg(test)]
#[path = "tests_cloud.rs"]
mod tests;
