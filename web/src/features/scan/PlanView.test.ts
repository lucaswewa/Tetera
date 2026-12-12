// The plan, drawn (P4.07a′): an area's map, its tiles and their way, the first marked, the travel
// and the stage; the whole travel beside it; a z pattern's ruler, with the stage on it or beyond;
// what it covers in numbers, to the stage's resolution; and muted once the form has changed.
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import { planOf } from '../../../test/scan'
import { STAGE, START } from '../../../test/stage'
import type { Capabilities, Position } from '../../api/stage'
import { MOST_OUTLINED, routePath, tilesPath } from './map'
import type { Plan } from './form'
import PlanView from './PlanView.vue'

const i18n = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        scan: {
          map: {
            label: 'map of one | map of {n}',
            travel: 'travel',
            span: '{from} to {to}',
            size: '{width} by {height}',
            at: 'at {at}',
            facts: { x: 'x', y: 'y', z: 'z', tile: 'tile', stage: 'stage' },
          },
          ruler: {
            label: 'ruler of one | ruler of {n}',
            z: '{z}',
            stage: { on: 'on {z}', above: 'above {z}', below: 'below {z}' },
          },
        },
      },
    },
  })

const AREA = { kind: 'snake', x0: 2_000, y0: 2_000, x1: 2_200, y1: 2_060, overlap: 0.1 } as const
const RANGE = { kind: 'z_range', from: 1_002, to: 1_012, step: 1 } as const

function view(plan: Plan, at: Position = { ...START }) {
  const shown = mount(PlanView, {
    global: { plugins: [i18n()] },
    props: { plan, at, caps: STAGE as Capabilities, stale: false },
  })
  const facts = () =>
    Object.fromEntries(
      shown.findAll('[data-fact]').map((f) => [f.attributes('data-fact'), f.get('dd').text()]),
    )
  return { shown, facts }
}

describe("an area's plan", () => {
  it('is a map of its tiles and their way, the first marked, with the travel’s edge', () => {
    const plan = planOf(AREA, [3, 2], 10)
    const { shown } = view(plan)
    const map = shown.get('[data-map]')
    expect(map.attributes('aria-label')).toBe('map of 6')
    expect(map.get('[data-tiles]').attributes('d')).toBe(tilesPath(plan))
    expect(map.get('[data-route]').attributes('d')).toBe(routePath(plan))
    expect(map.get('.first').attributes('d')).toBe('M2000 2000h0')
    expect(map.get('.travel').attributes()).toMatchObject({
      x: '0',
      y: '0',
      width: '100000',
      height: '75000',
    })
    expect(shown.find('[data-ruler]').exists()).toBe(false)
  })

  it('is fitted with room for the field of a stage at its corner', () => {
    const { shown } = view(planOf(AREA, [3, 2], 10))
    const [x, y, width, height] = shown
      .get('[data-map]')
      .attributes('viewBox')!
      .split(' ')
      .map(Number) as [number, number, number, number]
    // The plan's corner is 1945.28, 1963.52; half a field beyond it.
    expect(x).toBeLessThan(1_945.28 - 54.72)
    expect(y).toBeLessThan(1_963.52 - 36.48)
    expect(x + width).toBeGreaterThan(2_254.72 + 54.72)
    expect(y + height).toBeGreaterThan(2_096.48 + 36.48)
  })

  it('has the stage and its field where the stage is, as it moves', async () => {
    const { shown, facts } = view(planOf(AREA, [3, 2], 10))
    const stage = shown.get('[data-stage]')
    expect(stage.attributes('transform')).toBe('translate(2000 2000)')
    expect(stage.get('rect').attributes()).toMatchObject({
      x: '-54.72',
      y: '-36.48',
      width: '109.44',
      height: '72.96',
    })
    await shown.setProps({ at: { x: 2_100, y: 2_050, z: 1_002 } })
    expect(stage.attributes('transform')).toBe('translate(2100 2050)')
    expect(shown.get('[data-travel] .stage').attributes('d')).toBe('M2100 2050h0')
    expect(facts()['stage']).toBe('at 2100.0, 2050.0')
  })

  it('is seen in the whole travel, with a mark at its middle however small it is', () => {
    const { shown } = view(planOf(AREA, [3, 2], 10))
    const travel = shown.get('[data-travel]')
    expect(travel.attributes()).toMatchObject({ viewBox: '0 0 100000 75000', role: 'img' })
    const [x, y] = /^M([\d.]+) ([\d.]+)h0$/
      .exec(travel.get('path.plan').attributes('d')!)!
      .slice(1)
      .map(Number) as [number, number]
    expect(x).toBeCloseTo(2_100)
    expect(y).toBeCloseTo(2_030)
    expect(Number(travel.get('rect.plan').attributes('width'))).toBeCloseTo(309.44)
  })

  it('says what it covers, its fields’ edges included, and a tile’s size', () => {
    expect(view(planOf(AREA, [3, 2], 10)).facts()).toEqual({
      x: '1945.3 to 2254.7',
      y: '1963.5 to 2096.5',
      tile: '109.4 by 73.0',
      stage: 'at 2000.0, 2000.0',
    })
  })

  it('is its area only, of more tiles than can be told apart', () => {
    expect(MOST_OUTLINED).toBe(5_000)
    const { shown } = view(planOf(AREA, [100, 50], 10))
    expect(shown.get('[data-tiles]').classes()).toContain('outlined')
    expect(shown.find('[data-route]').exists()).toBe(true)
    const more = view(planOf(AREA, [73, 69], 10)).shown
    expect(more.get('[data-tiles]').classes()).not.toContain('outlined')
    expect(more.find('[data-route]').exists()).toBe(false)
    expect(more.find('.first').exists()).toBe(true)
  })

  it('is muted once the form has changed', async () => {
    const { shown } = view(planOf(AREA, [3, 2], 10))
    expect(shown.find('.stale').exists()).toBe(false)
    await shown.setProps({ stale: true })
    expect(shown.get('.stale').find('[data-map]').exists()).toBe(true)
  })
})

