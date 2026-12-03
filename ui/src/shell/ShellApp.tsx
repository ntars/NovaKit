// SPDX-License-Identifier: Apache-2.0

//! M1 外壳：顶部搜索 + 36 项工具网格 + 工具详情路由。
//!
//! 三条约束：
//! 1. 清单只有一个来源 —— `gen/ipc.ts` 的 `TOOL_ENTRIES`（由 `contracts/tools.json` 生成）。
//! 2. 路由是纯 hash（`route.ts`），不引路由库、不写存储。
//! 3. 界面只渲染：任何数据都来自 IPC，`check-ui` 禁止 fetch/storage。

import { useEffect, useMemo, useState } from "react";
import type { CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { IPC_COMMAND_COUNT, TOOL_COUNT } from "../gen/ipc";
import type { ToolSpec, ToolTier } from "../gen/ipc";
import { filterTools } from "./filter";
import { CommandPalette } from "./palette";
import { HOME_HREF, parseRoute, toolHref } from "./route";
import type { Route } from "./route";

interface PingResult {
  ok: boolean;
  version: string;
  uptime_ms: number;
}

type Bridge =
  | { state: "pending" }
  | { state: "ok"; result: PingResult }
  | { state: "error"; message: string };

const muted: CSSProperties = { color: "#5b5b66" };
const mono: CSSProperties = { fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace" };

const TIER_TEXT: Record<ToolTier, string> = {
  T0: "T0 · 本地",
  T1: "T1 · 系统",
  T2: "T2 · 随包组件",
  T3: "T3 · 实验",
};

const TIER_COLOR: Record<ToolTier, string> = {
  T0: "#1f6feb",
  T1: "#8250df",
  T2: "#bf6a02",
  T3: "#b35900",
};

/** 外壳。M1-04 会在这里挂 `Cmd+K` 命令面板。 */
export function ShellApp() {
  const [route, setRoute] = useState<Route>(() => parseRoute(window.location.hash));
  const [query, setQuery] = useState("");
  const [paletteOpen, setPaletteOpen] = useState(false);

  useEffect(() => {
    const onHashChange = () => setRoute(parseRoute(window.location.hash));
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  // Cmd+K / Ctrl+K 全局唤起（T-M1-04）；输入框里也生效，故用捕获阶段。
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setPaletteOpen((open) => !open);
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, []);

  return (
    <div style={{ minHeight: "100vh", background: "#f6f7f9", color: "#1b1b1f" }}>
      <Header query={query} onQueryChange={setQuery} />
      <main style={{ maxWidth: 1040, margin: "0 auto", padding: "24px 24px 64px" }}>
        {route.name === "home" ? (
          <Home query={query} />
        ) : (
          <ToolDetail id={route.id} />
        )}
      </main>
      <Footer />
      <CommandPalette open={paletteOpen} onClose={() => setPaletteOpen(false)} />
    </div>
  );
}

function Header(props: { query: string; onQueryChange: (next: string) => void }) {
  return (
    <header
      style={{
        position: "sticky",
        top: 0,
        zIndex: 10,
        background: "rgba(246,247,249,0.92)",
        backdropFilter: "saturate(180%) blur(8px)",
        borderBottom: "1px solid #e4e6eb",
      }}
    >
      <div
        style={{
          maxWidth: 1040,
          margin: "0 auto",
          padding: "16px 24px",
          display: "flex",
          alignItems: "center",
          gap: 16,
        }}
      >
        <a href={HOME_HREF} style={{ textDecoration: "none", color: "inherit" }}>
          <strong style={{ fontSize: 18, letterSpacing: 0.2 }}>NovaKit</strong>
        </a>
        <span style={{ ...muted, fontSize: 13 }}>装完系统，只装这一套</span>
        <input
          aria-label="搜索工具"
          autoFocus
          value={props.query}
          onChange={(event) => props.onQueryChange(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Escape") props.onQueryChange("");
          }}
          placeholder={`搜索 ${TOOL_COUNT} 个工具（名称或 id）`}
          style={{
            marginLeft: "auto",
            width: 280,
            padding: "8px 12px",
            fontSize: 14,
            border: "1px solid #d8dbe2",
            borderRadius: 8,
            background: "#fff",
            outline: "none",
          }}
        />
      </div>
    </header>
  );
}

function Home(props: { query: string }) {
  const tools = useMemo(() => filterTools(props.query), [props.query]);
  const filtering = props.query.trim().length > 0;

  return (
    <section>
      <p style={{ margin: "0 0 16px", fontSize: 13, ...muted }}>
        {filtering
          ? `匹配 ${tools.length} / ${TOOL_COUNT} 项`
          : `${TOOL_COUNT} 项工具 · 全部本地运行 · 零联网`}
      </p>
      {tools.length === 0 ? (
        <p style={{ fontSize: 15 }}>无匹配</p>
      ) : (
        <div
          style={{
            display: "grid",
            gridTemplateColumns: "repeat(auto-fill, minmax(232px, 1fr))",
            gap: 12,
          }}
        >
          {tools.map((tool) => (
            <ToolCard key={tool.id} tool={tool} />
          ))}
        </div>
      )}
    </section>
  );
}

function ToolCard(props: { tool: ToolSpec }) {
  const { tool } = props;
  return (
    <a
      href={toolHref(tool.id)}
      style={{
        display: "block",
        padding: "14px 16px",
        borderRadius: 10,
        border: "1px solid #e4e6eb",
        background: "#fff",
        textDecoration: "none",
        color: "inherit",
        boxShadow: "0 1px 2px rgba(16,24,40,0.04)",
      }}
    >
      <div style={{ display: "flex", alignItems: "baseline", gap: 8 }}>
        <strong style={{ fontSize: 15 }}>{tool.title}</strong>
        <span style={{ marginLeft: "auto", fontSize: 11, color: TIER_COLOR[tool.tier] }}>
          {TIER_TEXT[tool.tier]}
        </span>
      </div>
      <div style={{ marginTop: 6, fontSize: 12, ...muted, ...mono }}>{tool.id}</div>
    </a>
  );
}

function ToolDetail(props: { id: string }) {
  const tool = useMemo(() => filterTools("").find((item) => item.id === props.id), [props.id]);

  if (!tool) {
    return (
      <section>
        <h2 style={{ margin: 0, fontSize: 20 }}>未知工具</h2>
        <p style={{ ...muted, fontSize: 14 }}>
          契约里没有 <code style={mono}>{props.id}</code>。
        </p>
        <a href={HOME_HREF} style={{ fontSize: 14 }}>
          ← 返回全部工具
        </a>
      </section>
    );
  }

  return (
    <section>
      <a href={HOME_HREF} style={{ fontSize: 13, ...muted, textDecoration: "none" }}>
        ← 返回全部工具
      </a>
      <h2 style={{ margin: "12px 0 4px", fontSize: 24 }}>{tool.title}</h2>
      <p style={{ margin: 0, fontSize: 13, ...mono, ...muted }}>{tool.id}</p>
      <p style={{ margin: "8px 0 0", fontSize: 13, color: TIER_COLOR[tool.tier] }}>
        {TIER_TEXT[tool.tier]}
      </p>
      <p style={{ margin: "20px 0 0", fontSize: 14 }}>
        界面入口已就绪，后端实现随后续阶段接入（C1.x 起逐工具注册真实命令）。
      </p>
    </section>
  );
}

function Footer() {
  const bridge = usePing();
  return (
    <footer style={{ borderTop: "1px solid #e4e6eb", padding: "16px 24px" }}>
      <p style={{ margin: 0, fontSize: 12, ...muted, textAlign: "center" }}>
        骨架就绪 · IPC 契约 {IPC_COMMAND_COUNT} 条命令 · {describe(bridge)}
      </p>
    </footer>
  );
}

function usePing(): Bridge {
  const [bridge, setBridge] = useState<Bridge>({ state: "pending" });

  useEffect(() => {
    let alive = true;
    invoke<PingResult>("cmd_sys_ping")
      .then((result) => {
        if (alive) setBridge({ state: "ok", result });
      })
      .catch((err: unknown) => {
        if (alive) setBridge({ state: "error", message: String(err) });
      });
    return () => {
      alive = false;
    };
  }, []);

  return bridge;
}

function describe(bridge: Bridge): string {
  switch (bridge.state) {
    case "pending":
      return "IPC 探针中…";
    case "ok":
      return `IPC 已连通 · v${bridge.result.version} · 已运行 ${bridge.result.uptime_ms}ms`;
    case "error":
      return `IPC 未连通：${bridge.message}`;
  }
}
