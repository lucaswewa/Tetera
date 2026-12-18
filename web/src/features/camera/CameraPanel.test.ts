// The camera panel (P4.06a): its fields from the capabilities and the camera's `configured`,
// which its socket tells, with nothing read each second; each setting written to its own
// property, the trigger with the configuration, and the white balance whole; a change made
// elsewhere shown as it is told; and a refusal at its field, in the camera's words. And the
// MIChrome 20's, as its driver gives them (P5.03c″).
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { CONFIGURED, MICHROME_20, cameraWorld } from '../../../test/camera'
import { valueOf } from '../../../test/sockets'
import NumberField from '../../ui/NumberField.vue'
import Select from '../../ui/Select.vue'
import CameraPanel from './CameraPanel.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        camera: {
          title: 'Camera',
          waiting: 'waiting',
          mode: 'Mode',
          modeOption: '{name} {width}x{height} {fps}/s',
          depth: 'Depth',
          depthOption: '{bits} bits',
          binning: 'Binning',
          noBinning: 'none',
          binningOption: '{x}x{y}',
          exposure: 'Exposure',
          gain: 'Gain',
          range: '{min} to {max}',
          trigger: 'Trigger',
          triggers: { free_run: 'free', software: 'software', external: 'external' },
          whiteBalance: 'White balance',
          channels: { red: 'Red', green: 'Green', blue: 'Blue' },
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

/** The panel over a camera by hand, its socket open and telling its configuration; `set` sets
 * its world first. */
