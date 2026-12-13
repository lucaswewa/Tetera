// The Workspace's recipes (P4.09a′) over a server by hand: the library, Tetera's own marked and the
// user's with when each changed, kept current; a recipe opened at its address, in running order, and
// one begun from nothing; its inputs added, renamed and retyped; steps added from the palette,
// renamed, moved by button and by key, and removed, what is left unfed marked; outputs renamed and
// removed; and undo and redo, by button and by key, the focus kept on what is edited.
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, nextTick } from 'vue'
import { createI18n } from 'vue-i18n'
import { createMemoryHistory, createRouter, RouterView } from 'vue-router'
import { pipelineWorld, savedOf } from '../../../test/pipeline'
import { STOCK_RECIPES } from '../../../test/recipes'
import Select from '../../ui/Select.vue'
import { EVERY } from './library'
import RecipesTab from './RecipesTab.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        recipes: {
          readOnly: 'read only',
          changed: 'changed {time}',
          noneYours: 'none of yours',
          untitled: 'untitled',
          stockNote: 'stock',
          unopened: '{name} unopened: {why}',
          opening: 'opening {name}',
          noName: 'no name',
          taken: 'taken',
          nothing: 'nothing',
          feedOf: '{port} of {id}',
          outputFrom: 'feeds {name}',
          parameters: 'parameters',
          noParameters: 'none',
          version: 'version',
          latest: 'latest {version}',
          versionMissing: '{version} missing',
          lacking: 'lacks {fields}',
          addOutput: 'add output',
          json: 'json',
          unfed: { nothing: 'unfed', gone: '{source} gone', later: '{source} later' },
          notANode: 'not a node',
          moveUp: 'up {id}',
          moveDown: 'down {id}',
          removeStep: 'remove {id}',
          removeInput: 'remove input {name}',
          removeOutput: 'remove output {name}',
          addInput: 'add input',
          addStep: 'add step',
          begin: 'new',
          undo: 'undo',
          redo: 'redo',
          palette: { none: 'no match', unavailable: 'unavailable: {why}' },
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

// The timers faked, but not the clock: Vue drops an event no later than its handler was attached.
beforeEach(
  () =>
    void vi.useFakeTimers({
      toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'],
    }),
)
afterEach(() => void vi.useRealTimers())

