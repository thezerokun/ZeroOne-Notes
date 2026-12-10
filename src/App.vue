<script setup lang="ts">
/**
 * 应用外壳。负责：
 * 1. 首屏拉取数据、订阅贴边状态与托盘事件
 * 2. 便签的增删改查与防抖落盘
 * 3. 自定义标题栏的拖动 / 双击居中，以及拖动结束后的贴边判定
 *
 * 窗口本身是 transparent + 无边框的，视觉全部由这里的一层 CSS 负责。
 */

import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";

import type { UnlistenFn } from "@tauri-apps/api/event";
import {
  disable as disableAutostart,
  enable as enableAutostart,
  isEnabled as isAutostartEnabled,
} from "@tauri-apps/plugin-autostart";

import { api, events } from "./api";
import AppMenu from "./components/AppMenu.vue";
import Icon from "./components/Icon.vue";
import NoteList from "./components/NoteList.vue";
import { isPreset, seedFor, tintOf, tintVars } from "./tint";
import { PRESETS, type DockSide, type EdgeSnapshot, type Note, type Settings } from "./types";

// ───────────────────────────── 状态 ─────────────────────────────

const notes = ref<Note[]>([]);
const settings = ref<Settings>(blankSettings());
const collapsed = ref(false);
/** 是否处于贴边模式。false 时窗口就是个普通窗口。 */
const docked = ref(false);
const dockRight = ref(true);
const edgeInteractive = ref(true);

const platform = ref("");
const version = ref("");
const dataDir = ref("");

const currentId = ref<string | null>(null);
const keyword = ref("");
const menuOpen = ref(false);
const aboutOpen = ref(false);
const autoStartBusy = ref(false);
const dirty = ref(false);
const editorRef = ref<HTMLTextAreaElement | null>(null);

/** 待确认删除的便签 id。非 null 表示确认框开着。 */
const pendingDelete = ref<string | null>(null);
/** 确认框按钮是否已「上膛」，见 requestDelete 里的注释。 */
const confirmArmed = ref(false);
const cancelBtnRef = ref<HTMLButtonElement | null>(null);

/** 刚删掉的便签，供「撤销」还原。 */
const lastDeleted = ref<{ note: Note; index: number; seedId?: string } | null>(null);

const unlisteners: UnlistenFn[] = [];
let saveTimer: number | undefined;
let armTimer: number | undefined;
let undoTimer: number | undefined;

/** 撤销窗口期。太短来不及后悔，太长会让人以为删除没生效。 */
const UNDO_MS = 6000;

function blankSettings(): Settings {
  return {
    docked: false,
    dockSide: "right",
    autoHide: true,
    autoStart: false,
    topMost: false,
    showList: false,
    width: 338,
    height: 560,
    left: null,
    top: null,
    lastNoteId: null,
    startCollapsed: false,
    theme: "dark",
  };
}

// ───────────────────────────── 派生 ─────────────────────────────

const current = computed(
  () => notes.value.find((note) => note.id === currentId.value) ?? null,
);

const filtered = computed(() => {
  const query = keyword.value.trim().toLowerCase();
  if (!query) return notes.value;
  return notes.value.filter(
    (note) =>
      note.title.toLowerCase().includes(query) ||
      note.content.toLowerCase().includes(query),
  );
});

const title = computed({
  get: () => current.value?.title ?? "",
  set: (value: string) => {
    const note = current.value;
    if (!note) return;
    note.title = value;
    note.updatedAt = Date.now();
    scheduleSave();
  },
});

const content = computed({
  get: () => current.value?.content ?? "",
  set: (value: string) => {
    const note = current.value;
    if (!note) return;
    note.content = value;
    note.updatedAt = Date.now();
    scheduleSave();
  },
});

/**
 * 当前便签的色相 / 饱和度，挂到 `.shell` 上。
 *
 * 之所以挂在外壳而不是编辑器上：把手（.handle）是外壳的兄弟节点，
 * CSS 变量只能向下继承 —— 挂外壳一层，把手、编辑器、状态栏的色块
 * 就都能读到同一份颜色，不必在 JS 里算两遍色值再各自塞一遍。
 */
const shellTint = computed(() => tintVars(current.value?.color));

/** 当前便签用的是自定义色（不是任何一个预设）。 */
const customActive = computed(() => {
  const color = current.value?.color;
  return !!color && !isPreset(color);
});

/** 取色器的起始色：已经是自定义色就原样用，否则按当前色相配一个亮的。 */
const customSeed = computed(() => seedFor(current.value?.color));

