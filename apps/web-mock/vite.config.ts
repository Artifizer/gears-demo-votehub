import path from 'node:path'
import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// The API is on the same origin as the UI: the web server (or this dev server) passes
// `/cf` on to votehub-server.
const proxy = { '/cf': process.env.VOTEHUB_API ?? 'http://127.0.0.1:8077' }

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: { '@': path.resolve(import.meta.dirname, './src') },
  },
  build: { target: 'es2022' },
  server: { port: 5173, proxy },
  preview: { port: 4173, proxy },
})
