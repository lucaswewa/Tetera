// The notices' region: what it draws and reads out, and how the keyboard and the pointer use it.
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia, type Pinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { createI18n } from 'vue-i18n'
import NoticeRegion from './NoticeRegion.vue'
import { useNotices } from './notices'

const keys = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: { en: {} },
    missingWarn: false,
    fallbackWarn: false,
  })

let pinia: Pinia
beforeEach(() => {
  pinia = createPinia()
  setActivePinia(pinia)
})

/** The region, in the page, after a button that had the focus. */
function show() {
  const before = document.createElement('button')
  before.textContent = 'before'
  document.body.append(before)
  before.focus()
  const region = mount(NoticeRegion, {
    global: { plugins: [pinia, keys()] },
    attachTo: document.body,
  })
  return { region, before, store: useNotices() }
}

const shown = (region: ReturnType<typeof show>['region']) =>
  region.findAll('.notice').map((notice) => notice.text())
const key = (target: EventTarget, name: string) => {
  const event = new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true })
  target.dispatchEvent(event)
  return event
}

describe('the notices region', () => {
  it("draws each shown notice: its level's stripe and icon, its text, a close button", async () => {
    const { region, store } = show()
    expect(region.get('section').isVisible()).toBe(false)
    for (const level of ['info', 'success', 'warning', 'failure'] as const)
      store.raise(level, level)
    await nextTick()
    const section = region.get('section')
    expect(section.isVisible()).toBe(true)
    expect(section.attributes('aria-label')).toBe('overlays.notices')
    const notices = region.findAll('.notice')
    expect(notices.map((n) => n.attributes('data-level'))).toEqual(['info', 'success', 'warning'])
    expect(notices.map((n) => n.classes())).toEqual([
      ['notice', 'info'],
      ['notice', 'success'],
      ['notice', 'warning'],
    ])
    const first = notices[0]
    expect(first?.attributes('tabindex')).toBe('0')
    expect(first?.get('svg').attributes('aria-hidden')).toBe('true')
    expect(first?.text()).toBe('overlays.levels.info: info')
    // Named by its text, its level first, as a list's item isn't named by what it holds.
    const name = document.getElementById(first?.attributes('aria-labelledby') ?? '')
    expect(name?.textContent?.replace(/\s+/g, ' ').trim()).toBe('overlays.levels.info: info')
    expect(first?.get('button').attributes('aria-label')).toBe('overlays.close')
  })

  it('reads each out as it shows: politely, but a warning and a failure at once', async () => {
    const { region, store } = show()
    const polite = region.get('[data-said="polite"]')
    const urgent = region.get('[data-said="urgent"]')
    expect(polite.attributes('aria-live')).toBe('polite')
    expect(urgent.attributes('aria-live')).toBe('assertive')
    store.raise('success', 'done')
    await nextTick()
    expect([polite.text(), urgent.text()]).toEqual(['done', ''])
    store.raise('failure', 'broke')
    await nextTick()
    expect([polite.text(), urgent.text()]).toEqual(['done', 'broke'])
    store.raise('warning', 'warm')
    await nextTick()
    expect([polite.text(), urgent.text()]).toEqual(['done', 'warm'])
    const done = store.history.find((notice) => notice.text === 'done')?.id ?? 0
    store.raise('info', 'waits')
    await nextTick()
    expect(polite.text(), 'not while it waits').toBe('done')
    store.close(done)
    await nextTick()
    expect(polite.text(), 'but as it shows').toBe('waits')
  })

  it('closes on Escape only the notice with the focus, and passes the focus on, then back', async () => {
    const { region, before, store } = show()
    store.raise('failure', 'a')
    store.raise('failure', 'b')
    await nextTick()
    expect(key(window, 'F8').defaultPrevented).toBe(true)
    const [a, b] = region.findAll('.notice').map((n) => n.element as HTMLElement)
    expect(document.activeElement).toBe(a)

    key(before, 'Escape')
    expect(shown(region).length, 'an Escape elsewhere').toBe(2)
    a?.focus()
    expect(
      key(a as HTMLElement, 'Escape').defaultPrevented,
      'taken, as the stage halts on another',
    ).toBe(true)
    await nextTick()
    await nextTick()
    expect(shown(region)).toEqual(['overlays.levels.failure: b'])
    expect(document.activeElement).toBe(b)
    key(b as HTMLElement, 'Escape')
    await nextTick()
    await nextTick()
    expect(shown(region)).toEqual([])
    expect(document.activeElement, 'back where it was').toBe(before)
  })

  it("takes no F8 when there's nothing to show", () => {
    show()
    expect(key(window, 'F8').defaultPrevented).toBe(false)
    expect(key(window, 'F7').defaultPrevented).toBe(false)
  })

  it('closes a notice by its button, the focus passing on as for Escape', async () => {
    const { region, store } = show()
    store.raise('warning', 'a')
    store.raise('warning', 'b')
    await nextTick()
    const close = region.findAll('.notice button')[0]
    ;(close?.element as HTMLElement).focus()
    await close?.trigger('click')
    await nextTick()
    await nextTick()
    expect(shown(region)).toEqual(['overlays.levels.warning: b'])
    expect(document.activeElement).toBe(region.find('.notice').element)
  })

  it('stops their time under the pointer and while they hold the focus', async () => {
    const { region, before, store } = show()
    store.raise('info', 'news')
    await nextTick()
    const section = region.get('section')
    await section.trigger('pointerenter')
    expect(store.paused).toBe(true)
    await section.trigger('pointerleave')
    expect(store.paused).toBe(false)
    ;(region.get('.notice').element as HTMLElement).focus()
    await nextTick()
    expect(store.paused).toBe(true)
    before.focus()
    await nextTick()
    expect(store.paused).toBe(false)
  })
})
