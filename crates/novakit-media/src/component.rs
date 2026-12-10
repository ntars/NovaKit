// SPDX-License-Identifier: MIT

//! 随包分发的外部组件定位（T-M5-01，手册 §6.7.3）。
//!
//! 顺序是硬约定：**先 sidecar，命中就只用它**（不让用户机器上的旧 ffmpeg 抢在前面）；
//! sidecar 不在才回落到开发期的 `src-tauri/binaries/`；再不在才查 PATH。
//! 三处都没有 → 3002，文案是「安装包可能损坏，请重新下载」，不是「去装一个」。

use std::path::{Path, PathBuf};
use std::time::Duration;

use novakit_core::error::NkError;
use novakit_core::proc::runner::{Runner, StdRunner};

use crate::Result;

/// ffmpeg 的 sidecar 名（`.app/Contents/MacOS/ffmpeg`）。
pub const FFMPEG: &str = "ffmpeg";
pub const FFPROBE: &str = "ffprobe";
/// 7-Zip 的 sidecar 名。
pub const SEVENZIP: &str = "7z";
/// 手册 §6.7.4 锁定的 ffmpeg 版本前缀。
pub const BASELINE_FFMPEG: &str = "7.1";
/// 实际随包的 7-Zip 版本（官方 mac 包没有 24.09，见 THIRD-PARTY.md）。
pub const BASELINE_7Z: &str = "25.01";
/// sidecar 缺失时的用户路径：不是让用户装组件，是让用户重下安装包。
pub const BROKEN_HINT: &str = "安装包可能损坏，请重新下载；自检：codesign -v NovaKit.app";
/// 开发期没跑取件脚本时的提示。
pub const DEV_HINT: &str = "开发期请先运行 scripts/fetch-binaries.sh";
/// 版本探测超时。
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// 组件从哪来。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// `.app/Contents/MacOS/<name>`，随包内嵌，优先级最高。
    Sidecar,
    /// 开发期 `src-tauri/binaries/<name>-<triple>`。
    Bundled,
    /// 老路径：PATH / Homebrew / `/usr/local/bin` 里的用户自装版本。
    Legacy,
}

impl Origin {
    /// 给 UI 与日志看的字符串。
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sidecar => "sidecar",
            Self::Bundled => "bundled",
            Self::Legacy => "legacy",
        }
    }
}

/// 定位结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    pub name: String,
    pub path: PathBuf,
    pub origin: Origin,
}

/// 版本自检结果；不匹配只记 warning，不阻断（手册 §6.7.4）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionCheck {
    pub expected: String,
    pub actual: Option<String>,
}

impl VersionCheck {
    #[must_use]
    pub fn matches(&self) -> bool {
        self.actual
            .as_deref()
            .is_some_and(|actual| actual.starts_with(&self.expected))
    }

    /// 不匹配时给日志/UI 的一句话。
    #[must_use]
    pub fn warning(&self) -> Option<String> {
        if self.matches() {
            return None;
        }
        Some(format!(
            "组件版本不符：期望 {}，实际 {}",
            self.expected,
            self.actual.as_deref().unwrap_or("无法读取")
        ))
    }
}

/// 定位组件：sidecar → 开发期 binaries → PATH。
pub fn locate(name: &str) -> Result<Located> {
    if name.trim().is_empty() {
        return Err(crate::invalid_input("组件名为空".to_string()));
    }
    for origin in origins() {
        for dir in candidate_dirs(origin) {
            if let Some(path) = find_in(&dir, name, origin) {
                return Ok(Located {
                    name: name.to_string(),
                    path,
                    origin,
                });
            }
        }
    }
    Err(NkError::new(3002).with_message(format!(
        "随包组件 {name} 不存在（已查 sidecar、binaries/、PATH）。{BROKEN_HINT}；{DEV_HINT}"
    )))
}

/// 查找顺序：sidecar 永远第一；开发期目录只在没打包时插进来；
/// PATH 兜底放最后（sidecar 命中时根本走不到这里）。
fn origins() -> Vec<Origin> {
    if in_app_bundle() {
        // 已打包：只认 sidecar。缺了就是安装包坏了（3002），
        // 不许被 Homebrew 或 PATH 里的别的 ffmpeg 顶替 —— 那等于 E-12 没做。
        return vec![Origin::Sidecar];
    }
    // 开发期（cargo run / cargo test）：sidecar 目录不存在，才轮到 binaries/ 与 PATH。
    vec![Origin::Sidecar, Origin::Bundled, Origin::Legacy]
}

