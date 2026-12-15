// Covers: src/ui/Dialog.vue, src/ui/AlertDialog.vue, src/ui/NameDialog.vue, src/features/gallery/DeleteDialog.vue, src/features/reports/MakeDialog.vue, src/features/recipes/RunDialog.vue, src/features/settings/RestartBanner.vue
// axe on every dialog, in both themes (P4.12a′): a project made, from the Gallery and from Scan;
// a dataset and a project renamed and deleted; a recipe saved as, deleted, its changes dropped,
// and run; a template saved as, deleted, its changes dropped, and made; Power's confirmation;
// the restart the settings ask for; and the developer's gallery's two. Each is opened, checked by
// itself, as it hides the page behind it from a screen reader, then closed: nothing is changed.

import type { Page } from '@playwright/test'
import { act } from '../../src/api/actions.ts'
import { Api } from '../../src/api/client.ts'
import { axeFaults } from '../axe.ts'
import { test as own } from '../fixtures.ts'
import {
  expect,
  inScheme,
  online,
  RECIPE,
  RECOGNITION,
  SCHEMES,
  TEMPLATE,
  test,
  type World,
} from './world.ts'

/** A dialog: its name, and how it is opened from the world's pages. */
interface Opened {
  name: string
  open: (page: Page, world: World) => Promise<void>
}

const button = (page: Page, name: string, within = 'body') =>
  page.locator(within).getByRole('button', { name, exact: true })
/** The dialog open, of either kind. */
const shown = (page: Page) => page.locator('[role="dialog"], [role="alertdialog"]')

/** The Gallery, with Kidney chosen. */
async function kidney(page: Page) {
  await page.goto('/#/gallery')
  await online(page)
  await page
    .locator('.projects')
    .getByRole('button', { name: /^Kidney / })
    .click()
  await expect(page.locator('a[data-dataset]')).not.toHaveCount(0)
}

/** A step added to the recipe open, so it has changes not saved. */
async function changedRecipe(page: Page) {
  await page.goto(`/#/workspace/${RECIPE}`)
  await expect(page.locator('#recipe-heading')).toHaveText(RECIPE)
  await button(page, 'Add a step').click()
  await page.getByLabel('Search the nodes').fill('crop')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await expect(page.locator('[data-step="crop"]')).toBeVisible()
}

/** The template of its own, open. */
async function template(page: Page) {
  await page.goto(`/#/reports/${TEMPLATE}`)
  await expect(page.locator('#template-heading')).toHaveText(TEMPLATE)
}

const DIALOGS: Opened[] = [
  {
    name: 'a project made, from the Gallery',
    open: async (page) => {
      await page.goto('/#/gallery')
      await online(page)
      await button(page, 'New project…', '.projects').click()
    },
  },
  {
    name: 'a project made, from Scan',
    open: async (page) => {
      await page.goto('/#/scan')
      await online(page)
      await button(page, 'New project…').click()
    },
  },
  {
    name: 'a dataset renamed',
    open: async (page, world) => {
      await page.goto(`/#/gallery/${world.cortex}`)
      await button(page, 'Rename…').click()
    },
  },
  {
    name: 'a dataset deleted',
    open: async (page, world) => {
      await page.goto(`/#/gallery/${world.cortex}`)
      await button(page, 'Delete…').click()
    },
  },
  {
    name: 'a project renamed',
    open: async (page) => {
      await kidney(page)
      await button(page, 'Rename…').click()
    },
  },
  {
    name: 'a project deleted',
    open: async (page) => {
      await kidney(page)
      await button(page, 'Delete…').click()
      await expect(shown(page).getByRole('listitem')).not.toHaveCount(0)
    },
  },
  {
    name: 'a recipe saved as',
    open: async (page) => {
      await page.goto(`/#/workspace/${RECIPE}`)
      await expect(page.locator('#recipe-heading')).toHaveText(RECIPE)
      await button(page, 'Save as…').click()
    },
  },
  {
    name: 'a recipe deleted',
    open: async (page) => {
      await page.goto(`/#/workspace/${RECIPE}`)
      await expect(page.locator('#recipe-heading')).toHaveText(RECIPE)
      await button(page, 'Delete').click()
    },
  },
  {
    name: 'a recipe’s changes dropped',
    open: async (page) => {
      await changedRecipe(page)
      await page.locator('a[data-recipe="denoise"]').click()
    },
  },
  {
    name: 'a recipe run',
    open: async (page) => {
      await page.goto(`/#/workspace/${RECIPE}`)
      await expect(page.locator('#recipe-heading')).toHaveText(RECIPE)
      await button(page, 'Run on…').click()
      await expect(shown(page).locator('[data-dataset]')).not.toHaveCount(0)
    },
  },
  {
    name: 'a template saved as',
    open: async (page) => {
      await template(page)
      await button(page, 'Save as…').click()
    },
  },
  {
    name: 'a template deleted',
    open: async (page) => {
      await template(page)
      await button(page, 'Delete').click()
    },
  },
  {
    name: 'a template’s changes dropped',
    open: async (page) => {
      await template(page)
      await page.getByRole('textbox', { name: 'What it makes' }).fill('Changed.')
      await page.locator(`a[data-template="${RECOGNITION}"]`).first().click()
    },
  },
  {
    name: 'a report made',
    open: async (page) => {
      await page.goto('/#/reports')
      await button(page, `Make ${RECOGNITION} on…`).click()
      await expect(shown(page).locator('[data-dataset]')).not.toHaveCount(0)
    },
  },
  {
    name: 'Power’s confirmation',
    open: async (page) => {
      await page.goto('/#/power')
      await online(page)
      await button(page, 'Restart the service…').click()
      await expect(shown(page).locator('code')).not.toHaveCount(0)
    },
  },
  {
    name: 'a slide renamed, in the developer’s gallery',
    open: async (page) => {
      await page.goto('/#/dev/gallery/overlays')
      await page.locator('[data-control="rename"]').click()
    },
  },
  {
    name: 'a slide deleted, in the developer’s gallery',
    open: async (page) => {
      await page.goto('/#/dev/gallery/overlays')
      await page.locator('[data-control="delete"]').click()
    },
  },
]

/** The dialog open passes axe, by itself; then it is closed, as asked, changing nothing. */
async function checked(page: Page, name: string) {
  await expect(shown(page)).toHaveCount(1)
  await expect(shown(page)).toBeVisible()
  expect(await axeFaults(page, '[role="dialog"], [role="alertdialog"]'), name).toEqual([])
  await page.keyboard.press('Escape')
  await expect(shown(page)).toHaveCount(0)
}

for (const scheme of SCHEMES) {
  for (const dialog of DIALOGS) {
    test(`${dialog.name} passes axe in ${scheme}`, async ({ page, world }) => {
      await inScheme(page, scheme)
      await dialog.open(page, world)
      await checked(page, dialog.name)
    })
  }

  // On a server of its own, as a restart asked for shows on every page.
  own(`the restart the settings ask for passes axe in ${scheme}`, async ({ page, server }) => {
    await act(new Api(server.url), '/settings/set_roots', { scratch: `${server.folder}/elsewhere` })
    await inScheme(page, scheme)
    await page.goto('/#/settings/system')
    await button(page, 'Restart Tetera…', '[data-panel="restart"]').click()
    await expect(shown(page).locator('code')).not.toHaveCount(0)
    await checked(page, 'the restart')
  })
}
