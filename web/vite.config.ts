// Vite builds the app, and Vitest tests it (ADR-0035).
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vitest/config'
import { recordPackages } from './vite/packages'

export default defineConfig({
  // Relative, so the same build runs at a server's root or under a folder.
  base: './',
  plugins: [vue(), recordPackages()],
  resolve: {
    alias: { '@': new URL('./src', import.meta.url).pathname },
  },
  // vue-i18n's build-time switches: the Composition API only, no devtools in production.
  define: {
    __VUE_I18N_FULL_INSTALL__: true,
    __VUE_I18N_LEGACY_API__: false,
    __INTLIFY_PROD_DEVTOOLS__: false,
  },
  server: { port: 8380, strictPort: true },
  build: { target: 'es2023', sourcemap: true },
  test: {
    environment: 'happy-dom',
    include: ['src/**/*.test.ts', 'eslint/**/*.test.ts', 'vite/**/*.test.ts'],
    setupFiles: ['test/setup.ts'],
    restoreMocks: true,
  },
})
