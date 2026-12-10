//! 贴边自动隐藏控制器。
//!
//! ## 两种模式，默认是普通窗口
//!
//! * **自由窗口**（`docked == false`，默认）—— 窗口就是普通窗口，停在用户放下的
//!   位置。本控制器**完全不碰它**：不吸附、不收起、不缓动。
//! * **贴边模式**（`docked == true`）—— 只有用户**把窗口拖到屏幕左 / 右边缘**，
//!   或从菜单显式打开时才进入。进入后窗口吸附到该侧，并启用
//!   「鼠标移开自动收起、靠近自动滑出」。
//!
//! 脱离同样靠拖动：把窗口从边缘拖开，松手时窗口边缘离屏幕边缘超过
//! [`DOCK_ZONE`]，就退出贴边模式，重新变回普通窗口。判定入口是
//! [`EdgeController::settle_after_drag`]。
//!
//! ## 拖动什么时候算结束
//!
//! 这是个容易想当然的地方。Tauri 的 `start_dragging()` 在 Windows 上只是把
//! `WM_NCLBUTTONDOWN` **Post** 给事件循环，命令调用方立刻返回 —— 它没有阻塞，
//! 因此也没法用来界定「拖动中」。真正的结束信号只能自己拼：
//! **鼠标主键已松开 + 窗口位置连续静止 [`DRAG_SETTLE_MS`]**。
//! 只看松手不够，那一刻窗口的最终坐标可能还没提交进 `GetWindowRect`。
//! 见 [`EdgeController::poll_drag`]。
//!
//! ## 缓动循环
//!
//! 独立线程以约 60fps 跑 [`EdgeController::tick`]，每帧依次做三件事：
//! 1. 推进拖动生命周期（两种模式都要，因为「拖到边缘」是进入贴边的唯一入口）；
//! 2. 若处于自由窗口模式就**立刻返回** —— 见下；
//! 3. 贴边模式下：每 6 帧（约 96ms）读一次光标做命中判定，其余帧做指数缓动。
//!
//! 第 2 步的早退是刻意的：它把「不贴边时绝对不动窗口」变成一条**硬保证**，
//! 而不是散落在各处的 `if` 凑出来的结论。后面的代码因此可以放心假设
//! 「此刻一定在贴边模式」。
//!
//! 阈值全部提为常量集中在文件头，调手感只改这里。
//!
//! 两个防抖设计值得说明：
//! * **展开需要连续命中 2 次**。鼠标去点屏幕边缘的滚动条时会短暂掠过侧边，
//!   单次命中就弹窗会非常烦人。
//! * **收起需要连续落空 5 次**（约 480ms）。光标短暂离开窗口（比如滑到另一个
//!   显示器）不应该立刻收走。
//!
//! 另外，IO（移动窗口、发事件）全部放在锁外执行，避免 Win32 调用阻塞时
//! 把锁一起按住。这是这类高频循环里最容易埋的性能坑。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, WebviewWindow};

use crate::commands;
use crate::models::{DockSide, Settings};
use crate::platform::{backend, PhysicalPoint, PhysicalRect};

/// 前端监听的状态事件名。
pub const EDGE_EVENT: &str = "edge:state";

/// 收起后留在屏幕上的宽度 —— 也就是前端 `.handle`（侧边彩色把手）那一条。
///
/// 与 CSS 变量 `--handle-width` **必须保持相等**：收起时露在外面的正好就是那条把手，
/// 对不上就会出现「把手浮在窗口外」或「空出一条缝」。太小点不中，太大碍事。
pub const PEEK_WIDTH: f64 = 6.0;
/// 拖动结束时，窗口边缘离屏幕边缘多近才算「要吸附」。**逻辑像素**，
/// 用之前会乘上窗口所在显示器的缩放因子。
///
/// 14 是刻意取小的值：用户想把便签停在靠边但不要吸附时，得能停得住。
pub const DOCK_ZONE: f64 = 14.0;

