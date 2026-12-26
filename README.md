<p align="center">
  <img src="crates/majra-desktop/assets/icons/icon.png" width="112" alt="Majra icon">
</p>

<h1 align="center">Majra · مجرى</h1>

<p align="center">
  Free, open-source download manager for Windows — multi-connection engine, interface binding and resumable transfers, written in Rust.
</p>

<p align="center">
  <a href="https://github.com/bouadjadjatamer2-hub/Majra/actions/workflows/ci.yml"><img src="https://github.com/bouadjadjatamer2-hub/Majra/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/release-v3.0.1-2f6f4e" alt="Release v3.0.1">
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="License MIT">
  <img src="https://img.shields.io/badge/platform-Windows%20x64-0078d4" alt="Platform Windows x64">
</p>

<p align="center">
  <a href="https://bouadjadjatamer2-hub.github.io/Majra/apps/majra/"><strong>Website</strong></a>
</p>

![Majra desktop app](docs/assets/img/majra/majra-301-main.png)

## Download

| | File | Notes |
| --- | --- | --- |
| **Installer (recommended)** | [Majra_3.0.1_x64-setup.exe](https://github.com/bouadjadjatamer2-hub/Majra/releases/download/v3.0.1/Majra_3.0.1_x64-setup.exe) | NSIS setup, adds Start Menu and uninstall entries, fetches WebView2 only if it is missing. |
| **Portable** | [Majra_3.0.1_x64.zip](https://github.com/bouadjadjatamer2-hub/Majra/releases/download/v3.0.1/Majra_3.0.1_x64.zip) | Single `Majra.exe`, no installation. Needs WebView2 Runtime. |
| **Browser extension** | [Majra-Browser-Extension.zip](https://github.com/bouadjadjatamer2-hub/Majra/releases/download/v3.0.1/Majra-Browser-Extension.zip) | Chrome/Edge (MV3) and Firefox build; sends browser downloads to Majra on `127.0.0.1:19288-19290`. |
| **Checksums** | [SHA256SUMS.txt](https://github.com/bouadjadjatamer2-hub/Majra/releases/download/v3.0.1/SHA256SUMS.txt) | SHA-256 for every release file. |

Release binaries are not code-signed, so Windows SmartScreen may ask for confirmation the first time.

## Features

- **Parallel connections** — downloads are split into HTTP range blocks with per-block resume; a download paused at 40% continues from the same bytes after a restart.
- **Interface binding** — bind transfers to a specific Windows network interface (Wi-Fi, Ethernet, USB tethering, mobile data) and test latency per interface.
- **Queue and limits** — parallel download limit from 1 to 64, or unlimited, plus per-download speed caps.
- **Scheduler** — daily start/stop window with pause, exit or shutdown actions; a pending shutdown is cancelled if you resume work.
- **Unpack while downloading** — extracts ZIP, TAR and TAR.GZ in-process as data arrives; RAR is not supported.
- **Browser extension** — Chrome/Edge and Firefox extension forwards links and browser sessions (cookies) to the app.
- **Windows integration** — tray icon, close-to-tray, start with Windows, clipboard link watching, Microsoft Defender scan, single-instance wake, `majra://` links.
- **English and Arabic** with full RTL layout, light/dark themes and a low-memory mode.
- **Updates** — checks the GitHub `latest` release and verifies its minisign signature before installing.

The UI is rendered by Dioxus 0.7 in WebView2. CSS, fonts and icons are embedded in the executable.

## Workspace

| Path | What it is |
| --- | --- |
| `crates/majra-core` | Probing, range planning, multi-connection engine, resumable state, ZIP/TAR/TAR.GZ extraction, browser bridge (`127.0.0.1:19288-19290`). |
| `crates/majra-app` | Settings store, scheduler, keep-awake, Defender scan, updater, Windows integration (start at login, clipboard, power). |
| `crates/majra-desktop` | Dioxus 0.7 desktop UI (`majra.exe`): title bar, toolbar, sidebar, download table, details, dialogs, tray icon, English/Arabic RTL. |
| `extension/` | Browser extension sources and shared bridge types (`extension/src/shared/`). Not built by the Rust workspace. |
| `vendor/wry` | Patched wry 0.53.5 carrying the WebView2 focus fix; drop it once dioxus-desktop uses wry >= 0.55. |
| `home/` | React source for the Asraab home page; `npm run build` writes `docs/assets/home/app.js`. |
| `docs/` | Asraab static site published with GitHub Pages (Majra and DroidCrate pages). |

## Requirements

- Windows 10 or 11 (x64)
- Rust stable (`rust-toolchain.toml`) with the MSVC linker and Windows SDK (`x86_64-pc-windows-msvc`, Visual Studio Build Tools)
- WebView2 Runtime (already present on Windows 11 and current Windows 10)

`.cargo/config.toml` may wire a machine-local MSVC shim into `LIB`, `INCLUDE`, `CC` and `Path`; it is gitignored because those paths are machine-specific. `crates/majra-desktop/build.rs` embeds the icon and version resource with `cvtres.exe` when the Windows SDK's `rc.exe` is not available.

## Build and run

```powershell
cargo run --release -p majra-desktop
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

The release binary is `target\release\majra.exe` (about 8 MB; CSS, fonts, icons, icon resource and version info are embedded).

The NSIS installer is built with Dioxus CLI 0.7.12 (config in `crates/majra-desktop/Dioxus.toml`):

```powershell
dx bundle --platform windows -p majra-desktop --release --package-types nsis
```

Output: `target\dx\majra\bundle\windows\nsis\Majra_<version>_x64-setup.exe`.

App data lives in `%APPDATA%\app.majra.desktop` (`settings.json`, `downloads.json`). A corrupt `settings.json` is kept as `settings.json.bak` before defaults are written.

## Browser extension

`extension/` contains the bridge client for the desktop app (`/ping`, `/add`, `/confirm`). Shared bridge constants and types live in `extension/src/shared/`; the build copies fonts from `crates/majra-desktop/assets/fonts`. Sources are TypeScript bundled with Vite (`extension/build.mjs`); no build output is checked in.

```powershell
cd extension
npm install --no-save vite
node build.mjs
```

Outputs `extension/dist/chrome`, `extension/dist/firefox` and `dist/Majra-Browser-Extension.zip` at the repository root. Load the Chrome build with **Load unpacked** from the extracted zip, or use `extension/dist/firefox` in Firefox.

## Updates and releases

`majra-app/src/updater.rs` reads `latest.json` from the GitHub `latest` release and verifies its minisign signature.

- `.github/workflows/ci.yml` runs `cargo fmt --all --check`, clippy with `-D warnings` and the workspace tests on `windows-latest`.
- `.github/workflows/release.yml` runs on `v*` tags (or manually): builds and tests the app, builds the NSIS installer with `dx`, builds the portable ZIP and the browser extension ZIP, then creates a draft GitHub Release. An existing release for the tag is left untouched.
- Publishing a signed update feed needs the minisign private key, which is not in this repository; until it is available, `latest.json` is a compatibility copy pointing at the signed 2.0.4 asset.

## Limits

- Windows only. The UI renders in WebView2 (Chromium), so memory use is higher than a native renderer; the "4 GB mode" densifies rows and cuts redraws but does not remove WebView2.
- Extracts ZIP, TAR and TAR.GZ in-process; RAR is not supported (the bundled UnRAR binary was dropped with Electron).
- Torrent, FTP and RAR features are out of scope for 3.0.x.
- Release builds are unsigned (no Authenticode certificate).

## Credits

Majra is a fork of [Plexo](https://github.com/anmolkapil/plexo) (© 2026 Anmol Kapil, MIT). See [NOTICE.md](NOTICE.md) and [LICENSE](LICENSE). Not affiliated with Internet Download Manager.
