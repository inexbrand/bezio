//! Home's look: the palette (shadcn/ui's neutral zinc, light and dark, with Bezio's cyan kept for
//! the one main call to action and focus), the logo, the illustrations, Home's icons (Hugeicons
//! free, MIT: `assets/icons/hugeicons/`) and the small widgets its screens share (fields, buttons,
//! checkboxes, switches, avatars, cards) in shadcn's style.
//!
//! The logo and the icons are SVG drawn by the app's own renderer into textures (kept per size),
//! so they stay sharp at any scale; the illustrations are WebP images.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, pos2, vec2};

/// Home's colours for one brightness (shadcn's zinc roles).
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    /// Behind everything: the sidebar and the margin around the main card.
    pub window: Color32,
    /// The main card, cards, inputs' fill, popovers.
    pub card: Color32,
    /// Hover, the active nav item, tab tracks, icon boxes.
    pub muted: Color32,
    /// Every border and divider.
    pub border: Color32,
    /// Input borders.
    pub input: Color32,
    /// The focus ring.
    pub ring: Color32,
    pub text: Color32,
    /// Muted foreground: secondary text, icons.
    pub text2: Color32,
    /// Disabled text, placeholders.
    pub text3: Color32,
    /// The default button: zinc-900 on light, zinc-50 on dark.
    pub primary: Color32,
    pub on_primary: Color32,
    /// Bezio cyan: the main call to action (New design) and focus only.
    pub accent: Color32,
    pub on_accent: Color32,
    pub success: Color32,
    pub danger: Color32,
    /// The password strength meter's middle step.
    pub warning: Color32,
    pub shadow: Color32,
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

pub const LIGHT: Palette = Palette {
    dark: false,
    window: rgb(0xFAFAFA),
    card: rgb(0xFFFFFF),
    muted: rgb(0xF4F4F5),
    border: rgb(0xE4E4E7),
    input: rgb(0xE4E4E7),
    ring: rgb(0xA1A1AA),
    text: rgb(0x09090B),
    text2: rgb(0x71717A),
    text3: rgb(0xA1A1AA),
    primary: rgb(0x18181B),
    on_primary: rgb(0xFAFAFA),
    accent: rgb(0x00C2FF),
    on_accent: rgb(0x00004D),
    success: rgb(0x16A34A),
    danger: rgb(0xDC2626),
    warning: rgb(0xEA580C),
    shadow: Color32::from_rgba_premultiplied(0, 0, 0, 14),
};

pub const DARK: Palette = Palette {
    dark: true,
    window: rgb(0x111113),
    card: rgb(0x18181B),
    muted: rgb(0x27272A),
    border: rgb(0x27272A),
    input: rgb(0x3F3F46),
    ring: rgb(0x52525B),
    text: rgb(0xFAFAFA),
    text2: rgb(0xA1A1AA),
    text3: rgb(0x52525B),
    primary: rgb(0xFAFAFA),
    on_primary: rgb(0x18181B),
    accent: rgb(0x00C2FF),
    on_accent: rgb(0x00004D),
    success: rgb(0x22C55E),
    danger: rgb(0xEF4444),
    warning: rgb(0xF97316),
    shadow: Color32::from_rgba_premultiplied(0, 0, 0, 60),
};

/// The palette for the UI's brightness.
pub fn palette(ui: &Ui) -> Palette {
    // The craft theme's background decides light or dark (egui's own `dark_mode` isn't set by it).
    let env = craft::ui::runtime::env::Env::of(ui);
    let [r, g, b, _] = env.tokens.tokens().color.surface.background.0;
    let luma = 0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b);
    if luma < 128.0 { DARK } else { LIGHT }
}

/// Avatar colours, by [`vectorcraft_cloud::account::Person::color`].
pub const AVATARS: [Color32; 8] =
    [rgb(0x6A4CFF), rgb(0xF26A2E), rgb(0x16A86A), rgb(0x2F8CF0), rgb(0xE0457B), rgb(0x0E9AA7), rgb(0xC77D0A), rgb(0x8B5CF6)];

