<div align="center">

# ZeroOne Notes

**A desktop sticky note that opens, gets written on, and gets out of your way. Simple, fast, local.**

No account, no sync, no workflow to learn. Open it, write, tuck it away — that's it.<br>
A few megabytes, lives in the tray, one `Ctrl+N` per thought, autosaved as you type.

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows-10%2F11-0078D4.svg)](#platform-support)
[![Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB.svg)](https://tauri.app)
[![Vue](https://img.shields.io/badge/frontend-Vue%203-42B883.svg)](https://vuejs.org)

English · [简体中文](README.zh-CN.md)

</div>

---

## Why another sticky note app?

The point of a sticky note is to get a thought out of your head before it's gone —
not to make you learn a note-taking system.

ZeroOne Notes is built around one goal: **making it as cheap as possible to write
one note down**.

- It opens on a note with the cursor already in the text area
- `Ctrl+N` for a new note, autosave as you type, `Ctrl+Enter` to flush
- Closing just tucks it away; it stays in the tray and comes back in one click
- No sign-up, no network, no update popups — your data is two JSON files on disk
- The installer is about 1.2 MB and it barely shows up while idle

By default it is an ordinary floating window: it stays where you put it and never
snaps, hides, or moves on its own. **Edge docking is an optional extra** — drag it
to a screen edge only if you want an auto-hiding edge panel. If you never do, you
will never notice the feature exists.

## Features

### Everyday use

| | |
|---|---|
| **Opens ready to write** | Launches straight into your last note with the cursor in place. No buttons to click. |
| **Quick capture** | New note from the title bar `+`, `Ctrl+N`, or the tray menu. Keeps the current color. |
| **Autosave** | Debounced write, `Ctrl+Enter` to flush immediately. Atomic file replacement — no half-written JSON, ever. |
| **Multiple notes** | Unlimited notes, 11 built-in colors plus a custom picker (pick any color, or sample one off the screen), instant search, list panel. |
| **Delete safely** | In-app confirmation showing a preview of the note, plus a 6-second undo. No stock OS dialog. |
| **Remembers where it was** | Position is restored on launch. If the monitor it was on is gone, it comes back to the primary one instead of vanishing off-screen. |
| **Tray & autostart** | Lives in the tray. Launch a second time to summon the hidden window. Optional run-at-login. |
| **Themes** | Dark and light, both hand-tuned. |
| **Local only** | Plain JSON on your disk. No account, no sync, no telemetry, no network calls. |

### Optional: the edge panel

Drag the window to within 14 px of the left or right screen edge and release, and
only then does it snap into edge-panel mode:

- Slides out when the cursor approaches, tucks away ~480 ms after you leave,
  leaving a 6px sliver
- Drag it away from the edge and it is an ordinary window again
- Can also be toggled, and its side switched, from the menu

Never drag it to an edge and none of this ever activates.

## Size

The whole point of using Tauri instead of Electron:

| | ZeroOne Notes | Typical Electron note app |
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
git clone https://github.com/thezerokun/ZeroOne-Notes.git
cd ZeroOne-Notes
pnpm install
pnpm tauri dev      # development
pnpm tauri build    # production installer -> src-tauri/target/release/bundle/
```

Regenerating the app icon (the source image is drawn by a dependency-free Python script):

```bash
python tools/make_app_icon.py    # writes app-icon.png
pnpm tauri icon app-icon.png     # expands to every platform's icon set
```

## How it works

```
src/                        Vue 3 + TypeScript frontend
  App.vue                   shell: layout, drag, autosave, menu
  api.ts                    the only place that talks to Rust
  components/               NoteList, AppMenu, Icon
src-tauri/src/              Rust backend
  edge.rs                   dock state machine + easing loop (edge panel only)
  platform/                 window-system abstraction
    mod.rs                    the WindowBackend trait
    windows_impl.rs           Win32 implementation
    fallback.rs               other platforms
  storage.rs                atomic JSON persistence + legacy data migration
  commands.rs               the frontend-facing API surface
  tray.rs                   system tray
```

The notes themselves are a plain Vue + Tauri combination: the frontend owns all
UI and interaction, Rust owns files, windows, and the tray. **The sections below
cover the optional edge panel**; skip to "Data & privacy" if you don't care about it.

### Why the edge loop lives in Rust, not JavaScript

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

The natural assumption is that `start_dragging()` blocks until the user releases the
mouse. **It doesn't block.** On Windows it posts `WM_NCLBUTTONDOWN` to the event loop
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
closer than 14 logical pixels.

### Coordinates are all physical pixels

`GetCursorPos` returns physical pixels, and so does `MONITORINFO.rcWork`. Keeping
both in the same space means there is **no DPI conversion anywhere** in the hot path.
The one nod to DPI is the docking threshold: it is written in logical pixels (14) and
multiplied by the monitor's scale factor before comparison, so the gesture feels the
same on a 150 % display.

### Platform abstraction

Everything OS-specific sits behind the `WindowBackend` trait. Adding macOS or Linux
means writing one more implementation file — `edge.rs` and `commands.rs` don't change
at all. Until then, `fallback.rs` keeps the app fully usable through Tauri's own
window APIs, just without edge behaviour.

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

- Windows: `%APPDATA%\ZeroOneNotes\`
- macOS: `~/Library/Application Support/ZeroOneNotes/`
- Linux: `$XDG_DATA_HOME/ZeroOneNotes/`

`notes.json` and `settings.json`. Writes go to a `.tmp` file and are then renamed
into place, so an interrupted save can never corrupt your notes. If a file does get
corrupted, it is copied to `.bak` before defaults are used — nothing is silently
discarded.

**Upgrading from the old EdgeNote name:** on first launch, `notes.json` and
`settings.json` are copied automatically from the legacy `EdgeNote` folder into the
new `ZeroOneNotes` folder. The old folder is left untouched, so there is nothing to
migrate by hand.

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