/// 当前可执行文件是否已经在 `.app/Contents/MacOS/` 里（即已打包）。
///
/// 打包后的应用**不许**回落到源码树的 `src-tauri/binaries/`：
/// 那会让「安装包里少了 ffmpeg」在开发机上被掩盖，而到用户机器上才炸。
fn in_app_bundle() -> bool {
    std::env::current_exe()
        .map(|exe| exe.to_string_lossy().contains(".app/Contents/MacOS/"))
        .unwrap_or(false)
}

/// 某个来源的候选目录（按优先级）。
fn candidate_dirs(origin: Origin) -> Vec<PathBuf> {
    match origin {
        Origin::Sidecar => sidecar_dir().into_iter().collect(),
        Origin::Bundled => dev_binaries_dir().into_iter().collect(),
        Origin::Legacy => legacy_dirs(),
    }
}

/// 在目录里按来源规则找一个可执行文件。
fn find_in(dir: &Path, name: &str, origin: Origin) -> Option<PathBuf> {
    let candidate = match origin {
        // sidecar 由 Tauri 改名嵌入，文件名就是 <name>。
        Origin::Sidecar | Origin::Legacy => dir.join(name),
        // 开发期目录里带 target triple 后缀。
        Origin::Bundled => dir.join(format!("{name}-{}", target_triple())),
    };
    is_executable(&candidate).then_some(candidate)
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

/// sidecar 目录：可执行文件所在目录（`.app/Contents/MacOS/`）。
fn sidecar_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.parent().map(Path::to_path_buf)
}

/// 开发期目录：`<crate>/../../src-tauri/binaries`。
fn dev_binaries_dir() -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/binaries");
    dir.canonicalize().ok().or(Some(dir))
}

/// 老路径：PATH 各项 + Homebrew + `/usr/local/bin`。
fn legacy_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|value| std::env::split_paths(&value).collect())
        .unwrap_or_default();
    for extra in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"] {
        let dir = PathBuf::from(extra);
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// 本机 target triple，用于开发期文件名。
#[must_use]
pub fn target_triple() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "aarch64-apple-darwin"
    } else {
        "x86_64-apple-darwin"
    }
}

/// 组件是否可用于当前进程。
pub fn check_component(name: &str) -> Result<bool> {
    if name.trim().is_empty() {
        return Err(crate::invalid_input("组件名为空".to_string()));
    }
    Ok(locate(name).is_ok())
}

/// 组件缺失时的用户指引（保留旧入口，语义已改为「重下安装包」）。
pub fn install_component(name: &str) -> Result<()> {
    if name.trim().is_empty() {
        return Err(crate::invalid_input("组件名为空".to_string()));
    }
    Err(crate::component_missing(format!(
        "组件 {name} 需要随安装包分发，不提供在线安装。{BROKEN_HINT}"
    )))
}

/// 跑 `<bin> -version` 取版本号（第一行里的 `x.y` 段）。
#[must_use]
pub fn version_of(bin: &Path) -> Option<String> {
    let runner = StdRunner::default();
    // 7zz 的 `-version` 退出码是 7，无参数反而正常退出：两种都试，只看输出。
    for args in [vec!["-version".to_string()], Vec::new()] {
        let Ok(output) = runner.run(bin, &args, PROBE_TIMEOUT, 64 * 1024) else {
            continue;
        };
        let first = output
            .stdout
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or_default();
        if let Some(version) = extract_version(first) {
            return Some(version);
        }
    }
    None
}

/// 从 `ffmpeg version 7.1 Copyright ...` 里取 `7.1`。
fn extract_version(line: &str) -> Option<String> {
    line.split_whitespace()
        .find(|token| {
            let mut parts = token.split('.');
            let major = parts.next().unwrap_or_default();
            parts.next().is_some() && major.chars().all(|c| c.is_ascii_digit()) && !major.is_empty()
        })
        .map(|token| {
            token
                .trim_matches(|c: char| !c.is_ascii_digit() && c != '.')
                .to_string()
        })
}

/// 对已定位组件做版本自检。
#[must_use]
pub fn verify_version(located: &Located) -> VersionCheck {
    let expected = if located.name == FFMPEG {
        BASELINE_FFMPEG
    } else {
        BASELINE_7Z
    };
    VersionCheck {
        expected: expected.to_string(),
        actual: version_of(&located.path),
    }
}

#[cfg(test)]
#[path = "component_tests.rs"]
mod tests;
