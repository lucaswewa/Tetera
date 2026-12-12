// The step pad and the stage's keys (P4.06b′), over a stage by hand and on a clock by hand: a
// button each way, and the steps; a press steps by the step chosen, by pointer or by Enter; held,
// it jogs at the stage's speed held to the axis's fastest, asked for again while held, a renewal
// and the stop waiting for the jog asked for, and stopped on release; the keys likewise, outside
// a field, a key held repeating nothing; one press at a time; a press lost stops its jog; let be
// while disabled; Escape drops the press; a refusal says why, and a stop's failure is a notice;
// and with a calibration's matrix, x's and y's ways are the image's (P4.06c″).
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { calibrationFor } from '../../../test/camera'
import { STAGE, stageWorld } from '../../../test/stage'
import type { Matrix } from '../../api/calibration'
import ToggleGroup from '../../ui/ToggleGroup.vue'
import { useNotices } from '../../ui/notices'
import StepPad from './StepPad.vue'
import { HOLD_MS, JOG_HOLD_MS, RENEW_MS } from './press'
import type { Capabilities } from '../../api/stage'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        stage: {
          pad: {
            title: 'Step and jog',
            hint: 'press or hold',
            hintImage: 'as the image shows',
            steps: 'Step {axes}',
            xy: 'xy',
            z: 'z',
            ways: { 'x-': '−x', 'x+': '+x', 'y+': '+y', 'y-': '−y', 'z+': '+z', 'z-': '−z' },
            imageWays: { 'x-': 'left', 'x+': 'right', 'y+': 'up', 'y-': 'down' },
            refused: 'refused: {why}',
          },
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

beforeEach(() => {
  vi.useFakeTimers()
})
afterEach(() => {
  vi.useRealTimers()
  document.body.innerHTML = ''
})

/** The pad over a stage by hand, at `speed`. */
function pad(props: { speed?: number; disabled?: boolean; matrix?: Matrix } = {}) {
  const world = stageWorld()
  const pinia = createPinia()
  const wrapper = mount(StepPad, {
    props: { caps: STAGE as Capabilities, speed: 5_000, disabled: false, ...props },
    global: { plugins: [strings(), pinia], provide: world.provide },
    attachTo: document.body,
  })
  const way = (name: string) => wrapper.get(`[data-way="${name}"]`)
  /** Presses button `name` with pointer `id`. */
  const press = (name: string, id = 1) =>
    way(name).element.dispatchEvent(
      new PointerEvent('pointerdown', { bubbles: true, button: 0, pointerId: id }),
    )
  /** Lets pointer `id` go, wherever it is. */
  const lift = (id = 1) =>
    window.dispatchEvent(new PointerEvent('pointerup', { bubbles: true, pointerId: id }))
  /** Key `name` pressed on `target`, the body unless given: the event. */
  const down = (name: string, init: KeyboardEventInit = {}, target: Element = document.body) => {
    const event = new KeyboardEvent('keydown', {
      key: name,
      bubbles: true,
      cancelable: true,
      ...init,
    })
    target.dispatchEvent(event)
    return event
  }
  const up = (name: string) =>
    document.body.dispatchEvent(new KeyboardEvent('keyup', { key: name, bubbles: true }))
  /** The actions invoked, each as its path and input. */
  const invoked = () => world.world.invoked
  const paths = () => invoked().map(([path]) => path)
  const steps = (name: 'xy' | 'z') =>
    wrapper.get(`[data-steps="${name}"]`).getComponent(ToggleGroup)
  const refusal = () => wrapper.find('[role="alert"]')
  return { ...world, pinia, wrapper, way, press, lift, down, up, invoked, paths, steps, refusal }
}

const moveBy = (dx: number, dy: number, dz: number) => ['/stage/move_by', { dx, dy, dz }]
const jog = (axis: string, speed: number) => ['/stage/jog', { axis, speed, hold_ms: JOG_HOLD_MS }]
const STOP = ['/stage/stop_jog', null]

describe('the step pad', () => {
  it('shows a button each way, named, and the steps, 100 µm and 5 µm chosen first', () => {
    const p = pad()
    const named = p.wrapper.findAll('[data-way]').map((b) => b.attributes('aria-label'))
    expect(named).toEqual(['+y', '−x', '+x', '−y', '+z', '−z'])
    expect(p.steps('xy').props('modelValue')).toBe('100')
    expect(
      p
        .steps('xy')
        .props('options')
        .map((o: { value: string }) => o.value),
    ).toEqual(['1', '10', '100', '1000'])
    expect(p.steps('z').props('modelValue')).toBe('5')
    expect(
      p
        .steps('z')
        .props('options')
        .map((o: { value: string }) => o.value),
    ).toEqual(['0.5', '5', '50'])
    expect(p.wrapper.get('fieldset').attributes('aria-describedby')).toBe(
      p.wrapper.get('.hint').attributes('id'),
    )
    p.wrapper.unmount()
  })

  it('steps by the step chosen, along its axis and its way, when pressed and let go', async () => {
    const p = pad()
    p.press('x+')
    await vi.advanceTimersByTimeAsync(HOLD_MS - 1)
    p.lift()
    await vi.advanceTimersByTimeAsync(HOLD_MS * 4)
    p.steps('xy').vm.$emit('update:modelValue', '1000')
    await flushPromises()
    p.press('y-')
    p.lift()
    p.press('y+')
    p.lift()
    p.steps('z').vm.$emit('update:modelValue', '0.5')
    await flushPromises()
    p.press('z+')
    p.lift()
    p.press('z-')
    p.lift()
    p.press('x-')
    p.lift()
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([
      moveBy(100, 0, 0),
      moveBy(0, -1_000, 0),
      moveBy(0, 1_000, 0),
      moveBy(0, 0, 0.5),
      moveBy(0, 0, -0.5),
      moveBy(-1_000, 0, 0),
    ])
    p.wrapper.unmount()
  })

  it('takes a press of the main button alone', async () => {
    const p = pad()
    for (const button of [1, 2]) {
      p.way('x+').element.dispatchEvent(
        new PointerEvent('pointerdown', { bubbles: true, button, pointerId: 1 }),
      )
      await vi.advanceTimersByTimeAsync(HOLD_MS * 2)
      p.lift()
    }
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([])
    p.wrapper.unmount()
  })

  it("steps when a button is pressed by Enter or Space, and not again for a pointer's click", async () => {
    const p = pad()
    await p.way('x-').trigger('click')
    p.press('x+')
    p.lift()
    p.way('x+').element.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }))
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([moveBy(-100, 0, 0), moveBy(100, 0, 0)])
    p.wrapper.unmount()
  })

  it('held, jogs at the speed, asked for again while held, and stops when let go; never steps', async () => {
    const p = pad()
    p.press('x+')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    expect(p.invoked()).toEqual([jog('x', 5_000)])
    await vi.advanceTimersByTimeAsync(RENEW_MS * 3)
    expect(p.invoked()).toEqual(Array(4).fill(jog('x', 5_000)))
    p.lift()
    await vi.advanceTimersByTimeAsync(RENEW_MS * 5)
    expect(p.invoked()).toEqual([...Array(4).fill(jog('x', 5_000)), STOP])
    p.wrapper.unmount()
  })

  it("jogs at the stage's speed held to the axis's fastest, below zero going back", async () => {
    const fast = pad({ speed: 50_000 })
    fast.press('x-')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    fast.lift()
    await vi.advanceTimersByTimeAsync(0)
    expect(fast.invoked()).toEqual([jog('x', -20_000), STOP])
    fast.wrapper.unmount()

    const slow = pad({ speed: 5_000 })
    slow.press('z-')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    slow.lift()
    slow.press('y+')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    slow.lift()
    await vi.advanceTimersByTimeAsync(0)
    expect(slow.invoked()).toEqual([jog('z', -2_000), STOP, jog('y', 5_000), STOP])
    slow.wrapper.unmount()
  })

  it('keeps the speed a jog began with until it is let go', async () => {
    const p = pad()
    p.press('x+')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    await p.wrapper.setProps({ speed: 8_000 })
    await vi.advanceTimersByTimeAsync(RENEW_MS)
    p.lift()
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([jog('x', 5_000), jog('x', 5_000), STOP])
    p.wrapper.unmount()
  })

  it('asks for no renewal while a jog is unanswered, and stops only once it is answered', async () => {
    const p = pad()
    p.world.holding = true
    p.press('x+')
    await vi.advanceTimersByTimeAsync(HOLD_MS + RENEW_MS * 3)
    expect(p.paths()).toEqual(['/stage/jog'])
    p.lift()
    await vi.advanceTimersByTimeAsync(RENEW_MS)
    expect(p.paths(), 'the stop waits').toEqual(['/stage/jog'])
    p.release()
    await vi.advanceTimersByTimeAsync(0)
    expect(p.paths()).toEqual(['/stage/jog', '/stage/stop_jog'])
    p.wrapper.unmount()
  })
})

