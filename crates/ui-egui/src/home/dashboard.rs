//! The workspace dashboard (Home v3, after shadcn/ui): a sidebar on the window colour (workspace
//! switcher, search, Home / Shared with me / Community / Drafts / Trash, the team's projects, the
//! open documents and the account) and the main card (the header with New design; on Home, the
//! "Start new" formats; the filter, sort and layout bar; the files as a grid of cards or a table).
//! The other views (a project, Shared with me, Drafts, Trash…) share the header, the bar and the
//! grid.
//!
//! Every click runs a command (`home.*`, `cloud.*`, `account.*`, `file.*`).

use egui::{Color32, CornerRadius, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::json;
use vectorcraft_cloud::account::FileEntry;

use super::look::{self, Btn, Palette, Variant};
use super::{Filter, Nav, Sort, Thumb, ago, unix_now};
use crate::VectorcraftApp;

const SIDEBAR_W: f32 = 248.0;
const SIDEBAR_NARROW: f32 = 60.0;
/// The window's margin around the main card.
const INSET: f32 = 8.0;
const CARD_MIN_W: f32 = 220.0;
const GAP: f32 = 16.0;
/// Sidebar rows, menu-item height.
const ROW_H: f32 = 32.0;
/// More projects than this: the rest are in All projects.
const SIDEBAR_PROJECTS: usize = 8;

/// Draw the dashboard in `rect`.
pub fn show(app: &mut VectorcraftApp, ui: &mut Ui, rect: Rect) {
    let p = look::palette(ui);
    ui.painter().rect_filled(rect, 0.0, p.window);
    upload_thumbs(app, ui.ctx());
    let forced = rect.width() < 760.0;
    let narrow = app.home.collapsed || forced;
    let side_w = if narrow { SIDEBAR_NARROW } else { SIDEBAR_W.min(rect.width() * 0.4) };
    let side = Rect::from_min_max(rect.min + vec2(INSET, INSET + 2.0), pos2(rect.left() + side_w - INSET, rect.bottom() - INSET));
    sidebar(app, ui, &p, side, narrow);
    let main = Rect::from_min_max(pos2(rect.left() + side_w, rect.top() + INSET), rect.max - vec2(INSET, INSET));
    ui.painter().add(look::shadow_xs(&p).as_shape(main, CornerRadius::same(12)));
    ui.painter().rect(main, CornerRadius::same(12), p.card, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let mut mc = ui.new_child(egui::UiBuilder::new().max_rect(main.shrink(1.0)).layout(egui::Layout::top_down(egui::Align::Min)));
    mc.set_clip_rect(main.shrink(1.0));
    egui::ScrollArea::vertical().id_salt("home-main").auto_shrink([false, false]).show(&mut mc, |ui| {
        let pad: i8 = if main.width() < 700.0 { 16 } else { 32 };
        egui::Frame::NONE.inner_margin(egui::Margin { left: pad, right: pad, top: 24, bottom: 32 }).show(ui, |ui| {
            ui.set_width((main.width() - 2.0 * f32::from(pad)).max(200.0));
            content(app, ui, &p, forced);
        });
    });
    rename_window(app, ui.ctx(), &p);
    super::refresh(app, false);
}

/// Thumbnails that came since the last frame become textures.
fn upload_thumbs(app: &mut VectorcraftApp, ctx: &egui::Context) {
    for (id, t) in app.home.thumbs.iter_mut() {
        if let Thumb::Image(img) = t {
            let tex = ctx.load_texture(format!("thumb-{id}"), std::mem::take(img), egui::TextureOptions::LINEAR);
            *t = Thumb::Texture(tex);
        }
    }
}

/// Run `cmd`; a failure goes to the status line.
fn run(app: &mut VectorcraftApp, cmd: &str, params: serde_json::Value) {
    if let Err(e) = app.run(cmd, params) {
        app.status(e);
    }
}

fn hand(ui: &Ui, resp: &Response) {
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

// ---- sidebar ----

fn sidebar(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, side: Rect, narrow: bool) {
    let account_h = 52.0;
    let account = Rect::from_min_max(pos2(side.left(), side.bottom() - account_h), side.max);
    let top = Rect::from_min_max(side.min, pos2(side.right(), account.top() - 8.0));
    let mut sc = ui.new_child(egui::UiBuilder::new().max_rect(top).layout(egui::Layout::top_down(egui::Align::Min)));
    sc.set_clip_rect(top.expand(4.0));
    let ui2 = &mut sc;
    ui2.spacing_mut().item_spacing.y = 2.0;
    switcher(app, ui2, p, narrow);
    ui2.add_space(10.0);
    if !narrow {
        search(app, ui2, p);
        ui2.add_space(10.0);
    }
    let online = super::online(app);
    let signed = online && app.home.signed_in();
    let drafts = signed.then(|| app.home.recent.iter().filter(|f| f.project.is_none() && is_mine(app, f)).count());
    nav_item(app, ui2, p, narrow, "home", tl!("Home"), Nav::Home, None);
    if signed {
        nav_item(app, ui2, p, narrow, "users", tl!("Shared with me"), Nav::Shared, app.home.shared_count);
    }
    if online {
        nav_item(app, ui2, p, narrow, "globe", tl!("Community"), Nav::Community, None);
    }
    if signed {
        nav_item(app, ui2, p, narrow, "file", tl!("Drafts"), Nav::Drafts, drafts);
        nav_item(app, ui2, p, narrow, "trash", tl!("Trash"), Nav::Trash, None);
    }
    let room = ui2.available_height();
    egui::ScrollArea::vertical().id_salt("home-side").max_height(room).auto_shrink([false, true]).show(ui2, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        if signed {
            projects_section(app, ui, p, narrow);
        }
        open_documents(app, ui, p, narrow);
    });
    let mut ac = ui.new_child(egui::UiBuilder::new().max_rect(account).layout(egui::Layout::top_down(egui::Align::Min)));
    account_row(app, &mut ac, p, narrow);
}

/// The workspace switcher: the Bezio tile, the team and its size; a click opens the teams menu.
fn switcher(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, narrow: bool) {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 48.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(8), p.muted);
    }
    hand(ui, &resp);
    if narrow {
        look::mark(ui, Rect::from_center_size(r.center(), vec2(32.0, 32.0)));
        if resp.on_hover_text(tl!("Expand sidebar")).clicked() {
            run(app, "home.arrange", json!({"sidebar": "expanded"}));
        }
        return;
    }
    let tile = Rect::from_min_size(pos2(r.left() + 8.0, r.center().y - 16.0), vec2(32.0, 32.0));
    look::mark(ui, tile);
    let (name, sub) = match app.home.current_team() {
        Some(t) => {
            let n = t.members.len().max(1) as u64;
            (t.name.clone(), crate::i18n::trn(crate::i18n::current(), n, "Team · {n} member", "Team · {n} members"))
        }
        None => match &app.home.session {
            Some(s) => (s.user.name.clone(), tl!("Personal workspace").to_string()),
            None => ("Bezio".to_string(), tl!("Files on this device").to_string()),
        },
    };
    let text = Rect::from_min_max(pos2(tile.right() + 10.0, r.top()), pos2(r.right() - 28.0, r.bottom()));
    let clip = ui.painter().with_clip_rect(text);
    clip.text(pos2(text.left(), r.center().y - 8.0), egui::Align2::LEFT_CENTER, name, look::semibold(13.0), p.text);
    clip.text(pos2(text.left(), r.center().y + 9.0), egui::Align2::LEFT_CENTER, sub, look::regular(12.0), p.text2);
    look::icon(ui, "unfold", Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(16.0, 16.0)), p.text2);
    workspace_menu(app, &resp);
}

