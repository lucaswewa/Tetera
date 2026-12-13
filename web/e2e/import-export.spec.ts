// Covers: src/features/gallery/, src/api/uploads.ts
// Import and export in the Gallery (P4.08c′), in Chromium against a real server: a PNG, a TIFF of
// three pages and a JPEG, chosen or dropped, each uploaded and imported into a card; a file that
// isn't a picture said to be at its file; a frame exported as PNG from a dataset's details, its
// download the server's bytes, and imported again; and the page passing axe with its imports, in
// both themes.

import type { Page } from '@playwright/test'
import { readFile } from 'node:fs/promises'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { thumbnailPath } from '../src/api/media.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { captured, card, cards } from './gallery.ts'

type ExportAs = 'ome_tiff' | 'tiff' | 'png'

/** Dataset `id` exported by the server as `format`, of frame `frame`: the file's bytes. */
async function exported(api: Api, id: string, format: ExportAs, frame?: number) {
  const job = await act(api, '/datasets/export', { id, format, frame })
  for (;;) {
    const now = await act(api, '/jobs/get', { id: job.id })
    if (now.state === 'succeeded') {
      const { download } = now.result as { download: string }
      return Buffer.from(await (await fetch(api.base + download)).arrayBuffer())
    }
    if (now.state === 'failed' || now.state === 'cancelled') throw new Error(`${now.error}`)
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
}

/** `files` dropped on the project's datasets, as a file manager would drop them. */
async function drop(page: Page, files: { name: string; mimeType: string; buffer: Buffer }[]) {
  const transfer = await page.evaluateHandle(
    (all) => {
      const held = new DataTransfer()
      for (const { name, mimeType, bytes } of all)
        held.items.add(new File([new Uint8Array(bytes)], name, { type: mimeType }))
      return held
    },
    files.map(({ name, mimeType, buffer }) => ({ name, mimeType, bytes: [...buffer] })),
  )
  for (const event of ['dragenter', 'dragover', 'drop'])
    await page.dispatchEvent('.datasets', event, { dataTransfer: transfer })
}

const imported = (page: Page, name: string) =>
  page.locator('[data-import]').filter({ has: page.getByText(name, { exact: true }) })

test('pictures chosen or dropped become cards, and a file that isn’t one says so at its file', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Liver' })
  const burst = await captured(api, 'Liver', 'a burst', 3)
  const [png, tiff, jpeg] = await Promise.all([
    exported(api, burst.id, 'png', 1),
    exported(api, burst.id, 'ome_tiff'),
    fetch(server.url + thumbnailPath(burst.id)).then(async (r) =>
      Buffer.from(await r.arrayBuffer()),
    ),
  ])
  await page.goto('/#/gallery')
  await expect(cards(page)).toHaveCount(1)
  await page.locator('[data-choose]').setInputFiles([
    { name: 'second frame.png', mimeType: 'image/png', buffer: png },
    { name: 'all three.ome.tif', mimeType: 'image/tiff', buffer: tiff },
  ])
  await drop(page, [
    { name: 'thumbnail.jpg', mimeType: 'image/jpeg', buffer: jpeg },
    { name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('not a picture') },
  ])
  await expect(cards(page)).toHaveCount(4)
  await expect(card(page, 'second frame')).toContainText('Import, one frame')
  await expect(card(page, 'all three.ome')).toContainText('Import, 3 frames')
  await expect(card(page, 'thumbnail')).toContainText('Import, one frame')
  for (const name of ['second frame.png', 'all three.ome.tif', 'thumbnail.jpg'])
    await expect(imported(page, name)).toHaveAttribute('data-import', 'imported')
  const refused = imported(page, 'notes.txt')
  await expect(refused).toHaveAttribute('data-import', 'failed')
  await expect(refused.getByRole('alert')).toHaveText(/not a PNG, a TIFF or a JPEG/)
  // Put away, and an imported one opened.
  await refused.getByRole('button', { name: 'Put away notes.txt' }).click()
  await expect(page.locator('[data-import]')).toHaveCount(3)
  await imported(page, 'all three.ome.tif').getByRole('link', { name: 'Open it' }).click()
  await expect(page.locator('[data-open] h2')).toHaveText('all three.ome')
  await expect(page.locator('[data-fact="frames"]')).toHaveText('3')
})

test('a frame exported as PNG downloads the server’s bytes, and imports again', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Liver' })
  const burst = await captured(api, 'Liver', 'a burst', 3)
  const asked: string[] = []
  page.on('request', (r) => {
    if (r.url().endsWith('/datasets/export')) asked.push(r.postData() ?? '')
  })
  await page.goto(`/#/gallery/${burst.id}`)
  const part = page.locator('[data-export]')
  await part.locator('[data-field="format"] button').click()
  await page.getByRole('option', { name: 'PNG, a frame' }).click()
  const frame = part.locator('[data-field="frame"] input')
  await frame.fill('2')
  // Enter commits the frame, and exports, as a form's Enter does.
  await frame.press('Enter')
  const link = part.locator('[data-download]')
  await expect(link).toHaveText('Download frame-00001.png')
  const downloading = page.waitForEvent('download')
  await link.click()
  const download = await downloading
  const bytes = await readFile(await download.path())
  const href = (await link.getAttribute('href'))!
  const served = Buffer.from(await (await fetch(server.url + href)).arrayBuffer())
  expect(bytes.equals(served)).toBe(true)
  expect(bytes.equals(await exported(api, burst.id, 'png', 1))).toBe(true)
  expect(asked).toEqual([JSON.stringify({ id: burst.id, format: 'png', frame: 1 })])
  // Listed among its files.
  await expect(page.locator('a', { hasText: 'exports/frame-00001.png' })).toBeVisible()
  // And brought back.
  await page.goto('/#/gallery')
  await page
    .locator('[data-choose]')
    .setInputFiles({ name: download.suggestedFilename(), mimeType: 'image/png', buffer: bytes })
  await expect(card(page, 'frame-00001')).toContainText('Import, one frame')
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the imports and the export pass axe in ${scheme}`, async ({ page, server }) => {
    const api = new Api(server.url)
    await page.emulateMedia({ colorScheme: scheme })
    await act(api, '/datasets/create_project', { name: 'Liver' })
    const one = await captured(api, 'Liver', 'one')
    const png = await exported(api, one.id, 'png')
    await page.goto('/#/gallery')
    await expect(cards(page)).toHaveCount(1)
    await page.locator('[data-choose]').setInputFiles([
      { name: 'one.png', mimeType: 'image/png', buffer: png },
      { name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('not a picture') },
    ])
    await expect(imported(page, 'one.png')).toHaveAttribute('data-import', 'imported')
    await expect(imported(page, 'notes.txt')).toHaveAttribute('data-import', 'failed')
    expect(await axeFaults(page)).toEqual([])
    await card(page, 'one').first().click()
    await expect(page.locator('[data-export]')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
  })
}
