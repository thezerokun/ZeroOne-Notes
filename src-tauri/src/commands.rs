//! Tauri 命令 —— 前端与后端之间唯一的接口面。
//!
//! 约定：命令一律返回 `Result<T, String>`。Tauri 要求错误类型可序列化，
//! 内部用 `anyhow` 攒上下文，出口处统一转成字符串，前端自行决定怎么提示。

use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

use crate::edge::{EdgeSnapshot, DOCK_ZONE, EDGE_EVENT};
use crate::models::{DockSide, Note, Settings};
use crate::platform::backend;
use crate::state::AppState;
use crate::storage::{self, notes_path, settings_path};

/// 首屏所需的全部数据，一次取回，避免前端多次往返。
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub notes: Vec<Note>,
    pub settings: Settings,
    pub edge: EdgeSnapshot,
    pub platform: String,
    pub version: String,
    pub data_dir: String,
}

#[tauri::command]
pub fn bootstrap(app: AppHandle, state: State<'_, AppState>) -> Result<Bootstrap, String> {
    let notes = state.notes.lock().map_err(|e| e.to_string())?.clone();

    Ok(Bootstrap {
        notes,
        settings: state.settings_snapshot(),
        edge: state.edge.snapshot(),
        platform: crate::platform::backend().name().to_string(),
        version: app.package_info().version.to_string(),
        data_dir: storage::data_dir().display().to_string(),
    })
}

#[tauri::command]
pub fn save_notes(state: State<'_, AppState>, notes: Vec<Note>) -> Result<(), String> {
    let snapshot = {
        let mut guard = state.notes.lock().map_err(|e| e.to_string())?;
        *guard = notes;
        guard.clone()
    };
    storage::save_json(&notes_path(), &snapshot).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, AppState>,
    window: WebviewWindow,
    settings: Settings,
) -> Result<(), String> {
    let mut incoming = settings;
    {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        // 窗口几何（left / top）和贴边状态由后端独占，不接受前端覆盖：
        // 前端回传的快照可能慢一拍，放它进来会把刚吸附上的状态、
        // 刚拖到的位置一起抹掉。
        incoming.docked = guard.docked;
        incoming.dock_side = guard.dock_side;
        incoming.left = guard.left;
        incoming.top = guard.top;
        *guard = incoming.clone();
    }

    storage::save_json(&settings_path(), &incoming).map_err(|e| e.to_string())?;

    state.edge.apply_settings(&incoming);
    let _ = window.set_always_on_top(incoming.top_most);
    Ok(())
}

/// 展开并聚焦窗口。托盘、单实例唤活、前端按钮共用。
#[tauri::command]
pub fn reveal(state: State<'_, AppState>, window: WebviewWindow) {
    // 贴边模式下把缩到边缘的窗口拉出来；普通窗口模式下内部会自动跳过
    state.edge.expand();
    state.edge.reseed();
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

/// 用户点了「收起」/「关闭」。
///
/// 两种模式语义不同：
/// * **贴边模式** —— 缩到屏幕边缘，只留一条细边，鼠标靠近自动滑出；
/// * **普通窗口** —— 没有屏幕边缘可缩，退化成隐藏窗口，从托盘或再次双击 exe 唤回。
#[tauri::command]
pub fn collapse_now(state: State<'_, AppState>, window: WebviewWindow) -> Result<(), String> {
    if state.edge.snapshot().docked {
        state.edge.collapse_now();
        Ok(())
    } else {
        window.hide().map_err(|e| e.to_string())
    }
}

/// 进入贴边模式，吸附到指定一侧。菜单里的「贴边模式 / 停靠位置」走这里。
#[tauri::command]
pub fn dock(
    state: State<'_, AppState>,
    window: WebviewWindow,
    side: DockSide,
) -> Result<EdgeSnapshot, String> {
    let snapshot = state.edge.dock_to(side);
    remember_geometry(&state, &window, snapshot)?;
    Ok(snapshot)
}

/// 退出贴边模式，变回普通窗口。
///
/// 会把窗口往屏幕内侧推一段：不推的话它仍紧贴边缘，用户下次随手一拖就又被
/// 吸回去，看不出「已经脱离了」。
#[tauri::command]
pub fn undock(state: State<'_, AppState>, window: WebviewWindow) -> Result<EdgeSnapshot, String> {
    let before = state.edge.snapshot();
    let snapshot = state.edge.undock();

    let be = backend();
    if let (Some(work), Some(rect)) = (be.work_area(&window), be.window_rect(&window)) {
        let scale = be.scale_factor(&window).max(1.0);
        let nudge = (DOCK_ZONE * 2.5 * scale).max(48.0);

        // 收起态时窗口主体在屏幕外，先把横坐标还原成「贴边展开」的位置再算偏移，
        // 否则会在一条半截的细边上做加减，算出来的落点毫无意义。
        let base = if before.collapsed {
            if before.dock_right {
                work.right() - rect.width
            } else {
                work.x
            }
        } else {
            rect.x
        };

        let x = if base - work.x < nudge * 2.0 {
            work.x + nudge
        } else if work.right() - (base + rect.width) < nudge * 2.0 {
            work.right() - nudge - rect.width
        } else {
            base
        };

        if (x - rect.x).abs() > 0.5 {
            be.move_window(&window, x, rect.y);
        }
    }

    remember_geometry(&state, &window, snapshot)?;
    Ok(snapshot)
}

/// 开始拖动窗口。
///
/// ⚠️ `start_dragging()` **不会阻塞** —— Windows 上它只是把 `WM_NCLBUTTONDOWN`
/// Post 给事件循环，所以这个命令返回时拖动才刚开始。因此这里只负责「武装」
/// 拖动状态，结束判定交给贴边线程（`edge::EdgeController::poll_drag`），
/// 判定结果通过 `edge:state` 事件推给前端。
#[tauri::command]
pub fn start_drag(state: State<'_, AppState>, window: WebviewWindow) -> Result<(), String> {
    state.edge.set_dragging(true);

    if let Err(err) = window.start_dragging() {
        // 拖动压根没起来，立刻回滚 —— 否则会一直卡在「拖动中」，
        // 贴边逻辑再也不工作。
        state.edge.set_dragging(false);
        return Err(err.to_string());
    }
    Ok(())
}

/// 拖动落点判定完成后，由贴边线程回调。
///
/// 判定逻辑在 `edge` 模块里；这里只管「状态变了之后该有的副作用」：
/// 落盘、通知前端。
pub(crate) fn on_edge_settled(app: &AppHandle, snapshot: EdgeSnapshot) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    let _ = remember_geometry(&state, &window, snapshot);
    let _ = window.emit(EDGE_EVENT, snapshot);
}