/// Teams to switch to, new team and project, sign in or out.
fn workspace_menu(app: &mut VectorcraftApp, resp: &Response) {
    egui::Popup::menu(resp).show(|ui| {
        ui.set_min_width(224.0);
        let teams: Vec<(String, String)> =
            app.home.me.as_ref().map(|m| m.teams.iter().map(|t| (t.id.clone(), t.name.clone())).collect()).unwrap_or_default();
        if !teams.is_empty() {
            ui.label(egui::RichText::new(tl!("Teams")).small());
            let current = app.home.current_team().map(|t| t.id.clone());
            for (id, n) in teams {
                if ui.selectable_label(current.as_deref() == Some(id.as_str()), n).clicked() {
                    run(app, "home.show", json!({"view": "home", "team": id}));
                }
            }
            ui.separator();
        }
        if app.home.signed_in() {
            if ui.button(tl!("New team…")).clicked() {
                app.home.setup_flow = false;
                run(app, "account.screen", json!({"screen": "createTeam"}));
            }
            if app.home.current_team().is_some() && ui.button(tl!("New project…")).clicked() {
                app.home.setup_flow = false;
                run(app, "account.screen", json!({"screen": "createProject"}));
            }
        } else if super::online(app) {
            if ui.button(tl!("Sign in")).clicked() {
                run(app, "account.screen", json!({"screen": "signIn"}));
            }
            if ui.button(tl!("Create account")).clicked() {
                run(app, "account.screen", json!({"screen": "signUp"}));
            }
        } else {
            ui.label(tl!("Accounts are in the web app."));
        }
    });
}

/// The account at the bottom: avatar, name, email and the settings menu.
fn account_row(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, narrow: bool) {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 52.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(8), p.muted);
    }
    hand(ui, &resp);
    let (name, sub, initials, color) = match &app.home.session {
        Some(s) => (s.user.name.clone(), s.user.email.clone(), vectorcraft_cloud::account::initials(&s.user.name), s.user.color),
        None => (tl!("Not signed in").to_string(), tl!("Files on this device").to_string(), "?".to_string(), 3),
    };
    if narrow {
        look::avatar(ui, r.center(), 32.0, &initials, color);
    } else {
        look::avatar(ui, pos2(r.left() + 24.0, r.center().y), 32.0, &initials, color);
        let tx = r.left() + 48.0;
        let clip = ui.painter().with_clip_rect(Rect::from_min_max(r.min, pos2(r.right() - 32.0, r.bottom())));
        clip.text(pos2(tx, r.center().y - 8.0), egui::Align2::LEFT_CENTER, name, look::medium(13.0), p.text);
        clip.text(pos2(tx, r.center().y + 9.0), egui::Align2::LEFT_CENTER, sub, look::regular(12.0), p.text2);
        look::icon(ui, "settings", Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(16.0, 16.0)), p.text2);
    }
    let resp = resp.on_hover_text(tl!("Settings"));
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(224.0);
        let dark = p.dark;
        if ui.button(if dark { tl!("Light theme") } else { tl!("Dark theme") }).clicked() {
            run(app, "window.brightness", json!({ "brightness": if dark { "light" } else { "dark" } }));
        }
        ui.separator();
        if app.home.signed_in() {
            if ui.button(tl!("Sign out")).clicked() {
                run(app, "account.signOut", json!({}));
            }
        } else if super::online(app) && ui.button(tl!("Sign in")).clicked() {
            run(app, "account.screen", json!({"screen": "signIn"}));
        }
    });
}

fn search(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
    let id = egui::Id::unique("home-search");
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    ui.painter().add(look::shadow_xs(p).as_shape(r, CornerRadius::same(6)));
    ui.painter().rect(r, CornerRadius::same(6), p.card, Stroke::new(1.0, p.input), StrokeKind::Inside);
    if focused {
        look::focus_ring(ui, p, r, 6);
    }
    look::icon(ui, "search", Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), vec2(16.0, 16.0)), p.text2);
    let keys = if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl K" };
    let kl = look::kbd(ui, p, r.right() - 6.0, r.center().y, keys);
    let typing = ui.ctx().memory(|m| m.focused().is_some());
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K))
        || !typing && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Slash))
    {
        ui.ctx().memory_mut(|m| m.request_focus(id));
    }
    let mut q = app.home.query.clone();
    let tr = Rect::from_min_max(pos2(r.left() + 32.0, r.top() + 2.0), pos2(kl - 6.0, r.bottom() - 2.0));
    let edit = egui::TextEdit::singleline(&mut q)
        .id(id)
        .frame(egui::Frame::NONE)
        .hint_text(egui::RichText::new(tl!("Search")).color(p.text2))
        .text_color(p.text)
        .font(look::regular(13.0))
        .align(egui::Align2::LEFT_CENTER)
        .margin(egui::Margin::ZERO);
    if ui.put(tr, edit).changed() {
        run(app, "home.search", json!({ "query": q }));
    }
}

/// A sidebar row: icon, label, count; the active one on the muted fill.
fn side_row(ui: &mut Ui, p: &Palette, narrow: bool, icon_name: &str, label: &str, active: bool, count: Option<usize>) -> Response {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::click());
    if active || resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(6), p.muted);
    }
    let ic = if narrow {
        Rect::from_center_size(r.center(), vec2(16.0, 16.0))
    } else {
        Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), vec2(16.0, 16.0))
    };
    look::icon(ui, icon_name, ic, if active { p.text } else { p.text2 });
    hand(ui, &resp);
    if narrow {
        return resp.on_hover_text(label);
    }
    let mut right = r.right() - 10.0;
    if let Some(n) = count.filter(|n| *n > 0) {
        let g = ui.painter().layout_no_wrap(n.to_string(), look::regular(12.0), p.text2);
        ui.painter().galley(pos2(right - g.size().x, r.center().y - g.size().y / 2.0), g.clone(), p.text2);
        right -= g.size().x + 8.0;
    }
    let font = if active { look::medium(13.0) } else { look::regular(13.0) };
    ui.painter().with_clip_rect(Rect::from_min_max(r.min, pos2(right, r.bottom()))).text(
        pos2(r.left() + 36.0, r.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        p.text,
    );
    resp
}

#[allow(clippy::too_many_arguments)] // The row's look and what it shows.
fn nav_item(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, narrow: bool, icon_name: &str, label: &str, nav: Nav, count: Option<usize>) {
    let active = app.home.nav == nav || nav == Nav::Home && app.home.nav == Nav::Recents;
    if side_row(ui, p, narrow, icon_name, label, active, count).clicked() {
        run(app, "home.show", json!({ "view": nav.id() }));
    }
}

