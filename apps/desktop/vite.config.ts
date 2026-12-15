import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

const host = process.env.TAURI_DEV_HOST;

// Tauri adds the policy in tauri.conf.json only to the built app, because in
// development the window loads this server directly. So the server sends the same
// policy, plus what hot reload needs: its socket, and a nonce for inline tags.
const DEV_NONCE = "screenpilot-dev";
const DEV_CSP = [
  "default-src 'none'",
  `script-src 'self' 'nonce-${DEV_NONCE}'`,
  `style-src 'self' 'nonce-${DEV_NONCE}'`,
  "img-src 'self' data:",
  "font-src 'self'",
  "connect-src 'self' ws://localhost:1420 ipc: http://ipc.localhost",
  "base-uri 'none'",
  "form-action 'none'",
  "frame-ancestors 'none'",
].join("; ");

// The server settings follow the official Tauri template.
// https://vite.dev/config/
export default defineConfig(({ command }) => ({
  plugins: [react(), tailwindcss()],
  html: command === "serve" ? { cspNonce: DEV_NONCE } : {},

  // Keep Rust compiler errors visible in the terminal.
  clearScreen: false,
  server: {
    // Tauri expects a fixed port and fails if it is taken.
    port: 1420,
    strictPort: true,
    headers: { "Content-Security-Policy": DEV_CSP },
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    // The Tauri CLI rebuilds Rust changes; Vite should not watch them.
    watch: { ignored: ["**/src-tauri/**"] },
  },
}));
