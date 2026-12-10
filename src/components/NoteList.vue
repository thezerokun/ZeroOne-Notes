<script setup lang="ts">
import Icon from "./Icon.vue";
import { tintVars } from "../tint";
import type { Note } from "../types";

defineProps<{
  notes: Note[];
  currentId: string | null;
  keyword: string;
  total: number;
}>();

const emit = defineEmits<{
  select: [id: string];
  create: [];
  remove: [id: string];
  "update:keyword": [value: string];
}>();

/** 没有标题时退而取正文首行，仍然为空才显示占位。 */
function displayTitle(note: Note): string {
  const title = note.title.trim();
  if (title) return title;
  const firstLine = note.content.trim().split("\n")[0]?.trim() ?? "";
  return firstLine || "空白便签";
}

function displaySummary(note: Note): string {
  const body = note.content.trim();
  if (!body) return "暂无内容";
  const compact = body.replace(/\s+/g, " ").trim();
  return compact.length > 60 ? `${compact.slice(0, 60)}…` : compact;
}

function relativeTime(ts: number): string {
  const diff = Date.now() - ts;
  if (diff < 60_000) return "刚刚";
  const minutes = Math.floor(diff / 60_000);
  if (minutes < 60) return `${minutes} 分钟前`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} 小时前`;
  const days = Math.floor(hours / 24);
  if (days < 30) return `${days} 天前`;
  const d = new Date(ts);
  return `${d.getMonth() + 1}/${d.getDate()}`;
}
</script>

<template>
  <section class="list">
    <div class="search">
      <Icon name="search" :size="13" />
      <input
        :value="keyword"
        type="text"
        placeholder="搜索便签…"
        spellcheck="false"
        @input="emit('update:keyword', ($event.target as HTMLInputElement).value)"
      />
      <button v-if="keyword" class="clear" title="清空" @click="emit('update:keyword', '')">
        <Icon name="close" :size="11" />
      </button>
    </div>

    <div class="scroll">
      <button
        v-for="note in notes"
        :key="note.id"
        class="item tint"
        :class="{ active: note.id === currentId }"
        :style="tintVars(note.color)"
        @click="emit('select', note.id)"
      >
        <span class="dot" />
        <span class="body">
          <span class="row">
            <span class="name">{{ displayTitle(note) }}</span>
            <span class="time">{{ relativeTime(note.updatedAt) }}</span>
          </span>
          <span class="summary">{{ displaySummary(note) }}</span>
        </span>
        <span
          class="kill"
          role="button"
          title="删除"
          @click.stop="emit('remove', note.id)"
        >
          <Icon name="trash" :size="12" />
        </span>
      </button>

      <p v-if="notes.length === 0" class="empty">
        {{ total === 0 ? "还没有便签" : "没有匹配的便签" }}
      </p>
    </div>

    <button class="create" @click="emit('create')">
      <Icon name="plus" :size="13" />
      <span>新建便签</span>
    </button>
  </section>
</template>

<style scoped>
.list {
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-bottom: 1px solid var(--border);
  background: var(--bg-raised);
}

.search {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 7px 10px;
  border-bottom: 1px solid var(--border);
  color: var(--text-hint);
}

.search input {
  flex: 1;
  min-width: 0;
  color: var(--text);
  font-size: 12.5px;
}

.search input::placeholder {
  color: var(--text-hint);
}

.clear {
  display: grid;
  place-items: center;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  color: var(--text-hint);
}

.clear:hover {
  background: var(--bg-hover);
  color: var(--text);
}

.scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 4px;
}

.item {
  position: relative;
  display: flex;
  align-items: flex-start;
  gap: 8px;
  width: 100%;
  padding: 7px 9px;
  border-radius: 8px;
  text-align: left;
  transition: background 0.12s var(--ease);
}

.item:hover {
  background: var(--bg-hover);
}

.item.active {
  background: var(--accent-soft);
}

.dot {
  flex: none;
  width: 7px;
  height: 7px;
  margin-top: 5px;
  border-radius: 50%;
  background: var(--note-bd);
  box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.15);
}

.body {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.row {
  display: flex;
  align-items: baseline;
  gap: 6px;
}

.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12.5px;
}

.time {
  flex: none;
  font-size: 10.5px;
  color: var(--text-hint);
}

.summary {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
  color: var(--text-sub);
}

.kill {
  display: grid;
  place-items: center;
  width: 20px;
  height: 20px;
  border-radius: 5px;
  color: var(--text-hint);
  opacity: 0;
  transition: opacity 0.12s, background 0.12s, color 0.12s;
}

.item:hover .kill {
  opacity: 1;
}

.kill:hover {
  background: var(--bg-active);
  color: var(--danger);
}

.empty {
  padding: 22px 0;
  text-align: center;
  font-size: 12px;
  color: var(--text-hint);
}

.create {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 10px;
  border-top: 1px solid var(--border);
  font-size: 12.5px;
  color: var(--text-sub);
  transition: background 0.12s, color 0.12s;
}

.create:hover {
  background: var(--bg-hover);
  color: var(--accent);
}
</style>