/**
 * 自定义色块选中时，把彩虹环换成「真正生效的那个颜色」，
 * 否则用户看不出自己挑的是什么色。（未选中时保持彩虹环，暗示「可以自选」。）
 */
const customSwatchStyle = computed(() => {
  if (!customActive.value) return undefined;
  const { h, s } = tintOf(current.value?.color);
  return { background: `hsl(${h} ${s}% var(--note-l-bd))` };
});

/** 确认框里要展示的那张便签。 */
const pendingNote = computed(
  () => notes.value.find((note) => note.id === pendingDelete.value) ?? null,
);

// ───────────────────────────── 持久化 ─────────────────────────────

/** 输入时防抖落盘：连续敲字期间不会每次都写文件。 */
function scheduleSave() {
  dirty.value = true;
  if (saveTimer !== undefined) window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(() => {
    saveTimer = undefined;
    void writeNotes();
  }, 700);
}

async function writeNotes() {
  try {
    await api.saveNotes(notes.value);
    dirty.value = false;
  } catch (err) {
    console.error("保存便签失败", err);
  }
}

/** 立即落盘（切换便签、收起、退出前调用）。 */
async function flushSave() {
  if (saveTimer !== undefined) {
    window.clearTimeout(saveTimer);
    saveTimer = undefined;
  }
  await writeNotes();
}

async function persistSettings() {
  try {
    await api.saveSettings(settings.value);
  } catch (err) {
    console.error("保存设置失败", err);
  }
}

// ───────────────────────────── 设置 ─────────────────────────────

/**
 * 改设置并落盘。
 *
 * ⚠️ `docked` / `dockSide` **不要**走这里 —— 它们必须由 dock / undock 命令改，
 * 因为后端要同时挪窗口。只改本地字段的话，后端会把它当成过期值丢掉。
 */
async function patchSettings(partial: Partial<Settings>) {
  Object.assign(settings.value, partial);

  if (partial.theme) {
    document.documentElement.dataset.theme = partial.theme;
    localStorage.setItem("zeroone.theme", partial.theme);
  }

  await persistSettings();
}

/** 菜单里的开关统一走这里：开机自启需要真的调系统，不能只改本地字段。 */
async function onPatch(partial: Partial<Settings>) {
  if (partial.autoStart !== undefined) {
    await toggleAutoStart(partial.autoStart);
    return;
  }
  await patchSettings(partial);
}

async function toggleAutoStart(want: boolean) {
  autoStartBusy.value = true;
  try {
    if (want) {
      await enableAutostart();
    } else {
      await disableAutostart();
    }
    settings.value.autoStart = want;
    await persistSettings();
  } catch (err) {
    console.error("开机自启设置失败", err);
    // 回读真实状态，避免 UI 与系统不一致
    settings.value.autoStart = await isAutostartEnabled().catch(() => false);
  } finally {
    autoStartBusy.value = false;
  }
}

async function toggleList() {
  await patchSettings({ showList: !settings.value.showList });
}

async function toggleTopMost() {
  await patchSettings({ topMost: !settings.value.topMost });
}

/** 换配色。`color` 是预设 id 或 `#rrggbb` —— 后端只当字符串存，前端负责解释。 */
async function setColor(color: string) {
  const note = current.value;
  if (!note) return;
  note.color = color;
  note.updatedAt = Date.now();
  scheduleSave();
}

/** 系统取色器选完了。 */
function onCustomPick(event: Event) {
  const value = (event.target as HTMLInputElement).value;
  if (value) void setColor(value.toLowerCase());
}

// ───────────────────────────── 便签操作 ─────────────────────────────

function makeNote(color: string): Note {
  const now = Date.now();
  return {
    id: `${now.toString(16)}${Math.floor(Math.random() * 0xffff).toString(16)}`,
    title: "",
    content: "",
    color,
    createdAt: now,
    updatedAt: now,
  };
}

async function selectNote(id: string) {
  if (currentId.value === id) return;
  await flushSave();
  currentId.value = id;
  settings.value.lastNoteId = id;
  void persistSettings();
}

async function createNote() {
  await flushSave();

  const note = makeNote(current.value?.color ?? "yellow");
  notes.value.unshift(note);
  settings.value.showList = true;
  keyword.value = "";
  currentId.value = note.id;
  settings.value.lastNoteId = note.id;

  await api.saveNotes(notes.value);
  void persistSettings();

  await nextTick();
  editorRef.value?.focus();
}

// ───────────────────────────── 删除 ─────────────────────────────

/**
 * 便签的可读名称：标题 → 正文首行 → 占位。
 *
 * 和 NoteList 里的 displayTitle 是同一套规则 —— 确认框和列表必须显示
 * 同一个名字，否则用户没法确认自己删的是哪一条。
 */
