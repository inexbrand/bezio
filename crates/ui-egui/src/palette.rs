//! The command palette: fuzzy search over every command and tool.

use std::borrow::Cow;
use std::sync::Arc;

use serde_json::json;

use egui::{CornerRadius, Sense, Stroke, vec2};

use crate::theme::{self, Tokens};
use crate::{VectorcraftApp, icons, menus};

/// The palette's width.
const WIDTH: f32 = 520.0;
/// The height of a result row and of a group heading.
const ROW_H: f32 = 32.0;
const HEADING_H: f32 = 26.0;

/// Everything the palette searches: (label, command id or `tool:<id>`, shortcut).
pub fn items() -> Vec<(String, String, String)> {
    let mut items = vec![];
    // Aliases kept for older scripts run a command that is listed already.
    for c in vectorcraft_engine::command_specs().iter().filter(|c| !vectorcraft_engine::cmd::is_alias(c.id)) {
        let path = c.menu.join(" › ");
        let label = if path.is_empty() { c.label.to_string() } else { format!("{path} › {}", c.label) };
        items.push((label, c.id.to_string(), menus::shortcut_of(c.id).unwrap_or("").to_string()));
    }
    for c in menus::UI_COMMANDS {
        items.push((c.1.to_string(), c.0.to_string(), menus::shortcut_of(c.0).unwrap_or("").to_string()));
    }
    for tool in vectorcraft_tools::catalog::all_tools() {
        items.push((tool.label.to_string(), format!("tool:{}", tool.id), crate::shortcut_editor::tool_shortcut(tool.id).unwrap_or("").to_string()));
    }
    items
}

/// A palette label in `lang`: each `›`-separated menu segment and the command label translate on
/// their own.
fn shown_label(lang: crate::i18n::Lang, label: &str) -> String {
    label.split(" › ").map(|s| crate::i18n::tr(lang, s)).collect::<Vec<_>>().join(" › ")
}

/// One palette entry, with what it shows and what a query matches worked out once.
struct Entry {
    id: String,
    shortcut: String,
    /// The label in the UI language.
    shown: String,
    /// The English label (what agents document), the shown label and the id, lowercased, one per
    /// line: a query word (which has no line break) matches within one of them.
    haystack: String,
}

/// The palette's entries in `lang`. They are built when the language, the installed plug-ins or
/// the keyboard shortcuts (shown beside each entry) change, not on every frame while a query is
/// typed.
/// What the entries depend on: the language, the installed plug-ins and the shortcuts.
fn cache_key(lang: crate::i18n::Lang) -> (&'static str, u64, u64) {
    (lang.code(), menus::plugin_revision(), crate::shortcut_editor::GENERATION.load(std::sync::atomic::Ordering::Relaxed))
}