/// A sidebar group's header: its label (a link to `nav` if given) and a + button.
fn group(ui: &mut Ui, p: &Palette, label: &str, narrow: bool, plus: Option<&str>) -> (bool, bool) {
    ui.add_space(14.0);
    let w = ui.available_width();
    if narrow {
        let (r, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
        ui.painter().hline(r.x_range().shrink(12.0), r.center().y, Stroke::new(1.0, p.border));
        ui.add_space(6.0);
        return (false, false);
    }
    let (r, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
    let color = if resp.hovered() { p.text } else { p.text2 };
    ui.painter().text(pos2(r.left() + 10.0, r.center().y), egui::Align2::LEFT_CENTER, label, look::medium(12.0), color);
    let mut plus_clicked = false;
    if let Some(tip) = plus {
        let pr = Rect::from_center_size(pos2(r.right() - 14.0, r.center().y), vec2(22.0, 22.0));
        let pb = ui.interact(pr, ui.scope_id().with(("home-group-plus", label)), Sense::click()).on_hover_text(tip);
        if pb.hovered() {
            ui.painter().rect_filled(pr, CornerRadius::same(6), p.muted);
        }
        look::icon(ui, "plus", pr.shrink(4.0), if pb.hovered() { p.text } else { p.text2 });
        hand(ui, &pb);
        plus_clicked = pb.clicked();
    }
    (resp.clicked() && !plus_clicked, plus_clicked)
}

/// The current team's projects: a colour square, the name and the number of files.
fn projects_section(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, narrow: bool) {
    let team = app.home.current_team().cloned();
    let (all, new) = group(ui, p, tl!("Projects"), narrow, team.as_ref().map(|_| tl!("New project")));
    if all {
        run(app, "home.show", json!({"view": "projects"}));
    }
    if new {
        app.home.setup_flow = false;
        run(app, "account.screen", json!({"screen": "createProject"}));
    }
    let Some(team) = team else {
        if side_row(ui, p, narrow, "plus", tl!("Create a team"), false, None).clicked() {
            app.home.setup_flow = false;
            run(app, "account.screen", json!({"screen": "createTeam"}));
        }
        return;
    };
    for (i, pr) in team.projects.iter().enumerate().take(SIDEBAR_PROJECTS) {
        let w = ui.available_width();
        let (r, resp) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::click());
        let active = app.home.nav == Nav::Project(pr.id.clone());
        if active || resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::same(6), p.muted);
        }
        let sq_c = if narrow { r.center() } else { pos2(r.left() + 18.0, r.center().y) };
        ui.painter().rect_filled(Rect::from_center_size(sq_c, vec2(10.0, 10.0)), CornerRadius::same(3), look::project_color(i));
        hand(ui, &resp);
        let resp = if narrow {
            resp.on_hover_text(&pr.name)
        } else {
            let g = ui.painter().layout_no_wrap(pr.files.to_string(), look::regular(12.0), p.text2);
            let gx = r.right() - 10.0 - g.size().x;
            ui.painter().galley(pos2(gx, r.center().y - g.size().y / 2.0), g, p.text2);
            let font = if active { look::medium(13.0) } else { look::regular(13.0) };
            ui.painter().with_clip_rect(Rect::from_min_max(r.min, pos2(gx - 8.0, r.bottom()))).text(
                pos2(r.left() + 36.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                &pr.name,
                font,
                p.text,
            );
            resp
        };
        if resp.clicked() {
            run(app, "home.show", json!({ "view": format!("project:{}", pr.id) }));
        }
    }
    if team.projects.len() > SIDEBAR_PROJECTS && side_row(ui, p, narrow, "more", tl!("All projects"), app.home.nav == Nav::Projects, None).clicked() {
        run(app, "home.show", json!({"view": "projects"}));
    }
}

/// The documents open in the app: a click goes back to one.
fn open_documents(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, narrow: bool) {
    let docs: Vec<String> = app.session.documents().iter().map(|d| d.doc.title.clone()).collect();
    if docs.is_empty() {
        return;
    }
    group(ui, p, tl!("Open documents"), narrow, None);
    for (i, title) in docs.iter().enumerate().take(4) {
        if side_row(ui, p, narrow, "file", title, false, None).clicked() {
            app.ui.home = None;
            run(app, "document.activate", json!({ "index": i }));
        }
    }
}

// ---- main card ----

fn content(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, forced_narrow: bool) {
    header(app, ui, p, forced_narrow);
    ui.add_space(24.0);
    let signed = app.home.signed_in();
    match app.home.nav.clone() {
        Nav::Home | Nav::Recents => {
            start_new(app, ui, p);
            ui.add_space(32.0);
            bar(app, ui, p);
            ui.add_space(16.0);
            if signed {
                files(app, ui, p);
            } else {
                local_files(app, ui, p);
            }
        }
        Nav::Projects => projects(app, ui, p),
        Nav::Resources => templates(app, ui, p),
        _ => {
            bar(app, ui, p);
            ui.add_space(16.0);
            files(app, ui, p);
        }
    }
}

fn nav_title(app: &VectorcraftApp) -> String {
    match &app.home.nav {
        Nav::Home | Nav::Recents => tl!("Home").into(),
        Nav::Community => tl!("Community").into(),
        Nav::Shared => tl!("Shared with me").into(),
        Nav::Drafts => tl!("Drafts").into(),
        Nav::Projects => tl!("All projects").into(),
        Nav::Project(id) => app.home.project(id).map_or_else(|| tl!("Project").to_string(), |p| p.name.clone()),
        Nav::Resources => tl!("Templates").into(),
        Nav::Trash => tl!("Trash").into(),
    }
}

/// The title, notifications, Import and New design.
fn header(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, forced_narrow: bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if !forced_narrow {
            let collapsed = app.home.collapsed;
            let tip = if collapsed { tl!("Expand sidebar") } else { tl!("Collapse sidebar") };
            if look::icon_button(ui, p, "sidebar", 28.0, Variant::Ghost, tip).clicked() {
                run(app, "home.arrange", json!({ "sidebar": if collapsed { "expanded" } else { "collapsed" } }));
            }
        }
        if matches!(app.home.nav, Nav::Project(_) | Nav::Resources)
            && look::icon_button(ui, p, "arrow-left", 28.0, Variant::Ghost, tl!("All projects")).clicked()
        {
            let back = if app.home.nav == Nav::Resources { "home" } else { "projects" };
            run(app, "home.show", json!({ "view": back }));
        }
        ui.label(egui::RichText::new(nav_title(app)).font(look::semibold(22.0)).color(p.text));
        if app.home.loading {
            ui.add(egui::Spinner::new().size(14.0).color(p.text2));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if look::btn(ui, p, Btn::new(tl!("New design"), Variant::Brand).lead("plus")).clicked() {
                run(app, "home.newDesign", json!({}));
            }
            if look::btn(ui, p, Btn::new(tl!("Import"), Variant::Outline).lead("import")).clicked() {
                run(app, "file.open", json!({}));
            }
            if app.home.signed_in() {
                bell(app, ui, p);
            }
        });
    });
}

fn bell(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette) {
    let resp = look::icon_button(ui, p, "bell", 32.0, Variant::Outline, tl!("Notifications"));
    let unread = app.home.unread();
    if unread > 0 {
        ui.painter().circle(resp.rect.right_top() + vec2(-8.0, 8.0), 3.5, p.danger, Stroke::new(1.5, p.card));
    }
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(320.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tl!("Notifications")).font(look::semibold(14.0)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if unread > 0 && ui.small_button(tl!("Mark all read")).clicked() {
                    run(app, "account.readNotifications", json!({}));
                }
            });
        });
        ui.separator();
        if app.home.notifications.is_empty() {
            ui.label(egui::RichText::new(tl!("Nothing new.")).color(p.text2));
        }
        let now = unix_now();
        for n in app.home.notifications.iter().take(20) {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                if !n.read {
                    ui.painter().circle_filled(dot.center(), 3.0, p.accent);
                }
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(crate::i18n::msg(&n.text)).color(p.text));
                    ui.label(egui::RichText::new(ago(n.at, now)).small().color(p.text2));
                });
            });
            ui.add_space(4.0);
        }
    });
}

