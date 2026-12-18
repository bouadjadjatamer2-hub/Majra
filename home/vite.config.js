import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Builds the React home as one ES module into docs/assets/home/app.js.
// docs/index.html is hand-written (kept in git) so the shared head, styles and
// the inner app pages stay untouched. The bundle is loaded by that shell.
export default defineConfig(({ mode }) => ({
  plugins: [react()],
  base: "./",
  // Library mode leaves `process.env` alone; R3F checks NODE_ENV at runtime.
  define: { "process.env.NODE_ENV": JSON.stringify(mode === "production" ? "production" : "development") },
  server: { fs: { allow: [".."] } },
  build: {
    outDir: "../docs/assets/home",
    emptyOutDir: true,
    target: "es2022",
    minify: "terser",
    terserOptions: { format: { comments: false } },
    chunkSizeWarningLimit: 2500,
    lib: {
      entry: "src/main.jsx",
      formats: ["es"],
      fileName: () => "app.js",
    },
    rollupOptions: {
      output: {
        assetFileNames: "assets/[name]-[hash][extname]",
        chunkFileNames: "chunks/[name]-[hash].js",
      },
    },
  },
}));
