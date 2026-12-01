// SPDX-License-Identifier: Apache-2.0

// 破坏性操作二次确认框（T-M3-03）。
//!
// 约束（手册 §4.5 R-NOVA-10）：
// 1. 默认焦点在「取消」，回车不会误触；
// 2. 必须显示**完整目标列表与总数**，不允许只说「确定吗」；
// 3. `Esc` 等同取消；
// 4. 令牌由后端 `ConfirmGate::issue` 签发，前端只负责透传——删改 UI 也绕不过后端校验。

import { useEffect, useRef } from "react";
import type { CSSProperties } from "react";

/** 一次待确认的破坏性操作。`token` 来自后端 `issue_confirm` 的返回。 */
export interface ConfirmRequest {
  action: string;
  title: string;
  targets: string[];
  token: string;
}

const MAX_VISIBLE_TARGETS = 8;

const OVERLAY: CSSProperties = {
  position: "fixed",
  inset: 0,
  background: "rgba(9, 12, 20, 0.72)",
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  zIndex: 50,
};

const PANEL: CSSProperties = {
  width: "min(560px, 92vw)",
  background: "#111726",
  border: "1px solid #2a3350",
  borderRadius: 12,
  padding: 20,
  color: "#e6e9f2",
  boxShadow: "0 24px 60px rgba(0, 0, 0, 0.45)",
};

const LIST: CSSProperties = {
  margin: "10px 0 0",
  padding: "8px 10px",
  listStyle: "none",
  maxHeight: 200,
  overflowY: "auto",
  background: "#0c1120",
  border: "1px solid #222a42",
  borderRadius: 8,
  fontSize: 12,
  lineHeight: 1.7,
  fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
};

export function ConfirmDialog({
  request,
  onCancel,
  onConfirm,
}: {
  request: ConfirmRequest | null;
  onCancel: () => void;
  onConfirm: (request: ConfirmRequest) => void;
}) {
  const cancelRef = useRef<HTMLButtonElement>(null);
  const token = request?.token ?? "";

  useEffect(() => {
    if (token === "") return;
    cancelRef.current?.focus();
  }, [token]);

  useEffect(() => {
    if (token === "") return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onCancel();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [token, onCancel]);

  if (request === null) return null;

  const visible = request.targets.slice(0, MAX_VISIBLE_TARGETS);
  const hidden = request.targets.length - visible.length;

  return (
    <div style={OVERLAY} role="presentation" onClick={onCancel}>
      <div
        style={PANEL}
        role="dialog"
        aria-modal="true"
        aria-labelledby="confirm-title"
        onClick={(event) => event.stopPropagation()}
      >
        <h2 id="confirm-title" style={{ margin: 0, fontSize: 16 }}>
          {request.title}
        </h2>
        <p style={{ margin: "8px 0 0", fontSize: 12, color: "#98a2bd" }}>
          动作 <code>{request.action}</code> 会改动磁盘上 {request.targets.length} 个对象，无法撤销。
        </p>
        <ul style={LIST}>
          {visible.map((target) => (
            <li key={target} title={target} style={{ overflowWrap: "anywhere" }}>
              {target}
            </li>
          ))}
          {hidden > 0 ? (
            <li style={{ color: "#98a2bd" }}>…… 还有 {hidden} 个未列出</li>
          ) : null}
        </ul>
        <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 18 }}>
          <button ref={cancelRef} type="button" onClick={onCancel} style={{ padding: "6px 16px" }}>
            取消
          </button>
          <button
            type="button"
            onClick={() => onConfirm(request)}
            style={{ padding: "6px 16px", background: "#b4342e", color: "#fff", border: 0, borderRadius: 6 }}
          >
            确认执行
          </button>
        </div>
      </div>
    </div>
  );
}
