// The Settings tab (P4.11a) over a server by hand: its sections listed, each at its address; the
// settings read, or why they can't be; the System section's folders and log filter, each kept as
// typed, by *Apply* or Enter, alone, or reset to the configuration's, a refusal at its field;
// what is typed following a change made elsewhere; and the restart needed, with its reasons,
// asked of Power and confirmed, a dry run said so, cancelled, or refused in the server's words.
// And (P4.11a′) the Display section around the chooser the app gives it; the Camera section's
// white balance and the live view's defaults, and the Stage section's speed: each written as
// committed, refused at the field written, reset (the balance for the light), a reset refused by
// its group, and a change made elsewhere shown.
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, disposePinia, type Pinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { createI18n } from 'vue-i18n'
import { createMemoryHistory, createRouter, RouterView } from 'vue-router'
import {
  CONFIGURED_FILTER,
  DATA_ROOT,
  freshDefaults,
  LIGHT_BALANCE,
  OWN_SPEED,
  SCRATCH_ROOT,
  settingsWorld,
  STARTED_BALANCE,
} from '../../../test/settings'
import { subscribing } from '../../../test/sockets'
import Button from '../../ui/Button.vue'
import NumberField from '../../ui/NumberField.vue'
import { useNotices } from '../../ui/notices'
import { EVERY } from './settings'
import SettingsTab from './SettingsTab.vue'

/** The tab as the app shows it, with a chooser of its own in the Display section's slot, a
 * wizard in the Calibration section's, the extensions in the Extensions section's, and a
 * simulator in the Simulator section's. */
