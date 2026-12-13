// Covers: src/features/gallery/, src/ui/AlertDialog.vue, src/ui/NameDialog.vue
// A dataset's details in Chromium (P4.08a″), against a real server: what a burst holds, its frames
// by the page, and a file of it downloaded; a result's provenance, and the way between it and its
// source; a dataset and a project renamed from the page, every page told; a dataset deleted with
// its results, by its button and by its card's Delete key, and a project with its datasets, each
// after a dialog that names what goes; and all of it passing axe in both themes.

import { readFile } from 'node:fs/promises'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import type { components } from '../src/api/schema.d.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { captured, card, cards, once } from './gallery.ts'

const RECIPE = 'developed'
/** A recipe of its own, as the stock ones for raw frames take a master dark. */
const DEVELOPED: components['schemas']['pipeline_save_recipe_input']['recipe'] = {
  name: RECIPE,
  inputs: { raw: { kind: 'raw' } },
  nodes: [
    { id: 'rgb', node: 'tetera.demosaic', params: {}, inputs: { raw: 'raw' } },
    {
      id: 'show',
      node: 'tetera.display',
      params: { levels: [{ black: 0, white: 4095 }], curve: 'srgb' },
      inputs: { image: 'rgb.image' },
    },
  ],
  outputs: { image: 'show.image' },
}

/** A capture in Liver, and its result by [`RECIPE`]. */
async function resulted(api: Api) {
  await act(api, '/datasets/create_project', { name: 'Liver' })
  const source = await captured(api, 'Liver', 'the first')
  await act(api, '/pipeline/save_recipe', { recipe: DEVELOPED })
  await act(api, '/pipeline/run', { dataset: source.id, recipe: RECIPE })
  const result = await once(RECIPE, async () => {
    const [found] = await act(api, '/pipeline/results', { dataset: source.id })
    return found?.dataset
  })
  return { source, result }
}

test('a burst’s details: what it holds, its frames by the page, and a file had', async ({
  page,
  server,
}) => {
  // More than a page of frames: its capture takes more than a minute beside the whole suite.
  test.setTimeout(180_000)
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Liver' })
  const { id } = await captured(api, 'Liver', 'a burst', 60)
  await page.goto(`/#/gallery/${id}`)
  const fact = (name: string) => page.locator(`[data-fact="${name}"]`)
  await expect(fact('kind')).toHaveText('Capture')
  await expect(fact('frames')).toHaveText('60')
  await expect(fact('format')).toHaveText(/^Raw colour, \w{4}, 12 bits$/)
  await expect(fact('pixelSize')).toHaveText(/^[\d.]+ µm$/)
  const rows = page.locator('.frames tbody tr')
  const pager = page.locator('.pager [role="status"]')
  await expect(rows).toHaveCount(50)
  await expect(rows.first().locator('td').nth(1)).toHaveText('0.000')
  await expect(pager).toHaveText('1 to 50 of 60')
  await page.getByRole('button', { name: 'The 50 after' }).click()
  await expect(rows).toHaveCount(10)
  await expect(pager).toHaveText('51 to 60 of 60')
  await page.getByText('The instrument as it was').click()
  await expect(page.locator('details')).toContainText('exposure')
  const downloading = page.waitForEvent('download')
  await page.getByRole('link', { name: 'metadata.json' }).click()
  const file = await (await downloading).path()
  expect((JSON.parse(await readFile(file, 'utf8')) as { id: string }).id).toBe(id)
})

test('a result says where it came from, and the way goes there and back', async ({
  page,
  server,
}) => {
  const { source, result } = await resulted(new Api(server.url))
  await page.goto(`/#/gallery/${source.id}`)
  await page.locator('[data-results] li').getByRole('link').click()
  const origin = page.locator('[data-origin]')
  await expect(page.getByRole('heading', { name: result.name })).toBeVisible()
  await expect(origin).toContainText(RECIPE)
  await expect(origin.locator('ol > li').first()).toContainText('version')
  await origin.getByRole('link', { name: 'its source' }).click()
  await expect(page.getByRole('heading', { name: 'the first' })).toBeVisible()
  await expect(origin).toHaveCount(0)
})

