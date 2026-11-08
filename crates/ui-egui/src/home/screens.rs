//! Sign in, sign up, create a team, create a project: a form on the left in shadcn's style
//! (labels above 36 pt fields, default and outline buttons), an illustration on the right (hidden
//! when the window is too narrow for both).

use egui::{CornerRadius, Rect, Sense, Ui, pos2, vec2};
use serde_json::json;
use vectorcraft_cloud::account::{Invite, Role, clean_email, slug_of};

use super::Screen;
use super::look::{self, Art, Field, Palette};
use crate::VectorcraftApp;

/// The canvases a new project offers: (label, New Document preset).
pub const CANVASES: [(&str, &str); 4] =
    [("Desktop", "Web 1920×1080"), ("Mobile", "Phone 390×844"), ("Social post", "Social Square Post 1080×1080"), ("A4 print", "A4")];

const FORM_W: f32 = 380.0;

/// Draw `screen` in `rect`.
pub fn show(app: &mut VectorcraftApp, ui: &mut Ui, rect: Rect, screen: Screen) {
    let p = look::palette(ui.ctx());
    ui.painter().rect_filled(rect, 0.0, p.card);
    let art = match screen {
        Screen::SignIn => Art::SignIn,
        Screen::SignUp => Art::SignUp,
        Screen::CreateTeam => Art::Team,
        _ => Art::Project,
    };
    let wide = rect.width() >= 1000.0;
    let panel_w = if wide { (rect.width() * 0.48).min(688.0) } else { 0.0 };
    if wide {
        let panel = Rect::from_min_max(pos2(rect.right() - 16.0 - panel_w, rect.top() + 16.0), rect.max - vec2(16.0, 16.0));
        look::illustration(ui, art, panel, 16);
    }
    let left = Rect::from_min_max(rect.min + vec2(40.0, 24.0), pos2(rect.right() - panel_w - 56.0, rect.bottom() - 16.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(left).layout(egui::Layout::top_down(egui::Align::Min)));
    let ui = &mut child;
    header(app, ui, &p, screen);
    let footer_h = 24.0;
    let body = Rect::from_min_max(pos2(left.left(), ui.cursor().top() + 8.0), pos2(left.right(), left.bottom() - footer_h - 8.0));
    let scroll = egui::ScrollArea::vertical().id_salt("home-form").max_height(body.height());
    scroll.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.set_min_height(body.height());
        let width = FORM_W.min(left.width() - 12.0).max(200.0);
        ui.vertical_centered(|ui| {
            // Centre the form vertically when it fits.
            let estimate = match screen {
                Screen::SignIn => 420.0,
                Screen::SignUp => 500.0,
                Screen::CreateTeam => 560.0,
                _ => 600.0,
            };
            ui.add_space(((body.height() - estimate) / 2.0).max(8.0));
            ui.allocate_ui_with_layout(vec2(width, 10.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                match screen {
                    Screen::SignIn => sign_in(app, ui, &p, width),
                    Screen::SignUp => sign_up(app, ui, &p, width),
                    Screen::CreateTeam => create_team(app, ui, &p, width),
                    _ => create_project(app, ui, &p, width),
                }
            });
        });
    });
    footer(app, ui, &p, Rect::from_min_max(pos2(left.left(), left.bottom() - footer_h), left.max));
}

fn header(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, screen: Screen) {
    ui.horizontal(|ui| {
        look::logo(ui, p);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match screen {
            Screen::SignIn => {
                if look::link(ui, p, tl!("Create account")).clicked() {
                    let _ = app.run("account.screen", json!({"screen": "signUp"}));
                }
                ui.label(egui::RichText::new(tl!("New to Bezio?")).font(look::regular(13.0)).color(p.text2));
            }
            Screen::SignUp => {
                if look::link(ui, p, tl!("Sign in")).clicked() {
                    let _ = app.run("account.screen", json!({"screen": "signIn"}));
                }
                ui.label(egui::RichText::new(tl!("Already have an account?")).font(look::regular(13.0)).color(p.text2));
            }
            _ => {
                if let Some(s) = &app.home.session {
                    let who = crate::i18n::fmt(tl!("Signed in as {email}"), &[("email", &s.user.email)]);
                    ui.label(egui::RichText::new(who).font(look::regular(13.0)).color(p.text2));
                }
            }
        });
    });
}