describe("a z pattern's plan", () => {
  it('is a ruler of its planes, its ends named, and no map', () => {
    const { shown, facts } = view(planOf(RANGE, [1, 11], 5))
    const planes = shown.get('[data-planes]').attributes('d')!
    expect(planes.split(/(?=M)/)).toEqual(
      // Rising: the first at the foot.
      [1000, 900, 800, 700, 600, 500, 400, 300, 200, 100, 0].map((y) => `M0 ${y}H100`),
    )
    expect(shown.get('[data-ruler] svg').attributes('aria-label')).toBe('ruler of 11')
    expect(shown.findAll('.end').map((e) => e.text())).toEqual(['1012.0', '1002.0'])
    expect(shown.find('[data-map]').exists()).toBe(false)
    expect(shown.find('[data-travel]').exists()).toBe(false)
    expect(facts()).toEqual({ z: '1002.0 to 1012.0', stage: 'at 1002.0' })
  })

  it('is a ruler of planes about here too, with the stage in its middle', () => {
    const plan = planOf({ kind: 'z_around', planes: 5, step: 1 }, [1, 5], 5)
    const { shown, facts } = view(plan, { ...START, z: 1_004 })
    expect(shown.find('[data-map]').exists()).toBe(false)
    const stage = shown.get('[data-ruler] [data-stage]').element as HTMLElement
    expect(stage.style.insetBlockStart).toBe('50%')
    expect(facts()).toEqual({ z: '1002.0 to 1006.0', stage: 'at 1004.0' })
    // A lone one is at its z, not from it to itself.
    const lone = view(planOf({ kind: 'z_around', planes: 1, step: 1 }, [1, 1], 1))
    expect(lone.facts()).toEqual({ z: 'at 1002.0', stage: 'at 1002.0' })
  })

  it.each([
    [1_007, 'on', '50%', 'on 1007.0'],
    [1_012, 'on', '0%', 'on 1012.0'],
    [1_002, 'on', '100%', 'on 1002.0'],
    [1_020, 'above', '0%', 'above 1020.0'],
    [900, 'below', '100%', 'below 900.0'],
  ])('has a stage at %d µm %s it', (z, where, down, said) => {
    const { shown } = view(planOf(RANGE, [1, 11], 5), { ...START, z })
    const stage = shown.get('[data-ruler] [data-stage]')
    expect(stage.attributes('data-stage')).toBe(where)
    expect((stage.element as HTMLElement).style.insetBlockStart).toBe(down)
    expect(stage.text()).toBe(said)
  })
})
