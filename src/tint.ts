/**
 * 便签配色换算。
 *
 * 前端只负责一件事：把便签的 `color`（预设 id 或 `#rrggbb`）拆成
 * **色相 + 饱和度**两个数，塞进 CSS 自定义属性；明度由主题补齐。
 * 真正的取色公式写在 `theme.css` 的 `.tint` 里，这里不重复实现一遍。
 */

import { PRESETS, type Tint } from "./types";

export interface TintHs {
  /** 色相 0–360 */
  h: number;
  /** 饱和度 0–100 */
  s: number;
}

/** 认不出的颜色一律退回中性灰，宁可难看也不要透明或白屏。 */
const FALLBACK: TintHs = { h: 240, s: 8 };

export function findPreset(value: string): Tint | undefined {
  return PRESETS.find((preset) => preset.id === value);
}

export function isPreset(value: string | undefined | null): boolean {
  return !!value && !!findPreset(value);
}

/** `#rrggbb`（也接受 `#rgb`）。取色器给的一定是六位，但别的地方未必。 */
export function isHex(value: string | undefined | null): boolean {
  return !!value && /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i.test(value.trim());
}

/**
 * 解析成色相 + 饱和度。
 *
 * 注意这里**丢弃了原色的明度**：便签底色的明度恒由主题决定。
 * 否则深色主题下选个亮黄会得到一张刺眼的黄纸，浅色主题下选个深蓝会糊成一片。
 */
export function tintOf(value: string | undefined | null): TintHs {
  if (!value) return FALLBACK;

  const preset = findPreset(value);
  if (preset) return { h: preset.h, s: preset.s };

  const rgb = parseHex(value);
  return rgb ? rgbToHs(rgb) : FALLBACK;
}

/**
 * 打包成可以直接绑到 `:style` 上的 CSS 自定义属性。
 *
 * `--note-h` 是不带单位的裸数字，因为 `hsl()` 的色相不接受百分号。
 */
export function tintVars(value: string | undefined | null): Record<string, string> {
  const { h, s } = tintOf(value);
  return { "--note-h": String(h), "--note-s": `${s}%` };
}

/**
 * 给取色器挑一个起始色。
 *
 * 当前便签已经是自定义色就原样用；是预设色就按它的色相配一个明亮版本，
 * 免得每次打开取色器都从固定的黄色开始。
 */
export function seedFor(value: string | undefined | null): string {
  if (isHex(value)) return (value as string).toLowerCase();
  const { h, s } = tintOf(value);
  return hsToHex(h, Math.max(s, 30), 62);
}

/** `#rrggbb` / `#rgb` → RGB 三元组。非法输入返回 null。 */
function parseHex(value: string): [number, number, number] | null {
  const match = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(value.trim());
  if (!match) return null;

  let hex = match[1];
  if (hex.length === 3) {
    hex = hex
      .split("")
      .map((char) => char + char)
      .join("");
  }
  return [
    parseInt(hex.slice(0, 2), 16),
    parseInt(hex.slice(2, 4), 16),
    parseInt(hex.slice(4, 6), 16),
  ];
}

/** RGB → 色相 + 饱和度（丢掉明度）。 */
function rgbToHs([r, g, b]: [number, number, number]): TintHs {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;

  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const delta = max - min;

  // 纯灰没有色相可言
  if (delta === 0) return { h: 0, s: 0 };

  const lightness = (max + min) / 2;
  const saturation = delta / (1 - Math.abs(2 * lightness - 1));

  let hue: number;
  if (max === rn) hue = ((gn - bn) / delta) % 6;
  else if (max === gn) hue = (bn - rn) / delta + 2;
  else hue = (rn - gn) / delta + 4;

  hue *= 60;
  if (hue < 0) hue += 360;

  return { h: Math.round(hue), s: Math.round(saturation * 100) };
}

/** HSL → `#rrggbb`。只用于给取色器配种子，不参与渲染。 */
function hsToHex(h: number, s: number, l: number): string {
  const sn = s / 100;
  const ln = l / 100;

  const c = (1 - Math.abs(2 * ln - 1)) * sn;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = ln - c / 2;

  const [r, g, b] =
    h < 60
      ? [c, x, 0]
      : h < 120
        ? [x, c, 0]
        : h < 180
          ? [0, c, x]
          : h < 240
            ? [0, x, c]
            : h < 300
              ? [x, 0, c]
              : [c, 0, x];

  const toHex = (channel: number) =>
    Math.round((channel + m) * 255)
      .toString(16)
      .padStart(2, "0");

  return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
}
