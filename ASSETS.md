# Asset attribution

Every non-code asset in this repository (icons, images, fonts, example art, colour profiles, presets) is listed here with its author, source and licence. `cargo xtask assets` (part of `cargo xtask ci`) fails if an asset file is missing from this table.

**Policy (mandatory):** Bezio contains **no Adobe iconography, images, artwork, presets, swatch/brush/symbol/pattern libraries or ICC profiles**. Every asset is either original work by Bezio contributors, or third-party material under an open licence (OSI open source, public domain / CC0, or Creative Commons that allows redistribution), and it is attributed below. Screenshots of Adobe software are never committed.

Generated-in-code art is original and has no file to list. This covers the default swatches, brushes, symbols, patterns, graphic styles, image-trace presets and the vector tool cursors (`crates/ui-egui/src/cursors.rs`).

**Font files are never committed here.** Further fonts come from a local fonts folder outside the repository, through the optional `CRAFT_FONTS_DIR` build option. The small Latin UI/document fonts below predate that rule and stay. The PDF standard-14 font programs inside the vendored PDF reader (`vendor/hayro-interpret/assets/Foxit*.pfb`) are third-party crate data, listed below.

**Optional build input: a fonts folder.** Builds made with `CRAFT_FONTS_DIR=<fonts folder>` embed the Japanese fonts it lists: BIZ UDPGothic Regular and Bold, Shippori Mincho Regular and BIZ UDMincho Regular (web builds: BIZ UDPGothic Regular only), all under the SIL Open Font License 1.1. They are not files in this repository; release packages carry each one's `OFL-<family>.txt`. Builds without `CRAFT_FONTS_DIR` embed none of them.