async function panel(set: (world: ReturnType<typeof cameraWorld>['world']) => void = () => {}) {
  const world = cameraWorld(true)
  set(world.world)
  const wrapper = mount(CameraPanel, {
    global: { plugins: [strings(), createPinia()], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  world.socket().open()
  await flushPromises()
  const field = (name: string) => wrapper.get(`[data-field="${name}"]`)
  const number = (name: string) => field(name).getComponent(NumberField)
  const select = (name: string) => field(name).getComponent(Select)
  /** Types `text` into number field `name`, and commits it with Enter. */
  const type = async (name: string, text: string) => {
    const input = number(name).get('input')
    await input.setValue(text)
    await input.trigger('keydown', { key: 'Enter' })
    await flushPromises()
  }
  const reads = (path: string) => world.asked.filter((a) => a === `GET ${path}`).length
  return { ...world, wrapper, field, number, select, type, reads }
}

describe('the camera panel', () => {
  it('waits for the camera, then shows its settings, the choices its capabilities give', async () => {
    const shown = await panel()
    expect(shown.wrapper.text()).not.toContain('waiting')
    expect(shown.select('mode').props('modelValue')).toBe('1')
    expect(shown.select('mode').props('options')).toEqual([
      { value: '0', label: 'full 912x608 14/s' },
      { value: '1', label: 'binned 2 × 2 456x304 53/s' },
      { value: '2', label: 'binned 3 × 3 304x202 67/s' },
    ])
    expect(shown.select('bit_depth').props('options')).toEqual([
      { value: '12', label: '12 bits' },
      { value: '8', label: '8 bits' },
    ])
    expect(shown.number('exposure').props('modelValue')).toBe(10)
    expect(shown.number('exposure').props()).toMatchObject({ min: 0.1, max: 10_000, step: 1 })
    expect(shown.number('gain').props()).toMatchObject({ modelValue: 1, min: 1, max: 16 })
    expect(shown.select('trigger').props('options')).toEqual([
      { value: 'free_run', label: 'free' },
      { value: 'software', label: 'software' },
    ])
    expect(shown.wrapper.text()).toContain('0.1 to 10000')
    expect(shown.number('white_balance.blue').props('modelValue')).toBe(2.25)
    // The virtual camera offers no binning of its own: there is nothing to choose.
    expect(shown.wrapper.find('[data-field="binning"]').exists()).toBe(false)
    shown.wrapper.unmount()
  })

  it('shows the MIChrome 20 as its driver gives it: 8 or 16 bits, its ranges to four figures', async () => {
    const shown = await panel((w) => {
      w.capabilities = structuredClone(MICHROME_20)
      w.config = {
        ...CONFIGURED,
        mode: 0,
        bit_depth: 16,
        exposure: 62.664999,
        gain: 30,
      }
    })
    expect(shown.select('mode').props('options')).toEqual([
      { value: '0', label: 'full 5472x3648 4/s' },
      { value: '1', label: 'binned 2 × 2 2736x1824 14/s' },
      { value: '2', label: 'binned 3 × 3 1824x1216 32/s' },
    ])
    expect(shown.select('bit_depth').props('options')).toEqual([
      { value: '16', label: '16 bits' },
      { value: '8', label: '8 bits' },
    ])
    // The camera's value as it took it, rounded by its rows; its limits checked as they are,
    // and shown without the SDK's float's noise.
    expect(shown.number('exposure').props()).toMatchObject({
      modelValue: 62.664999,
      min: 0.07550000083938357,
      max: 4398.126720428467,
    })
    expect(shown.field('exposure').text()).toContain('0.0755 to 4398')
    expect(shown.number('gain').props()).toMatchObject({ modelValue: 30, min: 0, max: 240 })
    expect(shown.field('gain').text()).toContain('0 to 240')
    expect(shown.select('trigger').props('options')).toEqual([{ value: 'free_run', label: 'free' }])
    expect(shown.wrapper.find('[data-field="binning"]').exists()).toBe(false)
    // A depth chosen, written as a number.
    await shown.select('bit_depth').vm.$emit('update:modelValue', '8')
    await flushPromises()
    expect(shown.world.written).toContainEqual(['bit_depth', 8])
    shown.wrapper.unmount()
  })

  it('says it is waiting until the camera’s settings are known', async () => {
    const world = cameraWorld(true)
    const wrapper = mount(CameraPanel, {
      global: { plugins: [strings(), createPinia()], provide: world.provide },
    })
    expect(wrapper.text()).toContain('waiting')
    expect(wrapper.find('[data-field="mode"]').exists()).toBe(false)
    wrapper.unmount()
  })

  it('reads nothing each second: its socket tells the configuration', async () => {
    vi.useFakeTimers()
    const shown = await panel()
    const before = shown.reads('/camera/configured') + shown.reads('/camera/white_balance')
    await vi.advanceTimersByTimeAsync(5_000)
    expect(shown.reads('/camera/configured') + shown.reads('/camera/white_balance')).toBe(before)
    expect(shown.reads('/camera/capabilities')).toBe(1)
    shown.wrapper.unmount()
  })

  it('writes an exposure typed to its own property, and shows it as the socket tells it', async () => {
    const shown = await panel()
    await shown.type('exposure', '5')
    expect(shown.world.written).toEqual([['exposure', 5]])
    shown.tellConfigured()
    await flushPromises()
    expect(shown.number('exposure').props('modelValue')).toBe(5)
    expect(shown.number('exposure').props('step')).toBe(0.1)
    shown.wrapper.unmount()
  })

  it('shows a change made elsewhere, as the socket tells it', async () => {
    const shown = await panel()
    shown.socket().tell(valueOf('configured', { ...CONFIGURED, exposure: 25, mode: 0 }))
    await flushPromises()
    expect(shown.number('exposure').props('modelValue')).toBe(25)
    expect(shown.select('mode').props('modelValue')).toBe('0')
    expect(shown.world.written).toEqual([])
    shown.wrapper.unmount()
  })

  it('shows a refusal at its field, in the camera’s words, and the value stays the camera’s', async () => {
    const shown = await panel()
    shown.world.refusingSetting.exposure = 'busy: a scan is using the camera, as job 7'
    await shown.type('exposure', '5')
    expect(shown.field('exposure').text()).toContain('busy: a scan is using the camera, as job 7')
    expect(shown.number('exposure').props('modelValue')).toBe(10)
    expect(shown.field('gain').text()).not.toContain('busy')
    // The next write taken, the refusal goes.
    await shown.type('exposure', '6')
    expect(shown.field('exposure').text()).not.toContain('busy')
    shown.wrapper.unmount()
  })

  it('writes a mode and a depth chosen as numbers, to their own properties', async () => {
    const shown = await panel()
    shown.select('mode').vm.$emit('update:modelValue', '0')
    shown.select('bit_depth').vm.$emit('update:modelValue', '12')
    await flushPromises()
    expect(shown.world.written).toEqual([
      ['mode', 0],
      ['bit_depth', 12],
    ])
    shown.wrapper.unmount()
  })

  it('writes the trigger with the configuration as the camera has it', async () => {
    const shown = await panel()
    shown.select('trigger').vm.$emit('update:modelValue', 'software')
    await flushPromises()
    expect(shown.world.written).toEqual([['config', { ...CONFIGURED, trigger: 'software' }]])
    shown.wrapper.unmount()
  })

  it('holds every field back while a hardware job holds the instrument', async () => {
    const shown = await panel()
    const disabled = () => [
      ...shown.wrapper.findAllComponents(Select).map((f) => f.props('disabled')),
      ...shown.wrapper.findAllComponents(NumberField).map((f) => f.props('disabled')),
    ]
    expect(disabled()).toEqual(Array(8).fill(false))
    await shown.wrapper.setProps({ held: true })
    expect(disabled()).toEqual(Array(8).fill(true))
    shown.wrapper.unmount()
  })

  it('writes the white balance whole, the one gain changed', async () => {
    const shown = await panel()
    await shown.type('white_balance.red', '1.5')
    expect(shown.world.written).toEqual([['white_balance', { red: 1.5, green: 1, blue: 2.25 }]])
    shown.wrapper.unmount()
  })
})
