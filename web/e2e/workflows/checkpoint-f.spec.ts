// Checkpoint F's workflow (P4.12a): the Gallery, from capture to deletion, from clean data, as a
// person goes through it, by pointer and then by keyboard alone. Two projects made; a frame and a
// burst captured with the live view on, from the Things page as the checkpoint does; a stack of
// three planes scanned, and opened from the Scan tab; the stack in the viewer, each plane with its
// z; the burst found by the search, its frame exported as a PNG and downloaded; that PNG imported
// into the other project, with a file that isn't a picture; a dataset deleted, then a project
// with its datasets. Its deliberate fault, in the notes: the viewer's facts kept from the frame
// before.

import { readFile } from 'node:fs/promises'
import type { Page } from '@playwright/test'
import { expect, test } from '../fixtures.ts'
import { card, cards } from '../gallery.ts'
import { field, planned } from '../scan.ts'
import { online, Person, tabTo, type Way } from './steps.ts'

/** A project in the Gallery's list, its button named with how many datasets it has. */
const projectButton = (page: Page, name: string) =>
  page.locator('.projects').getByRole('button', { name: new RegExp(`^${name} `) })
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const link = (page: Page, name: string) => page.getByRole('link', { name, exact: true })
const dialog = (page: Page) => page.getByRole('dialog')
const asked = (page: Page) => page.getByRole('alertdialog')
const run = (page: Page) => page.locator('[data-run]')
const deep = (page: Page) => page.locator('.deep')
const grid = (page: Page) => page.getByRole('list', { name: 'Datasets' })
const fact = (page: Page, name: string) =>
  page
    .locator('.facts dt', { hasText: new RegExp(`^${name}$`) })
    .locator('xpath=following-sibling::dd[1]')

/** A project made from the Gallery's *New project…*. */
async function project(person: Person, name: string) {
  const { page } = person
  await person.press(button(page, 'New project…'))
  await expect(page.getByLabel('Its name')).toBeFocused()
  await person.type(page.getByLabel('Its name'), name)
  await person.press(dialog(page).getByRole('button', { name: 'Make it' }))
  await expect(dialog(page)).toHaveCount(0)
  await expect(page.getByRole('heading', { name, exact: true })).toBeVisible()
}

/** Captures as `how` asks, from the capture Thing's page: its action run, and completed. */
async function capture(person: Person, how: object) {
  const { page } = person
  const action = page.locator('[data-action="capture"]')
  await person.type(action.locator('input'), JSON.stringify(how))
  await person.press(action.getByRole('button', { name: 'Run' }))
  await expect(action.locator('output')).toHaveText(/^Completed: /)
}

/** The project `name` shown, chosen from the Gallery's projects. */
async function chosen(person: Person, name: string) {
  await person.press(projectButton(person.page, name))
  await expect(person.page.getByRole('heading', { level: 2, name, exact: true })).toBeVisible()
}

/** The frame the viewer shows, its heading and its z. */
async function showing(page: Page, n: number, z: string) {
  await expect(page.getByRole('heading', { name: `Frame ${String(n)} of 3` })).toBeVisible()
  await expect(deep(page)).toHaveAttribute('aria-busy', 'false')
  await expect(fact(page, 'z')).toHaveText(`${z} µm`)
}

