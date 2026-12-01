// SPDX-License-Identifier: Apache-2.0

//! 外壳纯函数的自测（T-M1-03 / T-M1-04 的可复现证据）。
//!
//! 运行：`node tool/run-ui-selftest.mjs`（内部用 esbuild 打包后 node 执行）。
//! 只测纯函数：路由解析、工具过滤。DOM 交互（Cmd+K、点击、回车）由真机手记覆盖。

import { filterTools } from "../ui/src/shell/filter";
import { parseRoute, toolHref } from "../ui/src/shell/route";
import { TOOL_COUNT } from "../ui/src/gen/ipc";

let failed = 0;

function check(name: string, condition: boolean, detail?: unknown): void {
  if (condition) {
    console.log(`PASS ${name}`);
    return;
  }
  failed += 1;
  console.log(`FAIL ${name} ${detail === undefined ? "" : JSON.stringify(detail)}`);
}

check("契约工具数 = 36", TOOL_COUNT === 36, TOOL_COUNT);
check("空 hash → 主页", parseRoute("").name === "home");
check("#/ → 主页", parseRoute("#/").name === "home");

const detail = parseRoute("#/tool/file.hash");
check(
  "#/tool/file.hash → 详情",
  detail.name === "tool" && detail.id === "file.hash",
  detail,
);
check("toolHref 可往返", parseRoute(toolHref("text.json")).name === "tool");

check("空查询返回全部", filterTools("").length === 36, filterTools("").length);
check("前缀 hash → file.hash", filterTools("hash").map((t) => t.id).join(",") === "file.hash");
check(
  "json → 命中 text.json",
  filterTools("json").some((t) => t.id === "text.json"),
  filterTools("json").map((t) => t.id),
);
check("大小写无关", filterTools("JSON").some((t) => t.id === "text.json"));
check("zzz → 无匹配", filterTools("zzz").length === 0);
check("按标题中文匹配", filterTools("哈希").some((t) => t.id === "file.hash"));

if (failed > 0) {
  console.error(`\n${failed} 条断言失败`);
  process.exit(1);
}
console.log("\n全部通过");
