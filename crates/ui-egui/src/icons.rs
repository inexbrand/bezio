//! Icon lookup and drawing (SVGs rasterized by egui_extras, tinted with theme colours).

use std::sync::OnceLock;

use craft_ui::icons::{SvgIconSet, SvgStyle};
use egui::{Color32, ImageSource, Rect, Ui, Vec2};

fn table() -> &'static SvgIconSet {
    static T: OnceLock<SvgIconSet> = OnceLock::new();
    T.get_or_init(|| {
        SvgIconSet::new(crate::icon_data::ICONS, SvgStyle { current_color: "white", stroke_width: Some("1.6") }, "bytes://icon/", "square-dashed")
    })
}

pub fn exists(name: &str) -> bool {
    table().contains(name)
}

/// Map tool-catalogue icon names to SVG files.
pub fn tool_icon(name: &str) -> &'static str {
    match name {
        "tool-selection" => "dc-selection",
        "tool-direct" => "dc-direct",
        "tool-group-select" => "dc-group-select",
        "tool-magic-wand" => "dc-magic-wand",
        "tool-lasso" => "dc-lasso",
        "tool-pen" => "dc-pen",
        "tool-pen-add" => "dc-pen-add",
        "tool-pen-delete" => "dc-pen-delete",
        "tool-anchor" => "dc-anchor",
        "tool-curvature" => "dc-curvature",
        "tool-type" => "dc-type",
        "tool-type-area" => "dc-type-area",
        "tool-type-path" => "dc-type-path",
        "tool-type-vertical" => "dc-type-vertical",
        "tool-type-vertical-area" => "dc-type-vertical-area",
        "tool-type-vertical-path" => "dc-type-vertical-path",
        "tool-touch-type" => "dc-touch-type",
        "tool-line" => "dc-line",
        "tool-arc" => "dc-arc",
        "tool-spiral" => "dc-spiral",
        "tool-rect-grid" => "dc-rect-grid",
        "tool-polar-grid" => "dc-polar-grid",
        "tool-rect" => "dc-rect",
        "tool-rounded-rect" => "dc-rounded-rect",
        "tool-ellipse" => "dc-ellipse",
        "tool-polygon" => "dc-polygon",
        "tool-star" => "dc-star",
        "tool-flare" => "dc-flare",
        "tool-brush" => "dc-paintbrush",
        "tool-blob-brush" => "dc-blob-brush",
        "tool-shaper" => "dc-shaper",
        "tool-pencil" => "dc-pencil",
        "tool-smooth" => "dc-smooth",
        "tool-path-eraser" => "dc-path-eraser",
        "tool-join" => "dc-join",
        "tool-eraser" => "dc-eraser",
        "tool-scissors" => "dc-scissors",
        "tool-knife" => "dc-knife",
        "tool-mirror-cut" => "dc-mirror-cut",
        "tool-line-cut" => "dc-line-cut",
        "tool-rect-cut" => "dc-rect-cut",
        "tool-rotate" => "dc-rotate",
        "tool-reflect" => "dc-reflect",
        "tool-scale" => "dc-scale",
        "tool-shear" => "dc-shear",
        "tool-reshape" => "dc-reshape",
        "tool-width" => "dc-width",
        "tool-warp" => "dc-warp",
        "tool-twirl" => "dc-twirl",
        "tool-pucker" => "dc-pucker",
        "tool-bloat" => "dc-bloat",
        "tool-scallop" => "dc-scallop",
        "tool-crystallize" => "dc-crystallize",
        "tool-wrinkle" => "dc-wrinkle",
        "tool-free-transform" => "dc-free-transform",
        "tool-puppet" => "dc-puppet",
        "tool-shape-builder" => "dc-shape-builder",
        "tool-bucket" => "dc-live-bucket",
        "tool-live-select" => "dc-live-select",
        "tool-perspective" => "dc-perspective",
        "tool-perspective-select" => "dc-perspective-select",
        "tool-mesh" => "dc-mesh",
        "tool-gradient" => "dc-gradient",
        "tool-eyedropper" => "dc-eyedropper",
        "tool-measure" => "dc-measure",
        "tool-dimension" => "dc-dimension",
        "tool-blend" => "dc-blend",
        "tool-symbol" => "dc-symbol-sprayer",
        "tool-symbol-shifter" => "dc-symbol-shifter",
        "tool-symbol-scruncher" => "dc-symbol-scruncher",
        "tool-symbol-sizer" => "dc-symbol-sizer",
        "tool-symbol-spinner" => "dc-symbol-spinner",
        "tool-symbol-stainer" => "dc-symbol-stainer",
        "tool-symbol-screener" => "dc-symbol-screener",
        "tool-symbol-styler" => "dc-symbol-styler",
        "tool-graph" => "dc-graph-column",
        "tool-graph-stacked-column" => "dc-graph-stacked-column",
        "tool-graph-bar" => "dc-graph-bar",
        "tool-graph-stacked-bar" => "dc-graph-stacked-bar",
        "tool-graph-line" => "dc-graph-line",
        "tool-graph-area" => "dc-graph-area",
        "tool-graph-scatter" => "dc-graph-scatter",
        "tool-graph-pie" => "dc-graph-pie",
        "tool-graph-radar" => "dc-graph-radar",
        "tool-artboard" => "dc-artboard",
        "tool-slice" => "dc-slice",
        "tool-slice-select" => "dc-slice-select",
        "tool-hand" => "dc-hand",
        "tool-rotate-view" => "dc-rotate-view",
        "tool-print-tiling" => "dc-print-tiling",
        "tool-zoom" => "dc-zoom",
        other => {
            if exists(other) {
                table().canonical_name(other).unwrap_or("square-dashed")
            } else {
                "square-dashed"
            }
        }
    }
}

