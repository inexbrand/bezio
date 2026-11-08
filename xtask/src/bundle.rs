//! `cargo xtask bundle`: build the release app and wrap it as `dist/Bezio.app` (macOS), with an icon
//! made from the Bezio mark by `packaging/macos/icns.sh` (sips and iconutil, as the release DMG).

use std::path::Path;
use std::process::Command;

pub fn run(root: &Path) -> Result<(), String> {
    let status = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(root)
        // Packages vectorcraft and vectorcraft-cli build the binaries bezio and bezio-cli.
        .args(["build", "--release", "-p", "vectorcraft", "-p", "vectorcraft-cli"])
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("release build failed".into());
    }
    let target = std::env::var("CARGO_TARGET_DIR").map(std::path::PathBuf::from).unwrap_or_else(|_| root.join("target"));
    let bundle = root.join("dist/Bezio.app");
    let app = bundle.join("Contents");
    // Nothing to remove on the first run; a real problem shows up when the folders are created.
    let _ = std::fs::remove_dir_all(&bundle);
    std::fs::create_dir_all(app.join("MacOS")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(app.join("Resources")).map_err(|e| e.to_string())?;
    std::fs::copy(target.join("release/bezio"), app.join("MacOS/Bezio")).map_err(|e| format!("copy app: {e}"))?;
    std::fs::copy(target.join("release/bezio-cli"), app.join("MacOS/bezio-cli")).map_err(|e| format!("copy cli: {e}"))?;
    let icon = Command::new("bash").current_dir(root).arg("packaging/macos/icns.sh").arg(app.join("Resources/Bezio.icns")).status();
    if !icon.is_ok_and(|s| s.success()) {
        // A development bundle still runs without its icon (sips and iconutil are macOS only).
        eprintln!("warning: packaging/macos/icns.sh failed; {} has no icon", bundle.display());
    }
    let sha = std::env::var("VECTORCRAFT_BUILD_SHA").unwrap_or_else(|_| "unknown".into());
    std::fs::write(app.join("Info.plist"), info_plist(env!("CARGO_PKG_VERSION"), &sha)).map_err(|e| e.to_string())?;
    println!("built {}", bundle.display());
    Ok(())
}

/// The release `Info.plist` template, which `packaging/macos/package.sh` fills in the same way: the
/// development bundle declares the same document types (Finder opens them with the app).
const INFO_PLIST: &str = include_str!("../../packaging/macos/Info.plist.in");

/// The bundle's `Info.plist`: [`INFO_PLIST`] for `version` and the build commit `sha`.
fn info_plist(version: &str, sha: &str) -> String {
    let short = version.split('-').next().unwrap_or(version);
    INFO_PLIST.replace("@VERSION@", version).replace("@SHORT_VERSION@", short).replace("@BUILD_SHA@", sha)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// File types and wording a raster image editor's packaging carries (lowercase).
    const RASTER_EDITOR: &[&str] = &["pcraft", "psd", "psb", "qoi", "photo", "rastergraphics", "image editor"];

    fn text_files(dir: &Path, out: &mut Vec<(String, String)>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                text_files(&p, out);
            } else if let Ok(t) = std::fs::read_to_string(&p) {
                out.push((p.display().to_string(), t.to_ascii_lowercase()));
            }
        }
    }

    #[test]
    fn packaging_describes_a_vector_app() {
        let mut files = vec![];
        text_files(&crate::root().join("packaging"), &mut files);
        assert!(files.len() > 5, "packaging files found");
        for (path, text) in &files {
            for w in RASTER_EDITOR {
                assert!(!text.contains(w), "{path} mentions `{w}`");
            }
        }
        let read = |p: &str| std::fs::read_to_string(crate::root().join(p)).unwrap();
        let plist = read("packaging/macos/Info.plist.in");
        assert!(
            plist.contains("<array><string>bezio</string><string>vectorcraft</string><string>drawcraft</string></array>"),
            "native format extensions"
        );
        assert!(plist.contains("<string>com.inexbrand.bezio</string>"), "bundle id");
        let desktop = read("packaging/linux/com.inexbrand.bezio.desktop");
        assert!(desktop.contains("Categories=Graphics;2DGraphics;VectorGraphics;"));
        assert!(desktop.contains("Exec=bezio %F") && desktop.contains("MimeType=application/x-bezio;"));
        assert!(read("packaging/linux/com.inexbrand.bezio.metainfo.xml.in").contains("<category>VectorGraphics</category>"));
        let mime = read("packaging/linux/com.inexbrand.bezio.mime.xml");
        for glob in ["*.bezio", "*.vectorcraft", "*.drawcraft"] {
            assert!(mime.contains(&format!("<glob pattern=\"{glob}\"/>")), "MIME type matches {glob}");
        }
    }

    #[test]
    fn dev_bundle_plist_is_the_release_one() {
        let p = info_plist("1.2.3-rc.1", "abc123");
        assert!(p.contains("<string>1.2.3</string>") && p.contains("<string>1.2.3-rc.1</string>"), "{p}");
        assert!(p.contains("<string>abc123</string>"));
        assert!(!p.contains('@'), "every placeholder filled");
        assert!(p.contains("<key>CFBundleDocumentTypes</key>") && p.contains("<string>pdf</string>"), "Finder opens files with it");
    }
}