fn is_mine(app: &VectorcraftApp, f: &FileEntry) -> bool {
    app.home.session.as_ref().is_some_and(|s| f.owner.id == s.user.id)
}

// ---- Start new ----

/// A format: title, size line, the outline's proportions, `home.newDesign`'s params.
type Format = (&'static str, String, (f32, f32), serde_json::Value);

fn formats() -> [Format; 5] {
    [
        (tl!("Blank canvas"), tl!("Default size").to_string(), (612.0, 792.0), json!({})),
        (tl!("Presentation"), "1920 × 1080".to_string(), (1920.0, 1080.0), json!({"preset": "Web 1920×1080"})),
        (tl!("Poster"), "A4".to_string(), (210.0, 297.0), json!({"preset": "A4"})),
        (tl!("Social post"), "1080 × 1080".to_string(), (1080.0, 1080.0), json!({"preset": "Social Square Post 1080×1080"})),
        (tl!("Icon"), "24 × 24".to_string(), (24.0, 24.0), json!({"width": 24, "height": 24, "units": "Pixels"})),
    ]
}

/// "Start new": a tile per format, each a new document of that size.
fn start_new(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tl!("Start new")).font(look::semibold(14.0)).color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if look::btn(ui, p, Btn::new(tl!("Templates"), Variant::Ghost).trail("chevron-right").height(28.0)).clicked() {
                run(app, "home.show", json!({"view": "resources"}));
            }
        });
    });
    ui.add_space(8.0);
    let w = ui.available_width();
    let gap = 12.0;
    let cols = (((w + gap) / (170.0 + gap)).floor() as usize).clamp(1, 5);
    let tile_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let mut chosen = None;
    let formats = formats();
    for row in formats.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (title, size, (fw, fh), params) in row {
                let (r, resp) = ui.allocate_exact_size(vec2(tile_w, 68.0), Sense::click());
                let hovered = resp.hovered();
                ui.painter().add(look::shadow_xs(p).as_shape(r, CornerRadius::same(8)));
                ui.painter().rect(r, CornerRadius::same(8), if hovered { p.muted } else { p.card }, Stroke::new(1.0, p.border), StrokeKind::Inside);
                let bx = Rect::from_min_size(pos2(r.left() + 12.0, r.center().y - 22.0), vec2(44.0, 44.0));
                ui.painter().rect_filled(bx, CornerRadius::same(6), if hovered { p.card } else { p.muted });
                let k = 24.0 / fw.max(*fh).max(1.0);
                let shape = Rect::from_center_size(bx.center(), vec2((fw * k).max(6.0), (fh * k).max(6.0)));
                ui.painter().rect_stroke(shape, CornerRadius::same(2), Stroke::new(1.5, p.text2), StrokeKind::Inside);
                let clip = ui.painter().with_clip_rect(r.shrink(4.0));
                clip.text(pos2(bx.right() + 12.0, r.center().y - 9.0), egui::Align2::LEFT_CENTER, *title, look::medium(13.0), p.text);
                clip.text(pos2(bx.right() + 12.0, r.center().y + 10.0), egui::Align2::LEFT_CENTER, size, look::regular(12.0), p.text2);
                hand(ui, &resp);
                if resp.clicked() {
                    chosen = Some(params.clone());
                }
            }
        });
        ui.add_space(gap);
    }
    if let Some(params) = chosen {
        run(app, "home.newDesign", params);
    }
}

// ---- the bar: filter, sort, layout ----

/// Whether the filter means something in the view shown (Drafts and Trash are all the person's,
/// Shared with me all others').
fn filters(app: &VectorcraftApp) -> bool {
    app.home.signed_in() && !matches!(app.home.nav, Nav::Drafts | Nav::Trash | Nav::Shared)
}

fn bar(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette) {
    let signed = app.home.signed_in();
    ui.horizontal(|ui| {
        ui.set_min_height(32.0);
        if filters(app) {
            let labels = [tl!("Recently viewed"), tl!("Shared with me"), tl!("Mine")];
            let at = Filter::ALL.iter().position(|f| *f == app.home.filter).unwrap_or(0);
            if let Some(i) = look::segmented(ui, p, &labels, at, "home-filter")
                && let Some(f) = Filter::ALL.get(i)
            {
                run(app, "home.arrange", json!({ "filter": f.id() }));
            }
        } else if !signed {
            ui.label(egui::RichText::new(tl!("Recents")).font(look::semibold(14.0)).color(p.text));
        }
        if !signed {
            return;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            layout_toggle(app, ui, p);
            sort_menu(app, ui, p);
        });
    });
}

fn sort_label(s: Sort) -> &'static str {
    match s {
        Sort::Viewed => tl!("Last viewed"),
        Sort::Edited => tl!("Last edited"),
        Sort::Name => tl!("Name"),
    }
}

fn sort_menu(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette) {
    let resp = look::btn(ui, p, Btn::new(sort_label(app.home.sort), Variant::Ghost).trail("chevron-down"));
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(160.0);
        for s in Sort::ALL {
            if ui.selectable_label(app.home.sort == s, sort_label(s)).clicked() {
                run(app, "home.arrange", json!({ "sort": s.id() }));
            }
        }
    });
}

/// Grid / list: two icon buttons in one bordered group.
fn layout_toggle(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette) {
    let (r, _) = ui.allocate_exact_size(vec2(64.0, 32.0), Sense::hover());
    ui.painter().add(look::shadow_xs(p).as_shape(r, CornerRadius::same(6)));
    ui.painter().rect(r, CornerRadius::same(6), p.card, Stroke::new(1.0, p.input), StrokeKind::Inside);
    for (i, (icon_name, list, tip)) in [("grid", false, tl!("Grid")), ("list", true, tl!("List"))].into_iter().enumerate() {
        let br = Rect::from_min_size(pos2(r.left() + 3.0 + 29.0 * i as f32, r.top() + 3.0), vec2(29.0, 26.0));
        let resp = ui.interact(br, ui.scope_id().with(("home-layout", i)), Sense::click()).on_hover_text(tip);
        let on = app.home.as_list == list;
        if on || resp.hovered() {
            ui.painter().rect_filled(br, CornerRadius::same(4), p.muted);
        }
        look::icon(ui, icon_name, Rect::from_center_size(br.center(), vec2(16.0, 16.0)), if on { p.text } else { p.text2 });
        hand(ui, &resp);
        if resp.clicked() && !on {
            run(app, "home.arrange", json!({ "layout": if list { "list" } else { "grid" } }));
        }
    }
}

// ---- files ----

/// The listed files the filter keeps, in the chosen order.
fn visible(app: &VectorcraftApp) -> Vec<FileEntry> {
    let mut files: Vec<FileEntry> = app
        .home
        .files
        .iter()
        .filter(|f| {
            !filters(app)
                || match app.home.filter {
                    Filter::Recent => true,
                    Filter::Shared => !is_mine(app, f),
                    Filter::Mine => is_mine(app, f),
                }
        })
        .cloned()
        .collect();
    match app.home.sort {
        // Recents come in the order they were opened; elsewhere "viewed" falls back to edited.
        Sort::Viewed if matches!(app.home.nav, Nav::Home | Nav::Recents) => {}
        Sort::Viewed => files.sort_by_key(|f| std::cmp::Reverse(f.viewed.max(f.meta.updated))),
        Sort::Edited => files.sort_by_key(|f| std::cmp::Reverse(f.meta.updated)),
        Sort::Name => files.sort_by_key(|f| f.meta.name.to_lowercase()),
    }
    files
}

