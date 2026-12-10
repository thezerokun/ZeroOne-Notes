//! 应用级共享状态。通过 `app.manage()` 交给 Tauri 托管，命令里用
//! `State<'_, AppState>` 取用。

use std::sync::{Arc, Mutex};

use crate::edge::EdgeController;
use crate::models::{Note, Settings};

pub struct AppState {
    /// 便签集合。顺序即 UI 展示顺序，由前端决定怎么排。
    pub notes: Mutex<Vec<Note>>,
    /// 应用设置。
    pub settings: Mutex<Settings>,
    /// 贴边控制器。用 `Arc` 是因为它要被轮询线程和 Tauri 状态两边同时持有。
    pub edge: Arc<EdgeController>,
}

impl AppState {
    pub fn new(notes: Vec<Note>, settings: Settings) -> Self {
        let edge = Arc::new(EdgeController::new(&settings));
        Self {
            notes: Mutex::new(notes),
            settings: Mutex::new(settings),
            edge,
        }
    }

    /// 取设置快照，避免调用方长时间持锁。
    pub fn settings_snapshot(&self) -> Settings {
        self.settings
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}
