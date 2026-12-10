<script setup lang="ts">
import Icon from "./Icon.vue";
import type { DockSide, EdgeSnapshot, Settings } from "../types";

defineProps<{
  settings: Settings;
  edge: EdgeSnapshot;
  autoStartBusy: boolean;
}>();

const emit = defineEmits<{
  patch: [partial: Partial<Settings>];
  /** 贴到屏幕某一侧（会同时进入贴边模式）。 */
  dock: [side: DockSide];
  /** 贴边模式开关。 */
  dockToggle: [on: boolean];
  openDataDir: [];
  about: [];
  quit: [];
}>();
</script>

<template>
  <div class="menu" role="menu">
    <label class="row" :class="{ disabled: !edge.interactive }">
      <span class="label">贴边模式</span>
      <input
        type="checkbox"
        :checked="edge.docked"
        :disabled="!edge.interactive"
        @change="emit('dockToggle', ($event.target as HTMLInputElement).checked)"
      />
    </label>

    <label class="row" :class="{ disabled: !edge.interactive || !edge.docked }">
      <span class="label">自动隐藏</span>
      <input
        type="checkbox"
        :checked="settings.autoHide"
        :disabled="!edge.interactive || !edge.docked"
        @change="emit('patch', { autoHide: ($event.target as HTMLInputElement).checked })"
      />
    </label>

    <label class="row">
      <span class="label">窗口置顶</span>
      <input
        type="checkbox"
        :checked="settings.topMost"
        @change="emit('patch', { topMost: ($event.target as HTMLInputElement).checked })"
      />
    </label>

    <label class="row" :class="{ disabled: autoStartBusy }">
      <span class="label">开机自启</span>
      <input
        type="checkbox"
        :checked="settings.autoStart"
        :disabled="autoStartBusy"
        @change="emit('patch', { autoStart: ($event.target as HTMLInputElement).checked })"
      />
    </label>

    <div class="row static" :class="{ disabled: !edge.interactive }">
      <span class="label">停靠位置</span>
      <div class="segmented">
        <button
          :class="{ on: settings.dockSide === 'left' }"
          title="贴到屏幕左侧"
          @click="emit('dock', 'left')"
        >
          <Icon name="dockLeft" :size="13" />
        </button>
        <button
          :class="{ on: settings.dockSide === 'right' }"
          title="贴到屏幕右侧"
          @click="emit('dock', 'right')"
        >
          <Icon name="dockRight" :size="13" />
        </button>
      </div>
    </div>

    <div class="row static">
      <span class="label">主题</span>
      <div class="segmented">
        <button
          :class="{ on: settings.theme === 'dark' }"
          title="深色"
          @click="emit('patch', { theme: 'dark' })"
        >
          <Icon name="moon" :size="13" />
        </button>
        <button
          :class="{ on: settings.theme === 'light' }"
          title="浅色"
          @click="emit('patch', { theme: 'light' })"
        >
          <Icon name="sun" :size="13" />
        </button>
      </div>
    </div>

    <div class="sep" />

    <button class="row action" @click="emit('openDataDir')">
      <Icon name="folder" :size="13" />
      <span class="label">打开数据目录</span>
    </button>

    <button class="row action" @click="emit('about')">
      <Icon name="info" :size="13" />
      <span class="label">关于 EdgeNote</span>
    </button>

    <div class="sep" />

    <button class="row action danger" @click="emit('quit')">
      <Icon name="close" :size="13" />
      <span class="label">退出</span>
    </button>
  </div>
</template>

<style scoped>
.menu {
  position: absolute;
  top: 38px;
  right: 8px;
  z-index: 40;
  width: 194px;
  padding: 5px;
  border: 1px solid var(--border-strong);
  border-radius: 10px;
  background: var(--bg-panel);
  box-shadow: var(--shadow);
  animation: pop 0.12s var(--ease);
}

@keyframes pop {
  from {
    opacity: 0;
    transform: translateY(-4px) scale(0.98);
  }
}

.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  width: 100%;
  padding: 6px 8px;
  border-radius: 6px;
  font-size: 12.5px;
  color: var(--text);
  cursor: pointer;
}

.row.static {
  cursor: default;
}

.row:not(.static):hover {
  background: var(--bg-hover);
}

.row.disabled {
  opacity: 0.42;
  pointer-events: none;
}

.label {
  flex: 1;
  text-align: left;
}

.action {
  justify-content: flex-start;
  color: var(--text-sub);
}

.action:hover {
  color: var(--text);
}

.action.danger:hover {
  color: var(--danger);
}

input[type="checkbox"] {
  appearance: none;
  width: 28px;
  height: 16px;
  border-radius: 8px;
  background: var(--bg-active);
  border: 1px solid var(--border-strong);
  position: relative;
  cursor: pointer;
  transition: background 0.15s;
  flex: none;
}

input[type="checkbox"]::after {
  content: "";
  position: absolute;
  top: 1.5px;
  left: 2px;
  width: 11px;
  height: 11px;
  border-radius: 50%;
  background: var(--text-sub);
  transition: transform 0.15s var(--ease), background 0.15s;
}

input[type="checkbox"]:checked {
  background: var(--accent-soft);
  border-color: var(--accent);
}

input[type="checkbox"]:checked::after {
  transform: translateX(12px);
  background: var(--accent);
}

.segmented {
  display: flex;
  gap: 2px;
  padding: 2px;
  border-radius: 7px;
  background: var(--bg-active);
}

.segmented button {
  display: grid;
  place-items: center;
  width: 26px;
  height: 20px;
  border-radius: 5px;
  color: var(--text-hint);
  transition: background 0.12s, color 0.12s;
}

.segmented button.on {
  background: var(--bg-panel);
  color: var(--accent);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.2);
}

.sep {
  height: 1px;
  margin: 4px 6px;
  background: var(--border);
}
</style>
