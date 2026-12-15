// Checkpoint G's workflow (P4.12a): Settings, Logging, About and Power, from clean data, as a
// person goes through them, by pointer and then by keyboard alone. A scratch folder chosen for
// the next start waits for a restart; the log shows the settings changed; About shows the
// scratch root as it is; a power action is asked as a dry run, and runs nothing; then the restart
// that the setting waits for, from Settings' banner. Its server's power acts, on stand-ins in its
// own folder (P4.11d), and the test stops it and starts it again in that folder and on that port,
// as systemd would: the app says *Restarting*, comes back by itself, and the scratch root has
// moved. Its deliberate fault, in the notes: the scratch root kept for the next start not taken.

import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { expect, test } from '../fixtures.ts'
import { ran, removeServer, startServer, type Server } from '../server.ts'
import { clickTab, online, openTab, press, tabTo, word } from './steps.ts'

const CHANGED = 'the settings changed'
const RESTART = 'systemctl --user restart --no-block tetera-e2e.service'

const banner = (page: Page) => page.locator('[data-panel="restart"]')
const dialog = (page: Page) => page.getByRole('alertdialog')
const scratchDisk = (page: Page) => page.locator('[data-disk="scratch"]')
const action = (page: Page, name: string) => page.locator(`[data-action="${name}"]`)

/** A server whose power acts on stand-ins, and the folder the scratch root moves to. */
async function acting() {
  const server = await startServer({ acting: true })
  return { server, moved: join(server.folder, 'scratch-moved') }
}

/** What the scratch root's line in About shows: its path, at the end. */
async function scratchRoot(page: Page): Promise<string> {
  await expect(scratchDisk(page)).toBeVisible()
  return (await scratchDisk(page).innerText()).trim()
}

/** The restart's end: the server stopped as systemd would, *Restarting* meanwhile, then started
 * again in its folder and on its port; the app back by itself, nothing waiting for a restart. */
async function restarted(page: Page, first: Server): Promise<Server> {
  await expect.poll(() => ran(first)).toEqual([RESTART])
  expect(await first.stop()).toBe(0)
  await expect(word(page)).toHaveAttribute('data-state', 'restarting')
  await expect(page.getByRole('heading', { name: 'Tetera is restarting…' })).toBeVisible()
  const again = await startServer({ folder: first.folder, port: first.port })
  await online(page)
  await expect(banner(page)).toHaveCount(0)
  return again
}

/** The workflow's checks after the restart: About shows the scratch root moved. */
async function moved(page: Page, folder: string) {
  await expect(scratchDisk(page)).toContainText(folder)
}

test('by pointer: a setting waits for a restart, the log shows it, About, a dry run, and the restart', async ({
  page,
}) => {
  const { server: first, moved: folder } = await acting()
  let again: Server | undefined
  try {
    // Settings: a scratch folder for the next start, and the restart it waits for.
    await page.goto(`${first.url}/#/settings`)
    await online(page)
    const scratch = page.locator('[data-field="scratch"]')
    await scratch.getByRole('textbox', { name: 'Scratch folder' }).fill(folder)
    await scratch.getByRole('button', { name: 'Apply' }).click()
    await expect(banner(page).getByRole('heading')).toHaveText('A restart is needed')
    await expect(banner(page)).toContainText(
      `The scratch root moves to ${folder} at the next start`,
    )

    // Logging: the settings changed, at the tail.
    await clickTab(page, 'logging')
    await expect(page.locator('[data-seq] .message').filter({ hasText: CHANGED })).toHaveCount(1)

    // About: the scratch root as it is now, not yet moved.
    await clickTab(page, 'about')
    await expect(page.getByText('Running for')).toBeVisible()
    expect(await scratchRoot(page)).not.toContain(folder)

    // Power: the service's restart asked as a dry run, which runs nothing.
    await clickTab(page, 'power')
    await page.getByRole('checkbox').check()
    await page.getByRole('button', { name: 'Restart the service…' }).click()
    await expect(dialog(page).locator('[data-dry-run]')).toBeVisible()
    await expect(dialog(page).locator('[data-left]')).toHaveText(
      /^Confirm within (30|29) seconds\.$/,
    )
    await dialog(page).getByRole('button', { name: 'Restart the service' }).click()
    await expect(action(page, 'restart_service').getByRole('status')).toHaveText(
      'Done as a dry run: the commands were logged, and none was run.',
    )
    expect(await ran(first)).toEqual([])

    // The restart the setting waits for, from Settings' banner: it acts.
    await clickTab(page, 'settings')
    await banner(page).getByRole('button', { name: 'Restart Tetera…' }).click()
    await expect(dialog(page).getByRole('heading')).toHaveText('Restart Tetera?')
    await expect(dialog(page)).not.toContainText('A dry run')
    await dialog(page).getByRole('button', { name: 'Restart', exact: true }).click()
    again = await restarted(page, first)
    await clickTab(page, 'about')
    await moved(page, folder)
  } finally {
    await first.stop()
    await again?.stop()
    await removeServer(first)
  }
})

test('by keyboard alone: the same, each control reached by Tab and each tab by its digit', async ({
  page,
}) => {
  const { server: first, moved: folder } = await acting()
  let again: Server | undefined
  try {
    await page.goto(`${first.url}/#/settings`)
    await online(page)

    // Settings: the scratch folder typed, and applied.
    const scratch = page.locator('[data-field="scratch"]')
    await tabTo(page, scratch.getByRole('textbox', { name: 'Scratch folder' }))
    await page.keyboard.type(folder)
    await press(page, scratch.getByRole('button', { name: 'Apply' }))
    await expect(banner(page)).toContainText(
      `The scratch root moves to ${folder} at the next start`,
    )

    // Logging, then About, by their digits.
    await openTab(page, 'logging')
    await expect(page.locator('[data-seq] .message').filter({ hasText: CHANGED })).toHaveCount(1)
    await openTab(page, 'about')
    expect(await scratchRoot(page)).not.toContain(folder)

    // Power: the dry run ticked by Space, asked by Enter, confirmed in the dialog.
    await openTab(page, 'power')
    await press(page, page.getByRole('checkbox'), 'Space')
    await expect(page.getByRole('checkbox')).toBeChecked()
    await press(page, page.getByRole('button', { name: 'Restart the service…' }))
    await expect(dialog(page).locator('[data-dry-run]')).toBeVisible()
    await press(page, dialog(page).getByRole('button', { name: 'Restart the service' }))
    await expect(action(page, 'restart_service').getByRole('status')).toHaveText(
      'Done as a dry run: the commands were logged, and none was run.',
    )
    expect(await ran(first)).toEqual([])

    // The restart, from Settings' banner.
    await openTab(page, 'settings')
    await press(page, banner(page).getByRole('button', { name: 'Restart Tetera…' }))
    await expect(dialog(page).getByRole('heading')).toHaveText('Restart Tetera?')
    await press(page, dialog(page).getByRole('button', { name: 'Restart', exact: true }))
    again = await restarted(page, first)
    await openTab(page, 'about')
    await moved(page, folder)
  } finally {
    await first.stop()
    await again?.stop()
    await removeServer(first)
  }
})
