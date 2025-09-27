import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Normalize TAURI_DEV_HOST to avoid IPv6 loopback (::1) binding issues on Windows
// @ts-expect-error process is a nodejs global
const rawHost = process.env.TAURI_DEV_HOST as string | undefined;
const normalizedHost = rawHost === "::1" ? "127.0.0.1" : rawHost;

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [react()],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: normalizedHost || false,
    hmr: normalizedHost
      ? {
          protocol: "ws",
          host: normalizedHost,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
