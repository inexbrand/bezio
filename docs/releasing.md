# Releasing Bezio

> **Last updated:** 2026-12-26 · **Change:** major (green CI on `main` releases the web version only; installers come from `release`, tags or a manual run)

`.github/workflows/release.yml` is self-contained: it checks out only this repository (no shared
actions, no font or library checkouts from other repositories) and builds everything in the cloud,
so nobody needs a local Rust build to get installers.

User-facing names say **Bezio**. Files, binaries and ids are lowercase
(`bezio-<version>-<platform>-<arch>.<ext>`, `com.inexbrand.bezio`).

## When it runs

| Trigger | What happens |
|---|---|
| CI passes for a push to `main` | Builds the **web version only** from the commit CI tested, keeps it as the artifact `bezio-web-<version>-<commit>` for 90 days and, once a target is set up, publishes it (see [Web releases](#web-releases)). |
| Push to `release` | Builds every platform below and replaces the assets of the rolling pre-release **`latest-build`**, so its download links stay the same. |
| Push of a `v*` tag (`v0.4.0`, `v0.4.0-rc.1`) | Builds the same set and creates or updates a **draft** release for that tag. Nobody sees a draft until a maintainer publishes it; a pre-release suffix marks it as a pre-release. |
| *Actions › Release › Run workflow* | The web version. Tick *desktop* to build every platform and replace `latest-build`. From `main`, without a version override, it also publishes the site if CI passed for that commit. |

## Web releases

Nothing is deployed until a target is set up. The one the workflow knows is GitHub Pages:

1. *Settings › Pages › Source*: **GitHub Actions**. Optionally set a custom domain there.
2. *Settings › Secrets and variables › Actions › Variables*: `BEZIO_PAGES` = `true`.
3. *Actions › Release › Run workflow* on `main` publishes the current commit; later pushes go out by
   themselves once CI passes.

Set `BEZIO_PAGES` to anything else to stop deploying; the live site stays as it is.

- **Green CI is required.** The `gate` job looks up the commit's newest finished `ci.yml` run on
  `main`. Without a successful one the site is not deployed. A push made with a workflow's own
  `GITHUB_TOKEN` starts no CI, so it releases nothing until CI is run on `main` by hand.
- **A failure keeps the old version.** A failed build never reaches the `pages` job, and Pages
  switches sites only when the upload is complete. The job then waits until the site's
  `version.json` shows the new commit. If only that check fails, look at the site: the new version
  may be live.
- **Never backwards.** A commit older than the live one is skipped, since CI runs can finish out of
  order. To go back, revert on `main`.
- Nothing here opens the app in a browser, so a build that compiles but fails to start would go live.
- **Another host:** the artifact is a plain static site for any host
  ([`packaging/web/README.md`](../packaging/web/README.md)). Version 0.12.0's `.wasm` is 67 MB
  (23 MB with gzip), over Cloudflare Pages' 25 MiB limit for one file.

## Cutting a release

1. **Bump the version** on `main`. It lives in exactly one place, `[workspace.package] version`
   in the root `Cargo.toml`; every crate inherits it and the packaging scripts read it from there:

   ```sh
   cargo xtask version                 # prints the current version, e.g. 0.3.1
   cargo xtask version set 0.4.0       # or 0.4.0-rc.1; updates Cargo.toml and Cargo.lock
   ```

   Commit the change (`Cargo.toml` + `Cargo.lock`) as a `Release: Bezio v0.4.0` commit whose
   message says what changed for users. Once CI passes, the push releases the web version.
2. **Tag it** (`git tag v0.4.0 && git push origin v0.4.0`). The workflow builds the draft release.
3. **Check the draft.** Download an installer or two and read the job summaries.
4. **Publish** the draft in the GitHub UI.

Flatpak permission repairs need one update through the existing host-side installation method.
After that update, Help > Check for Updates can inspect and update standalone bundles.
Repository-managed installations continue to use their package manager; launcher-pinned
versions keep their selected version. Both Flatpak manifests must grant network access,
the host Flatpak interface, and read-only access to the shared version choices.

## What gets built

| Platform | Artifacts |
|---|---|
| Windows x64 | `bezio-<v>-windows-x64.msi` (installer), `bezio-<v>-windows-x64-portable.zip` |
| macOS 11+ (universal: Apple silicon and Intel) | `bezio-<v>-macos-universal.dmg` |
| Linux x86_64 | `bezio-<v>-linux-x86_64.*` (the formats `packaging/linux/package.sh` builds in that job) |
| Web | `bezio-<v>-web.zip`, a static site (see [`packaging/web/README.md`](../packaging/web/README.md)) |

`bezio --version` and `bezio-cli --version` print the version from `Cargo.toml`.

**Not signed yet.** Without signing secrets the Windows builds are unsigned (SmartScreen asks *More
info › Run anyway*) and the macOS app is signed ad hoc and not notarized (right-click › *Open* the
first time). The packaging scripts below sign when the secrets in [Secrets](#secrets) are present.

**Fonts.** The workflow builds without `CRAFT_FONTS_DIR`, so its packages embed only the bundled
Latin fonts and use the installed system fonts for Japanese, Chinese and Arabic text. A build made
with a fonts folder (see [`docs/development.md`](development.md#fonts-optional-build-input)) carries
each embedded font's licence as `OFL-<family>.txt` (`copy_font_licences` in `packaging/env.sh`).

**Other packaging.** The scripts for Windows x86 and ARM64, Linux aarch64 and RISC-V, Flatpak and
FreeBSD stay in `packaging/` and are described below; the release workflow doesn't run them.

### macOS

`packaging/macos/package.sh` builds `aarch64-apple-darwin` and `x86_64-apple-darwin` with
`MACOSX_DEPLOYMENT_TARGET=11.0`, joins them with `lipo` and assembles `Bezio.app`:

- `Info.plist` is generated from `Info.plist.in` (bundle id `com.inexbrand.bezio`,
  `LSMinimumSystemVersion` 11.0, the version and the build commit). The icon is
  an `.icns` that `packaging/macos/icns.sh` renders from `assets/brand/bezio-mark.svg`. `cargo xtask bundle` fills in the same template for its
  development app.
- **Document types:** `Info.plist.in` declares every format File › Open reads, so Finder opens
  them with Bezio (double-click, Open With, a drop on the Dock icon). Bezio owns its own
  formats and is an alternate for the others. A test keeps the list in step with the engine's
  `OPEN_EXTS`. AppKit hands the files to the app as open-document events, which
  `apps/vectorcraft/src/open_documents.rs` opens like files named on the command line.
- **Signing** goes inside-out with the hardened runtime and a secure timestamp: the executable
  first, then the bundle, with no `--deep` on the final signature. The entitlements
  (`entitlements.plist`) are deliberately empty.
- **Notarization:** the app is zipped and sent with `xcrun notarytool submit --wait`, then the
  ticket is stapled and checked with `stapler validate` and `spctl`. The app goes on a DMG
  (`hdiutil create -srcfolder`, retried when a CI runner's device is busy, with an `Applications` link
  to drag onto), which is signed, notarized and stapled too; the app mounted from it must pass
  `codesign --verify --strict --deep` (#1085). Its Finder window (background, icon size and positions) comes from
  [`packaging/macos/dmg/`](../packaging/macos/dmg/README.md), and its volume is named `Bezio`
  without the version, which the window's background needs; the DMG file name keeps the version.
- **CLI:** the universal `bezio-cli` is signed the same way, zipped, and the zip is
  notarized. A bare executable can't hold a stapled ticket, so Gatekeeper looks the CLI's ticket up
  online the first time a downloaded copy runs.

Locally, without certificates, the script signs ad hoc (`codesign -s -`) and skips notarization,
which is enough to check the bundle and the DMG on your own Mac:

```sh
packaging/macos/package.sh --arch universal   # needs both rustup targets
packaging/macos/package.sh --arch aarch64     # quicker, host only
```

### Windows

`packaging/windows/package.ps1 -Arch x64|x86|arm64` builds with `-C target-feature=+crt-static`,
so neither the MSI nor the portable zip needs the Visual C++ redistributable. The flag is scoped
to the target triple, so host build scripts aren't affected.

- Before packaging, the script checks each binary's PE machine type against `-Arch` (an x64 build
  can never ship labelled arm64), that `bezio.exe` is a GUI program (no console window) and
  that `bezio-cli.exe` is a console program.
- **Portable zip:** it ships `packaging/windows/portable.txt` beside `bezio.exe`. That
  marker (or a `Bezio.portable` file) switches on portable mode: `ui.json`
  and the folders next to it (Swatches, Graphic Styles, Fonts, Data Recovery, logs…) go to
  `BezioData\` next to the exe instead of `%APPDATA%\Bezio`. The first time
  `BezioData` is created, the settings already in `%APPDATA%\Bezio` are copied into it
  (the originals stay), so someone updating a portable zip from before the marker keeps their
  settings. If that folder isn't writable the app logs a warning and uses `%APPDATA%`. Deleting
  `portable.txt` returns settings to the user profile (the `BezioData` folder is left as it
  is). The MSI has no marker. `VECTORCRAFT_CONFIG_DIR` still wins, `VECTORCRAFT_NO_PREFS` never
  looks for the marker, and a portable copy skips the one-time read of the old Bezio and DrawCraft settings.
  The logic is in `apps/vectorcraft/src/profile.rs`. On the other platforms the marker goes where
  the user sees the app, never inside it: on macOS next to `Bezio.app` (nothing is written
  inside the signed bundle), for an AppImage next to the `.AppImage` file (`$APPIMAGE`; the mounted
  executable's own folder is read-only). Flatpak isn't supported: `/app` is read-only and the
  sandbox has no folder "beside the app", so a Flatpak install always uses its own config folder.
- `bezio.wxs` (WiX) is a dual-scope package (per-user by default into
  `%LOCALAPPDATA%\Programs\inexbrand\Bezio`, per-machine into `Program Files\inexbrand\Bezio` (`Program Files (x86)` for the 32-bit build),
  see `packaging/windows/INSTALLATION.md`) with a Start Menu shortcut
  and an App Paths entry (Win+R `bezio`). Same-version upgrades are allowed, so release
  candidates replace each other.
- Double-clicking the MSI opens a setup wizard (WixUI_InstallDir without the licence page; the scope page appears only for a new full-UI install, not for
  maintenance, uninstall or reduced and silent runs):
  a scope page ("Only for me" or "Everyone on this computer"), Welcome, install folder (remembered for
  upgrades in `HKLM` or `HKCU\Software\Bezio\InstallDir` according to scope),
  Shortcuts (a ticked "Create a desktop shortcut" box), Ready, a progress page, and a Finish page
  that says where to find the app, with a ticked "Launch Bezio" box. The pages name the full
  version (`bezio.en-us.wxl`). `package.ps1` draws the wizard's banner and side bitmaps from
  the app icon, so no WiX stock art ships. `msiexec /qn` still installs silently, with the desktop
  shortcut unless `INSTALLDESKTOPSHORTCUT=""` is passed. Building needs the WiX UI and Util
  extensions: `wix extension add -g WixToolset.UI.wixext/5.0.2 WixToolset.Util.wixext/5.0.2`.
- The ARM64 build is cross-compiled on the x64 runner. `.github/workflows/windows-arm64.yml`
  installs that MSI on a Windows 11 ARM64 runner, checks that both installed programs are ARM64,
  runs `bezio-cli --version` natively and uninstalls.
- **Signing:** `packaging/windows/sign.ps1` signs both `.exe` files and then the `.msi` with
  `signtool` (SHA-256, RFC 3161 timestamp), using whichever material is present:
  1. a `.pfx` certificate (`WINDOWS_CERTIFICATE`, base64, and `WINDOWS_CERTIFICATE_PASSWORD`), or
  2. Azure Trusted Signing (`AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`,
     `AZURE_SIGNING_ENDPOINT`, `AZURE_SIGNING_ACCOUNT`, `AZURE_CERT_PROFILE`).

  With neither, it warns and leaves the files unsigned, so test builds still produce installers.
  It is the one place to adapt when the signing setup changes; `WINDOWS_TIMESTAMP_URL` and
  `SIGNTOOL` override the timestamp server and the `signtool.exe` path.

### Linux

`packaging/linux/package.sh` builds the release binaries and packages them as an AppImage, a
`.deb` and an `.rpm` (with [nfpm](https://nfpm.goreleaser.com), from `nfpm.yaml`) and a plain
`.tar.gz` tree (`bin/`, `share/`). The packages install both programs, the desktop entry, the
AppStream metainfo, the MIME type for Bezio documents, the icons and the licence files.

**Document types.** The desktop entry's `MimeType` lists every format File › Open reads but PSD,
PSB, `.ps` PostScript, Targa, PCX, Pixar, JPEG 2000, HEIC/HEIF and HP-GL, so file managers list Bezio under Open With for them.
`com.inexbrand.bezio.mime.xml` declares the types that shared-mime-info lacks: Bezio
documents and templates, `.ait` templates and Affinity files (`application/x-affinity`). An `.af`
file gets the Affinity type by its content, and `.afdesign` and `.afpub` files by their extension.
A test keeps both files in step with the engine's `OPEN_EXTS`.

The jobs run on `ubuntu-22.04`, the oldest GitHub-hosted image, so the binaries only need
glibc 2.35 or newer: Ubuntu 22.04+, Debian 12+, Fedora 36+ and RHEL 10. Moving the job to a newer
image raises that floor, so do it deliberately. After packaging, the job prints the `.deb`'s
metadata and contents, runs `ldd` on the binary and runs each AppImage with `--version`.

**RPM dependencies.** The x86_64 and aarch64 RPMs require 64-bit shared-library
capabilities rather than distribution-specific package names: `libc`, libm's `GLIBC_2.35`,
`libgcc_s`, `libxkbcommon`, and either Vulkan or EGL. Windowing and GPU
libraries are loaded at runtime, so `ldd` alone does not list every requirement.
The glibc capability enforces the same floor as the `.deb`; a distribution with
an older glibc is not supported by these binaries. It names libm, whose `hypot` and `hypotf`
are the binaries' GLIBC_2.35 symbols: RHEL 9's glibc 2.34 provides `libc.so.6(GLIBC_2.35)`
through backports, so a libc capability let it install binaries that can't start. Weak
recommendations still use package names and do not block installation.

Before publishing a Linux release:

- [ ] Check `rpm -qp --requires` on both architectures for the runtime capabilities
  above, including the Vulkan/EGL alternative and glibc floor.
- [ ] Install and start the package on the target RPM distributions. Synthetic
  provider tests verify metadata resolution, not a real desktop installation.

**RISC-V.** The `linux-riscv64` job cross-compiles `riscv64gc-unknown-linux-gnu` on `ubuntu-24.04`
against riscv64 libraries from ports.ubuntu.com (so the floor there is glibc 2.39) and runs
`package.sh --formats tar` with `CROSS_ARCH`, `CROSS_TARGET`, `CROSS_COMPILE` and
`EMULATOR=qemu-riscv64` set: a `.tar.gz` only, with `bezio-cli --version` run under QEMU.

**AppImage updates.** Each AppImage embeds the update information
`gh-releases-zsync|inexbrand|bezio|latest|bezio-*-linux-<arch>.AppImage.zsync`
(appimagetool `-u`), and `package.sh` writes the matching `.zsync` beside it when `zsyncmake` (the
`zsync` package) is installed. [AppImageUpdate](https://github.com/AppImageCommunity/AppImageUpdate)
and AppImageLauncher then download only the changed blocks from the newest published,
non-pre-release release (the repository is private, so this works only for people with access). The job checks both are there.

**Flatpak.** The `flatpak` jobs (x86_64 on `ubuntu-24.04`, aarch64 on `ubuntu-24.04-arm`) take the
Linux job's tarball and repackage it with `packaging/linux/flatpak-bundle.sh` and
`packaging/linux/flatpak/com.inexbrand.bezio.bundle.yml` into a single-file bundle
(`flatpak install --user bezio-<v>-linux-<arch>.flatpak`), then install it and run
`bezio-cli --version` in the sandbox. No Rust build happens there, so the bundle carries the
same binaries as the AppImage. `packaging/linux/flatpak/com.inexbrand.bezio.yml` is the
from-source manifest for a Flathub submission (its header says how to build it); packaging-lint
keeps the runtime and sandbox permissions of the two manifests identical.

### FreeBSD

The shared release workflow builds in a FreeBSD 15.1 VM on `ubuntu-latest`.
Prebuilt archives target FreeBSD 15.1 or newer, not FreeBSD 14.x. `packaging/freebsd/package.sh` writes a
`/usr/local`-style tree; users install it with
`tar -xzf bezio-*-freebsd-x86_64.tar.gz --strip-components 1 -C /usr/local`.

### Web

The web job builds `apps/vectorcraft-web` with trunk and zips the static site
(`packaging/web/package.sh`). [`packaging/web/README.md`](../packaging/web/README.md) covers
hosting: any path works, `.wasm` must be served as `application/wasm`, and the sample header
files for common hosts.

## Secrets

The packaging scripts read these when they are set (as repository or environment secrets passed to
the signing steps). Every secret is optional: a missing one produces unsigned artifacts and a
warning, never a failed build.

The supervised nightly signer does not sign from `release`: it runs on `refs/heads/nightly-signer`,
which only ever fast-forwards to reviewed main commits, and the `release` environment must admit
`nightly-signer` alongside `release` before the first dispatch. Everything that can reach it is the
trust closure: all of `.github/` and `packaging/`, including `packaging/env.sh`, which
`packaging/macos/import-cert.sh` sources with the Apple keys. Stable releases still come only from
`refs/heads/release`.

| Secret | Used for |
|---|---|
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `KEYCHAIN_PASSWORD` | the Developer ID certificate (base64 `.p12`), imported into a temporary keychain by `packaging/macos/import-cert.sh` |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | notarization (`APPLE_PASSWORD` is an app-specific password) |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | Windows signing with a `.pfx` |
| `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`, `AZURE_SIGNING_ENDPOINT`, `AZURE_SIGNING_ACCOUNT`, `AZURE_CERT_PROFILE` | Windows signing with Azure Trusted Signing |

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-26 | major | Web releases: green CI on `main` builds and, once `BEZIO_PAGES` is set, publishes the web version only; the installers and `latest-build` come from `release`, tags or a manual run with *desktop* |
| 2026-11-09 | major | Bezio: self-contained `release.yml` (pushes to `main`/`release` refresh the `latest-build` pre-release, `v*` tags make draft releases, optional GitHub Pages via `BEZIO_PAGES`); no font or shared-action pins; Bezio file names |
| 2026-10-14 | minor | RPM glibc floor names libm's `GLIBC_2.35`: RHEL 9's glibc 2.34 provides libc's through backports |
| 2026-10-12 | minor | RPM dependencies use 64-bit runtime capabilities and enforce glibc 2.35 (#1275); real distro install/start-up checks remain pending |
| 2026-10-12 | minor | Portable mode (#1366): the Windows portable zip ships `portable.txt`; where the marker goes on macOS and Linux, and what Flatpak can't do |