fn footer(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, r: Rect) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let ui = &mut child;
    ui.label(egui::RichText::new("© 2026 Bezio").font(look::regular(12.0)).color(p.text2));
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| theme_switch(app, ui, p));
}

/// Light / Dark: the two Bezio themes (the UI brightness).
pub fn theme_switch(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette) {
    let dark = p.dark;
    let (r, resp) = ui.allocate_exact_size(vec2(62.0, 30.0), Sense::click());
    ui.painter().rect_filled(r, CornerRadius::same(8), p.muted);
    let half = |i: f32| Rect::from_min_size(pos2(r.left() + 3.0 + i * 28.0, r.top() + 3.0), vec2(28.0, 24.0));
    let on = half(if dark { 1.0 } else { 0.0 });
    ui.painter().add(look::shadow_xs(p).as_shape(on, CornerRadius::same(6)));
    let edge = if dark { egui::Stroke::new(1.0, p.input) } else { egui::Stroke::NONE };
    ui.painter().rect(on, CornerRadius::same(6), if dark { p.input.gamma_multiply(0.5) } else { p.card }, edge, egui::StrokeKind::Inside);
    let ic = |i: f32| Rect::from_center_size(half(i).center(), vec2(16.0, 16.0));
    look::icon(ui, "sun", ic(0.0), if dark { p.text2 } else { p.text });
    look::icon(ui, "moon", ic(1.0), if dark { p.text } else { p.text2 });
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let resp = resp.on_hover_text(if dark { tl!("Light theme") } else { tl!("Dark theme") });
    if resp.clicked() {
        let to = if dark { "light" } else { "dark" };
        let _ = app.run("window.brightness", json!({ "brightness": to }));
    }
}

