import vue from '@vitejs/plugin-vue'
import tailwindcss from '@tailwindcss/vite'
import { defineConfig } from 'vitest/config'

const mobileHost = process.env.TAURI_DEV_HOST

export default defineConfig({
  plugins: [vue(), tailwindcss()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: mobileHost || '127.0.0.1',
  },
  build: {
    target: 'chrome111',
  },
  test: {
    environment: 'happy-dom',
  },
})
