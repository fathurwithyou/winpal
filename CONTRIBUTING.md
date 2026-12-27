# Contributing to winpal

Contributions, bug reports, and new native Windows Command Palette tools are welcome!

## Design Principles

- **Native Win32 / COM first**: Avoid shelling out to `powershell.exe`. Use the `windows` crate and shared helpers in `crates/winutil`.
- **Silent GUI binaries**: Every tool uses `#![windows_subsystem = "windows"]` so launching from Command Palette never flashes a console window.
- **Minimal release footprint**: Workspace builds use `opt-level = "z"`, `lto = true`, `strip = true`, and `panic = "abort"`.
- **One crate per tool**: Each tool lives under `tools/<name>/` and is registered in the root `Cargo.toml` workspace.

## Local Git Hooks

Enable the repository's pre-commit hook (`cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, and PowerShell syntax checks):

```powershell
.\scripts\setup-hooks.ps1
```

## Adding a New Tool

1. Create `tools/<name>/Cargo.toml`, `tools/<name>/src/main.rs`, and `tools/<name>/README.md`.
2. Add `"tools/<name>"` to `[workspace].members` in `Cargo.toml`.
3. Add `<name>` to `scripts/install.ps1` and `scripts/uninstall.ps1`.
4. Add `<name>` to the **Included Tools** table in `README.md`.
5. Verify before opening a pull request:
   ```powershell
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   .\scripts\install.ps1 -Tool <name>
   ```
