//! Bezio's Home: signing up and in, setting up a team and a first project, and the workspace
//! dashboard (Home, Shared with me, Community, Drafts, projects, Templates, Trash).
//!
//! The screens are drawn by [`screens`] (sign in, sign up, create team, create project) and
//! [`dashboard`]; [`look`] holds their palette, the logo and the illustrations. This module keeps
//! the state and talks to the server (protocol: [`vectorcraft_cloud::account`]) through the cloud
//! service's requests, so it works wherever cloud files do (the web app). Without a cloud service
//! (the desktop app) Home is the dashboard with the files on this computer.
//!
//! Everything a click does is a command (`account.*`, `home.*`, `cloud.*` below), so the control
//! channel and MCP can do it too.

pub mod dashboard;
pub mod look;
pub mod screens;

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};
use vectorcraft_cloud::account::{
    COMMUNITY, CreateProject, CreateTeam, FileEntry, Invite, ME, Me, Notification, Project, Role, Session, SignIn, SignUp, TEAMS, View,
};
use vectorcraft_cloud::{API, Access, CloudRef, NewLink, encode_header};

use crate::VectorcraftApp;
use crate::cloud::{HttpReply, HttpRequest, Pending};

/// Which screen Home shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Dashboard,
    SignIn,
    SignUp,
    CreateTeam,
    CreateProject,
}

/// What the dashboard lists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Nav {
    /// Start new (the formats) and the files viewed last.
    #[default]
    Home,
    Recents,
    Community,
    Shared,
    Drafts,
    /// The current team's projects.
    Projects,
    /// One project's files.
    Project(String),
    /// Templates to start from.
    Resources,
    Trash,
}

impl Nav {
    /// The `home.show` value.
    pub fn id(&self) -> String {
        match self {
            Nav::Home => "home".into(),
            Nav::Recents => "recents".into(),
            Nav::Community => "community".into(),
            Nav::Shared => "shared".into(),
            Nav::Drafts => "drafts".into(),
            Nav::Projects => "projects".into(),
            Nav::Project(id) => format!("project:{id}"),
            Nav::Resources => "resources".into(),
            Nav::Trash => "trash".into(),
        }
    }

    pub fn parse(s: &str) -> Option<Nav> {
        Some(match s {
            "home" | "overview" => Nav::Home,
            "recents" | "recent" => Nav::Recents,
            "community" => Nav::Community,
            "shared" => Nav::Shared,
            "drafts" => Nav::Drafts,
            "projects" => Nav::Projects,
            "resources" | "templates" => Nav::Resources,
            "trash" => Nav::Trash,
            _ => match s.split_once(':')? {
                ("project", id) if vectorcraft_cloud::valid_secret(id) => Nav::Project(id.into()),
                _ => return None,
            },
        })
    }

    /// The server listing behind it, if it is one.
    fn view(&self) -> Option<View> {
        Some(match self {
            Nav::Home | Nav::Recents => View::Recent,
            Nav::Shared => View::Shared,
            Nav::Drafts => View::Drafts,
            Nav::Trash => View::Trash,
            Nav::Project(id) => View::Project(id.clone()),
            Nav::Community | Nav::Projects | Nav::Resources => return None,
        })
    }
}

/// Which of the listed files the dashboard shows: the segmented filter over the files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    /// All of them, viewed last first.
    #[default]
    Recent,
    /// Other people's.
    Shared,
    /// The person's own.
    Mine,
}

impl Filter {
    pub const ALL: [Filter; 3] = [Filter::Recent, Filter::Shared, Filter::Mine];

    /// The `home.arrange` value.
    pub fn id(self) -> &'static str {
        match self {
            Filter::Recent => "recent",
            Filter::Shared => "shared",
            Filter::Mine => "mine",
        }
    }

    pub fn parse(s: &str) -> Option<Filter> {
        Filter::ALL.into_iter().find(|f| f.id() == s)
    }
}

/// How the files are ordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Viewed,
    Edited,
    Name,
}

impl Sort {
    pub const ALL: [Sort; 3] = [Sort::Viewed, Sort::Edited, Sort::Name];

    /// The `home.arrange` value.
    pub fn id(self) -> &'static str {
        match self {
            Sort::Viewed => "viewed",
            Sort::Edited => "edited",
            Sort::Name => "name",
        }
    }

    pub fn parse(s: &str) -> Option<Sort> {
        Sort::ALL.into_iter().find(|f| f.id() == s)
    }
}