const WITH_CHOOSER = Object.assign(
  () =>
    h(SettingsTab, null, {
      display: () => h('p', { class: 'chooser' }, 'the chooser'),
      calibration: () => h('p', { class: 'wizard' }, 'the wizard'),
      extensions: () => h('p', { class: 'extensions' }, 'the extensions'),
      simulator: () => h('p', { class: 'simulator' }, 'the simulator'),
    }),
  { displayName: 'WithChooser' },
)

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        tabs: { settings: { title: 'Settings' } },
        settings: {
          sections: 'sections',
          section: {
            system: 'System',
            display: 'Display',
            camera: 'Camera',
            stage: 'Stage',
            calibration: 'Calibration',
            extensions: 'Extensions',
            simulator: 'Simulator',
          },
          display: { about: 'display about' },
          calibration: { about: 'calibration about' },
          extensions: { about: 'extensions about' },
          simulator: { about: 'simulator about' },
          camera: {
            about: 'camera about',
            reading: 'camera reading',
            unread: 'camera unread: {why}',
            refused: 'refused: {why}',
            balance: 'balance',
            channels: { red: 'red', green: 'green', blue: 'blue' },
            balanceReset: 'for the light',
            defaults: 'defaults',
            quality: 'quality',
            range: '{min} to {max}',
            rate: 'rate',
            rateHint: 'rate {min} to {max}',
            defaultsReset: "the server's own",
          },
          stage: {
            about: 'stage about',
            reading: 'stage reading',
            unread: 'stage unread: {why}',
            speed: 'speed',
            speedHint: 'speed {min} to {max}',
          },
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
        controls: { refused: { below: 'below {min}', above: 'above {max}' } },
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
    routes: [{ path: '/settings/:section?', name: 'settings', component: WITH_CHOOSER }],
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
    /** What number field `name` holds. */
    number: (name: string) => field(name).getComponent(NumberField).props('modelValue') as number,
    /** Types `text` in number field `name`, and commits it with Enter. */
    async commit(name: string, text: string) {
      const input = field(name).get('input')
      await input.setValue(text)
      await input.trigger('keydown', { key: 'Enter' })
      await flushPromises()
    },
    /** The text of what group `group` says, alerts included. */
    group: (group: string) => shown.get(`[data-group="${group}"]`),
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
    expect(links.map((one) => one.text())).toEqual([
      'System',
      'Display',
      'Camera',
      'Stage',
      'Calibration',
      'Extensions',
      'Simulator',
    ])
    expect(links.map((one) => one.attributes('href'))).toEqual([
      '/settings/system',
      '/settings/display',
      '/settings/camera',
      '/settings/stage',
      '/settings/calibration',
      '/settings/extensions',
      '/settings/simulator',
    ])
    expect(links.map((one) => one.attributes('aria-current'))).toEqual([
      'page',
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
      undefined,
    ])
    expect(at.shown.find('[data-section="system"]').exists()).toBe(true)
    // Each at its address, alone, the current one marked.
    const others = ['display', 'camera', 'stage', 'calibration', 'extensions', 'simulator']
    for (const [index, section] of others.entries()) {
      await at.router.push(`/settings/${section}`)
      await flushPromises()
      expect(
        at.shown.findAll('[data-section]').map((one) => one.attributes('data-section')),
      ).toEqual([section])
      expect(at.shown.findAll('nav a')[index + 1]!.attributes('aria-current')).toBe('page')
    }
    // At its own address, or at one it doesn't know: the System's.
    await at.router.push('/settings/system')
    await flushPromises()
    expect(at.shown.get('nav a').attributes('aria-current')).toBe('page')
    await at.router.push('/settings/nowhere')
    await flushPromises()
    expect(at.shown.find('[data-section="system"]').exists()).toBe(true)
  })

  it("leave out the simulator's when the instrument isn't simulated", async () => {
    const at = await tab((world) => {
      world.simulated = false
    }, '/settings/simulator')
    expect(at.shown.findAll('nav a').map((one) => one.text())).not.toContain('Simulator')
    expect(at.shown.find('[data-section="simulator"]').exists()).toBe(false)
    expect(at.shown.find('[data-section="system"]').exists()).toBe(true)
    expect(at.shown.get('nav a').attributes('aria-current')).toBe('page')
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
    expect(at.sent()).toEqual([
      ['/power/request', { action: 'restart_service', dry_run: false, force: false }],
    ])
    const said = at.dialog()!
    expect(said).toContain('restart?')
    expect(said).toContain('a dry run')
    expect(said).toContain('systemctl restart tetera.service')
    await at.press('restart', '')
    expect(at.sent().at(-1)).toEqual(['/power/confirm', { token: 'token-1' }])
    expect(at.notices.open.map((one) => one.text)).toEqual(['dry run done'])
    expect(at.restarts.expected, 'a dry run restarts nothing').toBe(0)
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
    expect(at.restarts.expected, 'the shell told to expect it').toBe(1)
  })

  it('tells a restart whose server goes before it answers as under way, and expects it', async () => {
    const at = await tab((world) => {
      world.view.settings.data.root = '/big/data'
      world.dryRun = false
      world.confirmGone = true
    })
    await at.press('restart…')
    await at.press('restart')
    expect(at.notices.open.map((one) => one.text)).toEqual(['restarting'])
    expect(at.restarts).toEqual({ expected: 1, forgotten: 0 })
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

describe('the Display section', () => {
  it('holds the chooser the app gives it, under its heading, and the restart still above', async () => {
    const at = await tab((world) => {
      world.view.settings.data.root = '/big/data'
    }, '/settings/display')
    const section = at.shown.get('[data-section="display"]')
    expect(section.get('h2').text()).toBe('Display')
    expect(section.get('.about').text()).toBe('display about')
    expect(section.get('.chooser').text()).toBe('the chooser')
    expect(section.find('.wizard').exists()).toBe(false)
    expect(at.reasons()).toHaveLength(1)
  })
})

describe('the Calibration section', () => {
  it('holds the wizard the app gives it, under its heading, and the restart still above', async () => {
    const at = await tab((world) => {
      world.view.settings.data.root = '/big/data'
    }, '/settings/calibration')
    const section = at.shown.get('[data-section="calibration"]')
    expect(section.get('h2').text()).toBe('Calibration')
    expect(section.get('h2').attributes('id')).toBe(section.attributes('aria-labelledby'))
    expect(section.get('.about').text()).toBe('calibration about')
    expect(section.get('.wizard').text()).toBe('the wizard')
    expect(section.find('.chooser').exists()).toBe(false)
    expect(at.reasons()).toHaveLength(1)
  })
})

describe('the Extensions section', () => {
  it('holds the extensions the app gives it, under its heading, and the restart still above', async () => {
    const at = await tab((world) => {
      world.view.settings.data.root = '/big/data'
    }, '/settings/extensions')
    const section = at.shown.get('[data-section="extensions"]')
    expect(section.get('h2').text()).toBe('Extensions')
    expect(section.get('.about').text()).toBe('extensions about')
    expect(section.get('.extensions').text()).toBe('the extensions')
    expect(section.find('.wizard').exists()).toBe(false)
    expect(at.reasons()).toHaveLength(1)
  })
})

describe('the Camera section', () => {
  it('shows the balance to three places and the live view’s defaults, as the server has them', async () => {
    const at = await tab(() => undefined, '/settings/camera')
    expect(['red', 'green', 'blue'].map((one) => at.number(`white_balance.${one}`))).toEqual([
      1.036, 1, 2.253,
    ])
    expect([at.number('quality'), at.number('max_rate')]).toEqual([80, 60])
    expect(at.field('quality').get('.hint').text()).toBe('1 to 100')
    expect(at.field('max_rate').get('.hint').text()).toBe('rate 1 to 120')
    // The settings Thing's view isn't needed here: the section shows while it is unread.
    expect(at.shown.find('.waiting').exists()).toBe(false)
  })

  it('writes a part as it is committed, the rest as kept, and a change elsewhere shows', async () => {
    const at = await tab(() => undefined, '/settings/camera')
    await at.commit('white_balance.blue', '1.5')
    await at.commit('quality', '55')
    await at.commit('max_rate', '24')
    expect(at.written()).toEqual([
      ['/camera/white_balance', { ...STARTED_BALANCE, blue: 1.5 }],
      ['/preview/defaults', { ...freshDefaults(), quality: 55 }],
      ['/preview/defaults', { ...freshDefaults(), quality: 55, max_rate: 24 }],
    ])
    expect([at.number('white_balance.blue'), at.number('quality'), at.number('max_rate')]).toEqual([
      1.5, 55, 24,
    ])
    // Out of range, said at the field, and not sent.
    await at.commit('quality', '0')
    expect(at.field('quality').text()).toContain('below 1')
    await at.commit('white_balance.red', '0')
    expect(at.field('white_balance.red').text()).toContain('below 0.01')
    expect(at.written()).toHaveLength(3)
    // Changed elsewhere: told on the camera's socket.
    at.world.balance = { red: 2, green: 1, blue: 1 }
    at.tellProperty('/camera/white_balance')
    await flushPromises()
    expect(at.number('white_balance.red')).toBe(2)
  })

  it('shows a refused write at the field written, and only there', async () => {
    const at = await tab((world) => {
      world.refusingWrite['/camera/white_balance'] = 'blue: must be above 0'
      world.refusingWrite['/preview/defaults'] = 'max_rate: must be above 0'
    }, '/settings/camera')
    await at.commit('white_balance.blue', '0.5')
    expect(at.field('white_balance.blue').get('.error').text()).toBe('blue: must be above 0')
    expect(at.field('white_balance.red').find('.error').exists()).toBe(false)
    await at.commit('max_rate', '5')
    expect(at.field('max_rate').get('.error').text()).toBe('max_rate: must be above 0')
    expect(at.field('quality').find('.error').exists()).toBe(false)
    expect(at.world.balance).toEqual(STARTED_BALANCE)
    expect(at.world.defaults).toEqual(freshDefaults())
  })

  it('resets the balance for the light, and the defaults to the server’s own, each alone', async () => {
    const at = await tab((world) => {
      world.balance = { red: 2, green: 1, blue: 1 }
      world.defaults = { ...freshDefaults(), quality: 30, max_rate: 5 }
    }, '/settings/camera')
    expect(at.group('balance').text()).toContain('for the light')
    await at.press('reset', '[data-group="balance"]')
    expect(at.sent()).toEqual([['/camera/balance_for_light', null]])
    expect(['red', 'green', 'blue'].map((one) => at.number(`white_balance.${one}`))).toEqual([
      LIGHT_BALANCE.red,
      LIGHT_BALANCE.green,
      LIGHT_BALANCE.blue,
    ])
    expect([at.number('quality'), at.number('max_rate')]).toEqual([30, 5])
    await at.press('reset', '[data-group="defaults"]')
    expect(at.asked).toContain('POST /preview/defaults/reset')
    expect([at.number('quality'), at.number('max_rate')]).toEqual([80, 60])
    expect(at.number('white_balance.red')).toBe(LIGHT_BALANCE.red)
  })

  it('says why a reset was refused, by its group, and holds both resets while one is asked', async () => {
    let go = () => undefined as void
    const at = await tab((world) => {
      world.refusingReset['/camera/balance_for_light'] = 'the camera hasn’t started'
      world.refusingReset['/preview/defaults/reset'] = 'the settings file is read-only'
    }, '/settings/camera')
    await at.press('reset', '[data-group="balance"]')
    expect(at.group('balance').get('[role="alert"]').text()).toBe(
      'refused: the camera hasn’t started',
    )
    expect(at.group('defaults').find('[role="alert"]').exists()).toBe(false)
    await at.press('reset', '[data-group="defaults"]')
    expect(at.group('defaults').get('[role="alert"]').text()).toContain('read-only')
    expect(at.world.balance).toEqual(STARTED_BALANCE)
    // A reset on its way holds both, and a new one clears the last refusal.
    at.world.resetAfter = new Promise<void>((resolve) => (go = resolve))
    await at.button('reset', '[data-group="balance"]').trigger('click')
    await flushPromises()
    const held = at.shown
      .findAllComponents(Button)
      .filter((one) => one.props('label') === 'reset')
      .map((one) => one.attributes('disabled') !== undefined)
    expect(held).toEqual([true, true])
    expect(at.group('balance').find('[role="alert"]').exists()).toBe(false)
    go()
    await flushPromises()
    expect(at.number('white_balance.red')).toBe(LIGHT_BALANCE.red)
  })

  it('says why a group can’t be read, and waits for it till then', async () => {
    const at = await tab((world) => {
      world.unreadProperty['/preview/defaults'] = 'no preview'
    }, '/settings/camera')
    expect(at.group('defaults').get('[role="alert"]').text()).toBe('camera unread: no preview')
    expect(at.group('defaults').find('[data-field]').exists()).toBe(false)
    expect(at.number('white_balance.green')).toBe(1)
    const other = await tab((world) => {
      world.unreadProperty['/camera/white_balance'] = 'no camera'
    }, '/settings/camera')
    expect(other.group('balance').get('[role="alert"]').text()).toBe('camera unread: no camera')
    expect(other.group('balance').find('[data-field]').exists()).toBe(false)
    expect(other.number('quality')).toBe(80)
  })
})

describe('the Stage section', () => {
  it('shows the speed, writes it as committed, says why it was refused, and resets it', async () => {
    const at = await tab((world) => {
      world.speed = 7_500
    }, '/settings/stage')
    expect(at.number('speed')).toBe(7_500)
    expect(at.field('speed').get('.hint').text()).toBe('speed 1 to 100000')
    await at.commit('speed', '200000')
    expect(at.field('speed').text()).toContain('above 100000')
    expect(at.written()).toEqual([])
    await at.commit('speed', '12000')
    expect(at.written()).toEqual([['/stage/speed', 12_000]])
    expect(at.world.speed).toBe(12_000)
    at.world.refusingWrite['/stage/speed'] = 'a scan holds the stage'
    await at.commit('speed', '15000')
    expect(at.field('speed').get('.error').text()).toBe('a scan holds the stage')
    expect(at.world.speed).toBe(12_000)
    await at.press('reset', '[data-section="stage"]')
    expect(at.asked).toContain('POST /stage/speed/reset')
    expect(at.number('speed')).toBe(OWN_SPEED)
    expect(at.field('speed').find('.error').exists()).toBe(false)
  })

  it('says why the reset was refused, or the speed can’t be read', async () => {
    const at = await tab((world) => {
      world.speed = 9_000
      world.refusingReset['/stage/speed/reset'] = 'a scan holds the stage'
    }, '/settings/stage')
    await at.press('reset', '[data-section="stage"]')
    expect(at.field('speed').get('.error').text()).toBe('a scan holds the stage')
    expect(at.number('speed')).toBe(9_000)
    // While a reset is asked, another waits.
    let go = () => undefined as void
    at.world.resetAfter = new Promise<void>((resolve) => (go = resolve))
    await at.button('reset', '[data-section="stage"]').trigger('click')
    await flushPromises()
    expect(at.button('reset', '[data-section="stage"]').attributes('disabled')).toBeDefined()
    expect(at.field('speed').find('.error').exists()).toBe(false)
    go()
    await flushPromises()
    expect(at.button('reset', '[data-section="stage"]').attributes('disabled')).toBeUndefined()
    expect(at.number('speed')).toBe(OWN_SPEED)
    const unread = await tab((world) => {
      world.unreadProperty['/stage/speed'] = 'no stage'
    }, '/settings/stage')
    expect(unread.shown.get('[data-section="stage"] [role="alert"]').text()).toBe(
      'stage unread: no stage',
    )
  })
})
