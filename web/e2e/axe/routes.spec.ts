// Covers: src/app/router.ts, src/app/tabs.ts
// axe on every route, in both themes (P4.12a′): each tab; each of the Gallery's addresses, a
// capture's and a result's details, a frame in deep zoom, a volume in 3D and a depth map as a
// surface; the Workspace's, a recipe, the reports' templates and one of them, a report made and
// a dataset's results; each section of Settings; and the developer's pages, each Thing's among
// them. Each page is checked once it shows what it is for, read from the world's server.

import type { Page } from '@playwright/test'
import { axeFaults } from '../axe.ts'
import { expect, inScheme, online, RECIPE, SCHEMES, TEMPLATE, test, type World } from './world.ts'

/** A route: its name, its address in the world, and what shows once it is ready. */
interface Route {
  name: string
  at: (world: World) => string
  ready: (page: Page) => Promise<void>
}

const heading = (page: Page, name: string | RegExp) =>
  expect(page.getByRole('heading', { name, level: 1 })).toBeVisible()
/** Nothing on the page is still being read. */
const settled = (page: Page) => expect(page.locator('[aria-busy="true"]')).toHaveCount(0)

/** A tab, by its address and its heading. */
const tab = (name: string, title: string): Route => ({
  name,
  at: () => `/#/${name}`,
  ready: async (page) => {
    await online(page)
    await heading(page, title)
  },
})

const ROUTES: Route[] = [
  {
    ...tab('control', 'Control'),
    ready: async (page) => {
      await online(page)
      await expect(page.locator('[data-panel="camera"]')).toBeVisible()
    },
  },
  tab('scan', 'Scan'),
  {
    ...tab('gallery', 'Gallery'),
    ready: async (page) => {
      await online(page)
      await expect(page.locator('a[data-dataset]')).not.toHaveCount(0)
    },
  },
  {
    name: 'a capture’s details',
    at: (world) => `/#/gallery/${world.cortex}`,
    ready: (page) => expect(page.getByRole('heading', { name: 'cortex', level: 2 })).toBeVisible(),
  },
  {
    name: 'a result’s details',
    at: (world) => `/#/gallery/${world.developed}`,
    ready: (page) => expect(page.locator('[data-origin]')).toBeVisible(),
  },
  {
    name: 'a frame in deep zoom',
    at: (world) => `/#/gallery/${world.burst}/view/1`,
    ready: async (page) => {
      await expect(page.locator('.deep')).toHaveAttribute('aria-busy', 'false')
      await settled(page)
    },
  },
  {
    name: 'a volume in 3D',
    at: (world) => `/#/gallery/${world.cortex}/3d/${world.volume}`,
    ready: async (page) => {
      await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false')
      await settled(page)
    },
  },
  {
    name: 'a depth map as a surface',
    at: (world) => `/#/gallery/${world.cortex}/surface/${world.depth}`,
    ready: async (page) => {
      await expect(page.locator('.stage')).toHaveAttribute('aria-busy', 'false')
      await settled(page)
    },
  },
  {
    ...tab('workspace', 'Workspace'),
    ready: async (page) => {
      await online(page)
      await expect(page.locator('a[data-recipe]')).not.toHaveCount(0)
    },
  },
  {
    name: 'a recipe',
    at: () => `/#/workspace/${RECIPE}`,
    ready: (page) => expect(page.locator('#recipe-heading')).toHaveText(RECIPE),
  },
  {
    name: 'the reports’ templates',
    at: () => '/#/reports',
    ready: (page) => expect(page.locator('a[data-template]')).not.toHaveCount(0),
  },
  {
    name: 'a template',
    at: () => `/#/reports/${TEMPLATE}`,
    ready: (page) => expect(page.locator('#template-heading')).toHaveText(TEMPLATE),
  },
  {
    name: 'a report made',
    at: (world) => `/#/report/${world.cortex}/${world.report}`,
    ready: async (page) => {
      await expect(page.locator('#report-heading')).toHaveText('What was found in cortex')
      await expect(page.frameLocator('iframe[data-report]').locator('h1')).toBeVisible()
    },
  },
  {
    name: 'a dataset’s results',
    at: (world) => `/#/results/${world.burst}`,
    ready: (page) => expect(page.locator('[data-key]')).toHaveCount(1),
  },
  ...['system', 'display', 'camera', 'stage', 'calibration', 'extensions', 'simulator'].map(
    (section): Route => ({
      name: `settings: ${section}`,
      at: () => `/#/settings/${section}`,
      ready: async (page) => {
        await online(page)
        await expect(page.locator('main h2').first()).toBeVisible()
        await settled(page)
      },
    }),
  ),
  {
    ...tab('logging', 'Logging'),
    ready: async (page) => {
      await online(page)
      await expect(page.locator('[data-seq]')).not.toHaveCount(0)
    },
  },
  tab('about', 'About'),
  tab('power', 'Power'),
  ...[
    ['the developer’s gallery', ''],
    ['controls', '/controls'],
    ['choosers', '/choosers'],
    ['overlays', '/overlays'],
    ['schemas', '/schemas'],
  ].map(([name, path]): Route => ({
    name: `dev: ${name}`,
    at: () => `/#/dev/gallery${path}`,
    ready: (page) => expect(page.locator('main h1, main h2').first()).toBeVisible(),
  })),
]

for (const scheme of SCHEMES) {
  for (const route of ROUTES) {
    test(`${route.name} passes axe in ${scheme}`, async ({ page, world }) => {
      await inScheme(page, scheme)
      await page.goto(route.at(world))
      await route.ready(page)
      expect(await axeFaults(page), route.name).toEqual([])
    })
  }

  test(`the Things, and each Thing’s page, pass axe in ${scheme}`, async ({ page }) => {
    await inScheme(page, scheme)
    await page.goto('/#/dev/things')
    const links = page.locator('nav a')
    await expect(links).not.toHaveCount(0)
    expect(await axeFaults(page), 'the Things').toEqual([])
    const things = await links.allTextContents()
    for (const thing of things) {
      await page.goto(`/#/dev/things/${thing}`)
      await expect(page.locator('h2')).toHaveText(thing)
      await expect(page.locator('[data-property] output')).not.toContainText(['Reading…'])
      expect(await axeFaults(page), thing).toEqual([])
    }
  })
}
