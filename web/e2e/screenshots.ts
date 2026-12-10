// `npm run screenshots -- <phase>` (ADR-0036, Q78): the pages a phase names, light and dark,
// 1440 wide and the whole page long, from a server of their own, into docs/m4/notes/img/<phase>-<page>-<theme>.png.
// Pictures for the notes, not baselines: those are P4.12's.

import { chromium } from '@playwright/test'
import { mkdir } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { removeServer, startServer } from './server.ts'

/** The pages each phase names: each page's name, and its route. */
const PAGES: Record<string, Record<string, string>> = {
  'p4.01b': { welcome: '#/' },
  'p4.02a': { welcome: '#/' },
  'p4.02a2': { gallery: '#/dev/gallery' },
  'p4.02b': { controls: '#/dev/gallery/controls' },
  'p4.02b2': { controls: '#/dev/gallery/controls' },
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
    for (const [name, route] of Object.entries(pages)) {
      await page.goto(`${server.url}/${route}`)
      await page.waitForLoadState('networkidle')
      // The viewport made as tall as the page, and a plain picture of it: Playwright's whole-page
      // mode lays the page out again mid-picture in headless Chromium, with the monospace text
      // in another font, and cut the gallery's last 40 px.
      const height = await page.evaluate(() => document.documentElement.scrollHeight)
      await page.setViewportSize({ width: 1440, height: Math.max(900, height) })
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