fn title(ui: &mut Ui, p: &Palette, h: &str, sub: &str, width: f32) {
    ui.label(egui::RichText::new(h).font(look::semibold(24.0)).color(p.text));
    ui.add_space(6.0);
    let galley = ui.painter().layout(sub.to_string(), look::regular(14.0), p.text2, width);
    let (r, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
    ui.painter().galley(r.min, galley, p.text2);
    ui.add_space(24.0);
}

fn enter_pressed(ui: &Ui, resp: &egui::Response) -> bool {
    resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

fn error(app: &VectorcraftApp, ui: &mut Ui, p: &Palette, width: f32) {
    if let Some(e) = &app.home.error {
        look::error_line(ui, p, e, width);
        ui.add_space(16.0);
    }
}

fn sign_in(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, width: f32) {
    title(ui, p, tl!("Welcome back"), tl!("Sign in to pick up your files where you left them."), width);
    error(app, ui, p, width);
    let f = &mut app.home.form;
    let (r1, _) = look::field(
        ui,
        p,
        Field { label: tl!("Email"), hint: "you@company.com", icon: Some("mail"), password: None, link: None, id: "email" },
        &mut f.email,
        width,
    );
    ui.add_space(16.0);
    let mut show = f.show_password;
    let (r2, forgot) = look::field(
        ui,
        p,
        Field {
            label: tl!("Password"),
            hint: "",
            icon: Some("lock"),
            password: Some(&mut show),
            link: Some(tl!("Forgot password?")),
            id: "password",
        },
        &mut f.password,
        width,
    );
    f.show_password = show;
    if forgot {
        app.home.error = Some("Ask the person who runs your Bezio server to reset your password.".into());
    }
    ui.add_space(16.0);
    let mut remember = app.home.form.remember;
    look::checkbox(ui, p, &mut remember, tl!("Remember me on this device"));
    app.home.form.remember = remember;
    ui.add_space(20.0);
    let submit = look::primary(ui, p, tl!("Sign in"), width, true, app.home.busy).clicked() || enter_pressed(ui, &r1) || enter_pressed(ui, &r2);
    if submit && !app.home.busy {
        let (email, password) = (app.home.form.email.clone(), app.home.form.password.clone());
        if let Err(e) = app.run("account.signIn", json!({"email": email, "password": password})) {
            app.home.error = Some(e);
        }
    }
    ui.add_space(8.0);
    if look::btn(ui, p, look::Btn::new(tl!("Continue without an account"), look::Variant::Ghost).width(width).height(look::FIELD_H)).clicked() {
        let _ = app.run("account.useOffline", json!({}));
    }
}

/// 0–4: how strong `password` looks (length and kinds of characters).
pub fn strength(password: &str) -> usize {
    let n = password.chars().count();
    if n == 0 {
        return 0;
    }
    let kinds = [
        password.chars().any(|c| c.is_lowercase()),
        password.chars().any(|c| c.is_uppercase()),
        password.chars().any(|c| c.is_ascii_digit()),
        password.chars().any(|c| !c.is_alphanumeric()),
    ]
    .iter()
    .filter(|k| **k)
    .count();
    let score = usize::from(n >= 8) + usize::from(n >= 12) + kinds.saturating_sub(1);
    score.clamp(1, 4)
}

fn sign_up(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, width: f32) {
    title(ui, p, tl!("Create your account"), tl!("Free for personal work. No card needed."), width);
    error(app, ui, p, width);
    let f = &mut app.home.form;
    look::field(ui, p, Field { label: tl!("Full name"), hint: "", icon: Some("user"), password: None, link: None, id: "name" }, &mut f.name, width);
    ui.add_space(16.0);
    look::field(
        ui,
        p,
        Field { label: tl!("Email"), hint: "you@company.com", icon: Some("mail"), password: None, link: None, id: "email" },
        &mut f.email,
        width,
    );
    ui.add_space(16.0);
    let mut show = f.show_password;
    let (r, _) = look::field(
        ui,
        p,
        Field { label: tl!("Password"), hint: "", icon: Some("lock"), password: Some(&mut show), link: None, id: "password" },
        &mut f.password,
        width,
    );
    f.show_password = show;
    // Strength: four segments under the field, and what it means.
    let level = strength(&f.password);
    ui.add_space(10.0);
    let (bar, _) = ui.allocate_exact_size(vec2(width, 4.0), Sense::hover());
    let seg = (width - 18.0) / 4.0;
    for i in 0..4 {
        let rr = Rect::from_min_size(pos2(bar.left() + i as f32 * (seg + 6.0), bar.top()), vec2(seg, 4.0));
        let on = i < level;
        let c = match level {
            1 => p.danger,
            2 => p.warning,
            _ => p.success,
        };
        ui.painter().rect_filled(rr, CornerRadius::same(2), if on { c } else { p.muted });
    }
    ui.add_space(6.0);
    let hint = match (f.password.chars().count(), level) {
        (0, _) => tl!("Use at least 8 characters."),
        (1..8, _) => tl!("Too short: use at least 8 characters."),
        (_, 0..=2) => tl!("Fair. Add digits or symbols to make it stronger."),
        (_, 3) => tl!("Good. A symbol would make it strong."),
        _ => tl!("Strong password."),
    };
    ui.label(egui::RichText::new(hint).font(look::regular(12.0)).color(p.text2));
    ui.add_space(16.0);
    let mut agree = f.agree;
    look::checkbox(ui, p, &mut agree, tl!("I agree to the Terms of Service and Privacy Policy"));
    app.home.form.agree = agree;
    ui.add_space(22.0);
    let ready = app.home.form.agree;
    let clicked = look::button(ui, p, tl!("Create account"), width, Some("arrow-right"), true, app.home.busy, ready).clicked();
    if (clicked || enter_pressed(ui, &r) && ready) && !app.home.busy {
        let f = &app.home.form;
        let params = json!({"name": f.name, "email": f.email, "password": f.password});
        if let Err(e) = app.run("account.signUp", params) {
            app.home.error = Some(e);
        }
    }
}

fn stepper(ui: &mut Ui, p: &Palette, step: usize, label: &str, width: f32) {
    ui.horizontal(|ui| {
        let n = crate::i18n::fmt(tl!("Step {n} of 2"), &[("n", &step.to_string())]);
        ui.label(egui::RichText::new(n).font(look::medium(12.0)).color(p.text));
        ui.label(egui::RichText::new(format!("· {label}")).font(look::regular(12.0)).color(p.text2));
    });
    ui.add_space(8.0);
    let (bar, _) = ui.allocate_exact_size(vec2(width, 4.0), Sense::hover());
    let seg = (width - 6.0) / 2.0;
    for i in 0..2 {
        let rr = Rect::from_min_size(pos2(bar.left() + i as f32 * (seg + 6.0), bar.top()), vec2(seg, 4.0));
        ui.painter().rect_filled(rr, CornerRadius::same(2), if i < step { p.primary } else { p.muted });
    }
    ui.add_space(24.0);
}

fn role_label(r: Role) -> &'static str {
    match r {
        Role::Viewer => tl!("Can view"),
        _ => tl!("Can edit"),
    }
}

fn create_team(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, width: f32) {
    stepper(ui, p, 1, tl!("Your team"), width);
    title(ui, p, tl!("Set up your team"), tl!("Teammates share files, projects and comments in one place."), width);
    error(app, ui, p, width);
    // The team's initials, as its avatar shows them.
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
        ui.painter().rect(r, CornerRadius::same(8), p.muted, egui::Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
        let initials = vectorcraft_cloud::account::initials(&app.home.form.team_name);
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, initials, look::semibold(16.0), p.text);
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(tl!("Team avatar")).font(look::medium(13.0)).color(p.text));
            ui.label(egui::RichText::new(tl!("Made from the team's name")).font(look::regular(12.0)).color(p.text2));
        });
    });
    ui.add_space(20.0);
    let f = &mut app.home.form;
    let before = f.team_name.clone();
    look::field(
        ui,
        p,
        Field { label: tl!("Team name"), hint: "Inexbrand", icon: None, password: None, link: None, id: "team" },
        &mut f.team_name,
        width,
    );
    if f.team_name != before && !f.slug_typed {
        f.team_slug = slug_of(&f.team_name);
    }
    ui.add_space(16.0);
    let before = f.team_slug.clone();
    look::field(
        ui,
        p,
        Field { label: tl!("Team address"), hint: "inexbrand", icon: Some("link"), password: None, link: None, id: "slug" },
        &mut f.team_slug,
        width,
    );
    if f.team_slug != before {
        f.slug_typed = true;
    }
    ui.add_space(8.0);
    let addr = crate::i18n::fmt(tl!("Teammates find you at bezio.app/{slug}"), &[("slug", if f.team_slug.is_empty() { "…" } else { &f.team_slug })]);
    ui.label(egui::RichText::new(addr).font(look::regular(12.0)).color(p.text2));
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        look::label(ui, p, tl!("Invite teammates"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(tl!("Optional")).font(look::regular(12.0)).color(p.text2));
        });
    });
    ui.add_space(6.0);
    let role_w = 172.0;
    let mut add = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let f = &mut app.home.form;
        let (r, _) = look::field(
            ui,
            p,
            Field { label: "", hint: "name@company.com", icon: Some("mail"), password: None, link: None, id: "invite" },
            &mut f.invite_email,
            width - role_w - 8.0,
        );
        add = enter_pressed(ui, &r);
        let label = role_label(f.invite_role);
        let resp = look::secondary(ui, p, label, role_w, None);
        egui::Popup::menu(&resp).show(|ui| {
            for role in [Role::Editor, Role::Viewer] {
                if ui.selectable_label(f.invite_role == role, role_label(role)).clicked() {
                    f.invite_role = role;
                }
            }
        });
    });
    if add {
        let f = &mut app.home.form;
        match clean_email(&f.invite_email) {
            Some(email) if !f.invites.iter().any(|i| i.email == email) => {
                f.invites.push(Invite { email, role: f.invite_role });
                f.invite_email.clear();
                app.home.error = None;
            }
            Some(_) => app.home.form.invite_email.clear(),
            None => app.home.error = Some("Enter a valid email address".into()),
        }
    }
    if !app.home.form.invites.is_empty() {
        ui.add_space(10.0);
        let mut remove = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for (i, inv) in app.home.form.invites.iter().enumerate() {
                let text = format!("{} · {}", inv.email, role_label(inv.role));
                let galley = ui.painter().layout_no_wrap(text, look::regular(13.0), p.text);
                let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 60.0, 28.0), Sense::click());
                let fill = if resp.hovered() { p.muted } else { p.card };
                ui.painter().rect(r, CornerRadius::same(14), fill, egui::Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
                look::avatar(ui, pos2(r.left() + 14.0, r.center().y), 20.0, &vectorcraft_cloud::account::initials(&inv.email), i as u8 + 1);
                ui.painter().galley(pos2(r.left() + 30.0, r.center().y - galley.size().y / 2.0), galley, p.text);
                look::icon(ui, "x", Rect::from_center_size(pos2(r.right() - 14.0, r.center().y), vec2(14.0, 14.0)), p.text2);
                if resp.on_hover_text(tl!("Remove")).clicked() {
                    remove = Some(i);
                }
            }
        });
        if let Some(i) = remove {
            app.home.form.invites.remove(i);
        }
    } else {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(tl!("Press Enter to add each email.")).font(look::regular(12.0)).color(p.text2));
    }
    ui.add_space(24.0);
    let half = (width - 12.0) / 2.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        if look::secondary(ui, p, tl!("Skip for now"), half, None).clicked() {
            app.home.setup_flow = false;
            let _ = app.run("account.screen", json!({"screen": "dashboard"}));
        }
        if look::primary(ui, p, tl!("Continue"), half, true, app.home.busy).clicked() && !app.home.busy {
            // An email typed but not added yet goes too.
            let f = &mut app.home.form;
            if let Some(email) = clean_email(&f.invite_email)
                && !f.invites.iter().any(|i| i.email == email)
            {
                f.invites.push(Invite { email, role: f.invite_role });
                f.invite_email.clear();
            }
            let invites: Vec<_> = f.invites.iter().map(|i| json!({"email": i.email, "role": i.role})).collect();
            let params = json!({"name": f.team_name, "slug": f.team_slug, "invites": invites});
            if let Err(e) = app.run("account.createTeam", params) {
                app.home.error = Some(e);
            }
        }
    });
}