const FRAME_MS: u64 = 16;
const PROBE_EVERY: u32 = 6;
const EXPAND_HITS: u32 = 2;
const COLLAPSE_MISSES: u32 = 5;
/// 指数缓动系数，0.30 大约 250ms 到位。
const EASE: f64 = 0.30;
/// 距目标小于该值即吸附，避免无限逼近。
const SNAP: f64 = 0.6;
/// 启动静默期：用户还没看清窗口出现在哪，别让 it 自己跑掉。
const GRACE_MS: u64 = 2500;
/// 展开后给的缓冲，避免刚滑出来又立刻收回去。
const EXPAND_GRACE_MS: u64 = 600;
/// 收起态热区外扩量，细条太难瞄准。
const HOTZONE_INFLATE: f64 = 4.0;
/// 拖动收尾：松手后窗口位置要连续静止这么久，才认定拖动结束。
///
/// 单看「松手了没」不够 —— 松手那一瞬间窗口的最终位置可能还没提交进
/// `GetWindowRect`，这时候读到的还是旧坐标，贴边判定就会判错。
const DRAG_SETTLE_MS: Duration = Duration::from_millis(180);

/// 拖动生命周期。由 [`EdgeController::poll_drag`] 每帧推进。
enum DragPoll {
    /// 当前没有拖动。
    Idle,
    /// 正在拖动（还没松手，或松手后位置尚未稳定）—— 本帧不要碰窗口。
    Ongoing,
    /// 刚刚结束，该做落点判定了。
    Ended,
}

/// 贴边状态的对外快照，会以事件形式推给前端。
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeSnapshot {
    pub collapsed: bool,
    /// 是否处于贴边模式。`false` 时窗口是普通窗口，`collapsed` 恒为 `false`。
    pub docked: bool,
    pub dock_right: bool,
    /// 光标能力是否可用。`false` 表示当前平台尚未实现贴边（前端可据此禁用开关）。
    pub interactive: bool,
}

struct Inner {
    /// 贴边模式开关。`false` 时本控制器对窗口不做任何事。
    docked: bool,
    collapsed: bool,
    dock_right: bool,
    auto_hide: bool,
    interactive: bool,
    current_x: f64,
    hits: u32,
    misses: u32,
    /// > 0 表示暂停自动收起（菜单、对话框打开期间）
    blocked: u32,
    /// 是否正在拖动窗口。由 `start_drag` 命令「武装」，由 [`EdgeController::poll_drag`]
    /// 在用户松手且位置稳定后解除。**不能只靠命令自己解除**：`start_dragging()`
    /// 在 Windows 上只是把消息 Post 给事件循环，调用方立刻返回，命令根本不知道
    /// 拖动什么时候结束（见 `platform::WindowBackend::primary_button_down` 的说明）。
    dragging: bool,
    /// 拖动期间上一次采样到的窗口位置，用来判断「位置是否还在变」。
    drag_last: Option<(f64, f64)>,
    /// 窗口位置最后一次变化的时间。松手后要连续静止 [`DRAG_SETTLE_MS`] 才算拖完。
    drag_quiet_at: Instant,
    grace_until: Instant,
    frame: u32,
    seeded: bool,
}

pub struct EdgeController {
    inner: Mutex<Inner>,
    stop: AtomicBool,
}

impl EdgeController {
    pub fn new(settings: &Settings) -> Self {
        // 只探测一次：非 Windows 平台没有光标实现，直接停用贴边轮询。
        // 没有光标就做不了命中判定，此时若还停在贴边模式，窗口会吸附在边缘
        // 又永远不会展开 —— 不如干脆退化成普通窗口，行为可预期。
        let interactive = backend().cursor_position().is_some();
        let docked = settings.docked && interactive;

        Self {
            inner: Mutex::new(Inner {
                docked,
                collapsed: docked && settings.start_collapsed,
                dock_right: settings.dock_side == DockSide::Right,
                auto_hide: settings.auto_hide,
                interactive,
                current_x: 0.0,
                hits: 0,
                misses: 0,
                blocked: 0,
                dragging: false,
                drag_last: None,
                drag_quiet_at: Instant::now(),
                grace_until: Instant::now() + Duration::from_millis(GRACE_MS),
                frame: 0,
                seeded: false,
            }),
            stop: AtomicBool::new(false),
        }
    }

