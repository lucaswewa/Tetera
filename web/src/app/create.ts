// The app, with its store, router and strings: built here so a test builds the same one.
import { createPinia } from 'pinia'
import { createApp, type App as VueApp } from 'vue'
import type { RouterHistory } from 'vue-router'
import { LOOK_HOST, useLook, type LookHost } from '../features/theme/look'
import { browserComputer } from '../host/scheme'
import { browserStorage } from '../host/storage'
import App from './App.vue'
import { createStrings } from './i18n'
import { createAppRouter } from './router'

/** The look's host in the page: the browser's storage, the computer's scheme, the root. */
function pageLook(): LookHost {
  return { kept: browserStorage, computer: browserComputer, root: document.documentElement }
}

/**
 * The app, not yet mounted, its look applied to the root from the start. A test may give it
 * another history than the page's hash, and another host for the look.
 */
export function createTeteraApp(history?: RouterHistory, look: LookHost = pageLook()): VueApp {
  const pinia = createPinia()
  const app = createApp(App).use(pinia).use(createAppRouter(history)).use(createStrings())
  app.provide(LOOK_HOST, look)
  useLook(pinia)
  return app
}
