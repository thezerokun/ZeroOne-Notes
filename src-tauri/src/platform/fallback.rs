//! 非 Windows 平台的退化实现：走 Tauri 内置窗口 API。
//!
//! 目前只覆盖了「移动窗口 / 读窗口矩形 / 读显示器区域」三件事，够让 UI
//! 和存储逻辑正常跑起来。`cursor_position` 需要各平台系统调用，尚未实现，
//! 返回 `None` 后 `edge` 控制器会自动停用贴边轮询 —— 表现为普通置顶窗口，
//! 不会崩，也不会误移动窗口。

use tauri::{PhysicalPosition, WebviewWindow};

use super::{PhysicalPoint, PhysicalRect, WindowBackend};

pub struct FallbackBackend;

impl WindowBackend for FallbackBackend {
    fn cursor_position(&self) -> Option<PhysicalPoint> {
        // TODO(macos): CGEventGetLocation / NSEvent.mouseLocation
        // TODO(linux): gdk_device_get_position / XQueryPointer
        None
    }

    fn primary_button_down(&self) -> Option<bool> {
        // 没有跨平台的鼠标按键查询，交给调用方按「已松开」保守处理 ——
        // 反正在这里 `cursor_position` 也是 None，贴边功能本来就整体停用。
        None
    }

    fn work_area(&self, window: &WebviewWindow) -> Option<PhysicalRect> {
        let monitor = window.current_monitor().ok().flatten()?;
        let pos = monitor.position();
        let size = monitor.size();
        Some(PhysicalRect {
            x: pos.x as f64,
            y: pos.y as f64,
            width: size.width as f64,
            height: size.height as f64,
        })
    }

    fn window_rect(&self, window: &WebviewWindow) -> Option<PhysicalRect> {
        let pos = window.outer_position().ok()?;
        let size = window.outer_size().ok()?;
        Some(PhysicalRect {
            x: pos.x as f64,
            y: pos.y as f64,
            width: size.width as f64,
            height: size.height as f64,
        })
    }

    fn move_window(&self, window: &WebviewWindow, x: f64, y: f64) -> bool {
        window.set_position(PhysicalPosition::new(x, y)).is_ok()
    }

    fn scale_factor(&self, window: &WebviewWindow) -> f64 {
        window.scale_factor().unwrap_or(1.0)
    }

    fn name(&self) -> &'static str {
        "tauri"
    }
}
