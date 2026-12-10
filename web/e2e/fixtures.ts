// The specs' fixture (ADR-0036): each test has a server of its own, and its pages and requests
// go to it. After the test the server is stopped by its id; its log is attached when the test
// failed, and its folder removed. An uncaught error in the page fails the test (ADR-0035).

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
    await use(page)
    expect(errors, 'no uncaught error in the page').toEqual([])
  },
})

export { expect }
