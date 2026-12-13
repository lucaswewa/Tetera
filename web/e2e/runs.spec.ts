// Runs and their results (P4.09b) against a server: a saved recipe run from the editor on two
// captures, a job each, followed under Runs; each result's page, reached from the run and from the
// Gallery's dataset, with its provenance as the server keeps it; *Run again*, reused; and axe in
// both themes with the dialog open, and with a result's provenance open.
import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import type { components } from '../src/api/schema.d.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { captured } from './gallery.ts'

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

/** Two captures in Liver, and `DEVELOPED` saved. */
async function ready(api: Api) {
  await act(api, '/datasets/create_project', { name: 'Liver' })
  const first = await captured(api, 'Liver', 'the first')
  const second = await captured(api, 'Liver', 'the second')
  await act(api, '/pipeline/save_recipe', { recipe: DEVELOPED })
  return { first, second }
}

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const dialog = (page: Page) => page.getByRole('dialog')
const done = (page: Page) => page.locator('[data-run][data-state="succeeded"]')

/** Runs `DEVELOPED` from the editor on the datasets named. */
async function run(page: Page, ...names: string[]) {
  await page.goto(`/#/workspace/${RECIPE}`)
  await expect(page.locator('#recipe-heading')).toHaveText(RECIPE)
  await button(page, 'Run on…').click()
  for (const name of names)
    await dialog(page).locator(`[data-dataset="${name}"] [role="checkbox"]`).click()
  await button(page, names.length === 1 ? 'Run on one' : `Run on ${names.length}`).click()
  await expect(dialog(page)).toHaveCount(0)
}

test('a run on two datasets makes a job each, and each result shows its provenance', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  const { first, second } = await ready(api)
  await run(page, 'the first', 'the second')
  // A job each, followed to its end.
  await expect(done(page)).toHaveCount(2)
  // Run in the order listed, the newest dataset first; the newest run is at the top.
  await expect(page.locator('[data-run]')).toContainText([
    `${RECIPE} on the first`,
    `${RECIPE} on the second`,
  ])
  await expect(done(page).first()).toContainText('one result')
  const jobs = await act(api, '/jobs/list', {})
  expect(jobs.filter(({ name }) => name.includes(RECIPE))).toHaveLength(2)
  // Each result's provenance, as the server keeps it: one from the run, one from the Gallery.
  await done(page).filter({ hasText: 'the first' }).getByRole('link').click()
  await expect(page).toHaveURL(new RegExp(`#/results/${first.id}$`))
  for (const [dataset, reach] of [
    [first, async () => undefined],
    [
      second,
      async () => {
        await page.goto(`/#/gallery/${second.id}`)
        await page.getByRole('link', { name: 'Its results in the Workspace' }).click()
      },
    ],
  ] as const) {
    await reach()
    await expect(page.locator('h1')).toHaveText(`Results of ${dataset.name}`)
    const [result] = await act(api, '/pipeline/results', { dataset: dataset.id })
    const ran = page.locator(`[data-key="${result!.provenance.key}"]`)
    await expect(page.locator('[data-key]')).toHaveCount(1)
    await ran.locator('summary', { hasText: 'Where it came from' }).click()
    const fact = (name: string) => ran.locator(`[data-fact="${name}"]`)
    await expect(fact('recipe')).toHaveText(RECIPE)
    await expect(fact('frames')).toHaveText('In tiles of 1,024 × 1,024')
    await expect(fact('given')).toHaveText('raw, the frames')
    await expect(fact('calibration')).toHaveText('None')
    await expect(fact('tetera')).toHaveText(result!.provenance.tetera)
    await expect(fact('backend')).toHaveText(result!.provenance.backend)
    await expect(fact('key')).toHaveText(result!.provenance.key)
    await expect(ran.locator('[data-step]')).toHaveText([
      'rgbtetera.demosaic, version 1{}',
      'showtetera.display, version 1{"levels":[{"black":0,"white":4095}],"curve":"srgb"}',
    ])
    await expect(ran.locator('[data-output="image"]')).toContainText(result!.dataset.name)
    await expect(ran.getByRole('link', { name: 'View “image”' })).toHaveAttribute(
      'href',
      `#/gallery/${result!.dataset.id}/view/1`,
    )
  }
})

test('a run again with the same key says reused', async ({ page, server }) => {
  const api = new Api(server.url)
  const { first } = await ready(api)
  await run(page, 'the first')
  await expect(done(page)).toHaveCount(1)
  await done(page).getByRole('link').click()
  const ran = page.locator('[data-key]')
  await expect(ran).toHaveCount(1)
  await expect(ran.locator('[data-reused]')).toHaveCount(0)
  await button(page, 'Run again').click()
  await expect(ran.locator('[data-reused]')).toHaveText('Reused by a run just now')
  await expect(done(page).first()).toHaveText(
    `${RECIPE} on the first Reused: the same recipe had run on the same inputs`,
  )
  // Still one run, and one result.
  await expect(ran).toHaveCount(1)
  expect(await act(api, '/pipeline/results', { dataset: first.id })).toHaveLength(1)
})

for (const scheme of ['light', 'dark'] as const) {
  test(`runs and results pass axe in ${scheme}: the dialog, and a result's provenance`, async ({
    page,
    server,
  }) => {
    await ready(new Api(server.url))
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto(`/#/workspace/${RECIPE}`)
    await expect(page.locator('#recipe-heading')).toHaveText(RECIPE)
    await button(page, 'Run on…').click()
    await expect(dialog(page).locator('[data-dataset]')).toHaveCount(2)
    await dialog(page).locator('[data-dataset="the first"] [role="checkbox"]').click()
    expect(await axeFaults(page, '[role="dialog"]')).toEqual([])
    await button(page, 'Run on one').click()
    await expect(done(page)).toHaveCount(1)
    expect(await axeFaults(page)).toEqual([])
    await done(page).getByRole('link').click()
    await page.locator('[data-key] summary', { hasText: 'Where it came from' }).click()
    await expect(page.locator('[data-provenance]')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
  })
}
