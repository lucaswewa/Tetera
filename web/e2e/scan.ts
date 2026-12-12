// The Scan tab as its specs use it (P4.07a, P4.07b): its fields found, typed in and chosen from,
// its plan waited for, and a project made for what is scanned.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { expect } from './fixtures.ts'

export const field = (page: Page, name: string) => page.locator(`[data-field="${name}"]`)
export const plan = (page: Page) => page.locator('[data-plan]')

/** The Scan tab, its first plan made. */
export async function scanTab(page: Page) {
  await page.goto('/#/scan')
  await planned(page)
}

/** Waits until the page has the server's answer to what the form says now. */
export async function planned(page: Page, how = 'planned') {
  await expect(plan(page)).toHaveAttribute('data-plan', how, { timeout: 20_000 })
}

/** Types `text` into field `name`, and commits it with Enter. */
export async function type(page: Page, name: string, text: string) {
  const input = field(page, name).locator('input')
  await input.fill(text)
  await input.press('Enter')
}

export const choose = (page: Page, name: string, label: string) =>
  field(page, name).getByRole('button', { name: label, exact: true }).click()

/** The Scan tab over project `name`, made before it and chosen there, its first plan made. */
export async function scanInto(page: Page, url: string, name: string) {
  await act(new Api(url), '/datasets/create_project', { name })
  await scanTab(page)
  await field(page, 'project').getByRole('combobox').click()
  await page.getByRole('option', { name }).click()
}