| Asset | Author | Source | Licence | Notes |
|---|---|---|---|---|
| `assets/brand/bezio-mark.svg` | Project owner (Bezio) | Original work, designed by the project owner for Bezio | MIT OR Apache-2.0 | Bezio mark ("Be" tile), source |
| `assets/brand/bezio-wordmark.svg` | Project owner (Bezio) | Original work, designed by the project owner for Bezio | MIT OR Apache-2.0 | Bezio wordmark, letters set white so the app tints them |
| `assets/brand/bezio-mark-128.png` | Project owner (Bezio) | Original work, designed by the project owner for Bezio | MIT OR Apache-2.0 | Bezio mark, 128 px (in-app mark, web favicon), rendered from the design file |
| `assets/brand/bezio-mark-256.png` | Project owner (Bezio) | Original work, designed by the project owner for Bezio | MIT OR Apache-2.0 | Bezio mark, 256 px (window/taskbar icon) |
| `assets/brand/bezio-mark-512.png` | Project owner (Bezio) | Original work, designed by the project owner for Bezio | MIT OR Apache-2.0 | Bezio mark, 512 px (macOS Dock icon) |
| `assets/brand/bezio.ico` | Project owner (Bezio) | Original work, designed by the project owner for Bezio | MIT OR Apache-2.0 | Bezio mark as a Windows icon (16-256 px entries) |
| `assets/illustrations/bezio-signin.webp` | Bezio contributors | Original work drawn for Bezio (shapes generated in code, composed in the design file) | MIT OR Apache-2.0 | Sign-in screen: sunburst, pen nib, Bézier curve. Sticker lettering is Bowlby One (SIL OFL 1.1) drawn as outlines; no font file is shipped |
| `assets/illustrations/bezio-signup.webp` | Bezio contributors | Original work drawn for Bezio (shapes generated in code, composed in the design file) | MIT OR Apache-2.0 | Sign-up screen: arch window, cursor. Sticker lettering is Bowlby One (SIL OFL 1.1) drawn as outlines; no font file is shipped |
| `assets/illustrations/bezio-team.webp` | Bezio contributors | Original work drawn for Bezio (shapes generated in code, composed in the design file) | MIT OR Apache-2.0 | Create-team screen: circles, named cursors. Sticker lettering is Bowlby One (SIL OFL 1.1) drawn as outlines; no font file is shipped |
| `assets/illustrations/bezio-project.webp` | Bezio contributors | Original work drawn for Bezio (shapes generated in code, composed in the design file) | MIT OR Apache-2.0 | Create-project screen: artboard, swatch fan. Sticker lettering is Bowlby One (SIL OFL 1.1) drawn as outlines; no font file is shipped |
| `packaging/macos/dmg/background.tiff` | Xus Badia (contributed in #493) | Rendered from `packaging/macos/dmg/background.svg` by `packaging/macos/dmg/generate.py` | MIT OR Apache-2.0 | 1x + 2x DMG background; includes the app icon (see its rows), text rendered from OFL-1.1 fonts and LittleCMS's built-in sRGB profile ("No copyright, use freely") |
| `packaging/macos/dmg/DS_Store` | Xus Badia (layout, #493) | Written by `packaging/macos/dmg/generate.py` | MIT OR Apache-2.0 | Finder view settings for the DMG (window, icon size and positions, background alias); no machine data |
| `assets/fonts/Inter-Medium.ttf` | Rasmus Andersson / The Inter Project Authors | https://github.com/rsms/inter | OFL-1.1 (`assets/fonts/OFL-Inter.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/Inter-Regular.ttf` | Rasmus Andersson / The Inter Project Authors | https://github.com/rsms/inter | OFL-1.1 (`assets/fonts/OFL-Inter.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/Inter-SemiBold.ttf` | Rasmus Andersson / The Inter Project Authors | https://github.com/rsms/inter | OFL-1.1 (`assets/fonts/OFL-Inter.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/JetBrainsMono-Regular.ttf` | The JetBrains Mono Project Authors | https://github.com/JetBrains/JetBrainsMono | OFL-1.1 (`assets/fonts/OFL-JetBrainsMono.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/SourceSans3-Bold.ttf` | Paul D. Hunt / Adobe (released as open source) | https://github.com/adobe-fonts/source-sans | OFL-1.1 (`assets/fonts/OFL-SourceSans3.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/SourceSans3-It.ttf` | Paul D. Hunt / Adobe (released as open source) | https://github.com/adobe-fonts/source-sans | OFL-1.1 (`assets/fonts/OFL-SourceSans3.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/SourceSans3-Regular.ttf` | Paul D. Hunt / Adobe (released as open source) | https://github.com/adobe-fonts/source-sans | OFL-1.1 (`assets/fonts/OFL-SourceSans3.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/SourceSans3-Semibold.ttf` | Paul D. Hunt / Adobe (released as open source) | https://github.com/adobe-fonts/source-sans | OFL-1.1 (`assets/fonts/OFL-SourceSans3.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/SourceSerif4-Regular.ttf` | Frank Grießhammer / Adobe (released as open source) | https://github.com/adobe-fonts/source-serif | OFL-1.1 (`assets/fonts/OFL-SourceSerif4.txt`) | Open-source typeface, not product iconography or artwork |
| `assets/fonts/OFL-Inter.txt` | (licence text) | upstream project | — |  |
| `assets/fonts/OFL-JetBrainsMono.txt` | (licence text) | upstream project | — |  |
| `assets/fonts/OFL-SourceSans3.txt` | (licence text) | upstream project | — |  |
| `assets/fonts/OFL-SourceSerif4.txt` | (licence text) | upstream project | — |  |
| `assets/icons/LICENSE-lucide.txt` | (licence text) | upstream project | — |  |
| `assets/icons/hugeicons/LICENSE-hugeicons.txt` | (licence text) | upstream project | — |  |
| `assets/icons/hugeicons/arrow-left.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/arrow-right.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/bell.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/check.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/chevron-down.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/chevron-right.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/clock.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/cloud.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/eye-off.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/eye.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/file.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/folder.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/globe.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/grid.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/home.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/image.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/import.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/info.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/layers.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/link.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/list.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/lock.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/logout.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/mail.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/monitor.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/moon.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/more.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/pin.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/plus.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/search.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/settings.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/sidebar.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/sort.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/sun.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/trash.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/unfold.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/user.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/users.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/hugeicons/x.svg` | Hugeicons | https://hugeicons.com (npm @hugeicons/core-free-icons 4.3.5, free stroke-rounded set; source icon named in the file) | MIT (`assets/icons/hugeicons/LICENSE-hugeicons.txt`) | Home screen icon; stroke set white so the app tints it |
| `assets/icons/align-center-horizontal.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-center-vertical.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-end-horizontal.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-end-vertical.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-horizontal-justify-center.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-horizontal-justify-end.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-horizontal-justify-start.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-start-horizontal.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-start-vertical.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-vertical-justify-center.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-vertical-justify-end.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/align-vertical-justify-start.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/arrow-left-right.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/arrow-up-down.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/blend.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/brush.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/chart-column.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/chevron-down.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/chevron-left.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/chevron-right.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/chevrons-left.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/chevrons-right.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/circle.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/clipboard-paste.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/cloud.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/combine.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/copy.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/dc-actions.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-bottom.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-center.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-hcenter.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-left.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-right.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-top.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-al-vcenter.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-align.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-alignto-artboard.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-alignto-key.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-alignto-selection.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-anchor.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-anchor-smooth.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-appearance.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-arc.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-arrow-down.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-arrow-extend.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-arrow-tip.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-arrow-up.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-artboard.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-artboard-options.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-artboards.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-blend.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-bloat.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-blob-brush.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-cap-butt.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-cap-round.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-cap-square.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-center-hide.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-center-show.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-clear.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-color-guide.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-crystallize.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-cube.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-curvature.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dash-align.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dash-exact.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dimension.svg` | Osama Amin | Original work, drawn for Bezio: a dimension line with arrowheads between two extension lines | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dir-off.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dir-on.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-direct.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-bottom.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-hcenter.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-hspace.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-left.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-right.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-top.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-vcenter.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-dist-vspace.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-draw-behind.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-draw-inside.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-draw-normal.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-ellipse.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-eraser.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-eyedropper.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-fill-none.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-filter.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-flare.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-folder.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-free-transform.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-fx.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-gamut.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grad-freeform.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grad-linear.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grad-radial.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grad-stroke-across.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grad-stroke-along.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grad-stroke-within.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-gradient.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-graph-area.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-graph-bar.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-graph-column.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-graph-line.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-graph-pie.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-graph-radar.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-graph-scatter.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-graph-stacked-bar.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-graph-stacked-column.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-graphic-styles.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-grid-view.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-group-select.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-hand.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-join-bevel.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-join-miter.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-join-round.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-join.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-knife.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-lasso.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-line-cut.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-line.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-list-view.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-live-bucket.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-live-select.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-magic-wand.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-mask-none.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-measure.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-mesh.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-mirror-cut.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-new-fill.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-new-item.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-new-stroke.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-options.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-paintbrush.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-center.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-justify-all.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-justify-center.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-justify-left.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-justify-right.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-left.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-ltr.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-right.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-para-rtl.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-path-eraser.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pathfinder.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pen.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pen-add.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pen-delete.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pencil.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-perspective.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-perspective-select.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-crop.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-divide.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-exclude.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-intersect.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-merge.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-minus-back.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-minus-front.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-outline.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-trim.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pf-unite.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-place-symbol.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-polar-grid.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-polygon.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-print-tiling.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-pucker.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-puppet.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rearrange.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rect.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rect-cut.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rect-grid.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-reference-point.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-reflect.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-remove-brush.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-reshape.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-reverse.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rotate.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rotate-view.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rounded-rect.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rule-evenodd.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-rule-nonzero.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-scale.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-scallop.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-scissors.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-screen-mode.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-selection.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-shape-builder.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-shaper.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-shear.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-slice.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-slice-select.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-smooth.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-spiral.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-star.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-stroke-center.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-stroke-inside.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-stroke-outside.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-stroke.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-swap.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-swatch-kinds.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-symbol-screener.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-symbol-scruncher.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-symbol-shifter.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-symbol-sizer.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-symbol-spinner.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-symbol-sprayer.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-symbol-stainer.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-symbol-styler.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-touch-type.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-transform-panel.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-transparency.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-twirl.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-type.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-type-area.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-type-path.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-type-vertical.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-type-vertical-area.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-type-vertical-path.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-warp.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-width-profile.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-width.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-wrinkle.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-zoom.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-zoom-large.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/dc-zoom-small.svg` | Bezio contributors | Original work, drawn for Bezio | MIT OR Apache-2.0 |  |
| `assets/icons/ellipsis.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/eraser.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/eye-off.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/eye.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/file-plus.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/flip-horizontal-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/flip-vertical-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/folder-open.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/frame.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/grid-3x3.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/group.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/hand.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/hexagon.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/history.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/house.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/image.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/info.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/lasso.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/layers.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/layout-grid.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/library.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/link-2-off.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/link.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/external-link.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) | Help → app page link |
| `assets/icons/git-branch.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) | Help → GitHub link |
| `assets/icons/globe.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) | Help → website link |
| `assets/icons/message-circle.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) | Discord button and Help → Discord link |
| `assets/icons/lock-open.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/lock.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/map.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/maximize-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/menu.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/minus.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/monitor.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/move-diagonal-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/move.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/paint-bucket.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/paintbrush.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/palette.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/pen-tool.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/pen-tool-add.svg` | Lucide Icons and Contributors; badge by Bezio contributors | https://lucide.dev (lucide-static v1.49.0 `pen-tool`; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) | Lucide's pen-tool with a plus badge |
| `assets/icons/pen-tool-delete.svg` | Lucide Icons and Contributors; badge by Bezio contributors | https://lucide.dev (lucide-static v1.49.0 `pen-tool`; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) | Lucide's pen-tool with a minus badge |
| `assets/icons/pencil.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/pilcrow.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/pin.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/pipette.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/plus.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/printer.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/redo-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/rotate-3d.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/rotate-ccw.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/rotate-cw.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/ruler.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/save.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/scaling.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/scissors.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/search.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/settings.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/shapes.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/share-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/slice.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/sparkles.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/spline-pointer.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/spline.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/spray-can.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/square-dashed.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/square.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/squares-exclude.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/squares-intersect.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/squares-subtract.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/squares-unite.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/squircle.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/star.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/sun.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/swatch-book.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/text-cursor-input.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/tornado.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/trash-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/triangle.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/type.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/undo-2.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/ungroup.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/wand-sparkles.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/waves.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/x.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `assets/icons/zoom-in.svg` | Lucide Icons and Contributors | https://lucide.dev (lucide-static v1.49.0; header kept in file) | ISC; derived from Feather, also MIT (`assets/icons/LICENSE-lucide.txt`) |  |
| `docs/images/dusk-poster.png` | Bezio contributors | Rendered by Bezio from `examples/dusk-poster.vectorcraft` | MIT OR Apache-2.0 |  |
| `examples/dusk-poster.vectorcraft` | Bezio contributors | Original artwork built through the Bezio command API | MIT OR Apache-2.0 |  |
| `examples/dusk-poster.svg` | Bezio contributors | SVG export of the above | MIT OR Apache-2.0 |  |
| `docs/images/shot-1-neon.png` | Bezio contributors | Screenshot of Bezio itself (Bezio/Lucide UI icons only), editing `examples/neon-drive.vectorcraft` | MIT OR Apache-2.0 |  |
| `docs/images/shot-2-ribbons.png` | Bezio contributors | Screenshot of Bezio itself, editing `examples/ribbons.vectorcraft` | MIT OR Apache-2.0 |  |
| `docs/images/shot-3-sheet.png` | Bezio contributors | Screenshot of Bezio itself, editing `examples/feature-sheet.vectorcraft` | MIT OR Apache-2.0 |  |
| `docs/images/shot-4-bezier.png` | Bezio contributors | Screenshot of Bezio itself, editing `examples/feature-sheet.vectorcraft` | MIT OR Apache-2.0 |  |
| `docs/images/shot-5-perspective.png` | Bezio contributors | Screenshot of Bezio itself, editing `examples/perspective-city.vectorcraft` | MIT OR Apache-2.0 |  |
| `docs/images/shot-6-revolve.png` | Bezio contributors | Screenshot of Bezio itself, editing `examples/still-life.vectorcraft` | MIT OR Apache-2.0 |  |
| `docs/images/shot-7-dimensions.png` | Bezio contributors | Screenshot of Bezio itself, editing `examples/bracket-drawing.vectorcraft` | MIT OR Apache-2.0 |  |
| `docs/images/art-still-life.png` | Bezio contributors | Rendered by Bezio from `examples/still-life.vectorcraft` | MIT OR Apache-2.0 |  |
| `examples/still-life.vectorcraft` | Bezio contributors | Original artwork built through the Bezio command API | MIT OR Apache-2.0 |  |
| `examples/bracket-drawing.vectorcraft` | Bezio contributors | Original drawing built through the Bezio command API | MIT OR Apache-2.0 |  |
| `docs/images/art-neon-drive.png` | Bezio contributors | Rendered by Bezio from `examples/neon-drive.vectorcraft` | MIT OR Apache-2.0 |  |
| `docs/images/art-ribbons.png` | Bezio contributors | Rendered by Bezio from `examples/ribbons.vectorcraft` | MIT OR Apache-2.0 |  |
| `docs/images/art-pathfinder.png` | Bezio contributors | Rendered by Bezio from `examples/feature-sheet.vectorcraft` (artboard 1) | MIT OR Apache-2.0 |  |
| `docs/images/art-mesh.png` | Bezio contributors | Rendered by Bezio from `examples/feature-sheet.vectorcraft` (artboard 2) | MIT OR Apache-2.0 |  |
| `docs/images/art-repeat.png` | Bezio contributors | Rendered by Bezio from `examples/feature-sheet.vectorcraft` (artboard 3) | MIT OR Apache-2.0 |  |
| `docs/images/art-envelope.png` | Bezio contributors | Rendered by Bezio from `examples/feature-sheet.vectorcraft` (artboard 4) | MIT OR Apache-2.0 |  |
| `examples/neon-drive.vectorcraft` | Bezio contributors | Original artwork built through the Bezio command API | MIT OR Apache-2.0 |  |
| `examples/ribbons.vectorcraft` | Bezio contributors | Original artwork built through the Bezio command API | MIT OR Apache-2.0 |  |
| `examples/feature-sheet.vectorcraft` | Bezio contributors | Original artwork built through the Bezio command API | MIT OR Apache-2.0 |  |
| `examples/perspective-city.vectorcraft` | Bezio contributors | Original artwork built through the Bezio command API | MIT OR Apache-2.0 |  |
| `vendor/krilla/icc/sRGB-v4.icc` | Clinton Ingram | https://github.com/saucecontrol/Compact-ICC-Profiles | CC0-1.0 (`vendor/krilla/icc/LICENSE`) | Bundled with the vendored krilla PDF writer |
| `vendor/krilla/icc/sRGB-v2-magic.icc` | Clinton Ingram | https://github.com/saucecontrol/Compact-ICC-Profiles | CC0-1.0 (`vendor/krilla/icc/LICENSE`) | Bundled with the vendored krilla PDF writer |
| `vendor/krilla/icc/sGrey-v4.icc` | Clinton Ingram | https://github.com/saucecontrol/Compact-ICC-Profiles | CC0-1.0 (`vendor/krilla/icc/LICENSE`) | Bundled with the vendored krilla PDF writer |
| `vendor/krilla/icc/sGrey-v2-magic.icc` | Clinton Ingram | https://github.com/saucecontrol/Compact-ICC-Profiles | CC0-1.0 (`vendor/krilla/icc/LICENSE`) | Bundled with the vendored krilla PDF writer |
| `vendor/hayro-interpret/assets/CGATS001Compat-v2-micro.icc` | Clinton Ingram | https://github.com/saucecontrol/Compact-ICC-Profiles | CC0-1.0 (`vendor/hayro-interpret/assets/CGATS_LICENSE.txt`) | CMYK fallback profile of the vendored PDF reader |
| `vendor/hayro-interpret/assets/FoxitDingbats.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitFixed.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitFixedBold.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitFixedBoldItalic.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitFixedItalic.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitSans.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitSansBold.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitSansBoldItalic.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitSansItalic.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitSerif.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitSerifBold.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitSerifBoldItalic.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitSerifItalic.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |
| `vendor/hayro-interpret/assets/FoxitSymbol.pfb` | PDFium Authors / Foxit Software Inc. | https://pdfium.googlesource.com/pdfium/ (via https://github.com/LaurenzV/hayro) | BSD-3-Clause (`vendor/hayro-interpret/assets/LICENSE_FOXIT`) | Standard-14 font for PDFs without embedded base fonts (vendored PDF reader) |

## Assets embedded by the PDF backend

The PDF backend keeps the existing standard-font and CMap features. The hayro files below sit in the vendored crate sources under `vendor/` (third-party crate code, not Bezio assets); `hayro-cmap` still comes from crates.io. Hashes identify the pinned contents.

| Crate / file | Author | Source | Licence | SHA-256 | Use |
| --- | --- | --- | --- | --- | --- |
| `hayro-interpret 0.7.0 / assets/FoxitDingbats.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitDingbats.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `845c752392b6c914fb989c75a08b7792b88f542d2499042ef2889f8c814a16ed` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitFixed.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitFixed.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `b6c8fe53f134b8b6d4578cd2d544df4cee9624c4efa8d51a560fb40ea296101b` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitFixedBold.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitFixedBold.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `f1b7159702973f54fc86254ea38bcf3712b2a736eb3a0995751e9f4bb45ad603` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitFixedBoldItalic.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitFixedBoldItalic.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `8a000945843bd31add06aee63bf9fd41b7578b4f3242a4b7cd46349ad9d24d4d` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitFixedItalic.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitFixedItalic.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `5007faf8320fa1fcc08b8894b356ad976f60b992ba29ee5272578bbdebaf3876` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitSans.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitSans.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `a02339e95d20db14cbdfc1c6baf359cd36a091d5434925c3a4040f60e1a1af9e` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitSansBold.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitSansBold.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `7bdfa36de1d5757dcfaf8b8a4be95c6e41c40fa70dbed9d78bf979a7b9959054` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitSansBoldItalic.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitSansBoldItalic.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `555ce45924338e2e4b32821910221ce85da691fd59a9723c4c971a7c5627fc8b` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitSansItalic.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitSansItalic.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `7751cbefeda351708dae8c4a88db043411bc39ab2ae2097685da845d4d16f307` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitSerif.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitSerif.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `4f57d2b9d884af8f907bf22df6019b52d86cbf6214fdbd02b1ae05472a543f35` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitSerifBold.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitSerifBold.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `0bdf4b04e964139818d51eda03d566ba999fc3ba2421b1c6c51f9dc969022e80` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitSerifBoldItalic.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitSerifBoldItalic.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `a406cac82583bf98175cb62c87ed5e95c45fbb34eece63a10b0a13e793cb2e10` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitSerifItalic.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitSerifItalic.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `610ae0687198045c4db5d1a6650fd5e92536631706382eb8b72e38df578d0ae9` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/FoxitSymbol.pfb` | Foxit Software Inc. / PDFium Authors | `vendor/hayro-interpret/assets/FoxitSymbol.pfb` (upstream https://github.com/LaurenzV/hayro) | BSD-3-Clause | `47967d055530e7357088a08403115425643ec2cdfd6201ba8af0fbd7116c1539` | Renders non-embedded standard-14 fonts (pinned hayro-interpret) |
| `hayro-interpret 0.7.0 / assets/CGATS001Compat-v2-micro.icc` | Clinton Ingram (saucecontrol/Compact-ICC-Profiles) | `vendor/hayro-interpret/assets/CGATS001Compat-v2-micro.icc` (upstream https://github.com/LaurenzV/hayro) | CC0-1.0 | `73e1ba37d2bad5bab2a964f40a9eed96209666efc067c3322626214bbef234a0` | Default CMYK colour conversion (pinned hayro-interpret) |
| `hayro-cmap 0.1.0 / assets/cmaps.brotli` | Adobe | https://crates.io/crates/hayro-cmap/0.1.0 | BSD-3-Clause | `ddf37af521d904d5646c2fc37b2b7e912dc1b56f0d210190b61f598154758e46` | Character-code mapping tables required to read CJK PDFs. Non-visual dependency data; existing embedding unchanged |
| `hayro-interpret 0.7.0 / src/font/generated/metrics.rs` | Adobe (Core 14 AFM metrics, PDF specification encodings); tables by The Hayro Authors | `vendor/hayro-interpret/src/font/generated/metrics.rs` (upstream https://github.com/LaurenzV/hayro) | MIT OR Apache-2.0 | `2ec9e608573eda459de1e1d9bda3bb494315e36bee885acc88912a11fe0caa41` | Glyph widths and encodings for non-embedded standard fonts. Non-visual dependency data; existing embedding unchanged |
