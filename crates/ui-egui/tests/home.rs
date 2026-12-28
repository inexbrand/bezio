//! Bezio Home: signing in and up, setting up a team and a project, the dashboard's commands, and
//! every screen drawn in both themes.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};

use serde_json::json;
use vectorcraft_cloud::account::{FileEntry, Me, Person, Project, Role, Session, Team, User};
use vectorcraft_cloud::{Access, FileMeta};

use vectorcraft_ui_egui::VectorcraftApp;
use vectorcraft_ui_egui::cloud::{CloudService, HttpReply, HttpRequest};
use vectorcraft_ui_egui::home::{Nav, Screen, ago, look, screens, unix_now};

type Sent = Arc<Mutex<Vec<HttpRequest>>>;
type Kept = Arc<Mutex<Vec<Option<Session>>>>;

const ID: &str = "0123456789abcdef0123456789abcdef";
const TEAM: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const PROJECT: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const TOKEN: &str = "cccccccccccccccccccccccccccccccc";

/// A web-like app (with a cloud service) whose requests are kept to be answered by hand.
fn app(session: Option<Session>) -> (VectorcraftApp, Sent, Kept) {
    let sent: Sent = Arc::default();
    let kept: Kept = Arc::default();
    let (s, k) = (sent.clone(), kept.clone());
    let services = vectorcraft_ui_egui::Services {
        cloud: Some(CloudService {
            send: Box::new(move |r| s.lock().unwrap().push(r)),
            replies: Arc::default(),
            persist: Box::new(|_| {}),
            remembered: Vec::new(),
            server: String::new(),
            app_url: "http://localhost:47910/".into(),
            startup_link: None,
            remembered_session: session,
            persist_session: Box::new(move |s| k.lock().unwrap().push(s.cloned())),
        }),
        ..Default::default()
    };
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), services);
    vectorcraft_ui_egui::cloud::poll(&mut app);
    (app, sent, kept)
}

fn answer(app: &mut VectorcraftApp, req: &HttpRequest, status: u16, body: &impl serde::Serialize) {
    let body = serde_json::to_vec(body).unwrap();
    app.services.cloud.as_ref().unwrap().replies.lock().unwrap().push(HttpReply { tag: req.tag, status, body, ..Default::default() });
    vectorcraft_ui_egui::cloud::poll(app);
}

fn take(sent: &Sent, url_part: &str) -> HttpRequest {
    let mut list = sent.lock().unwrap();
    let i = list
        .iter()
        .position(|r| r.url.contains(url_part))
        .unwrap_or_else(|| panic!("no request to {url_part}: {:?}", list.iter().map(|r| &r.url).collect::<Vec<_>>()));
    list.remove(i)
}

fn session() -> Session {
    Session { token: TOKEN.into(), user: User { id: "d".repeat(32), name: "Daler Mustafaev".into(), email: "daler@inexbrand.com".into(), color: 2 } }
}

fn me() -> Me {
    let s = session();
    Me {
        user: s.user.clone(),
        teams: vec![Team {
            id: TEAM.into(),
            name: "Inexbrand".into(),
            slug: "inexbrand".into(),
            role: Role::Owner,
            members: vec![vectorcraft_cloud::account::Member { person: s.user.person(), role: Role::Owner }],
            invites: vec![],
            projects: vec![Project {
                id: PROJECT.into(),
                team: TEAM.into(),
                name: "Brand".into(),
                preset: "A4".into(),
                shared: true,
                created: 1,
                files: 1,
            }],
        }],
        unread: 1,
    }
}

fn entry(name: &str, owner: &str) -> FileEntry {
    FileEntry {
        meta: FileMeta { id: ID.into(), name: name.into(), size: 10, version: 2, updated: unix_now() - 120, access: Access::Owner },
        owner: Person { id: owner.into(), name: "Aziz".into(), color: 1 },
        team: None,
        project: None,
        viewed: unix_now() - 60,
        trashed: None,
        public: false,
        thumb: false,
    }
}

/// Draw one frame of the Home screen, `w`×`h`, in `dark` or light; the texts drawn.
fn frame(app: &mut VectorcraftApp, w: f32, h: f32, dark: bool) -> Vec<String> {
    fn walk(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    let _ = vectorcraft_ui_egui::ui_fonts().install(&ctx);
    // egui's own widgets follow the visuals; Home's palette follows the craft theme (`home::look::palette`),
    // here the runtime's fallback, as no root theme is installed.
    ctx.set_visuals(if dark { egui::Visuals::dark() } else { egui::Visuals::light() });
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| vectorcraft_ui_egui::canvas::show(app, ui));
    out.textures_delta.clear();
    let mut texts = vec![];
    out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
    texts
}

