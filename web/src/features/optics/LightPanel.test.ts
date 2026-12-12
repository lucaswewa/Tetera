// The light panel (P4.06c): on and off, the intensity in per cent and the colour temperature
// within the channel's range, from its capabilities and its state, which its socket tells, with
// nothing read each second; each written to its own property; a change made elsewhere shown as
// it is told; a refusal at its field, in the server's words; and the fields waiting while a
// hardware job holds the instrument.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { opticsWorld } from '../../../test/optics'
import { valueOf } from '../../../test/sockets'
import NumberField from '../../ui/NumberField.vue'
import Switch from '../../ui/Switch.vue'
import LightPanel from './LightPanel.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        light: {
          title: 'Light',
          waiting: 'waiting',
          on: 'On',
          intensity: 'Intensity',
          temperature: 'Temperature',
          own: 'its own',
          range: '{min} to {max}',
        },
        controls: { refused: { below: 'below {min}', above: 'above {max}' } },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

afterEach(() => {
  vi.useRealTimers()
})

/** The panel over a light by hand, `change`d first, its socket open and telling its state. */
async function panel(
  props: Record<string, unknown> = {},
  change: (world: ReturnType<typeof opticsWorld>['world']) => void = () => undefined,
) {
  const world = opticsWorld()
  change(world.world)
  const wrapper = mount(LightPanel, {
    props,
    global: { plugins: [strings(), createPinia()], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  world.lightSocket().open()
  await flushPromises()
  const field = (name: string) => wrapper.get(`[data-field="${name}"]`)
  const number = (name: string) => field(name).getComponent(NumberField)
  const switched = () => field('on').getComponent(Switch)
  /** Types `text` into number field `name`, and commits it with Enter. */
  const type = async (name: string, text: string) => {
    const input = number(name).get('input')
    await input.setValue(text)
    await input.trigger('keydown', { key: 'Enter' })
    await flushPromises()
  }
  const reads = (path: string) => world.asked.filter((a) => a === `GET ${path}`).length
  return { ...world, wrapper, field, number, switched, type, reads }
}

describe('the light panel', () => {
  it('waits for the light, then shows it on, its intensity in per cent, and its colour temperature in its range', async () => {
    const world = opticsWorld()
    const waiting = mount(LightPanel, {
      global: { plugins: [strings(), createPinia()], provide: world.provide },
    })
    expect(waiting.text()).toContain('waiting')
    waiting.unmount()
    const shown = await panel()
    expect(shown.switched().props('modelValue')).toBe(true)
    expect(shown.number('intensity').props()).toMatchObject({ modelValue: 100, min: 0, max: 100 })
    expect(shown.field('intensity').text()).toContain('0 to 100')
    expect(shown.number('colour_temperature').props()).toMatchObject({
      modelValue: 3_200,
      min: 2_700,
      max: 6_500,
      step: 100,
    })
    expect(shown.field('colour_temperature').text()).toContain('2700 to 6500')
    shown.wrapper.unmount()
  })

  it('reads nothing each second: its socket tells the state', async () => {
    vi.useFakeTimers()
    const shown = await panel()
    const before = shown.reads('/illumination/state')
    await vi.advanceTimersByTimeAsync(5_000)
    expect(shown.reads('/illumination/state')).toBe(before)
    expect(shown.reads('/illumination/capabilities')).toBe(1)
    shown.wrapper.unmount()
  })

  it('writes each to its own property: on, the intensity as a share, and the colour temperature', async () => {
    const shown = await panel()
    shown.switched().vm.$emit('update:modelValue', false)
    await flushPromises()
    await shown.type('intensity', '25')
    await shown.type('colour_temperature', '4000')
    expect(shown.world.written).toEqual([
      ['on', false],
      ['intensity', 0.25],
      ['colour_temperature', 4_000],
    ])
    shown.tellLight()
    await flushPromises()
    expect(shown.switched().props('modelValue')).toBe(false)
    expect(shown.number('intensity').props('modelValue')).toBe(25)
    shown.wrapper.unmount()
  })

  it('shows a change made elsewhere, as the socket tells it', async () => {
    const shown = await panel()
    shown
      .lightSocket()
      .tell(valueOf('state', { on: false, intensity: 0.333, colour_temperature_k: 5_000 }))
    await flushPromises()
    expect(shown.switched().props('modelValue')).toBe(false)
    expect(shown.number('intensity').props('modelValue')).toBe(33.3)
    expect(shown.number('colour_temperature').props('modelValue')).toBe(5_000)
    expect(shown.world.written).toEqual([])
    shown.wrapper.unmount()
  })

  it("shows a refusal at its field, in the server's words, and the value stays the light's", async () => {
    const shown = await panel()
    shown.world.refusing.intensity = 'busy: a scan is using the light, as job 7'
    await shown.type('intensity', '25')
    expect(shown.field('intensity').text()).toContain('busy: a scan is using the light, as job 7')
    expect(shown.number('intensity').props('modelValue')).toBe(100)
    expect(shown.field('on').text()).not.toContain('busy')
    await shown.type('intensity', '30')
    expect(shown.field('intensity').text()).not.toContain('busy')
    shown.wrapper.unmount()
  })

  it("shows the light's own colour temperature as none yet, and no field for what the channel can't set", async () => {
    const own = await panel({}, (w) => (w.light.colour_temperature_k = null))
    const input = own.number('colour_temperature').get('input')
    expect(input.element.value).toBe('')
    expect(input.attributes('placeholder')).toBe('its own')
    own.wrapper.unmount()
    const plain = await panel({}, (w) => {
      w.capabilities.channels[0] = {
        name: 'transmitted',
        dimmable: false,
        colour_temperature_k: null,
      }
    })
    expect(plain.wrapper.find('[data-field="on"]').exists()).toBe(true)
    expect(plain.wrapper.find('[data-field="intensity"]').exists()).toBe(false)
    expect(plain.wrapper.find('[data-field="colour_temperature"]').exists()).toBe(false)
    plain.wrapper.unmount()
  })

  it('waits while a hardware job holds the instrument', async () => {
    const shown = await panel({ held: true })
    expect(shown.switched().props('disabled')).toBe(true)
    expect(shown.number('intensity').props('disabled')).toBe(true)
    expect(shown.number('colour_temperature').props('disabled')).toBe(true)
    await shown.wrapper.setProps({ held: false })
    expect(shown.switched().props('disabled')).toBe(false)
    expect(shown.number('intensity').props('disabled')).toBe(false)
    shown.wrapper.unmount()
  })
})
