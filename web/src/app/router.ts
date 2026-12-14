// The routes. Hash routes, so the server needs no route but the page and its files; each tab
// is its own chunk, loaded when first opened (ADR-0035). The tabs are the shell's (P4.04a), at
// `#/control` and the rest, `#/` opening Control; the developer's pages are apart from it.
import { defineAsyncComponent } from 'vue'
import { createRouter, createWebHashHistory, type Router, type RouterHistory } from 'vue-router'
import AppShell from './AppShell.vue'
import { TABS } from './tabs'

/** The tabs whose address may name what is open in them. */
const ADDRESSES: Partial<Record<string, string>> = {
  gallery: 'gallery/:dataset?',
  workspace: 'workspace/:recipe?',
  settings: 'settings/:section?',
}

/** The app's router, on the page's hash unless `history` is given. */
export function createAppRouter(history: RouterHistory = createWebHashHistory()): Router {
  return createRouter({
    history,
    routes: [
      {
        path: '/',
        component: AppShell,
        children: [
          { path: '', redirect: { name: 'control' } },
          // The Gallery's, at a dataset's own address (P4.07b's link; P4.08a opens it); the
          // Workspace's, at a recipe's (P4.09a′); the Settings', at a section's (P4.11a).
          ...TABS.map((tab) => ({
            path: ADDRESSES[tab.name] ?? tab.name,
            name: tab.name,
            component: tab.page,
          })),
          // A dataset's frame in deep zoom (P4.08b′), with shapes drawn on it (P4.10a′): the Gallery's.
          {
            path: 'gallery/:dataset/view/:what',
            name: 'viewer',
            meta: { tab: 'gallery' },
            component: () => import('./ViewerRoute.vue'),
            props: true,
          },
          // A volume in 3D (P4.10c): the Gallery's.
          {
            path: 'gallery/:dataset/3d/:what',
            name: 'volume',
            meta: { tab: 'gallery' },
            component: () => import('./VolumeRoute.vue'),
            props: true,
          },
          // A depth map as a surface (P4.10c″): the Gallery's.
          {
            path: 'gallery/:dataset/surface/:what',
            name: 'surface',
            meta: { tab: 'gallery' },
            component: () => import('./SurfaceRoute.vue'),
            props: true,
          },
          // The reports' templates (P4.10d‴): the Workspace's, each at its own address.
          {
            path: 'reports/:template?',
            name: 'reports',
            meta: { tab: 'workspace' },
            component: () => import('../features/reports/ReportsPage.vue'),
          },
          // A report made (P4.10d⁗): the Workspace's.
          {
            path: 'report/:dataset/:artifact',
            name: 'report',
            meta: { tab: 'workspace' },
            component: () => import('../features/reports/ReportPage.vue'),
          },
          // A dataset's results (P4.09b): the Workspace's.
          {
            path: 'results/:dataset',
            name: 'results',
            meta: { tab: 'workspace' },
            component: () => import('../features/recipes/ResultsPage.vue'),
            props: true,
          },
        ],
      },
      // The developer's gallery, not in the rail (ADR-0037).
      {
        path: '/dev/gallery',
        name: 'dev-gallery',
        component: () => import('../features/dev/GalleryPage.vue'),
        props: {
          chooser: defineAsyncComponent(() => import('../features/theme/LookChooser.vue')),
        },
      },
      {
        path: '/dev/gallery/controls',
        name: 'dev-controls',
        component: () => import('../features/dev/ControlsPage.vue'),
      },
      {
        path: '/dev/gallery/choosers',
        name: 'dev-choosers',
        component: () => import('../features/dev/ChoosersPage.vue'),
      },
      {
        path: '/dev/gallery/overlays',
        name: 'dev-overlays',
        component: () => import('../features/dev/OverlaysPage.vue'),
      },
      {
        path: '/dev/gallery/schemas',
        name: 'dev-schemas',
        component: () => import('../features/dev/SchemasPage.vue'),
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
