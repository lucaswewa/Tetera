// Covers: e2e/
// What the fixture gives every spec (ADR-0035): less motion asked for, and an uncaught error
// in the page failing the test.

import { expect, test } from './fixtures.ts'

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