pub fn avatar_color(i: u8) -> Color32 {
    AVATARS.get(usize::from(i) % AVATARS.len()).copied().unwrap_or(AVATARS[0])
}

/// Project colours: the 10 px square before a project's name, by its place in the list.
pub const PROJECTS: [Color32; 6] = [rgb(0x8B5CF6), rgb(0xF97316), rgb(0x10B981), rgb(0x3B82F6), rgb(0xEC4899), rgb(0xEAB308)];

pub fn project_color(i: usize) -> Color32 {
    PROJECTS.get(i % PROJECTS.len()).copied().unwrap_or(PROJECTS[0])
}

pub fn semibold(size: f32) -> FontId {
    crate::theme::semibold(size)
}

/// Labels, nav items and names: shadcn's "medium" weight (Inter SemiBold is the closest loaded).
pub fn medium(size: f32) -> FontId {
    crate::theme::semibold(size)
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

// ---- SVG and image textures ----

const MARK_SVG: &str = include_str!("../../../../assets/brand/bezio-mark.svg");
const WORDMARK_SVG: &str = include_str!("../../../../assets/brand/bezio-wordmark.svg");

/// The illustrations of the sign-in and setup screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Art {
    SignIn,
    SignUp,
    Team,
    Project,
}

impl Art {
    fn bytes(self) -> &'static [u8] {
        match self {
            Art::SignIn => include_bytes!("../../../../assets/illustrations/bezio-signin.webp"),
            Art::SignUp => include_bytes!("../../../../assets/illustrations/bezio-signup.webp"),
            Art::Team => include_bytes!("../../../../assets/illustrations/bezio-team.webp"),
            Art::Project => include_bytes!("../../../../assets/illustrations/bezio-project.webp"),
        }
    }
}

type Cache = HashMap<String, Option<TextureHandle>>;

fn cached(ctx: &egui::Context, key: String, make: impl FnOnce() -> Option<egui::ColorImage>) -> Option<TextureHandle> {
    let id = egui::Id::unique("bezio-home-textures");
    if let Some(hit) = ctx.data(|d| d.get_temp::<Arc<std::sync::Mutex<Cache>>>(id)).and_then(|c| c.lock().ok().and_then(|m| m.get(&key).cloned())) {
        return hit;
    }
    let tex = make().map(|img| {
        let options = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
        ctx.load_texture(&key, img, options)
    });
    let cache = ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<std::sync::Mutex<Cache>>>(id).clone());
    if let Ok(mut m) = cache.lock() {
        m.insert(key, tex.clone());
    }
    tex
}

/// `svg` drawn at `px` pixels wide (its height follows its proportions).
fn svg_image(svg: &str, px: u32) -> Option<egui::ColorImage> {
    let doc = vectorcraft_svg::import(svg).ok()?;
    let region = doc.artboards.first().map(|a| a.rect)?;
    if !(region.width() > 0.0 && region.width().is_finite()) {
        return None;
    }
    let scale = f64::from(px.clamp(4, 2048)) / region.width();
    let img = vectorcraft_render::Renderer::new().render_region(&doc, region, scale, false);
    let (w, h) = (img.width as usize, img.height as usize);
    (w > 0 && h > 0 && img.pixels.len() == w * h * 4).then(|| egui::ColorImage::from_rgba_premultiplied([w, h], &img.pixels))
}

fn pixels(ui: &Ui, points: f32) -> u32 {
    (points * ui.ctx().pixels_per_point() * 2.0).ceil().clamp(8.0, 2048.0) as u32
}

