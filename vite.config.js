import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

export default defineConfig({ plugins: [vue()], clearScreen: false, server: { port: 1427, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } } })
