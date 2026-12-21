// The app, with its store, router and strings: built here so a test builds the same one.
import { createPinia } from 'pinia'
import { createApp, type App as VueApp } from 'vue'
import type { RouterHistory } from 'vue-router'
import { API, Api } from '../api/client'
import { CONNECTION, Connection } from '../api/connection'
import { browserPreviews, PREVIEWS, type Previews } from '../api/preview/client'
import { SOCKETS, Sockets } from '../api/sockets'
import { LOOK_HOST, useLook, type LookHost } from '../features/theme/look'
import { browserComputer } from '../host/scheme'
import { browserStorage, KEPT } from '../host/storage'
import App from './App.vue'
import { createStrings } from './i18n'
import { createAppRouter } from './router'

/** The look's host in the page: the browser's storage, the computer's scheme, the root. */
function pageLook(): LookHost {
  return { kept: browserStorage, computer: browserComputer, root: document.documentElement }
}

/**
 * The app, not yet mounted, its look applied to the root from the start, and the client and the
 * connection for its features, to the server that served the page. A test may give it another
 * history than the page's hash, another host for the look, another client, other sockets and
 * other previews.
 */
export function createTeteraApp(
  history?: RouterHistory,
  look: LookHost = pageLook(),
  api: Api = new Api(globalThis.location.origin),
  sockets: Sockets = new Sockets(globalThis.location.origin),
  previews: Previews = browserPreviews(globalThis.location.origin),
): VueApp {
  const pinia = createPinia()
  const app = createApp(App).use(pinia).use(createAppRouter(history)).use(createStrings())
  app.provide(LOOK_HOST, look)
  app.provide(KEPT, look.kept)
  app.provide(API, api)
  app.provide(SOCKETS, sockets)
  app.provide(PREVIEWS, previews)
  // Started by the first feature that asks for it.
  app.provide(CONNECTION, new Connection(api, sockets))
  useLook(pinia)
  return app
}