/// Paint the Bezio mark ("Be" tile) into square `r`.
pub fn mark(ui: &Ui, r: Rect) {
    let px = pixels(ui, r.width()).next_power_of_two();
    if let Some(t) = cached(ui.ctx(), format!("mark-{px}"), || svg_image(MARK_SVG, px)) {
        ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
}

/// Paint the wordmark `height` tall from `at` (left, vertical centre), in `color`; its width.
pub fn wordmark(ui: &Ui, at: Pos2, height: f32, color: Color32) -> f32 {
    let w = height * 443.0 / 130.0;
    let px = pixels(ui, w).next_power_of_two();
    if let Some(t) = cached(ui.ctx(), format!("wordmark-{px}"), || svg_image(WORDMARK_SVG, px)) {
        let r = Rect::from_min_size(pos2(at.x, at.y - height / 2.0), vec2(w, height));
        ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
    }
    w
}

/// The mark and the wordmark side by side, 32 pt tall: the logo at the top of each screen.
pub fn logo(ui: &mut Ui, p: &Palette) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0 + 10.0 + 20.0 * 443.0 / 130.0, 32.0), Sense::hover());
    mark(ui, Rect::from_min_size(r.min, vec2(32.0, 32.0)));
    wordmark(ui, pos2(r.min.x + 42.0, r.center().y), 20.0, p.text);
    resp
}

/// Paint illustration `art` covering `r` (cropped to keep its proportions), with rounded corners.
pub fn illustration(ui: &Ui, art: Art, r: Rect, radius: u8) {
    let Some(t) = cached(ui.ctx(), format!("art-{art:?}"), || decode_webp(art.bytes())) else { return };
    let [w, h] = t.size().map(|v| v as f32);
    let (sw, sh) = (r.width() / w, r.height() / h);
    let s = sw.max(sh);
    let (uw, uh) = (r.width() / (w * s), r.height() / (h * s));
    let uv = Rect::from_center_size(pos2(0.5, 0.5), vec2(uw, uh));
    let mut mesh = egui::Mesh::with_texture(t.id());
    mesh.add_rect_with_uv(r, uv, Color32::WHITE);
    if radius == 0 {
        ui.painter().add(mesh);
        return;
    }
    // Rounded corners: the image as the fill of a rounded rectangle.
    ui.painter().add(egui::epaint::RectShape::filled(r, CornerRadius::same(radius), Color32::WHITE).with_texture(t.id(), uv));
}

fn decode_webp(bytes: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::WebP).ok()?.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
}

// ---- icons ----

/// Home's icons: Hugeicons free (stroke rounded, 24 units, MIT), stroked white so they can be
/// tinted; `assets/icons/hugeicons/` and its row in ASSETS.md.
fn icon_svg(name: &str) -> Option<&'static str> {
    macro_rules! hi {
        ($f:literal) => {
            include_str!(concat!("../../../../assets/icons/hugeicons/", $f, ".svg"))
        };
    }
    Some(match name {
        "arrow-left" => hi!("arrow-left"),
        "arrow-right" => hi!("arrow-right"),
        "bell" => hi!("bell"),
        "check" => hi!("check"),
        "chevron-down" => hi!("chevron-down"),
        "chevron-right" => hi!("chevron-right"),
        "clock" => hi!("clock"),
        "cloud" => hi!("cloud"),
        "eye" => hi!("eye"),
        "eye-off" => hi!("eye-off"),
        "file" => hi!("file"),
        "folder" => hi!("folder"),
        "globe" => hi!("globe"),
        "grid" => hi!("grid"),
        "home" => hi!("home"),
        "image" => hi!("image"),
        "import" => hi!("import"),
        "info" => hi!("info"),
        "layers" => hi!("layers"),
        "link" => hi!("link"),
        "list" => hi!("list"),
        "lock" => hi!("lock"),
        "logout" => hi!("logout"),
        "mail" => hi!("mail"),
        "monitor" => hi!("monitor"),
        "moon" => hi!("moon"),
        "more" => hi!("more"),
        "pin" => hi!("pin"),
        "plus" => hi!("plus"),
        "search" => hi!("search"),
        "settings" => hi!("settings"),
        "sidebar" => hi!("sidebar"),
        "sort" => hi!("sort"),
        "sun" => hi!("sun"),
        "trash" => hi!("trash"),
        "unfold" => hi!("unfold"),
        "user" => hi!("user"),
        "users" => hi!("users"),
        "x" => hi!("x"),
        _ => return None,
    })
}

