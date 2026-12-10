// Covers: src/app/, src/features/welcome/, src/main.ts, index.html, vite.config.ts
// The first page, from a server of the spec's own: the page and every file it loads.

import { expect, test } from './fixtures.ts'

test('the first page and its files come from the server, without an error', async ({
  page,
  server,
}) => {
  const errors: string[] = []
  const requested: string[] = []
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text())
  })
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('request', (request) => requested.push(request.url()))

  const answer = await page.goto('/')
  expect(answer?.status()).toBe(200)
  await expect(page).toHaveTitle('Tetera')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Tetera')

  expect(requested.length).toBeGreaterThan(1)
  for (const url of requested) expect(url.startsWith(`${server.url}/`), url).toBe(true)
  expect(errors).toEqual([])
})
