import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// Tauri 期望固定端口；非 Tauri 环境下也可直接打开 http://127.0.0.1:1420 预览界面。
export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
  },
  build: {
    target: "es2022",
    sourcemap: false,
    // 桌面端从本地磁盘加载，主包体积不影响首屏；放宽默认 500 kB 的告警阈值。
    // 主要是 libphonenumber-js 的号码元数据（区号/校验/格式化）。
    chunkSizeWarningLimit: 800,
  },
});