/// The form fields of the sign-in and setup screens.
#[derive(Clone, Debug)]
pub struct Form {
    pub name: String,
    pub email: String,
    pub password: String,
    pub show_password: bool,
    pub remember: bool,
    pub agree: bool,
    pub team_name: String,
    pub team_slug: String,
    /// The address was typed, not made from the name.
    pub slug_typed: bool,
    pub invite_email: String,
    pub invite_role: Role,
    pub invites: Vec<Invite>,
    pub project_name: String,
    /// Index into [`screens::CANVASES`].
    pub canvas: usize,
    pub share_with_team: bool,
}

impl Default for Form {
    fn default() -> Self {
        Form {
            name: String::new(),
            email: String::new(),
            password: String::new(),
            show_password: false,
            remember: true,
            agree: false,
            team_name: String::new(),
            team_slug: String::new(),
            slug_typed: false,
            invite_email: String::new(),
            invite_role: Role::Editor,
            invites: Vec::new(),
            project_name: String::new(),
            canvas: 0,
            share_with_team: true,
        }
    }
}

/// A thumbnail: asked for, came (decoded, waiting for its texture), shown, or none.
pub enum Thumb {
    Loading,
    Image(egui::ColorImage),
    Texture(egui::TextureHandle),
    None,
}

/// Home's state.
#[derive(Default)]
pub struct Home {
    pub screen: Screen,
    pub session: Option<Session>,
    pub me: Option<Me>,
    /// The person chose to use the app without an account.
    pub offline: bool,
    pub nav: Nav,
    pub sort: Sort,
    /// Files as a list instead of cards.
    pub as_list: bool,
    /// The team whose Drafts, projects and Trash the sidebar shows.
    pub team: Option<String>,
    pub query: String,
    pub files: Vec<FileEntry>,
    /// The listing [`Self::files`] holds (nav id and query), and whether it is on its way.
    pub listed: Option<(String, String)>,
    pub loading: bool,
    pub notifications: Vec<Notification>,
    pub form: Form,
    /// What went wrong with the last form sent.
    pub error: Option<String>,
    /// A form request is on its way.
    pub busy: bool,
    pub thumbs: HashMap<String, Thumb>,
    /// The project each new document goes into when saved to the cloud, by `DocState::uid`.
    pub doc_project: HashMap<u64, String>,
    /// A file being renamed in place: its id and the name typed so far.
    pub renaming: Option<(String, String)>,
    /// After the project screen, go to the dashboard (sign-up flow) or back where it came from.
    pub setup_flow: bool,
    /// The file `cloud.copyLink` made a link to, until the link comes.
    pub pending_link: Option<CloudRef>,
    /// The open documents when Home was last drawn: Home asks for its lists again when it comes
    /// back after work in a document.
    seen: Option<(Option<u64>, usize)>,
    /// A reply came since the last frame: draw again to show what it changed.
    pub(crate) repaint: bool,
    /// The files opened last (Recents without a search): the sidebar's Drafts count.
    pub recent: Vec<FileEntry>,
    /// How many files are shared with the person (Shared with me).
    pub shared_count: Option<usize>,
    /// The sidebar shows icons only.
    pub collapsed: bool,
    /// Which of the listed files show (Recently viewed, Shared with me, Mine).
    pub filter: Filter,
}

impl Home {
    pub fn signed_in(&self) -> bool {
        self.session.is_some()
    }

    /// The current team, as `me` lists it.
    pub fn current_team(&self) -> Option<&vectorcraft_cloud::account::Team> {
        let me = self.me.as_ref()?;
        self.team.as_ref().and_then(|id| me.teams.iter().find(|t| &t.id == id)).or_else(|| me.teams.first())
    }

    /// Every project of every team.
    pub fn projects(&self) -> Vec<&Project> {
        self.me.as_ref().map(|m| m.teams.iter().flat_map(|t| t.projects.iter()).collect()).unwrap_or_default()
    }

    pub fn project(&self, id: &str) -> Option<&Project> {
        self.projects().into_iter().find(|p| p.id == id)
    }

    pub fn unread(&self) -> usize {
        self.notifications.iter().filter(|n| !n.read).count()
    }
}

/// A request Home sent, answered in [`answered`].
pub enum Req {
    SignIn,
    SignUp,
    SignOut,
    Me,
    Files {
        key: (String, String),
    },
    Community {
        key: (String, String),
    },
    /// Recents for the overview.
    Recent,
    SharedCount,
    Notifications,
    ReadNotifications,
    CreateTeam,
    CreateProject,
    /// Trash, restore, publish, move, rename, remove: the listing is asked for again.
    FileChanged {
        what: &'static str,
    },
    Link,
    Thumb {
        id: String,
    },
    PutThumb,
}

