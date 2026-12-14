// The Settings tab (P4.11a) over a server by hand: its sections listed, each at its address; the
// settings read, or why they can't be; the System section's folders and log filter, each kept as
// typed, by *Apply* or Enter, alone, or reset to the configuration's, a refusal at its field;
// what is typed following a change made elsewhere; and the restart needed, with its reasons,
// asked of Power and confirmed, a dry run said so, cancelled, or refused in the server's words.
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, disposePinia, type Pinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { createI18n } from 'vue-i18n'
import { createMemoryHistory, createRouter, RouterView } from 'vue-router'
import { CONFIGURED_FILTER, DATA_ROOT, SCRATCH_ROOT, settingsWorld } from '../../../test/settings'
import { subscribing } from '../../../test/sockets'
import Button from '../../ui/Button.vue'
import { useNotices } from '../../ui/notices'
import { EVERY } from './settings'
import SettingsTab from './SettingsTab.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        tabs: { settings: { title: 'Settings' } },
        settings: {
          sections: 'sections',
          section: { system: 'System' },
          reading: 'reading',
          unread: 'unread: {why}',
          apply: 'apply',
          reset: 'reset',
          system: {
            about: 'about',
            data: 'data',
            scratch: 'scratch',
            inUse: 'now {path}.',
            nextStart: 'next start.',
            configured: 'configured',
            filter: 'filter',
            filterHint: 'now {now}, configured {configured}',
          },
          restart: {
            needed: 'restart needed',
            button: 'restart…',
            title: 'restart?',
            description: 'it restarts',
            dryRun: 'a dry run',
            runs: 'it runs',
            confirm: 'restart',
            done: 'restarting',
            dryRunDone: 'dry run done',
          },
        },
        overlays: { cancel: 'cancel' },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

// The timers faked, but not the clock: Vue drops an event no later than its handler was attached.
beforeEach(
  () =>
    void vi.useFakeTimers({
      toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'],
    }),
)
afterEach(() => void vi.useRealTimers())
const pinias: Pinia[] = []
afterEach(() => pinias.splice(0).forEach(disposePinia))
const mounted: VueWrapper[] = []
afterEach(() => mounted.splice(0).forEach((one) => one.unmount()))

/** The tab at `path` over a server by hand, `change`d first. */
async function tab(
  change: (world: ReturnType<typeof settingsWorld>['world']) => void = () => undefined,
  path = '/settings',
) {
  const world = settingsWorld()
  change(world.world)
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/settings/:section?', name: 'settings', component: SettingsTab }],
  })
  await router.push(path)
  const pinia = createPinia()
  pinias.push(pinia)
  const shown = mount(defineComponent({ render: () => h(RouterView) }), {
    global: { plugins: [strings(), pinia, router], provide: world.provide },
    attachTo: document.body,
  })
  mounted.push(shown)
  await flushPromises()
  const notices = useNotices(pinia)
  /** A button of the tab's or of its dialog's, drawn outside it: the last of that label within
   * `within`, or anywhere. */
  const button = (label: string, within = '') => {
    const found = shown
      .findAllComponents(Button)
      .filter((one) => one.props('label') === label)
      .filter((one) => within === '' || (one.element as Element).closest(within) !== null)
      .at(-1)
    if (found === undefined) throw new Error(`no button ${label}`)
    return found
  }
  const field = (name: string) => shown.get(`[data-field="${name}"]`)
  return {
    ...world,
    router,
    shown,
    notices,
    button,
    field,
    /** Clicks a button as a person does. */
    async press(label: string, within = '') {
      await button(label, within).trigger('click')
      await flushPromises()
    },
    /** Types `text` in field `name`. */
    async type(name: string, text: string) {
      await field(name).get('input').setValue(text)
    },
    /** Whether button `label` of field `name` is disabled. */
    disabled: (name: string, label: string) =>
      button(label, `[data-field="${name}"]`).attributes('disabled') !== undefined,
    /** What field `name` holds, its hint and its error. */
    shows: (name: string) => ({
      value: field(name).get('input').element.value,
      hint: field(name).find('.hint').text(),
      error: field(name).find('.error').exists() ? field(name).get('.error').text() : '',
    }),
    reasons: () => shown.findAll('[data-panel="restart"] .reasons li').map((one) => one.text()),
    /** The dialog open, if one is: its text. */
    dialog: () => document.querySelector('[role="alertdialog"]')?.textContent ?? undefined,
  }
}

