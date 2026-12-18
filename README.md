<p align="center"><img src="crates/app/assets/brand/veylpane.svg" width="112" alt="VeylPane logo"></p>

<h1 align="center">VeylPane</h1>

<p align="center"><b>A fast, GPU-rendered Windows file explorer that never freezes.</b><br>
Built in Rust with GPUI, featuring native Windows DWM translucency, theming, and power-user tools.</p>

<p align="center">
  <a href="https://github.com/praneethilluru/VeylPane/releases"><img src="https://img.shields.io/github/v/release/praneethilluru/VeylPane?label=release&color=2563eb" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20(x64%20%26%20x86)-2563eb" alt="Windows 10 and 11 x64 and x86">
  <img src="https://img.shields.io/badge/Built%20with-Rust%20%2B%20GPUI-3b82f6" alt="Built with Rust and GPUI">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-1d4ed8" alt="AGPL-3.0"></a>
</p>

<div align="center">

### Download (Windows)

| Architecture | Installer (Per-user / All-users) | Portable (Single EXE) |
| --- | --- | --- |
| **x64 (64-bit)** | [VeylPane-x64-setup.exe](https://github.com/praneethilluru/VeylPane/releases/latest) | [VeylPane-x64.exe](https://github.com/praneethilluru/VeylPane/releases/latest) |
| **x86 (32-bit)** | [VeylPane-x86-setup.exe](https://github.com/praneethilluru/VeylPane/releases/latest) | [VeylPane-x86.exe](https://github.com/praneethilluru/VeylPane/releases/latest) |

Verify every download against its matching `.sha256` checksum on [Releases](https://github.com/praneethilluru/VeylPane/releases).

</div>

---

## Highlights

### Non-Blocking Core
- **Never freezes the UI thread:** Directory listing, sorting, thumbnails, search, file operations, and background calculations all run off the UI thread.
- **Instant local drive indexing:** Fast NTFS MFT/USN file-name indexing with live filters for type, size, date, and file contents.
- **Tabs, Workspaces & Dual Pane:** Vertical tab sidebar, pinned tabs, saved workspaces, split dual-pane browsing with synchronized navigation and folder comparison.
- **Views & Quick Look:** Details, List, Icons, Columns, and Photos views with per-folder remembered layouts, preview pane, and Spacebar Quick Look (images, PDF, Office, Markdown, code, archives, audio/video).
- **Resilient Operations & Places:** Pausable file jobs with undo/redo, batch rename, collection shelf, fast-fail network shares, OneDrive status, SFTP/WebDAV, and inline zip/7z/tar/RAR browsing.
- **Safe & Accessible:** Out-of-process third-party shell extensions, full keyboard reach with customizable shortcuts, and screen reader support.

### DWM Transparency & Theme Engine
- **Windows Backdrop Materials:** Choose between `Solid`, `Mica`, `Mica Alt / Tabbed`, `Acrylic`, and `Transparent Glass` in **Settings › Appearance**, with automatic fallback on unsupported Windows 10 builds and an accessibility/battery **Reduce Transparency** toggle.
- **Per-Surface Live Controls:** Adjust window opacity/tint (`0–100%`), independent sidebar/toolbar/pane surface opacity, blur/frost intensity, subtle border highlights, and optional blurred background images.
- **Built-in Presets & JSON Sharing:** Ships with 6 built-in themes (*Obsidian Glass*, *Frost Light*, *Midnight Acrylic*, *Slate Mica*, *Nordic Translucent*, *AMOLED Dark*), a custom accent color picker, and JSON theme import/export.

### Power-User Productivity Tools
- **Command Palette (`Ctrl+Shift+P`):** Fuzzy search commands, Settings entries, themes, saved workspaces, and recent folders.
- **Local Color Tags:** Assign color-coded tags to files and folders (stored asynchronously in `%APPDATA%\VeylPane\tags.json` without touching target files) and filter with `tag:<color>` or `tag:any`.
- **Duplicate File Finder:** Off-thread 3-stage scanner (file size → 4 KB head+tail partial SHA-256 → full streaming SHA-256) across the current folder or local drives, with safe delete-to-Recycle-Bin review.
- **Folder Size Analyzer:** Recursive folder size bars in Details view calculated on low-priority background threads.
- **Git Status & Quick Terminal:** Off-thread Git badge indicators + branch chip in repository folders and one-click/hotkey (`Ctrl+Alt+T`) launch into Windows Terminal, PowerShell, or Command Prompt.

---

## Install & Uninstall
- **Installer (`*-setup.exe`):** Supports per-user installation (no admin prompt required) or all-users installation into `Program Files`, creating Start Menu and Settings › Apps entries.
- **Portable (`*.exe`):** Single standalone executable runnable from any folder.
- **Clean Removal:** Settings › About › **Remove VeylPane from this PC** (or `veylpane --uninstall`) cleanly removes VeylPane data folders (`%APPDATA%\VeylPane`, `%LOCALAPPDATA%\VeylPane`), shortcuts, and optional system integrations.

---

## Building from Source

Prerequisites on Windows 10/11:
- [Rust toolchain](https://rustup.rs/) (`rust-toolchain.toml` pins the workspace version; add `i686-pc-windows-msvc` for 32-bit builds)
- Visual Studio C++ Build Tools (MSVC x64 and x86 libraries)
- [Inno Setup 6.7.4+](https://jrsoftware.org/isinfo.php) (for building `-setup.exe` installers)
- [cargo-nextest](https://nexte.st/) (for running tests)

```powershell
# Run in development
cargo run -p arke-app

# Format, strict Clippy, and full test suite
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo nextest run --workspace --profile ci

# Build optimized x64 + x86 portables, installers, PDBs, and SHA-256 checksums into dist/
cargo xtask build stable
```

---

## Privacy & Zero Telemetry
VeylPane collects zero analytics, zero telemetry, and makes no background network requests unless you explicitly configure a release repository (`release.toml`) and enable update checks, or open a remote SFTP/WebDAV/network path yourself.

---

## Contributing & Community
- Read [CONTRIBUTING.md](CONTRIBUTING.md) for architecture notes, code rules, and build guidelines.
- All participants are expected to follow our [Code of Conduct](CODE_OF_CONDUCT.md).
- Report security issues privately per [SECURITY.md](SECURITY.md).

---

## License & Attribution

Licensed under the **GNU Affero General Public License v3.0** ([AGPL-3.0](LICENSE)).
See [NOTICE](NOTICE) for copyright and attribution notices, [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), and [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) for dependency licenses.

**VeylPane** is developed and maintained by **Praneeth Reddy Illuru** ([@praneethilluru](https://github.com/praneethilluru)), derived from Arke ([NOTICE](NOTICE)).