/// Every icon name [`icon`] knows.
pub const ICONS: [&str; 39] = [
    "arrow-left",
    "arrow-right",
    "bell",
    "check",
    "chevron-down",
    "chevron-right",
    "clock",
    "cloud",
    "eye",
    "eye-off",
    "file",
    "folder",
    "globe",
    "grid",
    "home",
    "image",
    "import",
    "info",
    "layers",
    "link",
    "list",
    "lock",
    "logout",
    "mail",
    "monitor",
    "moon",
    "more",
    "pin",
    "plus",
    "search",
    "settings",
    "sidebar",
    "sort",
    "sun",
    "trash",
    "unfold",
    "user",
    "users",
    "x",
];

/// Paint Home icon `name` into `r`, tinted `color` (nothing for an unknown name).
pub fn icon(ui: &Ui, name: &str, r: Rect, color: Color32) {
    let Some(svg) = icon_svg(name) else { return };
    let px = pixels(ui, r.width()).next_power_of_two().clamp(16, 256);
    if let Some(t) = cached(ui.ctx(), format!("icon-{name}-{px}"), || svg_image(svg, px)) {
        ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
    }
}

/// Whether icon `name` draws (its SVG reads): for tests.
pub fn icon_decodes(name: &str) -> bool {
    icon_svg(name).and_then(|s| svg_image(s, 32)).is_some()
}

/// A document's first artboard (or all its art) as a PNG `width` pixels wide: the cloud thumbnail.
pub fn document_png(doc: &vectorcraft_engine::doc::Document, width: u32) -> Option<Vec<u8>> {
    let region = doc.artboards.first().map(|a| a.rect)?;
    if !(region.width() > 0.0 && region.height() > 0.0 && region.width().is_finite() && region.height().is_finite()) {
        return None;
    }
    // A very tall or wide artboard keeps the thumbnail small either way.
    let scale = (f64::from(width) / region.width()).min(640.0 / region.height());
    if !(scale.is_finite() && scale > 0.0) {
        return None;
    }
    let img = vectorcraft_render::Renderer::new().render_region(doc, region, scale, true);
    img.to_png().ok()
}

// ---- widgets ----

/// `a` moved `t` (0–1) of the way to `b`: hover and press shades.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_premultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

/// shadcn's small shadow (`shadow-xs` / `shadow-sm`) under raised controls.
pub fn shadow_xs(p: &Palette) -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: [0, 1], blur: 2, spread: 0, color: p.shadow }
}

/// The focus ring around `r` (radius `radius`): 2 px of Bezio cyan, a little apart.
pub fn focus_ring(ui: &Ui, p: &Palette, r: Rect, radius: u8) {
    ui.painter().rect_stroke(
        r.expand(1.0),
        CornerRadius::same(radius.saturating_add(1)),
        Stroke::new(2.0, p.accent.gamma_multiply(0.55)),
        StrokeKind::Outside,
    );
}

/// A button's look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// shadcn "default": zinc-900 (zinc-50 on dark).
    Primary,
    /// Bezio cyan: Home's one main call to action.
    Brand,
    Secondary,
    Outline,
    Ghost,
    Destructive,
}

/// A button to draw with [`btn`].
#[derive(Clone, Copy, Debug)]
pub struct Btn<'a> {
    pub text: &'a str,
    pub variant: Variant,
    /// 0: as wide as its contents.
    pub width: f32,
    pub height: f32,
    pub lead: Option<&'a str>,
    pub trail: Option<&'a str>,
    pub busy: bool,
    pub enabled: bool,
}

impl<'a> Btn<'a> {
    /// A 32 pt button (shadcn's app size).
    pub fn new(text: &'a str, variant: Variant) -> Self {
        Btn { text, variant, width: 0.0, height: 32.0, lead: None, trail: None, busy: false, enabled: true }
    }