test('a dataset and a project are renamed here, and every page shows it', async ({
  page,
  context,
  server,
}) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Liver' })
  const { id } = await captured(api, 'Liver', 'the first')
  const other = await context.newPage()
  await other.goto('/#/gallery')
  await expect(card(other, 'the first')).toBeVisible()
  await page.goto(`/#/gallery/${id}`)
  await page.getByRole('button', { name: 'Rename…' }).click()
  const name = page.getByRole('dialog').getByRole('textbox')
  await expect(name).toHaveValue('the first')
  await name.fill('the left edge')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { name: 'the left edge' })).toBeVisible()
  await expect(card(other, 'the left edge')).toBeVisible()
  await page.getByRole('link', { name: 'Back to Liver' }).click()
  await page.getByRole('button', { name: 'Rename…' }).click()
  await name.fill('a/b')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog')).toContainText('a/b')
  await name.fill('Kidney')
  await page.keyboard.press('Enter')
  for (const one of [page, other]) {
    await expect(one.getByRole('heading', { name: 'Kidney' })).toBeVisible()
    await expect(card(one, 'the left edge')).toBeVisible()
  }
})

test('a dataset goes with its results, and a project with its datasets, each named first', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  const { source, result } = await resulted(api)
  await captured(api, 'Liver', 'the second')
  const asked = page.getByRole('alertdialog')
  await page.goto(`/#/gallery/${source.id}`)
  await page.getByRole('button', { name: 'Delete…' }).click()
  await expect(asked).toContainText('its result goes with it')
  await expect(asked.getByRole('listitem')).toHaveText([result.name])
  await asked.getByRole('button', { name: 'Cancel' }).click()
  await expect(page.getByRole('heading', { name: 'the first' })).toBeVisible()
  await page.getByRole('button', { name: 'Delete…' }).click()
  await asked.getByRole('button', { name: 'Delete' }).click()
  await expect(cards(page)).toHaveText([/the second/])
  expect(await act(api, '/datasets/list', { project: 'Liver' })).toHaveLength(1)
  // By its card's Delete key; and nothing goes unless it is said.
  await captured(api, 'Liver', 'the third')
  await expect(cards(page)).toHaveCount(2)
  await card(page, 'the third').focus()
  await page.keyboard.press('Delete')
  await expect(asked).toContainText('Delete the third?')
  await page.keyboard.press('Escape')
  await expect(card(page, 'the third')).toBeFocused()
  await page.keyboard.press('Delete')
  await asked.getByRole('button', { name: 'Delete' }).click()
  await expect(cards(page)).toHaveText([/the second/])
  await page.getByRole('button', { name: 'Delete…' }).click()
  await expect(asked.getByRole('listitem')).toHaveText(['the second'])
  await asked.getByRole('button', { name: 'Delete' }).click()
  await expect(page.locator('.projects')).toContainText('None yet.')
  expect(await (await page.request.get('/datasets/projects')).json()).toEqual([])
})

for (const scheme of ['light', 'dark'] as const) {
  test(`a dataset’s details pass axe in ${scheme}: a source, a result and the dialogs`, async ({
    page,
    server,
  }) => {
    const { source, result } = await resulted(new Api(server.url))
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto(`/#/gallery/${source.id}`)
    await page.getByText('The instrument as it was').click()
    await expect(page.locator('.frames tbody tr')).toHaveCount(1)
    expect(await axeFaults(page)).toEqual([])
    await page.getByRole('button', { name: 'Rename…' }).click()
    await expect(page.getByRole('dialog')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
    await page.keyboard.press('Escape')
    await page.getByRole('button', { name: 'Delete…' }).click()
    await expect(page.getByRole('alertdialog')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
    await page.keyboard.press('Escape')
    await page.locator('[data-results]').getByRole('link', { name: result.name }).click()
    await expect(page.locator('[data-origin]')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
  })
}