async function walk(page: Page, way: Way) {
  const person = new Person(page, way)
  await page.goto('/#/gallery')
  await online(page)

  // Two projects.
  await project(person, 'Liver')
  await project(person, 'Skin')

  // The live view on, then a frame and a burst captured into Liver.
  await person.open('control')
  await person.press(button(page, 'Start'))
  await expect(button(page, 'Stop')).toBeVisible()
  await page.goto('/#/dev/things/capture')
  await capture(person, { project: 'Liver', name: 'one frame', kind: { kind: 'single' } })
  await capture(person, { project: 'Liver', name: 'a burst', kind: { kind: 'burst', count: 3 } })
  await page.goto('/#/gallery')
  await chosen(person, 'Liver')
  // The burst's card once its frames are written: some seconds after its job started.
  await expect(cards(page)).toHaveText([/a burst/, /one frame/], { timeout: 30_000 })
  await expect(card(page, 'a burst')).toContainText(/Capture.*3 frames/)
  await expect(card(page, 'one frame')).toContainText(/Capture.*one frame/)

  // A stack of three planes scanned into Liver, and opened from the Scan tab.
  await person.open('scan')
  await planned(page)
  await person.pick(field(page, 'project').getByRole('combobox'), 'Liver')
  await person.toggle(field(page, 'pattern'), 'A z range')
  for (const [name, value] of [
    ['range.from', '1000'],
    ['range.to', '1004'],
    ['range.step', '2'],
  ] as const)
    await person.type(field(page, name).locator('input'), value, true)
  await person.type(field(page, 'name').locator('input'), 'Through focus')
  await planned(page)
  // Start waits while the plan is asked again, as what it is made from is read.
  await expect(async () => {
    if ((await run(page).count()) === 0) await person.press(button(page, 'Start the scan'))
    await expect(run(page)).toBeVisible({ timeout: 1_000 })
  }).toPass({ timeout: 20_000 })
  await expect(run(page)).toHaveAttribute('data-run', 'succeeded', { timeout: 60_000 })
  await expect(run(page)).toContainText('Done: 3 planes in')
  await person.press(link(page, 'Open in the Gallery'))
  await expect(page.locator('[data-open] h2')).toHaveText('Through focus')

  // The stack in the viewer, each plane with its z.
  await person.press(link(page, 'View'))
  await showing(page, 1, '1000.00')
  if (way === 'pointer') await button(page, 'After').click()
  else {
    await tabTo(page, deep(page))
    await page.keyboard.press('PageDown')
  }
  await showing(page, 2, '1002.00')
  await person.press(link(page, 'Back to Through focus'))
  await person.press(link(page, 'Back to Liver'))
  await expect(cards(page)).toHaveCount(3)

  // The burst found by the search, and its second frame exported as a PNG.
  await person.type(field(page, 'search').locator('input'), 'burst')
  await expect(cards(page)).toHaveText([/a burst/])
  await person.openIn(grid(page), card(page, 'a burst'))
  await expect(page.locator('[data-open] h2')).toHaveText('a burst')
  await expect(page.locator('[data-fact="frames"]')).toHaveText('3')
  const exporting = page.locator('[data-export]')
  await person.pick(exporting.locator('[data-field="format"] button'), 'PNG, a frame')
  await person.type(exporting.locator('[data-field="frame"] input'), '2', true)
  const download = exporting.locator('[data-download]')
  await expect(download).toHaveText('Download frame-00001.png', { timeout: 30_000 })
  const downloading = page.waitForEvent('download')
  await person.press(download)
  const png = await readFile(await (await downloading).path())

  // That PNG imported into Skin, with a file that isn't a picture; the search, which is the
  // Gallery's, not a project's, cleared first.
  await person.press(link(page, 'Back to Liver'))
  await person.type(field(page, 'search').locator('input'), '')
  await expect(cards(page)).toHaveCount(3)
  await chosen(person, 'Skin')
  await person.choose(button(page, 'Import pictures…'), [
    { name: 'frame-00001.png', mimeType: 'image/png', buffer: png },
    { name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('not a picture') },
  ])
  await expect(card(page, 'frame-00001')).toContainText(/Import.*one frame/)
  const notes = page.locator('[data-import]').filter({ hasText: 'notes.txt' })
  await expect(notes).toHaveAttribute('data-import', 'failed')
  await expect(notes.getByRole('alert')).toHaveText(/not a PNG, a TIFF or a JPEG/)

  // A dataset deleted, then Skin with its dataset.
  await chosen(person, 'Liver')
  await person.openIn(grid(page), card(page, 'one frame'))
  await person.press(button(page, 'Delete…'))
  await expect(asked(page).getByRole('heading')).toHaveText('Delete one frame?')
  await person.press(asked(page).getByRole('button', { name: 'Delete', exact: true }))
  await expect(cards(page)).toHaveText([/Through focus/, /a burst/])
  await chosen(person, 'Skin')
  await person.press(button(page, 'Delete…'))
  await expect(asked(page).getByRole('listitem')).toHaveText(['frame-00001'])
  await person.press(asked(page).getByRole('button', { name: 'Delete', exact: true }))
  await expect(projectButton(page, 'Skin')).toHaveCount(0)
  await expect(projectButton(page, 'Liver')).toBeVisible()
}

test('by pointer: projects, captures, a stack, the viewer, an export, an import, and deletions', async ({
  page,
}) => {
  await walk(page, 'pointer')
})

test('by keyboard alone: the same, each control reached by Tab and each tab by its digit', async ({
  page,
}) => {
  await walk(page, 'keyboard')
})
