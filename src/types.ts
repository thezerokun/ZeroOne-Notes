/**
 * 与 Rust 侧 `models.rs` / `commands.rs` 一一对应的类型定义。
 * 后端全部使用 camelCase 序列化，所以这里的字段名可以直接照抄。
 */

/**
 * 预设配色。
 *
 * 只声明「色相 + 饱和度」，**明度不在这里** —— 它由主题决定
 * （见 `theme.css` 的 `--note-l-bg` / `--note-l-bd`）。
 *
 * 这么分的好处：同一张便签切换深浅主题会自动换档，既不会出现
 * 「深色应用里一张刺眼的白便签」，也不会出现「浅色主题下浅底浅字看不清」，
 * 而且不必为两套主题各维护一遍色值。
 */
export interface Tint {
  id: string;
  label: string;
  /** 色相 0–360 */
  h: number;
  /** 饱和度 0–100 */
  s: number;
}

/**
 * 预设色板，按色相从暖到冷排，中性灰收尾。
 *
 * ⚠️ **`id` 是持久化数据的一部分**（写进 `note.color`），改名等于让老便签掉色。
 * `yellow` / `green` / `blue` / `purple` / `pink` / `gray` 这六个是历史值，必须保留。
 */
export const PRESETS: Tint[] = [
  { id: "gray", label: "石墨", h: 240, s: 8 },
  { id: "red", label: "砖红", h: 6, s: 68 },
  { id: "amber", label: "琥珀", h: 28, s: 78 },
  { id: "yellow", label: "明黄", h: 48, s: 75 },
  { id: "green", label: "松绿", h: 142, s: 55 },
  { id: "teal", label: "青碧", h: 172, s: 58 },
  { id: "cyan", label: "湖蓝", h: 194, s: 64 },
  { id: "blue", label: "海蓝", h: 212, s: 68 },
  { id: "indigo", label: "靛蓝", h: 244, s: 64 },
  { id: "purple", label: "紫罗兰", h: 276, s: 60 },
  { id: "pink", label: "樱粉", h: 332, s: 62 },
];

/**
 * 便签 `color` 字段的取值：预设 `id`，或自定义色的 `#rrggbb`。
 *
 * 存字符串而不是枚举，是为了让自定义色和后端都保持简单：
 * 后端只当它是不透明字符串原样存取，不校验也不解释。
 * 于是「加一个预设」和「支持自定义色」都不必动后端，也不需要迁移历史数据。
 */
export type TintValue = string;

export interface Note {
  id: string;
  title: string;
  content: string;
  color: TintValue;
  createdAt: number;
  updatedAt: number;
}

export type DockSide = "left" | "right";

export interface Settings {
  /** 是否处于贴边模式。false = 普通窗口，停在原地不吸附、不自动隐藏。 */
  docked: boolean;
  /** 贴在屏幕哪一侧。自由窗口状态下只表示「下次贴哪边」。 */
  dockSide: DockSide;
  autoHide: boolean;
  autoStart: boolean;
  topMost: boolean;
  showList: boolean;
  width: number;
  height: number;
  /** 自由窗口时窗口左边缘位置（逻辑像素）。贴边时为 null。 */
  left: number | null;
  /** 窗口上边缘位置（逻辑像素），两种模式都用得到。 */
  top: number | null;
  lastNoteId: string | null;
  startCollapsed: boolean;
  theme: "dark" | "light";
}

/** 贴边状态快照，由 Rust 侧通过 `edge:state` 事件推送。 */
export interface EdgeSnapshot {
  collapsed: boolean;
  /** 是否处于贴边模式。false 时窗口是普通窗口，collapsed 恒为 false。 */
  docked: boolean;
  dockRight: boolean;
  /** false 表示当前平台未实现贴边（会退化成普通窗口）。 */
  interactive: boolean;
}

/** 首屏一次性取回的数据。 */
export interface Bootstrap {
  notes: Note[];
  settings: Settings;
  edge: EdgeSnapshot;
  platform: string;
  version: string;
  dataDir: string;
}
