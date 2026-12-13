// The measurements' table (P4.10a″) over a `workspace` Thing by hand: shown once the frame has
// shapes kept, measured as each change ends, a row a shape in µm or in pixels; the last rows kept
// while the next are measured, and gone with their frame; a table of the frame's counted; a
// refusal said; and the rows as CSV.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { describe, expect, it } from 'vitest'
import { effectScope, ref } from 'vue'
import { createI18n } from 'vue-i18n'
import { measuredOf, workspaceWorld } from '../../../test/workspace'
import Select from '../../ui/Select.vue'
import { useDrawing, type Frame } from './drawing'
import MeasureTable from './MeasureTable.vue'
import type { Place } from './shapes'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        annotations: {
          kinds: { point: 'Point', line: 'Line', polygon: 'Polygon', box: 'Box' },
          table: {
            title: 'Measurements',
            counting: 'Count the points of',
            nothing: 'No table',
            csv: 'CSV',
            file: 'frame-{n}.csv',
            measuring: 'Measuring…',
            none: 'Draw one.',
            unread: "Can't measure: {why}",
            rows: 'rows',
            label: 'Label',
            kind: 'Kind',
            length: 'Length ({unit})',
            area: 'Area ({unit})',
            um: 'µm',
            um2: 'µm²',
            px: 'px',
            px2: 'px²',
            pixels: 'Pixels',
            mean: 'Mean',
            meanOf: 'Mean {n}',
            std: 'SD',
            stdOf: 'SD {n}',
            count: 'Count',
          },
        },
      },
    },
  })

const MEASURE = '/workspace/measure'
const BOX: Place = { shape: 'box', x: 10, y: 20, width: 30, height: 40 }
const POINT: Place = { shape: 'point', x: 3, y: 4 }
const TABLES = [{ id: 'nuclei-1', name: 'nuclei' }]

