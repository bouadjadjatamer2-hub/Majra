# Majra · مجرى — Rust rewrite (3.0.0)

Majra is a free, open-source download manager for Windows. This repository is the 3.0.0 Rust
rewrite of Majra 2.0.4: the transfer engine, services and desktop UI are written in Rust. Every
download is split across parallel HTTP range connections, streams can be bound to each network
interface Windows exposes (Wi-Fi, Ethernet, USB tethering, mobile data), and interrupted
transfers resume from saved state.

## Download

- [Windows installer (v3.0.0)](https://github.com/bouadjadjatamer2-hub/Majra/releases/download/v3.0.0/Majra_3.0.0_x64-setup.exe)
- [Portable ZIP](https://github.com/bouadjadjatamer2-hub/Majra/releases/download/v3.0.0/Majra_3.0.0_x64.zip)
- [Browser extension](https://github.com/bouadjadjatamer2-hub/Majra/releases/download/v3.0.0/Majra-Browser-Extension.zip)
- Website: <https://bouadjadjatamer2-hub.github.io/Majra/apps/majra/>

## Workspace

| Crate / folder | What it is |
| --- | --- |
| `crates/majra-core` | Probing, range planning, multi-connection engine, resumable state, ZIP/TAR/TAR.GZ extraction, browser bridge (`127.0.0.1:19288-19290`). |
| `crates/majra-app` | Settings store, scheduler, keep-awake, Defender scan, updater, Windows integration (start at login, clipboard, power). |
| `crates/majra-desktop` | Dioxus 0.7 desktop UI (`majra.exe`): title bar, toolbar, sidebar, download table, details, dialogs, tray icon, English/Arabic RTL. |
| `extension/` | Majra 2.0.4 browser extension sources (Chrome MV3 + Firefox) that talk to the app bridge. Not built by the Rust workspace. |
| `src/shared/` | Bridge constants and types shared with the browser extension (`browserBridge.ts`, `types.ts`). |
| `vendor/wry` | Patched wry 0.53.5 carrying the WebView2 focus fix; drop it once dioxus-desktop uses wry >= 0.55. |
| `home/` | React source for the Asraab home page; `npm run build` writes `docs/assets/home/app.js`. |
| `docs/` | Asraab static site published with GitHub Pages (Majra and DroidCrate pages). |

## Requirements

- Windows 10 or 11 (x64)
- Rust stable (`rust-toolchain.toml`) with the MSVC linker and Windows SDK
  (`x86_64-pc-windows-msvc`; Visual Studio Build Tools)
- WebView2 Runtime (already present on Windows 11 and current Windows 10)

On this workbench `.cargo/config.toml` wires a machine-local MSVC shim into `LIB`, `INCLUDE`,
`CC` and `Path`; it is gitignored because those paths do not exist on other machines.

## Build and run

```powershell
cargo run --release -p majra-desktop
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

The release binary is `target\release\majra.exe` (about 8 MB; CSS, fonts and icons are embedded).
`dx bundle --platform windows -p majra-desktop --release --package-types nsis` (Dioxus CLI 0.7,
config in `crates/majra-desktop/Dioxus.toml`) wraps it in an NSIS installer with the WebView2
bootstrapper (`target\dx\majra\bundle\windows\nsis\Majra_3.0.0_x64-setup.exe`).

App data lives in `%APPDATA%\app.majra.desktop` (`settings.json`, `downloads.json`).

## Browser extension

`extension/` carries the Majra 2.0.4 browser extension for the bridge protocol (`/ping`, `/add`,
`/confirm`); its shared bridge constants resolve to `src/shared/` and its build copies fonts from
`crates/majra-desktop/assets/fonts` (the only path adapted for this workspace). It is TypeScript
bundled with Vite (`extension/build.mjs`); no build output is checked in:

```powershell
cd extension
npm install --no-save vite
node build.mjs
```

Outputs `extension/dist/chrome`, `extension/dist/firefox` and `dist/Majra-Browser-Extension.zip`.

## Updates and releases

`majra-app/src/updater.rs` reads `latest.json` from the GitHub `latest` release and verifies its
minisign signature. `.github/workflows/ci.yml` runs fmt, clippy and tests on `windows-latest`.
`release.yml` builds on `v*` tags (or manually) and attaches an unsigned `Majra.exe` plus zip to
a draft release; an existing release for the tag is left untouched. Publishing a signed update
feed needs the minisign private key, an installer and `latest.json`; none of those are in this
repository.

## Limits

- Windows only. The UI renders in WebView2 (Chromium), so memory use is higher than a native
  renderer; the "4 GB mode" densifies rows and cuts redraws but does not remove WebView2.
- Extracts ZIP, TAR and TAR.GZ in-process; RAR is not supported (the bundled UnRAR binary was
  dropped with Electron).
- Torrent, FTP and RAR features are out of scope for 3.0.0.
- Release builds are unsigned (no Authenticode certificate).

## Credits

Majra is a fork of Plexo (© 2026 Anmol Kapil, MIT). See [NOTICE.md](NOTICE.md) and
[LICENSE](LICENSE). Not affiliated with Internet Download Manager.
