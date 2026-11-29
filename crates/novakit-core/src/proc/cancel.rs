// SPDX-License-Identifier: Apache-2.0

//! 取消信号。手册 752 推荐 tokio-util 的 `CancellationToken`；C0.8 是同步实现，
//! 这里给出同形 API（`cancel` / `is_cancelled`），将来接 JobQueue 可换成 tokio 版本而不改调用点。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// 可克隆的取消标记。`cancel()` 之后所有克隆都读到 `true`。
#[derive(Debug, Clone, Default)]
pub struct CancellationToken {
    flag: Arc<AtomicBool>,
}

impl CancellationToken {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}
