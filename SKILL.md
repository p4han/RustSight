---
name: rustsight
description: Install, configure, and use the RustSight MCP server so AI coding agents can see (PNG screenshots & GIF bursts) and control any native Windows GUI application (Win32, WPF, WinUI, Tauri, egui, iced, Dioxus, Slint).
---

# RustSight — Native Windows GUI Vision & Control

Windows only. Follow these steps literally when asked to install RustSight or when visually inspecting/controlling a Windows desktop app.

## Install & Verify

### 1. Check Rust toolchain (`cargo` + `rustc` 1.88+)
Run:
```powershell
cargo --version
rustc --version
```
If `cargo` or `rustc` is missing, or `rustc` is older than `1.88.0`:
- **Ask the user for confirmation first** before installing or modifying their toolchain.
- Once confirmed, install Rust via rustup on Windows:
  ```powershell
  winget install --id Rustlang.Rustup -e
  ```
  (Or download `rustup-init.exe` from `https://rustup.rs`.) If `rustc` is installed but `< 1.88`, run `rustup update stable`.
- Ensure `%USERPROFILE%\.cargo\bin` is in `PATH` (or start a new shell) before continuing.

### 2. Install `rustsight`
Run:
```powershell
cargo install --git https://github.com/p4han/RustSight rustsight
```
Install this skill file into your client's skills folder if needed:
- **Claude Code**: `~/.claude/skills/rustsight/SKILL.md`
- **Cursor**: `~/.cursor/skills/rustsight/SKILL.md`
- **Antigravity**: `~/.gemini/config/skills/rustsight/SKILL.md`

### 3. Register the MCP server
Check whether `rustsight` is on `PATH` (`where.exe rustsight`). If not, use the resolved full path `C:\Users\<USER>\.cargo\bin\rustsight.exe` as the command.

- **Claude Code**:
  ```powershell
  claude mcp add rustsight -- rustsight
  ```
  Fallback if not on `PATH`:
  ```powershell
  claude mcp add rustsight -- "$env:USERPROFILE\.cargo\bin\rustsight.exe"
  ```

- **Cursor** (`.cursor/mcp.json` or `~/.cursor/mcp.json`):
  ```json
  {
    "mcpServers": {
      "rustsight": {
        "command": "rustsight",
        "args": []
      }
    }
  }
  ```
  Fallback: replace `"rustsight"` with `"C:\\Users\\<USER>\\.cargo\\bin\\rustsight.exe"`.

- **Antigravity** (`~/.gemini/antigravity/mcp_config.json`):
  ```json
  {
    "mcpServers": {
      "rustsight": {
        "command": "rustsight",
        "args": []
      }
    }
  }
  ```
  Fallback: replace `"rustsight"` with `"C:\\Users\\<USER>\\.cargo\\bin\\rustsight.exe"`.

*(Optional: by default RustSight only accesses windows it launched. To attach to existing windows, add `"--allow-process", "notepad.exe"` or `"--allow-attach"` to `"args"`.)*

### 4. Run `rustsight doctor`
Run:
```powershell
rustsight doctor
```
(Or `& "$env:USERPROFILE\.cargo\bin\rustsight.exe" doctor` if not on `PATH`.)
Report every `[PASS]` / `[FAIL]` line to the user. If any check fails, apply its `Fix:` hint and re-run `rustsight doctor` until all checks pass.

### 5. Reload MCP & Smoke Test
1. Tell the user to **restart or reload MCP servers** in their client so the new `rustsight` server is loaded.
2. After reload, run a smoke test by calling `list_windows()` (if `--allow-attach` / `--allow-process` is enabled) or `launch("examples/demo_egui")` (from a local clone of this repo) and verify you receive a `window_id` and PNG screenshot.

## Troubleshooting

- **MSVC build tools missing (`linker 'link.exe' not found`)**:
  Install Visual Studio 2022 Build Tools with the C++ workload (ask user first if unattended):
  ```powershell
  winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
  ```
  Then re-run `cargo install --git https://github.com/p4han/RustSight rustsight`.
- **`rustsight` not found on `PATH`**:
  Add `%USERPROFILE%\.cargo\bin` to the user `PATH` and open a new terminal, or use the full path `C:\Users\<USER>\.cargo\bin\rustsight.exe` in your MCP config.
- **MCP tools do not appear after registration**:
  The client has not reloaded its MCP config yet. Ask the user to reload MCP servers (or restart Claude Code / Cursor / Antigravity), then retry `list_windows()` or `launch`.

## Usage Loop

1. **Launch / Attach**: `launch(path_or_cargo_dir, width?, height?, ...)` builds (if Cargo project) and opens the app, or `list_windows()` finds an allowed running window.
2. **Inspect & Act**: `get_ui_tree()` / `find_element()` / `click_element()` for native UI Automation controls, or `click(x, y)`, `hover(x, y)`, `type_text(text)`, `press_key(key, modifiers?)`, `scroll(x, y, dx?, dy?)`, `drag(from_x, from_y, to_x, to_y)`, `capture_frames()`, `wait_idle()`, `get_logs()`. Every action returns a fresh PNG screenshot.
3. **Iterate**: edit code, call `rebuild()` to kill, recompile, and relaunch, and call `close()` when done.
