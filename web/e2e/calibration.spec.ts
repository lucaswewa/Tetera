// Covers: src/features/calibration/, src/features/settings/SettingsTab.vue, src/app/SettingsRoute.vue
// Calibration's wizard in Chromium (P4.11b), against a real server's simulator: the dark and the
// pixel size run from it, each a job, the place moving on as each ends, the pixel within 0.5 % of
// the simulator's truth, and two versions to choose from; a reload while a step's job waits its
// turn resumes the wizard at that step, the server's place, not the first not done; and the
// section passes axe in both themes.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

/** Property `name` of `thing`, as the server has it. */
const read = async <T>(url: string, thing: string, name: string): Promise<T> =>
  (await (await fetch(`${url}/${thing}/${name}`)).json()) as T

const wizard = (page: Page) => page.locator('[data-calibration]')
const step = (page: Page, part: string) => wizard(page).locator(`[data-step="${part}"]`)
const shown = (page: Page) => wizard(page).locator('[data-shown]')

/** Step `part`'s state in the list, as it says it. */
const state = (page: Page, part: string) => step(page, part).locator('.state')

test('the dark and the pixel size are run from the wizard, the pixel within 0.5 % of the truth', async ({
  page,
  server,
}) => {
  // Two jobs, each waited for up to a minute: beside the whole suite they took 50 s together,
  // and over the default minute once WSL's clock ran fast (R11).
  test.setTimeout(180_000)
  await page.goto('/#/settings/calibration')
  await expect(page.getByRole('heading', { name: 'Calibration', level: 2 })).toBeVisible()
  await expect(wizard(page).locator('.objective')).toHaveText('For the 20x objective.')
  await expect(wizard(page).locator('[data-step] .name')).toHaveText([
    'Dark',
    'Flat field',
    'Pixel size',
    'Colour',
  ])
  await expect(step(page, 'dark')).toHaveAttribute('aria-current', 'step')
  await expect(shown(page)).toHaveAttribute('data-shown', 'dark')
  await expect(wizard(page).locator('[data-versions] .in-use')).toHaveText(
    'No version yet for this objective.',
  )

  // The dark: a job, and once it ends, done, and the place on to the flat.
  await shown(page).getByRole('button', { name: 'Run', exact: true }).click()
  await expect(state(page, 'dark')).toHaveText('Done', { timeout: 60_000 })
  await expect(step(page, 'flat')).toHaveAttribute('aria-current', 'step')
  await expect(shown(page)).toHaveAttribute('data-shown', 'flat')

  // The pixel size, chosen out of turn: done, what it found said, the place still the flat's.
  await step(page, 'pixel_size').getByRole('button').click()
  await expect(shown(page)).toHaveAttribute('data-shown', 'pixel_size')
  await shown(page).getByRole('button', { name: 'Run', exact: true }).click()
  await expect(state(page, 'pixel_size')).toHaveText('Done', { timeout: 60_000 })
  await expect(step(page, 'flat')).toHaveAttribute('aria-current', 'step')
  const set = await read<{ version: number; geometry: { pixel_um: number } }>(
    server.url,
    'calibration',
    'current',
  )
  const truths = await read<{ objectives: { name: string; pixel_um: number }[] }>(
    server.url,
    'simulation',
    'truths',
  )
  const truth = truths.objectives.find((one) => one.name === '20x')!.pixel_um
  expect(Math.abs(set.geometry.pixel_um / truth - 1)).toBeLessThan(0.005)
  await step(page, 'pixel_size').getByRole('button').click()
  await expect(shown(page).locator('[data-found]')).toContainText(
    `A pixel is ${set.geometry.pixel_um.toFixed(4)} µm at the sample`,
  )

  // Two versions: the second in use, the first to choose.
  const versions = wizard(page).locator('[data-versions]')
  await expect(versions.locator('[data-in-use]')).toContainText(
    `In use: version ${String(set.version)}`,
  )
  await expect(versions.locator('[data-in-use]')).toContainText('with Dark, Pixel size.')
  await versions.getByRole('combobox', { name: 'Version' }).click()
  await page.getByRole('option', { name: /^Version 1,/ }).click()
  await versions.getByRole('button', { name: 'Use this version' }).click()
  await expect(versions.locator('[data-in-use]')).toContainText('In use: version 1')
  await expect(state(page, 'pixel_size')).toHaveText('Not done')
  await expect(state(page, 'dark')).toHaveText('Done')
})

test("a reload while a step's job waits its turn resumes the wizard at that step", async ({
  page,
  server,
}) => {
  // Its last job is waited for up to two minutes, more than the default for the whole test.
  test.setTimeout(180_000)
  const api = new Api(server.url)
  await page.goto('/#/settings/calibration')
  await expect(shown(page)).toHaveAttribute('data-shown', 'dark')
  // Another hardware job first, so the pixel size's waits its turn.
  await act(api, '/autofocus/autofocus', {})
  await step(page, 'pixel_size').getByRole('button').click()
  await shown(page).getByRole('button', { name: 'Run', exact: true }).click()
  await expect(step(page, 'pixel_size')).toHaveAttribute('aria-current', 'step')

  await page.reload()
  // The server's place: the step whose job goes on, not the first not done, nor the dark.
  await expect(step(page, 'pixel_size')).toHaveAttribute('aria-current', 'step')
  await expect(shown(page)).toHaveAttribute('data-shown', 'pixel_size')
  await expect(state(page, 'pixel_size')).toHaveText(/Waiting its turn|Running/)
  await expect(state(page, 'dark')).toHaveText('Not done')
  await expect(shown(page).getByRole('button', { name: 'Cancel', exact: true })).toBeVisible()

  // Once it ends, after the autofocus, the place is the first not done.
  await expect(state(page, 'pixel_size')).toHaveText('Done', { timeout: 120_000 })
  await expect(step(page, 'dark')).toHaveAttribute('aria-current', 'step')
  await expect(shown(page)).toHaveAttribute('data-shown', 'dark')
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the Calibration section passes axe in ${scheme}`, async ({ page, server }) => {
    const api = new Api(server.url)
    await page.emulateMedia({ colorScheme: scheme })
    // A version made, so the versions' choice shows, and a refusal said.
    for (let made = 0; made < 2; made += 1) {
      const { id } = (await act(api, '/calibration/pixel_size', {})) as { id: string }
      await expect
        .poll(async () => ((await act(api, '/jobs/get', { id })) as { state: string }).state, {
          timeout: 60_000,
        })
        .toBe('succeeded')
    }
    await page.goto('/#/settings/calibration')
    await expect(state(page, 'pixel_size')).toHaveText('Done')
    await expect(wizard(page).locator('[data-versions] form')).toBeVisible()
    await step(page, 'pixel_size').getByRole('button').click()
    await expect(shown(page).locator('[data-found]')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
  })
}
