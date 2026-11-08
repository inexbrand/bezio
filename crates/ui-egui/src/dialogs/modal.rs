//! The modal dialog window (shadcn's Dialog): a backdrop that dims the rest of the app and keeps it
//! from taking clicks, and a popover-coloured window with 12 px corners, a 1 px border and a soft
//! shadow, no title bar, that opens centred and moves by dragging its heading (the band from its
//! top edge down to the heading), as a title bar would. Where it was moved to stays, per window, for
//! the session, and the window never leaves the screen.

use egui::{Id, Rect, Vec2};

use crate::theme::{self, Tokens};

/// Show the modal dialog window `id` (`title` is its accessible name), `nudge` points below the
/// screen's centre until it is moved, with `margin` inside its frame. `add` draws the contents and
/// should start with [`heading`] or [`header`] (or [`drag_band`]) so the window can be moved.
pub(crate) fn show<R>(ctx: &egui::Context, title: &str, id: Id, nudge: f32, margin: i8, add: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    show_at(ctx, title, id, egui::vec2(0.0, nudge), margin, add)
}

/// A modal that starts at a chosen offset, then keeps the user's dragged position. The rest of the
/// app is dimmed behind it.
pub(crate) fn show_at<R>(ctx: &egui::Context, title: &str, id: Id, initial: Vec2, margin: i8, add: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    show_with(ctx, title, id, initial, margin, true, add)
}

/// [`show_at`], the rest of the app dimmed behind the window only when `dim` (a dialog with a live
/// preview on the canvas keeps it undimmed, so the preview stays readable).
pub(crate) fn show_with<R>(
    ctx: &egui::Context,
    title: &str,
    id: Id,
    initial: Vec2,
    margin: i8,
    dim: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let t = Tokens::get(ctx);
    let layer = backdrop();
    egui::Area::new(layer.id).order(layer.order).fixed_pos(egui::Pos2::ZERO).show(ctx, |ui| {
        let screen = ctx.content_rect();
        // Modal: the backdrop takes the clicks the rest of the app would get.
        ui.allocate_rect(screen, egui::Sense::click());
        if dim {
            ui.painter().rect_filled(screen, 0.0, scrim(&t));
        }
    });
    egui::Window::new(title)
        .id(id)
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .anchor(egui::Align2::CENTER_CENTER, offset(ctx, id, initial))
        .frame(frame(&t, margin))
        .show(ctx, add)
        .and_then(|r| r.inner)
}

/// The dialog window's frame: the popover colour, a 1 px border, the dialog corners (12 px) and
/// the theme's soft shadow.
pub(crate) fn frame(t: &Tokens, margin: i8) -> egui::Frame {
    egui::Frame::NONE
        .fill(t.popover)
        .stroke(egui::Stroke::new(1.0, t.border))
        .corner_radius(egui::CornerRadius::same(t.radius_xl))
        .inner_margin(egui::Margin::same(margin))
        .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: t.shadow })
}

/// What dims the app behind a modal dialog: black at about half strength on the dark themes, a
/// third on the light ones.
fn scrim(t: &Tokens) -> egui::Color32 {
    egui::Color32::from_black_alpha(if t.dark { 128 } else { 77 })
}

/// The layer of the backdrop behind a modal dialog window, which takes the clicks the rest of
/// the app would get.
pub(crate) fn backdrop() -> egui::LayerId {
    egui::LayerId::new(egui::Order::Middle, Id::new("modal-dim"))
}

/// The dialog's heading, which also moves the window ([`drag_band`]).
pub(crate) fn heading(ui: &mut egui::Ui, text: &str) {
    let r = title(ui, text);
    drag_band(ui, r.rect.bottom());
}

/// The title line of a dialog: 16 px semibold, not selectable (a drag on it moves the window
/// instead of selecting its text).
fn title(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    ui.add(egui::Label::new(egui::RichText::new(text).font(theme::semibold(16.0)).color(t.text_strong)).selectable(false))
}

/// The dialog's header: its title, an optional one-line `description` under it in the dim text
/// colour, and a close button (×) in the window's top-right corner. The band down to it moves the
/// window ([`drag_band`]). Whether the close button was clicked (the caller cancels).
pub(crate) fn header(ui: &mut egui::Ui, text: &str, description: Option<&str>) -> bool {
    let t = Tokens::get(ui.ctx());
    // Clear of the close button: a long title wraps before it.
    let room = (ui.available_width() - 32.0).max(32.0);
    let mut bottom = ui
        .scope(|ui| {
            ui.set_max_width(room);
            title(ui, text)
        })
        .inner
        .rect
        .bottom();
    if let Some(desc) = description.filter(|d| !d.is_empty()) {
        ui.add_space(4.0);
        bottom = ui.add(egui::Label::new(egui::RichText::new(desc).size(13.0).color(t.text_dim)).selectable(false)).rect.bottom();
    }
    drag_band(ui, bottom);
    close_button(ui)
}

