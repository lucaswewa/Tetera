// The routes. Hash routes, so the server needs no route but the page and its files; each tab
// is its own chunk, loaded when first opened (ADR-0035).
import { defineAsyncComponent } from 'vue'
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
      // The developer's gallery, not in the rail (ADR-0037).
      {
        path: '/dev/gallery',
        name: 'gallery',
        component: () => import('../features/dev/GalleryPage.vue'),
        props: {
          chooser: defineAsyncComponent(() => import('../features/theme/LookChooser.vue')),
        },
      },
      {
        path: '/dev/gallery/controls',
        name: 'controls',
        component: () => import('../features/dev/ControlsPage.vue'),
      },
      {
        path: '/dev/gallery/choosers',
        name: 'choosers',
        component: () => import('../features/dev/ChoosersPage.vue'),
      },
      {
        path: '/dev/gallery/overlays',
        name: 'overlays',
        component: () => import('../features/dev/OverlaysPage.vue'),
      },
      // The developer's page of Things (P4.03a′), each Thing at its own address.
      {
        path: '/dev/things/:thing?',
        name: 'things',
        component: () => import('../features/dev/ThingsPage.vue'),
      },
    ],
  })
}
