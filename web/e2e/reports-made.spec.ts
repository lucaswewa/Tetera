// Covers: src/features/reports/, src/features/gallery/DatasetFiles.vue, src/app/router.ts
// Reports made in Chromium (P4.10d⁗), against a real server: *Recognition's summary* made of a
// capture from its row, followed in the pane, and seen at its own address, its title in the frame,
// printed through the frame's window and its HTML downloaded; the same report reached from the
// Gallery's details; a report's PDF, as Chromium prints it, each figure whole on one page, one
// made to end at the first page's foot moved on with its caption; and the pages passing axe in
// both themes, the dialog open, a report made, and the report seen.

import { readFile } from 'node:fs/promises'
import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { captured } from './gallery.ts'
import { pagesOf } from './pdf.ts'

const RECOGNITION = "Recognition's summary"

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })

/** A capture *cortex* in project *Kidney*. */
async function cortex(api: Api) {
  await act(api, '/datasets/create_project', { name: 'Kidney' })
  return captured(api, 'Kidney', 'cortex')
}

/** *Recognition's summary* made of `dataset` from its row in the library, followed until it is. */
async function made(page: Page, dataset: string) {
  await page.goto('/#/reports')
  await button(page, `Make ${RECOGNITION} on…`).click()
  const dialog = page.getByRole('dialog')
  await dialog.locator(`[data-dataset="${dataset}"] [role="checkbox"]`).click()
  await dialog.getByRole('button', { name: 'Make one', exact: true }).click()
  await expect(dialog).toBeHidden()
  const one = page.locator('[data-made]')
  await expect(one.locator('.standing')).toHaveText('Made')
  return one
}

/** The report `report` of `dataset`, made: its artifact's id. */
async function reportOf(api: Api, template: string, dataset: string) {
  const job = await act(api, '/reports/make', { template, dataset })
  for (;;) {
    const { state, error, result } = await act(api, '/jobs/get', { id: job.id })
    if (state === 'succeeded') return (result as { artifact: string }).artifact
    if (state === 'failed' || state === 'cancelled')
      throw new Error(`the report ${state}: ${error}`)
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
}

test('a report made from its row is followed, seen at its own address, printed and downloaded', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  const { id } = await cortex(api)
  const one = await made(page, 'cortex')
  await expect(one.locator('.what')).toHaveText(`${RECOGNITION} of cortex`)
  await one.getByRole('link', { name: 'See the report' }).click()
  await expect(page).toHaveURL(new RegExp(`#/report/${id}/[0-9a-f-]+$`))
  await expect(page.locator('#report-heading')).toHaveText('What was found in cortex')
  // The rail marks the Workspace.
  await expect(page.locator('nav a[aria-current]')).toHaveText(/Workspace/)
  // In its frame, the server's page: a capture has none of what the template names, and says so.
  const frame = page.frameLocator('iframe[data-report]')
  await expect(frame.locator('h1')).toHaveText('What was found in cortex')
  await expect(frame.getByText('No artifact here is named')).toHaveCount(4)
  // Printed through the frame's own window: the browser's dialog is its own, so it is stood in for.
  await expect(button(page, 'Print')).toBeEnabled()
  await page.evaluate(() => {
    const frame = document.querySelector<HTMLIFrameElement>('iframe[data-report]')!
    ;(frame.contentWindow as Window & { print(): void }).print = () =>
      void ((window as unknown as { printed: number }).printed = 1)
  })
  await button(page, 'Print').click()
  expect(await page.evaluate(() => (window as unknown as { printed?: number }).printed)).toBe(1)
  // Its HTML, as the dataset keeps it.
  const [download] = await Promise.all([
    page.waitForEvent('download'),
    page.getByRole('link', { name: 'Download its HTML' }).click(),
  ])
  expect(download.suggestedFilename()).toBe('report.html')
  const html = await readFile((await download.path())!, 'utf8')
  expect(html).toContain('<h1>What was found in cortex</h1>')
  // The same report, from the Gallery's details of the dataset.
  const report = page.url().split('/').at(-1)!
  await page.goto(`/#/gallery/${id}`)
  await page
    .locator(`[data-artifact="${report}"]`)
    .getByRole('link', { name: 'See the report' })
    .click()
  await expect(page.locator('#report-heading')).toHaveText('What was found in cortex')
})

/** A region of the frame. */
interface Region {
  x: number
  y: number
  width: number
  height: number
}

