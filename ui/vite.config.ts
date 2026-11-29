import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// 构建产物落到仓库根 dist/，与 src-tauri/tauri.conf.json 的 build.frontendDist 一致。
export default defineConfig({
  plugins: [react()],
  base: "./",
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "es2022",
  },
  server: {
    port: 1420,
    strictPort: true,
  },
  clearScreen: false,
});
