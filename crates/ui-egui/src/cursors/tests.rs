use super::*;

/// A click lands where the glyph points: in every painted tool cursor's image, the icon's own
/// mark color (not only its halo) covers the hotspot pixel or one next to it.
#[test]
fn every_tool_cursors_hotspot_is_on_its_glyph() {
    use craft::ui::primitives::{painted_image, register_app_icons};
    use craft::ui::runtime::env::Env;
    crate::icons::register();
    register_app_icons(&CURSOR_ICONS);
    let mut missed = Vec::new();
    crate::testing::ui_context()
        .run_ui(Default::default(), |ui| {
            let env = Env::of(ui);
            // The tool marks are black; their white halo is not a part of the glyph a click lands on.
            let near_ink = |px: &[u8]| px[3] == 255 && px[..3].iter().all(|value| *value <= 8);
            for c in GLYPHS {
                let cb::Cursor::Painted(painted @ PaintedCursor::Tool { .. }) = tool_cursor(c) else { continue };
                let Some(image) = painted_image(&env, &painted, 2.0) else {
                    missed.push(format!("{c:?}: no image"));
                    continue;
                };
                let ([w, h], [hx, hy]) = (image.size.map(usize::from), image.hotspot.map(usize::from));
                let on_glyph = (hy.saturating_sub(1)..=(hy + 1).min(h - 1))
                    .flat_map(|y| (hx.saturating_sub(1)..=(hx + 1).min(w - 1)).map(move |x| (y * w + x) * 4))
                    .any(|i| near_ink(&image.rgba[i..i + 4]));
                if !on_glyph {
                    missed.push(format!("{c:?}"));
                }
            }
        })
        .textures_delta
        .clear();
    assert!(missed.is_empty(), "hotspots off their glyphs: {missed:?}");
}

/// The cursors the OS has itself (the arrow, the crosshair, the I-beam, the resize arrows, the
/// not-allowed sign) are the system's, so they follow the user's pointer scheme; the hand and the
/// magnifiers are the system's only where the platform draws them.
#[test]
fn cursors_the_os_has_are_the_system_ones() {
    for c in [Cursor::Arrow, Cursor::Move, Cursor::Crosshair, Cursor::Text, Cursor::ResizeH, Cursor::ResizeNwSe, Cursor::NotAllowed] {
        assert!(matches!(tool_cursor(c), cb::Cursor::System(_)), "{c:?} is the system's");
    }
    assert_eq!(system_icon(Cursor::Text), Some(CursorIcon::Text));
    assert_eq!(system_icon(Cursor::Pen), None, "no system has the pen");
    assert_eq!(system_icon(Cursor::Hand).is_some(), SYSTEM_HANDS);
    assert!(matches!(tool_cursor(Cursor::Pen), cb::Cursor::Painted(_)), "the pen is drawn");
}

/// One tool switches between these looks as the pointer moves (the Curvature pen, the Hand while it
/// pans, the type tools). Those no OS has are drawn at the app's own cursor size.
#[test]
fn a_tools_own_cursors_are_drawn_like_its_own() {
    use craft::ui::primitives::{painted_image, register_app_icons};
    use craft::ui::runtime::env::Env;
    crate::icons::register();
    register_app_icons(&CURSOR_ICONS);
    let mut pairs = vec![(Cursor::Curvature, Cursor::PenConvert), (Cursor::TypeArea, Cursor::TypeVertical)];
    if !SYSTEM_HANDS {
        pairs.push((Cursor::Hand, Cursor::HandGrab));
    }
    crate::testing::ui_context()
        .run_ui(Default::default(), |ui| {
            let env = Env::of(ui);
            for &(own, other) in &pairs {
                for c in [own, other] {
                    let cb::Cursor::Painted(painted) = tool_cursor(c) else { panic!("{c:?} beside {own:?} comes from the desktop's cursor theme") };
                    let (one, two) = (painted_image(&env, &painted, 1.0), painted_image(&env, &painted, 2.0));
                    let (Some(one), Some(two)) = (one, two) else { panic!("{c:?} has no image") };
                    assert!(two.size[0] > one.size[0] && two.size[1] > one.size[1], "{c:?} grows with the cursor scale");
                }
            }
        })
        .textures_delta
        .clear();
    assert!(matches!(tool_cursor(Cursor::Busy), cb::Cursor::System(_)), "the wait pointer stays the system's");
}

