// The Power tab (P4.11d) over a server by hand: each action with what it does and its commands;
// asked, then confirmed in a dialog that shows the commands, a dry run, and the seconds left,
// after which it can't be; the outcome under the action; a restart that runs expected, and
// nothing else; a dry run asked by the page, or made by the server; a refusal for a hardware
// job, named, with *Force*, at the request or at its confirmation; another refusal without; one
// request for one press; the actions unread; and the countdown let go.
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, disposePinia, type Pinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { powerWorld } from '../../../test/power'
import Button from '../../ui/Button.vue'
import Checkbox from '../../ui/Checkbox.vue'
import PowerTab from './PowerTab.vue'

const action = (name: string) => ({
  name,
  ask: `${name}…`,
  confirmTitle: `${name}?`,
  confirm: `yes, ${name}`,
})

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        tabs: { power: { title: 'Power' } },
        power: {
          about: 'about',
          dryRun: 'as a dry run',
          serverDry: 'all dry',
          reading: 'reading',
          unread: 'unread: {why}',
          runs: 'runs',
          force: 'force',
          actions: {
            restart_service: action('service'),
            restart_wsl: action('wsl'),
            reboot: action('reboot'),
            shutdown: action('shutdown'),
          },
          dialog: {
            about: 'nothing yet',
            dryRun: 'a dry run',
            forced: 'forced',
            runs: 'it runs',
            left: '{n} second left | {n} seconds left',
            expired: 'expired',
          },
          done: { dryRun: 'done dry', restarting: 'restarting', gone: 'gone', ran: 'ran' },
        },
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
afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})
const pinias: Pinia[] = []
afterEach(() => pinias.splice(0).forEach(disposePinia))
const mounted: VueWrapper[] = []
afterEach(() => mounted.splice(0).forEach((one) => one.unmount()))

/** The tab over a server by hand, `change`d first. */
async function tab(change: (world: ReturnType<typeof powerWorld>['world']) => void = () => {}) {
  const world = powerWorld()
  change(world.world)
  const pinia = createPinia()
  pinias.push(pinia)
  const shown = mount(PowerTab, {
    global: { plugins: [strings(), pinia], provide: world.provide },
    attachTo: document.body,
  })
  mounted.push(shown)
  await flushPromises()
  /** The button of that label: the last, within `within` if given. */
  const button = (label: string, within = '') => {
    const found = shown
      .findAllComponents(Button)
      .filter((one) => one.props('label') === label)
      .filter((one) => within === '' || (one.element as Element).closest(within) !== null)
      .at(-1)
    if (found === undefined) throw new Error(`no button ${label}`)
    return found
  }
  const dialog = () => document.querySelector<HTMLElement>('[role="alertdialog"]') ?? undefined
  return {
    ...world,
    shown,
    button,
    dialog,
    /** Clicks a button as a person does. */
    async press(label: string, within = '') {
      await button(label, within).trigger('click')
      await flushPromises()
    },
    /** The dialog's confirming button. */
    confirming: () => [...(dialog()?.querySelectorAll('button') ?? [])].at(-1)!,
    /** Cancels the dialog. */
    async cancel() {
      ;[...(dialog()?.querySelectorAll('button') ?? [])].at(0)!.click()
      await flushPromises()
    },
    /** What action `name` shows. */
    of: (name: string) => shown.get(`[data-action="${name}"]`),
  }
}

describe('the actions', () => {
  it('are each listed with what it does and its commands, a dry run to choose', async () => {
    const at = await tab()
    expect(at.shown.findAll('[data-action]').map((one) => one.attributes('data-action'))).toEqual([
      'restart_service',
      'restart_wsl',
      'reboot',
      'shutdown',
    ])
    const service = at.of('restart_service')
    expect(service.get('h2').text()).toBe('service')
    expect(service.text()).toContain("Restarts Tetera's service")
    expect(service.findAll('code').map((one) => one.text())).toEqual([
      'systemctl restart --no-block tetera.service',
    ])
    expect(at.button('service…').props('kind')).toBe('primary')
    expect(at.button('reboot…').props('kind')).toBe('danger')
    expect(at.button('shutdown…').props('kind')).toBe('danger')
    expect(at.shown.findComponent(Checkbox).exists()).toBe(true)
    expect(at.shown.find('[data-dry-server]').exists()).toBe(false)
  })

  it('say when the server makes every action a dry run, and offer no choice', async () => {
    const at = await tab((world) => (world.dryRun = true))
    expect(at.shown.get('[data-dry-server]').text()).toBe('all dry')
    expect(at.shown.findComponent(Checkbox).exists()).toBe(false)
  })

  it("say why they can't be read, and that they are being read", async () => {
    const at = await tab((world) => (world.unread = 'it broke'))
    expect(at.shown.get('[role="status"]').text()).toBe('unread: it broke')
    expect(at.shown.findAll('[data-action]')).toHaveLength(0)
    const reading = mount(PowerTab, {
      global: { plugins: [strings(), createPinia()], provide: powerWorld().provide },
    })
    mounted.push(reading)
    expect(reading.get('[role="status"]').text()).toBe('reading')
  })
})