/// An empty view: one line and, when there is one, the obvious thing to do; whether it was clicked.
fn empty(ui: &mut Ui, p: &Palette, line: &str, action: Option<(&str, Option<&str>)>) -> bool {
    let mut clicked = false;
    ui.add_space(48.0);
    ui.vertical_centered(|ui| {
        ui.label(egui::RichText::new(line).font(look::regular(14.0)).color(p.text2));
        if let Some((text, lead)) = action {
            ui.add_space(12.0);
            let mut b = Btn::new(text, Variant::Outline);
            b.lead = lead;
            clicked = look::btn(ui, p, b).clicked();
        }
    });
    ui.add_space(48.0);
    clicked
}

fn files(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette) {
    let files = visible(app);
    if files.is_empty() {
        if app.home.loading {
            return;
        }
        let new = (tl!("New design"), Some("plus"));
        if !app.home.query.trim().is_empty() {
            if empty(ui, p, tl!("No files match"), Some((tl!("Clear"), Some("x")))) {
                run(app, "home.search", json!({"query": ""}));
            }
        } else if !app.home.files.is_empty() {
            if empty(ui, p, tl!("No files match"), Some((tl!("Show all"), None))) {
                run(app, "home.arrange", json!({"filter": "recent"}));
            }
        } else {
            let (line, action) = match app.home.nav {
                Nav::Trash => (tl!("The trash is empty"), None),
                Nav::Community => (tl!("Nothing published yet"), None),
                Nav::Shared => (tl!("Nothing shared with you yet"), None),
                Nav::Project(_) => (tl!("This project is empty"), Some(new)),
                _ => (tl!("No files yet"), Some(new)),
            };
            if empty(ui, p, line, action) {
                run(app, "home.newDesign", json!({}));
            }
        }
        return;
    }
    for f in &files {
        super::want_thumb(app, f);
    }
    if app.home.as_list {
        table(app, ui, p, &files);
        return;
    }
    let w = ui.available_width();
    let cols = (((w + GAP) / (CARD_MIN_W + GAP)).floor() as usize).clamp(1, 6);
    let card_w = (w - GAP * (cols as f32 - 1.0)) / cols as f32;
    for row in files.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for f in row {
                file_card(app, ui, p, f, card_w);
            }
        });
        ui.add_space(20.0);
    }
}

/// The people editing `f` live now (this person's room), others first: (name, colour); `None`
/// when nobody else is in it.
fn live_people(app: &VectorcraftApp, f: &FileEntry) -> Option<(usize, Vec<(String, Color32)>)> {
    let room = app.live.room.as_ref()?;
    if room.file.id != f.meta.id || room.you.is_none() || room.peers.is_empty() {
        return None;
    }
    let editing = room.peers.iter().filter(|x| x.edit).count() + usize::from(room.edit);
    let people = room.peers.iter().map(|x| (x.name.clone(), Color32::from_rgb(x.color[0], x.color[1], x.color[2]))).collect();
    Some((editing, people))
}

/// A small pill on a thumbnail at `at` (top left); its width.
fn thumb_pill(ui: &Ui, p: &Palette, at: egui::Pos2, text: &str, dot: Option<Color32>) -> f32 {
    let g = ui.painter().layout_no_wrap(text.to_string(), look::medium(11.0), p.text);
    let dw = if dot.is_some() { 12.0 } else { 0.0 };
    let r = Rect::from_min_size(at, vec2(g.size().x + 16.0 + dw, 22.0));
    ui.painter().add(look::shadow_xs(p).as_shape(r, CornerRadius::same(11)));
    ui.painter().rect(r, CornerRadius::same(11), p.card, Stroke::new(1.0, p.border), StrokeKind::Inside);
    if let Some(c) = dot {
        ui.painter().circle_filled(pos2(r.left() + 11.0, r.center().y), 3.0, c);
    }
    ui.painter().galley(pos2(r.left() + 8.0 + dw, r.center().y - g.size().y / 2.0), g, p.text);
    r.width()
}

/// "Brand · 2 min ago": where the file is and when it was edited.
fn meta_line(app: &VectorcraftApp, f: &FileEntry) -> String {
    let now = unix_now();
    if let Some(at) = f.trashed {
        return crate::i18n::fmt(tl!("Deleted {when}"), &[("when", &ago(at, now))]);
    }
    let place = match f.project.as_deref().and_then(|id| app.home.project(id)) {
        Some(pr) => pr.name.clone(),
        None if is_mine(app, f) => tl!("Drafts").to_string(),
        None if !f.owner.name.is_empty() => short_name(&f.owner.name),
        None => tl!("Shared").to_string(),
    };
    format!("{place} · {}", ago(f.meta.updated, now))
}

fn file_card(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, f: &FileEntry, w: f32) {
    let thumb_h = (w * 0.72).round();
    let (r, resp) = ui.allocate_exact_size(vec2(w, thumb_h + 56.0), Sense::click());
    let tr = Rect::from_min_size(r.min, vec2(w, thumb_h));
    let more_r = Rect::from_min_size(pos2(tr.right() - 36.0, tr.top() + 8.0), vec2(28.0, 28.0));
    let more = ui.interact(more_r, ui.scope_id().with(("home-more", &f.meta.id)), Sense::click());
    let hovered = resp.hovered() || more.hovered();
    thumb(app, ui, p, f, tr, 10, hovered);
    // Pills over the thumbnail: people editing now, published.
    let mut px = tr.left() + 8.0;
    let live = live_people(app, f);
    if let Some((n, _)) = &live
        && *n > 0
    {
        let text = crate::i18n::fmt(tl!("{n} editing"), &[("n", &n.to_string())]);
        px += thumb_pill(ui, p, pos2(px, tr.top() + 8.0), &text, Some(p.success)) + 6.0;
    }
    if f.public && f.trashed.is_none() {
        thumb_pill(ui, p, pos2(px, tr.top() + 8.0), tl!("Public"), None);
    }
    if hovered {
        ui.painter().add(look::shadow_xs(p).as_shape(more_r, CornerRadius::same(6)));
        let fill = if more.hovered() { p.muted } else { p.card };
        ui.painter().rect(more_r, CornerRadius::same(6), fill, Stroke::new(1.0, p.border), StrokeKind::Inside);
        look::icon(ui, "more", Rect::from_center_size(more_r.center(), vec2(16.0, 16.0)), p.text);
    }
    // The people: the owner, then whoever is in the file now.
    let mut people: Vec<(String, Color32)> = vec![(owner_initials(f), look::avatar_color(f.owner.color))];
    if let Some((_, others)) = live {
        people.extend(others.into_iter().map(|(n, c)| (vectorcraft_cloud::account::initials(&n), c)));
    }
    let shown = people.len().min(3);
    let size = 24.0;
    let stack_w = size + shown.saturating_sub(1) as f32 * (size - 8.0);
    let cy = tr.bottom() + 28.0;
    for (i, (initials, color)) in people.iter().take(shown).enumerate().rev() {
        let cx = r.right() - stack_w + size / 2.0 + i as f32 * (size - 8.0);
        look::avatar_ringed(ui, pos2(cx, cy), size, initials, *color, p.card);
    }
    let text_r = Rect::from_min_max(pos2(r.left(), tr.bottom()), pos2(r.right() - stack_w - 8.0, r.bottom()));
    let clip = ui.painter().with_clip_rect(text_r);
    clip.text(pos2(r.left() + 2.0, tr.bottom() + 19.0), egui::Align2::LEFT_CENTER, display_name(&f.meta.name), look::medium(14.0), p.text);
    clip.text(pos2(r.left() + 2.0, tr.bottom() + 38.0), egui::Align2::LEFT_CENTER, meta_line(app, f), look::regular(12.0), p.text2);
    if hovered && !more.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    file_menu(app, &more, f, true);
    file_menu(app, &resp.clone().on_hover_text(&f.meta.name), f, false);
    if resp.clicked() && f.trashed.is_none() {
        run(app, "cloud.open", json!({ "id": f.meta.id }));
    }
}

