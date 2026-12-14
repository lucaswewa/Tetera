// A depth map's profile charted (P4.10c‴): its runs and its dots, round numbers along both axes in
// µm, or along it in pixels; a sample chosen by the pointer or by the arrows as a slider's, marked
// and read out; its ends and their rise said; its samples in a table made only once it is opened;
// and a line across gaps alone said, not drawn.
import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import { PLOT, profileOf, SIZE, type Profile } from './profile'
import ProfileChart from './ProfileChart.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        surface: {
          um: '{um} µm',
          profile: {
            title: 'Its profile',
            along: 'Along the profile',
            unchosen: '{n} samples',
            at: '{along} along, at ({x}, {y}): {height}',
            gap: 'a gap',
            pixels: '{n} pixels',
            alongUm: 'Along, µm',
            alongPixels: 'Along, pixels',
            height: 'Height, µm',
            ends: 'From {first} to {last}: a rise of {rise}.',
            none: 'Gaps alone.',
            table: 'Its {n} samples',
          },
        },
      },
    },
  })

/** A row of 5, a pixel 2 µm: 10, 11, a gap, 13, 14 µm. */
const ROW = profileOf([10, 11, NaN, 13, 14.25], [5, 1], [2, 2], { from: [0, 0], to: [4, 0] })

let mounted: { unmount: () => void }[] = []
afterEach(() => {
  mounted.forEach((one) => one.unmount())
  mounted = []
})

/** The chart of `profile`, its chosen sample kept as a parent would. */
function chart(profile: Profile = ROW, known = true, chosen?: number) {
  const shown = mount(ProfileChart, {
    props: {
      profile,
      known,
      chosen,
      'onUpdate:chosen': (now: number | undefined) => shown.setProps({ chosen: now }),
    },
    global: { plugins: [strings()] },
    attachTo: document.body,
  })
  mounted.push(shown)
  return shown
}

