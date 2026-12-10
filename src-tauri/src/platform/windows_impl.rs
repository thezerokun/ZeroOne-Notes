//! Windows 原生实现（Win32）。
//!
//! 关键点：
//! * `GetCursorPos` 返回的是**物理像素**，而 `MONITORINFO` 的 `rcWork` 同样是
//!   物理像素 —— 两者在同一坐标系里，可以直接比较，不需要 DPI 换算。
//!   这是刻意的选择：混用 DIP 在多显示器不同缩放下几乎必然出错。
//! * `SetWindowPos` 带 `SWP_NOACTIVATE`，动画过程中绝不能抢焦点，否则
//!   用户在其他窗口打字会被打断。
//! * 传入的 `hwnd` 一律做空指针校验，窗口销毁瞬间的竞态不会 panic。

use tauri::WebviewWindow;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
};

use super::{raw_handle, PhysicalPoint, PhysicalRect, WindowBackend};

pub struct WindowsBackend;

impl WindowsBackend {
    fn hwnd(window: &WebviewWindow) -> Option<HWND> {
        let raw = raw_handle(window)?;
        if raw == 0 {
            None
        } else {
            Some(raw as HWND)
        }
    }
}

impl WindowBackend for WindowsBackend {
    fn cursor_position(&self) -> Option<PhysicalPoint> {
        let mut p = POINT { x: 0, y: 0 };
        // SAFETY: 传入的是有效的栈上 POINT 指针，Win32 会填充它。
        let ok = unsafe { GetCursorPos(&mut p) };
        if ok == 0 {
            return None;
        }
        Some(PhysicalPoint {
            x: p.x as f64,
            y: p.y as f64,
        })
    }

    fn primary_button_down(&self) -> Option<bool> {
        // SAFETY: 无参数、无指针的全局查询，任何线程都能调。
        // 只看**高位**：高位置 1 表示「此刻按下」。低位是「自上次调用以来是否
        // 被按过」，语义是历史值，用它会得到莫名其妙的 true。
        let state = unsafe { GetAsyncKeyState(VK_LBUTTON as i32) };
        Some((state as u16) & 0x8000 != 0)
    }

    fn work_area(&self, window: &WebviewWindow) -> Option<PhysicalRect> {
        let hwnd = Self::hwnd(window)?;
        // SAFETY: MONITORINFO 已按 Win32 要求置好 cbSize；句柄来自活动窗口。
        unsafe {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if monitor.is_null() {
                return None;
            }
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return None;
            }
            let r = info.rcWork;
            Some(PhysicalRect {
                x: r.left as f64,
                y: r.top as f64,
                width: (r.right - r.left) as f64,
                height: (r.bottom - r.top) as f64,
            })
        }
    }

    fn window_rect(&self, window: &WebviewWindow) -> Option<PhysicalRect> {
        let hwnd = Self::hwnd(window)?;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: RECT 是栈上有效对象，Win32 会填充它。
        let ok = unsafe { GetWindowRect(hwnd, &mut r) };
        if ok == 0 {
            return None;
        }
        Some(PhysicalRect {
            x: r.left as f64,
            y: r.top as f64,
            width: (r.right - r.left) as f64,
            height: (r.bottom - r.top) as f64,
        })
    }

    fn move_window(&self, window: &WebviewWindow, x: f64, y: f64) -> bool {
        let Some(hwnd) = Self::hwnd(window) else {
            return false;
        };
        // SAFETY: 句柄已校验；宽高传 0 且带 SWP_NOSIZE，尺寸不会被改动。
        let ok = unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                x.round() as i32,
                y.round() as i32,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
        ok != 0
    }

    fn scale_factor(&self, window: &WebviewWindow) -> f64 {
        let Some(hwnd) = Self::hwnd(window) else {
            return 1.0;
        };
        // SAFETY: 句柄已校验。GetDpiForWindow 自 Windows 10 1607 起可用。
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi == 0 {
            1.0
        } else {
            dpi as f64 / 96.0
        }
    }

    fn name(&self) -> &'static str {
        "win32"
    }
}