fn entries(ctx: &egui::Context, lang: crate::i18n::Lang) -> Arc<Vec<Entry>> {
    type Cached = ((&'static str, u64, u64), Arc<Vec<Entry>>);
    let key = cache_key(lang);
    let id = egui::Id::new("palette-entries");
    if let Some((k, v)) = ctx.data(|d| d.get_temp::<Cached>(id))
        && k == key
    {
        return v;
    }
    let built: Arc<Vec<Entry>> = Arc::new(
        items()
            .into_iter()
            .map(|(label, id, shortcut)| {
                let shown = shown_label(lang, &label);
                let haystack = format!("{}\n{}\n{}", label.to_lowercase(), shown.to_lowercase(), id.to_lowercase());
                Entry { id, shortcut, shown, haystack }
            })
            .collect(),
    );
    ctx.data_mut(|d| d.insert_temp::<Cached>(id, (key, built.clone())));
    built
}

/// The group a result is listed under (its first menu, or Tools) and the label it shows there (the
/// rest of its menu path and its name).
fn group_of(e: &Entry) -> (Cow<'static, str>, &str) {
    if e.id.starts_with("tool:") {
        return (Cow::Borrowed(tl!("Tools")), e.shown.as_str());
    }
    match e.shown.split_once(" › ") {
        Some((menu, rest)) => (Cow::Owned(menu.to_string()), rest),
        None => (Cow::Borrowed(tl!("Commands")), e.shown.as_str()),
    }
}

/// A group of results: its heading and each result with the label it shows under it.
type Group<'a> = (Cow<'static, str>, Vec<(&'a Entry, &'a str)>);

/// A keyboard shortcut as shadcn's Kbd (drawn as `widgets::kbd` draws one, but at a place rather
/// than laid out): muted 11 pt text on a small muted chip (on the popover's colour in a row that
/// is itself `on_muted`), its right end at `right`. Returns the chip's left edge.
fn kbd(ui: &egui::Ui, t: &Tokens, right: egui::Pos2, text: &str, on_muted: bool) -> f32 {
    let galley = ui.painter().layout_no_wrap(text.to_string(), theme::semibold(11.0), t.text_dim);
    let size = vec2((galley.size().x + 10.0).max(20.0), 20.0);
    let chip = egui::Rect::from_min_size(egui::pos2(right.x - size.x, right.y - size.y / 2.0), size);
    ui.painter().rect_filled(chip, CornerRadius::same(4), if on_muted { t.popover } else { t.muted });
    ui.painter().galley(chip.center() - galley.size() / 2.0, galley, t.text_dim);
    chip.left()
}

/// The command palette, drawn as shadcn's Command dialog: a search field with its icon on top,
/// then the results under muted group headings (a command's first menu, or Tools), the highlighted
/// one on the muted fill, each with its shortcut as a key chip.
pub fn show(app: &mut VectorcraftApp, ctx: &egui::Context) {
    if !app.ui.palette_open {
        return;
    }
    let t = Tokens::get(ctx);
    let q = app.ui.palette_query.to_lowercase();
    let entries = entries(ctx, crate::i18n::current());
    let found: Vec<&Entry> = entries.iter().filter(|e| q.split_whitespace().all(|w| e.haystack.contains(w))).take(14).collect();
    // Grouped (each group where its first result was), keeping the results' order within a group;
    // the highlight moves through them in this order.
    let mut groups: Vec<Group> = vec![];
    for e in found {
        let (group, label) = group_of(e);
        match groups.iter_mut().find(|(g, _)| *g == group) {
            Some((_, list)) => list.push((e, label)),
            None => groups.push((group, vec![(e, label)])),
        }
    }
    let matches: Vec<&Entry> = groups.iter().flat_map(|(_, list)| list.iter().map(|(e, _)| *e)).collect();
    let mut run: Option<String> = None;
    // The highlighted result (#1757): Up and Down move it (wrapping), the pointer over a result
    // takes it, and a new query starts again from the first.
    let sel_id = egui::Id::new("palette-selected");
    let (mut sel, last_q) = ctx.data(|d| d.get_temp::<(usize, String)>(sel_id)).unwrap_or_default();
    if last_q != q {
        sel = 0;
    }
    let n = matches.len();
    if n > 0 {
        let (down, up) =
            ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown), i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)));
        if down {
            sel = (sel + 1) % n;
        }
        if up {
            sel = (sel + n - 1) % n;
        }
        sel = sel.min(n - 1);
    }
    let frame = egui::Frame::NONE
        .fill(t.popover)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(CornerRadius::same(t.radius_xl))
        .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 24, spread: 0, color: t.shadow });
    egui::Area::new(egui::Id::new("palette")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_TOP, [0.0, 90.0]).show(ctx, |ui| {
        frame.show(ui, |ui| {
            ui.set_width(WIDTH);
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            // The search field: its icon, then the field without a frame of its own.
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric(12, 12)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    icons::icon(ui, "search", 16.0, t.text_dim);
                    let hint = egui::RichText::new(tl!("Search commands and tools…")).color(t.text_dim);
                    let field = egui::TextEdit::singleline(&mut app.ui.palette_query).frame(egui::Frame::NONE).hint_text(hint);
                    let r = ui.add(field.desired_width(ui.available_width()));
                    r.request_focus();
                });
            });
            let (line, _) = ui.allocate_exact_size(vec2(WIDTH, 1.0), Sense::hover());
            ui.painter().rect_filled(line, 0.0, t.border);
            egui::Frame::NONE.inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                let w = ui.available_width();
                if matches.is_empty() {
                    let (r, _) = ui.allocate_exact_size(vec2(w, 56.0), Sense::hover());
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, tl!("No results"), egui::FontId::proportional(13.0), t.text_dim);
                    return;
                }
                let mut i = 0;
                for (group, list) in &groups {
                    let (h, _) = ui.allocate_exact_size(vec2(w, HEADING_H), Sense::hover());
                    ui.painter().text(
                        egui::pos2(h.left() + 8.0, h.center().y + 2.0),
                        egui::Align2::LEFT_CENTER,
                        group.as_ref(),
                        theme::semibold(12.0),
                        t.text_dim,
                    );
                    for (e, label) in list {
                        let (r, resp) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::click());
                        let selected = i == sel;
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, e.shown.as_str()));
                        if selected {
                            ui.painter().rect_filled(r, CornerRadius::same(6), t.muted);
                        }
                        let mut end = r.right() - 8.0;
                        let shortcut = menus::pretty_shortcut(&e.shortcut);
                        if !shortcut.is_empty() {
                            end = kbd(ui, &t, egui::pos2(end, r.center().y), &shortcut, selected) - 8.0;
                        }
                        let galley = egui::WidgetText::from(egui::RichText::new(*label).size(13.0).color(t.text)).into_galley(
                            ui,
                            Some(egui::TextWrapMode::Truncate),
                            (end - r.left() - 8.0).max(0.0),
                            egui::TextStyle::Body,
                        );
                        ui.painter().galley(egui::pos2(r.left() + 8.0, r.center().y - galley.size().y / 2.0), galley, t.text);
                        if resp.hovered() && ui.input(|inp| inp.pointer.delta() != egui::Vec2::ZERO) {
                            sel = i;
                        }
                        if resp.clicked() {
                            run = Some(e.id.clone());
                        }
                        i += 1;
                    }
                }
            });
            if ui.input(|i| i.key_pressed(egui::Key::Enter))
                && let Some(e) = matches.get(sel)
            {
                run = Some(e.id.clone());
            }
        });
    });
    ctx.data_mut(|d| d.insert_temp(sel_id, (sel, q)));
    if let Some(id) = run {
        app.ui.palette_open = false;
        if let Some(tool) = id.strip_prefix("tool:") {
            app.select_tool(tool);
        } else {
            menus::invoke(app, &id, json!({}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Lang;

    #[test]
    fn entries_are_built_once_per_language_and_match_english_shown_text_and_ids() {
        let ctx = egui::Context::default();
        let zh = Lang::from_code("zh-hant").unwrap();
        // Tests running alongside edit shortcuts and install plug-ins, which rebuilds the entries:
        // look twice until nothing changed in between.
        let (en, again) = (0..100)
            .find_map(|_| {
                let key = cache_key(Lang::EN);
                let pair = (entries(&ctx, Lang::EN), entries(&ctx, Lang::EN));
                (cache_key(Lang::EN) == key).then_some(pair)
            })
            .unwrap();
        assert!(Arc::ptr_eq(&en, &again), "kept while the language stays");
        let zh_entries = entries(&ctx, zh);
        assert!(!Arc::ptr_eq(&en, &zh_entries), "rebuilt for another language");
        // Editing a shortcut rebuilds them, so the palette shows the new one.
        crate::shortcut_editor::GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        assert!(!Arc::ptr_eq(&zh_entries, &entries(&ctx, zh)), "rebuilt after a shortcut edit");
        let group = zh_entries.iter().find(|e| e.id == "object.group").unwrap();
        assert!(group.shown.ends_with(crate::i18n::tr(zh, "Group")), "{}", group.shown);
        // A query matches the English label, the shown label or the id.
        for word in ["group", crate::i18n::tr(zh, "Group"), "object.group"] {
            assert!(group.haystack.contains(&word.to_lowercase()), "{word}");
        }
    }

    /// The palette lists `select.key` once, as Cancel Key Object (#541): a pick runs it with no id,
    /// which cancels the key object. `engine.commands` gives agents the same label.
    #[test]
    fn the_palette_lists_cancel_key_object_once() {
        let items = items();
        let ids: Vec<&str> = items.iter().filter(|(label, ..)| label == "Cancel Key Object").map(|(_, id, _)| id.as_str()).collect();
        assert_eq!(ids, ["select.key"]);
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), crate::Services::default());
        let commands = crate::control::all_commands(&app);
        let key = commands.as_array().unwrap().iter().find(|c| c["id"] == "select.key").unwrap();
        assert_eq!(key["label"], "Cancel Key Object");
        app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
        let a = app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 10, "height": 10})).unwrap()["id"].clone();
        let b = app.run("shape.rectangle", json!({"x": 80, "y": 50, "width": 30, "height": 30})).unwrap()["id"].clone();
        app.run("select.set", json!({"ids": [a, b]})).unwrap();
        app.run("select.key", json!({"id": b})).unwrap();
        assert!(app.session.active().unwrap().selection.key.is_some());
        // Run a pick the way `show` runs it.
        menus::invoke(&mut app, ids[0], json!({}));
        let st = app.session.active().unwrap();
        assert_eq!((st.selection.len(), st.selection.key), (2, None), "both objects stay selected, without a key");
    }

    /// #1757: Up and Down move the highlighted result, wrapping at the ends; a new query starts
    /// from the first again.
    #[test]
    fn arrow_keys_move_the_highlighted_result() {
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), crate::Services::default());
        app.ui.palette_open = true;
        app.ui.palette_query = "zoom".into();
        let ctx = egui::Context::default();
        let key = |k| egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
        let frame = |app: &mut VectorcraftApp, events: Vec<egui::Event>| {
            ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| show(app, ui.ctx())).textures_delta.clear();
            ctx.data(|d| d.get_temp::<(usize, String)>(egui::Id::new("palette-selected"))).unwrap().0
        };
        assert_eq!(frame(&mut app, vec![]), 0);
        assert_eq!(frame(&mut app, vec![key(egui::Key::ArrowDown)]), 1);
        assert_eq!(frame(&mut app, vec![key(egui::Key::ArrowUp)]), 0);
        let last = frame(&mut app, vec![key(egui::Key::ArrowUp)]);
        assert!(last > 1, "Up on the first result wraps to the last: {last}");
        app.ui.palette_query = "zoom in".into();
        assert_eq!(frame(&mut app, vec![]), 0);
    }
}