describe('an action', () => {
  it('is asked, confirmed in the dialog, and its outcome shown; a dry run made by the server expects nothing', async () => {
    const at = await tab((world) => (world.dryRun = true))
    await at.press('service…')
    expect(at.sent).toEqual([
      ['/power/request', { action: 'restart_service', dry_run: false, force: false }],
    ])
    const dialog = at.dialog()!
    expect(dialog.textContent).toContain('service?')
    expect(dialog.querySelector('[data-dry-run]')?.textContent?.trim()).toBe('a dry run')
    expect(dialog.querySelector('[data-forced]')).toBeNull()
    expect([...dialog.querySelectorAll('code')].map((one) => one.textContent)).toEqual([
      'systemctl restart --no-block tetera.service',
    ])
    expect(dialog.querySelector('[data-left]')?.textContent?.trim()).toBe('30 seconds left')
    expect(at.confirming().textContent?.trim()).toBe('yes, service')
    at.confirming().click()
    await flushPromises()
    expect(at.sent.at(-1)).toEqual(['/power/confirm', { token: 'token-1' }])
    expect(at.dialog()).toBeUndefined()
    expect(at.of('restart_service').get('[data-outcome]').text()).toBe('done dry')
    expect(at.restarts.expected).toBe(0)
  })

  it('that restarts the server, run, is expected, and shows its output; one that reboots is not', async () => {
    const at = await tab((world) => (world.output = ['  Job queued.  ', '']))
    await at.press('service…')
    expect(at.dialog()?.querySelector('[data-dry-run]')).toBeNull()
    at.confirming().click()
    await flushPromises()
    const outcome = at.of('restart_service').get('[data-outcome]')
    expect(outcome.get('p').text()).toBe('restarting')
    expect(outcome.findAll('pre').map((one) => one.text())).toEqual(['Job queued.'])
    expect(at.restarts.expected).toBe(1)
    await at.press('wsl…')
    at.confirming().click()
    await flushPromises()
    expect(at.restarts.expected).toBe(2)
    await at.press('reboot…')
    at.confirming().click()
    await flushPromises()
    expect(at.of('reboot').get('[data-outcome] p').text()).toBe('ran')
    expect(at.restarts.expected).toBe(2)
  })

  it('that restarts the server is under way when the server goes before it answers', async () => {
    const at = await tab((world) => (world.confirmGone = true))
    await at.press('service…')
    at.confirming().click()
    await flushPromises()
    expect(at.of('restart_service').get('[data-outcome]').text()).toBe('gone')
    expect(at.of('restart_service').find('[data-refused]').exists()).toBe(false)
    expect(at.restarts).toEqual({ expected: 1, forgotten: 0 })
  })

  it('is asked as a dry run when the page asks for one', async () => {
    const at = await tab()
    at.shown.getComponent(Checkbox).vm.$emit('update:modelValue', true)
    await flushPromises()
    await at.press('shutdown…')
    expect(at.sent).toEqual([
      ['/power/request', { action: 'shutdown', dry_run: true, force: false }],
    ])
    expect(at.dialog()?.querySelector('[data-dry-run]')).not.toBeNull()
    at.confirming().click()
    await flushPromises()
    expect(at.of('shutdown').get('[data-outcome]').text()).toBe('done dry')
  })

  it("can't be confirmed once its time is up, and lets its countdown go", async () => {
    let clock = 1_000
    const now = vi.spyOn(performance, 'now').mockImplementation(() => clock)
    const at = await tab()
    await at.press('reboot…')
    const left = () => at.dialog()?.querySelector('[data-left]')?.textContent?.trim()
    expect(left()).toBe('30 seconds left')
    clock += 1_000
    await vi.advanceTimersByTimeAsync(1_000)
    expect(left()).toBe('29 seconds left')
    clock += 28_000
    await vi.advanceTimersByTimeAsync(28_000)
    expect(left()).toBe('1 second left')
    expect(at.confirming().disabled).toBe(false)
    clock += 1_000
    await vi.advanceTimersByTimeAsync(1_000)
    expect(left()).toBe('expired')
    expect(at.confirming().disabled).toBe(true)
    /** Whether the countdown still reads the clock. */
    const counting = async () => {
      const before = now.mock.calls.length
      await vi.advanceTimersByTimeAsync(3_000)
      return now.mock.calls.length > before
    }
    await at.cancel()
    expect(at.dialog()).toBeUndefined()
    expect(await counting()).toBe(false)
    expect(at.sent.map(([path]) => path)).toEqual(['/power/request'])
    // Asked again, its time starts again; closed with the tab, the countdown goes.
    await at.press('reboot…')
    expect(left()).toBe(`${String(30)} seconds left`)
    expect(await counting()).toBe(true)
    at.shown.unmount()
    mounted.length = 0
    expect(await counting()).toBe(false)
  })

  it('is confirmed within the time the server gives', async () => {
    let clock = 1_000
    vi.spyOn(performance, 'now').mockImplementation(() => clock)
    const at = await tab((world) => (world.within = 12))
    await at.press('wsl…')
    const left = () => at.dialog()?.querySelector('[data-left]')?.textContent?.trim()
    expect(left()).toBe('12 seconds left')
    clock += 12_000
    await vi.advanceTimersByTimeAsync(12_000)
    expect(left()).toBe('expired')
  })

  it('is asked once for one press, every action waiting meanwhile', async () => {
    let answer = () => undefined as void
    const at = await tab((world) => (world.requestAfter = new Promise((done) => (answer = done))))
    await at.press('service…')
    expect(at.button('service…').attributes('disabled')).toBeDefined()
    expect(at.button('shutdown…').attributes('disabled')).toBeDefined()
    await at.press('service…')
    answer()
    await flushPromises()
    expect(at.sent.map(([path]) => path)).toEqual(['/power/request'])
    expect(at.dialog()?.textContent).toContain('service?')
    expect(at.button('shutdown…').attributes('disabled')).toBeUndefined()
  })
})

