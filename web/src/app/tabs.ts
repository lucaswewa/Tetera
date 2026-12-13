// The rail's tabs (P4.04a, Q7): goal.md's, in its order, the working ones at the top and the
// instrument's own at the bottom. Each is a chunk, loaded when first opened, and says which phase
// fills it while it is a placeholder.
import type { Component } from 'vue'
import type { IconName } from '../ui/icons'

/** A tab's name: its route's, its icon's and its strings' (`tabs.<name>`). */
export type TabName =
  'control' | 'scan' | 'gallery' | 'workspace' | 'settings' | 'logging' | 'about' | 'power'

/** A tab of the rail. */
export interface Tab {
  readonly name: TabName
  readonly icon: IconName
  /** Its group in the rail. */
  readonly place: 'top' | 'bottom'
  /** Its page, loaded when the tab is first opened. */
  readonly page: () => Promise<Component>
}

/** The tabs, in the rail's order: the digits 1 to 8 open them. */
export const TABS: readonly Tab[] = [
  {
    name: 'control',
    icon: 'control',
    place: 'top',
    page: () => import('./ControlTab.vue'),
  },
  { name: 'scan', icon: 'scan', place: 'top', page: () => import('./ScanTab.vue') },
  {
    name: 'gallery',
    icon: 'gallery',
    place: 'top',
    page: () => import('../features/gallery/GalleryTab.vue'),
  },
  {
    name: 'workspace',
    icon: 'workspace',
    place: 'top',
    page: () => import('../features/workspace/WorkspaceTab.vue'),
  },
  {
    name: 'settings',
    icon: 'settings',
    place: 'bottom',
    page: () => import('../features/settings/SettingsTab.vue'),
  },
  {
    name: 'logging',
    icon: 'logging',
    place: 'bottom',
    page: () => import('../features/logging/LoggingTab.vue'),
  },
  {
    name: 'about',
    icon: 'about',
    place: 'bottom',
    page: () => import('../features/about/AboutTab.vue'),
  },
  {
    name: 'power',
    icon: 'power',
    place: 'bottom',
    page: () => import('../features/power/PowerTab.vue'),
  },
]

declare module 'vue-router' {
  interface RouteMeta {
    /** The tab a page that isn't one's own is in. */
    tab?: TabName
  }
}

/** The tab named `name`, if there is one. */
export function tabNamed(name: unknown): Tab | undefined {
  return TABS.find((tab) => tab.name === name)
}
