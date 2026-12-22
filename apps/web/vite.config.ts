import path from 'node:path'
import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig, loadEnv } from 'vite'

// The API is on the same origin as the UI: the web server (or this dev server) passes
// `/cf` on to votehub-server.
const proxy = { '/cf': process.env.VOTEHUB_API ?? 'http://127.0.0.1:8077' }

export default defineConfig(({ mode }) => ({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: { '@': path.resolve(import.meta.dirname, './src') },
  },
  // Without a mocked gear (src/api/mode.ts) the build leaves the mocks and their data out.
  define: { __MOCKS__: JSON.stringify(Object.values(loadEnv(mode, import.meta.dirname, 'VITE_API_')).includes('mock')) },
  build: { target: 'es2022' },
  server: { port: 5173, proxy },
  preview: { port: 4173, proxy },
}))