/// Seconds since the Unix epoch (0 if the clock can't be read).
pub fn unix_now() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    use std::time::{SystemTime, UNIX_EPOCH};
    #[cfg(target_arch = "wasm32")]
    use web_time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// "41 min ago", "2 days ago"…: how long before `now` the time `at` was, in the UI language.
pub fn ago(at: u64, now: u64) -> String {
    let s = now.saturating_sub(at);
    let (n, unit) = match s {
        0..60 => return crate::tl!("just now").to_string(),
        60..3600 => (s / 60, "min"),
        3600..86_400 => (s / 3600, "hour"),
        86_400..2_592_000 => (s / 86_400, "day"),
        2_592_000..31_536_000 => (s / 2_592_000, "month"),
        _ => (s / 31_536_000, "year"),
    };
    let lang = crate::i18n::current();
    match unit {
        "min" => crate::i18n::trn(lang, n, "{n} min ago", "{n} min ago"),
        "hour" => crate::i18n::trn(lang, n, "{n} hour ago", "{n} hours ago"),
        "day" => crate::i18n::trn(lang, n, "{n} day ago", "{n} days ago"),
        "month" => crate::i18n::trn(lang, n, "{n} month ago", "{n} months ago"),
        _ => crate::i18n::trn(lang, n, "{n} year ago", "{n} years ago"),
    }
}

/// Whether Home can talk to a server (accounts, cloud files).
pub fn online(app: &VectorcraftApp) -> bool {
    crate::cloud::available(app)
}

/// On the first frame: the session signed in before, if any; without one, the web app starts on
/// Sign in.
pub fn start(app: &mut VectorcraftApp, session: Option<Session>) {
    match session {
        Some(s) => {
            app.home.session = Some(s);
            app.home.screen = Screen::Dashboard;
            load_me(app);
        }
        None => app.home.screen = Screen::SignIn,
    }
}

fn server(app: &VectorcraftApp) -> String {
    app.services.cloud.as_ref().map(|c| c.server.clone()).unwrap_or_default()
}

/// Send a request to `path` (`/api/…`) with the session.
fn request(app: &mut VectorcraftApp, method: &'static str, path: &str, body: Option<Vec<u8>>, req: Req) {
    let mut headers = vec![];
    if let Some(s) = &app.home.session {
        headers.push((vectorcraft_cloud::account::SESSION_HEADER.to_string(), s.token.clone()));
    }
    if body.is_some() {
        headers.push(("Content-Type".to_string(), "application/json".to_string()));
    }
    let url = format!("{}{path}", server(app));
    crate::cloud::send(app, HttpRequest { tag: 0, method, url, headers, body: body.unwrap_or_default() }, Pending::Workspace(req));
}

fn json_body(v: &impl serde::Serialize) -> Option<Vec<u8>> {
    serde_json::to_vec(v).ok()
}

fn load_me(app: &mut VectorcraftApp) {
    request(app, "GET", ME, None, Req::Me);
    request(app, "GET", &format!("{ME}/notifications"), None, Req::Notifications);
    request(app, "GET", &format!("{ME}/files?view=recent&q="), None, Req::Recent);
    request(app, "GET", &format!("{ME}/files?view=shared&q="), None, Req::SharedCount);
}

/// Ask for the files the dashboard shows now, unless they're here or on their way.
pub fn refresh(app: &mut VectorcraftApp, force: bool) {
    if !online(app) || !app.home.signed_in() && app.home.nav != Nav::Community {
        return;
    }
    let key = (app.home.nav.id(), app.home.query.trim().to_string());
    if !force && app.home.listed.as_ref() == Some(&key) {
        return;
    }
    app.home.listed = Some(key.clone());
    let q = encode_header(&key.1);
    if app.home.nav == Nav::Community {
        app.home.loading = true;
        request(app, "GET", &format!("{COMMUNITY}?q={q}"), None, Req::Community { key });
    } else if let Some(view) = app.home.nav.view() {
        app.home.loading = true;
        request(app, "GET", &format!("{ME}/files?view={}&q={q}", view.query()), None, Req::Files { key });
    }
}