/// The list layout: shadcn's table (a muted 12 pt header row, 1 px dividers, row hover).
fn table(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, files: &[FileEntry]) {
    let w = ui.available_width();
    let wide = w > 720.0;
    let head_h = 36.0;
    let row_h = 52.0;
    let (r, _) = ui.allocate_exact_size(vec2(w, head_h + row_h * files.len() as f32), Sense::hover());
    // Columns: name, project, owner, last edited (the middle two when there is room), the menu.
    let actions = 40.0;
    let cols: Vec<(&str, f32)> = if wide {
        vec![(tl!("Name"), 0.40), (tl!("Project"), 0.22), (tl!("Owner"), 0.20), (tl!("Last edited"), 0.18)]
    } else {
        vec![(tl!("Name"), 0.62), (tl!("Last edited"), 0.38)]
    };
    let avail = w - actions;
    let xs: Vec<f32> = cols
        .iter()
        .scan(r.left(), |x, (_, f)| {
            let at = *x;
            *x += avail * f;
            Some(at)
        })
        .collect();
    let cell = |ci: usize, top: f32| -> Rect {
        let x = xs.get(ci).copied().unwrap_or(r.left());
        let next = xs.get(ci + 1).copied().unwrap_or(r.right() - actions);
        Rect::from_min_max(pos2(x + 8.0, top), pos2(next - 8.0, top + row_h))
    };
    let head = Rect::from_min_size(r.min, vec2(w, head_h));
    for ((name, _), x) in cols.iter().zip(&xs) {
        ui.painter().text(pos2(x + 8.0, head.center().y), egui::Align2::LEFT_CENTER, *name, look::medium(12.0), p.text2);
    }
    ui.painter().hline(r.x_range(), head.bottom() - 0.5, Stroke::new(1.0, p.border));
    let now = unix_now();
    let projects: Vec<(String, String)> = app.home.projects().into_iter().map(|pr| (pr.id.clone(), pr.name.clone())).collect();
    for (i, f) in files.iter().enumerate() {
        let top = head.bottom() + i as f32 * row_h;
        let rr = Rect::from_min_size(pos2(r.left(), top), vec2(w, row_h));
        let more_r = Rect::from_center_size(pos2(r.right() - actions / 2.0, rr.center().y), vec2(28.0, 28.0));
        let more = ui.interact(more_r, ui.scope_id().with(("home-more-row", &f.meta.id)), Sense::click());
        let resp = ui.interact(rr, ui.scope_id().with(("home-row", &f.meta.id)), Sense::click());
        if resp.hovered() || more.hovered() {
            ui.painter().rect_filled(rr.shrink2(vec2(0.0, 0.5)), CornerRadius::ZERO, look::mix(p.card, p.muted, 0.6));
        }
        if i + 1 < files.len() {
            ui.painter().hline(r.x_range(), rr.bottom() - 0.5, Stroke::new(1.0, p.border));
        }
        let cy = rr.center().y;
        let c0 = cell(0, top);
        let tr = Rect::from_min_size(pos2(c0.left(), cy - 15.0), vec2(40.0, 30.0));
        thumb(app, ui, p, f, tr, 4, false);
        ui.painter().with_clip_rect(c0).text(
            pos2(tr.right() + 12.0, cy),
            egui::Align2::LEFT_CENTER,
            display_name(&f.meta.name),
            look::medium(13.0),
            p.text,
        );
        let when_col = if wide {
            let c1 = cell(1, top);
            let place = f.project.as_deref().and_then(|id| projects.iter().position(|(pid, _)| pid == id));
            match place.and_then(|pi| projects.get(pi).map(|(_, n)| (pi, n))) {
                Some((pi, name)) => {
                    ui.painter().rect_filled(
                        Rect::from_center_size(pos2(c1.left() + 5.0, cy), vec2(10.0, 10.0)),
                        CornerRadius::same(3),
                        look::project_color(pi),
                    );
                    ui.painter().with_clip_rect(c1).text(pos2(c1.left() + 18.0, cy), egui::Align2::LEFT_CENTER, name, look::regular(13.0), p.text);
                }
                None => {
                    ui.painter().with_clip_rect(c1).text(pos2(c1.left(), cy), egui::Align2::LEFT_CENTER, tl!("Drafts"), look::regular(13.0), p.text2);
                }
            }
            let c2 = cell(2, top);
            look::avatar(ui, pos2(c2.left() + 10.0, cy), 20.0, &owner_initials(f), f.owner.color);
            let who = if f.owner.name.is_empty() { tl!("Someone").to_string() } else { short_name(&f.owner.name) };
            ui.painter().with_clip_rect(c2).text(pos2(c2.left() + 28.0, cy), egui::Align2::LEFT_CENTER, who, look::regular(13.0), p.text);
            3
        } else {
            1
        };
        let cw = cell(when_col, top);
        let when = match f.trashed {
            Some(at) => crate::i18n::fmt(tl!("Deleted {when}"), &[("when", &ago(at, now))]),
            None => ago(f.meta.updated, now),
        };
        ui.painter().with_clip_rect(cw).text(pos2(cw.left(), cy), egui::Align2::LEFT_CENTER, when, look::regular(13.0), p.text2);
        if more.hovered() {
            ui.painter().rect_filled(more_r, CornerRadius::same(6), p.muted);
        }
        look::icon(ui, "more", Rect::from_center_size(more_r.center(), vec2(16.0, 16.0)), if more.hovered() { p.text } else { p.text2 });
        hand(ui, &more);
        file_menu(app, &more, f, true);
        file_menu(app, &resp, f, false);
        if resp.hovered() && !more.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() && f.trashed.is_none() {
            run(app, "cloud.open", json!({ "id": f.meta.id }));
        }
    }
}

/// "Daler Mustafaev" → "Daler M."
fn short_name(name: &str) -> String {
    let mut words = name.split_whitespace();
    match (words.next(), words.next()) {
        (Some(a), Some(b)) => format!("{a} {}.", b.chars().next().map(String::from).unwrap_or_default()),
        (Some(a), None) => a.to_string(),
        _ => name.to_string(),
    }
}

