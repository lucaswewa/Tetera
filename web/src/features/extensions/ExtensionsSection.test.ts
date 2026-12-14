// The Extensions section (P4.11b″) over extensions by hand: each one listed, by what its manifest
// says and what the starts do; disabled, enabled, removed and kept, each change read again with
// the settings; a refusal by its extension; one change at a time; and a package chosen, its
// bytes told as it goes, installed, refused or cancelled.
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, disposePinia, type Pinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { ARTIFACTS, extensionsWorld, loaded, type Kept } from '../../../test/extensions'
import { fakeUploads } from '../../../test/uploads'
import Button from '../../ui/Button.vue'
import ExtensionsSection from './ExtensionsSection.vue'
import { EVERY } from './extensions'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        extensions: {
          reading: 'reading',
          unread: 'unread: {why}',
          none: 'none installed',
          refused: 'refused: {why}',
          version: 'v{version}',
          waits: 'waits',
          kinds: { rust: 'Rust', python: 'Python' },
          adds: { nodes: 'nodes', workflows: 'workflows', panels: 'panels', permissions: 'asks' },
          now: 'now',
          next: 'next',
          since: 'since',
          did: { load: 'loaded', disabled: 'disabled', removed: 'removed', failed: 'failed' },
          will: { load: 'loads', disabled: 'disables', removed: 'removes', failed: 'fails' },
          another: '{does} {version}',
          why: '{start}: {why}',
          changes: { enable: 'enable', disable: 'disable', remove: 'remove', keep: 'keep' },
          changeOne: {
            enable: 'enable {name}',
            disable: 'disable {name}',
            remove: 'remove {name}',
            keep: 'keep {name}',
          },
          install: {
            title: 'install',
            about: 'about',
            choose: 'choose',
            sending: 'sending {name}',
            sent: '{sent} of {of}',
            cancel: 'cancel',
            done: '{name} {version} installed',
            same: '{name} {version} unchanged',
            refused: 'not installed: {why}',
          },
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
afterEach(() => void vi.useRealTimers())
afterEach(() => void vi.unstubAllGlobals())
const pinias: Pinia[] = []
afterEach(() => pinias.splice(0).forEach(disposePinia))
const mounted: VueWrapper[] = []
afterEach(() => mounted.splice(0).forEach((one) => one.unmount()))

const BETA = { ...ARTIFACTS, name: 'Beta', kind: 'python', nodes: [], workflows: ['beta.runs'] }

/** The section over extensions by hand, `change`d first. */
async function section(change: (world: ReturnType<typeof extensionsWorld>['world']) => void) {
  const world = extensionsWorld()
  change(world.world)
  const pinia = createPinia()
  pinias.push(pinia)
  const shown = mount(ExtensionsSection, {
    global: { plugins: [strings(), pinia], provide: world.provide },
    attachTo: document.body,
  })
  mounted.push(shown)
  await flushPromises()
  const row = (id: string) => shown.get(`[data-extension="${id}"]`)
  const button = (label: string) => {
    const found = shown
      .findAllComponents(Button)
      .find((one) => one.props('label') === label || one.attributes('aria-label') === label)
    if (found === undefined) throw new Error(`no button ${label}`)
    return found
  }
  return {
    ...world,
    shown,
    row,
    button,
    /** Presses button `label`, as a person does. */
    async press(label: string) {
      await button(label).trigger('click')
      await flushPromises()
    },
    /** What row `id` says of `fact`: what it adds, or a start. */
    fact: (id: string, fact: string) => row(id).find(`[${fact}] dd`).text(),
    /** The ids listed, in order. */
    listed: () => shown.findAll('[data-extension]').map((one) => one.attributes('data-extension')),
    /** What the package's group says: done, and refused. */
    said: () =>
      shown
        .get('[data-group="install"]')
        .findAll('.done, .refused')
        .map((one) => one.text()),
  }
}

/** `files` chosen with the section's chooser. */
async function choose(shown: VueWrapper, ...files: File[]) {
  const input = shown.find<HTMLInputElement>('input[data-choose]')
  Object.defineProperty(input.element, 'files', { value: files, configurable: true })
  await input.trigger('change')
  await flushPromises()
}

const artifacts = (): Kept => loaded('org.example.artifacts', ARTIFACTS)

describe('the extensions listed', () => {
  it('are each one by its name: who made it, what it adds, and what this start did', async () => {
    const at = await section((world) => {
      world.extensions = [{ ...loaded('org.example.beta', BETA, '0.3.0') }, artifacts()]
    })
    expect(at.listed()).toEqual(['org.example.artifacts', 'org.example.beta'])
    const row = at.row('org.example.artifacts')
    expect(row.get('h3').text()).toBe('Artifacts')
    expect(row.get('.version').text()).toBe('v0.1.0')
    expect(row.get('.by').text()).toBe('Example · MIT · Rust')
    expect(row.get('.description').text()).toBe('Makes the artifacts its parameters say.')
    expect(at.fact('org.example.artifacts', 'data-adds="nodes"')).toBe('fixture.makes')
    expect(at.fact('org.example.artifacts', 'data-adds="workflows"')).toBe('fixture.keeps')
    expect(row.find('[data-adds="panels"]').exists()).toBe(false)
    expect(at.fact('org.example.artifacts', 'data-start="now"')).toBe('loaded')
    // Nothing waits: no next start, and no mark.
    expect(row.find('[data-start="next"]').exists()).toBe(false)
    expect(row.find('.waits').exists()).toBe(false)
    expect(row.attributes('data-waits')).toBeUndefined()
    expect(at.row('org.example.beta').get('.by').text()).toBe('Example · MIT · Python')
    expect(at.fact('org.example.beta', 'data-adds="workflows"')).toBe('beta.runs')
  })

  it('say a kind they don’t know as it is, and leave out what a manifest doesn’t say', async () => {
    const at = await section((world) => {
      world.extensions = [
        loaded('a', { ...ARTIFACTS, kind: 'wasm', license: '', description: '' }),
        { ...loaded('b', ARTIFACTS), about: null },
      ]
    })
    expect(at.row('a').get('.by').text()).toBe('Example · wasm')
    expect(at.row('a').find('.description').exists()).toBe(false)
    expect(at.row('b').get('h3').text()).toBe('b')
    expect(at.row('b').find('.by').exists()).toBe(false)
  })

  it('say what waits: one installed since this start, a failure and its why, another version', async () => {
    const at = await section((world) => {
      world.extensions = [
        { ...artifacts(), now: undefined },
        {
          ...loaded('b', { ...BETA, name: 'B' }),
          now: { version: '0.1.0', does: 'failed', why: 'its library is missing' },
        },
        {
          ...loaded('c', { ...BETA, name: 'C' }, '0.2.0'),
          now: { version: '0.1.0', does: 'load' },
        },
      ]
    })
    expect(at.fact('org.example.artifacts', 'data-start="now"')).toBe('since')
    expect(at.fact('org.example.artifacts', 'data-start="next"')).toBe('loads')
    expect(at.row('org.example.artifacts').get('.waits').text()).toBe('waits')
    expect(at.row('org.example.artifacts').attributes('data-waits')).toBe('true')
    expect(at.fact('b', 'data-start="now"')).toBe('failed: its library is missing')
    expect(at.fact('b', 'data-start="next"')).toBe('loads')
    // The version installed is the heading's; another is said with its start.
    expect(at.row('c').get('.version').text()).toBe('v0.2.0')
    expect(at.fact('c', 'data-start="now"')).toBe('loaded 0.1.0')
    expect(at.fact('c', 'data-start="next"')).toBe('loads')
  })

  it('say when none is installed, while they are read, and when they can’t be', async () => {
    let at = await section(() => undefined)
    expect(at.shown.get('.none').text()).toBe('none installed')
    // Any of the three unread: each is needed.
    for (const property of ['installed', 'plan', 'pending'] as const) {
      at = await section((world) => (world.unread[property] = `no ${property}`))
      expect(at.shown.get('.unread').text()).toBe(`unread: no ${property}`)
      expect(at.shown.find('[data-extension]').exists()).toBe(false)
    }
    const world = extensionsWorld()
    const shown = mount(ExtensionsSection, {
      global: { plugins: [strings(), createPinia()], provide: world.provide },
    })
    mounted.push(shown)
    expect(shown.get('.waiting').text()).toBe('reading')
  })

  it('are read every 5 s, none of their properties being observed', async () => {
    const at = await section((world) => (world.extensions = [artifacts()]))
    const before = at.reads('/extensions/installed')
    at.world.extensions[0]!.state = { ...at.world.extensions[0]!.state!, enabled: false }
    await vi.advanceTimersByTimeAsync(EVERY)
    await flushPromises()
    expect(at.reads('/extensions/installed')).toBeGreaterThan(before)
    expect(at.fact('org.example.artifacts', 'data-start="next"')).toBe('disables')
  })
})

describe('an extension changed', () => {
  it('is disabled, then enabled again, each read again with the settings', async () => {
    const at = await section((world) => (world.extensions = [artifacts()]))
    const settings = at.reads('/settings/settings')
    await at.press('disable Artifacts')
    expect(at.sent()).toEqual([['/extensions/disable', { id: 'org.example.artifacts' }]])
    expect(at.fact('org.example.artifacts', 'data-start="next"')).toBe('disables')
    expect(at.row('org.example.artifacts').get('.waits').text()).toBe('waits')
    expect(at.reads('/settings/settings')).toBe(settings + 1)
    await at.press('enable Artifacts')
    expect(at.sent().at(-1)).toEqual(['/extensions/enable', { id: 'org.example.artifacts' }])
    expect(at.row('org.example.artifacts').find('[data-start="next"]').exists()).toBe(false)
    expect(at.row('org.example.artifacts').find('.waits').exists()).toBe(false)
  })

  it('is removed, keeping its name, and kept again', async () => {
    const at = await section((world) => (world.extensions = [artifacts()]))
    await at.press('remove Artifacts')
    expect(at.sent()).toEqual([['/extensions/remove', { id: 'org.example.artifacts' }]])
    // The server reads no manifest of one asked to be removed: its name is as it was.
    expect(at.installed()[0]!.about).toBeNull()
    expect(at.row('org.example.artifacts').get('h3').text()).toBe('Artifacts')
    expect(at.fact('org.example.artifacts', 'data-start="next"')).toBe('removes')
    const changes = () =>
      at.shown
        .findAllComponents(Button)
        .filter((one) => (one.element as Element).closest('[data-extension]') !== null)
        .map((one) => [one.props('label'), one.props('kind')])
    expect(changes()).toEqual([['keep', 'outlined']])
    await at.press('keep Artifacts')
    expect(at.sent().at(-1)).toEqual(['/extensions/enable', { id: 'org.example.artifacts' }])
    expect(at.row('org.example.artifacts').find('[data-start="next"]').exists()).toBe(false)
    expect(changes()).toEqual([
      ['disable', 'outlined'],
      ['remove', 'danger'],
    ])
  })

  it('is refused by its extension, in the server’s words, until the next change', async () => {
    const at = await section((world) => {
      world.extensions = [artifacts(), loaded('b', BETA)]
      world.refusing['/extensions/disable'] = 'not_found: no extension is installed'
    })
    await at.press('disable Artifacts')
    expect(at.row('org.example.artifacts').get('[role="alert"]').text()).toBe(
      'refused: not_found: no extension is installed',
    )
    expect(at.row('b').find('[role="alert"]').exists()).toBe(false)
    await at.press('disable Beta')
    expect(at.shown.findAll('[role="alert"]')).toHaveLength(0)
  })

  it('one at a time', async () => {
    let go = () => undefined as void
    const at = await section((world) => {
      world.extensions = [artifacts()]
      world.answerAfter = new Promise((resolve) => (go = resolve))
    })
    await at.press('disable Artifacts')
    const buttons = at.shown.findAllComponents(Button)
    expect(buttons.map((one) => one.props('disabled'))).toEqual([true, true, true])
    go()
    await flushPromises()
    expect(at.shown.findAllComponents(Button).every((one) => !one.props('disabled'))).toBe(true)
  })
})

describe('a package', () => {
  const tetx = (name = 'artifacts-0.2.0.tetx', size = 2_048) =>
    new File([new Uint8Array(size)], name)

  it('is chosen as a .tetx, sent with its bytes told, and said installed by its name', async () => {
    const { last } = fakeUploads()
    const at = await section(() => undefined)
    expect(at.shown.get('input[data-choose]').attributes('accept')).toBe('.tetx')
    await choose(at.shown, tetx())
    const request = last()
    expect(new URL(request.url).pathname).toBe('/extensions/packages')
    expect(at.shown.get('[data-sending] label').text()).toBe('sending artifacts-0.2.0.tetx')
    expect(at.shown.get('progress').attributes('max')).toBe('2048')
    request.progress(1_024, 2_048)
    await flushPromises()
    expect(at.shown.get('progress').attributes('value')).toBe('1024')
    expect(at.shown.get('.bytes').text()).toBe('1.00 KiB of 2.00 KiB')
    // Nothing else may be asked meanwhile.
    expect(at.button('choose').props('disabled')).toBe(true)
    at.world.extensions = [{ ...artifacts(), now: undefined }]
    const settings = at.reads('/settings/settings')
    request.answer(200, {
      id: 'org.example.artifacts',
      version: '0.1.0',
      sha256: 'ab',
      changed: true,
    })
    await flushPromises()
    expect(at.shown.find('[data-sending]').exists()).toBe(false)
    expect(at.said()).toEqual(['Artifacts 0.1.0 installed'])
    expect(at.listed()).toEqual(['org.example.artifacts'])
    expect(at.row('org.example.artifacts').get('.waits').text()).toBe('waits')
    expect(at.reads('/settings/settings')).toBe(settings + 1)
    expect(at.button('choose').props('disabled')).toBe(false)
    // A change asked next says nothing of the package.
    await at.press('disable Artifacts')
    expect(at.said()).toEqual([])
  })

  it('the same again changes nothing, and is said so; one not listed is said by its id', async () => {
    const { last } = fakeUploads()
    const at = await section(() => undefined)
    await choose(at.shown, tetx())
    last().answer(200, { id: 'org.example.gone', version: '0.1.0', sha256: 'ab', changed: false })
    await flushPromises()
    expect(at.said()).toEqual(['org.example.gone 0.1.0 unchanged'])
    // Another chosen: what the last one did is no longer said.
    await choose(at.shown, tetx())
    expect(at.shown.find('[data-sending]').exists()).toBe(true)
    expect(at.said()).toEqual([])
  })

  it('is refused in the server’s words; the next one clears it', async () => {
    const { last } = fakeUploads()
    const at = await section(() => undefined)
    await choose(at.shown, tetx())
    last().answer(422, { kind: 'invalid_argument', error: 'the package has no manifest' })
    await flushPromises()
    expect(at.said()).toEqual(['not installed: the package has no manifest'])
    await choose(at.shown, tetx())
    expect(at.said()).toEqual([])
  })

  it('is cancelled, and nothing is said', async () => {
    const { last } = fakeUploads()
    const at = await section(() => undefined)
    await choose(at.shown, tetx())
    await at.press('cancel')
    expect(last().aborted).toBe(true)
    expect(at.shown.find('[data-sending]').exists()).toBe(false)
    expect(at.said()).toEqual([])
    expect(at.button('choose').props('disabled')).toBe(false)
  })

  it('none chosen sends nothing', async () => {
    const { made } = fakeUploads()
    const at = await section(() => undefined)
    await choose(at.shown)
    expect(made).toHaveLength(0)
    expect(at.shown.find('[data-sending]').exists()).toBe(false)
  })
})
