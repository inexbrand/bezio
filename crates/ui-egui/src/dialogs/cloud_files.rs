//! File › Cloud Files…: the cloud files remembered on this device, most recent first. Open one,
//! rename or remove it (its owner), forget it here, or open a share link pasted into the field.
//!
//! Fields: `selected` (the row picked), `name` (the rename field, for the row in `named`), `link`
//! (a pasted share link) and `removing` (Remove was clicked once for that row: a second click
//! removes it).

use serde_json::{Value, json};

use super::{DialogSpec, form};
use crate::state::Dialog;
use crate::{VectorcraftApp, cloud, widgets};

/// The dialog kind of Cloud Files.
pub const KIND: &str = "cloudFiles";

pub(super) const SPEC: DialogSpec = DialogSpec { heading: |_| tl!("Cloud Files").into(), body, ok: None, min_width: 560.0, ..DialogSpec::FORM };

/// Open Cloud Files and ask the server what changed since.
pub fn open(app: &mut VectorcraftApp) -> Result<Value, String> {
    if !cloud::available(app) {
        return Err("Cloud files aren't available in this version of the app".into());
    }
    cloud::refresh(app);
    app.ui.dialog = Some(Dialog::new(KIND, json!({ "selected": 0, "link": "", "name": "", "named": -1, "removing": -1 })));
    Ok(Value::Null)
}

fn index(d: &Dialog, key: &str) -> Option<usize> {
    d.fields.get(key).and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok())
}

fn body(app: &mut VectorcraftApp, ui: &mut egui::Ui, d: &mut Dialog) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        widgets::dim_label(ui, tl!("Open from link:"));
        form::text(ui, d, "link", 330.0);
        if widgets::flat_button(ui, tl!("Open"), 70.0).clicked() {
            match cloud::open_link(app, &d.str("link")) {
                Ok(()) => close = true,
                Err(e) => app.status(e),
            }
        }
    });
    ui.add_space(10.0);
    let files = app.cloud.files.clone();
    if files.is_empty() {
        widgets::dim_label(ui, tl!("No cloud files yet. Save a document to the cloud to see it here."));
        return close;
    }
    let current = index(d, "selected").filter(|i| *i < files.len()).unwrap_or(0);
    let mut pick = None;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(300.0);
            widgets::list_box(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("cloud-files").min_scrolled_height(220.0).max_height(220.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(220.0);
                    for (i, f) in files.iter().enumerate() {
                        let state = if f.version == 0 { tl!("Not in the cloud") } else { cloud::access_label(f.access) };
                        let r = ui.selectable_label(i == current, format!("{}  ·  {state}", f.name));
                        if r.clicked() {
                            pick = Some(i);
                        }
                        if r.double_clicked() {
                            cloud::open(app, f.clone());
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
            if widgets::flat_button(ui, tl!("Open"), 120.0).clicked() {
                cloud::open(app, file.clone());
                close = true;
            }
            if file.access.is_owner() {
                ui.add_space(12.0);
                if index(d, "named") != Some(current) {
                    d.fields.insert("name".into(), json!(file.name));
                    d.fields.insert("named".into(), json!(current));
                }
                widgets::dim_label(ui, tl!("Name:"));
                form::text(ui, d, "name", 190.0);
                let name = d.str("name");
                if widgets::flat_button(ui, tl!("Rename"), 120.0).clicked() && !name.trim().is_empty() && name != file.name {
                    cloud::rename(app, file, name.trim());
                }
                ui.add_space(12.0);
                let armed = index(d, "removing") == Some(current);
                let label = if armed { tl!("Remove for everyone?") } else { tl!("Remove from Cloud") };
                if widgets::flat_button(ui, label, 190.0).clicked() {
                    if armed {
                        cloud::remove(app, file);
                        d.fields.insert("removing".into(), json!(-1));
                    } else {
                        d.fields.insert("removing".into(), json!(current));
                    }
                }
            }
            ui.add_space(12.0);
            if widgets::flat_button(ui, tl!("Forget"), 120.0).on_hover_text(tl!("Stop listing it on this device; it stays in the cloud")).clicked() {
                cloud::forget(app, file);
                d.fields.insert("selected".into(), json!(0));
            }
        });
    });
    if let Some(i) = pick {
        d.fields.insert("selected".into(), json!(i));
        d.fields.insert("removing".into(), json!(-1));
    }
    close
}
