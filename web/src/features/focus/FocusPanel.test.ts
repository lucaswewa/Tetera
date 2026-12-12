// The autofocus panel (P4.07b′): asked for with the measure and the range, kept as the tab is left;
// refused in the server's words; followed while it runs or waits, whoever started it, and
// cancelled; what it found, or why not, with its curve and its numbers; the range in µm once a
// depth of field is known; and the focus kept as its buttons wait.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { createI18n } from 'vue-i18n'
import { flat, focusJob, focusWorld, search } from '../../../test/focus'
import { CATALOGUE } from '../../../test/optics'
import NumberField from '../../ui/NumberField.vue'
import { useNotices } from '../../ui/notices'
import Select from '../../ui/Select.vue'
import FocusPanel from './FocusPanel.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        autofocus: {
          rangeHint: '{min} to {max}',
          rangeIs: '{reach} µm with {objective}',
          start: 'start',
          cancel: 'cancel',
          cancelling: 'cancelling',
          waits: 'waits',
          found: 'at {z} with {objective}, {where}',
          above: '{moved} above',
          below: '{moved} below',
          same: 'same',
          none: 'none: {why}, back at {start}',
          focusAt: 'focus {z}',
          point: '{z}: {value}',
          sweeps: { coarse: 'coarse', fine: 'fine' },
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

