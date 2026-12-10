//! 系统托盘：图标 + 右键菜单 + 左键唤出。
//!
//! 托盘菜单在代码里构建而不是写在 `tauri.conf.json` 里 —— 两者只能选一个，
//! 配置文件方式拿不到菜单，而菜单恰恰是托盘最有用的部分。

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::commands;
use crate::state::AppState;

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示便签", true, None::<&str>)?;
    let new_note = MenuItem::with_id(app, "new", "新建便签", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show, &new_note, &separator, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("EdgeNote")
        .menu(&menu)
        // 左键点击留给「唤出」，右键才弹菜单
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => commands::reveal_window(app),
            "new" => {
                commands::reveal_window(app);
                commands::request_new_note(app);
            }
            "quit" => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.edge.request_stop();
                    commands::persist(state.inner());
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                commands::reveal_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}
