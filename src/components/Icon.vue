<script setup lang="ts">
/**
 * 内联 SVG 图标集。
 *
 * 刻意不引图标库：整个前端只有十来个图标，引一个库要多几百 KB，
 * 跟「产物体积小」这个卖点是冲突的。
 */
const PATHS: Record<string, string> = {
  plus: "M8 3.5v9M3.5 8h9",
  list: "M3 4.5h10M3 8h10M3 11.5h10",
  pin: "M8 13V4M4.5 7.5L8 4l3.5 3.5M3.5 14h9",
  more: "M3.5 8h.01M8 8h.01M12.5 8h.01",
  collapse: "M10 3.5L5.5 8l4.5 4.5",
  close: "M4 4l8 8M12 4l-8 8",
  search: "M7 12a5 5 0 100-10 5 5 0 000 10zM10.6 10.6L14 14",
  trash: "M4 5h8M6.5 5V3.5h3V5M5.2 5l.5 8.5h4.6L10.8 5",
  check: "M3.5 8.5l3 3 6-6.5",
  folder: "M2.5 5.5h4l1.2 1.5h5.8v6h-11z",
  info: "M8 7.5v4M8 4.8h.01M8 14.5a6.5 6.5 0 100-13 6.5 6.5 0 000 13z",
  sun: "M8 11a3 3 0 100-6 3 3 0 000 6zM8 1.5v1.5M8 13v1.5M1.5 8H3M13 8h1.5M3.4 3.4l1 1M11.6 11.6l1 1M12.6 3.4l-1 1M4.4 11.6l-1 1",
  moon: "M13 9.5A5.5 5.5 0 016.5 3a5.5 5.5 0 106.5 6.5z",
  dockLeft: "M2.5 3.5h11v9h-11zM6 3.5v9",
  dockRight: "M2.5 3.5h11v9h-11zM10 3.5v9",
  magnet: "M4.5 12.6V7.5a3.5 3.5 0 017 0v5.1M3.2 12.6h2.6M10.2 12.6h2.6",
};

defineProps<{
  name: string;
  size?: number;
}>();
</script>

<template>
  <svg
    class="icon"
    :width="size ?? 14"
    :height="size ?? 14"
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.5"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path :d="PATHS[name] ?? ''" />
  </svg>
</template>

<style scoped>
.icon {
  display: block;
  flex: none;
}
</style>
