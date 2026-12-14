// Covers: e2e/
// What the fixture gives every spec (ADR-0035, ADR-0038): less motion asked for, and an uncaught
// error in the page, or an error or warning on its console, failing the test; but not the
// browser's line for a call the server refused (P4.03a′), unless it was for one of the app's own
// files; nor its line for a socket that couldn't connect (P4.03b), nor for a call a server that
// is gone refused, a read (P4.03b′) or a tab's page (P4.04a); nor headless Chromium's warning as
// it reads a WebGL canvas back to show it (P4.05a′).

import { createServer, type AddressInfo } from 'node:net'
import type { ConsoleMessage } from '@playwright/test'
import { expect, PROBED, READ_BACK, test } from './fixtures.ts'

/** Any line but the browser's as it shows the live view's WebGL canvas, which comes first on the
 * Control tab, where the app opens (P4.05a′). */
const notReadBack = (line: ConsoleMessage) => !line.text().includes('GPU stall due to ReadPixels')

/** A port the system gave, then took back: nothing listens on it. */
function freed(): Promise<number> {
  return new Promise((done) => {
    const listener = createServer().listen(0, '127.0.0.1', () => {
      const { port } = listener.address() as AddressInfo
      listener.close(() => done(port))
    })
  })
}

test('asks for less motion, which the tokens follow', async ({ page }) => {
  await page.goto('/')
  const asked = await page.evaluate(() => {
    const probe = document.createElement('div')
    probe.style.transition = 'opacity var(--motion-long) var(--motion-curve)'
    document.body.append(probe)
    const used = getComputedStyle(probe).transitionDuration
    probe.remove()
    return { reduce: matchMedia('(prefers-reduced-motion: reduce)').matches, used }
  })
  expect(asked).toEqual({ reduce: true, used: '0s' })
})

test('fails a test whose page throws an error it never catches', async ({ page }) => {
  // Broken on purpose: the fixture fails this test once it ends, as it should.
  test.fail()
  await page.goto('/')
  await Promise.all([
    page.waitForEvent('pageerror'),
    page.evaluate(() => {
      setTimeout(() => {
        throw new Error('broken on purpose')
      })
    }),
  ])
})

for (const kind of ['error', 'warn'] as const) {
  test(`fails a test whose page writes a console ${kind}`, async ({ page }) => {
    // Broken on purpose: the fixture fails this test once it ends, as it should.
    test.fail()
    await page.goto('/')
    await Promise.all([
      page.waitForEvent('console', notReadBack),
      // The page's console, written on purpose, is what this test is about.
      // eslint-disable-next-line no-console
      page.evaluate((kind) => console[kind]('broken on purpose'), kind),
    ])
  })
}

test('lets a page write what is neither an error nor a warning', async ({ page }) => {
  await page.goto('/')
  await Promise.all([
    page.waitForEvent('console', notReadBack),
    // The page's console, written on purpose, is what this test is about.
    // eslint-disable-next-line no-console
    page.evaluate(() => console.info('only information')),
  ])
})

test('lets the server refuse a call, which the browser writes as an error', async ({ page }) => {
  await page.goto('/')
  const [line] = await Promise.all([
    page.waitForEvent('console', notReadBack),
    page.evaluate(() => fetch('/camera/exposure', { method: 'PUT', body: '50000' })),
  ])
  expect(line.text()).toMatch(/status of 422/)
})

test('lets a socket fail to connect, which the browser writes as an error', async ({ page }) => {
  await page.goto('/')
  const [line] = await Promise.all([
    page.waitForEvent('console', notReadBack),
    page.evaluate(() => {
      // A port the browser won't open: the line is the same as for a server that isn't there.
      const socket = new WebSocket(`ws://${location.hostname}:1/status/ws`)
      return new Promise((resolve) => (socket.onclose = resolve))
    }),
  ])
  expect(line.text()).toMatch(/^WebSocket connection to 'ws:\/\/.+:1\/status\/ws' failed: /)
})

