// Vite builds the app, and Vitest tests it (ADR-0035).
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vitest/config'
import { recordPackages } from './vite/packages.ts'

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
  // Everything the build makes but index.html goes under assets/, the only folder the server
  // serves (ADR-0036): no public folder copied beside it.
  publicDir: false,
  build: {
    target: 'es2023',
    // The browsers with light-dark() (ADR-0037), so the tokens ship as written and their reader
    // reads what ships: for older ones, lightningcss would rewrite them, settled where each is
    // declared rather than where it is used.
    cssTarget: ['chrome123', 'edge123', 'firefox120', 'safari17.5'],
    sourcemap: true,
    assetsDir: 'assets',
  },
  test: {
    environment: 'happy-dom',
    include: [
      'src/**/*.test.ts',
      'eslint/**/*.test.ts',
      'vite/**/*.test.ts',
      'scripts/**/*.test.ts',
      'test/**/*.test.ts',
    ],
    setupFiles: ['test/setup.ts'],
    restoreMocks: true,
    // The tokens' tests read the stylesheets as text: Vitest empties CSS it isn't told to keep.
    css: { include: [/\.css(\?|$)/] },
  },
})