/// `f`'s thumbnail in `r` (or a placeholder), with a border that darkens on hover.
fn thumb(app: &VectorcraftApp, ui: &Ui, p: &Palette, f: &FileEntry, r: Rect, radius: u8, hovered: bool) {
    match app.home.thumbs.get(&f.meta.id) {
        Some(Thumb::Texture(t)) => {
            ui.painter().rect_filled(r, CornerRadius::same(radius), p.muted);
            let [tw, th] = t.size().map(|v| v as f32);
            if tw > 0.0 && th > 0.0 {
                let s = (r.width() / tw).min(r.height() / th) * 0.9;
                let ir = Rect::from_center_size(r.center(), vec2(tw * s, th * s));
                ui.painter().image(t.id(), ir, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        }
        _ => placeholder(ui, p, &f.meta.id, r, radius),
    }
    ui.painter().rect_stroke(r, CornerRadius::same(radius), Stroke::new(1.0, if hovered { p.ring } else { p.border }), StrokeKind::Inside);
}

/// A file without a thumbnail yet: the muted fill and a faint shape tinted from its id.
fn placeholder(ui: &Ui, p: &Palette, id: &str, r: Rect, radius: u8) {
    let h = id.bytes().fold(2166136261u32, |h, b| (h ^ u32::from(b)).wrapping_mul(16777619));
    ui.painter().rect_filled(r, CornerRadius::same(radius), p.muted);
    if r.height() < 40.0 {
        return;
    }
    let tint = look::project_color(h as usize % look::PROJECTS.len()).gamma_multiply(if p.dark { 0.35 } else { 0.28 });
    let c = r.center() + vec2(((h >> 3) % 40) as f32 - 20.0, ((h >> 9) % 20) as f32 - 10.0);
    let rad = r.height() * 0.2;
    ui.painter().circle_filled(c - vec2(rad * 0.5, 0.0), rad, tint);
    let sq = Rect::from_center_size(c + vec2(rad * 0.9, rad * 0.4), vec2(rad * 1.3, rad * 1.3));
    ui.painter().rect_filled(sq, CornerRadius::same(4), tint.gamma_multiply(0.7));
}

fn owner_initials(f: &FileEntry) -> String {
    if f.owner.name.is_empty() { "?".into() } else { f.owner.initials() }
}

/// A file name without the native extension (today's `.bezio` or a former one).
fn display_name(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if vectorcraft_format::is_native_ext(ext) => stem.to_string(),
        _ => name.to_string(),
    }
}

/// The file's menu: on the "…" button (`on_click`) and on the card (right-click).
fn file_menu(app: &mut VectorcraftApp, resp: &Response, f: &FileEntry, on_click: bool) {
    let owner = f.meta.access.is_owner();
    let id = f.meta.id.clone();
    let mut chosen: Option<(&str, serde_json::Value)> = None;
    let popup = if on_click { egui::Popup::menu(resp) } else { egui::Popup::context_menu(resp) };
    popup.show(|ui| {
        ui.set_min_width(200.0);
        if f.trashed.is_some() {
            if ui.button(tl!("Restore")).clicked() {
                chosen = Some(("cloud.restore", json!({ "id": id })));
            }
            if ui.button(tl!("Delete forever…")).clicked() {
                chosen = Some(("ui.confirmPurge", json!({ "id": id, "name": f.meta.name })));
            }
            return;
        }
        if ui.button(tl!("Open")).clicked() {
            chosen = Some(("cloud.open", json!({ "id": id })));
        }
        if owner {
            if ui.button(tl!("Copy link")).clicked() {
                chosen = Some(("cloud.copyLink", json!({ "id": id })));
            }
            if ui.button(tl!("Rename…")).clicked() {
                app.home.renaming = Some((id.clone(), display_name(&f.meta.name)));
            }
            let projects: Vec<(String, String)> = app.home.projects().into_iter().map(|p| (p.id.clone(), p.name.clone())).collect();
            ui.menu_button(tl!("Move to"), |ui| {
                if ui.selectable_label(f.project.is_none(), tl!("Drafts")).clicked() {
                    chosen = Some(("cloud.move", json!({ "id": id })));
                }
                for (pid, name) in &projects {
                    if ui.selectable_label(f.project.as_deref() == Some(pid.as_str()), name).clicked() {
                        chosen = Some(("cloud.move", json!({ "id": id, "project": pid })));
                    }
                }
            });
            let publish = if f.public { tl!("Remove from Community") } else { tl!("Publish to Community") };
            if ui.button(publish).clicked() {
                chosen = Some(("cloud.publish", json!({ "id": id, "public": !f.public })));
            }
            ui.separator();
            if ui.button(tl!("Move to trash")).clicked() {
                chosen = Some(("cloud.trash", json!({ "id": id })));
            }
        }
    });
    match chosen {
        Some(("ui.confirmPurge", params)) => {
            let name = params["name"].as_str().unwrap_or_default().to_string();
            crate::dialogs::confirm::ask(
                app,
                &crate::i18n::fmt(tl!("Delete “{name}” forever?"), &[("name", &display_name(&name))]),
                tl!("Every link to it stops working. This can't be undone."),
                "cloud.purge",
                json!({ "id": params["id"] }),
            );
        }
        Some((cmd, params)) => run(app, cmd, params),
        None => {}
    }
}

fn rename_window(app: &mut VectorcraftApp, ctx: &egui::Context, p: &Palette) {
    let Some((id, mut name)) = app.home.renaming.clone() else { return };
    let mut done = None;
    let frame = egui::Frame::NONE
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(24))
        .shadow(egui::epaint::Shadow { offset: [0, 4], blur: 12, spread: 0, color: p.shadow });
    egui::Modal::new(egui::Id::unique("home-rename")).frame(frame).show(ctx, |ui| {
        let w = 360.0;
        ui.set_width(w);
        ui.label(egui::RichText::new(tl!("Rename")).font(look::semibold(16.0)).color(p.text));
        ui.add_space(16.0);
        let (resp, _) = look::field(ui, p, look::Field { label: "", hint: "", icon: None, password: None, link: None, id: "rename" }, &mut name, w);
        if !resp.has_focus() && ui.memory(|m| m.focused().is_none()) {
            resp.request_focus();
        }
        ui.add_space(24.0);
        ui.allocate_ui_with_layout(vec2(w, 36.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if look::primary(ui, p, tl!("Save"), 0.0, false, false).clicked() || resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                done = Some(true);
            }
            if look::secondary(ui, p, tl!("Cancel"), 0.0, None).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                done = Some(false);
            }
        });
    });
    match done {
        Some(true) => {
            app.home.renaming = None;
            let full = if vectorcraft_format::is_native_name(&name) { name } else { format!("{name}.{}", vectorcraft_format::EXTENSION) };
            run(app, "cloud.rename", json!({ "id": id, "name": full }));
        }
        Some(false) => app.home.renaming = None,
        None => app.home.renaming = Some((id, name)),
    }
}

// ---- projects and templates ----

fn projects(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette) {
    let Some(team) = app.home.current_team().cloned() else {
        if empty(ui, p, tl!("No team yet"), Some((tl!("Create a team"), Some("plus")))) {
            run(app, "account.screen", json!({"screen": "createTeam"}));
        }
        return;
    };
    let w = ui.available_width();
    let cols = (((w + GAP) / (CARD_MIN_W + GAP)).floor() as usize).max(1);
    let card_w = (w - GAP * (cols as f32 - 1.0)) / cols as f32;
    let mut items: Vec<Option<(usize, &vectorcraft_cloud::account::Project)>> = team.projects.iter().enumerate().map(Some).collect();
    items.push(None);
    for row in items.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for item in row {
                let (r, resp) = ui.allocate_exact_size(vec2(card_w, 104.0), Sense::click());
                let hovered = resp.hovered();
                ui.painter().add(look::shadow_xs(p).as_shape(r, CornerRadius::same(8)));
                ui.painter().rect(r, CornerRadius::same(8), if hovered { p.muted } else { p.card }, Stroke::new(1.0, p.border), StrokeKind::Inside);
                match item {
                    Some((i, pr)) => {
                        let sq = Rect::from_min_size(r.min + vec2(16.0, 18.0), vec2(12.0, 12.0));
                        ui.painter().rect_filled(sq, CornerRadius::same(3), look::project_color(*i));
                        let clip = ui.painter().with_clip_rect(r.shrink(4.0));
                        clip.text(pos2(r.left() + 16.0, r.top() + 58.0), egui::Align2::LEFT_CENTER, &pr.name, look::medium(14.0), p.text);
                        let files = crate::i18n::trn(crate::i18n::current(), pr.files, "{n} file", "{n} files");
                        let share = if pr.shared { tl!("Shared with the team") } else { tl!("Private") };
                        clip.text(
                            pos2(r.left() + 16.0, r.top() + 80.0),
                            egui::Align2::LEFT_CENTER,
                            format!("{files} · {share}"),
                            look::regular(12.0),
                            p.text2,
                        );
                        if resp.clicked() {
                            run(app, "home.show", json!({ "view": format!("project:{}", pr.id) }));
                        }
                    }
                    None => {
                        look::icon(ui, "plus", Rect::from_center_size(r.center() - vec2(0.0, 12.0), vec2(20.0, 20.0)), p.text2);
                        ui.painter().text(r.center() + vec2(0.0, 16.0), egui::Align2::CENTER_CENTER, tl!("New project"), look::medium(13.0), p.text2);
                        if resp.clicked() {
                            app.home.setup_flow = false;
                            run(app, "account.screen", json!({"screen": "createProject"}));
                        }
                    }
                }
                hand(ui, &resp);
            }
        });
        ui.add_space(GAP);
    }
}