/** A template *Pages*: text, a picture of `region` of the frame, *Plate one*; the whole frame,
 * *Plate two*; and the region's mirror, *Plate three*, its pictures each its own. */
async function pages(api: Api, region: Region, width: number) {
  const paragraph = 'A paragraph to fill the page, as a report has before its figures. '.repeat(8)
  await act(api, '/reports/save_template', {
    template: {
      name: 'Pages',
      summary: 'Figures across pages.',
      title: 'Pages of {name}',
      blocks: [
        { kind: 'text', markdown: Array(4).fill(paragraph).join('\n\n') },
        { kind: 'frame', frame: 0, region, look: {}, caption: 'Plate one' },
        { kind: 'frame', frame: 0, look: {}, caption: 'Plate two' },
        {
          kind: 'frame',
          frame: 0,
          region: { ...region, x: width - region.width - region.x },
          look: {},
          caption: 'Plate three',
        },
      ],
    },
  })
}

// An A4 page's printed area, its margins the report's (18 mm by 16 mm), in CSS pixels.
const PRINTED = { width: ((210 - 2 * 16) * 96) / 25.4, height: ((297 - 2 * 18) * 96) / 25.4 }

test("a report's PDF holds each figure whole on one page, its picture and its caption", async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  const { id } = await cortex(api)
  // The first figure's place, as printed: the report laid out as wide as a printed page, which
  // is the first page as long as it fits on it.
  const { width, height } = (await act(api, '/datasets/get', { id })).metadata.spec
  const half = { x: 0, y: 0, width: Math.round(width / 2), height: Math.round(height / 2) }
  await pages(api, half, width)
  await page.emulateMedia({ media: 'print' })
  await page.goto(`/api/v1/reports/${await reportOf(api, 'Pages', id)}`)
  const placed = await page.evaluate((printed) => {
    document.body.style.width = `${printed}px`
    const picture = document.querySelector('figure img')!.getBoundingClientRect()
    const caption = document.querySelector('figcaption')!.getBoundingClientRect()
    return { top: picture.top + scrollY, width: picture.width, caption: caption.height }
  }, PRINTED.width)
  // The region made as tall as ends its picture half its caption's height above the page's
  // foot: the picture fits on the first page, its caption doesn't.
  const tall = Math.round(
    ((PRINTED.height - placed.caption / 2 - placed.top) * half.width) / placed.width,
  )
  expect(tall).toBeGreaterThan(placed.caption)
  expect(tall).toBeLessThanOrEqual(height)
  await pages(api, { ...half, height: tall }, width)
  await page.goto(`/api/v1/reports/${await reportOf(api, 'Pages', id)}`)
  const printed = pagesOf(await page.pdf({ preferCSSPageSize: true }))
  // Each picture drawn once, on the page its caption is on; the first, whole, starts page two.
  const pictures = printed.flatMap(({ pictures }, at) =>
    pictures.map(({ object }) => ({ object, at })),
  )
  expect(new Set(pictures.map(({ object }) => object)).size).toBe(3)
  expect(pictures.map(({ at }) => at)).toEqual(
    ['Plate one', 'Plate two', 'Plate three'].map((caption) =>
      printed.findIndex(({ text }) => text.includes(caption)),
    ),
  )
  expect(pictures[0]!.at).toBe(1)
  expect(printed[0]!.text).toContain('Pages of cortex')
})

for (const scheme of ['light', 'dark'] as const) {
  test(`reports made pass axe in ${scheme}: the dialog, the pane, and a report seen`, async ({
    page,
    server,
  }) => {
    await page.emulateMedia({ colorScheme: scheme })
    const api = new Api(server.url)
    await cortex(api)
    await page.goto('/#/reports')
    await button(page, `Make ${RECOGNITION} on…`).click()
    await expect(page.getByRole('dialog').locator('[data-dataset]')).toHaveCount(1)
    expect(await axeFaults(page, '[role="dialog"]')).toEqual([])
    await page.keyboard.press('Escape')
    const one = await made(page, 'cortex')
    expect(await axeFaults(page)).toEqual([])
    await one.getByRole('link', { name: 'See the report' }).click()
    await expect(page.frameLocator('iframe[data-report]').locator('h1')).toBeVisible()
    await expect(button(page, 'Print')).toBeEnabled()
    // The app's page around the report: the report's own page is paper, the server's (P4.10d).
    expect(await axeFaults(page, '.report-page')).toEqual([])
  })
}
