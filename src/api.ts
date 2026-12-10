/**
 * 与 Rust 后端通信的唯一出口。
 *
 * 组件里不直接 `invoke`，一律走这里 —— 将来加日志、加错误提示、或者
 * 换掉某个命令的实现，都只需要改这一个文件。
 */

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { Bootstrap, DockSide, EdgeSnapshot, Note, Settings } from "./types";

export const api = {
  /** 首屏数据（便签 + 设置 + 贴边状态 + 平台信息）。 */
  bootstrap: () => invoke<Bootstrap>("bootstrap"),

  saveNotes: (notes: Note[]) => invoke<void>("save_notes", { notes }),

  /**
   * 保存设置。
   *
   * ⚠️ `docked` / `dockSide` / `left` / `top` 后端会忽略 —— 这些由窗口自己说了算，
   * 只在这个接口里读一下上面的其他字段。想改贴边状态请用 `dock` / `undock`。
   */
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),

  /** 展开并聚焦窗口。 */
  reveal: () => invoke<void>("reveal"),

  /** 收起：贴边时缩到屏幕边缘，普通窗口时隐藏到托盘。 */
  collapseNow: () => invoke<void>("collapse_now"),

  /**
   * 开始拖动窗口。
   *
   * 立即返回 —— 拖动结束的判定与落盘都在后端做，结果通过 `edge:state`
   * 事件推回来，所以这里**不需要**再读一次窗口位置。
   */
  startDrag: () => invoke<void>("start_drag"),

  /** 吸附到屏幕某一侧（进入贴边模式）。 */
  dock: (side: DockSide) => invoke<EdgeSnapshot>("dock", { side }),

  /** 退出贴边模式，恢复成普通窗口。 */
  undock: () => invoke<EdgeSnapshot>("undock"),

  /** 在所在显示器上垂直居中（双击标题栏）。 */
  centerVertically: () => invoke<void>("center_vertically"),

  openDataDir: () => invoke<void>("open_data_dir"),

  /** 打开菜单 / 对话框前暂停自动收起。 */
  pauseAutoHide: () => invoke<void>("pause_auto_hide"),
  resumeAutoHide: () => invoke<void>("resume_auto_hide"),

  quit: () => invoke<void>("quit_app"),
};

export const events = {
  /** 贴边状态切换（展开 ↔ 收起）。 */
  onEdgeState: (cb: (snapshot: EdgeSnapshot) => void): Promise<UnlistenFn> =>
    listen<EdgeSnapshot>("edge:state", (event) => cb(event.payload)),

  /** 用户从托盘点了「新建便签」。 */
  onTrayNewNote: (cb: () => void): Promise<UnlistenFn> =>
    listen("tray:new-note", () => cb()),
};
