// The stage panel (P4.06b): where the stage is and what it is doing, as its socket tells them,
// to the stage's resolution, with nothing read each second; an alarm in the stage's words, and
// Home; Move to, from where the stage was, held to each axis's travel, sent whole, and refused at
// the panel in the server's words; the speed written, refused at its field, and reset; the step
// pad, let be in alarm and while the panel asks, and given the calibration for the objective fitted
// (P4.06c″); and Halt, never disabled, and on Escape.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { calibrationFor, OBJECTIVES } from '../../../test/camera'
import { START, stageWorld } from '../../../test/stage'
import { EVERY } from '../../api/live'
import Button from '../../ui/Button.vue'
import NumberField from '../../ui/NumberField.vue'
import { useNotices } from '../../ui/notices'
import HaltButton from './HaltButton.vue'
import StagePanel from './StagePanel.vue'
import StepPad from './StepPad.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        stage: {
          title: 'Stage',
          waiting: 'waiting',
          position: 'Position',
          axis: '{axis} µm',
          state: 'State',
          states: {
            idle: 'still',
            moving: 'moving',
            jogging: 'jogging',
            homing: 'homing',
            alarm: 'in alarm',
          },
          alarm: 'alarm: {why}',
          home: 'Home',
          homing: 'Homing',
          moveTo: 'Move to',
          move: 'Move',
          moving: 'Moving',
          travel: '{min} to {max}',
          refused: 'refused: {why}',
          speed: 'Speed',
          speedHint: 'from {min} to {max}',
          reset: 'Reset',
          halt: 'Halt',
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

