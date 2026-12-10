// The specs' fixture (ADR-0036): each test has a server of its own, and its pages and requests
// go to it. After the test the server is stopped by its id; its log is attached when the test
// failed, and its folder removed. An uncaught error in the page fails the test (ADR-0035), and
// so does an error or a warning on its console (ADR-0038).

import { test as base, expect } from '@playwright/test'
import { removeServer, startServer, type Server } from './server.ts'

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
      if (message.type() === 'error' || message.type() === 'warning') {
        errors.push(`console ${message.type()}: ${message.text()}`)
      }
    })
    await use(page)
    expect(errors, 'no uncaught error, nor a console error or warning, in the page').toEqual([])
  },
})

export { expect }
