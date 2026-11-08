# Vendored crates

Third-party Rust crates that Bezio builds from source in this repository instead of fetching
them from a git remote. Each folder is a **snapshot**: a fixed copy taken on 2026-11-09, not a
fork that tracks an upstream. The root `Cargo.toml` uses them as `path` dependencies (and, for
the PDF backends, through `[patch.crates-io]`), and lists `vendor` under `[workspace] exclude`,
so they are never workspace members: `cargo test --workspace` and `cargo clippy --workspace`
don't run on them, and our workspace lints (the no-panic rules) don't apply to them. Their own
`[lints]` tables are kept.

`cargo xtask pdf-deps` (`xtask/src/pdf_deps.rs`) checks that `craft-pdf` and the four patched
backends each resolve exactly once, at the pinned version, from the folder here.

| Folder | Crate | Version | Licence | What it is |
| --- | --- | --- | --- | --- |
| `craft-pdf/` | craft-pdf | 0.1.0 | MIT OR Apache-2.0 | PDF reading (through hayro), interpretation and optional writing (through krilla). Bezio enables `interpret` and `write`. |
| `craft-print/` | craft-print | 0.1.0 | MIT OR Apache-2.0 | Hands a finished PDF to the system print spooler: CUPS (`lp`) on macOS/Linux, a PowerShell helper (`src/windows_print.ps1`, embedded with `include_str!`) on Windows. |
| `craft-ui/` | craft-ui | 0.1.0 | MIT OR Apache-2.0 | Reusable egui controls: icon buttons, tab strips, docking model, pane layout, theme helpers. Bezio enables `serde`. |
| `krilla/` | krilla | 0.8.2 | MIT OR Apache-2.0 | PDF writer by Laurenz Stampfl (https://github.com/LaurenzV/krilla), crates.io 0.8.2, upstream commit `3ffdf0588cf98050aad6edba51ca70162e1fb5b5`, with a local unwind-safety patch (below). |
| `hayro-syntax/` | hayro-syntax | 0.7.2 | Apache-2.0 OR MIT | PDF parser from Hayro (https://github.com/LaurenzV/hayro), with local patches. |
| `hayro-interpret/` | hayro-interpret | 0.7.0 | Apache-2.0 OR MIT | PDF content interpreter from Hayro, with local patches. Bundles the standard-14 font programs and a CMYK ICC profile (see Assets). |
| `hayro-jbig2/` | hayro-jbig2 | 0.3.0 | Apache-2.0 OR MIT | JBIG2 decoder from Hayro, with local patches. |
| `windows-link/` | windows-link | 0.2.1 | MIT OR Apache-2.0 | Only for the experimental Windows 7 build; see `windows-link/VECTORCRAFT-PATCH.md`. Not used by normal builds. |

Licence texts sit in each folder (`LICENSE-MIT`, `LICENSE-APACHE`). The copyright notices in
the `craft-*` licence files must be kept: those crates are MIT OR Apache-2.0 code written by
other projects' contributors.

## What changed from the snapshot source

- `craft-pdf`, `craft-print`, `craft-ui`: their manifests inherited `version`, `edition`,
  `license`, `rust-version`, lints and dependency versions from the workspace they came from.
  Those values are written out in each `Cargo.toml` (same versions, features and
  `default-features`), `repository` is dropped and `publish = false` added. Package
  descriptions and first-line doc comments are made neutral; the code is unchanged. Their
  READMEs, `craft-pdf`'s integration tests (which downloaded external font fixtures) and its
  separate read-only-contract test crate are not copied.
- `krilla`: `Surface::drop` and `Page::drop` return early while the thread is panicking, so a
  panic during PDF export doesn't turn into a double panic and abort; cleanup marks the
  serialisation context poisoned and `Document::finish` then returns `KrillaError::Poisoned`.
  The public constants `CRAFT_UNWIND_SAFE_DROP` and `CRAFT_UNWIND_POISONING` let `craft-pdf`
  refuse an unpatched krilla at compile time. Licence texts were added (the crates.io package
  omits them).
- `hayro-syntax`, `hayro-interpret`, `hayro-jbig2`: still the 0.7 backend, patched for
  bounded decoding (per-document decode limits, page content and nested-paint budgets, mesh
  shading budgets, a byte-budgeted image cache), diagnostics for incomplete content, a few
  rendering-compatibility fixes taken from Hayro 0.8.0 (same licence), SASLprep handling of
  AES-256 passwords, and drawing Highlight annotations that lack an appearance stream. Patched
  code is marked `Local patch` in comments. `hayro-syntax` pins `hayro-jbig2 = "=0.3.0"` so the
  registry release can't replace the patched decoder.
- Every folder: `.git`, `target`, `Cargo.lock`, `Cargo.toml.orig`, registry bookkeeping and
  per-file hash ledgers are removed. The four upstream crates get a `rustfmt.toml` (rustfmt
  defaults) so `cargo fmt --all`, which also formats path dependencies, doesn't apply our
  150-column style to them; `hayro-syntax` and `hayro-interpret` were run through rustfmt once
  with those defaults (formatting only).

## Assets inside vendored crates

- `hayro-interpret/assets/Foxit*.pfb`: the PDF standard-14 font programs from PDFium,
  © 2014 PDFium Authors, original code © 2014 Foxit Software Inc., BSD-3-Clause
  (`hayro-interpret/assets/LICENSE_FOXIT`). Embedded with `include_bytes!` (feature
  `embed-fonts`) to draw PDFs that use non-embedded base fonts.
- `hayro-interpret/assets/CGATS001Compat-v2-micro.icc`: CMYK profile from Compact ICC Profiles
  by Clinton Ingram (https://github.com/saucecontrol/Compact-ICC-Profiles), CC0-1.0
  (`hayro-interpret/assets/CGATS_LICENSE.txt`).
- `krilla/icc/*.icc`: four sRGB / grey profiles from the same Compact ICC Profiles project,
  CC0-1.0 (`krilla/icc/LICENSE`).

None of these is Adobe material, and no vendored crate is GPL/AGPL.

## Updating

Replace a folder wholesale with the new snapshot, redo the manifest changes above, keep the
exact version pins in `craft-pdf/Cargo.toml` and the root `[patch.crates-io]` in step, then
run `cargo metadata` (updates `Cargo.lock`) and `cargo xtask pdf-deps`.
