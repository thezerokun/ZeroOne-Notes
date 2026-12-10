//! 平台抽象层。
//!
//! 设计动机：贴边自动隐藏需要以 ~60fps 的节奏读取光标位置并移动窗口，
//! 如果每次都走 Tauri 的 IPC + 事件循环，延迟和开销都不可接受。所以
//! Windows 下直接调 Win32；同时把能力收进 `WindowBackend` trait，将来补
//! macOS（CGEvent / NSEvent）或 Linux（XQueryPointer / wl_pointer）时，
//! 只新增一个实现文件，`edge` 与 `commands` 模块一行都不用改。
//!
//! 坐标约定：本模块**全程使用物理像素**。混合 DPI 下 DIP 换算极易出错，
//! 统一在物理像素空间计算，只在交给前端渲染时才考虑缩放。

#[cfg(target_os = "windows")]
mod windows_impl;

#[cfg(not(target_os = "windows"))]
mod fallback;

#[cfg(target_os = "windows")]
pub use windows_impl::WindowsBackend as ActiveBackend;

#[cfg(not(target_os = "windows"))]
pub use fallback::FallbackBackend as ActiveBackend;

use tauri::WebviewWindow;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicalPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicalRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl PhysicalRect {
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    /// 命中测试。热区判定用的就是它。
    pub fn contains(&self, p: PhysicalPoint) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }
}

/// 平台窗口后端。实现方必须保证所有方法都是非阻塞、可高频调用的。
pub trait WindowBackend: Send + Sync + 'static {
    /// 光标位置（物理像素，屏幕坐标系）。拿不到时返回 `None`。
    fn cursor_position(&self) -> Option<PhysicalPoint>;

    /// 鼠标主键（左键）此刻是否按下。
    ///
    /// 用来判断「用户拖动窗口结束了没有」—— Tauri 的 `start_dragging()` 在
    /// Windows 上只是把消息 Post 给事件循环，调用方立刻返回，没法当同步原语用。
    /// 平台拿不到这个能力时返回 `None`，调用方按「已松开」保守处理。
    fn primary_button_down(&self) -> Option<bool>;

    /// 窗口所在显示器的**可用工作区**（物理像素，已排除任务栏）。
    fn work_area(&self, window: &WebviewWindow) -> Option<PhysicalRect>;

    /// 窗口自身的外框矩形（物理像素）。
    fn window_rect(&self, window: &WebviewWindow) -> Option<PhysicalRect>;

    /// 把窗口移动到物理像素坐标，保持尺寸不变。
    fn move_window(&self, window: &WebviewWindow, x: f64, y: f64) -> bool;

    /// 窗口所在显示器的 DPI 缩放因子（1.0 = 96 DPI）。
    fn scale_factor(&self, window: &WebviewWindow) -> f64;

    /// 实现名称，用于日志与「关于」信息。
    fn name(&self) -> &'static str;
}

/// 全局后端实例。无状态，直接静态分发。
pub fn backend() -> &'static dyn WindowBackend {
    &ActiveBackend
}

/// 从 Tauri 窗口取出原生句柄，交给平台实现使用。
/// 非 Windows 平台返回 `None`，实现方自然走 Tauri 内置 API 分支。
pub(crate) fn raw_handle(window: &WebviewWindow) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}
