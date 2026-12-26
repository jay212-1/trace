# Trace – notes for Claude Code

Signal plans of the Showtime Suite. Rust + egui, built like the other suite apps (Blueprint, Pulse …).

- **Work directly on `main`**, no branches or pull requests. `git pull --rebase` before every push.
- Every change raises the version in the root `Cargo.toml` (then `cargo update -w`) and adds a
  `## x.y.z` section to `CHANGELOG.md` (English).
- UI texts are English. Only glyphs of egui's default fonts in UI strings.
- No `unwrap()` / `expect()` / `panic!` outside tests (Clippy warns).

## Layout

- `crates/tr-core` – no window: `model.rs` (project, devices, ports, cables, sheets), `plug.rs` (kinds of
  connections and what fits), `graph.rs` (paths, failures, single points, loops), `checks.rs`,
  `library.rs` (templates and real models; ports as one line of text), `layout.rs` (boxes and the way of
  the cables), `scene.rs` (the drawing as simple shapes, for window and print alike), `rack.rs` (racks: slots, front view, kept racks), `svg.rs` (pages),
  `list.rs` (cable list, CSV), `project.rs` / `document.rs` (file, backups, autosave, undo).
- `crates/tr-print` – SVG pages to PDF and PNG with the embedded font. `--example icon` makes the icons.
- `crates/trace` – the egui app: `app.rs` (window, files, dialogs), `canvas.rs` (drawing and input),
  `panels.rs` (library, inspector, follow, failure, checks, cable list), `racks.rs` (rack page), `pages.rs` (start, print).
- `ui_kit.rs`, `ui_buttons.rs`, `scripts/*.sh` are copies shared by all suite apps: change them together.

## Release

`./release.sh` builds what this computer can build and publishes it to `jay212-1/trace-releases`
(Mac: the DMG; Linux PC: Linux and Windows); `./release.sh status` only looks. The scripts are the same
in all suite apps, only the settings at the top differ.

## Test

```bash
cargo test --workspace
TRACE_SHOTS=/some/folder cargo test --workspace   # also writes screenshots and prints
```

`TRACE_CONFIG_DIR` redirects the settings; tests never touch the real ones.
