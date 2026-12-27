# AGENTS.md

Engineering rules for **winpal** — native Rust Win32/COM utilities for Microsoft PowerToys Command Palette (`Win + Alt + Space`).

## Core Principles

- **100% Native Rust + Win32/COM**: Never shell out to `powershell.exe` or legacy CLI wrappers (`powercfg`, `shutdown`, `ipconfig`, `taskkill`, `PowerToys.Awake`) when a native Win32/COM API exists.
- **Declarative, Idiomatic Rust**: Model CLI commands with typed `FromStr` enums (`Action`, `Mode`, etc.), propagate errors with `winutil::Result` / `WinError`, wrap all OS resources (handles, COM, GDI, Registry, Clipboard) in RAII `Drop` guards, and enter via `winutil::run_app`.
- **Zero Comments in Rust Code**: Keep `.rs` files completely comment-free; rely on clear types, small functions, and self-documenting names.
- **Silent, Tiny Binaries**: Every tool binary must declare `#![windows_subsystem = "windows"]` and inherit the workspace release profile (`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`).
- **Reuse `crates/winutil`**: Put shared Win32 helpers (dialogs, `InputBox`, clipboard, registry, Toolhelp32, parsers) in `crates/winutil` rather than duplicating across tools.
- **English Only**: Keep all UI strings, error messages, docs, and commit messages in concise, professional English.

## Adding a Tool

1. Create `tools/<name>/Cargo.toml` (inheriting workspace fields), `tools/<name>/src/main.rs`, and `tools/<name>/README.md`.
2. Register `"tools/<name>"` in root `Cargo.toml`.
3. Add shortcuts in `scripts/install.ps1`, cleanup in `scripts/uninstall.ps1`, and a row in `README.md`.

## Verification Before Every Commit

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
.\scripts\install.ps1 -Tool <name>
```

Git hooks in `.githooks/pre-commit` enforce formatting, Clippy, tests, and PowerShell syntax checks (enable with `.\scripts\setup-hooks.ps1`).
