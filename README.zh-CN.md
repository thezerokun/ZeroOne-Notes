<div align="center">

# 零一便签

**打开就能写、写完就能走的桌面便签 —— 简单、轻便、纯本地。**

没有账号，没有同步，没有复杂的工作流。打开、写、收起，就这三件事。<br>
只有几 MB，常驻托盘，`Ctrl+N` 随手记一条，输入自动保存。

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows-10%2F11-0078D4.svg)](#平台支持)
[![Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24C8DB.svg)](https://tauri.app)
[![Vue](https://img.shields.io/badge/frontend-Vue%203-42B883.svg)](https://vuejs.org)

简体中文 · [English](README.md)

</div>

---

## 为什么再做一款便签

便签的价值在于「想到什么就先记下来」，而不是让你去学习一套笔记系统。

所以零一便签只围绕一件事设计：**写一条便签的成本尽可能低**。

- 打开就是一张便签，光标已在输入框里
- `Ctrl+N` 新建，输入自动保存，`Ctrl+Enter` 立即落盘
- 关闭只是收起，托盘常驻，再点一下就回来
- 不注册、不联网、不弹更新提示，数据就是磁盘上两个 JSON 文件
- 安装包约 1.2 MB，空闲占用极低，不拖慢开机

它默认就是一个普普通通的悬浮窗口：停在你想放的地方，不吸附、不自作主张地
收起。**贴边面板只是它附带的一个能力**——需要时把窗口拖到屏幕边缘，它才会
变成自动滑出的边缘便签；不需要的话，你完全可以当它不存在。

## 特性

### 日常使用

| | |
|---|---|
| **打开即可写** | 启动直接进入上次的便签，光标就位，不点任何按钮 |
| **随手新建** | 标题栏 `+`、`Ctrl+N`、托盘菜单「新建便签」都可以，保留当前配色 |
| **自动保存** | 输入防抖落盘，`Ctrl+Enter` 立即保存；原子替换写入，不会留下半个 JSON |
| **多条便签** | 不限数量、11 种配色 + 自定义取色器（任意颜色，也能直接吸屏幕上的像素）、即时搜索、列表面板 |
| **删除有兜底** | 应用内确认框带便签预览，误删了 6 秒内还能撤销。不是系统对话框 |
| **记得上次位置** | 启动时还原；原来那块显示器拔了，就回到主屏，而不是消失在屏幕外 |
| **托盘 & 自启** | 常驻托盘；再次双击 exe 可唤出隐藏的窗口；可设置开机自启 |
| **双主题** | 深色 / 浅色，各自手工调过对比度 |
| **纯本地** | 磁盘上的纯 JSON。无账号、无同步、无遥测、不联网 |

### 可选：贴边面板

把窗口拖到屏幕左 / 右边缘 14px 以内松手，它才会吸附过去，进入贴边模式：

- 鼠标靠近自动滑出，离开约 480ms 收回，只留一道 6px 细边
- 从边缘拖开，立刻恢复成普通窗口
- 也可以在菜单里手动开关、切换停靠侧

不喜欢贴边就永远别拖到边缘——默认状态不会启用任何吸附或自动隐藏。

## 体积

用 Tauri 而不是 Electron，把「轻」这件事落到实处：

| | 零一便签 | 典型 Electron 便签 |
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
git clone https://github.com/thezerokun/ZeroOne-Notes.git
cd ZeroOne-Notes
pnpm install
pnpm tauri dev      # 开发
pnpm tauri build    # 打包 -> src-tauri/target/release/bundle/
```

重新生成图标（源图由一个零依赖的 Python 脚本绘制）：

```bash
python tools/make_app_icon.py    # 生成 app-icon.png
pnpm tauri icon app-icon.png     # 展开成各平台全套图标
```

## 实现一览

```
src/                        Vue 3 + TypeScript 前端
  App.vue                   外壳：布局、拖动、自动保存、菜单
  api.ts                    唯一与 Rust 通信的出口
  components/               NoteList、AppMenu、Icon
src-tauri/src/              Rust 后端
  edge.rs                   贴边状态机 + 缓动循环（贴边面板的实现细节）
  platform/                 窗口系统抽象层
    mod.rs                    WindowBackend trait
    windows_impl.rs           Win32 实现
    fallback.rs               其余平台
  storage.rs                原子 JSON 持久化 + 旧数据迁移
  commands.rs               暴露给前端的接口
  tray.rs                   系统托盘
```

便签本身是常规的 Vue + Tauri 组合：前端负责所有界面与交互，Rust 负责文件、
窗口、托盘。**下面几节是贴边面板这个可选能力的技术细节**，对这个功能不感兴趣
的话可以直接跳到「数据与隐私」。

### 为什么贴边循环放在 Rust 而不是 JavaScript

1. **延迟**。滑窗动作以约 60fps 进行。用 JavaScript 驱动意味着每一帧都要走一次
   IPC 往返。Rust 侧直接调 `SetWindowPos`，没有中间层。

2. **帧预算**。`edge.rs` 跑一条独立线程：每 6 帧（约 96ms）读一次光标，每一帧做一次
   缓动。读光标很便宜，但按 60Hz 读没有意义；把两者解耦之后，空闲时的 CPU 占用
   接近于零。

窗口**没有**停靠时，这条循环会在第一次检查就返回，绝不碰窗口。「它就是个普通
窗口」在代码里是一条硬保证，而不是由一堆散落的 `if` 拼出来的结论。

### 怎么知道「拖完了」

想当然的写法是：`start_dragging()` 会一直阻塞到用户松手，于是「发起拖动 → 等它
返回 → 读窗口落点」。**它不阻塞。** Windows 上它只是把 `WM_NCLBUTTONDOWN`
Post 给事件循环就返回了，所以任何写在「拖动之后」的代码，实际跑在用户还没开始
动之前。

于是「拖动结束」只能用存在的信号拼出来：

- 鼠标主键已经松开（`GetAsyncKeyState`），**并且**
- 窗口矩形连续 180ms 没有变化。

两个条件缺一不可。只看松手不够：松手那一瞬间，窗口的最终坐标可能还没提交进
`GetWindowRect`，这时按旧坐标去吸边就会吸错位置。

判定落点本身是纯几何的 —— 拿窗口边缘和**工作区**（屏幕减去任务栏）比，哪一侧
近于 14 个逻辑像素就吸哪一侧。

### 坐标全程使用物理像素

`GetCursorPos` 返回的是物理像素，`MONITORINFO.rcWork` 同样是物理像素。让两者
处在同一坐标系里，热路径上就**不需要任何 DPI 换算**。唯一与 DPI 有关的处理是
停靠阈值：它以逻辑像素书写（14），比较前乘以显示器的缩放因子，这样在 150%
缩放的屏幕上手感一致。

### 平台抽象

所有与操作系统相关的能力都收在一个 trait 后面（`WindowBackend`）。要加 macOS
或 Linux，只需要再写一个实现文件，`edge.rs` 和 `commands.rs` 一行都不用动。
在那之前，`fallback.rs` 会用 Tauri 自身的窗口 API 保证程序照常可用，只是没有
贴边效果。

### 三个值得抄走的防抖 / 避坑设计

- **展开需要连续命中 2 次**。鼠标滑向屏幕边缘的滚动条时会短暂掠过侧边，单次命中
  就弹窗会非常烦人。
- **菜单 / 对话框打开期间暂停自动收起**。此时鼠标本来就不在窗口上，天真的实现
  会把窗口连同菜单一起收走。`pause_auto_hide` / `resume_auto_hide` 用引用计数
  处理嵌套调用。
- **拖动期间让出缓动**。不让的话窗口会跟你的鼠标打架：一边被你拖、一边自己往
  边缘滑。

### 窗口几何只有后端说了算

前端从不回传窗口位置 —— 它看不到「排除任务栏后的可用区域」。`save_settings` 会
刻意**忽略** `docked`、`dockSide`、`left`、`top` 四个字段：否则一次慢半拍的 UI 回传
就会把后端刚做完的停靠判定抹掉。

## 数据与隐私

全部以纯 JSON 保存：

- Windows：`%APPDATA%\ZeroOneNotes\`
- macOS：`~/Library/Application Support/ZeroOneNotes/`
- Linux：`$XDG_DATA_HOME/ZeroOneNotes/`

只有 `notes.json` 和 `settings.json`。写入时先落 `.tmp` 再改名替换，因此中断的
保存不会损坏便签。万一文件真的坏了，会先备份成 `.bak` 再使用默认值 —— 不会
静默丢弃任何数据。

**从旧版 EdgeNote 升级**：首次启动会自动把旧目录 `EdgeNote` 里的 `notes.json` /
`settings.json` 复制到新目录 `ZeroOneNotes`，旧目录原样保留，不必手动搬数据。

这个项目里没有任何网络请求代码。

## 平台支持

| 平台 | 状态 |
|---|---|
| Windows 10/11 | 可用 |
| macOS | 架构就绪，`cursor_position` 尚未实现 |
| Linux | 架构就绪，`cursor_position` 尚未实现 |

在 `cursor_position` 未实现的平台上，贴边功能会整体停用，程序就是一个普通的
便签窗口 —— 而不是「贴上去之后再也滑不出来」。

## 许可证

[MIT](LICENSE)