#[test]
fn signed_out_the_web_app_asks_to_sign_in_and_a_session_is_kept() {
    let (mut app, sent, kept) = app(None);
    assert_eq!(app.home.screen, Screen::SignIn);
    let texts = frame(&mut app, 1440.0, 900.0, false);
    assert!(texts.iter().any(|t| t == "Welcome back"), "{texts:?}");

    assert!(app.run("account.signIn", json!({"email": "", "password": ""})).is_err());
    app.run("account.signIn", json!({"email": "daler@inexbrand.com", "password": "secret pass"})).unwrap();
    let req = take(&sent, "/api/auth/signin");
    assert_eq!(req.method, "POST");
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&req.body).unwrap()["email"], "daler@inexbrand.com");
    answer(&mut app, &req, 401, &json!({"error": "Wrong email or password"}));
    assert_eq!(app.home.error.as_deref(), Some("Wrong email or password"));
    assert!(!app.home.signed_in());

    app.run("account.signIn", json!({"email": "daler@inexbrand.com", "password": "secret pass"})).unwrap();
    let req = take(&sent, "/api/auth/signin");
    answer(&mut app, &req, 200, &session());
    assert!(app.home.signed_in());
    assert_eq!(app.home.screen, Screen::Dashboard);
    assert_eq!(kept.lock().unwrap().last().cloned().flatten().map(|s| s.token), Some(TOKEN.to_string()));
    let me_req = take(&sent, "/api/me");
    assert!(me_req.headers.contains(&(vectorcraft_cloud::account::SESSION_HEADER.into(), TOKEN.into())));
    answer(&mut app, &me_req, 200, &me());
    assert_eq!(app.home.current_team().map(|t| t.name.as_str()), Some("Inexbrand"));
    // The recent files `me` asks for, then the listing the dashboard shows.
    for _ in 0..2 {
        let files = take(&sent, "/api/me/files?view=recent");
        answer(&mut app, &files, 200, &vec![entry("Poster.bezio", &"d".repeat(32))]);
    }
    assert_eq!(app.home.files.len(), 1);
    let texts = frame(&mut app, 1440.0, 900.0, false);
    assert!(texts.iter().any(|t| t == "Poster") && texts.iter().any(|t| t == "Start new"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Inexbrand") && texts.iter().any(|t| t == "Team · 1 member"), "the workspace switcher: {texts:?}");
    assert!(texts.iter().any(|t| t == "Brand"), "the team's projects in the sidebar: {texts:?}");
    assert!(!texts.iter().any(|t| t.starts_with("Welcome back")), "no greeting: {texts:?}");

    // A session the server no longer knows signs out.
    app.run("home.show", json!({"view": "trash"})).unwrap();
    let trash = take(&sent, "view=trash");
    answer(&mut app, &trash, 401, &json!({"error": "Sign in again"}));
    assert!(!app.home.signed_in());
    assert_eq!(kept.lock().unwrap().last().cloned(), Some(None));
}

#[test]
fn signing_up_leads_through_team_and_project_to_the_dashboard() {
    let (mut app, sent, _) = app(None);
    assert!(app.run("account.signUp", json!({"name": "D", "email": "nope", "password": "12345678"})).is_err());
    assert!(app.run("account.signUp", json!({"name": "D", "email": "d@x.co", "password": "short"})).is_err());
    app.run("account.signUp", json!({"name": "Daler", "email": "d@x.co", "password": "longenough"})).unwrap();
    let req = take(&sent, "/api/auth/signup");
    answer(&mut app, &req, 201, &session());
    assert_eq!(app.home.screen, Screen::CreateTeam);
    assert!(frame(&mut app, 1440.0, 900.0, true).iter().any(|t| t == "Set up your team"));

    app.run("account.createTeam", json!({"name": "Inexbrand", "invites": [{"email": "aziz@x.co", "role": "viewer"}]})).unwrap();
    let req = take(&sent, "/api/teams");
    let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
    assert_eq!(body["invites"][0]["role"], "viewer");
    answer(&mut app, &req, 201, &me().teams[0]);
    assert_eq!(app.home.screen, Screen::CreateProject);
    assert!(frame(&mut app, 1440.0, 900.0, false).iter().any(|t| t == "Start your first project"));

    app.run("account.createProject", json!({"name": "Brand", "preset": "A4", "shared": true})).unwrap();
    let req = take(&sent, &format!("/api/teams/{TEAM}/projects"));
    answer(&mut app, &req, 201, &me().teams[0].projects[0]);
    assert_eq!(app.home.screen, Screen::Dashboard);
    assert_eq!(app.home.nav, Nav::Project(PROJECT.into()));
    take(&sent, &format!("view=project:{PROJECT}"));
}

#[test]
fn file_commands_send_their_requests_and_new_designs_go_to_the_shown_project() {
    let (mut app, sent, _) = app(Some(session()));
    let me_req = take(&sent, "/api/me");
    answer(&mut app, &me_req, 200, &me());
    app.home.files = vec![entry("Poster.vectorcraft", &"d".repeat(32))];
    for (cmd, params, method, url) in [
        ("cloud.trash", json!({"id": ID}), "POST", format!("/api/files/{ID}/trash")),
        ("cloud.restore", json!({"id": ID}), "POST", format!("/api/files/{ID}/restore")),
        ("cloud.purge", json!({"id": ID}), "DELETE", format!("/api/files/{ID}")),
        ("cloud.publish", json!({"id": ID}), "POST", format!("/api/files/{ID}/publish")),
        ("cloud.move", json!({"id": ID, "project": PROJECT}), "POST", format!("/api/files/{ID}/move")),
        ("cloud.rename", json!({"id": ID, "name": "B.vectorcraft"}), "PATCH", format!("/api/files/{ID}")),
        ("cloud.copyLink", json!({"id": ID}), "POST", format!("/api/files/{ID}/links")),
        ("account.readNotifications", json!({}), "POST", "/api/me/notifications/read".to_string()),
    ] {
        sent.lock().unwrap().clear();
        app.run(cmd, params).unwrap();
        let r = sent.lock().unwrap().pop().unwrap_or_else(|| panic!("{cmd} sent nothing"));
        assert_eq!((r.method, r.url.as_str()), (method, url.as_str()), "{cmd}");
        assert!(r.headers.iter().any(|(k, _)| k == vectorcraft_cloud::account::SESSION_HEADER), "{cmd}");
    }
    assert!(app.run("cloud.trash", json!({"id": "../etc"})).is_err());

    // New design in a project: a document uploaded at once into that project.
    app.run("home.show", json!({"view": format!("project:{PROJECT}")})).unwrap();
    sent.lock().unwrap().clear();
    app.run("home.newDesign", json!({})).unwrap();
    assert_eq!(app.session.documents().len(), 1);
    let up = take(&sent, "/api/files");
    assert_eq!(up.method, "POST");
    assert!(up.headers.contains(&(vectorcraft_cloud::account::PROJECT_HEADER.into(), PROJECT.into())));
    // The project's A4 preset made the document.
    let a4 = vectorcraft_engine::cmd::newdoc::find(&app.session, "A4").unwrap();
    let ab = app.session.active().unwrap().doc.artboards[0].rect;
    assert!((ab.width() - a4.width).abs() < 0.5, "{ab:?}");
}

#[test]
fn every_screen_draws_in_both_themes_and_at_narrow_sizes() {
    let (mut app, sent, _) = app(Some(session()));
    let me_req = take(&sent, "/api/me");
    answer(&mut app, &me_req, 200, &me());
    let mut trashed = entry("Old.vectorcraft", "x");
    trashed.trashed = Some(1);
    let mut public = entry("Public.vectorcraft", &"d".repeat(32));
    public.public = true;
    app.home.files = vec![entry("Poster.vectorcraft", "someone"), trashed, public];
    for dark in [false, true] {
        for (w, h) in [(1440.0, 900.0), (800.0, 600.0), (380.0, 700.0)] {
            for screen in [Screen::SignIn, Screen::SignUp, Screen::CreateTeam, Screen::CreateProject, Screen::Dashboard] {
                app.home.screen = screen;
                if matches!(screen, Screen::SignIn | Screen::SignUp) {
                    app.home.session = None;
                } else {
                    app.home.session = Some(session());
                }
                frame(&mut app, w, h, dark);
            }
            app.home.screen = Screen::Dashboard;
            for nav in [
                Nav::Home,
                Nav::Recents,
                Nav::Community,
                Nav::Shared,
                Nav::Drafts,
                Nav::Projects,
                Nav::Project(PROJECT.into()),
                Nav::Resources,
                Nav::Trash,
            ] {
                app.home.nav = nav;
                app.home.listed = Some((app.home.nav.id(), String::new()));
                for list in [false, true] {
                    app.home.as_list = list;
                    frame(&mut app, w, h, dark);
                }
            }
        }
    }
    app.home.nav = Nav::Projects;
    let texts = frame(&mut app, 1440.0, 900.0, false);
    assert!(texts.iter().any(|t| t == "Brand") && texts.iter().any(|t| t == "New project"), "{texts:?}");
}

#[test]
fn without_a_cloud_service_home_is_the_dashboard_of_this_device() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), vectorcraft_ui_egui::Services::default());
    let texts = frame(&mut app, 1200.0, 800.0, false);
    assert!(texts.iter().any(|t| t == "Start new") && texts.iter().any(|t| t == "Blank canvas"), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "Community"), "no server, no Community");
    assert!(app.run("account.signIn", json!({"email": "a@b.co", "password": "12345678"})).is_err());
    app.run("home.show", json!({"view": "resources"})).unwrap();
    let texts = frame(&mut app, 1200.0, 800.0, true);
    assert!(texts.iter().any(|t| t == "Templates"), "{texts:?}");
}