function noteName(note: Note): string {
  return (
    note.title.trim() ||
    note.content.trim().split("\n")[0]?.trim() ||
    "空白便签"
  );
}

/** 确认框里的一句话摘要，用来区分同名便签。 */
function noteSummary(note: Note): string {
  const body = note.content.trim().replace(/\s+/g, " ");
  if (!body) return "（无正文）";
  return body.length > 44 ? `${body.slice(0, 44)}…` : body;
}

/**
 * 请求删除：先开确认框，不直接动数据。
 *
 * 为什么不用 `window.confirm()`：WebView2 弹的是系统对话框，标题栏写着
 * `tauri://localhost`，和这个无边框便签的外观完全割裂；它还会阻塞渲染线程，
 * 让贴边缓动停住。自绘弹窗能把便签的色点 / 标题 / 摘要一起摆出来，
 * 用户才能真正确认「删的是这一条」。
 */
async function requestDelete(id: string) {
  if (!notes.value.some((note) => note.id === id)) return;
  if (pendingDelete.value !== null) return;

  // 弹窗开着时鼠标必然会离开窗口（用户要点按钮之外的地方思考），
  // 不冻结自动收起的话，贴边模式下窗口会在用户犹豫的时候缩走。
  await api.pauseAutoHide();

  pendingDelete.value = id;

  // 「上膛」延时：确认框是从被点的垃圾桶附近冒出来的，手指还在原位，
  // 连点第二下很容易正好落在确认按钮上 —— 那正好绕过这道闸。
  // 这段时间里 confirmDelete 直接返回，视觉上按钮照常（不做 disabled，
  // 免得灰一下反而像故障）。
  confirmArmed.value = false;
  if (armTimer !== undefined) window.clearTimeout(armTimer);
  armTimer = window.setTimeout(() => {
    armTimer = undefined;
    confirmArmed.value = true;
  }, 250);

  // 焦点给「取消」：手滑按空格 / 回车的代价是「什么都没发生」。
  // 想删就 Tab 到删除按钮（焦点即激活，语义一致，不做反直觉的映射）。
  await nextTick();
  cancelBtnRef.value?.focus();
}

/** 关掉确认框，什么都不做。 */
async function cancelDelete() {
  if (pendingDelete.value === null) return;

  pendingDelete.value = null;
  confirmArmed.value = false;
  if (armTimer !== undefined) {
    window.clearTimeout(armTimer);
    armTimer = undefined;
  }

  await api.resumeAutoHide();
  editorRef.value?.focus();
}

/** 确认删除。 */
async function confirmDelete() {
  if (!confirmArmed.value) return;

  const id = pendingDelete.value;
  if (id === null) return;

  const index = notes.value.findIndex((note) => note.id === id);
  if (index < 0) {
    await cancelDelete();
    return;
  }

  pendingDelete.value = null;
  confirmArmed.value = false;
  if (armTimer !== undefined) {
    window.clearTimeout(armTimer);
    armTimer = undefined;
  }

  // 记下被删的那条所在的真实下标（不是 filtered 里的），
  // 撤销时按原位置插回去，列表顺序不会乱。
  const [removed] = notes.value.splice(index, 1);

  // 删空了就补一张空白便签 —— 编辑器总得有个东西可写。
  // 记下它的 id，撤销时才知道该把这张「顺手补的」收回去。
  let seedId: string | undefined;
  if (notes.value.length === 0) {
    const seed = makeNote("yellow");
    notes.value.push(seed);
    seedId = seed.id;
  }

  const next = notes.value[Math.min(index, notes.value.length - 1)];
  if (next) {
    currentId.value = next.id;
    settings.value.lastNoteId = next.id;
  }

  await api.saveNotes(notes.value);
  void persistSettings();
  await api.resumeAutoHide();

  lastDeleted.value = { note: removed, index, seedId };
  if (undoTimer !== undefined) window.clearTimeout(undoTimer);
  undoTimer = window.setTimeout(() => {
    undoTimer = undefined;
    lastDeleted.value = null;
  }, UNDO_MS);

  await nextTick();
  editorRef.value?.focus();
}

/** 把刚才删掉的那条放回去。 */
async function undoDelete() {
  const snap = lastDeleted.value;
  if (!snap) return;

  lastDeleted.value = null;
  if (undoTimer !== undefined) {
    window.clearTimeout(undoTimer);
    undoTimer = undefined;
  }

  // 收回删除时自动补的空白便签，否则撤销后会多出一条空的
  if (snap.seedId) {
    const seedIndex = notes.value.findIndex((note) => note.id === snap.seedId);
    if (seedIndex >= 0) notes.value.splice(seedIndex, 1);
  }

  notes.value.splice(Math.min(snap.index, notes.value.length), 0, snap.note);

  currentId.value = snap.note.id;
  settings.value.lastNoteId = snap.note.id;

  await api.saveNotes(notes.value);
  void persistSettings();

  await nextTick();
  editorRef.value?.focus();
}

