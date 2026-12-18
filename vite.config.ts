import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";

// In a plain browser the UI talks to the Rust dev server (`npm run dev-server`) through this proxy.
// Ports differ from boxoffice-viewer (1420/8787), mail-viewer (1430/8797) and aim (1440/8807) so all can run at once.
export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: {
    port: 1450,
    strictPort: true,
    // Cargo writes the whole workspace's build output under the Vite root.
    // Tauri handles Rust source changes separately.
    watch: { ignored: ["**/target/**", "**/src-tauri/**", "**/crates/**"] },
    proxy: { "/api": "http://127.0.0.1:8817" },
  },
  build: { target: "es2022" },
});