/** The panel over a server by hand, its sockets open. */
async function panel(world = focusWorld(), pinia = createPinia()) {
  const shown = mount(FocusPanel, {
    props: { held: false },
    global: { plugins: [strings(), pinia], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  for (const thing of ['jobs', 'autofocus', 'objective']) world.fake.last(thing).open()
  await flushPromises()
  const button = (label: string) => shown.findAll('button').find((b) => b.text() === label)
  const press = async (label: string) => {
    await button(label)!.trigger('click')
    await flushPromises()
  }
  const tell = async (...told: Parameters<typeof world.tell>) => {
    world.tell(...told)
    await flushPromises()
  }
  const runs = (...jobs: ReturnType<typeof focusJob>[]) => tell('jobs', 'active', jobs)
  const type = async (text: string) => {
    const input = shown.get('[data-field="range"] input')
    await input.setValue(text)
    await input.trigger('keydown', { key: 'Enter' })
  }
  const found = () => shown.get('[data-found]').text()
  const hint = () => shown.get('[data-field="range"] .hint').text()
  const disabled = () => [
    shown.getComponent(Select).props('disabled'),
    shown.getComponent(NumberField).props('disabled'),
    button('start')!.attributes('disabled') !== undefined,
  ]
  return { ...world, shown, pinia, button, press, tell, runs, type, found, hint, disabled }
}

describe('autofocus', () => {
  it('is asked for with the server’s default measure and range', async () => {
    const { press, started, shown } = await panel()
    expect(shown.find('[data-curve]').exists()).toBe(false)
    await press('start')
    expect(started).toEqual([{ measure: 'normalised_variance', options: { range: 8 } }])
  })

  it('is asked for as it is set, kept as the tab is left and come back to', async () => {
    const world = focusWorld()
    const { shown, pinia, type } = await panel(world)
    shown.getComponent(Select).vm.$emit('update:modelValue', 'tenengrad')
    await type('12')
    shown.unmount()
    const { press, started } = await panel(world, pinia)
    await press('start')
    expect(started).toEqual([{ measure: 'tenengrad', options: { range: 12 } }])
  })

  it('isn’t asked for while its range is refused', async () => {
    const { type, disabled } = await panel()
    await type('0')
    expect(disabled()).toEqual([false, false, true])
    await type('4')
    expect(disabled()).toEqual([false, false, false])
  })

  it('refused, says why in the server’s words until it is asked for again', async () => {
    const { world, press, shown, disabled } = await panel()
    world.refuses['/autofocus/autofocus'] = 'invalid_argument: autofocus needs an objective fitted'
    await press('start')
    expect(shown.get('[role="alert"]').text()).toContain('autofocus needs an objective fitted')
    expect(disabled()).toEqual([false, false, false])
    world.refuses = {}
    await press('start')
    expect(shown.find('[role="alert"]').exists()).toBe(false)
  })

  it('is asked for once, its controls waiting until the server has answered', async () => {
    const { button, disabled, started } = await panel()
    void button('start')!.trigger('click')
    await nextTick()
    expect(disabled()).toEqual([true, true, true])
    await button('start')!.trigger('click')
    await flushPromises()
    expect(disabled()).toEqual([false, false, false])
    expect(started).toHaveLength(1)
  })

  it('waits while another job holds the instrument', async () => {
    const { shown, disabled, button } = await panel()
    await shown.setProps({ held: true })
    expect(disabled()).toEqual([true, true, true])
    expect(button('cancel')).toBeUndefined()
  })
})

describe('one that runs', () => {
  it('is followed, whoever started it, its controls waiting, and then gone', async () => {
    const { shown, runs, disabled, found, tell } = await panel()
    await tell('autofocus', 'last', search())
    await runs(focusJob({ progress: 0.4, message: 'fine sweep: 2 of 9' }))
    const running = shown.get('[data-running]')
    expect(running.text()).toBe('fine sweep: 2 of 9')
    expect(running.get('progress').attributes('value')).toBe('0.4')
    expect(disabled()).toEqual([true, true, true])
    // The last one's curve stays, faded, and what it found isn't said of this one.
    expect(shown.get('[data-curve] svg').classes()).toContain('stale')
    expect(found()).toBe('')
    await runs()
    expect(shown.find('[data-running]').exists()).toBe(false)
    expect(shown.get('[data-curve] svg').classes()).not.toContain('stale')
    expect(disabled()).toEqual([false, false, false])
  })

  it('is told from the other jobs, and says it waits its turn', async () => {
    const { shown, runs } = await panel()
    await runs(focusJob({ id: 's1', name: 'scan' }))
    expect(shown.find('[data-running]').exists()).toBe(false)
    await runs(
      focusJob({ id: 's1', name: 'scan' }),
      focusJob({ state: 'queued', progress: 0, message: '' }),
    )
    expect(shown.get('[data-running]').text()).toBe('waits')
  })

  it('is cancelled by its own id, and a refusal is a notice', async () => {
    const { world, pinia, press, runs, button, started } = await panel()
    await runs(focusJob({ id: 'f7' }))
    world.refuses['/jobs/cancel'] = 'invalid_argument: job f7 has ended'
    await press('cancel')
    expect(useNotices(pinia).open.map((n) => n.text)).toEqual([
      'invalid_argument: job f7 has ended',
    ])
    expect(button('cancel')).toBeDefined()
    world.refuses = {}
    await press('cancel')
    expect(started).toEqual([{ id: 'f7' }, { id: 'f7' }])
    expect(button('cancelling')).toBeDefined()
    // The next one isn't being cancelled.
    await runs(focusJob({ id: 'f8' }))
    expect(button('cancel')).toBeDefined()
  })
})

describe('what was found', () => {
  it('is said, with how far from the start, and drawn with its focus and its sweeps', async () => {
    const { shown, tell, found } = await panel()
    await tell('autofocus', 'last', search())
    expect(found()).toBe('at 1002.2 with 20x, 4.8 below')
    expect(shown.get('[data-found]').attributes('role')).toBe('status')
    const curve = shown.get('[data-curve]')
    expect(curve.findAll('[data-sweep]').map((s) => s.attributes('data-sweep'))).toEqual([
      'coarse',
      'fine',
    ])
    expect(curve.get('[data-focus] text').text()).toBe('focus 1002.2')
    expect(curve.findAll('.legend li').map((l) => l.text())).toEqual(['coarse', 'fine'])
    expect(curve.findAll('circle title')[0]!.text()).toBe('997.00: 0.3031')
    const rows = curve.findAll('tbody tr').map((r) => r.findAll('td').map((c) => c.text()))
    expect(rows).toHaveLength(14)
    expect(rows[0]).toEqual(['997.00', '0.3031', 'coarse'])
    expect(rows[9]).toEqual(['1001.00', '0.7882', 'fine'])
    await tell('autofocus', 'last', search({ start: 1_000 }))
    expect(found()).toBe('at 1002.2 with 20x, 2.2 above')
    await tell('autofocus', 'last', search({ start: 1_002.24 }))
    expect(found()).toBe('at 1002.2 with 20x, same')
  })

  it('is why none was, its curve without a focus, nor a legend for its one sweep', async () => {
    const { shown, tell, found } = await panel()
    await tell('autofocus', 'last', flat())
    expect(found()).toBe('none: the curve is flat, back at 1000.0')
    expect(shown.find('[data-focus]').exists()).toBe(false)
    expect(shown.find('.legend').exists()).toBe(false)
    expect(shown.findAll('tbody tr')).toHaveLength(5)
  })

  it('has a label that stays in the drawing at its edge', async () => {
    const { shown, tell } = await panel()
    const at = async (z: number) => {
      await tell('autofocus', 'last', search({ z }))
      return Number(shown.get('[data-focus] text').attributes('x'))
    }
    expect(await at(997)).toBe(92)
    expect(await at(1_013)).toBe(276)
  })

  it('tells the range in µm, with the objective it was found with only', async () => {
    const { tell, type, hint } = await panel()
    expect(hint()).toBe('1 to 100')
    await tell('autofocus', 'last', search())
    expect(hint()).toBe('27.2 µm with 20x')
    await type('10')
    expect(hint()).toBe('34.0 µm with 20x')
    await tell('objective', 'current', CATALOGUE[1])
    expect(hint()).toBe('1 to 100')
  })
})

describe('the focus', () => {
  it('stays in the panel as what it was on waits or goes, and where it still can be', async () => {
    const { shown, button, runs } = await panel()
    const on = () => document.activeElement
    button('start')!.element.focus()
    await runs(focusJob())
    expect(on()).toBe(shown.element)
    const cancel = button('cancel')!.element
    cancel.focus()
    await runs(focusJob({ progress: 0.6 }))
    expect(on()).toBe(cancel)
    await runs(focusJob({ id: 'f2' }))
    expect(on()).toBe(cancel)
    await runs()
    expect(on()).toBe(shown.element)
    shown.element.blur()
    await runs(focusJob())
    expect(on()).toBe(document.body)
  })
})
