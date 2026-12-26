# NOTICE

Majra is a fork of **Plexo** (https://github.com/anmolkapil/plexo), © 2026 Anmol Kapil,
licensed under the MIT License. The original copyright notice is kept in [LICENSE](LICENSE).

Majra-Rust (3.0.1) is an independent Rust rewrite of Majra 2.0.4. Application logic, transfer
engine, services and desktop UI are Rust; only the browser extension source in `extension/`
remains TypeScript/JavaScript, as it runs inside Chrome/Firefox.

Changes made for Majra-Rust:

- Rebuilt the app as a Cargo workspace: `majra-core` (probing, range planning, multi-connection
  engine, resumable state, ZIP/TAR extraction, browser bridge), `majra-app` (settings, schedule,
  power, Defender scan, updater, Windows integration) and `majra-desktop` (Dioxus 0.7 desktop UI
  rendered in WebView2).
- Kept the visual design, English/Arabic strings, icons and bundled fonts from Majra 2.0.4.
- Kept the browser bridge protocol on `127.0.0.1:19288-19290` so the Majra extension can add
  downloads to the Rust app.
- Removed Electron, Node and the bundled UnRAR binary. Extracted archives are unpacked
  in-process for ZIP, TAR and TAR.GZ; RAR is not supported.
- Bundled fonts in `crates/majra-desktop/assets/fonts`: Manrope (SIL OFL 1.1, Mikhail Sharanda),
  IBM Plex Sans Arabic (SIL OFL 1.1, IBM), Roboto Mono (Apache 2.0, Google) and Space Grotesk
  (SIL OFL 1.1, Florian Karsten).
- `vendor/wry` is a patched copy of wry 0.53.5 (MIT/Apache-2.0) with the upstream fix for the
  WebView2 focus panic (upstream PR #1799); remove it once dioxus-desktop uses wry >= 0.55.

**Not affiliated with, endorsed by, or derived from Internet Download Manager (Tonec).**
IDM is a trademark of its owner; Majra only implements equivalent, independently written
download features.