#[test]
fn times_read_as_how_long_ago_and_passwords_get_a_strength() {
    assert_eq!(ago(1000, 1030), "just now");
    assert_eq!(ago(0, 41 * 60), "41 min ago");
    assert_eq!(ago(0, 3600), "1 hour ago");
    assert_eq!(ago(0, 2 * 86_400 + 5), "2 days ago");
    assert_eq!(screens::strength(""), 0);
    assert_eq!(screens::strength("abc"), 1);
    assert!(screens::strength("correct horse battery") >= 2);
    assert_eq!(screens::strength("C0rrect-Horse!"), 4);
    assert_eq!(Nav::parse(&Nav::Project(PROJECT.into()).id()), Some(Nav::Project(PROJECT.into())));
    assert_eq!(Nav::parse("project:nope"), None);
}

#[test]
fn the_logo_icons_and_illustrations_decode() {
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        look::mark(ui, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(32.0, 32.0)));
        for art in [look::Art::SignIn, look::Art::SignUp, look::Art::Team, look::Art::Project] {
            look::illustration(ui, art, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 400.0)), 20);
        }
    });
    out.textures_delta.clear();
    let doc = vectorcraft_svg::import(include_str!("../../../assets/brand/bezio-mark.svg")).unwrap();
    assert!(!doc.artboards.is_empty());
    let png = look::document_png(&doc, 120).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
}

