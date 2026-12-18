# Contributing to VeylPane

Thank you for helping improve **VeylPane**! Bug reports, feature ideas, and pull requests are welcome at [praneethilluru/VeylPane](https://github.com/praneethilluru/VeylPane).

By participating in this project, you agree to abide by the [Code of Conduct](CODE_OF_CONDUCT.md).

## Reporting Issues
- Include your **VeylPane** version (**Settings › About**), Windows build number, architecture (`x64` or `x86`), and clear reproduction steps.
- Use **Settings › About › Report a problem** to generate a scrubbed diagnostic summary with recent log lines.

## Development Setup

You need Windows 10 or 11, the Rust toolchain pinned in `rust-toolchain.toml`, MSVC build tools, and [cargo-nextest](https://nexte.st/). For 32-bit (`x86`) targets, also install `rustup target add i686-pc-windows-msvc`.

```powershell
cargo run -p arke-app                                   # Run VeylPane
cargo fmt --all                                         # Format all crates
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo check --workspace --all-targets --target i686-pc-windows-msvc
cargo nextest run --workspace --profile ci              # Run workspace tests
```

## Engineering Guidelines

- **Never block the UI thread:** File I/O, directory enumeration, hashing, folder size walks, thumbnail decoding, process spawns, and network operations must run on background threads.
- **Lints & Safety:** `clippy::pedantic` is enabled workspace-wide. Avoid `std::sync::{Mutex, RwLock}` (use `parking_lot`), avoid `#[allow]` (prefer `#[expect(..., reason = "...")]`), keep `unsafe` blocks single-operation with `// SAFETY:` comments, and use `foo.rs` modules instead of `foo/mod.rs`.
- **UI Tokens & Locales:** All colors, spacing, radii, typography, and shadows live in `crates/ui/src/theme.rs`; reusable controls live in `crates/ui/src/components/`. UI text lives in `crates/app/locales/*.yml` with keys across all shipped languages.
- **Paths & Clean Removal:** App data belongs under `%APPDATA%\VeylPane` and `%LOCALAPPDATA%\VeylPane` via `crates/platform/src/paths.rs`. Any system integration must be cleanly reversible by **Remove VeylPane from this PC** (`crates/app/src/uninstall.rs`).

## Release Packaging

```powershell
cargo xtask build stable         # Builds dist/VeylPane-<version>-{x64,x86}.exe, setups, PDBs, .sha256
cargo xtask build stable --arch x64
cargo xtask build stable --arch x86
```

Installer creation requires Inno Setup 6.7.4+ (`ISCC.exe`) and reads `installer/veylpane.iss`.
