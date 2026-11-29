// SPDX-License-Identifier: Apache-2.0

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { IPC_COMMAND_COUNT } from "./gen/ipc";

const rootEl = document.getElementById("root");
if (!rootEl) {
  throw new Error("index.html 缺少 #root 挂载点");
}

createRoot(rootEl).render(
  <StrictMode>
    <main
      style={{
        fontFamily:
          '-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", sans-serif',
        padding: 40,
        color: "#1b1b1f",
      }}
    >
      <h1 style={{ margin: 0, fontSize: 28 }}>NovaKit</h1>
      <p style={{ margin: "8px 0 0", color: "#5b5b66" }}>装完系统，只装这一套。</p>
      <p style={{ margin: "24px 0 0", fontSize: 14, color: "#5b5b66" }}>
        骨架就绪 · IPC 契约 {IPC_COMMAND_COUNT} 条命令
      </p>
    </main>
  </StrictMode>,
);