fn create_project(app: &mut VectorcraftApp, ui: &mut Ui, p: &Palette, width: f32) {
    stepper(ui, p, 2, tl!("First project"), width);
    title(ui, p, tl!("Start your first project"), tl!("Pick a name and a canvas. You can change both later."), width);
    error(app, ui, p, width);
    let f = &mut app.home.form;
    look::field(
        ui,
        p,
        Field { label: tl!("Project name"), hint: tl!("Brand refresh"), icon: None, password: None, link: None, id: "project" },
        &mut f.project_name,
        width,
    );
    ui.add_space(16.0);
    // The team it goes into.
    let teams: Vec<(String, String)> =
        app.home.me.as_ref().map(|m| m.teams.iter().map(|t| (t.id.clone(), t.name.clone())).collect()).unwrap_or_default();
    let current = app.home.current_team().map(|t| (t.id.clone(), t.name.clone()));
    look::label(ui, p, tl!("Team"));
    ui.add_space(6.0);
    let name = current.as_ref().map_or_else(|| tl!("Create a team first").to_string(), |(_, n)| n.clone());
    let resp = look::btn(ui, p, look::Btn::new(&name, look::Variant::Outline).lead("users").trail("chevron-down").width(width).height(look::FIELD_H));
    egui::Popup::menu(&resp).show(|ui| {
        for (id, n) in &teams {
            if ui.selectable_label(current.as_ref().is_some_and(|(c, _)| c == id), n).clicked() {
                app.home.team = Some(id.clone());
            }
        }
        ui.separator();
        if ui.button(tl!("New team…")).clicked() {
            let _ = app.run("account.screen", json!({"screen": "createTeam"}));
        }
    });
    ui.add_space(16.0);
    look::label(ui, p, tl!("Canvas"));
    ui.add_space(6.0);
    let tile_w = (width - 10.0) / 2.0;
    for row in 0..2 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for col in 0..2 {
                let i = row * 2 + col;
                let Some((label, preset)) = CANVASES.get(i) else { continue };
                let settings = vectorcraft_engine::cmd::newdoc::find(&app.session, preset);
                let (r, resp) = ui.allocate_exact_size(vec2(tile_w, 64.0), Sense::click());
                let sel = app.home.form.canvas == i;
                let stroke = egui::Stroke::new(if sel { 1.5 } else { 1.0 }, if sel { p.primary } else { p.border });
                let hot = resp.hovered() && !sel;
                ui.painter().add(look::shadow_xs(p).as_shape(r, CornerRadius::same(8)));
                ui.painter().rect(r, CornerRadius::same(8), if hot { p.muted } else { p.card }, stroke, egui::StrokeKind::Inside);
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let tile = Rect::from_min_size(pos2(r.left() + 10.0, r.center().y - 20.0), vec2(40.0, 40.0));
                ui.painter().rect_filled(tile, CornerRadius::same(6), if hot { p.card } else { p.muted });
                if let Some(s) = &settings {
                    let k = 22.0 / s.width.max(s.height).max(1.0) as f32;
                    let pr = Rect::from_center_size(tile.center(), vec2((s.width as f32 * k).max(6.0), (s.height as f32 * k).max(6.0)));
                    let edge = egui::Stroke::new(1.5, if sel { p.text } else { p.text2 });
                    ui.painter().rect_stroke(pr, CornerRadius::same(2), edge, egui::StrokeKind::Inside);
                }
                let clip = ui.painter().with_clip_rect(r.shrink(2.0));
                clip.text(pos2(tile.right() + 10.0, r.center().y - 9.0), egui::Align2::LEFT_CENTER, tl!(label), look::medium(13.0), p.text);
                let size = settings.map(|s| format!("{} × {}", s.width.round(), s.height.round())).unwrap_or_default();
                clip.text(pos2(tile.right() + 10.0, r.center().y + 10.0), egui::Align2::LEFT_CENTER, size, look::regular(12.0), p.text2);
                if resp.clicked() {
                    app.home.form.canvas = i;
                }
            }
        });
        ui.add_space(10.0);
    }
    ui.add_space(6.0);
    look::card(ui, p, 14.0, 8, |ui| {
        ui.set_width(width - 30.0);
        ui.horizontal(|ui| {
            let (ir, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            look::icon(ui, "users", ir, p.text2);
            ui.vertical(|ui| {
                let team = current.as_ref().map_or_else(String::new, |(_, n)| n.clone());
                ui.label(egui::RichText::new(crate::i18n::fmt(tl!("Share with {team}"), &[("team", &team)])).font(look::medium(13.0)).color(p.text));
                ui.label(egui::RichText::new(tl!("Everyone on the team can open its files")).font(look::regular(12.0)).color(p.text2));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut on = app.home.form.share_with_team;
                look::toggle(ui, p, &mut on);
                app.home.form.share_with_team = on;
            });
        });
    });
    ui.add_space(24.0);
    let half = (width - 12.0) / 2.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let back = if app.home.setup_flow { tl!("Back") } else { tl!("Cancel") };
        if look::secondary(ui, p, back, half, None).clicked() {
            let to = if app.home.setup_flow { "createTeam" } else { "dashboard" };
            let _ = app.run("account.screen", json!({ "screen": to }));
        }
        if look::primary(ui, p, tl!("Create project"), half, true, app.home.busy).clicked() && !app.home.busy {
            let f = &app.home.form;
            let preset = CANVASES.get(f.canvas).map(|c| c.1).unwrap_or_default();
            let params =
                json!({"name": f.project_name, "preset": preset, "shared": f.share_with_team, "team": app.home.current_team().map(|t| t.id.clone())});
            if let Err(e) = app.run("account.createProject", params) {
                app.home.error = Some(e);
            }
        }
    });
    if app.home.setup_flow {
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            if look::link(ui, p, tl!("Skip for now")).clicked() {
                app.home.setup_flow = false;
                let _ = app.run("account.screen", json!({"screen": "dashboard"}));
            }
        });
    }
}