/// The reply to a Home request.
pub fn answered(app: &mut VectorcraftApp, req: Req, reply: HttpReply) {
    let ok = (200..300).contains(&reply.status);
    if reply.status == 401 && !matches!(req, Req::SignIn | Req::SignUp) && app.home.session.is_some() {
        // The session ended (signed out elsewhere, expired): sign in again.
        forget_session(app);
        app.home.error = Some(crate::tl!("Your session has ended. Sign in again.").to_string());
        return;
    }
    let why = || error_text(&reply);
    match req {
        Req::SignIn | Req::SignUp => {
            app.home.busy = false;
            match crate::cloud::parse::<Session>(&reply).filter(|_| ok) {
                Some(s) => {
                    let new = matches!(req, Req::SignUp);
                    signed_in(app, s, new);
                }
                None => app.home.error = Some(why()),
            }
        }
        Req::SignOut => {}
        Req::Me => match crate::cloud::parse::<Me>(&reply).filter(|_| ok) {
            Some(me) => {
                if let Some(s) = app.home.session.as_mut() {
                    s.user = me.user.clone();
                }
                if app.home.team.as_ref().is_none_or(|t| !me.teams.iter().any(|x| &x.id == t)) {
                    app.home.team = me.teams.first().map(|t| t.id.clone());
                }
                app.home.me = Some(me);
            }
            None if reply.status == 0 => app.status(format!("Can't reach the cloud server: {}", reply.error)),
            None => {}
        },
        Req::Files { key } | Req::Community { key } => {
            if app.home.listed.as_ref() != Some(&key) {
                return; // A listing asked for before the one shown now.
            }
            app.home.loading = false;
            match crate::cloud::parse::<Vec<FileEntry>>(&reply).filter(|_| ok) {
                Some(files) => {
                    if key.0 == Nav::Home.id() || key.0 == Nav::Recents.id() && key.1.is_empty() {
                        app.home.recent = files.clone();
                    }
                    app.home.files = files;
                    // Thumbnails of files saved since are asked for again.
                    app.home.thumbs.retain(|_, t| !matches!(t, Thumb::None));
                }
                None => {
                    app.home.files.clear();
                    app.status(why());
                }
            }
        }
        Req::Recent => {
            if let Some(files) = crate::cloud::parse::<Vec<FileEntry>>(&reply).filter(|_| ok) {
                app.home.recent = files;
            }
        }
        Req::SharedCount => {
            if let Some(files) = crate::cloud::parse::<Vec<FileEntry>>(&reply).filter(|_| ok) {
                app.home.shared_count = Some(files.len());
            }
        }
        Req::Notifications => {
            if let Some(n) = crate::cloud::parse::<Vec<Notification>>(&reply).filter(|_| ok) {
                app.home.notifications = n;
            }
        }
        Req::ReadNotifications => {}
        Req::CreateTeam => {
            app.home.busy = false;
            match crate::cloud::parse::<vectorcraft_cloud::account::Team>(&reply).filter(|_| ok) {
                Some(team) => {
                    app.home.team = Some(team.id.clone());
                    if let Some(me) = app.home.me.as_mut() {
                        me.teams.retain(|t| t.id != team.id);
                        me.teams.push(team);
                    }
                    app.home.form.invites.clear();
                    app.home.screen = Screen::CreateProject;
                    app.home.error = None;
                    load_me(app);
                }
                None => app.home.error = Some(why()),
            }
        }
        Req::CreateProject => {
            app.home.busy = false;
            match crate::cloud::parse::<Project>(&reply).filter(|_| ok) {
                Some(p) => {
                    app.home.error = None;
                    app.home.screen = Screen::Dashboard;
                    app.home.setup_flow = false;
                    app.home.nav = Nav::Project(p.id.clone());
                    if let Some(team) = app.home.me.as_mut().and_then(|m| m.teams.iter_mut().find(|t| t.id == p.team)) {
                        team.projects.push(p.clone());
                    }
                    app.status(format!("Project created: {}", p.name));
                    refresh(app, true);
                    load_me(app);
                }
                None => app.home.error = Some(why()),
            }
        }
        Req::FileChanged { what } => {
            if ok {
                app.status(what);
            } else {
                app.status(why());
            }
            refresh(app, true);
            load_me(app);
        }
        Req::Link => match crate::cloud::parse::<NewLink>(&reply).filter(|_| ok) {
            Some(link) => {
                let said = copy_link(app, &link);
                app.status(said);
            }
            None => app.status(why()),
        },
        Req::Thumb { id } => {
            let image = ok.then(|| decode_png(&reply.body)).flatten();
            app.home.thumbs.insert(id, image.map_or(Thumb::None, Thumb::Image));
        }
        Req::PutThumb => {}
    }
}