    pub fn lead(mut self, icon: &'a str) -> Self {
        self.lead = Some(icon);
        self
    }

    pub fn trail(mut self, icon: &'a str) -> Self {
        self.trail = Some(icon);
        self
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = h;
        self
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
}

/// (fill, text, border) of a button of `v`, at rest / hovered / pressed (0, 1, 2).
fn colors(p: &Palette, v: Variant, state: u8) -> (Color32, Color32, Option<Color32>) {
    let step = f32::from(state) * 0.06;
    match v {
        Variant::Primary => (mix(p.primary, p.card, step * 1.5), p.on_primary, None),
        Variant::Brand => (mix(p.accent, p.on_accent, step), p.on_accent, None),
        Variant::Secondary => (mix(p.muted, p.text, step * 0.5), p.text, None),
        Variant::Outline => (if state == 0 { p.card } else { mix(p.muted, p.text, (step - 0.06) * 0.6) }, p.text, Some(p.input)),
        Variant::Ghost => (if state == 0 { Color32::TRANSPARENT } else { mix(p.muted, p.text, (step - 0.06) * 0.6) }, p.text, None),
        Variant::Destructive => (mix(p.danger, Color32::BLACK, step), Color32::WHITE, None),
    }
}

/// Draw button `b`.
pub fn btn(ui: &mut Ui, p: &Palette, b: Btn<'_>) -> Response {
    let big = b.height >= 36.0;
    let font = medium(if big { 14.0 } else { 13.0 });
    let (_, fg0, _) = colors(p, b.variant, 0);
    let galley = ui.painter().layout_no_wrap(b.text.to_string(), font, fg0);
    let icon_w = 16.0;
    let gap = 8.0;
    let pad = if big { 16.0 } else { 12.0 };
    let has_text = !b.text.is_empty();
    let content = galley.size().x * f32::from(u8::from(has_text))
        + [b.lead, b.trail].iter().filter(|i| i.is_some()).count() as f32 * (icon_w + if has_text { gap } else { 0.0 });
    let w = if b.width > 0.0 {
        b.width
    } else if has_text {
        content + 2.0 * (pad - if b.lead.is_some() { 2.0 } else { 0.0 })
    } else {
        b.height
    };
    let live = b.enabled && !b.busy;
    let (r, resp) = ui.allocate_exact_size(vec2(w, b.height), if live { Sense::click() } else { Sense::hover() });
    let state = if !live {
        0
    } else if resp.is_pointer_button_down_on() {
        2
    } else {
        u8::from(resp.hovered())
    };
    let (mut fill, mut fg, border) = colors(p, b.variant, state);
    if !b.enabled {
        fill = fill.gamma_multiply(0.5);
        fg = fg.gamma_multiply(0.5);
    }
    let radius = CornerRadius::same(6);
    if matches!(b.variant, Variant::Outline) {
        ui.painter().add(shadow_xs(p).as_shape(r, radius));
    }
    ui.painter().rect(r, radius, fill, border.map_or(Stroke::NONE, |c| Stroke::new(1.0, c)), StrokeKind::Inside);
    if resp.has_focus() {
        focus_ring(ui, p, r, 6);
    }
    if b.busy {
        ui.put(Rect::from_center_size(r.center(), vec2(16.0, 16.0)), egui::Spinner::new().color(fg).size(16.0));
        return resp;
    }
    let mut x = r.center().x - content / 2.0;
    let cy = r.center().y;
    if let Some(i) = b.lead {
        icon(ui, i, Rect::from_min_size(pos2(x, cy - icon_w / 2.0), vec2(icon_w, icon_w)), fg);
        x += icon_w + if has_text { gap } else { 0.0 };
    }
    if has_text {
        let gw = galley.size().x;
        let clip = ui.painter().with_clip_rect(r.shrink(2.0));
        clip.galley_with_override_text_color(pos2(x, cy - galley.size().y / 2.0), galley, fg);
        x += gw + gap;
    }
    if let Some(i) = b.trail {
        icon(ui, i, Rect::from_min_size(pos2(x, cy - icon_w / 2.0), vec2(icon_w, icon_w)), fg);
    }
    if live && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// A square icon-only button, `size` wide (28 in toolbars, 32 next to 32 pt buttons).
pub fn icon_button(ui: &mut Ui, p: &Palette, icon_name: &str, size: f32, variant: Variant, tip: &str) -> Response {
    let resp = btn(ui, p, Btn { width: size, height: size, ..Btn::new("", variant).lead(icon_name) });
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}

/// The form's main button (shadcn default, 36 pt), `width` wide (0: as wide as its label), with
/// an arrow after the label.
pub fn primary(ui: &mut Ui, p: &Palette, text: &str, width: f32, arrow: bool, busy: bool) -> Response {
    button(ui, p, text, width, if arrow { Some("arrow-right") } else { None }, true, busy, true)
}

/// The outline button (36 pt).
pub fn secondary(ui: &mut Ui, p: &Palette, text: &str, width: f32, lead: Option<&str>) -> Response {
    button(ui, p, text, width, lead, false, false, true)
}

#[allow(clippy::too_many_arguments)] // One painter for both kinds of form button.
pub fn button(ui: &mut Ui, p: &Palette, text: &str, width: f32, icon_name: Option<&str>, primary: bool, busy: bool, enabled: bool) -> Response {
    let mut b = Btn::new(text, if primary { Variant::Primary } else { Variant::Outline }).width(width).height(36.0).busy(busy).enabled(enabled);
    match icon_name {
        Some("arrow-right") => b.trail = Some("arrow-right"),
        Some(i) => b.lead = Some(i),
        None => {}
    }
    btn(ui, p, b)
}

/// A keyboard shortcut chip (`⌘K`) ending at `right`, centred on `cy`; its left edge.
pub fn kbd(ui: &Ui, p: &Palette, right: f32, cy: f32, keys: &str) -> f32 {
    let g = ui.painter().layout_no_wrap(keys.to_string(), medium(11.0), p.text2);
    let r = Rect::from_min_max(pos2(right - g.size().x - 10.0, cy - 10.0), pos2(right, cy + 10.0));
    ui.painter().rect(r, CornerRadius::same(4), p.muted, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ui.painter().galley(r.center() - g.size() / 2.0, g, p.text2);
    r.left()
}

/// A field's label: 12 pt medium, muted, above the field.
pub fn label(ui: &mut Ui, p: &Palette, text: &str) {
    ui.label(egui::RichText::new(text).font(medium(12.0)).color(p.text2));
}

/// A text field: `label` above, an optional leading icon, an eye toggle for a password, a link at
/// the label's right (Forgot password?).
pub struct Field<'a> {
    pub label: &'a str,
    pub hint: &'a str,
    pub icon: Option<&'a str>,
    pub password: Option<&'a mut bool>,
    pub link: Option<&'a str>,
    pub id: &'a str,
}

/// The height of Home's form fields and buttons.
pub const FIELD_H: f32 = 36.0;

/// Draw `f` editing `text`, `width` wide; `(field response, link clicked)`.
pub fn field(ui: &mut Ui, p: &Palette, f: Field<'_>, text: &mut String, width: f32) -> (Response, bool) {
    let mut link_clicked = false;
    if !f.label.is_empty() || f.link.is_some() {
        ui.allocate_ui_with_layout(vec2(width, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            label(ui, p, f.label);
            if let Some(l) = f.link {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    link_clicked = link(ui, p, l).clicked();
                });
            }
        });
        ui.add_space(6.0);
    }
    let (r, _) = ui.allocate_exact_size(vec2(width, FIELD_H), Sense::hover());
    let id = ui.make_persistent_id(("home-field", f.id));
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    ui.painter().add(shadow_xs(p).as_shape(r, CornerRadius::same(6)));
    ui.painter().rect(
        r,
        CornerRadius::same(6),
        if p.dark { mix(p.card, p.input, 0.3) } else { p.card },
        Stroke::new(1.0, p.input),
        StrokeKind::Inside,
    );
    if focused {
        focus_ring(ui, p, r, 6);
    }
    let mut x = r.left() + 12.0;
    if let Some(i) = f.icon {
        icon(ui, i, Rect::from_center_size(pos2(x + 8.0, r.center().y), vec2(16.0, 16.0)), p.text2);
        x += 26.0;
    }
    let mut right = r.right() - 10.0;
    let mut toggled = false;
    if let Some(show) = f.password.as_deref() {
        let er = Rect::from_center_size(pos2(right - 10.0, r.center().y), vec2(24.0, 24.0));
        let resp = ui.interact(er, id.with("eye"), Sense::click()).on_hover_text(if *show {
            crate::tl!("Hide password")
        } else {
            crate::tl!("Show password")
        });
        icon(ui, if *show { "eye-off" } else { "eye" }, er.shrink(4.0), if resp.hovered() { p.text } else { p.text2 });
        toggled = resp.clicked();
        right -= 30.0;
    }
    let tr = Rect::from_min_max(pos2(x, r.top() + 2.0), pos2(right, r.bottom() - 2.0));
    let hidden = f.password.as_deref().is_some_and(|s| !*s);
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .frame(egui::Frame::NONE)
        .hint_text(egui::RichText::new(f.hint).color(p.text2))
        .text_color(p.text)
        .font(regular(14.0))
        .password(hidden)
        .align(egui::Align2::LEFT_CENTER)
        .margin(egui::Margin::ZERO);
    let resp = ui.put(tr, edit);
    if toggled && let Some(show) = f.password {
        *show = !*show;
    }
    (resp, link_clicked)
}