describe('the sections', () => {
  it('are listed, each at its address, the one shown current, the System first', async () => {
    const at = await tab()
    const links = at.shown.findAll('nav a')
    expect(links.map((one) => one.text())).toEqual(['System'])
    expect(links[0]!.attributes('href')).toBe('/settings/system')
    expect(links[0]!.attributes('aria-current')).toBe('page')
    expect(at.shown.find('[data-section="system"]').exists()).toBe(true)
    // At its own address, or at one it doesn't know: the System's.
    await at.router.push('/settings/system')
    await flushPromises()
    expect(at.shown.get('nav a').attributes('aria-current')).toBe('page')
    await at.router.push('/settings/nowhere')
    await flushPromises()
    expect(at.shown.find('[data-section="system"]').exists()).toBe(true)
  })

  it("say why the settings can't be read, and wait for them till then", async () => {
    const at = await tab((world) => {
      world.unread = 'the disk is gone'
    })
    expect(at.shown.get('[role="alert"]').text()).toContain('unread: ')
    expect(at.shown.get('[role="alert"]').text()).toContain('the disk is gone')
    at.world.unread = undefined
    await vi.advanceTimersByTimeAsync(EVERY)
    expect(at.shown.find('[role="alert"]').exists()).toBe(false)
    expect(at.shows('data').value).toBe('')
    // A later read that fails leaves the settings shown as last read.
    at.world.unread = 'the disk is gone'
    await vi.advanceTimersByTimeAsync(EVERY)
    expect(at.shown.find('[role="alert"]').exists()).toBe(false)
    expect(at.shown.find('[data-section="system"]').exists()).toBe(true)
  })
})

describe('the System section', () => {
  it('shows each folder kept, empty for the configuration’s, and the one in use', async () => {
    const at = await tab((world) => {
      world.view.settings.data.scratch = '/fast/scratch'
    })
    expect(at.shows('data')).toEqual({ value: '', hint: `now ${DATA_ROOT}.`, error: '' })
    expect(at.shows('scratch')).toEqual({
      value: '/fast/scratch',
      hint: `now ${SCRATCH_ROOT}. next start.`,
      error: '',
    })
    expect(at.field('data').get('input').attributes('placeholder')).toBe('configured')
    // Nothing to apply until something is typed; nothing to reset when nothing is kept.
    expect(at.disabled('data', 'apply')).toBe(true)
    expect(at.disabled('data', 'reset')).toBe(true)
    expect(at.disabled('scratch', 'reset')).toBe(false)
  })

  it('keeps a folder alone, by Apply or Enter, and says the change waits', async () => {
    const at = await tab((world) => {
      world.view.settings.data.scratch = '/fast/scratch'
    })
    await at.type('data', '  /big/data ')
    expect(at.disabled('data', 'apply')).toBe(false)
    await at.press('apply', '[data-field="data"]')
    expect(at.sent()).toEqual([['/settings/set_roots', { data: '/big/data' }]])
    await vi.advanceTimersByTimeAsync(EVERY)
    expect(at.shows('data').hint).toBe(`now ${DATA_ROOT}. next start.`)
    expect(at.shows('scratch').value).toBe('/fast/scratch')
    // Enter, in the other: that root alone.
    await at.type('scratch', '/faster')
    await at.field('scratch').trigger('submit')
    await flushPromises()
    expect(at.sent().at(-1)).toEqual(['/settings/set_roots', { scratch: '/faster' }])
    expect(at.world.view.settings.data).toEqual({ root: '/big/data', scratch: '/faster' })
  })

  it('resets a folder to the configuration’s, by Reset or by emptying it', async () => {
    const at = await tab((world) => {
      world.view.settings.data.root = '/big/data'
      world.view.settings.data.scratch = '/fast/scratch'
    })
    await at.press('reset', '[data-field="data"]')
    expect(at.sent()).toEqual([['/settings/set_roots', { data: null }]])
    await vi.advanceTimersByTimeAsync(EVERY)
    expect(at.shows('data').value).toBe('')
    await at.type('scratch', '   ')
    await at.press('apply', '[data-field="scratch"]')
    expect(at.sent().at(-1)).toEqual(['/settings/set_roots', { scratch: null }])
  })

  it('shows a refusal at its field, in the server’s words, and changes nothing', async () => {
    const at = await tab((world) => {
      world.refusing = "invalid_argument: the data root relative isn't absolute"
    })
    await at.type('data', 'relative')
    await at.press('apply', '[data-field="data"]')
    expect(at.shows('data').error).toBe("invalid_argument: the data root relative isn't absolute")
    expect(at.shows('data').value).toBe('relative')
    expect(at.world.view.settings.data.root).toBe(null)
    // The next change clears it.
    await at.type('data', '/big/data')
    await at.press('apply', '[data-field="data"]')
    expect(at.shows('data').error).toBe('')
  })

  it('sets the log filter, and resets it to the configuration’s', async () => {
    const at = await tab()
    expect(at.shows('filter')).toEqual({
      value: '',
      hint: `now ${CONFIGURED_FILTER}, configured ${CONFIGURED_FILTER}`,
      error: '',
    })
    expect(at.field('filter').get('input').attributes('placeholder')).toBe(CONFIGURED_FILTER)
    expect([at.disabled('filter', 'apply'), at.disabled('filter', 'reset')]).toEqual([true, true])
    await at.type('filter', 'debug')
    await at.press('apply', '[data-field="filter"]')
    expect(at.sent()).toEqual([['/settings/set_log_filter', { filter: 'debug' }]])
    await vi.advanceTimersByTimeAsync(EVERY)
    expect(at.shows('filter').hint).toBe(`now debug, configured ${CONFIGURED_FILTER}`)
    expect(at.disabled('filter', 'apply')).toBe(true)
    await at.press('reset', '[data-field="filter"]')
    expect(at.sent().at(-1)).toEqual(['/settings/set_log_filter', { filter: null }])
    await vi.advanceTimersByTimeAsync(EVERY)
    expect(at.shows('filter')).toMatchObject({ value: '', hint: `now info, configured info` })
  })

  it('waits while a change is on its way', async () => {
    let answer = () => undefined as void
    const at = await tab((world) => {
      world.changeAfter = new Promise((done) => (answer = done))
    })
    await at.type('filter', 'debug')
    await at.press('apply', '[data-field="filter"]')
    expect(at.disabled('data', 'apply')).toBe(true)
    await at.type('data', '/big')
    expect(at.disabled('data', 'apply')).toBe(true)
    answer()
    await flushPromises()
    expect(at.disabled('data', 'apply')).toBe(false)
  })

  it('follows a change made elsewhere, told as it is made', async () => {
    const at = await tab()
    const socket = at.fake.last('settings')
    socket.open()
    await flushPromises()
    expect(socket.sent).toContainEqual(subscribing('changed'))
    // Changed elsewhere: told, and read again at once.
    at.world.view.settings.log.filter = 'warn'
    at.world.view.log_filter = 'warn'
    at.tellChanged(at.viewed())
    await vi.advanceTimersByTimeAsync(0)
    await flushPromises()
    expect(at.shows('filter').value).toBe('warn')
  })
})

