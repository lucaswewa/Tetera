// The Scan tab (P4.07a): its form placed where the stage is, each pattern's fields, held to the
// stage's travel and the camera's exposures; *Here*; the plan's line, its tiles or planes and its
// time, or why not; the plan asked again as anything it is made from changes, and as the tab is
// come back to, and never while a field is refused.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, type Pinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { calibrationFor, CONFIGURED, OBJECTIVES } from '../../../test/camera'
import { planOf, scanWorld } from '../../../test/scan'
import Button from '../../ui/Button.vue'
import NumberField from '../../ui/NumberField.vue'
import Switch from '../../ui/Switch.vue'
import ToggleGroup from '../../ui/ToggleGroup.vue'
import PlanView from './PlanView.vue'
import ScanTab from './ScanTab.vue'
import { AFTER } from './store'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        tabs: { scan: { title: 'Scan' } },
        scan: {
          waiting: 'waiting',
          range: '{min} to {max}',
          here: 'Here',
          liveNow: '{ms} ms now',
          asking: 'asking',
          unsettled: 'a field is refused',
          refused: 'no: {why}',
          tiles: 'one tile | {n} tiles {across} by {down}',
          planesPlanned: 'one plane | {n} planes',
          takes: '{what} in {time}',
          holds: '{what} in {time}, {size}',
          warnings: {
            objective: 'none fitted, see the',
            control: 'Control tab',
            nominal: '{objective} is nominal',
            disk: 'needs {needs}, {free} free',
          },
        },
        controls: {
          refused: { below: 'below {min}', above: 'above {max}', notWhole: 'not whole' },
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

type World = ReturnType<typeof scanWorld>

/** The tab over a server by hand, `world`'s, its sockets open and its first plan made. */
async function tab(world: World = scanWorld(), pinia: Pinia = createPinia()) {
  const shown = mount(ScanTab, {
    global: { plugins: [strings(), pinia], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  for (const thing of ['stage', 'camera', 'objective']) world.fake.last(thing).open()
  await vi.advanceTimersByTimeAsync(AFTER)
  const field = (name: string) => shown.get(`[data-field="${name}"]`)
  const fields = () => shown.findAll('[data-field]').map((f) => f.attributes('data-field'))
  const number = (name: string) => field(name).getComponent(NumberField)
  /** Types `text` into field `name`, and commits it with Enter. */
  const type = async (name: string, text: string) => {
    const input = number(name).get('input')
    await input.setValue(text)
    await input.trigger('keydown', { key: 'Enter' })
  }
  const choose = async (name: string, value: string) => {
    field(name).getComponent(ToggleGroup).vm.$emit('update:modelValue', value)
    await flushPromises()
  }
  /** Presses *Here* in the places marked `[where]`. */
  const here = (where: string) => shown.get(`[${where}]`).getComponent(Button).trigger('click')
  const plan = () => shown.get('[data-plan]')
  const settled = () => vi.advanceTimersByTimeAsync(AFTER)
  const last = () => world.planned.at(-1)!
  return { ...world, shown, pinia, field, fields, number, type, choose, here, plan, settled, last }
}

describe('the Scan tab', () => {
  it('waits for where the stage is, then starts there, and plans one tile', async () => {
    const world = scanWorld()
    const shown = mount(ScanTab, {
      global: { plugins: [strings(), createPinia()], provide: world.provide },
      attachTo: document.body,
    })
    expect(shown.text()).toContain('waiting')
    expect(shown.get('[data-plan]').attributes('data-plan')).toBe('waiting')
    shown.unmount()
    const { number, plan, planned } = await tab(world)
    expect(number('area.x0').props('modelValue')).toBe(2_000)
    expect(number('area.y1').props('modelValue')).toBe(2_000)
    expect(plan().attributes()).toMatchObject({
      'data-plan': 'planned',
      role: 'status',
      'aria-busy': 'false',
    })
    expect(plan().text()).toBe('one tile in 1 s, 1.06 MiB')
    expect(planned).toHaveLength(1)
  })

  it("shows each pattern's own fields, and keeps what was typed in another", async () => {
    const { fields, choose, type, number } = await tab()
    const every = ['settle', 'exposure']
    const where = ['straighten', 'project', 'name']
    const corners = ['area.x0', 'area.y0', 'area.x1', 'area.y1']
    expect(fields()).toEqual(['pattern', ...corners, 'overlap', 'autofocus', ...every, ...where])
    await choose('autofocus', 'every')
    expect(fields()).toEqual([
      'pattern',
      ...corners,
      'overlap',
      'autofocus',
      'every',
      ...every,
      ...where,
    ])
    await type('area.x1', '2500')
    await choose('pattern', 'z_range')
    expect(fields()).toEqual([
      'pattern',
      'range.from',
      'range.to',
      'range.step',
      ...every,
      ...where,
    ])
    await choose('pattern', 'z_around')
    await choose('exposure', 'own')
    expect(fields()).toEqual([
      'pattern',
      'around.planes',
      'around.step',
      ...every,
      'exposureMs',
      ...where,
    ])
    await choose('pattern', 'snake')
    expect(number('area.x1').props('modelValue')).toBe(2_500)
  })

  it("holds each field to the stage's travel, the camera's exposures, and whole counts", async () => {
    const { number, field, choose } = await tab()
    const range = (name: string) => {
      const { min, max, whole } = number(name).props()
      return [min, max, whole]
    }
    expect(range('area.x0')).toEqual([0, 100_000, false])
    expect(range('area.x1')).toEqual([0, 100_000, false])
    expect(range('area.y0')).toEqual([0, 75_000, false])
    expect(range('area.y1')).toEqual([0, 75_000, false])
    expect(field('area.y1').text()).toContain('0 to 75000')
    expect(range('overlap')).toEqual([0, 50, false])
    expect(range('settle')).toEqual([0, 60_000, false])
    await choose('autofocus', 'every')
    expect(range('every')).toEqual([1, 100_000, true])
    await choose('exposure', 'own')
    expect(range('exposureMs')).toEqual([0.1, 10_000, false])
    await choose('pattern', 'z_range')
    expect(range('range.from')).toEqual([0, 10_000, false])
    expect(range('range.to')).toEqual([0, 10_000, false])
    expect(range('range.step')).toEqual([0.1, 10_000, false])
    await choose('pattern', 'z_around')
    expect(range('around.planes')).toEqual([1, 100_000, true])
    expect(range('around.step')).toEqual([0.1, 10_000, false])
  })

  it('takes a corner, or an end, from where the stage is now', async () => {
    const { here, tell, last, settled, choose } = await tab()
    tell('stage', 'position', { x: 2_400.0625, y: 2_300, z: 1_010.02 })
    await flushPromises()
    await here('data-corner="1"')
    await settled()
    expect(last().pattern).toMatchObject({ x0: 2_000, y0: 2_000, x1: 2_400.1, y1: 2_300 })
    await here('data-corner="0"')
    await settled()
    expect(last().pattern).toMatchObject({ x0: 2_400.1, y0: 2_300, x1: 2_400.1, y1: 2_300 })
    await choose('pattern', 'z_range')
    await here('data-end="from"')
    await settled()
    expect(last().pattern).toMatchObject({ from: 1_010, to: 1_012 })
    await here('data-end="to"')
    await settled()
    expect(last().pattern).toMatchObject({ from: 1_010, to: 1_010 })
  })

  it('takes a refused corner from where the stage is, though it is the place it held', async () => {
    const { type, here, number, plan, settled } = await tab()
    await type('area.x0', '-5')
    expect(plan().attributes('data-plan')).toBe('unsettled')
    await here('data-corner="0"')
    await settled()
    expect(number('area.x0').get('input').element.value).toBe('2000')
    expect(plan().attributes('data-plan')).toBe('planned')
  })

  it("says its tiles and how they lie, or its planes, and its time; the last one's while asking", async () => {
    const world = scanWorld()
    world.world.plan = (request) =>
      request.pattern.kind === 'snake'
        ? planOf(request.pattern, [3, 2], 200)
        : planOf(request.pattern, [1, 21], 7_500)
    const { plan, choose, settled } = await tab(world)
    expect(plan().text()).toBe('6 tiles 3 by 2 in 3 min 20 s, 6.35 MiB')
    await choose('pattern', 'z_range')
    expect(plan().attributes()).toMatchObject({ 'data-plan': 'asking', 'aria-busy': 'true' })
    expect(plan().text()).toBe('6 tiles 3 by 2 in 3 min 20 s, 6.35 MiB')
    await settled()
    expect(plan().text()).toBe('21 planes in 2 h 5 min, 22.2 MiB')
  })

  it('says why the server refused it, in its words, and draws nothing', async () => {
    const world = scanWorld()
    world.world.plan = () => 'a scan needs an objective fitted'
    const { plan, shown } = await tab(world)
    expect(plan().attributes('data-plan')).toBe('refused')
    expect(plan().text()).toBe('no: a scan needs an objective fitted')
    expect(shown.findComponent(PlanView).exists()).toBe(false)
  })

  it('draws the plan, the last one muted until the next, and the stage as it moves', async () => {
    const world = scanWorld()
    world.world.plan = (request) =>
      planOf(request.pattern, request.pattern.kind === 'snake' ? [3, 2] : [1, 21], 10)
    const { shown, choose, settled, type, tell } = await tab(world)
    const drawn = () => shown.getComponent(PlanView).props()
    expect(drawn()).toMatchObject({ plan: { grid: [3, 2] }, stale: false, at: { x: 2_000 } })
    await choose('pattern', 'z_range')
    expect(drawn()).toMatchObject({ plan: { grid: [3, 2] }, stale: true })
    await settled()
    expect(drawn()).toMatchObject({ plan: { grid: [1, 21] }, stale: false })
    await type('settle', '-1')
    expect(drawn()).toMatchObject({ plan: { grid: [1, 21] }, stale: true })
    tell('stage', 'position', { x: 2_000, y: 2_000, z: 1_005 })
    await flushPromises()
    expect(drawn().at.z).toBe(1_005)
  })

  it('asks nothing while a field is refused, and again once it is right, or gone', async () => {
    const { type, plan, planned, settled, choose, last } = await tab()
    await type('overlap', '60')
    await settled()
    expect(plan().attributes('data-plan')).toBe('unsettled')
    expect(plan().text()).toBe('a field is refused')
    expect(planned).toHaveLength(1)
    await type('overlap', '20')
    await settled()
    expect(last().pattern).toMatchObject({ overlap: 0.2 })
    await choose('autofocus', 'every')
    await settled()
    const before = planned.length
    await type('every', '2.5')
    await settled()
    expect([plan().attributes('data-plan'), planned.length]).toEqual(['unsettled', before])
    // The field refused is taken down with its choice.
    await choose('autofocus', 'never')
    await settled()
    expect(plan().attributes('data-plan')).toBe('planned')
    expect(last().autofocus).toEqual({ at: 'never' })
  })

  it("starts the scan's own exposure from the live view's, which it says is taken otherwise", async () => {
    const { field, choose, settled, last, number, tell } = await tab()
    expect(field('exposure').text()).toContain('10 ms now')
    tell('camera', 'configured', { ...CONFIGURED, exposure: 25 })
    await flushPromises()
    expect(field('exposure').text()).toContain('25 ms now')
    await choose('exposure', 'own')
    await settled()
    expect(field('exposure').text()).not.toContain('now')
    expect(number('exposureMs').props('modelValue')).toBe(25)
    expect(last()).toMatchObject({ exposure_ms: 25 })
    await choose('exposure', 'live')
    await settled()
    expect(last()).not.toHaveProperty('exposure_ms')
  })

  it('plans its tiles straightened once the switch is on', async () => {
    const { field, settled, last } = await tab()
    const turn = async () => {
      field('straighten').getComponent(Switch).get('button').trigger('click')
      await settled()
    }
    expect(field('straighten').text()).toContain('straightenHint')
    expect(last()).not.toHaveProperty('straighten')
    await turn()
    expect(last()).toMatchObject({ straighten: true })
    await turn()
    expect(last()).not.toHaveProperty('straighten')
  })

  it('warns of each thing that may spoil it while it may, and only then', async () => {
    const world = scanWorld()
    const { shown, choose, tell, settled } = await tab(world)
    const warned = () =>
      shown.findAll('[data-warning]').map((w) => [w.attributes('data-warning'), w.text()])
    const nominal = ['nominal', '20x is nominal']
    expect(shown.get('[data-warnings]').attributes('role')).toBe('status')
    expect(warned()).toEqual([nominal])
    // A z pattern's planes share no edges.
    await choose('pattern', 'z_range')
    expect(warned()).toEqual([])
    await choose('pattern', 'snake')
    // The data's disk fuller than one tile needs, the scratch folder's as empty as it was.
    world.world.disks = world.world.disks.map((d) =>
      d.role === 'data' ? { ...d, free: 2 ** 20 } : d,
    )
    await vi.advanceTimersByTimeAsync(10_000)
    expect(warned()).toEqual([nominal, ['disk', 'needs 1.06 MiB, 1.00 MiB free']])
    // Measured: a minute's read later, as no job of the tab's says so.
    world.world.calibration = calibrationFor('20x', 0.12)
    await vi.advanceTimersByTimeAsync(60_000)
    expect(warned().map(([about]) => about)).toEqual(['disk'])
    world.world.disks = world.world.disks.map((d) => ({ ...d, free: 2 ** 30 }))
    await vi.advanceTimersByTimeAsync(10_000)
    expect(warned()).toEqual([])
    world.world.plan = () => 'a scan needs an objective fitted'
    tell('objective', 'current', null)
    await settled()
    await flushPromises()
    expect(warned()).toEqual([['objective', 'none fitted, see the Control tab']])
    expect(shown.get('[data-warning="objective"] a').attributes('href')).toBe('#/control')
  })

  it.each([
    [
      'the stage moves',
      ({ tell }: World) => tell('stage', 'position', { x: 2_100, y: 2_000, z: 1_002 }),
    ],
    [
      'the objective is changed',
      ({ tell }: World) => tell('objective', 'current', OBJECTIVES['10x']),
    ],
    ['the objective is taken off', ({ tell }: World) => tell('objective', 'current', null)],
    [
      "the live view's exposure is changed",
      ({ tell }: World) => tell('camera', 'configured', { ...CONFIGURED, exposure: 40 }),
    ],
    [
      'the pixel size is calibrated',
      ({ world }: World) => {
        world.calibration = calibrationFor('20x', 0.12)
        return vi.advanceTimersByTimeAsync(60_000)
      },
    ],
    [
      'the server is back',
      async ({ state }: World) => {
        state.value = 'lost'
        await vi.advanceTimersByTimeAsync(AFTER)
        state.value = 'online'
      },
    ],
  ])('asks again as %s', async (_, change) => {
    const world = scanWorld()
    const { planned, settled } = await tab(world)
    await vi.advanceTimersByTimeAsync(10 * AFTER)
    expect(planned).toHaveLength(1)
    await change(world)
    await flushPromises()
    await settled()
    expect(planned.length).toBeGreaterThan(1)
  })

  it('left, asks no more; come back to, shows its form as it was and asks at once', async () => {
    const world = scanWorld()
    const { shown, pinia, type } = await tab(world)
    const back = async () => {
      const again = mount(ScanTab, {
        global: { plugins: [strings(), pinia], provide: world.provide },
        attachTo: document.body,
      })
      await flushPromises()
      return again
    }
    // Left with a change waiting to be asked about.
    await type('area.x1', '2500')
    shown.unmount()
    await vi.advanceTimersByTimeAsync(10 * AFTER)
    expect(world.planned).toHaveLength(1)
    world.world.plan = (request) => planOf(request.pattern, [5, 1], 4)
    const second = await back()
    expect(world.planned).toHaveLength(2)
    expect(world.planned[1]).toMatchObject({ pattern: { x1: 2_500 }, settle_ms: 50 })
    expect(second.get('[data-plan]').text()).toBe('5 tiles 5 by 1 in 4 s, 5.29 MiB')
    // Left with a field refused, which is as it was before once come back to.
    const typed = async (on: typeof second, name: string, text: string) => {
      const input = on.get(`[data-field="${name}"] input`)
      await input.setValue(text)
      await input.trigger('keydown', { key: 'Enter' })
    }
    await typed(second, 'settle', '-1')
    expect(second.get('[data-plan]').attributes('data-plan')).toBe('unsettled')
    second.unmount()
    const third = await back()
    expect(third.get('[data-plan]').attributes('data-plan')).toBe('planned')
    expect(world.planned.at(-1)).toMatchObject({ settle_ms: 50 })
    // And the next change is followed.
    await typed(third, 'overlap', '30')
    await vi.advanceTimersByTimeAsync(AFTER)
    expect(world.planned.at(-1)).toMatchObject({ pattern: { overlap: 0.3 } })
  })
})