async function openDataDir() {
  menuOpen.value = false;
  await api.resumeAutoHide();
  try {
    await api.openDataDir();
  } catch (err) {
    console.error("打开数据目录失败", err);
  }
}

// ───────────────────────────── 窗口交互 ─────────────────────────────

/**
 * 把后端给的贴边快照同步到本地状态。
 *
 * 贴边开关与停靠侧的唯一真相在后端（是它读 Win32 工作区、搬窗口），
 * 所以这里只做「照抄」，不在前端做任何推断。
 */
function applyEdge(snapshot: EdgeSnapshot) {
  // collapsed 只在贴边模式下才有意义：普通窗口不会被吸到屏幕外，也没有「收起」
  collapsed.value = snapshot.docked && snapshot.collapsed;
  docked.value = snapshot.docked;
  dockRight.value = snapshot.dockRight;

  settings.value.docked = snapshot.docked;
  settings.value.dockSide = snapshot.dockRight ? "right" : "left";
}

/** 贴边状态变化（收放、拖动落点判定、换边）都会走到这里。 */
function onEdgeState(snapshot: EdgeSnapshot) {
  applyEdge(snapshot);
}

/**
 * 拖动窗口。
 *
 * 这里只负责把拖动甩给系统；**松手后是吸附到屏幕边缘还是保持普通窗口，
 * 完全由后端判定**，结果通过 `edge:state` 事件回来（走的也是 onEdgeState）。
 *
 * 所以这个函数没有「拖动结束之后」的代码 —— 不能有。`start_drag` 是立即返回的，
 * 写在这后面的任何东西都会在用户还没开始拖的时候就跑掉。
 */
async function beginDrag() {
  try {
    await api.startDrag();
  } catch (err) {
    console.error("拖动失败", err);
  }
}

/** 吸附到屏幕某一侧。 */
async function dockTo(side: DockSide) {
  try {
    applyEdge(await api.dock(side));
  } catch (err) {
    console.error("贴边失败", err);
  }
}

/** 脱离屏幕边缘，变回普通窗口。 */
async function undock() {
  try {
    applyEdge(await api.undock());
  } catch (err) {
    console.error("脱离边缘失败", err);
  }
}

/** 菜单里的「贴边模式」开关。 */
async function onDockToggle(on: boolean) {
  // 先关菜单：不关的话菜单会跟着窗口一起滑到边缘，用户看不到吸附效果
  await closeMenu();
  if (on) await dockTo(settings.value.dockSide);
  else await undock();
}

/** 菜单里点「停靠位置」：直接吸到那一侧。 */
async function onDockSide(side: DockSide) {
  await closeMenu();
  await dockTo(side);
}

function onTitleMouseDown(event: MouseEvent) {
  const target = event.target as HTMLElement | null;
  // 标题框和按钮上按下不该触发窗口拖动
  if (target?.closest("button, input, textarea")) return;
  void beginDrag();
}

/** 双击标题栏：在所在显示器上垂直居中（后端按「排除任务栏」的区域算）。 */
async function onTitleDoubleClick() {
  try {
    await api.centerVertically();
  } catch (err) {
    console.error("垂直居中失败", err);
  }
}

async function onHandleMouseDown() {
  // 缩到边缘时窗口主体在屏幕外，先唤回来再谈拖动
  if (docked.value && collapsed.value) {
    await api.reveal();
    collapsed.value = false;
    return;
  }
  await beginDrag();
}

async function collapse() {
  await flushSave();
  await api.collapseNow();
}

async function quit() {
  await flushSave();
  await api.quit();
}

// ───────────────────────────── 菜单 / 关于 ─────────────────────────────

async function openMenu() {
  menuOpen.value = true;
  await api.pauseAutoHide();
}

async function closeMenu() {
  if (!menuOpen.value) return;
  menuOpen.value = false;
  await api.resumeAutoHide();
}

/** 从菜单切到「关于」：保持暂停状态，交给 closeAbout 收尾。 */
function showAbout() {
  menuOpen.value = false;
  aboutOpen.value = true;
}

async function closeAbout() {
  if (!aboutOpen.value) return;
  aboutOpen.value = false;
  await api.resumeAutoHide();
}

// ───────────────────────────── 键盘 ─────────────────────────────

