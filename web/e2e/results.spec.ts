// A run's values and two runs compared (P4.09b′) against a server: a burst of four, a recipe that
// develops each frame and measures it run twice, its white changed between, and saved as the newer
// ran. The newer's values sorted by a channel's mean, as the server keeps them; the two compared,
// exactly the nested parameter that differs named, and their values side by side; *Run again*'s
// note of what has changed since; and axe in both themes with all of it open.
import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import type { components } from '../src/api/schema.d.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { captured } from './gallery.ts'

type Recipe = components['schemas']['pipeline_save_recipe_input']['recipe']

/** Each frame developed, at levels to `white`, and measured. */
const measured = (white: number): Recipe => ({
  name: 'measured',
  inputs: { raw: { kind: 'raw' } },
  nodes: [
    { id: 'rgb', node: 'tetera.demosaic', params: {}, inputs: { raw: 'raw' } },
    {
      id: 'show',
      node: 'tetera.display',
      params: { levels: [{ black: 0, white }], curve: 'srgb' },
      inputs: { image: 'rgb.image' },
    },
    { id: 'stats', node: 'tetera.statistics', params: {}, inputs: { image: 'show.image' } },
  ],
  outputs: { image: 'show.image', table: 'stats.table' },
})

/** `measured` run on a burst of four at a white of 4095, then of 2047, as it is saved now. */
async function ready(api: Api) {
  await act(api, '/datasets/create_project', { name: 'Kidney' })
  const burst = await captured(api, 'Kidney', 'the burst', 4)
  for (const white of [4095, 2047]) {
    await act(api, '/pipeline/save_recipe', { recipe: measured(white) })
    const job = await act(api, '/pipeline/run', {
      dataset: burst.id,
      recipe: 'measured',
      whole: true,
    })
    await expect
      .poll(async () => (await act(api, '/jobs/get', { id: job.id })).state, { timeout: 60_000 })
      .toBe('succeeded')
  }
  return burst
}

/** The newer run, and the older, on the burst's results. */
const ran = (page: Page) => page.locator('[data-key]')

async function open(page: Page, id: string) {
  await page.goto(`/#/results/${id}`)
  await expect(ran(page)).toHaveCount(2)
}

test('a run’s values are a table, a row a frame, sorted by a column', async ({ page, server }) => {
  const api = new Api(server.url)
  const burst = await ready(api)
  await open(page, burst.id)
  const newer = ran(page).first()
  await newer.locator('[data-values-of] summary').click()
  const values = newer.locator('[data-values]')
  await expect(values.locator('tbody tr')).toHaveCount(4)
  await expect(values.locator('.counted')).toHaveText('4 of 4 frames')
  // Its columns, each name of the table the recipe gave.
  const names = [
    'pixels',
    ...[0, 1, 2].flatMap((c) => ['mean', 'std', 'min', 'max'].map((n) => `${n}.${c}`)),
  ]
  await expect(values.locator('[data-column]')).toHaveCount(names.length)
  for (const name of names)
    await expect(values.locator(`[data-column="table.${name}"]`)).toHaveCount(1)
  // Sorted by red's mean, ascending, as the server keeps the frames' values.
  const result = (await act(api, '/pipeline/results', { dataset: burst.id }))[0]!
  const frames = await act(api, '/datasets/frames', { id: result.dataset.id })
  const mean = (one: (typeof frames)[number]) =>
    (one.values as { table: Record<string, number> }).table['mean.0']!
  const order = [...frames].sort((a, b) => mean(a) - mean(b) || a.index - b.index)
  const sort = values.locator('[data-column="table.mean.0"]')
  await sort.getByRole('button').click()
  await expect(sort).toHaveAttribute('aria-sort', 'ascending')
  const firsts = values.locator('tbody th')
  await expect(firsts).toHaveText(order.map(({ index }) => String(index + 1)))
  await sort.getByRole('button').click()
  await expect(sort).toHaveAttribute('aria-sort', 'descending')
  const back = [...frames].sort((a, b) => mean(b) - mean(a) || a.index - b.index)
  await expect(firsts).toHaveText(back.map(({ index }) => String(index + 1)))
})

test('two runs compared name exactly the parameter that differs, and Run again what changed', async ({
  page,
  server,
}) => {
  const burst = await ready(new Api(server.url))
  await open(page, burst.id)
  const compared = page.locator('[data-compared]')
  await expect(compared.locator('caption')).toHaveText('One thing differs')
  await expect(compared.locator('[data-differences] tbody tr')).toHaveText([
    /^show\.parameters\.levels\.0\.white\s*4095\s*2047$/,
  ])
  // Their values side by side, at frame 1, then 4: pixels counted alike, the means not.
  const side = compared.locator('[data-side]')
  await expect(side.locator('[data-value="table.pixels"]')).not.toHaveAttribute('data-differs')
  await expect(side.locator('[data-value="table.mean.0"]')).toHaveAttribute('data-differs', 'true')
  await expect(compared.getByLabel('At frame, of 4')).toHaveValue('1')
  await compared.getByLabel('At frame, of 4').fill('4')
  await compared.getByLabel('At frame, of 4').press('Enter')
  await expect(side.locator('[data-value="table.mean.0"]')).toHaveAttribute('data-differs', 'true')
  // The newer ran as it is saved; the older names what has changed since.
  await expect(ran(page).first().locator('.again .about')).toHaveText(
    'measured as it is saved now, in the same tiles or whole frames.',
  )
  const older = ran(page).nth(1).locator('.again .about')
  await expect(older.locator('p')).toHaveText(
    'measured has changed since it ran, and runs as it is saved now:',
  )
  await expect(older.locator('[data-change]')).toHaveText([
    /^show\.parameters\.levels\.0\.white\s*4095 then, 2047 now$/,
  ])
})

for (const scheme of ['light', 'dark'] as const) {
  test(`a run’s values and two compared pass axe in ${scheme}`, async ({ page, server }) => {
    const burst = await ready(new Api(server.url))
    await page.emulateMedia({ colorScheme: scheme })
    await open(page, burst.id)
    await ran(page).first().locator('[data-values-of] summary').click()
    await expect(ran(page).first().locator('[data-values] tbody tr')).toHaveCount(4)
    await expect(page.locator('[data-side] tbody tr').first()).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
  })
}
