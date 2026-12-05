import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  server: {
    // Dev: /api/* diteruskan ke backend (Laravel Rust) di :8080.
    // Produksi: reverse proxy yang sama — klien TIDAK PERNAH memanggil
    // api.mangadex.org / uploads.mangadex.org langsung (QA-04).
    proxy: {
      "/api": "http://localhost:8080",
    },
  },
});