/// Templates: New Document's presets by category; a click starts a design from one.
fn templates(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette) {
    let mut chosen = None;
    for cat in vectorcraft_engine::cmd::newdoc::category_names().filter(|c| !matches!(*c, "Recent" | "Saved")) {
        let Some(presets) = vectorcraft_engine::cmd::newdoc::category(&app.session, cat) else { continue };
        if presets.is_empty() {
            continue;
        }
        ui.label(egui::RichText::new(tl!(cat)).font(look::semibold(14.0)).color(p.text));
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
            for s in presets {
                if preset_card(ui, p, &s).clicked() {
                    chosen = Some(s.name.clone());
                }
            }
        });
        ui.add_space(24.0);
    }
    if let Some(name) = chosen {
        run(app, "home.newDesign", json!({ "preset": name }));
    }
}

/// A preset card: a page-proportioned thumbnail, the name and the size. Returns the card's response.
fn preset_card(ui: &mut Ui, p: &Palette, s: &vectorcraft_engine::cmd::newdoc::DocSettings) -> Response {
    let label = crate::dialogs::preset_name(&s.name).to_string();
    let (r, resp) = ui.allocate_exact_size(vec2(146.0, 150.0), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(r, CornerRadius::same(6), if resp.hovered() { p.muted } else { p.card });
    painter.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, p.border), StrokeKind::Inside);
    let (w, h) = (s.width.max(1e-9), s.height.max(1e-9));
    let k = if w.is_finite() && h.is_finite() { (60.0 / w.max(h)) as f32 } else { 0.0 };
    let page = Rect::from_center_size(r.center_top() + vec2(0.0, 48.0), vec2((w as f32 * k).max(4.0), (h as f32 * k).max(4.0)));
    painter.rect_filled(page.translate(vec2(2.0, 2.0)), 0.0, Color32::from_black_alpha(60));
    painter.rect_filled(page, 0.0, Color32::WHITE);
    let mut job =
        egui::text::LayoutJob::single_section(label.clone(), egui::TextFormat { font_id: look::semibold(11.5), color: p.text, ..Default::default() });
    job.halign = egui::Align::Center;
    job.wrap = egui::text::TextWrapping { max_width: r.width() - 14.0, max_rows: 2, break_anywhere: false, overflow_character: Some('…') };
    let name = ui.ctx().fonts_mut(|f| f.layout_job(job));
    let name_h = name.size().y;
    let painter = ui.painter();
    painter.galley(pos2(r.center().x, r.top() + 94.0), name, p.text);
    painter.text(pos2(r.center().x, r.top() + 98.0 + name_h), egui::Align2::CENTER_TOP, s.size_label(), look::regular(11.0), p.text2);
    resp.on_hover_text(label)
}

/// Without an account: the files opened on this device and the cloud files remembered here.
fn local_files(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette) {
    let recent: Vec<String> = crate::io::recent_files(app).iter().take(24).cloned().collect();
    let cloud: Vec<vectorcraft_cloud::CloudRef> = app.cloud.files.iter().take(24).cloned().collect();
    if recent.is_empty() && cloud.is_empty() {
        if empty(ui, p, tl!("No files yet"), Some((tl!("Import"), Some("import")))) {
            run(app, "file.open", json!({}));
        }
        return;
    }
    let w = ui.available_width();
    let cols = (((w + GAP) / (CARD_MIN_W + GAP)).floor() as usize).clamp(1, 6);
    let card_w = (w - GAP * (cols as f32 - 1.0)) / cols as f32;
    enum Item {
        Path(String),
        Cloud(vectorcraft_cloud::CloudRef),
    }
    let items: Vec<Item> = cloud.into_iter().map(Item::Cloud).chain(recent.into_iter().map(Item::Path)).collect();
    let now = unix_now();
    for row in items.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for item in row {
                let (name, sub, key) = match item {
                    Item::Path(path) => {
                        let pp = std::path::Path::new(path);
                        let name = pp.file_name().map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
                        let folder = pp.parent().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                        (name, folder, path.clone())
                    }
                    Item::Cloud(c) => {
                        let sub = if c.updated > 0 {
                            crate::i18n::fmt(tl!("Edited {when}"), &[("when", &ago(c.updated, now))])
                        } else {
                            crate::cloud::access_label(c.access).to_string()
                        };
                        (display_name(&c.name), sub, c.id.clone())
                    }
                };
                let thumb_h = (card_w * 0.6).round();
                let (r, resp) = ui.allocate_exact_size(vec2(card_w, thumb_h + 56.0), Sense::click());
                let tr = Rect::from_min_size(r.min, vec2(card_w, thumb_h));
                placeholder(ui, p, &key, tr, 10);
                ui.painter().rect_stroke(
                    tr,
                    CornerRadius::same(10),
                    Stroke::new(1.0, if resp.hovered() { p.ring } else { p.border }),
                    StrokeKind::Inside,
                );
                let badge = Rect::from_min_size(tr.min + vec2(8.0, 8.0), vec2(26.0, 26.0));
                ui.painter().rect(badge, CornerRadius::same(6), p.card, Stroke::new(1.0, p.border), StrokeKind::Inside);
                look::icon(
                    ui,
                    if matches!(item, Item::Cloud(_)) { "cloud" } else { "monitor" },
                    Rect::from_center_size(badge.center(), vec2(16.0, 16.0)),
                    p.text2,
                );
                let clip = ui.painter().with_clip_rect(Rect::from_min_max(pos2(r.left(), tr.bottom()), r.max));
                clip.text(pos2(r.left() + 2.0, tr.bottom() + 19.0), egui::Align2::LEFT_CENTER, &name, look::medium(14.0), p.text);
                clip.text(pos2(r.left() + 2.0, tr.bottom() + 38.0), egui::Align2::LEFT_CENTER, &sub, look::regular(12.0), p.text2);
                hand(ui, &resp);
                let resp = resp.on_hover_text(&key);
                if resp.clicked() {
                    match item {
                        Item::Path(path) => {
                            // A failure is reported to the user there.
                            let _ = crate::io::open_reporting(app, path);
                        }
                        Item::Cloud(c) => crate::cloud::open(app, c.clone()),
                    }
                }
            }
        });
        ui.add_space(20.0);
    }
}
