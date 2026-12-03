import { defineConfig, type Plugin } from 'vite'
import react from '@vitejs/plugin-react'

function developmentCspRelief(): Plugin {
  return {
    name: 'local-subtitler-development-csp-relief',
    transformIndexHtml: {
      order: 'pre',
      handler(html, context) {
        if (!context.server) return html
        return html.replace(/\s*<meta http-equiv="Content-Security-Policy"[^>]*>/, '')
      },
    },
  }
}

export default defineConfig({
  base: process.env.BASE_PATH || '/',
  plugins: [react(), developmentCspRelief()],
  build: {
    sourcemap: true,
    target: 'es2022',
  },
})
