// The Status Indicator (P4.04b): the server's roll-up, each level an icon and a word, Unknown
// without a server; and a notice for each change of the roll-up, once.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, type Pinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { shallowRef } from 'vue'
import { createI18n } from 'vue-i18n'
import answers from '../../../test/answers.json'
import { answering, type Recorded } from '../../../test/fetch'
import { fakeSockets, valueOf } from '../../../test/sockets'
import things from '../../../test/things.json'
import { API } from '../../api/client'
import { CONNECTION, type ConnectionState } from '../../api/connection'
import { SOCKETS } from '../../api/sockets'
import { useNotices } from '../../ui/notices'
import StatusIndicator from './StatusIndicator.vue'
import SubsystemsList from './SubsystemsList.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        status: {
          indicator: 'Status: {level}',
          levels: { ok: 'OK', degraded: 'Degraded', fault: 'Fault', unknown: 'Unknown' },
          unread: 'none new | {count} new | {count} new',
          read: 'read at {time}',
          said: { fault: 'at Fault: {why}', degraded: 'Degraded: {why}', ok: 'OK again' },
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

const json = (body: unknown): Recorded => ({ status: 200, type: 'application/json', body })

/** A status at `level`, its subsystems at it giving `reasons`. */
const at = (level: string, ...reasons: string[]) => ({
  level,
  subsystems: [
    { name: 'camera', level: 'ok', reasons: [] },
    { name: 'stage', level, reasons },
  ],
  at: '2026-12-11T09:05:07Z',
})

/** The indicator and the subsystems, on a connection the test sets, the server first saying
 * `first`; the status's socket is `fake`'s to tell. */
async function indicator(
  first: ConnectionState = 'online',
  said: unknown = at('ok'),
  described: () => Recorded = () => json(things.descriptions),
) {
  const state = shallowRef<ConnectionState>(first)
  const fake = fakeSockets()
  const { api, asked } = answering((request) => {
    const path = new URL(request.url).pathname
    if (path === '/thing_descriptions/') return described()
    if (path === '/status/status') return json(said)
    return answers.notFound
  })
  const pinia: Pinia = createPinia()
  const global = {
    plugins: [strings(), pinia],
    provide: {
      [CONNECTION as symbol]: { state, start: () => undefined },
      [API as symbol]: api,
      [SOCKETS as symbol]: fake.sockets,
    },
  }
  const shown = mount(StatusIndicator, {
    props: { open: false, unread: 0, controls: 'panel' },
    global,
  })
  const list = mount(SubsystemsList, { global })
  await flushPromises()
  const tell = async (value: unknown) => {
    fake.last('status').tell(valueOf('status', value))
    await flushPromises()
  }
  const notices = () => useNotices(pinia).history.map((n) => [n.level, n.text])
  return { shown, list, global, state, fake, asked, tell, notices }
}

afterEach(() => vi.useRealTimers())