/** The table under a frame of liver, a pixel `pixel` µm across, over `world`. */
async function table(pixel: number | undefined, world = workspaceWorld()) {
  const where = ref<Frame>({ dataset: 'liver', frame: 0 })
  const drawing = effectScope().run(() =>
    useDrawing({ of: () => where.value, name: (kind, n) => `${kind} ${n}` }),
  )!
  const wrapper = mount(MeasureTable, {
    props: { drawing, pixel, tables: TABLES },
    global: { plugins: [strings(), createPinia()], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  const headings = () => wrapper.findAll('thead th').map((one) => one.text())
  const rows = () =>
    wrapper.findAll('tbody tr').map((row) => row.findAll('th, td').map((cell) => cell.text()))
  const done = async (act: () => void) => {
    act()
    await flushPromises()
  }
  return { ...world, drawing, wrapper, where, headings, rows, done }
}

describe('the measurements’ table', () => {
  it('says to draw a shape until the frame has one, then measures a row each, in µm', async () => {
    const t = await table(0.5)
    expect(t.wrapper.get('.none').text()).toBe('Draw one.')
    expect(t.wrapper.find('table').exists()).toBe(false)
    expect(t.wrapper.findComponent(Select).exists()).toBe(false)
    expect(t.wrapper.find('[role="status"]').exists()).toBe(false)
    expect(t.inputs(MEASURE)).toEqual([])
    await t.done(() => t.drawing.add(BOX))
    await t.done(() => t.drawing.add(POINT))
    expect(t.wrapper.get('h2').text()).toBe('Measurements')
    expect(t.wrapper.find('.none').exists()).toBe(false)
    expect(t.inputs(MEASURE).at(-1)).toEqual({
      dataset: 'liver',
      frame: 0,
      shapes: [
        { at: BOX, label: 'box 1' },
        { at: POINT, label: 'point 2' },
      ],
      table: null,
    })
    expect(t.headings()).toEqual([
      'Label',
      'Kind',
      'Length (µm)',
      'Area (µm²)',
      'Pixels',
      'Mean',
      'SD',
    ])
    // A box of 30 × 40 pixels at 0.5 µm: 70 µm round, 300 µm².
    expect(t.rows()).toEqual([
      ['box 1', 'Box', '70.0', '300.0', '1200', '10', '1.5'],
      ['point 2', 'Point', '', '', '1', '10', '1.5'],
    ])
    expect(t.wrapper.get('tbody tr th').attributes('scope')).toBe('row')
  })

  it('gives its areas twice a length’s decimals, as the pixel’s area needs', async () => {
    const t = await table(0.1)
    await t.done(() => t.drawing.add(BOX))
    expect(t.rows()[0]!.slice(2, 4)).toEqual(['70.0', '300.00'])
  })

  it('leaves empty a channel a shape covers no pixel of', async () => {
    const world = workspaceWorld()
    world.world.measure = (shape, of) => ({
      ...measuredOf(shape, of),
      intensity: shape.at.shape === 'point' ? [] : measuredOf(shape, of).intensity,
    })
    const t = await table(0.5, world)
    await t.done(() => t.drawing.add(BOX))
    await t.done(() => t.drawing.add(POINT))
    expect(t.rows()[1]!.slice(5)).toEqual(['', ''])
  })

  it('is in pixels where a pixel’s size isn’t known', async () => {
    const t = await table(undefined)
    await t.done(() => t.drawing.add(BOX))
    expect(t.headings().slice(2, 4)).toEqual(['Length (px)', 'Area (px²)'])
    expect(t.rows()[0]!.slice(2, 4)).toEqual(['140', '1200'])
  })

  it('names each channel where there are several, to four figures', async () => {
    const world = workspaceWorld()
    world.world.measure = (shape, of) => ({
      ...measuredOf(shape, of),
      intensity: [1, 2, 3].map((c) => ({ mean: 123.456 * c, std: 0.012345, min: 0, max: 1 })),
    })
    const t = await table(0.5, world)
    await t.done(() => t.drawing.add(BOX))
    expect(t.headings().slice(5)).toEqual(['Mean 1', 'SD 1', 'Mean 2', 'SD 2', 'Mean 3', 'SD 3'])
    expect(t.rows()[0]!.slice(5)).toEqual([
      '123.5',
      '0.01235',
      '246.9',
      '0.01235',
      '370.4',
      '0.01235',
    ])
  })

  it('is measured as each change ends, not while it goes on', async () => {
    const t = await table(0.5)
    await t.done(() => t.drawing.add(BOX))
    await t.done(() => t.drawing.put(0, { ...BOX, width: 10 }))
    expect(t.inputs(MEASURE)).toHaveLength(1)
    await t.done(() => t.drawing.settle())
    expect(t.inputs(MEASURE)).toHaveLength(2)
    expect(t.rows()[0]!.slice(2, 4)).toEqual(['50.0', '100.0'])
  })

  it('keeps its last rows while the next are measured', async () => {
    const t = await table(0.5)
    await t.done(() => t.drawing.add(BOX))
    t.world.holding.add(MEASURE)
    await t.done(() => t.drawing.add(POINT))
    expect(t.rows().map(([label]) => label)).toEqual(['box 1'])
    expect(t.wrapper.get('[role="status"]').text()).toBe('Measuring…')
    t.release(MEASURE)
    await flushPromises()
    expect(t.rows().map(([label]) => label)).toEqual(['box 1', 'point 2'])
    expect(t.wrapper.find('[role="status"]').exists()).toBe(false)
  })

  it('shows no rows of another frame', async () => {
    const t = await table(0.5)
    await t.done(() => t.drawing.add(BOX))
    t.where.value = { dataset: 'liver', frame: 1 }
    await flushPromises()
    expect(t.wrapper.find('table').exists()).toBe(false)
    expect(t.wrapper.find('[data-csv]').exists()).toBe(false)
    expect(t.wrapper.find('.none').exists()).toBe(true)
    t.world.holding.add(MEASURE)
    await t.done(() => t.drawing.add(POINT))
    expect(t.inputs(MEASURE).at(-1)).toMatchObject({ frame: 1 })
    expect(t.wrapper.find('table').exists()).toBe(false)
    t.release(MEASURE)
    await flushPromises()
    expect(t.rows().map(([label]) => label)).toEqual(['point 1'])
  })

  it('counts the points of a table of the frame’s, chosen, until it is gone', async () => {
    const t = await table(0.5)
    await t.done(() => t.drawing.add(BOX))
    const select = t.wrapper.getComponent(Select)
    expect(select.props('options')).toEqual([
      { value: '-', label: 'No table' },
      { value: 'nuclei-1', label: 'nuclei' },
    ])
    await t.done(() => select.vm.$emit('update:modelValue', 'nuclei-1'))
    expect(t.inputs(MEASURE).at(-1)).toMatchObject({ table: 'nuclei-1' })
    expect(t.headings().at(-1)).toBe('Count')
    // The fake's count is the label's length.
    expect(t.rows()[0]!.at(-1)).toBe('5')
    await t.wrapper.setProps({ tables: [] })
    await flushPromises()
    expect(t.inputs(MEASURE).at(-1)).toMatchObject({ table: null })
    expect(t.headings().at(-1)).toBe('SD')
    expect(t.wrapper.findComponent(Select).exists()).toBe(false)
  })

  it('says why it can’t be measured', async () => {
    const world = workspaceWorld()
    world.world.refuses[MEASURE] = 'invalid_argument: table nuclei-1 has no column `x`'
    const t = await table(0.5, world)
    await t.done(() => t.drawing.add(BOX))
    expect(t.wrapper.get('[role="alert"]').text()).toContain("Can't measure:")
    expect(t.wrapper.get('[role="alert"]').text()).toContain('has no column `x`')
    expect(t.wrapper.find('[role="status"]').exists()).toBe(false)
  })

  it('is measured again as the server is back', async () => {
    const t = await table(0.5)
    t.world.refuses[MEASURE] = "unreachable: the server couldn't be reached"
    await t.done(() => t.drawing.add(BOX))
    expect(t.wrapper.get('[role="alert"]').text()).toContain("couldn't be reached")
    t.state.value = 'lost'
    await flushPromises()
    delete t.world.refuses[MEASURE]
    t.state.value = 'online'
    await flushPromises()
    expect(t.wrapper.find('[role="alert"]').exists()).toBe(false)
    expect(t.rows()).toHaveLength(1)
  })

  it('is exported as CSV from its own rows', async () => {
    const t = await table(0.5)
    await t.done(() => t.drawing.add(BOX))
    await t.done(() => t.drawing.relabel(0, 'a #1, 50%'))
    await t.done(() => t.drawing.settle())
    const link = t.wrapper.get('[data-csv]')
    expect(link.attributes('download')).toBe('frame-1.csv')
    const href = link.attributes('href')!
    expect(href.startsWith('data:text/csv;charset=utf-8,')).toBe(true)
    expect(decodeURIComponent(href.slice(href.indexOf(',') + 1)).split('\r\n')).toEqual([
      'label,kind,length_um,area_um2,pixels,mean,std',
      '"a #1, 50%",box,70,300,1200,10,1.5',
      '',
    ])
  })

  it('has its rows in a region the keys can scroll, named', async () => {
    const t = await table(0.5)
    await t.done(() => t.drawing.add(BOX))
    const region = t.wrapper.get('[role="region"]')
    expect(region.attributes('tabindex')).toBe('0')
    expect(region.attributes('aria-label')).toBe('rows')
  })
})
