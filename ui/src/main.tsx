// SPDX-License-Identifier: Apache-2.0

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { ShellApp } from "./shell/ShellApp";

const rootEl = document.getElementById("root");
if (!rootEl) {
  throw new Error("index.html 缺少 #root 挂载点");
}

createRoot(rootEl).render(
  <StrictMode>
    <ShellApp />
  </StrictMode>,
);
