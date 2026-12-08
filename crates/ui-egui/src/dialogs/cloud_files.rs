//! File › Cloud Files…: the cloud files remembered on this device, most recent first. Open one,
//! rename or remove it (its owner), forget it here, or open a share link pasted into the field.
//!
//! The window is the app's own (not the framework's dialog host): [`open`] puts its [`Fields`] in
//! the context's memory and [`pump`] draws it each frame until it closes.

use serde_json::Value;

use crate::{VectorcraftApp, cloud};

/// The dialog kind of Cloud Files.
pub const KIND: &str = "cloudFiles";

/// What the window holds between frames.
#[derive(Clone, Debug, Default)]
struct Fields {
    /// The row picked.
    selected: usize,
    /// A pasted share link.
    link: String,
    /// The rename field, for the row in `named`.
    name: String,
    named: Option<usize>,
    /// Remove was clicked once for this row: a second click removes it.
    removing: Option<usize>,
}

/// Where [`Fields`] live in the context's memory while the window is open.
fn state_id() -> egui::Id {
    egui::Id::unique(("bezio-dialog", KIND))
}

/// Whether the window is open.
pub(crate) fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Fields>(state_id()).is_some())
}

/// Open Cloud Files and ask the server what changed since.
pub fn open(app: &mut VectorcraftApp) -> Result<Value, String> {
    if !cloud::available(app) {
        return Err("Cloud files aren't available in this version of the app".into());
    }
    let Some(ctx) = app.ui_ctx.clone() else { return Err("no window".into()) };
    cloud::refresh(app);
    ctx.data_mut(|d| d.insert_temp(state_id(), Fields::default()));
    ctx.request_repaint();
    Ok(Value::Null)
}

/// Draws the window while it is open; its × or a finished action closes it.
pub(crate) fn pump(app: &mut VectorcraftApp, ctx: &egui::Context) {
    let Some(mut fields) = ctx.data(|d| d.get_temp::<Fields>(state_id())) else { return };
    let mut open = true;
    let mut close = false;
    egui::Window::new(tl!("Cloud Files"))
        .id(state_id().with("window"))
        .collapsible(false)
        .resizable(false)
        .min_width(560.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, -40.0))
        .open(&mut open)
        .show(ctx, |ui| close = body(app, ui, &mut fields));
    if open && !close && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        ctx.data_mut(|d| d.insert_temp(state_id(), fields));
    } else {
        ctx.data_mut(|d| d.remove::<Fields>(state_id()));
    }
}

/// A line of dim text.
fn dim(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).weak());
}

/// The window's contents. True when an action finished it (a file opened).
fn body(app: &mut VectorcraftApp, ui: &mut egui::Ui, f: &mut Fields) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        dim(ui, tl!("Open from link:"));
        ui.add(egui::TextEdit::singleline(&mut f.link).desired_width(330.0));
        if ui.add(egui::Button::new(tl!("Open")).min_size(egui::vec2(70.0, 0.0))).clicked() {
            match cloud::open_link(app, &f.link) {
                Ok(()) => close = true,
                Err(e) => app.status(e),
            }
        }
    });
    ui.add_space(10.0);
    let files = app.cloud.files.clone();
    if files.is_empty() {
        dim(ui, tl!("No cloud files yet. Save a document to the cloud to see it here."));
        return close;
    }
    let current = Some(f.selected).filter(|i| *i < files.len()).unwrap_or(0);
    let mut pick = None;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(300.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("cloud-files").min_scrolled_height(220.0).max_height(220.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(220.0);
                    for (i, file) in files.iter().enumerate() {
                        let state = if file.version == 0 { tl!("Not in the cloud") } else { cloud::access_label(file.access) };
                        let r = ui.selectable_label(i == current, format!("{}  ·  {state}", file.name));
                        if r.clicked() {
                            pick = Some(i);
                        }
                        if r.double_clicked() {
                            cloud::open(app, file.clone());
                            close = true;
                        }
                    }
                });
            });
        });
        ui.add_space(16.0);
        let Some(file) = files.get(current) else { return };
        ui.vertical(|ui| {
            ui.set_width(200.0);
            if ui.add(egui::Button::new(tl!("Open")).min_size(egui::vec2(120.0, 0.0))).clicked() {
                cloud::open(app, file.clone());
                close = true;
            }
            if file.access.is_owner() {
                ui.add_space(12.0);
                if f.named != Some(current) {
                    f.name = file.name.clone();
                    f.named = Some(current);
                }
                dim(ui, tl!("Name:"));
                ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(190.0));
                let name = f.name.trim().to_string();
                if ui.add(egui::Button::new(tl!("Rename")).min_size(egui::vec2(120.0, 0.0))).clicked() && !name.is_empty() && name != file.name {
                    cloud::rename(app, file, &name);
                }
                ui.add_space(12.0);
                let armed = f.removing == Some(current);
                let label = if armed { tl!("Remove for everyone?") } else { tl!("Remove from Cloud") };
                if ui.add(egui::Button::new(label).min_size(egui::vec2(190.0, 0.0))).clicked() {
                    if armed {
                        cloud::remove(app, file);
                        f.removing = None;
                    } else {
                        f.removing = Some(current);
                    }
                }
            }
            ui.add_space(12.0);
            let forget = ui
                .add(egui::Button::new(tl!("Forget")).min_size(egui::vec2(120.0, 0.0)))
                .on_hover_text(tl!("Stop listing it on this device; it stays in the cloud"));
            if forget.clicked() {
                cloud::forget(app, file);
                f.selected = 0;
            }
        });
    });
    if let Some(i) = pick {
        f.selected = i;
        f.removing = None;
    }
    close
}
