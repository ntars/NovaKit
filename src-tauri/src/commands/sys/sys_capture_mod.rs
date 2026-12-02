//! T-M4-06 sys_capture：抓一张屏，叠加标注后落盘 png。

use super::NkError;
use novakit_core::proc::runner::StdRunner;
use novakit_image::annotate::Annotation;
use novakit_image::capture::{self, CaptureResult};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CaptureOut {
    pub path: String,
    pub bytes: usize,
    pub width: u32,
    pub height: u32,
    pub annotations: usize,
    /// 能力来源：`screencapture` = 调系统截屏工具。
    pub capability: &'static str,
}

pub fn resolve_target(target: Option<String>) -> Result<PathBuf, NkError> {
    match target {
        Some(path) => Ok(PathBuf::from(path)),
        None => {
            let home = std::env::var("HOME").map_err(|_| NkError::new(1001).with_message("拿不到 HOME".to_string()))?;
            let dir = PathBuf::from(home).join("Pictures").join("NovaKit");
            std::fs::create_dir_all(&dir).map_err(|e| NkError::new(1001).with_message(format!("创建目录失败：{e}")))?;
            Ok(dir.join(format!("shot-{}.png", now_millis())))
        }
    }
}

pub fn now_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_now_millis_returns_positive() {
        let ms = super::now_millis();
        assert!(ms > 0, "now_millis should return positive value");
    }

    #[test]
    fn test_resolve_target_with_path() {
        let result = super::resolve_target(Some("/tmp/test.png".to_string())).expect("ok");
        assert_eq!(result.to_string_lossy(), "/tmp/test.png");
    }

    #[test]
    fn test_resolve_target_default_creates_dir() {
        let result = super::resolve_target(None).expect("ok");
        assert!(result.to_string_lossy().contains("NovaKit"));
    }
}
