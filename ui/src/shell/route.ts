// SPDX-License-Identifier: Apache-2.0

//! 纯 hash 路由：不引第三方路由库，不碰存储（R-NOVA-12 前端只渲染）。

/** 当前界面位置。工具详情是 M1 唯一的二级页。 */
export type Route = { name: "home" } | { name: "tool"; id: string };

/**
 * 解析 `location.hash`。
 *
 * - `#/tool/file.hash` → 工具详情
 * - `#/`、空串、无法识别 → 主页
 */
export function parseRoute(hash: string): Route {
  const matched = /^#\/tool\/([^/]+)$/.exec(hash);
  const id = matched?.[1];
  return id ? { name: "tool", id: decodeURIComponent(id) } : { name: "home" };
}

/** 工具卡片的链接地址（交给 `<a href>`，点击后由 hashchange 驱动重渲染）。 */
export function toolHref(id: string): string {
  return `#/tool/${encodeURIComponent(id)}`;
}

/** 主页地址。 */
export const HOME_HREF = "#/";
