// The specs' fixture (ADR-0036): each test has a server of its own, and its pages and requests
// go to it. After the test the server is stopped by its id; its log is attached when the test
// failed, and its folder removed. An uncaught error in the page fails the test (ADR-0035), and
// so does an error or a warning on its console (ADR-0038), but the browser's own line for a call
// the server refused, which the page shows (P4.03a′), and for a socket that couldn't connect,
// which the page shows as the connection Lost, and tries again (P4.03b), and for a call a server
// that is gone refused: a read, whose value the page marks stale (P4.03b′), or a tab's page,
// which the shell loads again when the server is back (P4.04a); and headless Chromium's own
// line as it reads a WebGL canvas back to show it (P4.05a′); and the browser's line as Playwright
// itself looks into a report's sandboxed frame (P4.10d); and Firefox's own lines for a socket that
// couldn't connect, or that its server cut off (P4.12a′).

import { test as base, expect } from '@playwright/test'
import { removeServer, startServer, type Server } from './server.ts'

/** The browser's line as Playwright's own scripts look into a report's page, which runs none: its
 * frame is sandboxed, and the server's policy for it allows none (P4.10d). Only a report's page,
 * which holds no script (its text escaped, as the server's tests check). */
export const PROBED =
  /^Blocked script execution in '[^']*\/api\/v1\/reports\/[^'/]+' because the document's frame is sandboxed and the 'allow-scripts' permission is not set\.$/

/** The browser's line for an answer that is a refusal or a failure. */
const REFUSED = /^Failed to load resource: the server responded with a status of [45]\d\d\b/

/** The browser's line for a call to a server that isn't there. */
const UNREACHED = /^Failed to load resource: net::ERR_CONNECTION_REFUSED$/

/** The browser's line for a socket that couldn't connect, or whose handshake failed. */
const SOCKET_FAILED = /^WebSocket connection to 'wss?:\/\/[^']+' failed: /
/** Firefox's lines for the same (P4.12a′): a socket that couldn't connect; or one open, that its
 * server cut off with no closing frame, which Firefox says was interrupted "while the page was
 * loading", whenever it was. */
export const FIREFOX_SOCKET_FAILED =
  /^\[JavaScript Error: "(Firefox can’t establish a connection to the server at wss?:\/\/\S+\.|The connection to wss?:\/\/\S+ was interrupted while the page was loading\.)" \{file: "[^"]*" line: \d+\}\]$/

/** Headless Chromium's line as its software compositor reads a WebGL canvas back to show it,
 * four times a page: any WebGL canvas shown, one only cleared too. */
export const READ_BACK =
  /^\[\.WebGL-0x[\da-f]+\]GL Driver Message \(OpenGL, Performance, GL_CLOSE_PATH_NV, High\): GPU stall due to ReadPixels( \(this message will no longer repeat\))?$/

/** Whether `url` is one of the app's own files, the page or its assets, which must load. */
function appFile(url: string): boolean {
  const { pathname } = new URL(url)
  return pathname === '/' || pathname === '/index.html' || pathname.startsWith('/assets/')
}

export const test = base.extend<{ server: Server }>({
  // Playwright reads a fixture's needs from its first parameter's pattern: here, none.
  // eslint-disable-next-line no-empty-pattern
  server: async ({}, use, testInfo) => {
    const server = await startServer()
    try {
      await use(server)
    } finally {
      const how = await server.stop()
      if (testInfo.status !== testInfo.expectedStatus) {
        await testInfo.attach('server.log', { path: server.log, contentType: 'text/plain' })
      }
      await removeServer(server)
      expect(how, 'the server stops when asked').toBe(0)
    }
  },
  baseURL: async ({ server }, use) => {
    await use(server.url)
  },
  page: async ({ page }, use) => {
    const errors: string[] = []
    page.on('pageerror', (error) => errors.push(error.message))
    // What the page writes as an error or a warning is a fault too, Vue's warnings among them.
    page.on('console', (message) => {
      if (message.type() !== 'error' && message.type() !== 'warning') return
      // A call the server refused is the page's to show; a file of the app's that won't load
      // is a fault.
      if (REFUSED.test(message.text()) && !appFile(message.location().url)) return
      // A read in flight as the server goes: the store marks its value stale, and reads nothing
      // more until the connection is back. Or a tab's page asked for meanwhile: the shell asks
      // again once the server is back.
      if (UNREACHED.test(message.text())) return
      // A socket that can't connect is the connection's to show, and its to try again.
      if (SOCKET_FAILED.test(message.text()) || FIREFOX_SOCKET_FAILED.test(message.text())) return
      // The browser's, about how it shows a WebGL canvas without a GPU: not the page's.
      if (READ_BACK.test(message.text())) return
      // Playwright's, looking into a report's page: not the page's.
      if (PROBED.test(message.text())) return
      errors.push(`console ${message.type()}: ${message.text()} (${message.location().url})`)
    })
    await use(page)
    expect(errors, 'no uncaught error, nor a console error or warning, in the page').toEqual([])
  },
})

export { expect }