/// Copy the share link that came for the file `cloud.copyLink` asked about.
fn copy_link(app: &mut VectorcraftApp, link: &NewLink) -> &'static str {
    let Some(file) = app.home.pending_link.take() else { return "Share link made" };
    let url = crate::cloud::link_url(app, &file, &link.token);
    app.clipboard_out = Some(url);
    "Share link copied to the clipboard"
}

/// The error an answer carries, in words for the person.
fn error_text(reply: &HttpReply) -> String {
    match reply.status {
        0 => format!("Can't reach the cloud server: {}", reply.error),
        _ => {
            let t = vectorcraft_cloud::error_text(&reply.body);
            if t.trim().is_empty() { format!("The cloud server answered with error {}", reply.status) } else { t }
        }
    }
}

fn decode_png(bytes: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    (w > 0 && h > 0 && w <= 2048 && h <= 2048).then(|| egui::ColorImage::from_rgba_unmultiplied([w, h], img.as_raw()))
}

fn signed_in(app: &mut VectorcraftApp, s: Session, new: bool) {
    app.home.form.password.clear();
    app.home.error = None;
    // Without "Remember me" the session lasts as long as the page.
    if app.home.form.remember
        && let Some(c) = app.services.cloud.as_mut()
    {
        (c.persist_session)(Some(&s));
    }
    app.status(format!("Signed in as {}", s.user.email));
    app.home.session = Some(s);
    app.home.offline = false;
    app.home.listed = None;
    app.home.nav = Nav::Home;
    if new {
        app.home.setup_flow = true;
        app.home.screen = Screen::CreateTeam;
    } else {
        app.home.screen = Screen::Dashboard;
    }
    load_me(app);
    refresh(app, true);
}

fn forget_session(app: &mut VectorcraftApp) {
    if let Some(c) = app.services.cloud.as_mut() {
        (c.persist_session)(None);
    }
    app.home.session = None;
    app.home.me = None;
    app.home.files.clear();
    app.home.recent.clear();
    app.home.shared_count = None;
    app.home.listed = None;
    app.home.notifications.clear();
    app.home.thumbs.clear();
    app.home.screen = Screen::SignIn;
    // Account files have no token of their own: they can't be opened signed out.
    app.cloud.files.retain(|f| !f.token.is_empty());
}

/// The reference the cloud module opens `entry` with (the session stands in for a token).
pub fn entry_ref(app: &VectorcraftApp, entry: &FileEntry) -> CloudRef {
    let mut r = CloudRef::new(&server(app), "", &entry.meta);
    r.access = entry.meta.access;
    r
}

/// A document of the active cloud file was saved: send its thumbnail.
pub fn saved(app: &mut VectorcraftApp, snapshot: &Arc<vectorcraft_engine::doc::Document>, file: &CloudRef) {
    if !file.access.can_edit() {
        return;
    }
    let Some(png) = look::document_png(snapshot, 480) else { return };
    app.home.thumbs.remove(&file.id);
    let mut headers = crate::cloud::auth(app, file);
    headers.push(("Content-Type".into(), "image/png".into()));
    let req = HttpRequest { tag: 0, method: "PUT", url: file.url("/thumb"), headers, body: png };
    crate::cloud::send(app, req, Pending::Workspace(Req::PutThumb));
}

/// Ask for `entry`'s thumbnail once.
pub fn want_thumb(app: &mut VectorcraftApp, entry: &FileEntry) {
    if app.home.thumbs.contains_key(&entry.meta.id) {
        return;
    }
    if !entry.thumb {
        app.home.thumbs.insert(entry.meta.id.clone(), Thumb::None);
        return;
    }
    app.home.thumbs.insert(entry.meta.id.clone(), Thumb::Loading);
    let file = entry_ref(app, entry);
    let req = HttpRequest { tag: 0, method: "GET", url: file.url("/thumb"), headers: crate::cloud::auth(app, &file), body: Vec::new() };
    crate::cloud::send(app, req, Pending::Workspace(Req::Thumb { id: entry.meta.id.clone() }));
}

fn file_action(
    app: &mut VectorcraftApp,
    id: &str,
    method: &'static str,
    rest: &str,
    body: Option<Vec<u8>>,
    what: &'static str,
) -> Result<Value, String> {
    if !vectorcraft_cloud::valid_secret(id) {
        return Err("No such file".into());
    }
    request(app, method, &format!("{API}/{id}{rest}"), body, Req::FileChanged { what });
    Ok(Value::Null)
}

