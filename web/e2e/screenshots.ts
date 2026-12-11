// `npm run screenshots -- <phase>` (ADR-0036, Q78): the pages a phase names, light and dark,
// 1440 wide and the whole page long, from a server of their own, into docs/m4/notes/img/<phase>-<page>-<theme>.png.
// Pictures for the notes, not baselines: those are P4.12's.

import { chromium, type Page } from '@playwright/test'
import { mkdir } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { removeServer, startServer } from './server.ts'

/** A picture: its route, and what is done there first, as opening what floats. */
type Shot = string | { readonly route: string; readonly then: (page: Page) => Promise<void> }

/** The keyboard's focus moved from `before` by `key`, as a reader's would be. */
const tabTo = async (page: Page, before: string, key = 'Tab') => {
  await page.locator(before).focus()
  await page.keyboard.press(key)
}

/** The shell's connection Online. */
const online = async (page: Page) => {
  await page.locator('.connection-word[data-state="online"]').waitFor()
}

/** The pictures each phase names: each one's name, and its route. */
const PAGES: Record<string, Record<string, Shot>> = {
  'p4.01b': { welcome: '#/' },
  'p4.02a': { welcome: '#/' },
  'p4.02a2': { gallery: '#/dev/gallery' },
  'p4.02b': { controls: '#/dev/gallery/controls' },
  'p4.02b2': { controls: '#/dev/gallery/controls' },
  'p4.02c': {
    choosers: '#/dev/gallery/choosers',
    list: {
      route: '#/dev/gallery/choosers',
      then: async (page) => {
        await page.locator('[data-control="select-enabled"] [role="combobox"]').focus()
        await page.keyboard.press('Enter')
        await page.getByRole('option', { name: '20×' }).hover()
      },
    },
    tooltip: {
      route: '#/dev/gallery/choosers',
      then: async (page) => {
        await tabTo(page, '[data-control="tooltip-button"]')
        await page.locator('.ui-tooltip').waitFor()
      },
    },
  },
  'p4.02c2': {
    notices: {
      route: '#/dev/gallery/overlays',
      then: async (page) => {
        for (const level of ['success', 'warning', 'failure']) {
          await page.locator(`[data-control="raise-${level}"]`).click()
        }
        await page.mouse.move(0, 0)
      },
    },
    dialog: {
      route: '#/dev/gallery/overlays',
      then: async (page) => {
        await page.locator('[data-control="raise-info"]').click()
        await page.mouse.move(0, 0)
        // From the keyboard, so the field's focus ring shows as a reader's would.
        await tabTo(page, 'a[href="#/dev/gallery"]')
        await page.keyboard.press('Enter')
        await page.locator('.ui-dialog').waitFor()
      },
    },
    alert: {
      route: '#/dev/gallery/overlays',
      then: async (page) => {
        await page.locator('[data-control="delete"]').focus()
        await page.keyboard.press('Enter')
        await page.locator('.ui-dialog').waitFor()
      },
    },
  },
  'p4.03a2': {
    things: '#/dev/things',
    camera: {
      route: '#/dev/things/camera',
      then: async (page) => {
        // An action run to its end, and a value the camera refuses, in its words.
        await page.locator('[data-action="stop_streaming"] button[type="submit"]').click()
        await page.locator('[data-action="stop_streaming"] [data-status="completed"]').waitFor()
        await page.locator('[data-property="exposure"] input').fill('50000')
        await page.locator('[data-property="exposure"] input').press('Enter')
        await page.locator('[data-property="exposure"] .error').waitFor()
        await page.mouse.move(0, 0)
      },
    },
  },
  'p4.03b': {
    online: {
      route: '#/dev/things/stage',
      then: async (page) => {
        await page.locator('.connection[data-state="online"]').waitFor()
      },
    },
    // Its route stays for the next picture, which Lost outranks.
    mismatch: {
      route: '#/dev/things/stage',
      then: async (page) => {
        await page.route('**/openapi.json', async (route) => {
          const answer = await route.fetch()
          const document = (await answer.json()) as { info: { version: string } }
          document.info.version = '0.0.1'
          await route.fulfill({ response: answer, json: document })
        })
        await page.reload()
        await page.locator('.connection[data-state="mismatch"]').waitFor()
      },
    },
    lost: {
      route: '#/dev/things/stage',
      then: async (page) => {
        // The status Thing's socket closed as soon as it opens: the server is never heard.
        await page.routeWebSocket(/\/status\/ws$/, (socket) => socket.close())
        await page.reload()
        await page.locator('.connection[data-state="lost"]').waitFor()
      },
    },
  },
  'p4.03b2': {
    live: {
      route: '#/dev/things/camera',
      then: async (page) => {
        await page.locator('[data-property="exposure"] output', { hasText: /^\d/ }).waitFor()
      },
    },
    refused: {
      route: '#/dev/things/camera',
      then: async (page) => {
        const exposure = page.locator('[data-property="exposure"]')
        await exposure.locator('output', { hasText: /^\d/ }).waitFor()
        await exposure.locator('input').fill('50000')
        await exposure.getByRole('button', { name: 'Write' }).click()
        await exposure.locator('.error').waitFor()
      },
    },
    // The camera's reads refused from here: what they keep is stale 5 s later, what its socket
    // tells isn't.
    stale: {
      route: '#/dev/things/camera',
      then: async (page) => {
        await page.locator('[data-property="exposure"] output', { hasText: /^\d/ }).waitFor()
        await page.route(/\/camera\/[a-z_]+$/, (route) =>
          route.fulfill({ status: 503, json: { detail: 'the camera is away' } }),
        )
        await page.locator('[data-property="exposure"] span.stale').waitFor({ timeout: 10_000 })
      },
    },
  },
  'p4.04a': {
    control: { route: '#/control', then: online },
    settings: { route: '#/settings', then: online },
    // The rail from the keyboard: its stop on Control, moved to Scan.
    rail: {
      route: '#/control',
      then: async (page) => {
        await online(page)
        await page.keyboard.press('Tab')
        await page.keyboard.press('Tab')
        await page.keyboard.press('ArrowDown')
      },
    },
    away: {
      route: '#/control',
      then: async (page) => {
        // The status Thing's socket closed as soon as it opens: the server is never heard.
        await page.routeWebSocket(/\/status\/ws$/, (socket) => socket.close())
        await page.reload()
        // Lost once the server has been silent for 3 s, after the page's 2 s of Waiting.
        await page.locator('.connection-word[data-state="lost"]').waitFor()
        await page.locator('.server-away').waitFor()
      },
    },
  },
}