// The browser warns four times, not a page's but its own GPU process's, so a page of this run's
// browser may find them spent; a browser of its own warns them all. That the lines don't fail a
// test, every spec that shows the live view says.
test("knows the browser's warning as it reads a WebGL canvas back to show it", async ({
  playwright,
}) => {
  const browser = await playwright.chromium.launch()
  try {
    const page = await browser.newPage()
    const lines: string[] = []
    page.on('console', (line) => lines.push(line.text()))
    await page.setContent('<canvas width="64" height="64"></canvas>')
    await page.evaluate(async () => {
      const gl = document.querySelector('canvas')!.getContext('webgl2')!
      for (let i = 0; i < 8; i++) {
        await new Promise((shown) => requestAnimationFrame(shown))
        gl.clearColor(i / 8, 0.5, 0.2, 1)
        gl.clear(gl.COLOR_BUFFER_BIT)
      }
    })
    await expect.poll(() => lines.length).toBe(4)
    expect(lines[0]).toMatch(/GPU stall due to ReadPixels$/)
    expect(lines[3]).toMatch(/\(this message will no longer repeat\)$/)
    for (const line of lines) expect(line).toMatch(READ_BACK)
    expect(
      'GL Driver Message (OpenGL, Performance, GL_CLOSE_PATH_NV, High): ' + 'out of memory',
    ).not.toMatch(READ_BACK)
  } finally {
    await browser.close()
  }
})

// A report's page in a frame that runs no scripts: looking into it, Playwright's own are blocked,
// which the browser writes as errors. That they don't fail a test, the outlines' spec says.
test("knows the browser's line as Playwright looks into a report's sandboxed frame", async ({
  playwright,
}) => {
  const browser = await playwright.chromium.launch()
  try {
    const page = await browser.newPage()
    const lines: string[] = []
    page.on('console', (line) => lines.push(line.text()))
    const report = 'http://reports.test/api/v1/reports/r1'
    await page.route(report, (route) =>
      route.fulfill({
        contentType: 'text/html',
        headers: { 'content-security-policy': 'sandbox' },
        body: '<!doctype html><h1>Found</h1>',
      }),
    )
    await page.setContent(`<iframe sandbox="" title="r" src="${report}"></iframe>`)
    await expect(page.frameLocator('iframe').getByRole('heading')).toHaveText('Found')
    await expect.poll(() => lines.length).toBeGreaterThan(0)
    for (const line of lines) expect(line).toMatch(PROBED)
    const elsewhere = lines[0]!.replace('/api/v1/reports/r1', '/api/v1/other/r1')
    expect(elsewhere).not.toMatch(PROBED)
  } finally {
    await browser.close()
  }
})

test("lets a read fail to reach a server that's gone, which the browser writes as an error", async ({
  page,
}) => {
  const port = await freed()
  await page.goto('/')
  const [line] = await Promise.all([
    page.waitForEvent('console', notReadBack),
    page.evaluate(
      (at) => fetch(`http://127.0.0.1:${at}/camera/exposure`, { mode: 'no-cors' }).catch(() => 0),
      port,
    ),
  ])
  expect(line.text()).toBe('Failed to load resource: net::ERR_CONNECTION_REFUSED')
})

test("lets a tab's page fail to reach a server that's gone, which the shell asks for again", async ({
  page,
}) => {
  const port = await freed()
  await page.goto('/')
  const [line] = await Promise.all([
    page.waitForEvent('console', notReadBack),
    page.evaluate((at) => {
      const script = document.createElement('script')
      script.type = 'module'
      script.src = `http://127.0.0.1:${at}/assets/GoneTab.js`
      document.head.append(script)
    }, port),
  ])
  expect(line.text()).toBe('Failed to load resource: net::ERR_CONNECTION_REFUSED')
  expect(new URL(line.location().url).pathname).toBe('/assets/GoneTab.js')
})

test("fails a test whose page can't load one of the app's own files", async ({ page }) => {
  // Broken on purpose: the fixture fails this test once it ends, as it should.
  test.fail()
  await page.goto('/')
  await Promise.all([
    page.waitForEvent('console', notReadBack),
    page.evaluate(() => {
      const missing = document.createElement('img')
      missing.src = '/assets/missing.png'
      document.body.append(missing)
    }),
  ])
})
