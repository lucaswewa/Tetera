// The tools' panel (P4.10a′): the tool chosen and its keys; the frame's shapes listed with their
// measures, in µm at several pixels' sizes, or in pixels while it isn't known; the shape being
// drawn measured as the cursor moves; one chosen from the list, labelled and removed. Whether the
// shapes are saved, or why not; a label's change ending as it is left (P4.10a″).
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { effectScope, nextTick } from 'vue'
import { createI18n } from 'vue-i18n'
import { useDrawing } from './drawing'
import type { Place } from './shapes'
import ShapesPanel from './ShapesPanel.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        annotations: {
          title: 'Shapes',
          tool: 'Tool',
          tools: { select: 'Choose', point: 'Point', line: 'Line', polygon: 'Polygon', box: 'Box' },
          kinds: { point: 'Point', line: 'Line', polygon: 'Polygon', box: 'Box' },
          keys: { select: 'keys to choose', draw: 'keys to draw' },
          none: 'No shapes.',
          drawing: 'Drawing: {measures}',
          label: 'Label',
          remove: 'Remove {label}',
          um: '{value} µm',
          um2: '{value} µm²',
          px: '{value} px',
          px2: '{value} px²',
          at: 'at {x}, {y}',
          closed: '{area}, perimeter {perimeter}',
          saving: 'Saving…',
          saved: 'Saved.',
          refused: 'Not saved: {why}',
          unread: "Can't read: {why}",
        },
      },
    },
  })

const BOX: Place = { shape: 'box', x: 10, y: 20, width: 30, height: 40 }
const POINT: Place = { shape: 'point', x: 3, y: 4 }
const LINE: Place = {
  shape: 'line',
  points: [
    [0, 0],
    [3, 4],
  ],
}

/** The panel, a pixel `pixel` µm across, with `shapes` drawn. */
function panel(pixel: number | undefined, shapes: Place[] = []) {
  const drawing = effectScope().run(() =>
    useDrawing({ of: () => ({ dataset: 'liver', frame: 0 }), name: (kind, n) => `${kind} ${n}` }),
  )!
  shapes.forEach((place) => drawing.add(place))
  drawing.choose(undefined)
  const wrapper = mount(ShapesPanel, {
    props: { drawing, pixel },
    global: { plugins: [strings()] },
    attachTo: document.body,
  })
  const measures = () => wrapper.findAll('[data-measures]').map((one) => one.text())
  return { drawing, wrapper, measures }
}

describe('the tools', () => {
  it('are chosen from a group, their keys said', async () => {
    const { drawing, wrapper } = panel(0.5)
    const buttons = wrapper.get('[role="group"]').findAll('button')
    expect(buttons.map((one) => one.text())).toEqual(['Choose', 'Point', 'Line', 'Polygon', 'Box'])
    expect(wrapper.get('.keys').text()).toBe('keys to choose')
    await buttons[4]!.trigger('click')
    expect(drawing.tool.value).toBe('box')
    expect(wrapper.get('.keys').text()).toBe('keys to draw')
  })
})

describe('the shapes', () => {
  it('are none at first', () => {
    const { wrapper } = panel(0.5)
    expect(wrapper.get('.none').text()).toBe('No shapes.')
    expect(wrapper.find('ul').exists()).toBe(false)
  })

  it('are listed with their labels, kinds and measures in µm', () => {
    const { wrapper, measures } = panel(0.5, [BOX, POINT, LINE])
    expect(wrapper.findAll('li .pick').map((one) => one.text())).toEqual([
      'box 1',
      'point 2',
      'line 3',
    ])
    expect(wrapper.findAll('li .about').map((one) => one.text())).toEqual(['Box', 'Point', 'Line'])
    expect(measures()).toEqual(['300.0 µm², perimeter 70.0 µm', 'at 1.5 µm, 2.0 µm', '2.5 µm'])
  })

  it.each([
    [0.1, '12.00 µm², perimeter 14.0 µm'],
    [2, '4800 µm², perimeter 280 µm'],
  ])('are measured with a pixel of %s µm', (pixel, said) => {
    const { measures } = panel(pixel, [BOX])
    expect(measures()).toEqual([said])
  })

  it('are measured in pixels while a pixel’s size isn’t known', () => {
    const { measures } = panel(undefined, [BOX, POINT, LINE])
    expect(measures()).toEqual(['1200 px², perimeter 140 px', 'at 3 px, 4 px', '5 px'])
  })

  it('are measured as they change', async () => {
    const { drawing, measures } = panel(1, [BOX])
    drawing.put(0, { ...BOX, width: 10 })
    await nextTick()
    expect(measures()).toEqual(['400 µm², perimeter 100 µm'])
  })

  it('are named by their kind without a label', async () => {
    const { drawing, wrapper } = panel(1, [BOX])
    drawing.relabel(0, '')
    await nextTick()
    expect(wrapper.get('li .pick').text()).toBe('Box')
  })
})

