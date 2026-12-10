//! 零一便签 —— 简单轻便的本地便签。贴边面板是它的可选能力之一。
//!
//! 模块职责：
//! * [`platform`]  窗口系统能力抽象（贴边轮询、DPI、工作区）
//! * [`edge`]      贴边自动隐藏的状态机与缓动
//! * [`storage`]   本地持久化（原子写 + 防损坏）
//! * [`commands`]  暴露给前端的接口
//! * [`tray`]      系统托盘
//! * [`state`]     共享状态
//! * [`models`]    领域模型

mod commands;
mod edge;
mod models;
mod platform;
mod state;
mod storage;
mod tray;

use tauri::{LogicalSize, Manager, PhysicalPosition, WindowEvent};

use crate::models::{DockSide, Note, Settings};
use crate::state::AppState;

pub fn run() {
    tauri::Builder::default()
        // 单实例必须是第一个注册的插件：它要抢在窗口创建前完成互斥判断
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            commands::reveal_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::save_notes,
            commands::save_settings,
            commands::reveal,
            commands::collapse_now,
            commands::start_drag,
            commands::dock,
            commands::undock,
            commands::center_vertically,
            commands::open_data_dir,
            commands::pause_auto_hide,
            commands::resume_auto_hide,
            commands::quit_app,
        ])
        .setup(|app| {
            // ---- 1) 载入本地数据 ----
            let mut notes: Vec<Note> = storage::load_json(&storage::notes_path());
            if notes.is_empty() {
                notes.push(Note::new("yellow"));
            }
            let settings: Settings = storage::load_json(&storage::settings_path());

            // ---- 2) 托管状态 ----
            let app_state = AppState::new(notes, settings.clone());
            let controller = app_state.edge.clone();
            app.manage(app_state);

            // ---- 3) 托盘 ----
            tray::setup(app.handle())?;

            // ---- 4) 恢复窗口设置 + 启动贴边轮询 ----
            if let Some(window) = app.get_webview_window("main") {
                apply_window_settings(&window, &settings);
                // 轮询线程要在拖动收尾时写设置、落盘，所以把 AppHandle 一并交过去
                edge::spawn_loop(app.handle().clone(), window, controller);
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // 「关闭」不杀进程。贴边模式下缩回屏幕边缘，普通窗口模式下隐藏到托盘 ——
                // 真正退出走托盘菜单或应用内退出按钮。
                api.prevent_close();
                if let Some(state) = window.try_state::<AppState>() {
                    if state.edge.snapshot().docked {
                        state.edge.collapse_now();
                    } else {
                        let _ = window.hide();
                    }
                    commands::persist(&state);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("零一便签启动失败");
}

/// 把持久化的窗口设置应用到真实窗口上。
///
/// 位置恢复分两种情况：
/// * **贴边模式** —— 直接落到目标边缘的展开位。让缓动循环从屏幕中间滑过去
///   会有一个明显的「窗口自己跑了」的过程，启动瞬间不该出现这种动画；
/// * **普通窗口** —— 恢复上次离开时的位置，并做一次「落点还在不在显示器上」
///   的检查，否则拔掉外接屏之后窗口会跑到不存在的地方，用户再也找不到它。
///
/// ⚠️ 这里**只**处理「大小、置顶、位置」。两件看起来该做、实际不该做的事，
/// 想加之前先看这里：
///
/// 1. **按模式切换任务栏占位**（`set_skip_taskbar`）。tao 在 Windows 上靠
///    `ITaskbarList` 的 Add / DeleteTab 实现，而且没有先调 `HrInit`。切换过程不闪，
///    但收益只有「普通窗口模式下多一个任务栏按钮」，代价是窗口吸到边缘时任务栏按钮
///    当着用户的面出现 / 消失。托盘图标已经承担了「找回窗口」的职责，不值得。
/// 2. **系统阴影**（`set_shadow`）。tao 给无边框窗口开阴影时会往窗口矩形里塞一圈
///    隐形偏移，而贴边定位全靠 `GetWindowRect` 算出来的矩形 —— 两者一叠加，吸到
///    边缘的位置就会差出十几个像素。
fn apply_window_settings(window: &tauri::WebviewWindow, settings: &Settings) {
    let _ = window.set_always_on_top(settings.top_most);
    let _ = window.set_size(LogicalSize::new(settings.width, settings.height));

    let be = platform::backend();
    let scale = be.scale_factor(window).max(1.0);

    if settings.docked {
        let Some(work) = be.work_area(window) else {
            return;
        };
        let win_w = settings.width * scale;
        let x = match settings.dock_side {
            DockSide::Right => work.right() - win_w,
            DockSide::Left => work.x,
        };
        let y = settings.top.map(|t| t * scale).unwrap_or(work.y);
        move_to(window, x, y);
        return;
    }

    if settings.left.is_none() && settings.top.is_none() {
        return;
    }

    // 缺失的那一轴沿用窗口当前值（系统给的默认居中位置），不要瞎猜 0。
    let current = window
        .outer_position()
        .map(|p| (f64::from(p.x), f64::from(p.y)))
        .unwrap_or((0.0, 0.0));
    let x = settings.left.map(|v| v * scale).unwrap_or(current.0);
    let y = settings.top.map(|v| v * scale).unwrap_or(current.1);

    let (x, y) = keep_on_screen(
        window,
        x,
        y,
        settings.width * scale,
        settings.height * scale,
    );
    move_to(window, x, y);
}

fn move_to(window: &tauri::WebviewWindow, x: f64, y: f64) {
    let _ = window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}

/// 把窗口拉回某个真实存在的显示器范围内。
///
/// 保存下来的位置可能指向一块已经拔掉的显示器 —— 那样窗口会「消失」在屏幕外，
/// 用户只能去改配置文件才能救回来。这里按窗口中心点判断，落在任何显示器之外就
/// 挪回主显示器居中。
fn keep_on_screen(window: &tauri::WebviewWindow, x: f64, y: f64, w: f64, h: f64) -> (f64, f64) {
    let monitors = window.available_monitors().unwrap_or_default();
    if monitors.is_empty() {
        return (x, y);
    }

    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    let inside = monitors.iter().any(|m| {
        let p = m.position();
        let s = m.size();
        cx >= f64::from(p.x)
            && cx < f64::from(p.x) + f64::from(s.width)
            && cy >= f64::from(p.y)
            && cy < f64::from(p.y) + f64::from(s.height)
    });
    if inside {
        return (x, y);
    }

    match window.primary_monitor().ok().flatten() {
        Some(m) => {
            let p = m.position();
            let s = m.size();
            (
                f64::from(p.x) + (f64::from(s.width) - w) / 2.0,
                f64::from(p.y) + (f64::from(s.height) - h) / 2.0,
            )
        }
        None => (x, y),
    }
}