function onKeyDown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    // 从最上层的浮层开始关
    if (pendingDelete.value !== null) void cancelDelete();
    else if (aboutOpen.value) void closeAbout();
    else if (menuOpen.value) void closeMenu();
    return;
  }

  // 确认框开着时，底下的快捷键一律不响应 ——
  // 否则用户按 Ctrl+N 会在弹窗背后凭空建出一条便签。
  if (pendingDelete.value !== null) return;

  const mod = event.ctrlKey || event.metaKey;
  if (!mod) return;

  if (event.key.toLowerCase() === "n") {
    event.preventDefault();
    void createNote();
  } else if (event.key === "Enter") {
    event.preventDefault();
    void flushSave();
  }
}

// ───────────────────────────── 生命周期 ─────────────────────────────

onMounted(async () => {
  window.addEventListener("keydown", onKeyDown);

  try {
    const data = await api.bootstrap();

    notes.value = data.notes;
    settings.value = data.settings;
    applyEdge(data.edge);
    edgeInteractive.value = data.edge.interactive;
    platform.value = data.platform;
    version.value = data.version;
    dataDir.value = data.dataDir;

    document.documentElement.dataset.theme = data.settings.theme;

    const last = data.settings.lastNoteId;
    currentId.value =
      last && data.notes.some((note) => note.id === last)
        ? last
        : (data.notes[0]?.id ?? null);

    settings.value.autoStart = await isAutostartEnabled().catch(() => false);
  } catch (err) {
    console.error("初始化失败", err);
  }

  // 打开即可写：数据拉完后直接把焦点交给编辑器，不用再点一下
  await nextTick();
  editorRef.value?.focus();

  unlisteners.push(await events.onEdgeState(onEdgeState));
  unlisteners.push(
    await events.onTrayNewNote(() => {
      void createNote();
    }),
  );
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeyDown);
  unlisteners.forEach((unlisten) => unlisten());
  if (armTimer !== undefined) window.clearTimeout(armTimer);
  if (undoTimer !== undefined) window.clearTimeout(undoTimer);
});
</script>