    /// 设置变化后同步。会重新给一段静默期，避免用户刚改完就被收走。
    ///
    /// ⚠️ **不碰 `docked`**：贴边状态由拖动判定和 [`Self::dock_to`] /
    /// [`Self::undock`] 维护。前端回传的设置可能比后端慢一拍，放它进来
    /// 会让窗口在「吸附 / 脱离」之间来回抖。
    pub fn apply_settings(&self, settings: &Settings) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        inner.dock_right = settings.dock_side == DockSide::Right;
        inner.auto_hide = settings.auto_hide;
        if !settings.auto_hide {
            inner.collapsed = false;
        }
        inner.hits = 0;
        inner.misses = 0;
        inner.grace_until = Instant::now() + Duration::from_millis(EXPAND_GRACE_MS);
    }

    pub fn snapshot(&self) -> EdgeSnapshot {
        let inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        EdgeSnapshot {
            collapsed: inner.collapsed,
            docked: inner.docked,
            dock_right: inner.dock_right,
            interactive: inner.interactive,
        }
    }

    /// 暂停自动收起（可重入，与 [`Self::resume`] 配对）。
    pub fn pause(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.blocked = inner.blocked.saturating_add(1);
            inner.misses = 0;
        }
    }

    pub fn resume(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.blocked = inner.blocked.saturating_sub(1);
            inner.misses = 0;
            inner.grace_until = Instant::now() + Duration::from_millis(EXPAND_GRACE_MS);
        }
    }

    /// 标记「一次拖动开始了」。结束由 [`Self::poll_drag`] 自己判定。
    ///
    /// 传 `false` 用来在拖动根本没起来时（`start_dragging` 报错）回滚。
    pub fn set_dragging(&self, on: bool) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.dragging = on;
            inner.drag_last = None;
            inner.drag_quiet_at = Instant::now();
            inner.hits = 0;
            inner.misses = 0;
        }
    }

    /// 推进拖动生命周期。
    ///
    /// 结束条件是「鼠标主键松开 **且** 窗口位置连续静止一段时间」。
    /// 平台拿不到按键状态时（`None`）按已松开处理，免得永远停在拖动中。
    fn poll_drag(&self, window: &WebviewWindow) -> DragPoll {
        let Ok(mut inner) = self.inner.lock() else {
            return DragPoll::Idle;
        };
        if !inner.dragging {
            return DragPoll::Idle;
        }

        // 位置还在变 → 拖动没停，把静默计时重置
        if let Some(rect) = backend().window_rect(window) {
            let moved = inner
                .drag_last
                .map(|(x, y)| (rect.x - x).abs() > 0.5 || (rect.y - y).abs() > 0.5)
                .unwrap_or(false);
            if moved {
                inner.drag_quiet_at = Instant::now();
            }
            inner.drag_last = Some((rect.x, rect.y));
        }

        let released = backend().primary_button_down() != Some(true);
        if !released || inner.drag_quiet_at.elapsed() < DRAG_SETTLE_MS {
            return DragPoll::Ongoing;
        }

        inner.dragging = false;
        inner.drag_last = None;
        DragPoll::Ended
    }

    /// 立即展开。自由窗口模式下无操作（本来就没收起来）。
    pub fn expand(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.hits = 0;
            inner.misses = 0;
            if !inner.docked {
                return;
            }
            inner.collapsed = false;
            inner.grace_until = Instant::now() + Duration::from_millis(EXPAND_GRACE_MS);
        }
    }

    /// 立即收起（不受 `auto_hide` 限制，供用户显式点击触发）。
    ///
    /// 自由窗口模式下无操作 —— 没有屏幕边缘可以缩进去，
    /// 那种情况下的「收起」由命令层翻译成隐藏窗口。
    pub fn collapse_now(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.hits = 0;
            inner.misses = 0;
            if inner.docked {
                inner.collapsed = true;
            }
        }
    }

    /// 进入贴边模式并贴在指定一侧。
    ///
    /// 不在这里直接挪窗口：把 `seeded` 清掉，缓动循环下一帧就会把它推过去，
    /// 看起来是「吸」过去的，比瞬移自然。
    pub fn dock_to(&self, side: DockSide) -> EdgeSnapshot {
        if let Ok(mut inner) = self.inner.lock() {
            inner.docked = true;
            inner.dock_right = side == DockSide::Right;
            inner.collapsed = false;
            inner.hits = 0;
            inner.misses = 0;
            inner.seeded = false;
            inner.grace_until = Instant::now() + Duration::from_millis(EXPAND_GRACE_MS);
        }
        self.snapshot()
    }

    /// 退出贴边模式，变回普通窗口。窗口停在原地，要不要挪由调用方决定。
    pub fn undock(&self) -> EdgeSnapshot {
        if let Ok(mut inner) = self.inner.lock() {
            inner.docked = false;
            inner.collapsed = false;
            inner.hits = 0;
            inner.misses = 0;
            inner.seeded = false;
        }
        self.snapshot()
    }

    /// 用户拖动结束时调用：按窗口**落点**决定吸附还是脱离。
    ///
    /// 判定依据是窗口边缘与工作区边缘的距离，而不是光标位置 —— 用户经常把窗口
    /// 甩到边缘、光标却已经松在屏幕中央。两侧取更近的那侧；都超出 [`DOCK_ZONE`]
    /// 就退出贴边，回到普通窗口。
    ///
    /// 窗口被整个拖到屏幕外时对应的距离是负数，同样满足条件，于是会被吸附回来 ——
    /// 顺带白捡一个「窗口拖丢了能救回来」的兜底。
    pub fn settle_after_drag(&self, window: &WebviewWindow) -> EdgeSnapshot {
        let be = backend();
        let (Some(work), Some(rect)) = (be.work_area(window), be.window_rect(window)) else {
            return self.snapshot();
        };

        let zone = DOCK_ZONE * be.scale_factor(window).max(1.0);
        let left_gap = rect.x - work.x;
        let right_gap = work.right() - rect.right();

        if left_gap <= zone && left_gap <= right_gap {
            self.dock_to(DockSide::Left)
        } else if right_gap <= zone {
            self.dock_to(DockSide::Right)
        } else {
            self.undock()
        }
    }

    /// 布局变化（换边 / 改尺寸）后重置基准位置。
    pub fn reseed(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.seeded = false;
        }
    }

    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// 一帧。可被高频调用。
    pub fn tick(&self, app: &AppHandle, window: &WebviewWindow) {
        let be = backend();

        // ── 1) 拖动生命周期 ──────────────────────────────────────
        // 两种模式都要跑：自由窗口模式下「把窗口拖到边缘」正是进入贴边的唯一入口。
        match self.poll_drag(window) {
            DragPoll::Ongoing => return,
            DragPoll::Ended => {
                let snapshot = self.settle_after_drag(window);
                // 落点判定完了：写设置、落盘、通知前端，全交给命令层
                commands::on_edge_settled(app, snapshot);
                return;
            }
            DragPoll::Idle => {}
        }

        // ── 2) 自由窗口模式：本控制器到此为止 ─────────────────────
        // 这条早退是「不贴边时它就是个普通窗口」的硬保证，同时让下面所有逻辑
        // 可以放心假设「此刻一定在贴边模式」。清掉 seeded 是为了下次进入贴边时
        // 以窗口真实位置作为缓动起点。
        {
            let Ok(mut inner) = self.inner.lock() else {
                return;
            };
            if !inner.docked {
                inner.seeded = false;
                return;
            }
        }

        // ── 3) 贴边模式：命中判定 + 缓动 ─────────────────────────
        let Some(work) = be.work_area(window) else {
            return;
        };
        let Some(win_rect) = be.window_rect(window) else {
            return;
        };

        // 让这个块把结果「交出来」，而不是往外写可变变量 ——
        // 一来锁的作用域一眼可见，二来编译期就不会漏掉某个分支没赋值。
        let (emit, next_x, should_move) = {
            let Ok(mut inner) = self.inner.lock() else {
                return;
            };

            // 上面那次检查到这次加锁之间，用户可能已经点了「脱离边缘」。
            // 再确认一次，免得刚脱离就被这一帧又挪回去。
            if !inner.docked || inner.dragging {
                return;
            }

            if !inner.seeded {
                inner.current_x = win_rect.x;
                inner.seeded = true;
            }

            let win_w = win_rect.width;

            // 光标判定降频：读光标便宜，但没必要按 60Hz 读
            let mut emit: Option<EdgeSnapshot> = None;
            inner.frame = inner.frame.wrapping_add(1);
            if inner.frame % PROBE_EVERY == 0 && inner.interactive {
                if let Some(cursor) = be.cursor_position() {
                    if let Some(collapsed) = probe_once(&mut inner, cursor, &work, &win_rect) {
                        emit = Some(EdgeSnapshot {
                            collapsed,
                            docked: inner.docked,
                            dock_right: inner.dock_right,
                            interactive: inner.interactive,
                        });
                    }
                }
            }

            // 指数缓动逼近目标位置
            let target = desired_x(&inner, &work, win_w);
            let dx = target - inner.current_x;
            if dx.abs() < SNAP {
                inner.current_x = target;
            } else {
                inner.current_x += dx * EASE;
            }

            let next_x = inner.current_x;
            // 位置没变就别调 Win32 —— 闲置时这条判断能把系统调用降到 0
            let should_move = (next_x - win_rect.x).abs() > 0.5;

            (emit, next_x, should_move)
        };
        // 锁已释放，IO 在锁外做

        if should_move {
            be.move_window(window, next_x, win_rect.y);
        }

        if let Some(snapshot) = emit {
            let _ = window.emit(EDGE_EVENT, snapshot);
        }
    }
}