/** The tab at `path` over a server by hand. */
async function tab(world = pipelineWorld(), path = '/workspace') {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/workspace/:recipe?', name: 'workspace', component: RecipesTab }],
  })
  await router.push(path)
  const shown = mount(defineComponent({ render: () => h(RouterView) }), {
    global: { plugins: [strings(), createPinia(), router], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  return { world, router, shown, ...parts(shown) }
}

function parts(shown: VueWrapper) {
  const button = (label: string) => {
    const found = shown
      .findAll('button')
      .find((one) => one.attributes('aria-label') === label || one.text() === label)
    if (found === undefined) throw new Error(`no button ${label}`)
    return found
  }
  return {
    button,
    /** Clicks a button as a person does: the focus on it first. */
    async press(label: string) {
      const found = button(label)
      ;(found.element as HTMLButtonElement).focus()
      await found.trigger('click')
      await flushPromises()
    },
    steps: () =>
      shown.findAll<HTMLElement>('[data-step]').map((one) => one.attributes('data-step')),
    unfed: () =>
      shown.findAll('[data-unfed]').map((one) => {
        const at = one.element.closest('[data-step], [data-output]') as HTMLElement
        return `${at.dataset.step ?? at.dataset.output}: ${one.get('.why').text()}`
      }),
    /** What feeds what `selector` finds, as its chooser shows it. */
    source: (selector: string) => shown.get(`${selector} [role="combobox"]`).text(),
    focused: () => {
      const at = document.activeElement as HTMLElement | null
      const part = at?.closest<HTMLElement>('[data-step], [data-input], [data-output]')
      return part ? Object.values(part.dataset)[0] : (at?.textContent?.trim() ?? at?.tagName)
    },
    /** Types `text` in the name field of what `selector` finds, and is done with it. */
    async name(selector: string, text: string) {
      const field = shown.get<HTMLInputElement>(`${selector} input`)
      field.element.focus()
      await field.setValue(text)
      await field.trigger('change')
      await flushPromises()
      return field
    },
    /** Presses `key` where the focus is; the event, to see whether it was taken. */
    async key(key: string, options: KeyboardEventInit = {}) {
      const event = new KeyboardEvent('keydown', {
        key,
        bubbles: true,
        cancelable: true,
        ...options,
      })
      ;(document.activeElement ?? document.body).dispatchEvent(event)
      await flushPromises()
      return event
    },
  }
}

describe('the library', () => {
  it('lists Tetera’s own, read only, then the user’s with when each changed, kept current', async () => {
    const world = pipelineWorld()
    world.world.recipes.push(savedOf({ ...STOCK_RECIPES.denoise!, name: 'my denoise' }))
    const { shown, router } = await tab(world)
    const links = () =>
      shown.findAll('a[data-recipe]').map((a) => [a.attributes('data-recipe'), a.text()])
    expect(links()).toEqual([
      ['live chain', 'live chainread only'],
      ['crop and measure', 'crop and measureread only'],
      ['denoise', 'denoiseread only'],
      ['denoise and colour', 'denoise and colourread only'],
      ['raw-to-colour', 'raw-to-colourread only'],
      ['my denoise', expect.stringMatching(/^my denoisechanged 2026-12-13 \d\d:05:07$/)],
    ])
    expect(shown.get('a[data-recipe="denoise"]').attributes('href')).toBe('/workspace/denoise')
    // One saved after the tab opened comes in at the next read.
    world.world.recipes.push(savedOf({ ...STOCK_RECIPES.denoise!, name: 'later' }))
    await vi.advanceTimersByTimeAsync(EVERY)
    await flushPromises()
    expect(links().at(-1)?.[0]).toBe('later')
    // The user's own opened: not said to be Tetera's.
    await router.push('/workspace/my denoise')
    await flushPromises()
    expect(shown.get('h2#recipe-heading').text()).toBe('my denoise')
    expect(shown.find('.note').exists()).toBe(false)
    // None of the user's yet.
    const bare = await tab()
    expect(bare.shown.text()).toContain('none of yours')
  })

  it('opens a recipe at its address, in running order, and comes back to it', async () => {
    const { shown, router, steps, world } = await tab(
      pipelineWorld(),
      '/workspace/crop and measure',
    )
    expect(shown.get('h2#recipe-heading').text()).toBe('crop and measure')
    expect(steps()).toEqual(['crop', 'measure'])
    expect(shown.get('.note').text()).toBe('stock')
    expect(shown.get('a[aria-current="page"]').attributes('data-recipe')).toBe('crop and measure')
    // The tab left and come back to at its own address: the recipe open, not read again.
    await router.push('/workspace')
    await flushPromises()
    expect(router.currentRoute.value.fullPath).toBe('/workspace/crop%20and%20measure')
    expect(world.opened()).toEqual(['crop and measure'])
    // Every stock recipe opens.
    for (const name of ['live chain', 'denoise', 'denoise and colour', 'raw-to-colour']) {
      await router.push(`/workspace/${name}`)
      await flushPromises()
      expect(shown.get('h2#recipe-heading').text()).toBe(name)
    }
    // While another is read, the one open isn't shown as if it were it.
    let go = () => {}
    world.world.slow['crop and measure'] = new Promise<void>((resolve) => (go = resolve))
    await router.push('/workspace/crop and measure')
    await flushPromises()
    expect(shown.find('h2#recipe-heading').exists()).toBe(false)
    expect(shown.get('.view [role="status"]').text()).toBe('opening crop and measure')
    go()
    await flushPromises()
    expect(shown.get('h2#recipe-heading').text()).toBe('crop and measure')
  })

  it('begins one from nothing, and says why one can’t be opened', async () => {
    const world = pipelineWorld()
    world.world.refuses.denoise = 'internal: the disk is gone'
    const { shown, router, press, steps } = await tab(world, '/workspace/denoise')
    expect(shown.get('[role="alert"]').text()).toContain('denoise unopened: ')
    expect(shown.get('[role="alert"]').text()).toContain('the disk is gone')
    await press('new')
    expect(router.currentRoute.value.fullPath).toBe('/workspace')
    expect(shown.get('h2#recipe-heading').text()).toBe('untitled')
    expect([steps(), shown.find('.note').exists()]).toEqual([[], false])
    expect(shown.find('a[aria-current]').exists()).toBe(false)
  })
})

describe('the editor', () => {
  it('adds, renames, retypes and removes inputs, a name refused while it is wrong', async () => {
    const { shown, press, name, focused, key, source, unfed } = await tab(
      pipelineWorld(),
      '/workspace/crop and measure',
    )
    await press('add input')
    expect(focused()).toBe('input')
    const inputs = () => shown.findAll('[data-input]').map((one) => one.attributes('data-input'))
    expect(inputs()).toEqual(['frame', 'input'])
    // Wrong names said, and not given; Escape puts the name back.
    for (const [text, why] of [
      ['', 'no name'],
      ['a.b', 'no name'],
      ['frame', 'taken'],
      ['crop', 'taken'],
    ]) {
      await name('[data-input="input"]', text!)
      expect(shown.get('[data-input="input"] .part-name').text(), text).toContain(why)
      expect(inputs()).toEqual(['frame', 'input'])
    }
    await key('Escape')
    expect(shown.get<HTMLInputElement>('[data-input="input"] input').element.value).toBe('input')
    expect(shown.get('[data-input="input"] .part-name').text()).not.toContain('taken')
    // Renamed, and what used it follows; the focus stays in its field.
    await name('[data-input="frame"]', 'picture')
    expect(inputs()).toEqual(['picture', 'input'])
    expect(focused()).toBe('picture')
    expect(source('[data-step="crop"] [data-port="image"]')).toBe('picture')
    // Retyped: a raw frame, then an image again, as it starts.
    const kind = () => shown.get('[data-input="input"]').findAllComponents(Select)[0]!
    kind().vm.$emit('update:modelValue', 'raw')
    await flushPromises()
    expect(shown.get('[data-input="input"]').findAllComponents(Select)).toHaveLength(1)
    kind().vm.$emit('update:modelValue', 'image')
    await flushPromises()
    const [, channels, samples] = shown.get('[data-input="input"]').findAllComponents(Select)
    expect([channels!.props('modelValue'), samples!.props('modelValue')]).toEqual(['3', 'u16'])
    channels!.vm.$emit('update:modelValue', '1')
    await flushPromises()
    shown
      .get('[data-input="input"]')
      .findAllComponents(Select)[2]!
      .vm.$emit('update:modelValue', 'f32')
    await flushPromises()
    const after = shown.get('[data-input="input"]').findAllComponents(Select)
    expect([after[1]!.props('modelValue'), after[2]!.props('modelValue')]).toEqual(['1', 'f32'])
    // Removed: what used it is marked.
    await press('remove input picture')
    expect(inputs()).toEqual(['input'])
    expect(unfed()).toEqual(['crop: picture gone'])
  })

  it('adds a step from the palette, searched, the focus on it once added', async () => {
    const world = pipelineWorld()
    const stock = world.world.catalogue
    const crop = stock.find(({ id }) => id === 'tetera.crop')!
    world.world.catalogue = [
      ...stock,
      { ...crop, version: 2, summary: 'The part inside a Rectangle' },
      { ...stock[0]!, id: 'ext.gone', summary: 'gone', unavailable: 'its extension failed' },
    ]
    let go = () => {}
    world.world.catalogueAfter = new Promise<void>((resolve) => (go = resolve))
    const { shown, button, press, steps, focused, key, source, unfed } = await tab(
      world,
      '/workspace/crop and measure',
    )
    // Nothing to add from until the nodes are read.
    expect(button('add step').attributes('disabled')).toBeDefined()
    go()
    await flushPromises()
    await press('add step')
    expect(document.activeElement).toBe(shown.get('.palette input').element)
    // Each node once, by its id, at its latest version; one unavailable disabled, and why.
    const nodes = () => shown.findAll('[data-node]').map((one) => one.attributes('data-node'))
    const ids = [...new Set(stock.map(({ id }) => id))]
    expect(nodes()).toEqual(['ext.gone', ...ids].sort())
    expect(shown.get('[data-node="tetera.crop"]').text()).toContain('The part inside a Rectangle')
    expect(shown.get('[data-node="ext.gone"]').attributes('disabled')).toBeDefined()
    expect(shown.get('[data-node="ext.gone"]').text()).toContain(
      'unavailable: its extension failed',
    )
    // Down from the search skips what can't be chosen.
    await key('ArrowDown')
    expect(document.activeElement).toBe(shown.get(`[data-node="${ids.sort()[0]}"]`).element)
    await key('ArrowUp')
    expect(document.activeElement).toBe(shown.get('.palette input').element)
    // Not past either end.
    await key('ArrowUp')
    expect(document.activeElement).toBe(shown.get('.palette input').element)
    // Searched by id, or by what it does, in any case, the spaces around it let be.
    await shown.get('.palette input').setValue('BILAT')
    expect(nodes()).toEqual(['tetera.bilateral'])
    await shown.get('.palette input').setValue(' rectangle ')
    expect(nodes()).toEqual(['tetera.crop'])
    await key('ArrowDown')
    expect(document.activeElement).toBe(shown.get('[data-node="tetera.crop"]').element)
    await key('ArrowDown')
    expect(document.activeElement).toBe(shown.get('[data-node="tetera.crop"]').element)
    await key('ArrowUp')
    expect(document.activeElement).toBe(shown.get('.palette input').element)
    await shown.get('.palette input').setValue('nothing at all')
    expect(shown.get('.palette').text()).toContain('no match')
    // Escape closes it, the focus back on its button.
    await key('Escape')
    expect(shown.find('.palette').exists()).toBe(false)
    expect(focused()).toBe('add step')
    // Chosen: added at the end with an id of its own, the focus in it.
    await press('add step')
    await shown.get('[data-node="tetera.crop"]').trigger('click')
    await flushPromises()
    expect(steps()).toEqual(['crop', 'measure', 'crop_2'])
    expect(focused()).toBe('crop_2')
    expect(unfed()).toEqual(['crop_2: unfed'])
    expect(source('[data-step="crop_2"] [data-port="image"]')).toBe('nothing')
  })

  it('renames steps, what used them following, an id refused while it is another’s', async () => {
    const { shown, press, name, steps, focused, key, source } = await tab(
      pipelineWorld(),
      '/workspace/crop and measure',
    )
    // Its parameters as they are, or that it takes none.
    expect(shown.get('[data-parameters="crop"] summary').text()).toContain('"width":256')
    expect(shown.get('[data-parameters="measure"]').text()).toBe('parametersnone')
    await name('[data-step="crop"]', 'frame')
    expect(shown.get('[data-step="crop"] .part-name').text()).toContain('taken')
    // Its own id is no other's.
    await name('[data-step="crop"]', 'crop')
    expect(shown.get('[data-step="crop"] .part-name').text()).not.toContain('taken')
    await name('[data-step="crop"]', 'cut')
    expect(steps()).toEqual(['cut', 'measure'])
    expect(focused()).toBe('cut')
    expect(source('[data-step="measure"] [data-port="image"]')).toBe('cut.image')
    expect(source('[data-output="cropped"]')).toBe('cut.image')
    // The id it gave up taken by a new step: each its own.
    await press('add step')
    await shown.get('[data-node="tetera.crop"]').trigger('click')
    await flushPromises()
    expect(steps()).toEqual(['cut', 'measure', 'crop'])
    expect(focused()).toBe('crop')
    // Moved above the step that had its id: each field still its own step's.
    await key('ArrowUp', { altKey: true })
    await key('ArrowUp', { altKey: true })
    expect(steps()).toEqual(['crop', 'cut', 'measure'])
    const fields = shown.findAll<HTMLInputElement>('[data-step] .part-name input')
    expect(fields.map((one) => one.element.value)).toEqual(['crop', 'cut', 'measure'])
    expect(focused()).toBe('crop')
  })

  it('names and summarises the recipe, each change one to undo', async () => {
    const { shown, press } = await tab(pipelineWorld(), '/workspace/crop and measure')
    const [named, summary] = shown.findAll<HTMLInputElement>('.about input')
    await named!.setValue('my crop')
    await named!.trigger('change')
    await summary!.setValue('a smaller crop')
    await summary!.trigger('change')
    await flushPromises()
    expect(shown.get('h2#recipe-heading').text()).toBe('my crop')
    expect(summary!.element.value).toBe('a smaller crop')
    await press('undo')
    expect(shown.get('h2#recipe-heading').text()).toBe('my crop')
    expect(summary!.element.value).toContain('A 256 × 256 crop')
    await press('undo')
    expect(shown.get('h2#recipe-heading').text()).toBe('crop and measure')
  })

  it('moves steps by button and by key, the focus with them, and marks what is fed from below', async () => {
    const { shown, button, press, steps, unfed, focused, key } = await tab(
      pipelineWorld(),
      '/workspace/denoise',
    )
    expect(button('up smooth').attributes('disabled')).toBeDefined()
    expect(button('down show').attributes('disabled')).toBeDefined()
    await press('down smooth')
    expect(steps()).toEqual(['show', 'smooth'])
    expect(unfed()).toEqual(['show: smooth.image later'])
    // Alt and an arrow, from anywhere in the step: the focus goes with it.
    shown.get<HTMLInputElement>('[data-step="smooth"] input').element.focus()
    await key('ArrowUp', { altKey: true })
    expect([steps(), focused()]).toEqual([['smooth', 'show'], 'smooth'])
    expect(unfed()).toEqual([])
    // Not past either end.
    await key('ArrowUp', { altKey: true })
    expect(steps()).toEqual(['smooth', 'show'])
    await key('ArrowDown', { altKey: true })
    await key('ArrowDown', { altKey: true })
    expect([steps(), focused()]).toEqual([['show', 'smooth'], 'smooth'])
  })

  it('removes a step, marking what used it, the focus on the step after', async () => {
    const { shown, press, name, steps, unfed, focused } = await tab(
      pipelineWorld(),
      '/workspace/denoise',
    )
    await press('remove smooth')
    expect(steps()).toEqual(['show'])
    expect(unfed()).toEqual(['show: smooth.image gone', 'smooth: smooth.image gone'])
    expect(focused()).toBe('show')
    await press('remove show')
    expect(focused()).toBe('add step')
    // The outputs: renamed, not to another's name, and removed.
    const outputs = () => shown.findAll('[data-output]').map((one) => one.attributes('data-output'))
    expect(outputs()).toEqual(['smooth', 'show'])
    await name('[data-output="show"]', 'smooth')
    expect(shown.get('[data-output="show"] .part-name').text()).toContain('taken')
    await name('[data-output="show"]', 'shown')
    expect(outputs()).toEqual(['smooth', 'shown'])
    expect(focused()).toBe('shown')
    await press('remove output shown')
    expect(outputs()).toEqual(['smooth'])
  })

  it('undoes and redoes by button and by key, but not in a text field, the focus kept', async () => {
    const { shown, button, press, steps, focused, key, name } = await tab(
      pipelineWorld(),
      '/workspace/denoise',
    )
    expect(button('undo').attributes('disabled')).toBeDefined()
    await press('remove smooth')
    await press('undo')
    expect(steps()).toEqual(['smooth', 'show'])
    // Undone to its start, the button is disabled: the focus goes to the heading.
    expect(document.activeElement).toBe(shown.get('h2#recipe-heading').element)
    await press('redo')
    expect(steps()).toEqual(['show'])
    // By key, from the heading.
    shown.get<HTMLElement>('h2#recipe-heading').element.focus()
    expect((await key('z', { ctrlKey: true })).defaultPrevented).toBe(true)
    expect(steps()).toEqual(['smooth', 'show'])
    await key('Z', { ctrlKey: true, shiftKey: true })
    expect(steps()).toEqual(['show'])
    await key('z', { metaKey: true })
    expect(steps()).toEqual(['smooth', 'show'])
    await key('y', { ctrlKey: true })
    expect(steps()).toEqual(['show'])
    // Ctrl with another key is the browser's.
    expect((await key('a', { ctrlKey: true })).defaultPrevented).toBe(false)
    // In a text field, Ctrl+Z is the field's own.
    await name('[data-step="show"]', 'look')
    await key('z', { ctrlKey: true })
    expect(steps()).toEqual(['look'])
    expect(focused()).toBe('look')
    // Alt with it is no undo.
    shown.get<HTMLElement>('h2#recipe-heading').element.focus()
    await key('z', { ctrlKey: true, altKey: true })
    expect(steps()).toEqual(['look'])
    await nextTick()
  })
})

describe('a step fed and set', () => {
  /** The values a chooser offers, in order. */
  const offered = (shown: VueWrapper, selector: string) =>
    (shown.get(selector).getComponent(Select).props('options') as readonly { value: string }[]).map(
      ({ value }) => value,
    )
  const choose = async (shown: VueWrapper, selector: string, value: string) => {
    shown.get(selector).getComponent(Select).vm.$emit('update:modelValue', value)
    await flushPromises()
  }
  /** The recipe as the page's JSON has it. */
  const json = (shown: VueWrapper) =>
    JSON.parse(shown.get('.recipe-json pre').text()) as {
      nodes: { id: string; version?: number; params: object; inputs: object }[]
      outputs: object
    }

  it('feeds a step’s input only from what is of a type it takes, above it', async () => {
    const { shown, press, steps, unfed, source } = await tab(
      pipelineWorld(),
      '/workspace/raw-to-colour',
    )
    expect(steps()).toEqual(['less_dark', 'even', 'rgb', 'colour'])
    // Demosaicking takes a raw frame: the recipe's three, and the raw steps above it.
    const rgb = '[data-step="rgb"] [data-port="raw"]'
    expect(offered(shown, rgb)).toEqual(['.', 'raw', 'dark', 'flat', 'less_dark.raw', 'even.raw'])
    // Colour takes an image: only the demosaicked one.
    const colour = '[data-step="colour"] [data-port="image"]'
    expect(offered(shown, colour)).toEqual(['.', 'rgb.image'])
    await choose(shown, rgb, 'less_dark.raw')
    expect(source(rgb)).toBe('less_dark.raw')
    expect(shown.find(`${rgb} .why`).exists()).toBe(false)
    expect(json(shown).nodes[2]!.inputs).toEqual({ raw: 'less_dark.raw' })
    // Fed by nothing: marked.
    await choose(shown, colour, '.')
    expect(unfed()).toEqual(['colour: unfed'])
    expect(json(shown).nodes[3]!.inputs).toEqual({})
    // What feeds it now kept among the choices when it isn't offered: the demosaicked image gone.
    await press('undo')
    await press('remove rgb')
    expect(offered(shown, colour)).toEqual(['.', 'rgb.image'])
    expect(unfed()).toEqual(['colour: rgb.image gone'])
  })

  it('chooses what feeds each output, and adds one from the last step’s output', async () => {
    const { shown, press, focused, source } = await tab(
      pipelineWorld(),
      '/workspace/crop and measure',
    )
    expect(offered(shown, '[data-output="cropped"]')).toEqual(['crop.image', 'measure.table'])
    await choose(shown, '[data-output="cropped"]', 'measure.table')
    expect(source('[data-output="cropped"]')).toBe('measure.table')
    expect(json(shown).outputs).toEqual({ statistics: 'measure.table', cropped: 'measure.table' })
    await press('add output')
    expect(focused()).toBe('output')
    expect(source('[data-output="output"]')).toBe('measure.table')
    await press('add output')
    expect(Object.keys(json(shown).outputs)).toEqual([
      'statistics',
      'cropped',
      'output',
      'output_2',
    ])
    // Without a step, nothing to add from.
    const bare = await tab(pipelineWorld())
    await bare.press('new')
    expect(bare.button('add output').attributes('disabled')).toBeDefined()
  })

  it('sets a step’s parameters by its form once it lacks nothing, an undo putting them back', async () => {
    const { shown, press, key } = await tab(pipelineWorld(), '/workspace/crop and measure')
    const crop = '[data-parameters="crop"]'
    const said = (at: string) => shown.get(`${at} summary code`).text()
    const field = (at: string, name: string) =>
      shown.get<HTMLInputElement>(`${at} [data-field="${name}"] input`)
    const type = async (at: string, name: string, text: string) => {
      await field(at, name).setValue(text)
      await field(at, name).trigger('blur')
      await flushPromises()
    }
    expect(field(crop, 'width').element.value).toBe('256')
    await type(crop, 'width', '128')
    expect(said(crop)).toBe('{"x":64,"y":64,"width":128,"height":256}')
    await press('undo')
    expect(said(crop)).toBe('{"x":64,"y":64,"width":256,"height":256}')
    expect(field(crop, 'width').element.value).toBe('256')
    // A new step's: not an edit until it lacks nothing.
    await press('add step')
    await shown.get('[data-node="tetera.crop"]').trigger('click')
    await flushPromises()
    const added = '[data-parameters="crop_2"]'
    await type(added, 'x', '1')
    expect(said(added)).toBe('{}')
    expect(shown.get(`${added} .lacking`).text()).toBe('lacks y, Width, Height')
    await type(added, 'y', '2')
    await type(added, 'width', '3')
    expect(json(shown).nodes[2]!.params).toEqual({})
    await type(added, 'height', '4')
    expect(said(added)).toBe('{"x":1,"y":2,"width":3,"height":4}')
    expect(shown.find(`${added} .lacking`).exists()).toBe(false)
    // Undone, the form is as the step is again.
    shown.get<HTMLElement>('h2#recipe-heading').element.focus()
    await key('z', { ctrlKey: true })
    expect(said(added)).toBe('{}')
    expect(field(added, 'x').element.value).toBe('')
    expect(shown.get(`${added} .lacking`).text()).toBe('lacks x, y, Width, Height')
    // What the schema says it is when left out, shown.
    await press('add step')
    await shown.get('[data-node="tetera.jpeg"]').trigger('click')
    await flushPromises()
    expect(field('[data-parameters="jpeg"]', 'quality').element.value).toBe('80')
    expect(said('[data-parameters="jpeg"]')).toBe('{}')
    await press('undo')
    // The same values again aren't an edit.
    await press('redo')
    await type(added, 'x', '1')
    await press('undo')
    expect(said(added)).toBe('{}')
  })

  it('chooses a step’s version: the latest, or one the catalogue has', async () => {
    const world = pipelineWorld()
    const crop = world.world.catalogue.find(({ id }) => id === 'tetera.crop')!
    // The catalogue's versions in any order.
    world.world.catalogue = [{ ...crop, version: 2 }, ...world.world.catalogue]
    const { shown } = await tab(world, '/workspace/crop and measure')
    const version = '[data-step="crop"] .version'
    const chooser = () => shown.get(version).getComponent(Select)
    expect(chooser().props('modelValue')).toBe('1')
    expect(chooser().props('options')).toEqual([
      { value: 'latest', label: 'latest 2' },
      { value: '1', label: '1' },
      { value: '2', label: '2' },
    ])
    await choose(shown, version, 'latest')
    expect(json(shown).nodes[0]).not.toHaveProperty('version')
    await choose(shown, version, '2')
    expect(json(shown).nodes[0]!.version).toBe(2)
    // One the catalogue hasn't: kept, and said.
    const old = pipelineWorld()
    const recipe = old.world.recipes.find(({ listed }) => listed.name === 'crop and measure')!
    recipe.recipe = {
      ...recipe.recipe,
      nodes: recipe.recipe.nodes.map((one) => (one.id === 'crop' ? { ...one, version: 3 } : one)),
    }
    const missing = await tab(old, '/workspace/crop and measure')
    expect(missing.shown.get(version).getComponent(Select).props('options')).toContainEqual({
      value: '3',
      label: '3 missing',
    })
    // None given, as the server may say: the latest.
    const unsaid = pipelineWorld()
    const own = unsaid.world.recipes.find(({ listed }) => listed.name === 'crop and measure')!
    own.recipe = {
      ...own.recipe,
      nodes: own.recipe.nodes.map((one) => (one.id === 'crop' ? { ...one, version: null } : one)),
    }
    // A node the catalogue hasn't: no versions to choose from.
    unsaid.world.catalogue = unsaid.world.catalogue.filter(({ id }) => id !== 'tetera.statistics')
    const latest = await tab(unsaid, '/workspace/crop and measure')
    expect(latest.shown.get(version).getComponent(Select).props('modelValue')).toBe('latest')
    expect(latest.shown.find('[data-step="measure"] .version').exists()).toBe(false)
  })
})
