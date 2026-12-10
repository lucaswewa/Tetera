// The app, with its store, router and strings: built here so a test builds the same one.
import { createPinia } from 'pinia'
import { createApp, type App as VueApp } from 'vue'
import type { RouterHistory } from 'vue-router'
import App from './App.vue'
import { createStrings } from './i18n'
import { createAppRouter } from './router'

/** The app, not yet mounted. A test may give it another history than the page's hash. */
export function createTeteraApp(history?: RouterHistory): VueApp {
  return createApp(App).use(createPinia()).use(createAppRouter(history)).use(createStrings())
}
