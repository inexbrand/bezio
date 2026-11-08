//! Bitmap cursors in the browser. eframe shows only CSS keyword cursors (`default`, `crosshair`…),
//! so the tool glyphs the app hands over as bitmaps (`PlatformOutput::cursor_image`: the Pen and its
//! badges, Direct Selection's hollow arrow, Rotate, the Eyedropper…) become the canvas's CSS cursor
//! here, a PNG `url()`. The browser then moves the cursor with the pointer at once, as it does
//! system cursors, instead of a glyph painted into the canvas a few frames behind (#444).
//!
//! The rule lives in a `<style>` element with `!important`, over the inline `cursor` eframe sets on
//! the canvas every frame; without a bitmap the element is empty and eframe's cursor shows.

use egui::CustomCursorImage;
use image::ImageEncoder as _;

const STYLE_ID: &str = "vectorcraft_cursor";
const CANVAS_ID: &str = "vectorcraft_canvas";

/// The bitmap cursor the page shows now.
#[derive(Default)]
pub struct CssCursor {
    shown: Option<CustomCursorImage>,
}

impl CssCursor {
    /// Show `image` (straight RGBA at the display's device pixels) as the canvas's cursor, or the
    /// cursor eframe sets when `None`. Unchanged bitmaps (the same `Arc`) cost nothing.
    pub fn apply(&mut self, image: Option<&CustomCursorImage>) {
        let same = match (&self.shown, image) {
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(&a.rgba, &b.rgba) && a.hotspot == b.hotspot,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        let css = image.and_then(rule).unwrap_or_default();
        match style_element() {
            Some(style) => style.set_text_content(Some(&css)),
            None => log::warn!("no style element for the cursor"),
        }
        self.shown = image.cloned();
    }
}

/// The CSS rule showing `image` on the canvas: the bitmap at the display's pixel ratio
/// (`image-set`), its hotspot in CSS pixels, the crosshair where the browser refuses the bitmap.
fn rule(image: &CustomCursorImage) -> Option<String> {
    let dpr = web_sys::window().map(|w| w.device_pixel_ratio()).filter(|r| r.is_finite() && *r > 0.0).unwrap_or(1.0);
    let png = png(image)?;
    let url = format!("data:image/png;base64,{}", vectorcraft_format::base64_encode(&png));
    let (hx, hy) = ((f64::from(image.hotspot[0]) / dpr).round(), (f64::from(image.hotspot[1]) / dpr).round());
    Some(format!(
        "#{CANVAS_ID} {{ cursor: url(\"{url}\") {hx} {hy}, crosshair !important; \
         cursor: -webkit-image-set(url(\"{url}\") {dpr}x) {hx} {hy}, crosshair !important; \
         cursor: image-set(url(\"{url}\") {dpr}x) {hx} {hy}, crosshair !important; }}"
    ))
}

/// The bitmap as a PNG.
fn png(image: &CustomCursorImage) -> Option<Vec<u8>> {
    let [w, h] = image.size;
    if image.rgba.len() != usize::from(w) * usize::from(h) * 4 {
        return None;
    }
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&image.rgba, u32::from(w), u32::from(h), image::ExtendedColorType::Rgba8)
        .map_err(|e| log::warn!("cursor bitmap not encoded: {e}"))
        .ok()?;
    Some(out)
}

/// The page's cursor `<style>` element, made the first time.
fn style_element() -> Option<web_sys::Element> {
    let document = web_sys::window()?.document()?;
    if let Some(style) = document.get_element_by_id(STYLE_ID) {
        return Some(style);
    }
    let style = document.create_element("style").ok()?;
    style.set_id(STYLE_ID);
    document.body()?.append_child(&style).ok()?;
    Some(style)
}