describe('the Status Indicator', () => {
  it('shows each level the server rolls up as an icon and a word, never its colour alone', async () => {
    const { shown, fake, tell } = await indicator()
    fake.last('status').open()
    for (const [level, word, colour] of [
      ['ok', 'OK', 'success'],
      ['degraded', 'Degraded', 'warning'],
      ['fault', 'Fault', 'danger'],
    ] as const) {
      await tell(at(level, 'why'))
      expect(shown.attributes('data-level')).toBe(level)
      expect(shown.find('.icon svg').exists()).toBe(true)
      expect(shown.get('.icon').attributes('style')).toBe(`color: var(--${colour});`)
      expect(shown.get('.word').text()).toBe(word)
      // Read out as a whole: what it is, its level, and the count unread.
      expect(shown.attributes('aria-label')).toBe(`Status: ${word}, none new`)
    }
  })

  it('is Unknown without a server, and asks for nothing until the server is Online', async () => {
    const { shown, state, asked } = await indicator('waiting')
    expect(shown.attributes('data-level')).toBe('unknown')
    expect(shown.get('.word').text()).toBe('Unknown')
    expect(asked).toEqual([])
    state.value = 'online'
    await vi.waitFor(() => expect(shown.attributes('data-level')).toBe('ok'))
    state.value = 'lost'
    await flushPromises()
    expect(shown.attributes('data-level')).toBe('unknown')
  })

  it("is Unknown once the server hasn't confirmed its level for 5 s", async () => {
    vi.useFakeTimers()
    const { shown, fake, tell } = await indicator()
    fake.last('status').open()
    await tell(at('degraded', 'why'))
    fake.last('status').drop()
    await vi.advanceTimersByTimeAsync(4_900)
    expect(shown.attributes('data-level')).toBe('degraded')
    await vi.advanceTimersByTimeAsync(200)
    expect(shown.attributes('data-level')).toBe('unknown')
  })

  it("follows the status once the Things' descriptions are read, if not the first time", async () => {
    let tries = 0
    const { shown, state } = await indicator('online', at('degraded', 'why'), () =>
      (tries += 1) === 1 ? answers.notFound : json(things.descriptions),
    )
    expect(shown.attributes('data-level')).toBe('unknown')
    state.value = 'lost'
    await flushPromises()
    state.value = 'online'
    await vi.waitFor(() => expect(shown.attributes('data-level')).toBe('degraded'))
    expect(tries).toBe(2)
  })

  it('is Unknown for a status of another shape', async () => {
    const { shown } = await indicator('online', { overall: 'ok' })
    expect(shown.attributes('data-level')).toBe('unknown')
  })

  it('raises a notice for each change of the roll-up, once, but not for the first level known', async () => {
    const { fake, state, tell, notices } = await indicator()
    fake.last('status').open()
    expect(notices()).toEqual([])
    await tell(at('fault', 'in alarm'))
    await tell(at('fault', 'in alarm'))
    expect(notices()).toEqual([['failure', 'at Fault: stage: in alarm']])
    // Through a time without a server, the level before it is kept: the same again isn't said.
    state.value = 'lost'
    await flushPromises()
    state.value = 'online'
    fake.last('status').open()
    await tell(at('fault', 'in alarm'))
    await tell(at('degraded', 'slow'))
    await tell(at('ok'))
    expect(notices()).toEqual([
      ['success', 'OK again'],
      ['warning', 'Degraded: stage: slow'],
      ['failure', 'at Fault: stage: in alarm'],
    ])
  })

  it('remembers the last level through a time without a server, and says a change found after', async () => {
    vi.useFakeTimers()
    const { shown, fake, state, tell, notices } = await indicator()
    fake.last('status').open()
    await tell(at('fault', 'in alarm'))
    // Away long enough for the last value to go stale: none is shown when the server is back.
    state.value = 'lost'
    fake.last('status').drop()
    await vi.advanceTimersByTimeAsync(6_000)
    expect(shown.attributes('data-level')).toBe('unknown')
    state.value = 'online'
    await vi.advanceTimersByTimeAsync(1_000)
    await tell(at('ok'))
    expect(shown.attributes('data-level')).toBe('ok')
    expect(notices()).toEqual([
      ['success', 'OK again'],
      ['failure', 'at Fault: stage: in alarm'],
    ])
  })

  it('mounted again on a level known, takes it as the last said: its next change is a notice', async () => {
    const { shown, global, fake, tell, notices } = await indicator()
    fake.last('status').open()
    await tell(at('fault', 'in alarm'))
    shown.unmount()
    mount(StatusIndicator, { props: { open: false, unread: 0, controls: 'panel' }, global })
    await tell(at('degraded', 'slow'))
    expect(notices()).toEqual([
      ['warning', 'Degraded: stage: slow'],
      ['failure', 'at Fault: stage: in alarm'],
    ])
  })

  it('says how many notices are unread, and the panel it opens', async () => {
    const { shown } = await indicator()
    await shown.setProps({ unread: 3, open: true })
    expect(shown.get('.unread').text()).toBe('3')
    // What shows, read together, is in its name: the word and the count apart.
    expect(shown.element.textContent).toBe('OK 3')
    expect(shown.attributes('aria-label')).toBe('Status: OK, 3 new')
    expect(shown.attributes('aria-expanded')).toBe('true')
    expect(shown.attributes('aria-controls')).toBe('panel')
    await shown.setProps({ unread: 120 })
    expect(shown.get('.unread').text()).toBe('99+')
    expect(shown.attributes('aria-label')).toBe('Status: OK, 99+ new')
    await shown.trigger('click')
    expect(shown.emitted('toggle')).toHaveLength(1)
  })
})

describe("the instrument's subsystems", () => {
  it('lists each with its level, as an icon and a word, its reasons, and when it was read', async () => {
    const { list, fake, tell } = await indicator()
    fake.last('status').open()
    await tell(at('fault', 'in alarm', 'not homed'))
    const stage = list.get('[data-subsystem="stage"]')
    expect(stage.attributes('data-level')).toBe('fault')
    expect(stage.get('.name').text()).toBe('stageFault')
    expect(stage.findAll('.reasons li').map((li) => li.text())).toEqual(['in alarm', 'not homed'])
    expect(list.get('[data-subsystem="camera"] .level').text()).toBe('OK')
    expect(list.get('.read').text()).toMatch(/^read at \d\d:\d\d:\d\d$/)
  })

  it("says the status isn't known without a server", async () => {
    const { list } = await indicator('lost')
    expect(list.find('ul').exists()).toBe(false)
    expect(list.text()).toBe('status.instrumentstatus.unknown')
  })
})
