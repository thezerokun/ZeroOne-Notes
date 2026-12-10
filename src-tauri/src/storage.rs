//! 本地持久化。
//!
//! 两条硬要求：
//! 1. **写入必须是原子的** —— 便签内容随打随存，用户敲字的瞬间断电/杀进程
//!    不能留下半个 JSON。做法是先写 `.tmp` 再 rename，rename 在同一卷上是
//!    原子的。
//! 2. **解析失败不能静默吞掉数据** —— 万一文件损坏，先备份成 `.bak` 再退回
//!    默认值，用户还能自己把内容捞回来。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use anyhow::{Context, Result};
use serde::{de::DeserializeOwned, Serialize};

pub const APP_DIR_NAME: &str = "ZeroOneNotes";
/// 改名前的数据目录名。旧版本把它写成 `EdgeNote`，启动时做一次性迁移。
const LEGACY_APP_DIR_NAME: &str = "EdgeNote";
pub const NOTES_FILE: &str = "notes.json";
pub const SETTINGS_FILE: &str = "settings.json";
/// 便携模式开关：把此文件放在 exe 同级目录，数据就写在 exe 旁边的 `data/`。
pub const PORTABLE_FLAG: &str = "portable.txt";

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// 数据目录（进程内只解析一次）。
///
/// 优先级：便携模式 > 平台标准目录 > 临时目录兜底。
pub fn data_dir() -> PathBuf {
    DATA_DIR.get_or_init(resolve_data_dir).clone()
}

fn resolve_data_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join(PORTABLE_FLAG).is_file() {
                return dir.join("data");
            }
        }
    }

    if let Some(base) = platform_data_dir() {
        let dir = base.join(APP_DIR_NAME);
        // 改名前的旧数据：只在新目录还不存在时复制一次，旧目录保持原样。
        migrate_legacy_dir(&base, &dir);
        return dir;
    }

    std::env::temp_dir().join(APP_DIR_NAME)
}

fn platform_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(PathBuf::from)
    }

    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("Library").join("Application Support"))
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share"))
            })
    }
}

/// 把旧版 `EdgeNote` 目录里的便签与设置复制到新目录。
///
/// 用复制而不是移动：旧目录原样保留，迁移出问题时用户还能手动找回。
/// 新目录一旦存在就不再迁移，避免旧数据覆盖用户在新版本里的修改。
fn migrate_legacy_dir(base: &Path, target: &Path) {
    if target.exists() {
        return;
    }
    let legacy = base.join(LEGACY_APP_DIR_NAME);
    if !legacy.is_dir() {
        return;
    }
    if let Err(err) = fs::create_dir_all(target) {
        eprintln!("[zeroone] 创建数据目录 {} 失败: {err}", target.display());
        return;
    }

    let mut complete = true;
    for name in [NOTES_FILE, SETTINGS_FILE, "notes.json.bak", "settings.json.bak"] {
        let src = legacy.join(name);
        if src.is_file() && fs::copy(&src, target.join(name)).is_err() {
            complete = false;
        }
    }

    // 迁移不完整时撤掉刚建的新目录，下次启动重试。
    // 旧目录始终原样保留，撤掉的只会是这次复制出来的残缺副本。
    if !complete {
        eprintln!("[zeroone] 旧数据迁移不完整，已回滚，下次启动将重试");
        let _ = fs::remove_dir_all(target);
    }
}

pub fn notes_path() -> PathBuf {
    data_dir().join(NOTES_FILE)
}

pub fn settings_path() -> PathBuf {
    data_dir().join(SETTINGS_FILE)
}

/// 读 JSON；文件不存在或损坏时返回 `T::default()`。
pub fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(bytes) = fs::read(path) else {
        return T::default();
    };

    match serde_json::from_slice::<T>(&bytes) {
        Ok(value) => value,
        Err(err) => {
            // 保住现场：损坏文件改名为 .bak，别让它被下一次保存覆盖掉
            let backup = path.with_extension("json.bak");
            let _ = fs::copy(path, &backup);
            eprintln!(
                "[zeroone] {} 解析失败: {err}；已备份至 {}",
                path.display(),
                backup.display()
            );
            T::default()
        }
    }
}

/// 原子写 JSON：先落 `.tmp`，再 rename 覆盖。
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("无法创建数据目录 {}", dir.display()))?;
    }

    let json = serde_json::to_vec_pretty(value).context("序列化失败")?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &json).with_context(|| format!("写入临时文件 {} 失败", tmp.display()))?;

    // 正常路径下 rename 可直接覆盖；个别文件系统（某些网络盘/杀软占用）会失败，
    // 这时退化为「删掉目标再改名」。
    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path).with_context(|| format!("替换 {} 失败", path.display()))?;
    }

    Ok(())
}