pub fn source(name: &str) -> ImageSource<'static> {
    table().source(name)
}

/// Paint icon `name` into `rect` tinted with `tint`. The Selection arrow is drawn solid and Direct
/// Selection's as an outline, so the "black" and "white" arrows users know read apart in every
/// theme: a fixed black fill under a light outline made the Selection arrow look hollow (Direct
/// Selection's) on the dark themes.
pub fn paint(ui: &Ui, name: &str, rect: Rect, tint: Color32) {
    egui::Image::new(source(name)).tint(tint).fit_to_exact_size(rect.size()).paint_at(ui, rect);
}

/// An icon widget of `size` points.
pub fn icon(ui: &mut Ui, name: &str, size: f32, tint: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint(ui, name, rect, tint);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tints of the images `name` paints, bottom first.
    fn tints(name: &str, tint: Color32) -> Vec<Color32> {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let draw = |ui: &mut Ui| paint(ui, name, Rect::from_min_size(egui::Pos2::ZERO, Vec2::splat(24.0)), tint);
        // The first frame loads the images; the second draws them.
        ctx.run_ui(egui::RawInput::default(), draw).textures_delta.clear();
        let mut out = ctx.run_ui(egui::RawInput::default(), draw);
        out.textures_delta.clear();
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Mesh(m) => m.vertices.first().map(|v| v.color),
                egui::Shape::Rect(r) if r.brush.is_some() => Some(r.fill),
                _ => None,
            })
            .collect()
    }

    /// Icons are one layer in the theme's colour; the Selection arrow is solid and Direct
    /// Selection's an outline (a reported swap in the dark themes came from a fixed black fill).
    #[test]
    fn the_selection_arrows_are_solid_and_outline_in_the_theme_colour() {
        let light = Color32::from_gray(220);
        assert_eq!(tints("dc-selection", light), [light]);
        assert_eq!(tints("dc-direct", light), [light]);
        let svg = |name| crate::icon_data::ICONS.iter().find(|(n, _)| *n == name).map(|(_, b)| String::from_utf8_lossy(b).into_owned()).unwrap();
        assert!(svg("dc-selection").contains("fill=\"currentColor\""), "solid");
        assert!(svg("dc-direct").contains("fill=\"none\""), "outline");
    }

    /// Every tool in the catalogue has an icon of its own (the Symbol, graph, vertical type and
    /// selection variants included), and it exists.
    #[test]
    fn every_tool_has_its_own_icon() {
        let mut seen = std::collections::HashMap::new();
        for t in vectorcraft_tools::catalog::all_tools() {
            let icon = tool_icon(t.icon);
            assert!(exists(icon), "{} → {icon}", t.id);
            if let Some(other) = seen.insert(icon, t.id) {
                panic!("{} and {other} share {icon}", t.id);
            }
        }
    }

    /// Characterize the pre-extraction loader against every embedded asset, including custom
    /// icons. A shared-crate update must not silently change our stroke weight or cache keys.
    #[test]
    fn shared_catalog_preserves_existing_icons() {
        for (name, original) in crate::icon_data::ICONS {
            let expected = String::from_utf8_lossy(original).replace("currentColor", "white").replace("stroke-width=\"2\"", "stroke-width=\"1.6\"");
            let ImageSource::Bytes { uri, bytes } = source(name) else { panic!("expected SVG bytes") };
            assert_eq!(uri.as_ref(), format!("bytes://icon/{name}.svg"));
            assert_eq!(bytes.as_ref(), expected.as_bytes(), "{name}");
            assert!(exists(name));
            assert_eq!(tool_icon(name), *name);
        }
    }

    #[test]
    fn shared_catalog_preserves_fallback_and_tool_aliases() {
        let ImageSource::Bytes { uri, bytes } = source("missing-icon") else { panic!("expected SVG bytes") };
        let ImageSource::Bytes { bytes: fallback, .. } = source("square-dashed") else { panic!("expected SVG bytes") };
        assert_eq!(uri.as_ref(), "bytes://icon/missing-icon.svg");
        assert_eq!(bytes.as_ref(), fallback.as_ref());
        assert!(!exists("missing-icon"));
        assert_eq!(tool_icon("missing-icon"), "square-dashed");
        assert_eq!(tool_icon("tool-selection"), "dc-selection");
    }
}
