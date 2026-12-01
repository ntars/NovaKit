// SPDX-License-Identifier: Apache-2.0

//! `Cmd+K` 命令面板（T-M1-04）。
//!
//! - 唤起：`Cmd+K` / `Ctrl+K`（由 `ShellApp` 捕获并翻转 `open`）
//! - 输入过滤：复用 `filter.ts`（id 或标题子串，大小写无关）
//! - 键盘：↑/↓ 移动、Enter 跳转、Esc 关闭
//! - 不引第三方 fuzzy 库；匹配退化为前缀/子串也满足验收

import { useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent as ReactKeyboardEvent } from "react";
import type { ToolSpec } from "../gen/ipc";
import { filterTools } from "./filter";
import { toolHref } from "./route";

const muted: CSSProperties = { color: "#5b5b66" };
const mono: CSSProperties = {
  fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
};

/** 一次最多展示多少条；其余靠继续输入收窄。 */
const MAX_ROWS = 8;

export function CommandPalette(props: { open: boolean; onClose: () => void }) {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  const matches = useMemo(() => filterTools(query), [query]);

  // 每次打开都回到干净状态，并抢焦点。
  useEffect(() => {
    if (!props.open) return;
    setQuery("");
    setActive(0);
    inputRef.current?.focus();
  }, [props.open]);

  // 结果集变化时把选中项拉回合法区间。
  useEffect(() => {
    setActive((current) => (current < matches.length ? current : 0));
  }, [matches.length]);

  if (!props.open) {
    return null;
  }

  const run = (tool: ToolSpec | undefined) => {
    if (!tool) return;
    const next = toolHref(tool.id);
    props.onClose();
    if (window.location.hash === next) {
      window.dispatchEvent(new HashChangeEvent("hashchange"));
    } else {
      window.location.hash = next;
    }
  };

  const onKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    switch (event.key) {
      case "Escape":
        event.preventDefault();
        props.onClose();
        break;
      case "ArrowDown":
        event.preventDefault();
        setActive((current) => (matches.length === 0 ? 0 : (current + 1) % matches.length));
        break;
      case "ArrowUp":
        event.preventDefault();
        setActive((current) =>
          matches.length === 0 ? 0 : (current - 1 + matches.length) % matches.length,
        );
        break;
      case "Enter":
        event.preventDefault();
        run(matches[active]);
        break;
      default:
        break;
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="命令面板"
      onKeyDown={onKeyDown}
      onClick={props.onClose}
      style={{
        position: "fixed",
        inset: 0,
        zIndex: 100,
        background: "rgba(16,24,40,0.32)",
        display: "flex",
        alignItems: "flex-start",
        justifyContent: "center",
        paddingTop: "12vh",
      }}
    >
      <div
        onClick={(event) => event.stopPropagation()}
        style={{
          width: 520,
          maxWidth: "92vw",
          background: "#fff",
          borderRadius: 12,
          boxShadow: "0 18px 48px rgba(16,24,40,0.24)",
          overflow: "hidden",
        }}
      >
        <input
          ref={inputRef}
          aria-label="命令面板搜索"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder="输入工具名称或 id…"
          style={{
            width: "100%",
            boxSizing: "border-box",
            padding: "14px 16px",
            fontSize: 15,
            border: "none",
            borderBottom: "1px solid #eef0f3",
            outline: "none",
          }}
        />
        <ul style={{ listStyle: "none", margin: 0, padding: 6, maxHeight: 320, overflowY: "auto" }}>
          {matches.length === 0 ? (
            <li style={{ padding: "12px 12px", fontSize: 14, ...muted }}>无匹配</li>
          ) : (
            matches.slice(0, MAX_ROWS).map((tool, index) => (
              <li key={tool.id}>
                <button
                  type="button"
                  onMouseEnter={() => setActive(index)}
                  onClick={() => run(tool)}
                  style={{
                    display: "flex",
                    width: "100%",
                    alignItems: "baseline",
                    gap: 10,
                    padding: "9px 12px",
                    border: "none",
                    borderRadius: 8,
                    background: index === active ? "#eef4ff" : "transparent",
                    cursor: "pointer",
                    textAlign: "left",
                    fontSize: 14,
                    color: "inherit",
                  }}
                >
                  <span>{tool.title}</span>
                  <span style={{ marginLeft: "auto", fontSize: 12, ...muted, ...mono }}>
                    {tool.id}
                  </span>
                </button>
              </li>
            ))
          )}
        </ul>
        <div
          style={{
            padding: "8px 14px",
            borderTop: "1px solid #eef0f3",
            fontSize: 11,
            ...muted,
            display: "flex",
            gap: 12,
          }}
        >
          <span>↑↓ 选择</span>
          <span>↵ 打开</span>
          <span>esc 关闭</span>
          <span style={{ marginLeft: "auto" }}>
            匹配 {matches.length} 项{matches.length > MAX_ROWS ? `（显示前 ${MAX_ROWS}）` : ""}
          </span>
        </div>
      </div>
    </div>
  );
}