/// The Direct Selection arrow, the Hand and a tool cursor draw in black and white only, in the Modern and Classic color schemes and in light and dark interfaces: no pixel takes the accent or
/// another hue over the artwork.
#[test]
fn drawing_pointers_draw_in_black_and_white() {
    use craft::ui::primitives::{painted_image, register_app_icons};
    use craft::ui::runtime::env::Env;
    use craft::ui::runtime::frame::{FrameInput, set_input};
    crate::icons::register();
    register_app_icons(&CURSOR_ICONS);
    // The Selection arrow and the crosshair are the system's (`system_icon`); the Hand is on the web.
    let pointers: Vec<Cursor> = [Cursor::ArrowHollow, Cursor::Hand, Cursor::Pen].into_iter().filter(|c| system_icon(*c).is_none()).collect();
    use crate::theme::{Brightness, Scheme};
    let looks = [(Scheme::Modern, Brightness::Dark), (Scheme::Classic, Brightness::MediumDark), (Scheme::Classic, Brightness::Light)];
    for (scheme, brightness) in looks {
        let ctx = crate::testing::ui_context();
        let prefs = vectorcraft_engine::Prefs { ui_color_scheme: scheme.id().into(), ui_brightness: brightness.id().into(), ..Default::default() };
        set_input(&ctx, FrameInput::new(crate::app::root_env(&prefs, 1.0, None)));
        ctx.run_ui(Default::default(), |ui| {
            let env = Env::of(ui);
            for &c in &pointers {
                let cb::Cursor::Painted(painted) = tool_cursor(c) else { panic!("{c:?} is painted") };
                let image = painted_image(&env, &painted, 2.0).unwrap_or_else(|| panic!("{c:?} has no image"));
                let tinted = image
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .find(|px| px[3] > 0 && px[..3].iter().max().zip(px[..3].iter().min()).is_some_and(|(hi, lo)| hi - lo > 8));
                assert!(tinted.is_none(), "{scheme:?} {brightness:?} {c:?}: a pixel takes a hue: {tinted:?}");
            }
        })
        .textures_delta
        .clear();
    }
}

/// A `cursor-` icon name a cursor uses must be in the set the host registers.
#[test]
fn every_cursor_icon_the_app_names_is_in_its_set() {
    for c in GLYPHS {
        let cb::Cursor::Painted(PaintedCursor::Tool { icon, .. } | PaintedCursor::PointerTool { icon, .. }) = tool_cursor(c) else { continue };
        if icon.name().starts_with("cursor-") {
            assert!(CURSOR_ICONS.icons.iter().any(|(name, _)| *name == icon.name()), "{c:?} names {}", icon.name());
        }
    }
}

/// Painted cursors use the SVG's alpha as ink. Drawing the vent in white makes it solid ink.
#[test]
fn the_painted_pen_nibs_keep_their_breather_holes() {
    use craft::ui::primitives::{painted_image, register_app_icons};
    use craft::ui::runtime::env::Env;

    register_app_icons(&crate::icons::APP_ICONS);
    register_app_icons(&CURSOR_ICONS);
    crate::testing::ui_context()
        .run_ui(Default::default(), |ui| {
            let env = Env::of(ui);
            // The tool marks are black, drawn on the icon's 24-unit box at one point per unit.
            let is_ink = |px: &[u8]| px[3] >= 240 && px[..3].iter().all(|value| *value <= 8);
            let scale = 4.0;
            let from_art_units = scale;
            for c in [Cursor::Pen, Cursor::PenConvert, Cursor::PenJoin, Cursor::Curvature] {
                let cb::Cursor::Painted(painted @ PaintedCursor::Tool { hotspot, .. }) = tool_cursor(c) else {
                    panic!("{c:?} must have painted tool art");
                };
                let image = painted_image(&env, &painted, scale).expect("the cursor fits in its bitmap");
                let [hx, hy] = image.hotspot.map(f32::from);
                let pixel = |x: f32, y: f32| {
                    let x = (hx + (x - hotspot.x) * from_art_units).round() as usize;
                    let y = (hy + (y - hotspot.y) * from_art_units).round() as usize;
                    let i = (y * usize::from(image.size[0]) + x) * 4;
                    &image.rgba[i..i + 4]
                };
                assert!(is_ink(pixel(9.5, 13.2)), "{c:?}: the nib body is ink");
                assert!(!is_ink(pixel(6.62, 12.86)), "{c:?}: the vent must break up the ink");
            }
        })
        .textures_delta
        .clear();
}
