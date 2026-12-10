<div align="center">

# EdgeNote

**A sticky note app that stays a normal window — until you drag it to the screen edge.**

Drag it to the left or right edge and release: it docks there, slides out when your
cursor approaches, and tucks away to a 6px sliver when you leave.<br>
Drag it back out and it is an ordinary floating window again.

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows-10%2F11-0078D4.svg)](#platform-support)
[![Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB.svg)](https://tauri.app)
[![Vue](https://img.shields.io/badge/frontend-Vue%203-42B883.svg)](https://vuejs.org)

[简体中文](README.zh-CN.md) · English

</div>

<!-- TODO: record a 5-8s screen capture of the slide-out / slide-back animation and drop it here.
     A GIF of the edge animation is worth more than any feature list. -->

---

## Why another sticky note app?

Because every existing one makes you *manage a window*. Writing a note should cost
you zero window operations.

Most note apps either park themselves permanently on the edge (and then you can't
place them anywhere else), or they don't do it at all. EdgeNote makes docking
something **you** decide, by the most natural gesture there is: drag it where you
want it. Drag it to the edge and it docks. Drag it away and it doesn't.

And because most "small" note apps ship a 90 MB Chromium runtime to render a text box.
EdgeNote is built on **Tauri 2** — it reuses the WebView2 engine that's already on your
machine, so the whole app is a few megabytes.

## Features

| | |
|---|---|
| **A normal window by default** | Opens as an ordinary floating window at the position you left it. Nothing slides, nothing hides, nothing moves on its own. |
| **Dock by dragging** | Drag it to within 14 px of the left or right screen edge and release — it snaps there and starts behaving like an edge panel. |
| **Undock by dragging** | Drag it away from the edge and it turns back into a plain window, exactly where you dropped it. |
| **Auto-hide (docked only)** | Once docked: slides out when the cursor approaches, tucks away ~480 ms after you leave, leaving a 6px sliver. |
| **Multiple notes** | Unlimited notes, 11 built-in colors plus a custom picker (pick any color, or sample one off the screen), instant search, list panel. |
| **Delete safely** | In-app confirmation showing a preview of the note, plus a 6-second undo. No stock OS dialog. |
| **Autosave** | Debounced write, `Ctrl+Enter` to flush immediately. Atomic file replacement — no half-written JSON, ever. |
| **Remembers where it was** | Position is restored on launch. If the monitor it was on is gone, it comes back to the primary one instead of vanishing off-screen. |
| **Tray & autostart** | Lives in the tray. Launch a second time to summon the hidden window. Optional run-at-login. |
| **Themes** | Dark and light, both hand-tuned. |
| **Local only** | Plain JSON on your disk. No account, no sync, no telemetry, no network calls. |

## Size

The whole point of using Tauri instead of Electron:

| | EdgeNote | Typical Electron note app |
|---|---|---|
| Runtime bundled | **None** (uses system WebView2) | Chromium ~90 MB |
| Frontend assets | ~36 KB gzipped | — |
| Built executable | **3.31 MB** | — |
| Installer (LZMA-compressed) | **1.22 MB** | — |
| Idle memory | low | 150–300 MB |

Measured with `pnpm tauri build` on Windows x64 (Tauri 2.12, release profile).

## Install

Grab the latest installer from [Releases](../../releases). It installs per-user,
so no administrator prompt.

Portable mode: drop an empty file named `portable.txt` next to the executable and
all data moves to a `data/` folder beside it.

## Build from source

Prerequisites:

- **Node.js 18+** and **pnpm**
- **Rust** (stable) via [rustup](https://rustup.rs)
- On Windows: **Visual Studio C++ Build Tools** (the "Desktop development with C++"
  workload) — Tauri requires the MSVC linker
- Windows 10/11 ships WebView2 already; older systems may need the
  [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)

```bash
git clone https://github.com/nullhe/EdgeNote.git
cd EdgeNote
pnpm install
pnpm tauri dev      # development
pnpm tauri build    # production installer -> src-tauri/target/release/bundle/
```

Regenerating the app icon (the source image is drawn by a dependency-free Python script):

```bash
python tools/make_app_icon.py    # writes app-icon.png
pnpm tauri icon app-icon.png     # expands to every platform's icon set
```

## Architecture

The interesting part is not the UI — it's how the edge behaviour is implemented.

```
src/                        Vue 3 + TypeScript frontend
  App.vue                   shell: layout, drag, autosave, menu
  api.ts                    the only place that talks to Rust
  components/               NoteList, AppMenu, Icon
src-tauri/src/              Rust backend
  edge.rs                   dock state machine + easing loop
  platform/                 window-system abstraction
    mod.rs                    the WindowBackend trait
    windows_impl.rs           Win32 implementation
    fallback.rs               other platforms
  storage.rs                atomic JSON persistence
  commands.rs               the frontend-facing API surface
  tray.rs                   system tray
```

### Why the edge loop lives in Rust, not JavaScript

Two reasons:

1. **Latency.** Sliding the window happens at ~60 fps. Driving that from JavaScript
   means a round trip through the IPC bridge on every frame. The Rust side calls
   `SetWindowPos` directly instead.

2. **Frame budget.** `edge.rs` runs a dedicated thread that probes the cursor every
   6th frame (~96 ms) and eases on every frame. Cursor reads are cheap but pointless
   at 60 Hz; decoupling the two keeps idle CPU usage near zero.

When the window is *not* docked the loop exits on its first check and never touches
the window. "It behaves like a normal window" is a hard guarantee in the code, not a
conclusion assembled from scattered `if`s.

### How do you know when a drag has ended?

This is the part that looks obvious and isn't.

The natural assumption is that `start_dragging()` blocks until the user releases the
mouse — start a drag, wait for the call to return, then look at where the window
landed. **It doesn't block.** On Windows it posts `WM_NCLBUTTONDOWN` to the event loop
and returns immediately, so anything you write "after the drag" actually runs *before*
the user has moved anything.

So the end of a drag has to be reconstructed from signals that do exist:

- the primary mouse button is no longer down (`GetAsyncKeyState`), **and**
- the window rect has been unchanged for 180 ms.

Both are required. Button-release alone is not enough: at the instant of release the
final window coordinates may not have made it into `GetWindowRect` yet, and you would
snap based on a stale position.

Once that is settled, the docking decision itself is purely geometric — compare the
window edges against the *work area* (screen minus taskbar), snap to whichever side is
closer than 14 logical pixels:

```
left_gap  = win.x - work.x
right_gap = work.right - win.right
→ dock left if left_gap  ≤ zone and it is the smaller of the two
→ dock right if right_gap ≤ zone
→ otherwise: it stays a normal window
```

A pleasant side effect: a window dragged entirely off-screen produces a negative gap,
so it gets pulled back. That's a free "recover a lost window" safety net.

### Coordinates are all physical pixels

`GetCursorPos` returns physical pixels, and so does `MONITORINFO.rcWork`. Keeping
both in the same space means there is **no DPI conversion anywhere** in the hot path.
Mixing DIPs and physical pixels across monitors with different scale factors is the
single most reliable way to get hit-testing wrong.

The one nod to DPI is the docking threshold: it is written in logical pixels (14) and
multiplied by the monitor's scale factor before comparison, so the gesture feels the
same on a 150 % display.

### Platform abstraction

Everything OS-specific sits behind one trait:

```rust
pub trait WindowBackend: Send + Sync + 'static {
    fn cursor_position(&self) -> Option<PhysicalPoint>;
    fn primary_button_down(&self) -> Option<bool>;
    fn work_area(&self, window: &WebviewWindow) -> Option<PhysicalRect>;
    fn window_rect(&self, window: &WebviewWindow) -> Option<PhysicalRect>;
    fn move_window(&self, window: &WebviewWindow, x: f64, y: f64) -> bool;
    fn scale_factor(&self, window: &WebviewWindow) -> f64;
    fn name(&self) -> &'static str;
}
```

Adding macOS or Linux means writing one more implementation file —
`edge.rs` and `commands.rs` don't change at all. Until then, `fallback.rs` keeps the
app fully usable through Tauri's own window APIs, just without edge behaviour.

### Three anti-flicker details worth stealing

- **Expanding requires 2 consecutive hits.** A single hit fires whenever the cursor
  merely crosses the screen edge on its way to a scrollbar. Two hits filters that out
  without adding perceptible delay.
- **Auto-hide pauses while a menu or dialog is open.** The cursor is *not* over the
  window then, so a naive implementation collapses the window and takes the menu with
  it. `pause_auto_hide` / `resume_auto_hide` are reference-counted for exactly this.
- **The easing loop yields while you drag.** Without it the window fights your mouse:
  it slides toward the edge under its own power while you are still holding it.

### Who owns window geometry

Only the backend. The window never reports its own position back to Rust, because it
can't see the work area. `save_settings` deliberately ignores `docked`, `dockSide`,
`left` and `top` — a stale round trip from the UI would otherwise undo the docking
decision the backend just made.

## Data & privacy

Everything is stored as plain JSON:

- Windows: `%APPDATA%\EdgeNote\`
- macOS: `~/Library/Application Support/EdgeNote/`
- Linux: `$XDG_DATA_HOME/EdgeNote/`

`notes.json` and `settings.json`. Writes go to a `.tmp` file and are then renamed
into place, so an interrupted save can never corrupt your notes. If a file does get
corrupted, it is copied to `.bak` before defaults are used — nothing is silently
discarded.

There is no network code in this project.

## Platform support

| Platform | Status |
|---|---|
| Windows 10/11 | Working |
| macOS | Architecture ready, `cursor_position` not implemented |
| Linux | Architecture ready, `cursor_position` not implemented |

On platforms where `cursor_position` is unimplemented, docking is disabled outright and
the app is simply a normal note window — rather than docking itself and then never
being able to slide back out.

## License

[MIT](LICENSE)