<template>
  <!-- .tint 挂在外壳上：便签颜色只需声明一次，把手 / 编辑器 / 状态栏的色块
       都从这里继承 --note-bg / --note-bd，不必各自算一遍 -->
  <div
    class="shell tint"
    :class="dockRight ? 'dock-right' : 'dock-left'"
    :style="shellTint"
  >
    <!-- 侧边把手：只在贴边模式下露面。
         普通窗口请用标题栏拖动，把手在这里既没用又碍眼。
         展开时拖动它换边，收起时点一下唤出。
         颜色直接继承外壳的 --note-bd，见 .handle 样式。 -->
    <div v-show="docked" class="handle" @mousedown="onHandleMouseDown" />

    <div class="panel">
      <header
        class="titlebar"
        @mousedown="onTitleMouseDown"
        @dblclick="onTitleDoubleClick"
      >
        <input
          v-model="title"
          class="title-input"
          placeholder="标题"
          spellcheck="false"
        />

        <div class="tools">
          <button class="tool" title="新建便签 (Ctrl+N)" @click="createNote">
            <Icon name="plus" />
          </button>
          <button
            class="tool"
            :class="{ on: settings.showList }"
            title="便签列表"
            @click="toggleList"
          >
            <Icon name="list" />
          </button>
          <button
            class="tool"
            :class="{ on: settings.topMost }"
            title="窗口置顶"
            @click="toggleTopMost"
          >
            <Icon name="pin" />
          </button>
          <button class="tool" :class="{ on: menuOpen }" title="菜单" @click="openMenu">
            <Icon name="more" />
          </button>
          <button
            class="tool"
            :class="{ on: docked }"
            :disabled="!edgeInteractive"
            :title="docked ? '已贴边（拖离屏幕边缘即可取消）' : '贴到屏幕边缘'"
            @click="onDockToggle(!docked)"
          >
            <Icon name="magnet" />
          </button>
          <button
            class="tool"
            :title="docked ? '缩到屏幕边缘' : '隐藏到托盘'"
            @click="collapse"
          >
            <Icon name="collapse" :size="13" />
          </button>
          <button class="tool danger" title="退出" @click="quit">
            <Icon name="close" />
          </button>
        </div>
      </header>

      <NoteList
        v-if="settings.showList"
        v-model:keyword="keyword"
        :notes="filtered"
        :current-id="currentId"
        :total="notes.length"
        @select="selectNote"
        @create="createNote"
        @remove="requestDelete"
      />

      <!-- 底色由外壳的 --note-bg 继承而来，这里不再自己声明颜色 -->
      <section class="editor">
        <textarea
          ref="editorRef"
          v-model="content"
          class="body"
          placeholder="写点什么…"
          spellcheck="false"
        />
      </section>

      <footer class="statusbar">
        <div class="colors">
          <button
            v-for="preset in PRESETS"
            :key="preset.id"
            class="swatch tint"
            :class="{ on: current?.color === preset.id }"
            :style="tintVars(preset.id)"
            :title="preset.label"
            @click="setColor(preset.id)"
          />

          <!-- 自定义色。
               用 label 包住原生取色器，点它就能弹系统调色板 —— 不只是色轮，
               还能直接从屏幕任意位置吸取像素。
               不自己画拾色器：原生那个功能更全，也是用户熟悉的样子。 -->
          <label
            class="swatch custom"
            :class="{ on: customActive }"
            :style="customSwatchStyle"
            :title="customActive ? `自定义：${current?.color ?? ''}` : '自定义颜色'"
          >
            <input type="color" :value="customSeed" @input="onCustomPick" />
          </label>
        </div>
        <span class="meta">
          <span v-if="dirty" class="saving" title="正在保存" />
          {{ content.length }} 字
        </span>
      </footer>
    </div>

    <!-- 菜单遮罩：点空白处关闭 -->
    <div v-if="menuOpen" class="overlay" @mousedown="closeMenu" />
    <AppMenu
      v-if="menuOpen"
      :settings="settings"
      :edge="{ collapsed, docked, dockRight, interactive: edgeInteractive }"
      :auto-start-busy="autoStartBusy"
      @patch="onPatch"
      @dock="onDockSide"
      @dock-toggle="onDockToggle"
      @open-data-dir="openDataDir"
      @about="showAbout"
      @quit="quit"
    />

    <div v-if="aboutOpen" class="modal-overlay" @mousedown="closeAbout">
      <div class="modal" @mousedown.stop>
        <h2>零一便签</h2>
        <p class="version">v{{ version }}</p>

        <dl>
          <dt>便签数量</dt>
          <dd>{{ notes.length }}</dd>
          <dt>窗口模式</dt>
          <dd>{{ docked ? "已贴边" : "普通窗口" }}</dd>
          <dt>窗口后端</dt>
          <dd>{{ platform }}</dd>
          <dt>数据目录</dt>
          <dd class="path">{{ dataDir }}</dd>
        </dl>

        <ul class="tips">
          <li>把窗口拖到屏幕左 / 右边缘，就会吸附成贴边便签</li>
          <li>吸附后：鼠标移开会缩到边缘，靠近自动滑出</li>
          <li>从边缘拖开、或点标题栏的磁铁按钮，即恢复普通窗口</li>
          <li>Ctrl+N 新建，Ctrl+Enter 立即保存</li>
          <li>再次双击 exe 可以把隐藏的便签唤出来</li>
        </ul>

        <button class="ok" @click="closeAbout">知道了</button>
      </div>
    </div>

    <!-- 删除确认。
         不用 window.confirm()：那是 WebView2 的系统对话框，标题栏写着
         tauri://localhost，和这个无边框便签完全不搭，还会阻塞渲染线程。
         自绘的把便签色点 / 标题 / 摘要一起摆出来，用户能确认删的是哪一条。 -->
    <div v-if="pendingDelete" class="modal-overlay" @mousedown="cancelDelete">
      <div class="modal confirm" @mousedown.stop>
        <div class="confirm-head">
          <span class="confirm-icon"><Icon name="trash" :size="13" /></span>
          <h2>删除这张便签？</h2>
        </div>

        <!-- 用便签自己的颜色打底，一眼认出是哪条 -->
        <div
          v-if="pendingNote"
          class="peek tint"
          :style="tintVars(pendingNote.color)"
        >
          <span class="peek-dot" />
          <span class="peek-body">
            <span class="peek-name">{{ noteName(pendingNote) }}</span>
            <span class="peek-text">{{ noteSummary(pendingNote) }}</span>
          </span>
        </div>

        <p class="confirm-hint">
          删除后的 <b>{{ UNDO_MS / 1000 }} 秒</b>内可以撤销。
        </p>

        <div class="confirm-actions">
          <button ref="cancelBtnRef" class="btn" @click="cancelDelete">取消</button>
          <button class="btn danger" @click="confirmDelete">删除</button>
        </div>
      </div>
    </div>

    <!-- 撤销条。只在刚删完的几秒内出现，位置压在状态栏上方 -->
    <Transition name="toast">
      <div v-if="lastDeleted" class="toast">
        <span class="toast-text">已删除「{{ noteName(lastDeleted.note) }}」</span>
        <button class="toast-undo" @click="undoDelete">撤销</button>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.shell {
  position: relative;
  display: flex;
  width: 100%;
  height: 100%;
  overflow: hidden;
}