describe('a refusal', () => {
  const SCAN = 'scan (running, job 7)'

  it('for a hardware job names it, and *Force* asks past it, the dialog saying so', async () => {
    const at = await tab((world) => (world.jobs = [SCAN]))
    await at.press('reboot…')
    expect(at.dialog()).toBeUndefined()
    const refused = at.of('reboot').get('[data-refused]')
    expect(refused.attributes('role')).toBe('alert')
    expect(refused.get('p').text()).toBe(
      `busy: reboot is refused while a hardware job is queued or running: ${SCAN}. Wait for it to end, cancel it, or force the action`,
    )
    await at.press('force', '[data-action="reboot"]')
    expect(at.sent.at(-1)).toEqual([
      '/power/request',
      { action: 'reboot', dry_run: false, force: true },
    ])
    expect(at.of('reboot').find('[data-refused]').exists()).toBe(false)
    expect(at.dialog()?.querySelector('[data-forced]')?.textContent?.trim()).toBe('forced')
    at.confirming().click()
    await flushPromises()
    expect(at.of('reboot').get('[data-outcome] p').text()).toBe('ran')
  })

  it('of the confirmation, for a job started since, names it, with *Force*', async () => {
    const at = await tab()
    await at.press('service…')
    at.world.jobs.push(SCAN)
    at.confirming().click()
    await flushPromises()
    expect(at.of('restart_service').get('[data-refused] p').text()).toContain(SCAN)
    expect(at.button('force', '[data-action="restart_service"]').exists()).toBe(true)
    // The restart was expected as it was confirmed, and is forgotten with its refusal.
    expect(at.restarts).toEqual({ expected: 0, forgotten: 1 })
  })

  it("of another kind is said in the server's words, without *Force*", async () => {
    const at = await tab((world) => (world.refusesConfirm = 'not_found: no request waits'))
    await at.press('wsl…')
    at.confirming().click()
    await flushPromises()
    const refused = at.of('restart_wsl').get('[data-refused]')
    expect(refused.get('p').text()).toBe('not_found: no request waits')
    expect(refused.findComponent(Button).exists()).toBe(false)
    // Asked again: the refusal gone.
    await at.press('wsl…')
    expect(at.of('restart_wsl').find('[data-refused]').exists()).toBe(false)
  })
})