describe("the stage's keys", () => {
  it('step x and y by the arrows and z by Page Up and Down, taking the key', async () => {
    const p = pad()
    for (const key of ['ArrowRight', 'ArrowUp', 'ArrowLeft', 'ArrowDown', 'PageUp', 'PageDown']) {
      expect(p.down(key).defaultPrevented, key).toBe(true)
      p.up(key)
    }
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([
      moveBy(100, 0, 0),
      moveBy(0, 100, 0),
      moveBy(-100, 0, 0),
      moveBy(0, -100, 0),
      moveBy(0, 0, 5),
      moveBy(0, 0, -5),
    ])
    p.wrapper.unmount()
  })

  it("held, jog until let go, the key's repeats asking nothing more", async () => {
    const p = pad()
    p.down('ArrowLeft')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    for (let n = 0; n < 10; n++)
      expect(p.down('ArrowLeft', { repeat: true }).defaultPrevented).toBe(true)
    await vi.advanceTimersByTimeAsync(RENEW_MS)
    p.up('ArrowLeft')
    await vi.advanceTimersByTimeAsync(RENEW_MS * 3)
    expect(p.invoked()).toEqual([jog('x', -5_000), jog('x', -5_000), STOP])
    p.wrapper.unmount()
  })

  it('let one press be at a time: another key or button, while one is held, asks nothing', async () => {
    const p = pad()
    p.down('ArrowRight')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    expect(p.down('ArrowUp').defaultPrevented).toBe(true)
    p.up('ArrowUp')
    p.press('z+', 2)
    p.lift(2)
    p.lift(1)
    // A button's Enter, too.
    await p.way('y-').trigger('click')
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([jog('x', 5_000)])
    p.up('ArrowRight')
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([jog('x', 5_000), STOP])
    p.wrapper.unmount()
  })

  it('are let be in a field, and when something else took them', async () => {
    const p = pad()
    const input = document.createElement('input')
    document.body.append(input)
    expect(p.down('ArrowLeft', {}, input).defaultPrevented).toBe(false)
    const taken = document.createElement('div')
    document.body.append(taken)
    taken.addEventListener('keydown', (e) => e.preventDefault())
    p.down('ArrowRight', {}, taken)
    await vi.advanceTimersByTimeAsync(HOLD_MS * 2)
    p.up('ArrowLeft')
    p.up('ArrowRight')
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([])
    p.wrapper.unmount()
  })

  it('held on after their press was lost, begin none until pressed again', async () => {
    const p = pad()
    p.down('ArrowRight')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    p.down('Escape')
    window.dispatchEvent(new Event('blur'))
    for (let n = 0; n < 10; n++) {
      expect(p.down('ArrowRight', { repeat: true }).defaultPrevented).toBe(true)
      await vi.advanceTimersByTimeAsync(RENEW_MS)
    }
    p.up('ArrowRight')
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([jog('x', 5_000), STOP])
    p.down('ArrowRight')
    p.up('ArrowRight')
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([jog('x', 5_000), STOP, moveBy(100, 0, 0)])
    p.wrapper.unmount()
  })

  it('leave Escape to Halt, dropping the press: a jog stops, and nothing steps', async () => {
    const p = pad()
    p.down('ArrowRight')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    expect(p.down('Escape').defaultPrevented, "Halt's to take").toBe(false)
    p.up('ArrowRight')
    p.down('ArrowUp')
    p.down('Escape')
    p.up('ArrowUp')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    expect(p.invoked()).toEqual([jog('x', 5_000), STOP])
    p.wrapper.unmount()
  })
})

