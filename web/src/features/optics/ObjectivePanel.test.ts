// The objective panel (P4.06c): the catalogue, each with its magnification and NA, and *None
// fitted*; the objective fitted as its socket tells it, nothing read each second; a choice
// written to `fitted`, or `remove` invoked for none; a refusal at the field, in the server's
// words; and the field waiting while a hardware job holds the instrument.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { opticsWorld } from '../../../test/optics'
import { valueOf } from '../../../test/sockets'
import Select from '../../ui/Select.vue'
import ObjectivePanel from './ObjectivePanel.vue'
import { NONE } from './optics'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        objective: {
          title: 'Objective',
          waiting: 'waiting',
          fitted: 'Fitted',
          option: '{name}: {magnification}x NA {na}',
          none: 'None fitted',
          about: '{model}, {distance} mm',
          aboutNone: 'noise',
          hint: 'by hand',
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

afterEach(() => {
  vi.useRealTimers()
})

/** The panel over an objective by hand, its socket open and telling the one fitted. */
async function panel(props: Record<string, unknown> = {}) {
  const world = opticsWorld()
  const wrapper = mount(ObjectivePanel, {
    props,
    global: { plugins: [strings(), createPinia()], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  world.objectiveSocket().open()
  await flushPromises()
  const select = () => wrapper.get('[data-field="fitted"]').getComponent(Select)
  /** Chooses `value`, as the chooser tells it. */
  const choose = async (value: string) => {
    select().vm.$emit('update:modelValue', value)
    await flushPromises()
  }
  const reads = (path: string) => world.asked.filter((a) => a === `GET ${path}`).length
  return { ...world, wrapper, select, choose, reads }
}

describe('the objective panel', () => {
  it('waits for the objectives, then shows the catalogue, each with its magnification and NA, and none', async () => {
    const world = opticsWorld()
    const waiting = mount(ObjectivePanel, {
      global: { plugins: [strings(), createPinia()], provide: world.provide },
    })
    expect(waiting.text()).toContain('waiting')
    waiting.unmount()
    // The catalogue read, but the objective fitted not known: still waiting, not none.
    const unknown = opticsWorld()
    unknown.world.unknown = true
    const still = mount(ObjectivePanel, {
      global: { plugins: [strings(), createPinia()], provide: unknown.provide },
    })
    await flushPromises()
    expect(unknown.asked).toContain('GET /objective/catalogue')
    expect(unknown.asked).toContain('GET /objective/current')
    expect(still.text()).toContain('waiting')
    still.unmount()
    const shown = await panel()
    expect(shown.wrapper.text()).not.toContain('waiting')
    expect(shown.select().props('options')).toEqual([
      { value: '5x', label: '5x: 5x NA 0.14' },
      { value: '10x', label: '10x: 10x NA 0.28' },
      { value: '20x', label: '20x: 20x NA 0.42' },
      { value: '50x', label: '50x: 50x NA 0.55' },
      { value: NONE, label: 'None fitted' },
    ])
    expect(shown.select().props('modelValue')).toBe('20x')
    expect(shown.wrapper.get('[data-about]').text()).toBe('Mitutoyo M Plan Apo 20X, 20 mm')
    expect(shown.wrapper.text()).toContain('by hand')
    shown.wrapper.unmount()
  })

  it('reads nothing each second: its socket tells the objective fitted', async () => {
    vi.useFakeTimers()
    const shown = await panel()
    const before = shown.reads('/objective/current')
    await vi.advanceTimersByTimeAsync(5_000)
    expect(shown.reads('/objective/current')).toBe(before)
    expect(shown.reads('/objective/catalogue')).toBe(1)
    shown.wrapper.unmount()
  })

  it('writes the one chosen to `fitted`, and shows it as the socket tells it', async () => {
    const shown = await panel()
    await shown.choose('10x')
    expect(shown.world.written).toEqual([['fitted', '10x']])
    shown.tellObjective()
    await flushPromises()
    expect(shown.select().props('modelValue')).toBe('10x')
    expect(shown.wrapper.get('[data-about]').text()).toBe('Mitutoyo M Plan Apo 10X, 33.5 mm')
    shown.wrapper.unmount()
  })

  it('invokes `remove` for none fitted, and says what the camera sees then', async () => {
    const shown = await panel()
    await shown.choose(NONE)
    expect(shown.world.written).toEqual([['remove', null]])
    shown.tellObjective()
    await flushPromises()
    expect(shown.select().props('modelValue')).toBe(NONE)
    expect(shown.wrapper.get('[data-about]').text()).toBe('noise')
    shown.wrapper.unmount()
  })

  it('shows a change made elsewhere, as the socket tells it', async () => {
    const shown = await panel()
    shown.objectiveSocket().tell(valueOf('current', shown.world.catalogue[0]))
    await flushPromises()
    expect(shown.select().props('modelValue')).toBe('5x')
    expect(shown.world.written).toEqual([])
    shown.wrapper.unmount()
  })

  it("shows a refusal at the field, in the server's words, a write's or a removal's, until the next is taken", async () => {
    const shown = await panel()
    const field = () => shown.wrapper.get('[data-field="fitted"]')
    shown.world.refusing.fitted = 'busy: a scan is using the objective, as job 7'
    await shown.choose('50x')
    expect(field().text()).toContain('busy: a scan is using the objective, as job 7')
    expect(shown.select().props('modelValue')).toBe('20x')
    shown.world.refusing.remove = 'busy: a scan is using the objective, as job 8'
    await shown.choose(NONE)
    expect(field().text()).toContain('as job 8')
    await shown.choose('50x')
    expect(field().text()).not.toContain('busy')
    shown.wrapper.unmount()
  })

  it('waits while a hardware job holds the instrument', async () => {
    const shown = await panel({ held: true })
    expect(shown.select().props('disabled')).toBe(true)
    await shown.wrapper.setProps({ held: false })
    expect(shown.select().props('disabled')).toBe(false)
    shown.wrapper.unmount()
  })
})
