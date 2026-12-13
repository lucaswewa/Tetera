// Covers: src/features/viewer/, src/ui/Slider.vue, src/ui/ScaleBar.vue
// The viewer in Chromium (P4.08b′), against a real server: a burst's frame in deep zoom, brought
// nearer by the keys, its frames gone through by the slider and by Page Up and Page Down, the next
// read ahead, and the cursor in µm; the frame shown kept until the next one's tiles have come; and
// all of it passing axe in both themes.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { captured } from './gallery.ts'

const deep = (page: Page) => page.locator('.deep')
/** A tile of frame `frame`, from 0, as the page asks for it. */
const tileOf = (frame: number) => new RegExp(`/frames/${frame}/image_files/\\d+/\\d+_\\d+\\.jpg`)
/** How many CSS pixels a pixel of the picture spans. */
const scale = async (page: Page) => Number(await deep(page).getAttribute('data-scale'))

/** Opens dataset `id`'s first frame in the viewer from its page, and waits until it is shown. */
async function viewed(page: Page, id: string) {
  await page.goto(`/#/gallery/${id}`)
  await page.getByRole('link', { name: 'View', exact: true }).click()
  await expect(page).toHaveURL(new RegExp(`#/gallery/${id}/view/1$`))
  await expect(deep(page)).toHaveAttribute('aria-busy', 'false')
}

test('a burst in deep zoom: nearer by the keys, through its frames, the cursor in µm', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Liver' })
  const { id } = await captured(api, 'Liver', 'a burst', 3)
  const asked: string[] = []
  page.on('request', (request) => asked.push(request.url()))
  await viewed(page, id)
  await expect(page.getByRole('heading', { name: 'Frame 1 of 3' })).toBeVisible()
  expect(asked.filter((url) => tileOf(0).test(url)).length).toBeGreaterThan(0)
  // The frame after is read ahead.
  await expect.poll(() => asked.some((url) => tileOf(1).test(url))).toBe(true)
  await expect(page.getByRole('img', { name: /^Scale bar, \d+ µm$/ })).toBeVisible()

  const before = await scale(page)
  await deep(page).focus()
  await page.keyboard.press('+')
  await expect.poll(() => scale(page)).toBeCloseTo(before * 1.5, 2)
  await page.keyboard.press('-')
  await expect.poll(() => scale(page)).toBeCloseTo(before, 2)
  await page.keyboard.press('+')

  await page.keyboard.press('PageDown')
  await expect(page).toHaveURL(/\/view\/2$/)
  await expect(page.getByRole('heading', { name: 'Frame 2 of 3' })).toBeVisible()
  await expect(deep(page)).toHaveAttribute('aria-busy', 'false')
  await expect(deep(page)).toHaveAttribute('data-shown', /"frame":1/)
  await page.keyboard.press('PageUp')
  await expect(page).toHaveURL(/\/view\/1$/)
  const slider = page.getByRole('slider', { name: 'Frame' })
  await slider.focus()
  await page.keyboard.press('End')
  await expect(page).toHaveURL(/\/view\/3$/)
  await expect(slider).toHaveAttribute('aria-valuetext', 'Frame 3 of 3')
  await expect(page.getByRole('button', { name: 'After' })).toBeDisabled()

  const box = (await deep(page).boundingBox())!
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await expect(page.locator('[data-cursor]')).toHaveText(/^[\d.]+ µm, [\d.]+ µm$/)
  await page.getByRole('link', { name: 'Back to a burst' }).click()
  await expect(page).toHaveURL(new RegExp(`#/gallery/${id}$`))
})

test('the frame shown stays until the next one’s tiles have come', async ({ page, server }) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Liver' })
  const { id } = await captured(api, 'Liver', 'two', 2)
  // The second frame's tiles wait until they are let go.
  let go!: () => void
  const held = new Promise<void>((resolve) => (go = resolve))
  await page.route(tileOf(1), async (route) => {
    await held
    await route.continue()
  })
  await viewed(page, id)
  /** Whether the middle of the picture is drawn, not the ground under it. */
  const drawn = () =>
    page.evaluate(() => {
      const canvas = document.querySelector<HTMLCanvasElement>('.openseadragon-canvas canvas')!
      const { width, height } = canvas
      // A copy is read, as reading the viewer's own canvas slows its drawing.
      const copy = new OffscreenCanvas(1, 1)
      const context = copy.getContext('2d')!
      context.drawImage(canvas, width / 2, height / 2, 1, 1, 0, 0, 1, 1)
      return context.getImageData(0, 0, 1, 1).data[3]! > 0
    })
  await expect.poll(drawn).toBe(true)
  await deep(page).focus()
  await page.keyboard.press('PageDown')
  await expect(page).toHaveURL(/\/view\/2$/)
  await expect(deep(page)).toHaveAttribute('aria-busy', 'true')
  // Asked for, not come: the first is still drawn, after the page has drawn thirty times more.
  await page.waitForRequest(tileOf(1))
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        let n = 0
        const next = () => (++n === 30 ? resolve() : requestAnimationFrame(next))
        requestAnimationFrame(next)
      }),
  )
  expect(await drawn()).toBe(true)
  await expect(deep(page)).toHaveAttribute('data-shown', /"frame":1/)
  go()
  await expect(deep(page)).toHaveAttribute('aria-busy', 'false')
  expect(await drawn()).toBe(true)
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the viewer passes axe in ${scheme}`, async ({ page, server }) => {
    const api = new Api(server.url)
    await act(api, '/datasets/create_project', { name: 'Liver' })
    const { id } = await captured(api, 'Liver', 'a burst', 2)
    await page.emulateMedia({ colorScheme: scheme })
    await viewed(page, id)
    const box = (await deep(page).boundingBox())!
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
    await expect(page.locator('[data-cursor]')).not.toHaveText('')
    expect(await axeFaults(page)).toEqual([])
  })
}