describe('a press lost', () => {
  const hide = () => {
    Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true })
    document.dispatchEvent(new Event('visibilitychange'))
  }
  const LOSSES: [string, (p: ReturnType<typeof pad>) => unknown][] = [
    ["the window's focus gone", () => window.dispatchEvent(new Event('blur'))],
    ['the page hidden', hide],
    ['the page left', () => window.dispatchEvent(new Event('pagehide'))],
    ['the pointer cancelled', () => window.dispatchEvent(new PointerEvent('pointercancel'))],
    ['the pad gone', (p) => p.wrapper.unmount()],
  ]
  afterEach(() => {
    Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true })
  })

  it.each(LOSSES)('stops its jog, and asks nothing on release: %s', async (_, lose) => {
    const p = pad()
    p.press('y+')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    lose(p)
    await vi.advanceTimersByTimeAsync(RENEW_MS * 3)
    p.lift()
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([jog('y', 5_000), STOP])
    if (!p.wrapper.vm.$.isUnmounted) p.wrapper.unmount()
  })

  it.each(LOSSES)('before it is held, asks nothing at all: %s', async (_, lose) => {
    const p = pad()
    p.press('y+')
    lose(p)
    await vi.advanceTimersByTimeAsync(HOLD_MS * 2)
    p.lift()
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([])
    if (!p.wrapper.vm.$.isUnmounted) p.wrapper.unmount()
  })

  it('but not the page shown again', async () => {
    const p = pad()
    p.press('y+')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    document.dispatchEvent(new Event('visibilitychange'))
    p.lift()
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([jog('y', 5_000), STOP])
    p.wrapper.unmount()
  })
})