describe('a profile’s chart', () => {
  it('draws its runs between the gaps, round numbers along its axes, in µm', () => {
    const shown = chart()
    expect(shown.get('figcaption').text()).toBe('Its profile')
    expect(shown.findAll('[data-run]')).toHaveLength(2)
    expect(shown.findAll('[data-dot]')).toEqual([])
    expect(shown.findAll('[data-along]').map((t) => t.text())).toEqual(['0', '2', '4', '6', '8'])
    expect(shown.findAll('[data-up] text').map((t) => t.text())).toEqual([
      '10',
      '11',
      '12',
      '13',
      '14',
    ])
    expect(shown.get('svg').attributes('viewBox')).toBe(`0 0 ${SIZE.width} ${SIZE.height}`)
    expect(shown.findAll('.unit').map((t) => t.text())).toEqual(['Along, µm', 'µm'])
    // A slider through its samples, none chosen yet.
    const slider = shown.get('[role="slider"]')
    expect(slider.attributes()).toMatchObject({
      'aria-label': 'Along the profile',
      'aria-valuemin': '1',
      'aria-valuemax': '5',
      'aria-valuenow': '1',
      'aria-valuetext': '5 samples',
      tabindex: '0',
    })
    expect(shown.find('[data-chosen]').exists()).toBe(false)
    expect(shown.get('[data-readout]').text()).toBe('')
  })

  it('draws a sample alone between gaps as a dot', () => {
    const alone = profileOf([1, NaN, 2], [3, 1], [1, 1], { from: [0, 0], to: [2, 0] })
    const shown = chart(alone)
    expect(shown.findAll('[data-run]')).toEqual([])
    expect(shown.findAll('[data-dot]')).toHaveLength(2)
  })

  it('says its ends and their rise, to the places the heights are said to', () => {
    expect(chart().get('[data-ends]').text()).toBe('From 10 µm to 14.25 µm: a rise of 4.25 µm.')
    // Near 1,000 µm, six figures are two places.
    const level = profileOf([1002.0531, 1001.8594], [2, 1], [1, 1], { from: [0, 0], to: [1, 0] })
    expect(chart(level).get('[data-ends]').text()).toBe(
      'From 1002.05 µm to 1001.86 µm: a rise of -0.19 µm.',
    )
    // Near 0.5, six places.
    const small = profileOf([0.5, 0.51234567], [2, 1], [1, 1], { from: [0, 0], to: [1, 0] })
    expect(chart(small).get('[data-ends]').text()).toBe(
      'From 0.5 µm to 0.512346 µm: a rise of 0.012346 µm.',
    )
    // Below 0 as above it; and to the places of the larger end.
    const below = profileOf([-1002.0531, -1001.8594], [2, 1], [1, 1], { from: [0, 0], to: [1, 0] })
    expect(chart(below).get('[data-ends]').text()).toBe(
      'From -1002.05 µm to -1001.86 µm: a rise of 0.19 µm.',
    )
    const across = profileOf([9.87654, 10.1234567], [2, 1], [1, 1], { from: [0, 0], to: [1, 0] })
    expect(chart(across).get('[data-ends]').text()).toBe(
      'From 9.87654 µm to 10.1235 µm: a rise of 0.2469 µm.',
    )
    // And of none at all, at 0.
    const zero = profileOf([0, 0], [2, 1], [1, 1], { from: [0, 0], to: [1, 0] })
    expect(chart(zero).get('[data-ends]').text()).toBe('From 0 µm to 0 µm: a rise of 0 µm.')
  })

  it('chooses the sample nearest the pointer, marks it and reads it out', async () => {
    const shown = chart()
    const svg = shown.get('svg')
    // Drawn at twice its size, 100 px from the page's left.
    svg.element.getBoundingClientRect = () =>
      ({ left: 100, top: 0, width: 2 * SIZE.width, height: 2 * SIZE.height }) as DOMRect
    const width = PLOT.right - PLOT.left
    await svg.trigger('pointermove', { clientX: 100 + 2 * (PLOT.left + 0.74 * width) })
    expect(shown.emitted('update:chosen')).toEqual([[3]])
    expect(shown.get('[data-readout]').text()).toBe('6 µm along, at (3, 0): 13 µm')
    expect(svg.attributes('aria-valuenow')).toBe('4')
    expect(svg.attributes('aria-valuetext')).toBe('6 µm along, at (3, 0): 13 µm')
    const at = PLOT.left + 0.75 * width
    expect(shown.get('[data-chosen] .cursor').attributes('d')).toBe(
      `M${at} ${PLOT.top}V${PLOT.bottom}`,
    )
    expect(shown.get('[data-chosen] .chosen').attributes('cx')).toBe(String(at))
    // Pressed on a gap: its place marked, its height not.
    await svg.trigger('pointerdown', { clientX: 100 + 2 * (PLOT.left + 0.5 * width) })
    expect(shown.get('[data-readout]').text()).toBe('4 µm along, at (2, 0): a gap')
    expect(shown.find('[data-chosen] .cursor').exists()).toBe(true)
    expect(shown.find('[data-chosen] .chosen').exists()).toBe(false)
  })

  it('takes no point from a chart of no size', async () => {
    const shown = chart()
    shown.get('svg').element.getBoundingClientRect = () => ({ left: 0, width: 0 }) as DOMRect
    await shown.get('svg').trigger('pointermove', { clientX: 10 })
    expect(shown.emitted('update:chosen')).toBeUndefined()
  })

  it('is stepped through by the arrows, ten with Shift, Home and End to its ends', async () => {
    const long = profileOf(
      Float32Array.from({ length: 30 }, (_, i) => i),
      [30, 1],
      [1, 1],
      { from: [0, 0], to: [29, 0] },
    )
    const shown = chart(long)
    const slider = shown.get('[role="slider"]')
    const press = async (key: string, shiftKey = false) => {
      const event = new KeyboardEvent('keydown', { key, shiftKey, cancelable: true })
      slider.element.dispatchEvent(event)
      await shown.vm.$nextTick()
      return event.defaultPrevented
    }
    const now = () => shown.props('chosen')
    expect(await press('ArrowRight')).toBe(true)
    expect(now()).toBe(1)
    await press('ArrowUp', true)
    expect(now()).toBe(11)
    await press('ArrowLeft')
    expect(now()).toBe(10)
    await press('ArrowDown', true)
    expect(now()).toBe(0)
    // Kept on the line.
    await press('ArrowLeft')
    expect(now()).toBe(0)
    await press('End')
    expect(now()).toBe(29)
    await press('ArrowRight', true)
    expect(now()).toBe(29)
    await press('Home')
    expect(now()).toBe(0)
    // Other keys are the page's.
    expect(await press('a')).toBe(false)
    expect(now()).toBe(0)
  })

  it('has its samples in a table, made as it is opened', async () => {
    const shown = chart()
    expect(shown.find('table').exists()).toBe(false)
    expect(shown.get('summary').text()).toBe('Its 5 samples')
    const details = shown.get('details').element as HTMLDetailsElement
    details.open = true
    await shown.get('details').trigger('toggle')
    const rows = shown.findAll('tbody tr').map((row) => row.findAll('td').map((c) => c.text()))
    expect(rows).toEqual([
      ['0', '0', '0', '10'],
      ['2', '1', '0', '11'],
      ['4', '2', '0', 'a gap'],
      ['6', '3', '0', '13'],
      ['8', '4', '0', '14.25'],
    ])
    expect(shown.findAll('th').map((h) => h.text())).toEqual(['Along, µm', 'x', 'y', 'Height, µm'])
    details.open = false
    await shown.get('details').trigger('toggle')
    expect(shown.find('table').exists()).toBe(false)
  })

  it('measures along it in pixels where a pixel’s size isn’t known', async () => {
    const shown = chart(ROW, false, 1)
    expect(shown.get('[data-readout]').text()).toBe('2 pixels along, at (1, 0): 11 µm')
    expect(shown.findAll('.unit')[0]!.text()).toBe('Along, pixels')
  })

  it('says a line across gaps alone has nothing to chart', () => {
    const gaps = profileOf([NaN, NaN], [2, 1], [1, 1], { from: [0, 0], to: [1, 0] })
    const shown = chart(gaps)
    expect(shown.get('.none').text()).toBe('Gaps alone.')
    expect(shown.find('svg').exists()).toBe(false)
    expect(shown.find('[data-ends]').exists()).toBe(false)
  })
})