/// shadcn's link button: text that underlines on hover.
pub fn link(ui: &mut Ui, p: &Palette, text: &str) -> Response {
    let g = ui.painter().layout_no_wrap(text.to_string(), medium(13.0), p.text);
    let (r, resp) = ui.allocate_exact_size(g.size(), Sense::click());
    let hovered = resp.hovered();
    ui.painter().galley(r.min, g, p.text);
    if hovered {
        ui.painter().hline(r.x_range(), r.bottom() + 1.0, Stroke::new(1.0, p.text));
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// A checkbox with its label; whether it was clicked (it flips `on`).
pub fn checkbox(ui: &mut Ui, p: &Palette, on: &mut bool, label: &str) -> bool {
    let galley = ui.painter().layout(label.to_string(), regular(13.5), p.text, 360.0);
    let (r, resp) = ui.allocate_exact_size(vec2(26.0 + galley.size().x, galley.size().y.max(18.0)), Sense::click());
    let b = Rect::from_min_size(pos2(r.left(), r.top() + (r.height() - 16.0) / 2.0).round(), vec2(16.0, 16.0));
    check_box_at(ui, p, b, *on, resp.hovered());
    ui.painter().galley(pos2(r.left() + 26.0, r.center().y - galley.size().y / 2.0), galley, p.text);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        *on = !*on;
    }
    resp.clicked()
}

/// Paint a 16 pt checkbox in `b`.
pub fn check_box_at(ui: &Ui, p: &Palette, b: Rect, on: bool, hovered: bool) {
    if on {
        ui.painter().rect_filled(b, CornerRadius::same(4), p.primary);
        icon(ui, "check", b.shrink(2.0), p.on_primary);
    } else {
        ui.painter().add(shadow_xs(p).as_shape(b, CornerRadius::same(4)));
        let edge = if hovered { p.ring } else { p.input };
        ui.painter().rect(b, CornerRadius::same(4), p.card, Stroke::new(1.0, edge), StrokeKind::Inside);
    }
}

/// A round avatar with initials.
pub fn avatar(ui: &Ui, center: Pos2, size: f32, initials: &str, color: u8) {
    ui.painter().circle_filled(center, size / 2.0, avatar_color(color));
    ui.painter().text(center, egui::Align2::CENTER_CENTER, initials, medium(size * 0.4), Color32::WHITE);
}

/// An avatar ringed in `ring` (the surface it sits on): for stacks.
pub fn avatar_ringed(ui: &Ui, center: Pos2, size: f32, initials: &str, fill: Color32, ring: Color32) {
    ui.painter().circle(center, size / 2.0, fill, Stroke::new(2.0, ring));
    ui.painter().text(center, egui::Align2::CENTER_CENTER, initials, medium(size * 0.4), Color32::WHITE);
}

/// A switch; whether it was clicked (it flips `on`).
pub fn toggle(ui: &mut Ui, p: &Palette, on: &mut bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 18.0), Sense::click());
    ui.painter().rect_filled(r, CornerRadius::same(9), if *on { p.primary } else { p.input });
    let x = if *on { r.right() - 9.0 } else { r.left() + 9.0 };
    let thumb = if *on {
        p.on_primary
    } else if p.dark {
        p.text
    } else {
        p.card
    };
    ui.painter().circle_filled(pos2(x, r.center().y), 7.0, thumb);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        *on = !*on;
    }
    resp.clicked()
}