fn need_session(app: &VectorcraftApp) -> Result<(), String> {
    if !online(app) {
        return Err("Accounts aren't available in this version of the app".into());
    }
    if !app.home.signed_in() {
        return Err("Sign in first".into());
    }
    Ok(())
}

fn entry(app: &VectorcraftApp, id: &str) -> Option<FileEntry> {
    app.home.files.iter().find(|f| f.meta.id == id).cloned()
}

/// Draw Home in `rect`: the sign-in and setup screens, or the dashboard.
pub fn show(app: &mut VectorcraftApp, ui: &mut egui::Ui, rect: egui::Rect) {
    // Back from a document: the files may have changed there.
    let key = crate::menus::home_key(app);
    if app.home.seen != Some(key) {
        app.home.seen = Some(key);
        if app.home.signed_in() {
            load_me(app);
            refresh(app, true);
        }
    }
    let screen = match app.home.screen {
        // Signed out on the web: Sign in (or up) until the person goes on without an account.
        Screen::SignIn | Screen::SignUp if online(app) && !app.home.signed_in() => app.home.screen,
        Screen::Dashboard if online(app) && !app.home.signed_in() && !app.home.offline => Screen::SignIn,
        Screen::CreateTeam | Screen::CreateProject if online(app) && app.home.signed_in() => app.home.screen,
        _ => Screen::Dashboard,
    };
    if screen == Screen::Dashboard {
        dashboard::show(app, ui, rect);
    } else {
        screens::show(app, ui, rect, screen);
    }
    // State changes after the widgets that show it were drawn (a click, a menu item, a reply):
    // draw again so they show at once, and keep drawing while replies are on their way.
    if ui.input(|i| !i.events.is_empty()) || app.home.screen != screen || std::mem::take(&mut app.home.repaint) {
        ui.ctx().request_repaint();
    }
    if app.cloud.busy() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// Run a Home command; `None` for an id that isn't one.
pub fn command(app: &mut VectorcraftApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let s = |k: &str| p.get(k).and_then(Value::as_str).map(str::to_string);
    let file = || s("id").unwrap_or_default();
    Some(match id {
        "account.signIn" => (|| {
            if !online(app) {
                return Err("Accounts aren't available in this version of the app".to_string());
            }
            let req = SignIn { email: s("email").unwrap_or_default(), password: s("password").unwrap_or_default() };
            if req.email.trim().is_empty() || req.password.is_empty() {
                return Err("Enter your email and password".into());
            }
            app.home.busy = true;
            app.home.error = None;
            request(app, "POST", &format!("{}/signin", vectorcraft_cloud::account::AUTH), json_body(&req), Req::SignIn);
            Ok(Value::Null)
        })(),
        "account.signUp" => (|| {
            if !online(app) {
                return Err("Accounts aren't available in this version of the app".to_string());
            }
            let req =
                SignUp { name: s("name").unwrap_or_default(), email: s("email").unwrap_or_default(), password: s("password").unwrap_or_default() };
            if req.name.trim().is_empty() {
                return Err("Enter your name".into());
            }
            if vectorcraft_cloud::account::clean_email(&req.email).is_none() {
                return Err("Enter a valid email address".into());
            }
            if req.password.chars().count() < vectorcraft_cloud::account::MIN_PASSWORD {
                return Err("Use at least 8 characters for the password".into());
            }
            app.home.busy = true;
            app.home.error = None;
            request(app, "POST", &format!("{}/signup", vectorcraft_cloud::account::AUTH), json_body(&req), Req::SignUp);
            Ok(Value::Null)
        })(),
        "account.signOut" => (|| {
            need_session(app)?;
            request(app, "POST", &format!("{}/signout", vectorcraft_cloud::account::AUTH), None, Req::SignOut);
            forget_session(app);
            app.status("Signed out");
            Ok(Value::Null)
        })(),
        "account.useOffline" => {
            app.home.offline = true;
            app.home.screen = Screen::Dashboard;
            app.home.nav = Nav::Home;
            Ok(Value::Null)
        }
        "account.screen" => match s("screen").as_deref() {
            Some("signIn") => Ok(set_screen(app, Screen::SignIn)),
            Some("signUp") => Ok(set_screen(app, Screen::SignUp)),
            Some("createTeam") => need_session(app).map(|()| set_screen(app, Screen::CreateTeam)),
            Some("createProject") => need_session(app).map(|()| set_screen(app, Screen::CreateProject)),
            Some("dashboard") => Ok(set_screen(app, Screen::Dashboard)),
            _ => Err("screen: signIn, signUp, createTeam, createProject or dashboard".into()),
        },
        "account.createTeam" => (|| {
            need_session(app)?;
            let invites: Vec<Invite> = p.get("invites").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            let req = CreateTeam { name: s("name").unwrap_or_default(), slug: s("slug").unwrap_or_default(), invites };
            if req.name.trim().is_empty() {
                return Err("Enter the team's name".into());
            }
            app.home.busy = true;
            app.home.error = None;
            request(app, "POST", TEAMS, json_body(&req), Req::CreateTeam);
            Ok(Value::Null)
        })(),
        "account.invite" => (|| {
            need_session(app)?;
            // The team just made counts before `me` lists it.
            let team =
                s("team").or_else(|| app.home.current_team().map(|t| t.id.clone())).or_else(|| app.home.team.clone()).ok_or("Create a team first")?;
            let invites: Vec<Invite> = p.get("invites").and_then(|v| serde_json::from_value(v.clone()).ok()).ok_or("invites: [{email, role}]")?;
            request(app, "POST", &format!("{TEAMS}/{team}/invites"), json_body(&invites), Req::FileChanged { what: "Invitations sent" });
            Ok(Value::Null)
        })(),
        "account.createProject" => (|| {
            need_session(app)?;
            // The team just made counts before `me` lists it.
            let team =
                s("team").or_else(|| app.home.current_team().map(|t| t.id.clone())).or_else(|| app.home.team.clone()).ok_or("Create a team first")?;
            let req = CreateProject {
                name: s("name").unwrap_or_default(),
                preset: s("preset").unwrap_or_default(),
                shared: p.get("shared").and_then(Value::as_bool).unwrap_or(true),
            };
            if req.name.trim().is_empty() {
                return Err("Enter the project's name".into());
            }
            app.home.busy = true;
            app.home.error = None;
            request(app, "POST", &format!("{TEAMS}/{team}/projects"), json_body(&req), Req::CreateProject);
            Ok(Value::Null)
        })(),
        "account.readNotifications" => (|| {
            need_session(app)?;
            app.home.notifications.iter_mut().for_each(|n| n.read = true);
            if let Some(me) = app.home.me.as_mut() {
                me.unread = 0;
            }
            request(app, "POST", &format!("{ME}/notifications/read"), None, Req::ReadNotifications);
            Ok(Value::Null)
        })(),
        "home.show" => (|| {
            let nav = s("view")
                .as_deref()
                .and_then(Nav::parse)
                .ok_or("view: home, recents, community, shared, drafts, projects, project:<id>, resources or trash")?;
            if let Some(t) = s("team") {
                app.home.team = Some(t);
            }
            app.ui.home = Some(crate::menus::home_key(app));
            app.home.screen = Screen::Dashboard;
            app.home.nav = nav;
            app.home.files.clear();
            app.home.listed = None;
            refresh(app, true);
            Ok(Value::Null)
        })(),
        "home.search" => {
            app.home.query = s("query").unwrap_or_default();
            refresh(app, false);
            Ok(Value::Null)
        }
        "home.newDesign" => (|| {
            let project = match &app.home.nav {
                Nav::Project(id) => Some(id.clone()),
                _ => None,
            };
            // The size asked for goes to file.new as it is; without one, the project's canvas.
            let mut params = serde_json::Map::new();
            for k in ["preset", "width", "height", "units", "name", "orientation"] {
                if let Some(v) = p.get(k).filter(|v| !v.is_null()) {
                    params.insert(k.into(), v.clone());
                }
            }
            if !params.contains_key("preset") && !params.contains_key("width") && !params.contains_key("height") {
                let preset = project.as_deref().and_then(|p| app.home.project(p)).map(|p| p.preset.clone()).filter(|p| !p.is_empty());
                if let Some(preset) = preset {
                    params.insert("preset".into(), Value::String(preset));
                }
            }
            app.run("file.new", Value::Object(params))?;
            if app.home.signed_in() {
                if let (Some(project), Some(uid)) = (project, app.session.active().map(|d| d.uid)) {
                    app.home.doc_project.insert(uid, project);
                }
                crate::cloud::save(app, &json!({"quiet": true}))?;
            }
            Ok(Value::Null)
        })(),
        "home.arrange" => (|| {
            let filter = s("filter").map(|f| Filter::parse(&f).ok_or("filter: recent, shared or mine")).transpose()?;
            let sort = s("sort").map(|f| Sort::parse(&f).ok_or("sort: viewed, edited or name")).transpose()?;
            let layout = match s("layout").as_deref() {
                None => None,
                Some("grid") => Some(false),
                Some("list") => Some(true),
                Some(_) => return Err("layout: grid or list".to_string()),
            };
            let sidebar = match s("sidebar").as_deref() {
                None => None,
                Some("expanded") => Some(false),
                Some("collapsed") => Some(true),
                Some(_) => return Err("sidebar: expanded or collapsed".to_string()),
            };
            if let Some(f) = filter {
                app.home.filter = f;
            }
            if let Some(s) = sort {
                app.home.sort = s;
            }
            if let Some(l) = layout {
                app.home.as_list = l;
            }
            if let Some(c) = sidebar {
                app.home.collapsed = c;
            }
            let h = &app.home;
            Ok(json!({
                "filter": h.filter.id(),
                "sort": h.sort.id(),
                "layout": if h.as_list { "list" } else { "grid" },
                "sidebar": if h.collapsed { "collapsed" } else { "expanded" },
            }))
        })(),
        "cloud.open" => (|| {
            let e = entry(app, &file()).ok_or("That file isn't listed")?;
            let file = entry_ref(app, &e);
            crate::cloud::open(app, file);
            Ok(Value::Null)
        })(),
        "cloud.trash" => need_session(app).and_then(|()| file_action(app, &file(), "POST", "/trash", None, "Moved to the trash")),
        "cloud.restore" => need_session(app).and_then(|()| file_action(app, &file(), "POST", "/restore", None, "Restored")),
        "cloud.purge" => need_session(app).and_then(|()| file_action(app, &file(), "DELETE", "", None, "Deleted forever")),
        "cloud.publish" => (|| {
            need_session(app)?;
            let public = p.get("public").and_then(Value::as_bool).unwrap_or(true);
            let what = if public { "Published to Community" } else { "Removed from Community" };
            file_action(app, &file(), "POST", "/publish", json_body(&vectorcraft_cloud::account::Publish { public }), what)
        })(),
        "cloud.move" => (|| {
            need_session(app)?;
            let body = vectorcraft_cloud::account::MoveFile { project: s("project").filter(|p| !p.is_empty()) };
            file_action(
                app,
                &file(),
                "POST",
                "/move",
                json_body(&body),
                if body.project.is_some() { "Moved to the project" } else { "Moved to Drafts" },
            )
        })(),
        "cloud.rename" => (|| {
            need_session(app)?;
            let name = s("name").filter(|n| !n.trim().is_empty()).ok_or("Enter a name")?;
            file_action(app, &file(), "PATCH", "", json_body(&vectorcraft_cloud::Rename { name }), "Renamed")
        })(),
        "cloud.copyLink" => (|| {
            need_session(app)?;
            let e = entry(app, &file()).ok_or("That file isn't listed")?;
            if !e.meta.access.is_owner() {
                // Pass on the access this person has: the link they'd open it with.
                return Err("Only the file's owner can make links to it".into());
            }
            let access = if s("access").as_deref() == Some("view") { Access::View } else { Access::Edit };
            let r = entry_ref(app, &e);
            app.home.pending_link = Some(r.clone());
            let mut headers = crate::cloud::auth(app, &r);
            headers.push(("Content-Type".into(), "application/json".into()));
            let body = json_body(&vectorcraft_cloud::CreateLink { access }).unwrap_or_default();
            let req = HttpRequest { tag: 0, method: "POST", url: r.url("/links"), headers, body };
            crate::cloud::send(app, req, Pending::Workspace(Req::Link));
            Ok(Value::Null)
        })(),
        _ => return None,
    })
}

fn set_screen(app: &mut VectorcraftApp, screen: Screen) -> Value {
    app.ui.home = Some(crate::menus::home_key(app));
    app.home.screen = screen;
    app.home.error = None;
    Value::Null
}

/// Whether Home command `id` can run now (`None`: not a Home command).
pub fn enabled(app: &VectorcraftApp, id: &str) -> Option<bool> {
    let signed = online(app) && app.home.signed_in();
    Some(match id {
        "account.signIn" | "account.signUp" | "account.screen" => online(app),
        "account.signOut" | "account.createTeam" | "account.createProject" | "account.readNotifications" => signed,
        "account.invite" => signed && app.home.current_team().is_some(),
        "account.useOffline" | "home.show" | "home.search" | "home.newDesign" | "home.arrange" => true,
        "cloud.open" | "cloud.trash" | "cloud.restore" | "cloud.purge" | "cloud.publish" | "cloud.move" | "cloud.rename" | "cloud.copyLink" => signed,
        _ => return None,
    })
}