/// 启动轮询线程。
///
/// 用裸线程而不是 Tauri 的异步运行时：这段逻辑全是同步系统调用，没有 await
/// 点，裸线程更直观，退出也可控（`request_stop`）。
///
/// 需要 `AppHandle` 是因为拖动收尾时要写设置并落盘 —— 那属于命令层的活，
/// 状态机自己不该知道文件路径长什么样。
pub fn spawn_loop(app: AppHandle, window: WebviewWindow, controller: Arc<EdgeController>) {
    std::thread::spawn(move || {
        while !controller.stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(FRAME_MS));
            controller.tick(&app, &window);
        }
    });
}

/// 展开时窗口该停在哪。只在贴边模式下调用。
fn expanded_x(inner: &Inner, work: &PhysicalRect, win_w: f64) -> f64 {
    if inner.dock_right {
        work.right() - win_w
    } else {
        work.x
    }
}

/// 收起时窗口该停在哪（大部分在屏幕外，只留 `PEEK_WIDTH`）。只在贴边模式下调用。
fn collapsed_x(inner: &Inner, work: &PhysicalRect, win_w: f64) -> f64 {
    if inner.dock_right {
        work.right() - PEEK_WIDTH
    } else {
        work.x - win_w + PEEK_WIDTH
    }
}

