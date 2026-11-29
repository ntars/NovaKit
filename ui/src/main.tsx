// SPDX-License-Identifier: Apache-2.0

import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { IPC_COMMAND_COUNT } from "./gen/ipc";

interface PingResult {
  ok: boolean;
  version: string;
  uptime_ms: number;
}

type Bridge =
  | { state: "pending" }
  | { state: "ok"; result: PingResult }
  | { state: "error"; message: string };

const muted = { color: "#5b5b66" } as const;

function App() {
  const [bridge, setBridge] = useState<Bridge>({ state: "pending" });

  useEffect(() => {
    let alive = true;
    invoke<PingResult>("cmd_ping")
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

  return (
    <main
      style={{
        fontFamily:
          '-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", sans-serif',
        padding: 40,
        color: "#1b1b1f",
      }}
    >
      <h1 style={{ margin: 0, fontSize: 28 }}>NovaKit</h1>
      <p style={{ margin: "8px 0 0", ...muted }}>装完系统，只装这一套。</p>
      <p style={{ margin: "24px 0 0", fontSize: 14, ...muted }}>
        骨架就绪 · IPC 契约 {IPC_COMMAND_COUNT} 条命令
      </p>
      <p style={{ margin: "8px 0 0", fontSize: 14 }}>{describe(bridge)}</p>
    </main>
  );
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

const rootEl = document.getElementById("root");
if (!rootEl) {
  throw new Error("index.html 缺少 #root 挂载点");
}

createRoot(rootEl).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