/* 把手永远朝屏幕内侧 —— 也就是收起后留在屏幕上的那一条。
   贴右边缘( dock-right )：窗口左端朝内 → 把手在左，用 row
   贴左边缘( dock-left )：窗口右端朝内 → 把手在右，用 row-reverse
   写反了会把把手甩到屏幕外，收起后整条彩边都看不见。 */
.shell.dock-right {
  flex-direction: row;
}
.shell.dock-left {
  flex-direction: row-reverse;
}

.handle {
  flex: none;
  width: var(--handle-width);
  /* 颜色继承外壳的 .tint，不在这里算色值 */
  background: var(--note-bd);
  cursor: grab;
  transition: opacity 0.15s;
  opacity: 0.72;
}

.handle:hover {
  opacity: 1;
}

.handle:active {
  cursor: grabbing;
}

.panel {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  margin: 0;
  border-radius: var(--panel-radius);
  background: var(--bg);
  border: 1px solid var(--border);
  box-shadow: var(--shadow);
  overflow: hidden;
}

.titlebar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 8px 8px 10px;
  border-bottom: 1px solid var(--border);
  cursor: grab;
}

.titlebar:active {
  cursor: grabbing;
}

.title-input {
  flex: 1;
  min-width: 0;
  font-size: 13.5px;
  font-weight: 500;
}

.title-input::placeholder {
  color: var(--text-hint);
  font-weight: 400;
}

.tools {
  display: flex;
  gap: 1px;
  flex: none;
}

.tool {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  border-radius: 6px;
  color: var(--text-hint);
  transition: background 0.12s, color 0.12s;
}

.tool:hover {
  background: var(--bg-hover);
  color: var(--text);
}

.tool.on {
  color: var(--accent);
  background: var(--accent-soft);
}

.tool.danger:hover {
  color: var(--danger);
  background: var(--bg-hover);
}

.tool:disabled {
  opacity: 0.32;
  pointer-events: none;
}

.editor {
  flex: 1;
  min-height: 0;
  display: flex;
  padding: 10px 12px;
  background: var(--note-bg, var(--bg));
  transition: background 0.2s;
}

.body {
  flex: 1;
  min-height: 0;
  font-size: 13.5px;
  line-height: 1.75;
}

.body::placeholder {
  color: var(--text-hint);
}

.statusbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 10px;
  border-top: 1px solid var(--border);
}

.colors {
  display: flex;
  gap: 5px;
}

.swatch {
  width: 13px;
  height: 13px;
  border-radius: 50%;
  background: var(--note-bd);
  box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.12);
  transition: transform 0.12s var(--ease), box-shadow 0.12s;
}

.swatch:hover {
  transform: scale(1.18);
}

/* 自定义色块：彩虹环暗示「这里可以自选」；
   选中后由内联 style 覆盖成真正生效的颜色，否则用户看不出自己挑了啥。 */
.swatch.custom {
  position: relative;
  overflow: hidden;
  background: conic-gradient(
    from 0deg,
    #f87171,
    #fbbf24,
    #a3e635,
    #34d399,
    #22d3ee,
    #60a5fa,
    #a78bfa,
    #f472b6,
    #f87171
  );
  box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.18);
}

/* 原生取色器铺满整块并透明化。
   注意别用 display:none —— 那样 label 就点不动它了。 */
.swatch.custom input {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  padding: 0;
  border: none;
  background: none;
  opacity: 0;
  cursor: pointer;
}

.swatch.on {
  box-shadow:
    0 0 0 2px var(--bg),
    0 0 0 3.5px var(--accent);
}

.meta {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: 11px;
  color: var(--text-hint);
}

.saving {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--accent);
  animation: pulse 1s ease-in-out infinite;
}

@keyframes pulse {
  50% {
    opacity: 0.3;
  }
}

.overlay {
  position: absolute;
  inset: 0;
  z-index: 39;
}

.modal-overlay {
  position: absolute;
  inset: 0;
  z-index: 50;
  display: grid;
  place-items: center;
  padding: 16px;
  background: rgba(0, 0, 0, 0.42);
  animation: fade 0.12s ease-out;
}

@keyframes fade {
  from {
    opacity: 0;
  }
}

.modal {
  width: 100%;
  max-width: 290px;
  padding: 16px;
  border: 1px solid var(--border-strong);
  border-radius: 12px;
  background: var(--bg-panel);
  box-shadow: var(--shadow);
}