/// shadcn tabs used as a segmented control: a muted track, the chosen item a raised card-coloured
/// pill. The index clicked, if any.
pub fn segmented(ui: &mut Ui, p: &Palette, items: &[&str], chosen: usize, id: &str) -> Option<usize> {
    let font = medium(13.0);
    let galleys: Vec<_> = items.iter().map(|l| ui.painter().layout_no_wrap((*l).to_string(), font.clone(), p.text)).collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + 24.0).collect();
    let (r, _) = ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 6.0, 32.0), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(8), p.muted);
    let mut x = r.left() + 3.0;
    let mut clicked = None;
    for (i, (g, w)) in galleys.into_iter().zip(widths).enumerate() {
        let tr = Rect::from_min_size(pos2(x, r.top() + 3.0), vec2(w, 26.0));
        let resp = ui.interact(tr, ui.scope_id().with((id, i)), Sense::click());
        let on = i == chosen;
        if on {
            ui.painter().add(shadow_xs(p).as_shape(tr, CornerRadius::same(6)));
            let edge = if p.dark { Stroke::new(1.0, p.input) } else { Stroke::NONE };
            ui.painter().rect(tr, CornerRadius::same(6), if p.dark { p.input.gamma_multiply(0.5) } else { p.card }, edge, StrokeKind::Inside);
        }
        let color = if on || resp.hovered() { p.text } else { p.text2 };
        ui.painter().galley_with_override_text_color(tr.center() - g.size() / 2.0, g, color);
        if resp.hovered() && !on {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() && !on {
            clicked = Some(i);
        }
        x += w;
    }
    clicked
}

/// A rounded card behind what `body` draws (card fill, the border, `margin` inside).
pub fn card<R>(ui: &mut Ui, p: &Palette, margin: f32, radius: u8, body: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::NONE
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(egui::Margin::same(margin as i8))
        .show(ui, body)
        .inner
}

/// The error under a form: shadcn's destructive alert.
pub fn error_line(ui: &mut Ui, p: &Palette, text: &str, width: f32) {
    let galley = ui.painter().layout(crate::i18n::msg(text).to_string(), regular(13.0), p.danger, width - 44.0);
    let (r, _) = ui.allocate_exact_size(vec2(width, galley.size().y + 20.0), Sense::hover());
    ui.painter().rect(r, CornerRadius::same(8), p.danger.gamma_multiply(0.06), Stroke::new(1.0, p.danger.gamma_multiply(0.45)), StrokeKind::Inside);
    icon(ui, "info", Rect::from_min_size(pos2(r.left() + 12.0, r.top() + 11.0), vec2(16.0, 16.0)), p.danger);
    ui.painter().galley(pos2(r.left() + 36.0, r.top() + 10.0), galley, p.danger);
}