/// 把窗口在所在显示器上垂直居中，并记下新位置。双击标题栏触发。
///
/// 放在后端算，是因为要用「排除任务栏之后的可用区域」：前端 `currentMonitor()`
/// 返回的是整块屏幕，按它居中会明显偏下。
#[tauri::command]
pub fn center_vertically(state: State<'_, AppState>, window: WebviewWindow) -> Result<(), String> {
    let be = backend();
    let (Some(work), Some(rect)) = (be.work_area(&window), be.window_rect(&window)) else {
        return Ok(());
    };

    let y = work.y + (work.height - rect.height) / 2.0;
    be.move_window(&window, rect.x, y);

    remember_geometry(&state, &window, state.edge.snapshot())
}

/// 记下窗口几何信息并落盘，供下次启动还原。
///
/// 贴边时只记纵向位置（横向由边缘决定）；普通窗口时连横向一起记，
/// 否则「把便签挪到屏幕中间、下次打开又跑回边缘」，很出戏。
fn remember_geometry(
    state: &AppState,
    window: &WebviewWindow,
    edge: EdgeSnapshot,
) -> Result<(), String> {
    let be = backend();
    let scale = be.scale_factor(window).max(1.0);
    let rect = be.window_rect(window);

    // 一次加锁里改完再取快照，避免为了序列化再锁一遍
    let snapshot = {
        let mut guard = state.settings.lock().map_err(|e| e.to_string())?;
        guard.docked = edge.docked;
        if edge.docked {
            guard.dock_side = if edge.dock_right {
                DockSide::Right
            } else {
                DockSide::Left
            };
        }
        if let Some(rect) = rect {
            guard.top = Some(rect.y / scale);
            if !edge.docked {
                guard.left = Some(rect.x / scale);
            }
        }
        guard.clone()
    };

    let _ = storage::save_json(&settings_path(), &snapshot);
    Ok(())
}

/// 用系统文件管理器打开数据目录。
#[tauri::command]
pub fn open_data_dir() -> Result<(), String> {
    let dir = storage::data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open_path(&dir)
}

#[cfg(target_os = "windows")]
fn open_path(path: &std::path::Path) -> Result<(), String> {
    std::process::Command::new("explorer")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn open_path(path: &std::path::Path) -> Result<(), String> {
    std::process::Command::new("open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_path(path: &std::path::Path) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// 打开菜单 / 弹对话框前调用，结束后调 [`resume_auto_hide`]。
///
/// 不加这个，鼠标一移出窗口，窗口就自己收起来把菜单带走了。
#[tauri::command]
pub fn pause_auto_hide(state: State<'_, AppState>) {
    state.edge.pause();
}

#[tauri::command]
pub fn resume_auto_hide(state: State<'_, AppState>) {
    state.edge.resume();
}

#[tauri::command]
pub fn quit_app(app: AppHandle, state: State<'_, AppState>) {
    state.edge.request_stop();
    persist(&state);
    app.exit(0);
}

/// 落盘一次。退出路径（托盘 / 命令 / 关窗）都会走到这里。
pub fn persist(state: &AppState) {
    if let Ok(notes) = state.notes.lock() {
        let _ = storage::save_json(&notes_path(), &*notes);
    }
    if let Ok(settings) = state.settings.lock() {
        let _ = storage::save_json(&settings_path(), &*settings);
    }
}

/// 供托盘与单实例回调使用：唤出主窗口。
///
/// 「再次双击 exe 把收起的便签唤出来」就靠它。
pub fn reveal_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    if let Some(state) = app.try_state::<AppState>() {
        state.edge.expand();
        state.edge.reseed();
    }

    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

/// 供托盘使用：通知前端新建一条便签。
pub fn request_new_note(app: &AppHandle) {
    let _ = app.emit("tray:new-note", ());
}
