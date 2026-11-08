//! File › Share…: share links to the active document's cloud file, for its owner. A new link gives
//! edit or view access and is copied at once (its token is shown only then: the server keeps a
//! hash); the links made before can be revoked.

use serde_json::{Value, json};
use vectorcraft_cloud::Access;

use super::DialogSpec;
use crate::state::Dialog;
use crate::{VectorcraftApp, cloud, widgets};

/// The dialog kind of Share.
pub const KIND: &str = "cloudShare";

pub(super) const SPEC: DialogSpec =
    DialogSpec { heading: |d| format!("{}: {}", tl!("Share"), d.str("name")), body, ok: None, min_width: 520.0, ..DialogSpec::FORM };

/// Open Share for the active document's cloud file.
pub fn open(app: &mut VectorcraftApp) -> Result<Value, String> {
    let file = cloud::active_file(app).cloned().ok_or("Save the document to the cloud first")?;
    if !file.access.is_owner() {
        return Err("Only the file's owner can share it".into());
    }
    cloud::load_links(app, &file);
    app.cloud.new_link = None;
    app.ui.dialog = Some(Dialog::new(KIND, json!({ "name": file.name })));
    Ok(Value::Null)
}

fn body(app: &mut VectorcraftApp, ui: &mut egui::Ui, _: &mut Dialog) -> bool {
    let Some(file) = cloud::active_file(app).cloned() else { return true };
    ui.horizontal(|ui| {
        if super::modal::button(ui, tl!("Create edit link"), super::modal::Variant::Primary, true).clicked() {
            cloud::create_link(app, &file, Access::Edit);
        }
        ui.add_space(8.0);
        if super::modal::button(ui, tl!("Create view link"), super::modal::Variant::Outline, true).clicked() {
            cloud::create_link(app, &file, Access::View);
        }
    });
    if let Some((_, url)) = app.cloud.new_link.clone().filter(|(id, _)| *id == file.id) {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let mut shown = url.clone();
            ui.add(egui::TextEdit::singleline(&mut shown).desired_width(380.0));
            if widgets::flat_button(ui, tl!("Copy"), 70.0).clicked() {
                ui.ctx().copy_text(url);
            }
        });
    }
    ui.add_space(14.0);
    widgets::dim_label(ui, tl!("Share links"));
    let links = app.cloud.links.clone().filter(|(id, _)| *id == file.id).map(|(_, l)| l);
    match links {
        None => {
            ui.spinner();
        }
        Some(links) if links.is_empty() => {
            widgets::dim_label(ui, tl!("No share links yet"));
        }
        Some(links) => {
            for link in links {
                ui.horizontal(|ui| {
                    ui.label(cloud::access_label(link.access));
                    if widgets::flat_button(ui, tl!("Revoke"), 80.0).clicked() {
                        cloud::revoke_link(app, &file, &link.id);
                    }
                });
            }
        }
    }
    false
}