describe('the pad disabled', () => {
  it('lets its buttons and keys be', async () => {
    const p = pad({ disabled: true })
    expect(
      p.wrapper.findAll('[data-way]').every((b) => b.attributes('disabled') !== undefined),
    ).toBe(true)
    p.press('x+')
    p.down('ArrowRight')
    await p.way('x-').trigger('click')
    await vi.advanceTimersByTimeAsync(HOLD_MS * 2)
    p.lift()
    p.up('ArrowRight')
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([])
    p.wrapper.unmount()
  })

  it('while a jog is held, stops it', async () => {
    const p = pad()
    p.down('PageUp')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    await p.wrapper.setProps({ disabled: true })
    await vi.advanceTimersByTimeAsync(RENEW_MS * 3)
    p.up('PageUp')
    await p.wrapper.setProps({ disabled: false })
    await vi.advanceTimersByTimeAsync(0)
    expect(p.invoked()).toEqual([jog('z', 2_000), STOP])
    p.wrapper.unmount()
  })
})

describe('a refusal', () => {
  it("says why a step or a jog was refused, in the server's words, until the next press", async () => {
    const p = pad()
    p.world.refusing['/stage/move_by'] = 'busy: the stage is moving'
    p.press('x+')
    p.lift()
    await vi.advanceTimersByTimeAsync(0)
    expect(p.refusal().text()).toBe('refused: busy: the stage is moving')
    p.press('x+')
    await vi.advanceTimersByTimeAsync(0)
    expect(p.refusal().exists()).toBe(false)
    p.world.refusing['/stage/jog'] = 'busy: Scan is using the stage'
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    expect(p.refusal().text()).toBe('refused: busy: Scan is using the stage')
    p.lift()
    await vi.advanceTimersByTimeAsync(0)
    p.wrapper.unmount()
  })

  it('of a stop, is a notice', async () => {
    const p = pad()
    p.world.refusing['/stage/stop_jog'] = 'hardware: the stage did not answer'
    p.press('x+')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    p.lift()
    await vi.advanceTimersByTimeAsync(0)
    expect(useNotices(p.pinia).open.map((n) => n.text)).toEqual([
      'hardware: the stage did not answer',
    ])
    p.wrapper.unmount()
  })
})