/// Home's "Start new" formats each make a document of their size, through home.newDesign.
#[test]
fn the_start_new_formats_make_documents_of_their_size() {
    let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), vectorcraft_ui_egui::Services::default());
    let a4 = vectorcraft_engine::cmd::newdoc::find(&app.session, "A4").unwrap();
    for (params, w, h) in [
        (json!({"preset": "Web 1920×1080"}), 1920.0, 1080.0),
        (json!({"preset": "A4"}), a4.width, a4.height),
        (json!({"preset": "Social Square Post 1080×1080"}), 1080.0, 1080.0),
        (json!({"width": 24, "height": 24, "units": "Pixels"}), 24.0, 24.0),
    ] {
        app.run("home.newDesign", params.clone()).unwrap();
        let ab = app.session.active().unwrap().doc.artboards[0].rect;
        assert!((ab.width() - w).abs() < 0.5 && (ab.height() - h).abs() < 0.5, "{params}: {ab:?}");
    }
    app.run("home.newDesign", json!({})).unwrap();
    assert_eq!(app.session.documents().len(), 5);
}

/// home.arrange sets the filter, the order, the layout and the sidebar, and says what they are.
#[test]
fn home_arrange_sets_how_the_files_show() {
    let (mut app, sent, _) = app(Some(session()));
    let me_req = take(&sent, "/api/me");
    answer(&mut app, &me_req, 200, &me());
    let mine = entry("My poster.vectorcraft", &"d".repeat(32));
    let mut theirs = entry("Their logo.vectorcraft", "someone");
    theirs.meta.id = "1123456789abcdef0123456789abcdef".into();
    app.home.files = vec![mine, theirs];
    app.home.listed = Some((app.home.nav.id(), String::new()));
    let got = app.run("home.arrange", json!({"filter": "mine", "sort": "name", "layout": "list", "sidebar": "collapsed"})).unwrap();
    assert_eq!(got, json!({"filter": "mine", "sort": "name", "layout": "list", "sidebar": "collapsed"}));
    assert!(app.home.as_list && app.home.collapsed);
    let texts = frame(&mut app, 1440.0, 900.0, false);
    assert!(texts.iter().any(|t| t == "My poster") && !texts.iter().any(|t| t == "Their logo"), "{texts:?}");
    app.run("home.arrange", json!({"filter": "shared", "layout": "grid", "sidebar": "expanded"})).unwrap();
    let texts = frame(&mut app, 1440.0, 900.0, true);
    assert!(texts.iter().any(|t| t == "Their logo") && !texts.iter().any(|t| t == "My poster"), "{texts:?}");
    assert!(app.run("home.arrange", json!({"filter": "nope"})).is_err());
    assert!(app.run("home.arrange", json!({"layout": "table"})).is_err());
}

#[test]
fn every_home_icon_decodes() {
    for name in look::ICONS {
        assert!(look::icon_decodes(name), "{name}");
    }
}