/// 缓动目标位置。只在贴边模式下调用 —— 自由窗口的横坐标由用户说了算。
fn desired_x(inner: &Inner, work: &PhysicalRect, win_w: f64) -> f64 {
    if inner.collapsed {
        collapsed_x(inner, work, win_w)
    } else {
        expanded_x(inner, work, win_w)
    }
}

/// 一次命中判定。返回 `Some(new_collapsed)` 表示状态发生了切换。
///
/// 只在贴边模式下被调用（由 [`EdgeController::tick`] 保证）。
/// 注意热区只看「屏幕边缘那条细边」，与窗口宽度无关，所以这里不需要 `win_w`。
fn probe_once(
    inner: &mut Inner,
    cursor: PhysicalPoint,
    work: &PhysicalRect,
    win_rect: &PhysicalRect,
) -> Option<bool> {
    // 拖动中 / 暂停 / 静默期：不判定，并清空计数
    if inner.dragging || inner.blocked > 0 || Instant::now() < inner.grace_until {
        inner.hits = 0;
        inner.misses = 0;
        return None;
    }

    let hot = if inner.collapsed {
        // 收起时窗口主体在屏幕外，热区要按「屏幕边缘那条细边」来算，
        // 而不是按窗口自身矩形算，否则永远判不中。
        let x = if inner.dock_right {
            work.right() - PEEK_WIDTH - HOTZONE_INFLATE
        } else {
            work.x
        };
        PhysicalRect {
            x,
            y: win_rect.y,
            width: PEEK_WIDTH + HOTZONE_INFLATE,
            height: win_rect.height,
        }
    } else {
        *win_rect
    };

    if hot.contains(cursor) {
        inner.misses = 0;
        if inner.collapsed {
            inner.hits = inner.hits.saturating_add(1);
            if inner.hits >= EXPAND_HITS {
                inner.hits = 0;
                inner.collapsed = false;
                inner.grace_until = Instant::now() + Duration::from_millis(EXPAND_GRACE_MS);
                return Some(false);
            }
        }
        None
    } else {
        inner.hits = 0;
        if inner.collapsed {
            return None;
        }
        inner.misses = inner.misses.saturating_add(1);
        if inner.misses >= COLLAPSE_MISSES && inner.auto_hide {
            inner.misses = 0;
            inner.collapsed = true;
            return Some(true);
        }
        None
    }
}
