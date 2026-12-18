// The Simulator section (P4.11b′) over a simulator by hand: the sample loaded and unloaded, a
// target put in its place, the faults injected and the camera's stall cleared, what the stage
// and the camera say, each refusal by its group, and nothing when the instrument isn't
// simulated; beside a camera that isn't the simulator's, the stage's faults alone (P5.03c″).
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, disposePinia, type Pinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { simulationWorld } from '../../../test/simulation'
import Button from '../../ui/Button.vue'
import NumberField from '../../ui/NumberField.vue'
import Select from '../../ui/Select.vue'
import SimulatorSection from './SimulatorSection.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        simulator: {
          none: 'not simulated',
          realCamera: 'the camera is {driver}',
          unread: 'unread: {why}',
          refused: 'refused: {why}',
          unsaid: 'unsaid',
          saidWhy: '{level}: {why}',
          levels: { ok: 'OK', degraded: 'Degraded', fault: 'Fault' },
          parts: { stage: 'stage', camera: 'camera' },
          sample: {
            title: 'sample',
            none: 'no slide',
            one: 'seed {seed}, {thickness} µm',
            foldedOne: 'seed {seed}, {thickness} µm, folded',
            target: '{target} at {x}, {y}',
            seed: 'seed',
            thickness: 'thickness',
            thicknessHint: '{min} to {max}',
            folds: 'folds',
            load: 'load',
            unload: 'unload',
          },
          target: {
            title: 'target',
            about: 'about',
            kind: 'kind',
            kinds: { micrometer: 'micrometer', colour_chart: 'chart' },
            x: 'x',
            y: 'y',
            under: 'under',
            load: 'put',
          },
          faults: {
            title: 'faults',
            inject: 'inject',
            injectOne: 'inject {fault}',
            names: {
              stage_stall: 'stall',
              stage_alarm: 'alarm',
              stage_limit: 'limit',
              camera_stall: 'camera stall',
            },
            about: {
              stage_stall: 'stall about',
              stage_alarm: 'alarm about',
              stage_limit: 'limit about',
              camera_stall: 'camera stall about',
            },
            clear: 'clear',
            clearAbout: 'clear about',
            injected: 'injected {fault}',
            cleared: 'cleared',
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
const pinias: Pinia[] = []
afterEach(() => pinias.splice(0).forEach(disposePinia))
const mounted: VueWrapper[] = []
afterEach(() => mounted.splice(0).forEach((one) => one.unmount()))

type World = ReturnType<typeof simulationWorld>

/** The section over a simulator by hand, `change`d first. */
async function section(change: (world: World['world']) => void = () => undefined) {
  const world = simulationWorld()
  change(world.world)
  const pinia = createPinia()
  pinias.push(pinia)
  const shown = mount(SimulatorSection, {
    global: { plugins: [strings(), pinia], provide: world.provide },
    attachTo: document.body,
  })
  mounted.push(shown)
  await flushPromises()
  // The sockets tell what the server has as they open: a sample it can't read, nothing.
  if (world.world.unreadSample === undefined) world.tell('simulation', 'sample', world.world.sample)
  world.tell('simulation', 'target', world.world.target)
  world.tell('simulation', 'devices', world.world.devices)
  world.tell('status', 'status', world.status())
  await flushPromises()
  const group = (name: string) => shown.get(`[data-group="${name}"]`)
  const button = (label: string, within: string) => {
    const found = shown
      .findAllComponents(Button)
      .filter((one) => (one.element as Element).closest(`[data-group="${within}"]`) !== null)
      .find((one) => one.props('label') === label || one.attributes('aria-label') === label)
    if (found === undefined) throw new Error(`no button ${label} in ${within}`)
    return found
  }
  const field = (name: string) => shown.get(`[data-field="${name}"]`)
  return {
    ...world,
    shown,
    group,
    button,
    /** Presses button `label` in group `within`, as a person does. */
    async press(label: string, within: string) {
      await button(label, within).trigger('click')
      await flushPromises()
    },
    /** Types `text` in number field `name`, and commits it with Enter. */
    async commit(name: string, text: string) {
      const input = field(name).get('input')
      await input.setValue(text)
      await input.trigger('keydown', { key: 'Enter' })
      await flushPromises()
    },
    /** What number field `name` holds. */
    number: (name: string) => field(name).getComponent(NumberField).props('modelValue') as number,
    /** Ticks the folds' box. */
    async fold() {
      await field('folds').get('button[role="checkbox"]').trigger('click')
      await flushPromises()
    },
    /** Chooses target `kind`. */
    async kind(kind: string) {
      field('kind').getComponent(Select).vm.$emit('update:modelValue', kind)
      await flushPromises()
    },
    /** What is said on the stage. */
    onStage: () => shown.get('[data-on-stage]').text(),
    /** What the status says of `part`, and its level. */
    said: (part: string) => {
      const found = shown.get(`[data-said="${part}"]`)
      return [found.get('dd').text(), found.attributes('data-level')]
    },
    /** The words of what `selector` finds in group `name`, or '' for nothing. */
    words: (name: string, selector: string) => {
      const found = group(name).find(selector)
      return found.exists() ? found.text() : ''
    },
    /** Lets what was asked settle. */
    settle: () => flushPromises(),
  }
}

describe('the sample', () => {
  it('on the stage is said, and the form starts from it', async () => {
    const at = await section((world) => {
      world.sample = { seed: 12, thickness: 3.5, folds: true }
    })
    expect(at.onStage()).toBe('seed 12, 3.5 µm, folded')
    expect([at.number('seed'), at.number('thickness')]).toEqual([12, 3.5])
    expect(at.shown.get('[data-field="folds"] button').attributes('aria-checked')).toBe('true')
  })

  it('is loaded as the form says, and said once told', async () => {
    const at = await section((world) => {
      world.sample = null
    })
    expect(at.onStage()).toBe('no slide')
    // None on the stage: the form starts from the server's own.
    expect([at.number('seed'), at.number('thickness')]).toEqual([1, 4])
    expect(at.button('unload', 'sample').attributes('disabled')).toBeDefined()
    await at.commit('seed', '42')
    await at.commit('thickness', '5')
    await at.fold()
    await at.press('load', 'sample')
    expect(at.sent()).toEqual([
      ['/simulation/load', { seed: 42, thickness: 5, folds: true, pieces: [] }],
    ])
    expect(at.onStage()).toBe('seed 42, 5 µm, folded')
    expect(at.button('unload', 'sample').attributes('disabled')).toBeUndefined()
  })

  it('a change elsewhere is said, and the form left as it was typed', async () => {
    const at = await section()
    await at.commit('seed', '9')
    at.world.sample = { seed: 3, thickness: 4, folds: false }
    at.tell('simulation', 'sample', at.world.sample)
    await at.settle()
    expect(at.onStage()).toBe('seed 3, 4 µm')
    expect(at.number('seed')).toBe(9)
  })

  it('is unloaded', async () => {
    const at = await section()
    await at.press('unload', 'sample')
    expect(at.sent()).toEqual([['/simulation/unload', null]])
    expect(at.onStage()).toBe('no slide')
    expect(at.button('unload', 'sample').attributes('disabled')).toBeDefined()
  })

  it('a refusal says why by its group, and the next action clears it', async () => {
    const at = await section()
    at.world.refusing['/simulation/load'] = 'the GPU is busy'
    await at.press('load', 'sample')
    expect(at.words('sample', '.refused')).toBe('refused: the GPU is busy')
    expect(at.words('target', '.refused')).toBe('')
    await at.press('unload', 'sample')
    expect(at.words('sample', '.refused')).toBe('')
  })

  it("can't be read: says why", async () => {
    const at = await section((world) => {
      world.unreadSample = 'the simulation hasn’t started'
    })
    expect(at.words('sample', '.unread')).toContain('the simulation hasn’t started')
    expect(at.group('sample').find('[data-on-stage]').exists()).toBe(false)
  })
})

describe('a target', () => {
  it('is put under the objective without a place, and said in the sample’s place', async () => {
    const at = await section()
    await at.kind('colour_chart')
    await at.press('put', 'target')
    expect(at.sent()).toEqual([['/simulation/load_target', { kind: 'colour_chart' }]])
    expect(at.onStage()).toBe('chart at 2000, 2000')
    // A target alone may be taken off.
    expect(at.button('unload', 'sample').attributes('disabled')).toBeUndefined()
  })

  it('is put at a place, said to the micrometre', async () => {
    const at = await section()
    await at.commit('x', '1500.4')
    await at.commit('y', '-20.6')
    await at.press('put', 'target')
    expect(at.sent()).toEqual([
      ['/simulation/load_target', { kind: 'micrometer', x: 1500.4, y: -20.6 }],
    ])
    expect(at.onStage()).toBe('micrometer at 1500, -21')
  })

  it('a refusal says why by its group', async () => {
    const at = await section()
    at.world.refusing['/simulation/load_target'] = 'a target’s centre: both x and y, or neither'
    await at.press('put', 'target')
    expect(at.words('target', '.refused')).toBe(
      'refused: a target’s centre: both x and y, or neither',
    )
    expect(at.words('sample', '.refused')).toBe('')
  })
})

describe('the faults', () => {
  it('each injected, said, and shown where the status says it', async () => {
    const at = await section()
    expect(at.said('stage')).toEqual(['OK: idle', 'ok'])
    expect(at.said('camera')).toEqual(['OK: not streaming', 'ok'])
    await at.press('inject alarm', 'faults')
    expect(at.sent()).toEqual([['/simulation/inject', { imperfection: 'stage_alarm' }]])
    expect(at.words('faults', '.done')).toBe('injected alarm')
    expect(at.said('stage')).toEqual(['Fault: in alarm: home it to clear it', 'fault'])
    await at.press('inject camera stall', 'faults')
    expect(at.said('camera')).toEqual(['Fault: no frame for 2.0 s', 'fault'])
    await at.press('inject stall', 'faults')
    await at.press('inject limit', 'faults')
    expect(at.sent().map(([, input]) => input)).toEqual([
      { imperfection: 'stage_alarm' },
      { imperfection: 'camera_stall' },
      { imperfection: 'stage_stall' },
      { imperfection: 'stage_limit' },
    ])
  })

  it("the camera's stall cleared", async () => {
    const at = await section()
    await at.press('inject camera stall', 'faults')
    await at.press('clear', 'faults')
    expect(at.sent().at(-1)).toEqual(['/simulation/clear', null])
    expect(at.words('faults', '.done')).toBe('cleared')
    expect(at.said('camera')).toEqual(['OK: not streaming', 'ok'])
  })

  it('a refusal says why, and nothing is said done', async () => {
    const at = await section()
    await at.press('inject stall', 'faults')
    expect(at.words('faults', '.done')).toBe('injected stall')
    at.world.refusing['/simulation/inject'] = 'the simulation hasn’t started'
    await at.press('inject alarm', 'faults')
    expect(at.words('faults', '.refused')).toBe('refused: the simulation hasn’t started')
    expect(at.words('faults', '.done')).toBe('')
  })

  it('a level without words is said as the server says it; a part unsaid says so', async () => {
    const at = await section()
    at.world.subsystems = [{ name: 'stage', level: 'unknown', reasons: [] }]
    at.tell('status', 'status', at.status())
    await at.settle()
    expect(at.said('stage')).toEqual(['unknown', 'unknown'])
    expect(at.said('camera')).toEqual(['unsaid', undefined])
  })
})

describe('the section', () => {
  it('asks one action at a time', async () => {
    let go = () => undefined as void
    const at = await section((world) => {
      world.answerAfter = new Promise<void>((resolve) => (go = resolve))
    })
    await at.press('load', 'sample')
    for (const [label, group] of [
      ['load', 'sample'],
      ['unload', 'sample'],
      ['put', 'target'],
      ['inject alarm', 'faults'],
      ['clear', 'faults'],
    ] as const)
      expect(at.button(label, group).attributes('disabled'), label).toBeDefined()
    go()
    await at.settle()
    expect(at.button('load', 'sample').attributes('disabled')).toBeUndefined()
    expect(at.button('clear', 'faults').attributes('disabled')).toBeUndefined()
  })

  it('says nothing of the simulator, nor of the stage, while the Things are read', async () => {
    let go = () => undefined as void
    const at = await section((world) => {
      world.describeAfter = new Promise<void>((resolve) => (go = resolve))
    })
    expect(at.shown.find('.none').exists()).toBe(false)
    expect(at.group('sample').find('[data-on-stage]').exists()).toBe(false)
    go()
    await at.settle()
    at.tell('simulation', 'sample', at.world.sample)
    await at.settle()
    expect(at.onStage()).toBe('seed 7, 4 µm')
  })

  it('offers the stage’s faults alone beside a camera that isn’t the simulator’s', async () => {
    const real = await section((world) => {
      world.devices = { camera: 'tucsen', stage: 'virtual' }
    })
    expect(real.shown.get('[data-real-camera]').text()).toBe('the camera is tucsen')
    expect(real.shown.find('[data-group="sample"]').exists()).toBe(false)
    expect(real.shown.find('[data-group="target"]').exists()).toBe(false)
    expect(real.shown.findAll('[data-fault]').map((one) => one.attributes('data-fault'))).toEqual([
      'stage_stall',
      'stage_alarm',
      'stage_limit',
    ])
    expect(real.shown.findAll('[data-group="faults"] .buttons').length).toBe(0)
    // What the stage and the camera say, still.
    expect(real.shown.findAll('[data-said]').length).toBe(2)
    const simulated = await section()
    expect(simulated.shown.find('[data-real-camera]').exists()).toBe(false)
    expect(simulated.shown.findAll('[data-fault]').length).toBe(4)
  })

  it('says the instrument isn’t simulated, and shows nothing else', async () => {
    const at = await section((world) => {
      world.simulated = false
    })
    expect(at.shown.get('.none').text()).toBe('not simulated')
    expect(at.shown.find('[data-group]').exists()).toBe(false)
  })
})
