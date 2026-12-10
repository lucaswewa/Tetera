import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import { useNotices } from '../../ui/notices'
import OverlaysPage from './OverlaysPage.vue'

/** Strings as their keys, with their values, which the test reads. */
const keys = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: { en: { overlaysPage: { named: 'is {name}', removed: '{count} gone' } } },
    missingWarn: false,
    fallbackWarn: false,
  })

beforeEach(() => setActivePinia(createPinia()))

const show = () => mount(OverlaysPage, { global: { plugins: [keys()] }, attachTo: document.body })
const inDialog = (selector: string) =>
  document.querySelector<HTMLElement>(
    `[role="dialog"] ${selector}, [role="alertdialog"] ${selector}`,
  )

describe("the gallery's page of what floats", () => {
  it('raises a notice of each level, each with its words', async () => {
    const page = show()
    for (const level of ['info', 'success', 'warning', 'failure']) {
      await page.get(`[data-control="raise-${level}"]`).trigger('click')
    }
    expect(
      useNotices()
        .history.map((n) => [n.level, n.text])
        .reverse(),
    ).toEqual([
      ['info', 'overlaysPage.said.info'],
      ['success', 'overlaysPage.said.success'],
      ['warning', 'overlaysPage.said.warning'],
      ['failure', 'overlaysPage.said.failure'],
    ])
  })

  it('renames the slide in a dialog, and deletes it after asking', async () => {
    const page = show()
    await page.get('[data-control="rename"]').trigger('click')
    await flushPromises()
    const name = inDialog('input')
    expect(name?.closest('[data-control="name"], input')).not.toBeNull()
    expect((name as HTMLInputElement).value).toBe('slide-4')
    ;(name as HTMLInputElement).value = 'slide-5'
    name?.dispatchEvent(new Event('input'))
    inDialog('.ui-dialog-buttons .primary')?.click()
    await flushPromises()
    expect(page.get('[data-control="named"]').text()).toBe('is slide-5')

    await page.get('[data-control="delete"]').trigger('click')
    await flushPromises()
    expect(document.querySelector('[role="alertdialog"]')?.textContent).toContain(
      'overlaysPage.removeTitle',
    )
    inDialog('.ui-dialog-buttons .danger')?.click()
    await flushPromises()
    expect(page.get('[data-control="deleted"]').text()).toBe('1 gone')
  })
})