describe("the pad with a calibration's matrix", () => {
  /** A camera turned by 0.6°, as the simulator's is, and one turned by 90°. */
  const turned = calibrationFor('20x', 0.1193).geometry.camera_to_stage
  const quarter = [
    [0, -0.1193],
    [0.1193, 0],
  ]
  const [cos, sin] = [Math.cos((0.6 * Math.PI) / 180), Math.sin((0.6 * Math.PI) / 180)]

  it("names x's and y's ways as the image shows them, and z's as they are", () => {
    const p = pad({ matrix: turned })
    const names = ['x-', 'x+', 'y+', 'y-', 'z+', 'z-'].map((n) => p.way(n).attributes('aria-label'))
    expect(names).toEqual(['left', 'right', 'up', 'down', '+z', '−z'])
    expect(p.wrapper.get('.hint').text()).toBe('as the image shows')
    p.wrapper.unmount()
  })

  it("steps along the image's way exactly, by its buttons and the arrows, and z as it is", async () => {
    const p = pad({ matrix: turned })
    const last = () => p.invoked().at(-1)![1] as { dx: number; dy: number; dz: number }
    p.press('x+')
    p.lift()
    await flushPromises()
    expect(last().dx).toBeCloseTo(100 * cos, 9)
    expect(last().dy).toBeCloseTo(100 * sin, 9)
    // Up in the image is its rows' other way, the stage's −y.
    p.down('ArrowUp')
    p.up('ArrowUp')
    await flushPromises()
    expect(last().dx).toBeCloseTo(100 * sin, 9)
    expect(last().dy).toBeCloseTo(-100 * cos, 9)
    p.down('PageUp')
    p.up('PageUp')
    await flushPromises()
    expect(p.invoked().at(-1)).toEqual(moveBy(0, 0, 5))
    expect(p.paths()).toEqual(['/stage/move_by', '/stage/move_by', '/stage/move_by'])
    p.wrapper.unmount()
  })

  it("jogs along the stage's axis nearest the image's way, at that axis's speed", async () => {
    const p = pad({ matrix: turned, speed: 5_000 })
    p.down('ArrowUp')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    expect(p.invoked()).toEqual([jog('y', -5_000)])
    p.up('ArrowUp')
    await flushPromises()
    await p.wrapper.setProps({ matrix: quarter })
    // Turned by 90°, the image's right is the stage's +y, whose fastest is less here.
    const caps = structuredClone(STAGE)
    caps.axes[1]!.max_speed = 3_000
    await p.wrapper.setProps({ caps: caps as Capabilities })
    p.press('x+')
    await vi.advanceTimersByTimeAsync(HOLD_MS)
    expect(p.invoked().at(-1)).toEqual(jog('y', 3_000))
    p.lift()
    await flushPromises()
    p.wrapper.unmount()
  })
})