.modal h2 {
  font-size: 15px;
  font-weight: 500;
}

.modal .version {
  margin-top: 2px;
  font-size: 11.5px;
  color: var(--text-hint);
}

.modal dl {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 5px 10px;
  margin: 12px 0;
  padding: 10px;
  border-radius: 8px;
  background: var(--bg-raised);
  font-size: 11.5px;
}

.modal dt {
  color: var(--text-hint);
  white-space: nowrap;
}

.modal dd {
  color: var(--text-sub);
  overflow-wrap: anywhere;
}

.modal dd.path {
  font-family: var(--font-mono);
  font-size: 10.5px;
}

.modal .tips {
  margin: 0 0 14px;
  padding-left: 15px;
  font-size: 11.5px;
  line-height: 1.85;
  color: var(--text-sub);
}

.modal .ok {
  width: 100%;
  padding: 7px;
  border-radius: 7px;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 12.5px;
  transition: background 0.12s;
}

.modal .ok:hover {
  background: var(--accent);
  color: var(--bg);
}

/* ------------------------------ 删除确认 ------------------------------ */

.modal.confirm {
  max-width: 300px;
}

.confirm-head {
  display: flex;
  align-items: center;
  gap: 8px;
}

.confirm-icon {
  display: grid;
  flex: none;
  place-items: center;
  width: 24px;
  height: 24px;
  border-radius: 7px;
  color: var(--danger);
  /* 两行是同一个意思：不认 color-mix 的旧内核退回中性底，认的用红色淡染 */
  background: var(--bg-raised);
  background: color-mix(in srgb, var(--danger) 16%, transparent);
}

/* 待删便签的预览卡：用它自己的颜色打底，一眼认出是哪条 */
.peek {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  margin: 12px 0;
  padding: 9px 10px;
  border: 1px solid var(--border);
  border-radius: 9px;
  background: var(--note-bg);
}

.peek-dot {
  flex: none;
  width: 7px;
  height: 7px;
  margin-top: 5px;
  border-radius: 50%;
  background: var(--note-bd);
  box-shadow: inset 0 0 0 1px rgba(0, 0, 0, 0.15);
}

.peek-body {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.peek-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
}

.peek-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
  /* 用不透明度而不是 --text-sub：便签底色深浅差别很大，
     继承正文色再压透明度，两种主题下都读得清 */
  opacity: 0.7;
}

.confirm-hint {
  margin: 0 0 14px;
  font-size: 11.5px;
  line-height: 1.6;
  color: var(--text-sub);
}

.confirm-hint b {
  font-weight: 500;
  color: var(--text);
}

.confirm-actions {
  display: flex;
  gap: 8px;
}

.confirm-actions .btn {
  flex: 1;
  padding: 7px;
  border-radius: 7px;
  background: var(--bg-raised);
  color: var(--text-sub);
  font-size: 12.5px;
  transition: background 0.12s, color 0.12s;
}

.confirm-actions .btn:hover {
  background: var(--bg-active);
  color: var(--text);
}

.confirm-actions .btn:focus {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

/* 深色主题的 --danger 是亮红、--bg 是近黑 → 深字；浅色主题反过来 → 浅字。
   一处声明把两种主题的字色都摆平，不用给 dark 单写覆盖。 */
.confirm-actions .btn.danger {
  background: var(--danger);
  color: var(--bg);
}

.confirm-actions .btn.danger:hover {
  background: var(--danger);
  color: var(--bg);
  filter: brightness(1.1);
}

/* ------------------------------ 撤销条 ------------------------------ */

.toast {
  position: absolute;
  left: 50%;
  bottom: 36px;
  z-index: 45;
  display: flex;
  align-items: center;
  gap: 10px;
  max-width: calc(100% - 28px);
  padding: 7px 8px 7px 12px;
  border: 1px solid var(--border-strong);
  border-radius: 999px;
  background: var(--bg-panel);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.32);
  transform: translateX(-50%);
  font-size: 11.5px;
}

.toast-text {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-sub);
}

.toast-undo {
  flex: none;
  padding: 3px 9px;
  border-radius: 999px;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 11.5px;
  transition: background 0.12s, color 0.12s;
}

.toast-undo:hover {
  background: var(--accent);
  color: var(--bg);
}

.toast-enter-active,
.toast-leave-active {
  transition: opacity 0.18s var(--ease), transform 0.18s var(--ease);
}

/* 基础状态是 translateX(-50%)，过渡里的位移必须带上它，否则会横向跳一下 */
.toast-enter-from,
.toast-leave-to {
  opacity: 0;
  transform: translate(-50%, 8px);
}
</style>