/// The ghost close button (×) in the top-right corner of the dialog window `ui` draws in. Not
/// there the first frame (the window hasn't measured itself yet). Whether it was clicked.
pub(crate) fn close_button(ui: &mut egui::Ui) -> bool {
    let id = ui.layer_id().id;
    let Some(outer) = ui.ctx().memory(|m| m.area_rect(id)) else { return false };
    let t = Tokens::get(ui.ctx());
    let rect = Rect::from_center_size(egui::pos2(outer.right() - 26.0, outer.top() + 26.0), egui::vec2(28.0, 28.0));
    // Interacted after the drag band, so it sits above it and takes the click.
    let r = ui.interact(rect, id.with("modal-close"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if r.hovered() {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(6), t.muted);
    }
    crate::icons::paint(ui, "x", rect.shrink(7.0), if r.hovered() { t.text_strong } else { t.text_dim });
    r.on_hover_text(tl!("Close")).clicked()
}

/// How a dialog button looks: the shared button variants the dialogs use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Variant {
    /// The dialog's action (OK, Save, Export): the primary fill.
    Primary,
    /// Cancel and other secondary actions: a 1 px border on no fill.
    Outline,
    /// An action that throws work away (Don't Save, Delete).
    Destructive,
}

/// A 32 px dialog button with `text` (translated by the button) in `variant`, greyed out and not
/// clickable unless `enabled`: [`crate::widgets::button`] at its default size.
pub(crate) fn button(ui: &mut egui::Ui, text: &str, variant: Variant, enabled: bool) -> egui::Response {
    use crate::widgets::{Size, Variant as V};
    let v = match variant {
        Variant::Primary => V::Default,
        Variant::Outline => V::Outline,
        Variant::Destructive => V::Destructive,
    };
    ui.add_enabled_ui(enabled, |ui| crate::widgets::button(ui, text, v, Size::Md)).inner
}

/// Make the band of the dialog window [`show`] draws `ui` in, from its top edge down to `bottom`, a
/// handle that moves the window. Widgets added later on the band stay clickable (they sit above it).
pub(crate) fn drag_band(ui: &mut egui::Ui, bottom: f32) {
    let id = ui.layer_id().id;
    // Last frame's rectangle: none while the window measures itself the first time it shows.
    let Some(outer) = ui.ctx().memory(|m| m.area_rect(id)) else { return };
    let band = Rect::from_x_y_ranges(outer.x_range(), outer.top()..=bottom.max(outer.top()));
    let r = ui.interact(band, handle(id), egui::Sense::drag());
    if r.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
}

/// The drag handle of window `id`.
fn handle(id: Id) -> Id {
    id.with("modal-drag")
}

/// Where window `id` sits, from the screen's centre: `nudge` down until it is first moved. While
/// its [`drag_band`] is dragged, where it sat when the drag began plus how far the pointer has moved
/// since the press, kept on screen (applied before the window places itself, so it follows the
/// pointer without a frame's lag).
fn offset(ctx: &egui::Context, id: Id, initial: Vec2) -> Vec2 {
    let (key, start_key) = (id.with("modal-offset"), id.with("modal-drag-start"));
    let offset = ctx.data(|m| m.get_temp::<Vec2>(key)).unwrap_or(initial);
    let dragged = ctx.read_response(handle(id)).is_some_and(|r| r.dragged());
    let moved = ctx.input(|i| Some(i.pointer.latest_pos()? - i.pointer.press_origin()?));
    let (true, Some(moved), Some(rect)) = (dragged, moved, ctx.memory(|m| m.area_rect(id))) else {
        ctx.data_mut(|m| m.remove::<Vec2>(start_key));
        return offset;
    };
    let start = ctx.data_mut(|m| *m.get_temp_mut_or(start_key, offset));
    let screen = ctx.content_rect();
    let to = on_screen(Rect::from_center_size(screen.center() + start + moved, rect.size()), screen).center() - screen.center();
    ctx.data_mut(|m| m.insert_temp(key, to));
    to
}

/// `r` moved the least to lie inside `screen` (its top left inside when it is larger).
fn on_screen(r: Rect, screen: Rect) -> Rect {
    let x = r.left().min(screen.right() - r.width()).max(screen.left());
    let y = r.top().min(screen.bottom() - r.height()).max(screen.top());
    Rect::from_min_size(egui::pos2(x, y), r.size())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moved_window_stays_on_screen() {
        let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let r = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
        assert_eq!(on_screen(r(100.0, 100.0, 200.0, 100.0), screen), r(100.0, 100.0, 200.0, 100.0));
        assert_eq!(on_screen(r(-50.0, 550.0, 200.0, 100.0), screen), r(0.0, 500.0, 200.0, 100.0));
        assert_eq!(on_screen(r(700.0, -20.0, 200.0, 100.0), screen), r(600.0, 0.0, 200.0, 100.0));
        // Larger than the screen: its top left stays in view.
        assert_eq!(on_screen(r(-10.0, -10.0, 900.0, 700.0), screen), r(0.0, 0.0, 900.0, 700.0));
    }
}
