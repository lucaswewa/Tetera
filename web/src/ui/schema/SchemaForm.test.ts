import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import { given, initial, read, type Schema, type Value } from './schema'
import SchemaForm from './SchemaForm.vue'

/** Words of the test's own: `ui/` doesn't reach for the app's strings. */
const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        controls: {
          schema: {
            needed: 'needed',
            item: '{label} {n}',
            up: 'up {item}',
            down: 'down {item}',
            remove: 'remove {item}',
            notJson: 'not JSON',
          },
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

const object = (properties: Schema, required = Object.keys(properties)): Schema => ({
  type: 'object',
  properties,
  required,
})
const PLACE = object({ name: { type: 'string' }, x: { type: 'number' } })
const AT: Schema = {
  oneOf: [
    { properties: { at: { const: 'never' } }, description: 'Not at all.' },
    object({ at: { const: 'every' }, tiles: { type: 'integer', default: 3, minimum: 1 } }),
  ],
}

const mounted: { unmount: () => void }[] = []
afterEach(() => mounted.splice(0).forEach((form) => form.unmount()))

/** A form of `schema` in the page, its value kept as a page keeps it. */
function show(schema: Schema, value?: Value) {
  const field = read(schema)
  const form = mount(SchemaForm, {
    props: {
      field,
      label: 'The form',
      modelValue: value ?? initial(field),
      'onUpdate:modelValue': (now: Value) => void form.setProps({ modelValue: now }),
    },
    global: { plugins: [strings()] },
    attachTo: document.body,
  })
  mounted.push(form)
  const at = (path: string) => form.get(`[data-field="${path}"]`)
  return {
    form,
    at,
    has: (path: string) => form.find(`[data-field="${path}"]`).exists(),
    value: () => given(form.props('modelValue')!),
    /** Types `text` in the field at `path`, and leaves it. */
    async type(path: string, text: string) {
      const input = at(path).get('input, textarea')
      await input.setValue(text)
      await input.trigger('blur')
    },
    /** Chooses by what the chooser tells, as its list is the browser's to open. */
    async choose(path: string, value: string) {
      at(path).getComponent({ name: 'Select' }).vm.$emit('update:modelValue', value)
      await flushPromises()
    },
    async press(label: string) {
      const button = form
        .findAll('button')
        .find((b) => b.attributes('aria-label') === label || b.text() === label)
      await button!.trigger('click')
      await flushPromises()
    },
    async check() {
      const ready = form.vm.check()
      await flushPromises()
      return ready
    },
    focused: () => document.activeElement?.closest('[data-field]')?.getAttribute('data-field'),
  }
}

describe('a form from a schema', () => {
  it('is a group by its name, its fields labelled and described', () => {
    const { form, at } = show(object({ x: { type: 'number', description: 'Its x.' } }))
    expect(form.attributes('aria-label')).toBe('The form')
    const input = at('x').get('input')
    expect(form.get(`label[for="${input.attributes('id')}"]`).text()).toBe('x')
    expect(form.get(`#${input.attributes('aria-describedby')!.split(' ')[0]}`).text()).toBe(
      'Its x.',
    )
  })

  it('takes what is typed, switched and chosen into its value', async () => {
    const all = show(
      object({
        x: { type: 'number' },
        name: { type: 'string' },
        notes: { type: 'string', contentMediaType: 'text/markdown' },
        on: { type: 'boolean' },
        mode: { enum: ['a', 'b'] },
        raw: {},
        box: PLACE,
        size: { type: 'array', items: { type: 'number' }, minItems: 2, maxItems: 2 },
      }),
    )
    await all.type('x', '2.5')
    await all.type('name', 'n')
    expect(all.at('name').find('textarea').exists()).toBe(false)
    expect(all.at('notes').get('textarea').attributes('rows')).toBe('5')
    await all.type('notes', '# A\n\nB')
    await all.at('on').get('[role="switch"]').trigger('click')
    await all.choose('mode', 'b')
    await all.type('raw', '{"a": [1]}')
    await all.type('box.x', '7')
    await all.type('size.1', '9')
    expect(all.value()).toEqual({
      x: 2.5,
      name: 'n',
      notes: '# A\n\nB',
      on: true,
      mode: 'b',
      raw: { a: [1] },
      box: { name: '', x: 7 },
      size: [null, 9],
    })
  })

  it('unsets what may be as it is emptied, chosen so, or cleared, and as its schema has it', async () => {
    const some = object(
      {
        z: { type: ['number', 'null'], default: 1 },
        out: { type: 'number' },
        note: { type: ['string', 'null'] },
        sure: { type: ['boolean', 'null'] },
        mode: { anyOf: [{ enum: ['a'] }, { type: 'null' }] },
        box: { anyOf: [PLACE, { type: 'null' }] },
      },
      [],
    )
    const all = show(some)
    expect(all.value()).toEqual({ z: 1, note: null, sure: null, mode: null, box: null })
    expect(all.has('box.x')).toBe(false)
    expect(all.at('z').get('input').attributes('placeholder')).toBe('controls.schema.unset')
    await all.type('out', '5')
    await all.type('note', 'n')
    await all.choose('sure', 'off')
    await all.choose('mode', 'a')
    await all.press('controls.schema.set')
    await all.type('box.x', '3')
    expect(all.value()).toEqual({
      z: 1,
      out: 5,
      note: 'n',
      sure: false,
      mode: 'a',
      box: { name: '', x: 3 },
    })
    for (const path of ['z', 'out', 'note']) await all.type(path, '')
    for (const path of ['sure', 'mode']) await all.choose(path, ' unset')
    await all.press('controls.schema.clear')
    expect(all.value()).toEqual({ z: null, note: null, sure: null, mode: null, box: null })
  })

  it("has a variant's fields, anew as another is chosen, and what is said of it", async () => {
    const all = show(object({ at: { ...AT, description: 'When.' } }))
    expect(all.has('at.tiles')).toBe(false)
    expect(all.at('at').get('.hint').text()).toBe('When. Not at all.')
    await all.choose('at', 'every')
    expect(all.value()).toEqual({ at: { at: 'every', tiles: 3 } })
    await all.type('at.tiles', '5')
    expect(all.value()).toEqual({ at: { at: 'every', tiles: 5 } })
    await all.type('at.tiles', '1.5')
    expect(all.value(), 'a count').toEqual({ at: { at: 'every', tiles: 5 } })
    await all.choose('at', 'never')
    expect(all.value()).toEqual({ at: { at: 'never' } })
  })

  it('may itself be one of a few, its tag its label', async () => {
    const all = show(AT)
    expect(all.form.get('label').text()).toBe('at')
    await all.choose('', 'every')
    expect(all.value()).toEqual({ at: 'every', tiles: 3 })
  })

  it('may be of a schema that says nothing: JSON, named as the form is', async () => {
    const all = show({})
    const input = all.form.get('textarea')
    expect(all.form.get(`label[for="${input.attributes('id')}"]`).text()).toBe('The form')
    await all.type('', '{"a": 1}')
    expect(all.value()).toEqual({ a: 1 })
  })

  it('puts the rest under More settings, if some are required and it hides two or more', () => {
    const under = (properties: string[], required: string[]) => {
      const every = Object.fromEntries(properties.map((name) => [name, { type: 'number' }]))
      const { form } = show(object(every, required))
      return form.findAll('details [data-field]').map((f) => f.attributes('data-field'))
    }
    expect(under(['a', 'b', 'c'], ['b'])).toEqual(['a', 'c'])
    expect(under(['a', 'b'], ['b'])).toEqual([])
    expect(under(['a', 'b', 'c'], [])).toEqual([])
  })
})

describe('a list', () => {
  const LIST = object({ places: { type: 'array', items: PLACE } })
  const three = { places: ['a', 'b', 'c'].map((name, x) => ({ name, x })) }
  const order = (now: unknown) => (now as typeof three).places.map((place) => place.name).join('')

  it('adds an item at its end, and takes the focus to it', async () => {
    const all = show(LIST)
    await all.press('controls.schema.add')
    expect(all.value()).toEqual({ places: [{ name: '', x: null }] })
    expect(all.focused()).toBe('places.0.name')
  })

  it('moves an item, what is typed in it going with it, and the focus', async () => {
    const all = show(LIST, three)
    expect(all.at('places.0').get('legend').text()).toBe('Places 1')
    await all.type('places.1.x', 'q')
    await all.press('down Places 2')
    expect(order(all.value())).toBe('acb')
    expect(all.at('places.2.x').get('input').element.value).toBe('q')
    expect(document.activeElement?.getAttribute('aria-label'), 'the last goes no further').toBe(
      'up Places 3',
    )
    await all.press('up Places 3')
    expect(order(all.value())).toBe('abc')
    expect(document.activeElement?.getAttribute('aria-label')).toBe('up Places 2')
    expect(all.at('places.1.x').get('input').element.value).toBe('q')
  })

  it('removes an item, the focus to the next, then the last, then Add', async () => {
    const all = show(LIST, three)
    const at = () => document.activeElement?.getAttribute('aria-label')
    await all.type('places.2.x', 'q')
    await all.press('remove Places 2')
    expect(order(all.value())).toBe('ac')
    expect(all.at('places.1.x').get('input').element.value, 'what was typed goes too').toBe('q')
    expect(at()).toBe('remove Places 2')
    await all.press('remove Places 2')
    expect(order(all.value())).toBe('a')
    expect(at()).toBe('remove Places 1')
    await all.press('remove Places 1')
    expect(document.activeElement?.matches('button.add')).toBe(true)
  })

  it('has as many as its value, when that is set from outside', async () => {
    const all = show(LIST)
    await all.form.setProps({ modelValue: three })
    expect(all.at('places.2.name').get('input').element.value).toBe('c')
    await all.type('places.1.x', 'q')
    await all.press('down Places 2')
    expect(all.at('places.2.x').get('input').element.value).toBe('q')
  })
})

describe('a form checked', () => {
  const FORM = object(
    { name: { type: 'string' }, x: { type: 'number' }, a: { type: 'number', minimum: 0 }, b: {} },
    ['name', 'x'],
  )

  it('says what it lacks only once checked, at each field, and goes to the first', async () => {
    const all = show(FORM)
    expect(all.form.text()).not.toContain('needed')
    expect(await all.check()).toBe(false)
    expect(all.form.findAll('.error').map((e) => e.text())).toEqual(['needed', 'needed'])
    expect(all.focused()).toBe('name')
    await all.type('name', 'n')
    expect(all.form.findAll('.error')).toHaveLength(1)
    await all.type('x', '1')
    expect(await all.check()).toBe(true)
  })

  it('goes to a list that has too few, by its button', async () => {
    const all = show(object({ places: { type: 'array', items: PLACE, minItems: 1 } }), {
      places: [],
    })
    expect(await all.check()).toBe(false)
    expect(document.activeElement?.matches('button.add')).toBe(true)
    const group = all.at('places')
    expect(group.get('.error').text()).toBe('needed')
    expect(group.attributes('aria-describedby')).toBe(group.get('.error').attributes('id'))
  })

  it("isn't ready while what is typed is refused, and opens what that is in", async () => {
    const all = show(FORM, { name: 'n', x: 1, a: 1, b: undefined })
    await all.type('a', '-1')
    expect(await all.check()).toBe(false)
    expect(all.form.get('details').element.open).toBe(true)
    expect(all.focused()).toBe('a')
    await all.type('a', '2')
    expect(await all.check()).toBe(true)
    await all.type('b', '{')
    expect(all.at('b').text()).toContain('not JSON')
    expect(await all.check()).toBe(false)
    await all.type('b', '{}')
    expect(await all.check()).toBe(true)
    expect(all.value()).toEqual({ name: 'n', x: 1, a: 2, b: {} })
  })

  it('waits no more for a refused field that has gone', async () => {
    const all = show(object({ at: AT }), { at: { at: 'every', tiles: 1 } })
    await all.type('at.tiles', '0')
    expect(await all.check()).toBe(false)
    await all.choose('at', 'never')
    expect(await all.check()).toBe(true)
  })

  it("shows a server's refusal at the field it names, opened and focused, else above it", async () => {
    const all = show(FORM, { name: 'n', x: 1, a: 1, b: 1 })
    const above = () => all.form.get('[role="alert"]').text()
    await all.form.setProps({ refused: 'its a is 2 or more' })
    await flushPromises()
    expect(all.at('a').get('.error').text()).toBe('its a is 2 or more')
    expect(all.focused()).toBe('a')
    expect(all.form.get('details').element.open).toBe(true)
    expect(above()).toBe('')
    await all.form.setProps({ refused: 'the stage is busy' })
    expect(above()).toBe('the stage is busy')
    expect(all.form.find('.error').exists()).toBe(false)
    await all.form.setProps({ refused: undefined })
    expect(above()).toBe('')
  })

  it("shows a check's problems at the fields their pointers name, the rest above, and takes no focus", async () => {
    const list = { type: 'array', items: { type: 'number' } }
    const all = show(object({ n: { type: 'number' }, box: PLACE, at: AT, list }), {
      n: 1,
      box: { name: 'n', x: 1 },
      at: { at: 'never' },
      list: [1, 2],
    })
    ;(document.activeElement as HTMLElement | null)?.blur()
    await all.form.setProps({
      problems: [
        { pointer: '/box/x', message: 'x too far' },
        { pointer: '/box/x', message: 'and too low' },
        { pointer: '/list/1', message: 'second wrong' },
        { pointer: '/list/2', message: 'past the end' },
        { pointer: '/at/tiles', message: 'not chosen' },
        { pointer: '/a~1b', message: 'no such field' },
        { pointer: '', message: 'all wrong' },
      ],
    })
    await flushPromises()
    expect(all.at('box.x').get('.error').text()).toBe('x too far and too low')
    expect(all.at('list.1').get('.error').text()).toBe('second wrong')
    expect(all.form.findAll('.problem').map((p) => p.text())).toEqual([
      'past the end',
      'not chosen',
      'no such field',
      'all wrong',
    ])
    expect(all.focused()).toBeUndefined()
    // The variant chosen whose field it names: there now.
    await all.choose('at', 'every')
    expect(all.at('at.tiles').get('.error').text()).toBe('not chosen')
  })

  it('goes to the first control of an object that is refused whole', async () => {
    const all = show(object({ n: { type: 'number' }, box: PLACE }), {
      n: 1,
      box: { name: 'n', x: 1 },
    })
    await all.form.setProps({ refused: '`box` is too far' })
    await flushPromises()
    expect(all.at('box').get('.error').text()).toBe('`box` is too far')
    expect(all.focused()).toBe('box.name')
  })

  it('waits, all of it, when it is disabled', async () => {
    const all = show(FORM)
    expect(all.form.attributes('disabled')).toBeUndefined()
    await all.form.setProps({ disabled: true })
    expect(all.form.attributes('disabled')).toBeDefined()
  })
})
