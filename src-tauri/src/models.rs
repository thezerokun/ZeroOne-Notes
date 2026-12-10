//! 领域模型。前后端共用的数据结构都定义在这里，序列化后直接喂给 Vue。

use serde::{Deserialize, Serialize};

fn default_color() -> String {
    "yellow".to_string()
}

fn default_width() -> f64 {
    338.0
}

fn default_height() -> f64 {
    560.0
}

/// 一条便签。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default = "default_color")]
    /// 配色标识：预设 id（如 `yellow`）或自定义色 `#rrggbb`。
    ///
    /// 后端只负责原样存取，**不校验也不解释**，合法取值以前端
    /// `src/types.ts` 的 `PRESETS` 为准。前端把它拆成「色相 + 饱和度」，
    /// 再叠上主题给的明度算出最终色值 —— 所以加配色、换主题都不用迁移数据，
    /// 自定义色也天然支持（就是个字符串）。
    pub color: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub updated_at: i64,
}

impl Note {
    pub fn new(color: impl Into<String>) -> Self {
        let now = now_ms();
        Self {
            id: new_id(),
            title: String::new(),
            content: String::new(),
            color: color.into(),
            created_at: now,
            updated_at: now,
        }
    }
}

/// 便签停靠在哪一侧。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockSide {
    Left,
    Right,
}

impl Default for DockSide {
    fn default() -> Self {
        DockSide::Right
    }
}

/// 应用设置。所有字段都带默认值，老版本配置文件缺字段也能平滑升级。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// 当前是否处于**贴边模式**。
    ///
    /// `false`（默认）表示窗口就是个普通窗口，停在用户放下的位置，不吸附也不自动隐藏。
    /// 只有用户把窗口拖到屏幕左 / 右边缘、由后端判定为「要吸附」时才会变成 `true`。
    /// 这个字段由拖动判定与 dock / undock 命令维护，前端回传的设置不会覆盖它。
    pub docked: bool,
    /// 贴边模式贴在屏幕哪一侧。自由窗口状态下它只表示「下次贴哪边」。
    pub dock_side: DockSide,
    pub auto_hide: bool,
    pub auto_start: bool,
    pub top_most: bool,
    pub show_list: bool,
    pub width: f64,
    pub height: f64,
    /// 自由窗口模式下窗口左边缘的位置（逻辑像素）。贴边时无意义，故为 `None`。
    ///
    /// 记录它才能做到「把便签挪到屏幕中间，下次打开还在那儿」。
    pub left: Option<f64>,
    /// 窗口上边缘位置（逻辑像素）。两种模式都用得到。
    pub top: Option<f64>,
    pub last_note_id: Option<String>,
    pub start_collapsed: bool,
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            docked: false,
            dock_side: DockSide::Right,
            auto_hide: true,
            auto_start: false,
            top_most: false,
            show_list: false,
            width: default_width(),
            height: default_height(),
            left: None,
            top: None,
            last_note_id: None,
            start_collapsed: false,
            theme: "dark".to_string(),
        }
    }
}

pub fn now_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 不引入 uuid 依赖，用时间戳 + 计数器凑一个够用的短 ID。
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{:x}{:04x}", now_ms(), seq & 0xffff)
}
