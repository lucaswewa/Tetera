// Covers: src/features/live/, src/ui/icons.ts
// The camera's ROI from the live view in Chromium (P4.06a′), against a real server's simulated
// camera: *Crop to ROI* makes the view's ROI the camera's, its frames that region and the view
// fitting them; a second crop, inside the first, lands where it shows on the sensor; *Whole
// sensor* reads it all again; and the toolbar with both passes axe in both themes.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

// In order, in one worker: a streaming debug server renders its frames on every core (P4.05b).
test.describe.configure({ mode: 'default' })

interface Region {
  readonly x: number
  readonly y: number
  readonly width: number
  readonly height: number
}

const live = (page: Page) => page.locator('.live')

/** The camera's property `name`, as the server has it. */
const camera = async (url: string, name: string): Promise<unknown> =>
  (await fetch(`${url}/camera/${name}`)).json()

/** The sensor's region the last frame read out. */
const readOut = async (url: string) =>
  ((await camera(url, 'last_frame')) as { roi?: Region } | null)?.roi

/** The Control tab, the camera streaming and its frames drawn, the ROI on. */
async function streaming(page: Page, url: string) {
  await act(new Api(url), '/camera/start_streaming', null)
  await page.goto('/#/control')
  await expect
    .poll(async () => Number(await live(page).getAttribute('data-drawn')), { timeout: 30_000 })
    .toBeGreaterThanOrEqual(3)
  await page.getByRole('button', { name: 'ROI', exact: true }).click()
}

test('crops to the ROI, again inside it where it shows, and back to the whole sensor', async ({
  page,
  server,
}) => {
  await streaming(page, server.url)
  // The debug server's camera, binned 2 × 2: 456 × 304, the ROI placed in its middle.
  await expect(live(page)).toHaveAttribute('data-frame', '456×304')
  const first = { x: 114, y: 76, width: 228, height: 152 }
  await expect(live(page)).toHaveAttribute('data-roi', JSON.stringify(first))
  await page.getByRole('button', { name: 'Crop to ROI' }).click()
  await expect.poll(() => camera(server.url, 'roi')).toEqual(first)
  await expect.poll(() => readOut(server.url), { timeout: 30_000 }).toEqual(first)
  expect(await camera(server.url, 'streaming'), 'still streaming').toBe(true)
  // The view fits the cut frame, its ROI placed afresh in its middle.
  await expect(live(page)).toHaveAttribute('data-frame', '228×152', { timeout: 30_000 })
  const inside = { x: 57, y: 38, width: 114, height: 76 }
  await expect(live(page)).toHaveAttribute('data-roi', JSON.stringify(inside))
  // Inside it: offset by the region read out, widened to the step of 2.
  await page.getByRole('button', { name: 'Crop to ROI' }).click()
  const second = { x: 170, y: 114, width: 116, height: 76 }
  await expect.poll(() => camera(server.url, 'roi')).toEqual(second)
  await expect.poll(() => readOut(server.url), { timeout: 30_000 }).toEqual(second)
  await expect(live(page)).toHaveAttribute('data-frame', '116×76', { timeout: 30_000 })
  // And the whole sensor again.
  await page.getByRole('button', { name: 'Whole sensor' }).click()
  await expect.poll(() => camera(server.url, 'roi')).toBeNull()
  await expect(live(page)).toHaveAttribute('data-frame', '456×304', { timeout: 30_000 })
  await expect(page.getByRole('button', { name: 'Whole sensor' })).toBeDisabled()
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the toolbar with Crop to ROI and Whole sensor passes axe in ${scheme}`, async ({
    page,
    server,
  }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await streaming(page, server.url)
    await page.getByRole('button', { name: 'Crop to ROI' }).click()
    await expect(page.getByRole('button', { name: 'Whole sensor' })).toBeEnabled({
      timeout: 30_000,
    })
    await page.getByRole('button', { name: 'Whole sensor' }).focus()
    expect(await axeFaults(page)).toEqual([])
  })
}
