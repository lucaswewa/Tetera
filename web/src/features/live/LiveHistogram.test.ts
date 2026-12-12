// The live histogram (P4.05b″): each colour's line from the statistics, linear or logarithmic, and
// the share saturated; a press on its panel is its own.
import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import LiveHistogram from './LiveHistogram.vue'
import { heights, line, type LiveStatistics } from './readings'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        live: {
          histogram: 'H',
          histogramOf: 'H to {full}, {scale}',
          linear: 'lin',
          log: 'log',
          logarithmic: 'Log',
          saturated: '{percent} sat',
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

/** Statistics with these bins, as much of them as the panel reads. */
const of = (seq = 4) =>
  ({
    seq,
    full_scale: 4095,
    histogram: [
      [0, 10, 1000],
      [5, 5, 0],
      [1, 0, 0],
    ],
    saturated_fraction: 0.01234,
  }) as unknown as LiveStatistics

const panel = (statistics: LiveStatistics | undefined) =>
  mount(LiveHistogram, {
    props: { statistics },
    global: { plugins: [strings()] },
    attachTo: document.body,
  })

afterEach(() => {
  document.body.innerHTML = ''
})

const drawn = (wrapper: ReturnType<typeof panel>) =>
  wrapper.findAll('polyline').map((p) => [p.attributes('data-colour'), p.attributes('points')])

describe('the live histogram', () => {
  it('draws each colour’s counts, linear, and says how much is saturated', () => {
    const wrapper = panel(of())
    expect(wrapper.attributes('data-overlay')).toBe('histogram')
    expect(wrapper.attributes('data-seq')).toBe('4')
    expect(drawn(wrapper)).toEqual(
      ['red', 'green', 'blue'].map((colour, i) => [
        colour,
        line(heights(of().histogram[i]!, 'linear'), 256, 96),
      ]),
    )
    expect(wrapper.get('figcaption').text()).toBe('H to 4095, lin')
    expect(wrapper.get('.saturated').text()).toBe('1.23 sat')
    expect(wrapper.get('svg').attributes('aria-hidden')).toBe('true')
  })

  it('draws them logarithmic while its switch is pressed', async () => {
    const wrapper = panel(of())
    const button = wrapper.get('button')
    expect(button.attributes('aria-pressed')).toBe('false')
    await button.trigger('click')
    expect(button.attributes('aria-pressed')).toBe('true')
    expect(wrapper.attributes('data-scale')).toBe('log')
    expect(drawn(wrapper)[0]).toEqual(['red', line(heights([0, 10, 1000], 'log'), 256, 96)])
    expect(wrapper.get('figcaption').text()).toContain('log')
    await button.trigger('click')
    expect(wrapper.attributes('data-scale')).toBe('linear')
  })

  it('draws nothing until there are statistics, and keeps a press from the view', async () => {
    const wrapper = panel(undefined)
    expect(wrapper.findAll('polyline')).toHaveLength(0)
    expect(wrapper.get('figcaption').text()).toBe('H to …, lin')
    expect(wrapper.get('.saturated').text()).toBe('')
    let heard = 0
    const listen = () => (heard += 1)
    document.addEventListener('pointerdown', listen)
    wrapper.element.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))
    wrapper.get('button').element.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))
    // The page hears a press beside it.
    document.body.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))
    document.removeEventListener('pointerdown', listen)
    expect(heard).toBe(1)
  })
})
