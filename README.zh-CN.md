<div align="center">

# EdgeNote

**一个默认就是普通窗口的便签 —— 只有把它拖到屏幕边缘，它才会贴上去。**

拖到屏幕左 / 右边缘松手：它会吸在那里，鼠标靠近自动滑出，移开缩回一道 6px 的细边。<br>
再从边缘拖开，它就重新变回一个普通的悬浮窗口。

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows-10%2F11-0078D4.svg)](#平台支持)
[![Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB.svg)](https://tauri.app)
[![Vue](https://img.shields.io/badge/frontend-Vue%203-42B883.svg)](https://vuejs.org)

简体中文 · [English](README.md)

</div>

<!-- TODO: 录一段 5~8 秒的贴边滑出 / 滑回动画，放到这里。
     贴边动画的 GIF 比任何特性列表都管用。 -->

---

## 为什么再造一个便签

因为现有的大多数便签工具，都要求你**去管理一个窗口**。写一条便签这件事，不该包含
任何窗口操作。

常见的做法是两个极端：要么永久趴在屏幕边缘（于是你再也没法把它放在别处），要么
完全不提供这个能力。EdgeNote 把「贴不贴边」交回给你，用的还是最自然的手势 ——
拖到哪儿就是哪儿。拖到边缘它就贴住，拖开它就松手。

另一半原因是：大多数「轻量」便签为了渲染一个文本框，塞了 90MB 的 Chromium 运行时。
EdgeNote 基于 **Tauri 2**，直接复用你机器上已经装好的 WebView2，所以整个程序只有几 MB。

## 特性

| | |
|---|---|
| **默认就是个普通窗口** | 打开时是一个普通悬浮窗口，停在你上次留下的位置。不吸附、不自动隐藏、不自己乱动 |
| **拖到边缘才停靠** | 拖到距屏幕左 / 右边缘 14px 以内松手，它才吸附过去，开始按边缘面板的方式工作 |
| **拖开就恢复** | 从边缘拖走，它立刻变回普通窗口，就停在你松手的地方 |
| **自动隐藏（仅贴边时）** | 贴边后：鼠标靠近自动滑出，离开约 480ms 收回，只留一道 6px 细边 |
| **多条便签** | 不限数量、11 种配色 + 自定义取色器（任意颜色，也能直接吸屏幕上的像素）、即时搜索、列表面板 |
| **删除有兜底** | 应用内确认框带便签预览（看清删的是哪条），误删了 6 秒内还能撤销。不是系统对话框 |
| **自动保存** | 输入防抖落盘，`Ctrl+Enter` 立即保存。原子替换写入，不会留下半个 JSON |
| **记得上次位置** | 启动时还原位置；原来那块显示器拔了，就回到主屏，而不是消失在屏幕外 |
| **托盘 & 自启** | 常驻托盘；再次双击 exe 可唤出隐藏的窗口；可设置开机自启 |
| **双主题** | 深色 / 浅色，各自手工调过对比度 |
| **纯本地** | 磁盘上的纯 JSON。无账号、无同步、无遥测、不联网 |

## 体积

用 Tauri 而不是 Electron，全部意义就在这里：

| | EdgeNote | 典型 Electron 便签 |
|---|---|---|
| 打包的运行时 | **无**（复用系统 WebView2） | Chromium 约 90 MB |
| 前端资源 | gzip 后约 36 KB | — |
| 可执行文件 | **3.31 MB** | — |
| 安装包（LZMA 压缩） | **1.22 MB** | — |
| 空闲内存 | 低 | 150–300 MB |

以上为 Windows x64 上 `pnpm tauri build`（Tauri 2.12，release profile）的实测值。

## 安装

到 [Releases](../../releases) 下载最新安装包。按用户级安装，不会弹管理员授权。

**便携模式**：在 exe 同级目录放一个空的 `portable.txt`，数据就写到旁边的 `data/` 里。

## 从源码构建

前置条件：

- **Node.js 18+** 与 **pnpm**
- **Rust**（stable），用 [rustup](https://rustup.rs) 安装
- Windows 上还需要 **Visual Studio C++ 生成工具**（勾选「使用 C++ 的桌面开发」工作负载）——
  Tauri 必须用 MSVC 链接器
- Windows 10/11 自带 WebView2；更早的系统需要装
  [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)

```bash
git clone https://github.com/nullhe/EdgeNote.git
cd EdgeNote
pnpm install
pnpm tauri dev      # 开发
pnpm tauri build    # 打包 -> src-tauri/target/release/bundle/
```

重新生成图标（源图由一个零依赖的 Python 脚本绘制）：

```bash
python tools/make_app_icon.py    # 生成 app-icon.png
pnpm tauri icon app-icon.png     # 展开成各平台全套图标
```

## 架构

这个项目有意思的地方不在界面，而在贴边是怎么实现的。

```
src/                        Vue 3 + TypeScript 前端
  App.vue                   外壳：布局、拖动、自动保存、菜单
  api.ts                    唯一与 Rust 通信的出口
  components/               NoteList、AppMenu、Icon
src-tauri/src/              Rust 后端
  edge.rs                   停靠状态机 + 缓动循环
  platform/                 窗口系统抽象层
    mod.rs                    WindowBackend trait
    windows_impl.rs           Win32 实现
    fallback.rs               其余平台
  storage.rs                原子 JSON 持久化
  commands.rs               暴露给前端的接口
  tray.rs                   系统托盘
```

### 为什么贴边循环放在 Rust 而不是 JavaScript

两个原因：

1. **延迟**。滑窗动作以约 60fps 进行。用 JavaScript 驱动意味着每一帧都要走一次 IPC
   往返。Rust 侧直接调 `SetWindowPos`，没有中间层。

2. **帧预算**。`edge.rs` 跑一条独立线程：每 6 帧（约 96ms）读一次光标，每一帧做一次缓动。
   读光标很便宜，但按 60Hz 读没有意义；把两者解耦之后，空闲时的 CPU 占用接近于零。

窗口**没有**停靠时，这条循环会在第一次检查就返回，绝不碰窗口。「它就是个普通窗口」
在代码里是一条硬保证，而不是由一堆散落的 `if` 拼出来的结论。

### 怎么知道「拖完了」

这里看着像常识，其实不是。

想当然的写法是：`start_dragging()` 会一直阻塞到用户松手，于是「发起拖动 → 等它返回 →
读窗口落点」。**它不阻塞。** Windows 上它只是把 `WM_NCLBUTTONDOWN` Post 给事件循环就
返回了，所以任何写在「拖动之后」的代码，实际跑在用户还没开始动之前。

于是「拖动结束」只能用存在的信号拼出来：

- 鼠标主键已经松开（`GetAsyncKeyState`），**并且**
- 窗口矩形连续 180ms 没有变化。

两个条件缺一不可。只看松手不够：松手那一瞬间，窗口的最终坐标可能还没提交进
`GetWindowRect`，这时按旧坐标去吸边就会吸错位置。

判定落点本身是纯几何的 —— 拿窗口边缘和**工作区**（屏幕减去任务栏）比，哪一侧近于
14 个逻辑像素就吸哪一侧：

```
left_gap  = win.x - work.x
right_gap = work.right - win.right
→ left_gap   ≤ 阈值且更近 → 贴左边
→ right_gap  ≤ 阈值        → 贴右边
→ 都不满足                 → 保持普通窗口
```

顺带白捡一个好处：窗口被整个拖到屏幕外时算出的距离是负数，于是会被拉回屏幕内，
相当于自带了「窗口拖丢能救回来」的兜底。

### 坐标全程使用物理像素

`GetCursorPos` 返回的是物理像素，`MONITORINFO.rcWork` 同样是物理像素。让两者处在同一
坐标系里，热路径上就**不需要任何 DPI 换算**。在多台不同缩放比例的显示器之间混用 DIP 和
物理像素，是让命中判定出错的最可靠方式。

唯一一处与 DPI 有关的处理是停靠阈值：它以逻辑像素书写（14），比较前乘以显示器的缩放
因子，这样在 150% 缩放的屏幕上手感一致。

### 平台抽象

所有与操作系统相关的能力都收在一个 trait 后面：

```rust
pub trait WindowBackend: Send + Sync + 'static {
    fn cursor_position(&self) -> Option<PhysicalPoint>;
    fn primary_button_down(&self) -> Option<bool>;
    fn work_area(&self, window: &WebviewWindow) -> Option<PhysicalRect>;
    fn window_rect(&self, window: &WebviewWindow) -> Option<PhysicalRect>;
    fn move_window(&self, window: &WebviewWindow, x: f64, y: f64) -> bool;
    fn scale_factor(&self, window: &WebviewWindow) -> f64;
    fn name(&self) -> &'static str;
}
```

要加 macOS 或 Linux，只需要再写一个实现文件，`edge.rs` 和 `commands.rs` 一行都不用动。
在那之前，`fallback.rs` 会用 Tauri 自身的窗口 API 保证程序照常可用，只是没有贴边效果。

### 三个值得抄走的防抖 / 避坑设计

- **展开需要连续命中 2 次**。鼠标滑向屏幕边缘的滚动条时会短暂掠过侧边，单次命中就弹窗
  会非常烦人。两次命中能过滤掉这种误触发，且感知不到延迟。
- **菜单 / 对话框打开期间暂停自动收起**。此时鼠标本来就不在窗口上，天真的实现会把窗口
  连同菜单一起收走。`pause_auto_hide` / `resume_auto_hide` 用引用计数处理嵌套调用。
- **拖动期间让出缓动**。不让的话窗口会跟你的鼠标打架：一边被你拖、一边自己往边缘滑。

### 窗口几何只有后端说了算

前端从不回传窗口位置 —— 它看不到「排除任务栏后的可用区域」。`save_settings` 会刻意
**忽略** `docked`、`dockSide`、`left`、`top` 四个字段：否则一次慢半拍的 UI 回传就会把
后端刚做完的停靠判定抹掉。

## 数据与隐私

全部以纯 JSON 保存：

- Windows：`%APPDATA%\EdgeNote\`
- macOS：`~/Library/Application Support/EdgeNote/`
- Linux：`$XDG_DATA_HOME/EdgeNote/`

只有 `notes.json` 和 `settings.json`。写入时先落 `.tmp` 再改名替换，因此中断的保存不会
损坏便签。万一文件真的坏了，会先备份成 `.bak` 再使用默认值 —— 不会静默丢弃任何数据。

这个项目里没有任何网络请求代码。

## 平台支持

| 平台 | 状态 |
|---|---|
| Windows 10/11 | 可用 |
| macOS | 架构就绪，`cursor_position` 尚未实现 |
| Linux | 架构就绪，`cursor_position` 尚未实现 |

在 `cursor_position` 未实现的平台上，停靠功能会整体停用，程序就是一个普通的便签窗口 ——
而不是「贴上去之后再也滑不出来」。

## 许可证

[MIT](LICENSE)
