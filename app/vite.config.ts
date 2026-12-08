import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import wyw from "@wyw-in-js/vite";

// Tauri 开发时的约定:固定端口、不清屏(别挡住 Rust 的报错)、不监听 src-tauri
export default defineConfig(() => ({
  plugins: [
    react(),
    // Linaria:styled-components 写法,构建时抽成普通 CSS
    wyw({
      include: ["**/*.{ts,tsx}"],
      // WebView2 是 Chromium,用不着老前缀
      prefixer: false,
    }),
  ],
  clearScreen: false,
  server: {
    port: 5183,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
}));