describe('the restart', () => {
  it('is offered only while a change waits, each with its reason', async () => {
    const at = await tab()
    expect(at.shown.find('[data-panel="restart"]').exists()).toBe(false)
    at.world.extensions = [
      {
        what: 'extension',
        extension: 'ext-hello',
        why: 'ext-hello 1.0.0 is installed: it loads at the next start.',
      },
    ]
    await vi.advanceTimersByTimeAsync(EVERY)
    expect(at.reasons()).toEqual(['ext-hello 1.0.0 is installed: it loads at the next start.'])
    await at.type('data', '/big/data')
    await at.press('apply', '[data-field="data"]')
    await vi.advanceTimersByTimeAsync(EVERY)
    expect(at.reasons()).toEqual([
      `The data root moves to /big/data at the next start: it is ${DATA_ROOT} now.`,
      'ext-hello 1.0.0 is installed: it loads at the next start.',
    ])
  })

  it('is asked of Power, and confirmed once its commands are shown: a dry run said so', async () => {
    const at = await tab((world) => {
      world.view.settings.data.root = '/big/data'
    })
    await at.press('restart…')
    expect(at.sent()).toEqual([['/power/request', { action: 'restart_service', dry_run: false }]])
    const said = at.dialog()!
    expect(said).toContain('restart?')
    expect(said).toContain('a dry run')
    expect(said).toContain('systemctl restart tetera.service')
    await at.press('restart', '')
    expect(at.sent().at(-1)).toEqual(['/power/confirm', { token: 'token-1' }])
    expect(at.notices.open.map((one) => one.text)).toEqual(['dry run done'])
  })

  it('waits while Power is asked: one request for one press', async () => {
    let answer = () => undefined as void
    const at = await tab((world) => {
      world.view.settings.data.root = '/big/data'
      world.requestAfter = new Promise((done) => (answer = done))
    })
    await at.press('restart…')
    expect(at.button('restart…', '[data-panel="restart"]').attributes('disabled')).toBeDefined()
    await at.press('restart…')
    answer()
    await flushPromises()
    expect(at.sent().map(([path]) => path)).toEqual(['/power/request'])
    expect(at.dialog()).toContain('restart?')
  })

  it('tells a restart that runs, and leaves one cancelled unconfirmed', async () => {
    const at = await tab((world) => {
      world.view.settings.data.root = '/big/data'
      world.dryRun = false
    })
    await at.press('restart…')
    expect(at.dialog()).not.toContain('a dry run')
    await at.press('cancel')
    expect(at.dialog()).toBe(undefined)
    expect(at.sent().map(([path]) => path)).toEqual(['/power/request'])
    await at.press('restart…')
    await at.press('restart')
    expect(at.notices.open.map((one) => one.text)).toEqual(['restarting'])
  })

  it('shows a refusal of the request, or of its confirmation, in the server’s words', async () => {
    const at = await tab((world) => {
      world.view.settings.data.root = '/big/data'
      world.refusesRequest = 'busy: a power action is already waiting'
    })
    await at.press('restart…')
    expect(at.dialog()).toBe(undefined)
    expect(at.shown.get('[data-panel="restart"] [role="alert"]').text()).toBe(
      'busy: a power action is already waiting',
    )
    at.world.refusesRequest = undefined
    at.world.refusesConfirm = 'not_found: the request has expired'
    await at.press('restart…')
    expect(at.shown.find('[data-panel="restart"] [role="alert"]').exists()).toBe(false)
    await at.press('restart')
    expect(at.shown.get('[data-panel="restart"] [role="alert"]').text()).toBe(
      'not_found: the request has expired',
    )
    expect(at.notices.open).toEqual([])
  })
})
