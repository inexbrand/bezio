//! File › Share…: share links to the active document's cloud file, for its owner. A new link gives
//! edit or view access and is copied at once (its token is shown only then: the server keeps a
//! hash); the links made before can be revoked.
//!
//! The window is the app's own (not the framework's dialog host): [`open`] puts the file's name in
//! the context's memory and [`pump`] draws the window each frame until it closes.

use serde_json::Value;
use vectorcraft_cloud::Access;

use crate::{VectorcraftApp, cloud};

/// The dialog kind of Share.
pub const KIND: &str = "cloudShare";

/// What the window holds between frames: the shared file's name, for the title.
#[derive(Clone, Debug, Default)]
struct Fields {
    name: String,
}

/// Where [`Fields`] live in the context's memory while the window is open.
fn state_id() -> egui::Id {
    egui::Id::unique(("bezio-dialog", KIND))
}

/// Whether the window is open.
pub(crate) fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Fields>(state_id()).is_some())
}

/// Open Share for the active document's cloud file.
pub fn open(app: &mut VectorcraftApp) -> Result<Value, String> {
    let file = cloud::active_file(app).cloned().ok_or("Save the document to the cloud first")?;
    if !file.access.is_owner() {
        return Err("Only the file's owner can share it".into());
    }
    let Some(ctx) = app.ui_ctx.clone() else { return Err("no window".into()) };
    cloud::load_links(app, &file);
    app.cloud.new_link = None;
    ctx.data_mut(|d| d.insert_temp(state_id(), Fields { name: file.name.clone() }));
    ctx.request_repaint();
    Ok(Value::Null)
}

/// Draws the window while it is open; its ×, Escape, or the document losing its cloud file closes it.
pub(crate) fn pump(app: &mut VectorcraftApp, ctx: &egui::Context) {
    let Some(fields) = ctx.data(|d| d.get_temp::<Fields>(state_id())) else { return };
    let mut open = true;
    let mut close = false;
    egui::Window::new(format!("{}: {}", tl!("Share"), fields.name))
        .id(state_id().with("window"))
        .collapsible(false)
        .resizable(false)
        .min_width(520.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, -40.0))
        .open(&mut open)
        .show(ctx, |ui| close = body(app, ui));
    if !open || close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        ctx.data_mut(|d| d.remove::<Fields>(state_id()));
    }
}

/// A line of dim text.
fn dim(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).weak());
}

/// The window's contents. True when there is nothing to share any more.
fn body(app: &mut VectorcraftApp, ui: &mut egui::Ui) -> bool {
    let Some(file) = cloud::active_file(app).cloned() else { return true };
    ui.horizontal(|ui| {
        if ui.button(tl!("Create edit link")).clicked() {
            cloud::create_link(app, &file, Access::Edit);
        }
        ui.add_space(8.0);
        if ui.button(tl!("Create view link")).clicked() {
            cloud::create_link(app, &file, Access::View);
        }
    });
    if let Some((_, url)) = app.cloud.new_link.clone().filter(|(id, _)| *id == file.id) {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let mut shown = url.clone();
            ui.add(egui::TextEdit::singleline(&mut shown).desired_width(380.0));
            if ui.add(egui::Button::new(tl!("Copy")).min_size(egui::vec2(70.0, 0.0))).clicked() {
                ui.ctx().copy_text(url);
            }
        });
    }
    ui.add_space(14.0);
    dim(ui, tl!("Share links"));
    let links = app.cloud.links.clone().filter(|(id, _)| *id == file.id).map(|(_, l)| l);
    match links {
        None => {
            ui.spinner();
        }
        Some(links) if links.is_empty() => {
            dim(ui, tl!("No share links yet"));
        }
        Some(links) => {
            for link in links {
                ui.horizontal(|ui| {
                    ui.label(cloud::access_label(link.access));
                    if ui.add(egui::Button::new(tl!("Revoke")).min_size(egui::vec2(80.0, 0.0))).clicked() {
                        cloud::revoke_link(app, &file, &link.id);
                    }
                });
            }
        }
    }
    false
}