const THEMES = ['light', 'dark'] as const

const phase = process.argv[2] ?? ''
const pages = PAGES[phase]
if (!pages) {
  process.stderr.write(
    `usage: npm run screenshots -- <phase>, one of: ${Object.keys(PAGES).join(', ')}\n`,
  )
  process.exit(2)
}

const out = resolve(import.meta.dirname, '../../docs/m4/notes/img')
await mkdir(out, { recursive: true })
const server = await startServer()
const browser = await chromium.launch()
try {
  for (const theme of THEMES) {
    const context = await browser.newContext({
      viewport: { width: 1440, height: 900 },
      colorScheme: theme,
    })
    const page = await context.newPage()
    for (const [name, shot] of Object.entries(pages)) {
      const route = typeof shot === 'string' ? shot : shot.route
      // A fresh page for each: a route that differs from the last only in its hash doesn't load.
      await page.goto('about:blank')
      await page.goto(`${server.url}/${route}`)
      await page.waitForLoadState('networkidle')
      // The viewport made as tall as the page, and a plain picture of it: Playwright's whole-page
      // mode lays the page out again mid-picture in headless Chromium, with the monospace text
      // in another font, and cut the gallery's last 40 px. What is opened, after.
      const height = await page.evaluate(() => document.documentElement.scrollHeight)
      await page.setViewportSize({ width: 1440, height: Math.max(900, height) })
      if (typeof shot !== 'string') await shot.then(page)
      const file = join(out, `${phase}-${name}-${theme}.png`)
      await page.screenshot({ path: file })
      await page.setViewportSize({ width: 1440, height: 900 })
      process.stdout.write(`${file}\n`)
    }
    await context.close()
  }
} finally {
  await browser.close()
  await server.stop()
  await removeServer(server)
}