/** The panel over a stage by hand, its socket open. */
async function panel(
  arrange: (world: ReturnType<typeof stageWorld>['world']) => void = () => undefined,
) {
  const world = stageWorld()
  arrange(world.world)
  const pinia = createPinia()
  const wrapper = mount(StagePanel, {
    global: { plugins: [strings(), pinia], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  world.socket().open()
  await flushPromises()
  const field = (name: string) => wrapper.get(`[data-field="${name}"]`)
  const number = (name: string) => field(name).getComponent(NumberField)
  /** Types `text` into number field `name`, and commits it with Enter. */
  const type = async (name: string, text: string) => {
    const input = number(name).get('input')
    await input.setValue(text)
    await input.trigger('keydown', { key: 'Enter' })
    await flushPromises()
  }
  const button = (label: string) =>
    wrapper.findAllComponents(Button).find((b) => b.props('label') === label)
  const shown = (axis: string) => wrapper.get(`[data-axis="${axis}"] dd`).text()
  const reads = (path: string) => world.asked.filter((a) => a === `GET ${path}`).length
  return { ...world, pinia, wrapper, field, number, type, button, shown, reads }
}

describe('the stage panel', () => {
  it("waits for the stage, then shows where it is to its resolution's places, and what it does", async () => {
    const p = await panel()
    expect(p.wrapper.text()).not.toContain('waiting')
    expect(['x', 'y', 'z'].map(p.shown)).toEqual(['2000.0', '2000.0', '1002.0'])
    expect(p.wrapper.get('[data-state] dd').text()).toBe('still')
    p.wrapper.unmount()
  })

  it('shows the position and state as the socket tells them, reading nothing each second', async () => {
    vi.useFakeTimers()
    const p = await panel()
    const followed = ['position', 'state', 'alarm', 'speed', 'capabilities']
    const before = followed.map((n) => p.reads(`/stage/${n}`))
    expect(p.reads('/stage/capabilities')).toBe(1)
    p.world.position = { x: 2_412.8125, y: 1_999.6875, z: 1_002 }
    p.world.state = 'moving'
    p.tell('position')
    p.tell('state')
    await flushPromises()
    expect(['x', 'y', 'z'].map(p.shown)).toEqual(['2412.8', '1999.7', '1002.0'])
    expect(p.wrapper.get('[data-state] dd').text()).toBe('moving')
    await vi.advanceTimersByTimeAsync(EVERY * 5)
    expect(followed.map((n) => p.reads(`/stage/${n}`))).toEqual(before)
    p.wrapper.unmount()
  })

  it("starts Move to where the stage is, to the resolution's places", async () => {
    const p = await panel((w) => {
      w.position = { x: 4_865.823385, y: 2_000.3125, z: 1_002.96875 }
    })
    expect(['x', 'y', 'z'].map((a) => p.number(`target.${a}`).props('modelValue'))).toEqual([
      4_865.8, 2_000.3, 1_003,
    ])
    p.wrapper.unmount()
  })

  it('shows a coordinate to as many places as the resolution needs', async () => {
    const p = await panel((w) => {
      w.capabilities = { ...w.capabilities!, resolution: 1 }
    })
    expect(['x', 'y', 'z'].map(p.shown)).toEqual(['2000', '2000', '1002'])
    p.wrapper.unmount()
  })

  it('waits while the stage is unknown', async () => {
    const p = await panel((w) => {
      w.capabilities = undefined
    })
    expect(p.wrapper.text()).toContain('waiting')
    expect(p.wrapper.find('[data-move-to]').exists()).toBe(false)
    p.wrapper.unmount()
  })

  it("shows an alarm in the stage's words, holds moves back, and homes to clear it", async () => {
    const p = await panel()
    expect(p.wrapper.find('[data-alarm]').exists()).toBe(false)
    p.world.alarm = 'a hard limit stopped the stage'
    p.world.state = 'alarm'
    p.tell('alarm')
    p.tell('state')
    await flushPromises()
    const alarm = p.wrapper.get('[data-alarm]')
    expect(alarm.attributes('role')).toBe('alert')
    expect(alarm.text()).toContain('alarm: a hard limit stopped the stage')
    expect(p.button('Move')?.props('disabled')).toBe(true)
    expect(p.wrapper.getComponent(StepPad).props('disabled'), 'the pad').toBe(true)
    p.world.holding = true
    await p.button('Home')?.trigger('click')
    await flushPromises()
    expect(p.world.invoked).toEqual([['/stage/home', null]])
    expect(p.button('Homing')?.props('disabled')).toBe(true)
    p.release()
    await flushPromises()
    p.world.alarm = null
    p.world.state = 'idle'
    p.tell('alarm')
    p.tell('state')
    await flushPromises()
    expect(p.wrapper.find('[data-alarm]').exists()).toBe(false)
    expect(p.button('Move')?.props('disabled')).toBe(false)
    expect(p.wrapper.getComponent(StepPad).props('disabled'), 'the pad').toBe(false)
    p.wrapper.unmount()
  })

  it('gives the step pad the calibration for the objective fitted, and none of another', async () => {
    const set = calibrationFor('20x', 0.1193)
    const p = await panel((w) => {
      w.objective = OBJECTIVES['20x']
      w.calibration = set
    })
    const pad = () => p.wrapper.getComponent(StepPad)
    expect(pad().props('matrix')).toEqual(set.geometry.camera_to_stage)
    p.wrapper.unmount()
    const other = await panel((w) => {
      w.objective = OBJECTIVES['10x']
      w.calibration = set
    })
    expect(other.wrapper.getComponent(StepPad).props('matrix')).toBeUndefined()
    other.wrapper.unmount()
  })

  it("shows the step pad at the stage's speed and capabilities, let be while a move is asked", async () => {
    const p = await panel((w) => {
      w.speed = 7_500
    })
    const pad = () => p.wrapper.getComponent(StepPad)
    expect(pad().props()).toMatchObject({ speed: 7_500, disabled: false })
    expect(
      pad()
        .props('caps')
        .axes.map((a: { axis: string }) => a.axis),
    ).toEqual(['x', 'y', 'z'])
    p.world.holding = true
    await p.button('Move')?.trigger('click')
    await flushPromises()
    expect(pad().props('disabled')).toBe(true)
    p.release()
    await flushPromises()
    expect(pad().props('disabled')).toBe(false)
    p.wrapper.unmount()
  })

  it('holds moves, homing and the speed back while a hardware job holds the instrument', async () => {
    const p = await panel()
    const held = () => [
      p.button('Move')?.props('disabled'),
      p.wrapper.getComponent(StepPad).props('disabled'),
      p.number('speed').props('disabled'),
      p.button('Reset')?.props('disabled'),
    ]
    expect(held()).toEqual([false, false, false, false])
    await p.wrapper.setProps({ held: true })
    expect(held()).toEqual([true, true, true, true])
    // Home, shown in alarm, too.
    p.world.alarm = 'a hard limit stopped the stage'
    p.world.state = 'alarm'
    p.tell('alarm')
    p.tell('state')
    await flushPromises()
    expect(p.button('Home')?.props('disabled')).toBe(true)
    await p.wrapper.setProps({ held: false })
    expect(p.button('Home')?.props('disabled')).toBe(false)
    p.wrapper.unmount()
  })

  it('tells a failed homing as a notice', async () => {
    const p = await panel((w) => {
      w.alarm = 'an alarm stopped the stage'
      w.state = 'alarm'
    })
    p.world.refusing['/stage/home'] = 'hardware: homing failed'
    await p.button('Home')?.trigger('click')
    await flushPromises()
    expect(useNotices(p.pinia).open.map((n) => n.text)).toEqual(['hardware: homing failed'])
    expect(p.button('Home')?.props('disabled')).toBe(false)
    p.wrapper.unmount()
  })

  it('moves to where it is told, from where the stage was, sending all three', async () => {
    const p = await panel()
    expect(['x', 'y', 'z'].map((a) => p.number(`target.${a}`).props('modelValue'))).toEqual([
      START.x,
      START.y,
      START.z,
    ])
    // Moving on doesn't change what was typed.
    p.world.position = { x: 9_000, y: 9_000, z: 900 }
    p.tell('position')
    await p.type('target.x', '2500')
    await p.type('target.z', '1010.5')
    p.world.holding = true
    await p.button('Move')?.trigger('click')
    await flushPromises()
    expect(p.world.invoked).toEqual([['/stage/move_to', { x: 2_500, y: 2_000, z: 1_010.5 }]])
    expect(p.button('Moving')?.props('disabled')).toBe(true)
    p.release()
    await flushPromises()
    expect(p.button('Move')?.props('disabled')).toBe(false)
    expect(p.wrapper.find('.refused').exists()).toBe(false)
    p.wrapper.unmount()
  })

  it("holds each coordinate to its axis's travel, saying it, and sends nothing while one is refused", async () => {
    const p = await panel()
    expect(['x', 'y', 'z'].map((a) => p.field(`target.${a}`).get('.hint').text())).toEqual([
      '0 to 100000',
      '0 to 75000',
      '0 to 10000',
    ])
    await p.type('target.y', '75000.5')
    expect(p.field('target.y').text()).toContain('above 75000')
    await p.type('target.x', '-1')
    expect(p.field('target.x').text()).toContain('below 0')
    expect(p.button('Move')?.props('disabled')).toBe(true)
    await p.button('Move')?.trigger('click')
    await flushPromises()
    expect(p.world.invoked).toEqual([])
    // Each put right: it moves.
    await p.type('target.y', '75000')
    expect(p.button('Move')?.props('disabled')).toBe(true)
    await p.number('target.x').get('input').trigger('keydown', { key: 'Escape' })
    await flushPromises()
    expect(p.button('Move')?.props('disabled')).toBe(false)
    await p.button('Move')?.trigger('click')
    await flushPromises()
    expect(p.world.invoked).toEqual([['/stage/move_to', { x: 2_000, y: 75_000, z: 1_002 }]])
    p.wrapper.unmount()
  })

  it("says why a move was refused, at the panel, in the server's words, until the next", async () => {
    const p = await panel()
    p.world.refusing['/stage/move_to'] =
      'busy: a scan is using the stage, as job 4f1c; move it when the job has ended'
    await p.button('Move')?.trigger('click')
    await flushPromises()
    const refused = p.wrapper.get('.refused')
    expect(refused.attributes('role')).toBe('alert')
    expect(refused.text()).toBe(
      'refused: busy: a scan is using the stage, as job 4f1c; move it when the job has ended',
    )
    expect(p.button('Move')?.props('disabled')).toBe(false)
    await p.button('Move')?.trigger('click')
    await flushPromises()
    expect(p.wrapper.find('.refused').exists()).toBe(false)
    expect(p.world.invoked).toHaveLength(2)
    p.wrapper.unmount()
  })

  it('writes the speed, says why it was refused at its field, and resets it', async () => {
    const p = await panel()
    expect(p.number('speed').props('modelValue')).toBe(5_000)
    expect(p.field('speed').get('.hint').text()).toBe('from 1 to 100000')
    await p.type('speed', '12000')
    expect(p.world.speed).toBe(12_000)
    expect(p.asked).toContain('PUT /stage/speed')
    await p.type('speed', '0')
    expect(p.field('speed').text()).toContain('below 1')
    expect(p.world.speed).toBe(12_000)
    p.world.refusingSpeed = 'the stage refused it'
    await p.type('speed', '15000')
    expect(p.field('speed').text()).toContain('the stage refused it')
    expect(p.world.speed).toBe(12_000)
    await p.button('Reset')?.trigger('click')
    await flushPromises()
    expect(p.asked).toContain('POST /stage/speed/reset')
    expect(p.world.speed).toBe(5_000)
    p.tell('speed')
    await flushPromises()
    expect(p.number('speed').props('modelValue')).toBe(5_000)
    p.wrapper.unmount()
  })

  it('tells a failed reset as a notice', async () => {
    const p = await panel()
    p.state.value = 'online'
    const failing = vi.spyOn(p.api, 'call').mockRejectedValueOnce(new Error('the server is gone'))
    await p.button('Reset')?.trigger('click')
    await flushPromises()
    expect(failing).toHaveBeenCalled()
    expect(useNotices(p.pinia).open.map((n) => n.text)).toEqual(['the server is gone'])
    p.wrapper.unmount()
  })
})

describe('Halt', () => {
  /** Halt over a stage by hand. */
  function halt() {
    const world = stageWorld()
    const pinia = createPinia()
    const wrapper = mount(HaltButton, {
      global: { plugins: [strings(), pinia], provide: world.provide },
      attachTo: document.body,
    })
    return { ...world, pinia, wrapper, button: () => wrapper.getComponent(Button) }
  }

  it('halts the stage, as often as it is pressed, never disabled', async () => {
    const h = halt()
    expect(h.button().props()).toMatchObject({ label: 'Halt', kind: 'danger', disabled: false })
    h.world.holding = true
    await h.button().trigger('click')
    await h.button().trigger('click')
    await flushPromises()
    expect(h.world.invoked).toEqual([
      ['/stage/halt', null],
      ['/stage/halt', null],
    ])
    expect(h.button().props('disabled')).toBe(false)
    h.release()
    await flushPromises()
    h.wrapper.unmount()
  })

  it('halts on Escape outside a field, taking it, and says so', async () => {
    const h = halt()
    expect(h.button().attributes('aria-keyshortcuts')).toBe('Escape')
    const escape = (target: Element) => {
      const event = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })
      target.dispatchEvent(event)
      return event
    }
    expect(escape(document.body).defaultPrevented).toBe(true)
    const input = document.createElement('input')
    document.body.append(input)
    expect(escape(input).defaultPrevented).toBe(false)
    input.remove()
    await flushPromises()
    expect(h.world.invoked).toEqual([['/stage/halt', null]])
    h.wrapper.unmount()
    escape(document.body)
    await flushPromises()
    expect(h.world.invoked, 'once gone, no more').toEqual([['/stage/halt', null]])
  })

  it('tells a failure as a notice', async () => {
    const h = halt()
    h.world.refusing['/stage/halt'] = 'hardware: the stage did not answer'
    await h.button().trigger('click')
    await flushPromises()
    expect(useNotices(h.pinia).open.map((n) => n.text)).toEqual([
      'hardware: the stage did not answer',
    ])
    h.wrapper.unmount()
  })
})
