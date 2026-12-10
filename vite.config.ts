import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

// Tauri 期望前端固定端口，且不能让文件监听扫到 src-tauri
export default defineConfig({
  plugins: [vue()],

  // 让 Tauri CLI 的日志不被 Vite 清屏冲掉
  clearScreen: false,

  server: {
    port: 1420,
    strictPort: true,
    host: false,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },

  build: {
    // Windows WebView2 基于 Chromium，无需向下兼容到老浏览器
    target: "chrome105",
    minify: "esbuild",
    sourcemap: false,
    chunkSizeWarningLimit: 800,
  },
});