describe('the shape being drawn', () => {
  it('is measured as the cursor moves', async () => {
    const { drawing, wrapper } = panel(0.5)
    drawing.use('line')
    drawing.press([0, 0], 1)
    await nextTick()
    expect(wrapper.find('[data-drawing]').exists()).toBe(false)
    drawing.aim([6, 8])
    await nextTick()
    expect(wrapper.get('[data-drawing]').text()).toBe('Drawing: 5.0 µm')
    drawing.aim([0, 4])
    await nextTick()
    expect(wrapper.get('[data-drawing]').text()).toBe('Drawing: 2.0 µm')
  })
})

describe('the shape chosen', () => {
  it('is chosen from the list, and stays chosen when pressed again', async () => {
    const { drawing, wrapper } = panel(1, [BOX, POINT])
    const pick = () => wrapper.findAll('li .pick')
    expect(pick().map((one) => one.attributes('aria-pressed'))).toEqual(['false', 'false'])
    expect(wrapper.find('.chosen-one').exists()).toBe(false)
    await pick()[1]!.trigger('click')
    expect(drawing.chosen.value).toBe(1)
    expect(pick().map((one) => one.attributes('aria-pressed'))).toEqual(['false', 'true'])
    expect(wrapper.findAll('li').map((one) => one.classes('chosen'))).toEqual([false, true])
    await pick()[1]!.trigger('click')
    expect(drawing.chosen.value).toBe(1)
  })

  it('is labelled', async () => {
    const { drawing, wrapper } = panel(1, [BOX, POINT])
    drawing.choose(1)
    await nextTick()
    const field = wrapper.get<HTMLInputElement>('.chosen-one input')
    expect(field.element.value).toBe('point 2')
    expect(field.attributes('maxlength')).toBe('64')
    // Typed: test-utils' `setValue` would leave it too.
    field.element.value = 'a nucleus'
    await field.trigger('input')
    expect(drawing.shapes.value[1]!.label).toBe('a nucleus')
    expect(wrapper.findAll('li .pick')[1]!.text()).toBe('a nucleus')
    // The label's change ends as it is left.
    expect(drawing.shown.value!.kept.shapes[1]!.label).toBe('point 2')
    await field.trigger('change')
    expect(drawing.shown.value!.kept.shapes[1]!.label).toBe('a nucleus')
  })

  it('is removed', async () => {
    const { drawing, wrapper } = panel(1, [BOX, POINT])
    drawing.choose(0)
    await nextTick()
    const remove = wrapper.get('.chosen-one .danger')
    expect(remove.text()).toBe('Remove box 1')
    await remove.trigger('click')
    expect(drawing.shapes.value.map(({ label }) => label)).toEqual(['point 2'])
    expect(wrapper.find('.chosen-one').exists()).toBe(false)
  })
})

describe('how the shapes stand with the server', () => {
  it('is said once one is saved or refused, and why it is refused', async () => {
    const { wrapper } = panel(1, [BOX])
    expect(wrapper.find('[data-kept]').exists()).toBe(false)
    await wrapper.setProps({ standing: { state: 'saving' } })
    expect(wrapper.get('[data-kept]').text()).toBe('Saving…')
    expect(wrapper.get('[data-kept]').attributes()).toMatchObject({
      role: 'status',
      'data-kept': 'saving',
    })
    await wrapper.setProps({ standing: { state: 'saved' } })
    expect(wrapper.get('[data-kept]').text()).toBe('Saved.')
    await wrapper.setProps({ standing: { state: 'refused', why: 'too long' } })
    expect(wrapper.get('[data-kept]').text()).toBe('Not saved: too long')
    expect(wrapper.get('[data-kept]').attributes('role')).toBe('alert')
  })

  it('says why the shapes kept can’t be read', async () => {
    const { wrapper } = panel(1)
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    await wrapper.setProps({ unread: 'the store is gone' })
    expect(wrapper.get('[role="alert"]').text()).toBe("Can't read: the store is gone")
  })
})
