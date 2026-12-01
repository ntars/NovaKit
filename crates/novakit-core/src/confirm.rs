// SPDX-License-Identifier: Apache-2.0

//! `confirm.rs`（T-M3-03）：破坏性操作的二次确认——**后端强制校验**，不是只靠前端弹窗。
//!
//! 流程：
//! 1. 前端先预演，拿到受影响目标列表；
//! 2. 后端 `issue()` 签发**一次性**令牌，绑定「动作 + 排序后的目标列表」；
//! 3. 用户在 UI 点「确认」（默认焦点在取消）；
//! 4. 前端带令牌调用，后端 `verify()` 校验动作、目标列表、是否用过。
//!
//! 为什么后端也要校验：命令可以被 `invoke` 直接调用，前端弹窗只是 UI 约束。

use crate::error::NkError;
use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub token: String,
    pub action: String,
    /// 已排序，比较时与排序后的入参对比。
    pub targets: Vec<String>,
    pub issued_at_ms: u64,
}

/// 进程内令牌表；一次性，用过即删。
#[derive(Debug, Default)]
pub struct ConfirmGate {
    tickets: Mutex<BTreeMap<String, Ticket>>,
    seq: Mutex<u64>,
}

impl ConfirmGate {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 签发一次性令牌。
    pub fn issue(&self, action: &str, targets: &[String]) -> Ticket {
        let mut sorted = targets.to_vec();
        sorted.sort();
        let seq = bump(&self.seq);
        let token = token_for(action, &sorted, seq);
        let ticket = Ticket {
            token: token.clone(),
            action: action.to_string(),
            targets: sorted,
            issued_at_ms: now_ms(),
        };
        if let Ok(mut map) = self.tickets.lock() {
            map.insert(token, ticket.clone());
        }
        ticket
    }

    /// 校验并**消费**令牌；任何不匹配都是 `1001`。
    pub fn verify(&self, action: &str, targets: &[String], token: &str) -> Result<Ticket, NkError> {
        if token.trim().is_empty() {
            return Err(deny("未带确认令牌：破坏性操作必须先在 UI 上确认"));
        }
        let mut sorted = targets.to_vec();
        sorted.sort();
        let mut map = self
            .tickets
            .lock()
            .map_err(|_| deny("确认令牌表不可用，拒绝执行"))?;
        let Some(ticket) = map.remove(token) else {
            return Err(deny("确认令牌无效或已被使用"));
        };
        if ticket.action != action {
            return Err(deny(format!(
                "令牌绑定的是 {}，不是 {action}",
                ticket.action
            )));
        }
        if ticket.targets != sorted {
            return Err(deny("目标列表与令牌不一致（可能被篡改）"));
        }
        Ok(ticket)
    }

    /// 当前未消费令牌数（测试与自检用）。
    #[must_use]
    pub fn pending(&self) -> usize {
        self.tickets.lock().map_or(0, |map| map.len())
    }
}

fn deny(message: impl Into<String>) -> NkError {
    NkError::new(1001).with_message(message)
}

fn bump(seq: &Mutex<u64>) -> u64 {
    match seq.lock() {
        Ok(mut guard) => {
            *guard = guard.saturating_add(1);
            *guard
        }
        Err(poisoned) => {
            let mut guard = poisoned.into_inner();
            *guard = guard.saturating_add(1);
            *guard
        }
    }
}

fn token_for(action: &str, targets: &[String], seq: u64) -> String {
    let mut hasher = DefaultHasher::new();
    action.hash(&mut hasher);
    targets.join("\u{0}").hash(&mut hasher);
    seq.hash(&mut hasher);
    now_ms().hash(&mut hasher);
    std::process::id().hash(&mut hasher);
    format!("{:016x}{:016x}", hasher.finish(), seq)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |delta| {
            u64::try_from(delta.as_millis()).unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets() -> Vec<String> {
        vec!["/tmp/a.txt".to_string(), "/tmp/b.txt".to_string()]
    }

    #[test]
    fn test_missing_token_is_1001() {
        let gate = ConfirmGate::new();
        let err = gate.verify("file.rename", &targets(), "").unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("未带确认令牌"), "{}", err.message);
    }

    #[test]
    fn test_issued_token_passes_once() {
        let gate = ConfirmGate::new();
        let ticket = gate.issue("file.rename", &targets());
        assert!(
            gate.verify("file.rename", &targets(), &ticket.token)
                .is_ok()
        );
        let second = gate
            .verify("file.rename", &targets(), &ticket.token)
            .unwrap_err();
        assert_eq!(second.code, 1001, "令牌必须一次性");
        assert_eq!(gate.pending(), 0);
    }

    #[test]
    fn test_tampered_targets_are_rejected() {
        let gate = ConfirmGate::new();
        let ticket = gate.issue("file.rename", &targets());
        let mut tampered = targets();
        tampered.push("/etc/passwd".to_string());
        let err = gate
            .verify("file.rename", &tampered, &ticket.token)
            .unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("不一致"), "{}", err.message);
    }

    #[test]
    fn test_action_mismatch_is_rejected() {
        let gate = ConfirmGate::new();
        let ticket = gate.issue("file.rename", &targets());
        let err = gate
            .verify("file.delete", &targets(), &ticket.token)
            .unwrap_err();
        assert_eq!(err.code, 1001);
        assert!(err.message.contains("file.rename"), "{}", err.message);
    }

    #[test]
    fn test_order_does_not_matter() {
        let gate = ConfirmGate::new();
        let ticket = gate.issue("file.rename", &targets());
        let mut reversed = targets();
        reversed.reverse();
        assert!(gate.verify("file.rename", &reversed, &ticket.token).is_ok());
    }
}
