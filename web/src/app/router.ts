// The routes. Hash routes, so the server needs no route but the page and its files; each tab
// is its own chunk, loaded when first opened (ADR-0035).
import { createRouter, createWebHashHistory, type Router, type RouterHistory } from 'vue-router'

/** The app's router, on the page's hash unless `history` is given. */
export function createAppRouter(history: RouterHistory = createWebHashHistory()): Router {
  return createRouter({
    history,
    routes: [
      {
        path: '/',
        name: 'welcome',
        component: () => import('../features/welcome/WelcomePage.vue'),
      },
    ],
  })
}
