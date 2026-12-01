// SPDX-License-Identifier: Apache-2.0

//! 工具清单过滤：只按 id 与标题做大小写无关的子串匹配。
//!
//! 清单来自 `gen/ipc.ts` 的 `TOOL_ENTRIES`（由 `contracts/tools.json` 生成），
//! 这里绝不另抄一份 id 列表（T-M1-03 失败回退：不许在 TS 再抄清单）。

import { TOOL_ENTRIES } from "../gen/ipc";
import type { ToolSpec } from "../gen/ipc";

/** 空查询返回全部工具；否则返回 id 或标题命中的子集（保持契约顺序）。 */
export function filterTools(query: string): readonly ToolSpec[] {
  const needle = query.trim().toLowerCase();
  if (!needle) {
    return TOOL_ENTRIES;
  }
  return TOOL_ENTRIES.filter(
    (tool) =>
      tool.id.toLowerCase().includes(needle) || tool.title.toLowerCase().includes(needle),
  );
}
