import { mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'
import { h } from 'vue'
import { createI18n } from 'vue-i18n'
import Field from './Field.vue'
import NumberField from './NumberField.vue'

/** The refusals' words, the test's own: `ui/` doesn't reach for the app's strings. */
const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        controls: {
          refused: {
            notANumber: 'not a number',
            comma: 'use a point',
            notWhole: 'a whole number',
            below: 'at least {min}',
            above: 'at most {max}',
          },
        },
      },
    },
  })

function field(props: Record<string, unknown> = {}) {
  return mount(NumberField, {
    props: { modelValue: 10, min: 0, max: 100, step: 0.5, ...props },
    global: { plugins: [strings()] },
    attachTo: document.body,
  })
}

const committed = (f: ReturnType<typeof field>) =>
  f.emitted<[number]>('update:modelValue')?.map((e) => e[0])

describe('a number field', () => {
  it('shows its value with a point, as a spin button with its range', () => {
    const input = field({ modelValue: 2.5 }).get('input')
    expect(input.element.value).toBe('2.5')
    expect(input.attributes()).toMatchObject({
      role: 'spinbutton',
      inputmode: 'decimal',
      'aria-valuenow': '2.5',
      'aria-valuemin': '0',
      'aria-valuemax': '100',
    })
  })

  it('commits on Enter and when it loses focus, not as it is typed', async () => {
    const f = field()
    const input = f.get('input')
    await input.setValue('12.5')
    expect(committed(f)).toBeUndefined()
    await input.trigger('keydown', { key: 'Enter' })
    expect(committed(f)).toEqual([12.5])
    await input.setValue('20')
    await input.trigger('blur')
    expect(committed(f)).toEqual([12.5, 20])
    f.unmount()
  })

  it('refuses what is not a number, a comma, and what is out of range, and says why', async () => {
    const f = field()
    const input = f.get('input')
    const cases: [string, unknown, string][] = [
      ['ten', { reason: 'not-a-number' }, 'not a number'],
      ['1,5', { reason: 'comma' }, 'use a point'],
      ['-0.5', { reason: 'below', min: 0 }, 'at least 0'],
      ['100.5', { reason: 'above', max: 100 }, 'at most 100'],
    ]
    for (const [typed, refusal, said] of cases) {
      await input.setValue(typed)
      await input.trigger('keydown', { key: 'Enter' })
      expect(f.emitted('refused')?.at(-1), typed).toEqual([refusal])
      const why = f.get('.refusal')
      expect(why.text()).toBe(said)
      expect(why.attributes('aria-live')).toBe('polite')
      expect(input.attributes('aria-invalid')).toBe('true')
      expect(input.attributes('aria-describedby')).toBe(why.attributes('id'))
      expect(input.element.value, 'what was typed stays, to be put right').toBe(typed)
    }
    expect(committed(f)).toBeUndefined()
    // Put right: committed, and the refusal gone.
    await input.setValue('42')
    await input.trigger('keydown', { key: 'Enter' })
    expect(committed(f)).toEqual([42])
    expect(f.get('.refusal').text()).toBe('')
    expect(input.attributes('aria-invalid')).toBeUndefined()
    expect(input.attributes('aria-describedby')).toBeUndefined()
    f.unmount()
  })

  it('takes back what was typed on Escape', async () => {
    const f = field()
    const input = f.get('input')
    await input.setValue('abc')
    await input.trigger('keydown', { key: 'Enter' })
    await input.trigger('keydown', { key: 'Escape' })
    expect(input.element.value).toBe('10')
    expect(f.get('.refusal').text()).toBe('')
    expect(committed(f)).toBeUndefined()
    f.unmount()
  })

  it('steps with the arrows, from what is typed if it reads, and stops at the ends', async () => {
    const f = field({ modelValue: 99 })
    const input = f.get('input')
    await input.trigger('keydown', { key: 'ArrowUp' })
    expect(committed(f)).toEqual([99.5])
    await f.setProps({ modelValue: 99.5 })
    await input.trigger('keydown', { key: 'ArrowUp' })
    await f.setProps({ modelValue: 100 })
    await input.trigger('keydown', { key: 'ArrowUp' })
    expect(committed(f)).toEqual([99.5, 100])
    expect(input.element.value).toBe('100')
    await input.setValue('20')
    await input.trigger('keydown', { key: 'ArrowDown' })
    expect(committed(f)).toEqual([99.5, 100, 19.5])
    await f.setProps({ modelValue: 0.2, step: 0.1 })
    await input.trigger('keydown', { key: 'ArrowUp' })
    expect(committed(f)?.at(-1)).toBe(0.3)
    f.unmount()
  })

  it('tells when a refusal is gone: taken back, stepped, or typed again and taken', async () => {
    const f = field()
    const input = f.get('input')
    const settled = () => f.emitted('settled')?.length ?? 0
    const refuse = async () => {
      await input.setValue('ten')
      await input.trigger('keydown', { key: 'Enter' })
    }
    await refuse()
    expect(settled()).toBe(0)
    await input.trigger('keydown', { key: 'Escape' })
    expect(settled()).toBe(1)
    await refuse()
    await input.trigger('keydown', { key: 'ArrowUp' })
    expect(settled()).toBe(2)
    await refuse()
    await input.setValue('12')
    await input.trigger('keydown', { key: 'Enter' })
    expect(settled()).toBe(3)
    // Nothing refused, nothing to tell.
    await input.setValue('13')
    await input.trigger('keydown', { key: 'Enter' })
    expect(settled()).toBe(3)
    f.unmount()
  })

  it('shows a value set from outside, and forgets a refusal', async () => {
    const f = field()
    const input = f.get('input')
    await input.setValue('abc')
    await input.trigger('blur')
    await f.setProps({ modelValue: 7.25 })
    expect(input.element.value).toBe('7.25')
    expect(f.get('.refusal').text()).toBe('')
    f.unmount()
  })

  it('with no value yet, is empty with its placeholder, commits nothing until a number is typed, and steps from its least', async () => {
    const f = field({ modelValue: Number.NaN, min: 20, placeholder: 'its own' })
    const input = f.get('input')
    expect(input.element.value).toBe('')
    expect(input.attributes('placeholder')).toBe('its own')
    expect(input.attributes('aria-valuenow')).toBeUndefined()
    await input.trigger('blur')
    await input.trigger('keydown', { key: 'Enter' })
    expect(committed(f)).toBeUndefined()
    expect(f.get('.refusal').text()).toBe('')
    await input.setValue('30')
    await input.trigger('keydown', { key: 'Escape' })
    expect(input.element.value).toBe('')
    await input.setValue('30')
    await input.trigger('blur')
    expect(committed(f)).toEqual([30])
    f.unmount()
    const stepped = field({ modelValue: Number.NaN, min: 20 })
    await stepped.get('input').trigger('keydown', { key: 'ArrowUp' })
    expect(committed(stepped)).toEqual([20.5])
    stepped.unmount()
  })

  it('a count, refuses a fraction, and says so', async () => {
    const f = field({ whole: true })
    await f.get('input').setValue('2.5')
    await f.get('input').trigger('blur')
    expect(committed(f)).toBeUndefined()
    expect(f.get('.refusal').text()).toBe('a whole number')
    f.unmount()
  })

  it('gone while refused, is settled, as nothing is left to put right; gone otherwise, says nothing', async () => {
    const settled = vi.fn()
    const refused = field({ onSettled: settled })
    await refused.get('input').setValue('500')
    await refused.get('input').trigger('keydown', { key: 'Enter' })
    expect(settled).not.toHaveBeenCalled()
    refused.unmount()
    expect(settled).toHaveBeenCalledTimes(1)
    field({ onSettled: settled }).unmount()
    expect(settled).toHaveBeenCalledTimes(1)
  })

  it('read-only, is reached and read but neither committed nor stepped', async () => {
    const f = field({ readonly: true })
    const input = f.get('input')
    expect(input.attributes('readonly')).toBeDefined()
    expect(input.attributes('disabled')).toBeUndefined()
    expect(input.attributes('tabindex')).toBeUndefined()
    await input.trigger('keydown', { key: 'ArrowUp' })
    await input.setValue('50')
    await input.trigger('keydown', { key: 'Enter' })
    await input.trigger('blur')
    expect(committed(f)).toBeUndefined()
    expect(f.emitted('refused')).toBeUndefined()
    f.unmount()
  })

  it('that need not be given is none as it is emptied, and one that must be, refused', async () => {
    const empty = async (f: ReturnType<typeof field>) => {
      await f.get('input').setValue('')
      await f.get('input').trigger('blur')
    }
    const f = field({ optional: true })
    await empty(f)
    expect(committed(f)).toEqual([NaN])
    f.unmount()
    const must = field()
    await empty(must)
    expect(committed(must)).toBeUndefined()
    expect(must.get('.refusal').text()).toBe('not a number')
    must.unmount()
  })

  it('that is none, what was refused in it emptied, is refused no more', async () => {
    const f = field({ modelValue: Number.NaN })
    await f.get('input').setValue('q')
    await f.get('input').trigger('blur')
    expect(f.get('.refusal').text()).toBe('not a number')
    await f.get('input').setValue('')
    await f.get('input').trigger('blur')
    expect(f.get('.refusal').text()).toBe('')
    expect(f.emitted('settled')).toHaveLength(1)
    expect(committed(f)).toBeUndefined()
    f.unmount()
  })

  it("in a field, is described by the field's hint, and its refusal after it", async () => {
    const f = mount(Field, {
      props: { label: 'Exposure', hint: '0 to 100' },
      slots: { default: () => h(NumberField, { modelValue: 10, max: 100 }) },
      global: { plugins: [strings()] },
    })
    const input = f.get('input')
    const hint = f.get('.hint').attributes('id')
    expect(input.attributes('aria-describedby')).toBe(hint)
    await input.setValue('500')
    await input.trigger('keydown', { key: 'Enter' })
    expect(input.attributes('aria-describedby')).toBe(
      `${hint} ${f.get('.refusal').attributes('id')}`,
    )
    expect(f.get('label').attributes('for')).toBe(input.attributes('id'))
  })
})
