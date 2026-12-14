// The reports page (P4.10d‴) over a server by hand: the library, Tetera's own and the user's with
// when each changed, kept current; a template opened at its address, and one begun from nothing;
// its name, what it makes and its title; blocks added of a kind, moved by button and by key, and
// removed, the focus following; a block set by its form, a line typed one edit once the focus
// leaves it; undo and redo, by button and by key; saved, as another, refused and deleted; and
// changes not dropped without asking. And (P4.10d⁗) *Make on…*, from a template's row or the
// editor, for a template as saved: datasets chosen, results among them, a report each, refused
// with why; the reports made followed in the pane, cancelled, failed, and linked once made.
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, disposePinia, type Pinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { createI18n } from 'vue-i18n'
import { createMemoryHistory, createRouter, RouterView } from 'vue-router'
import { datasetOf, projectOf } from '../../../test/gallery'
import { reportsWorld, savedOf, STOCK_TEMPLATES } from '../../../test/reports'
import Button from '../../ui/Button.vue'
import NameDialog from '../../ui/NameDialog.vue'
import Select from '../../ui/Select.vue'
import TextField from '../../ui/TextField.vue'
import { EVERY } from './library'
import ReportsPage from './ReportsPage.vue'
import TemplateEditor from './TemplateEditor.vue'
import type { Kind, Template } from './template'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        reports: {
          changed: 'changed {time}',
          noneYours: 'none of yours',
          untitled: 'untitled',
          stockNote: 'stock',
          unopened: '{name} unopened: {why}',
          opening: 'opening {name}',
          choose: 'choose',
          begin: 'new',
          undo: 'undo',
          redo: 'redo',
          save: 'save',
          saveAs: 'save as',
          delete: 'delete',
          name: 'name',
          summary: 'summary',
          title: 'title',
          placeholders: 'filled: {names}',
          addBlock: 'add',
          kind: 'kind',
          blockOf: 'block {n}, {kind}',
          moveUp: 'up {n}',
          moveDown: 'down {n}',
          removeBlock: 'remove {n}',
          lacking: 'lacks {fields}',
          noBlocks: 'no blocks',
          kinds: { heading: 'H', text: 'T', frame: 'F', chart: 'C', table: 'Tb', report: 'R' },
          why: {
            saving: 'saving',
            unnamed: 'unnamed',
            malformed: 'malformed',
            stock: 'stock name',
            taken: 'name taken',
            saved: 'as saved',
            unmade: 'unmade',
            changed: 'changed',
          },
          makeOn: 'make on',
          makeNamed: 'make {template}',
          make: {
            title: 'make {template}?',
            description: 'a report each',
            reading: 'reading',
            unread: 'unread: {why}',
            none: 'none to make it of',
            dataset: '{frames}, {time}',
            result: 'a result, {frames}, {time}',
            frames: 'one frame | {n} frames',
            refused: 'one refused | {n} refused',
            make: 'make | make one | make {n}',
          },
          made: {
            title: 'made',
            on: '{template} of {dataset}',
            cancel: 'cancel {template} of {dataset}',
            queued: 'waiting',
            running: 'running {percent}',
            cancelling: 'cancelling',
            cancelled: 'cancelled',
            failed: 'failed: {why}',
            succeeded: 'made',
            see: 'see it',
          },
          unsaved: 'unsaved: {why}',
          undeleted: 'undeleted: {why}',
          saveAsDialog: { title: 'save as?', description: 'a copy' },
          deleteDialog: { title: 'delete {name}?', description: 'gone for good' },
          leave: { title: 'drop {name}?', description: 'unsaved', confirm: 'drop' },
        },
        overlays: { cancel: 'cancel' },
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
// Each test's stores gone with it, and the listeners they put on the window.
const pinias: Pinia[] = []
afterEach(() => pinias.splice(0).forEach(disposePinia))
const mounted: VueWrapper[] = []
afterEach(() => mounted.splice(0).forEach((one) => one.unmount()))

const DATASET = "A dataset's summary"
const RECOGNITION = "Recognition's summary"
const MINE: Template = { ...STOCK_TEMPLATES[0]!, name: 'Mine', summary: 'Of mine.' }

/** The page at `path` over a server by hand. */
async function page(world = reportsWorld(), path = '/reports') {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/reports/:template?', name: 'reports', component: ReportsPage },
      { path: '/workspace', name: 'workspace', component: { render: () => null } },
      { path: '/report/:dataset/:artifact', name: 'report', component: { render: () => null } },
    ],
  })
  await router.push(path)
  const pinia = createPinia()
  pinias.push(pinia)
  const shown = mount(defineComponent({ render: () => h(RouterView) }), {
    global: { plugins: [strings(), pinia, router], provide: world.provide },
    attachTo: document.body,
  })
  mounted.push(shown)
  await flushPromises()
  return { world, router, shown, ...parts(shown) }
}

function parts(shown: VueWrapper) {
  /** A button of the page's or of its dialogs', which are drawn outside it: the last of that
   * label, a dialog's before the page's. */
  const button = (label: string) => {
    const found = shown
      .findAllComponents(Button)
      .filter((one) => one.props('label') === label)
      .at(-1)
    if (found !== undefined) return found
    const icon = shown.findAll('button').find((one) => one.attributes('aria-label') === label)
    if (icon === undefined) throw new Error(`no button ${label}`)
    return icon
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
    kinds: () =>
      shown.findAll<HTMLElement>('[data-block]').map((one) => one.attributes('data-kind')),
    heading: () => shown.get('#template-heading').text(),
    why: () => shown.get('#template-unsavable').text(),
    /** The block and the field in it that has the focus. */
    focused: () => {
      const at = document.activeElement as HTMLElement | null
      const block = at?.closest<HTMLElement>('[data-block]')?.dataset.block
      const what = at?.closest<HTMLElement>('[data-field]')?.dataset.field ?? at?.dataset.move
      return block === undefined ? (at?.textContent?.trim() ?? at?.tagName) : `${block} ${what}`
    },
    /** Types `text` in field `index` of the editor's about, and is done with it. */
    async about(index: number, text: string) {
      const field = shown.findAll<HTMLInputElement>('.about input')[index]!
      field.element.focus()
      await field.setValue(text)
      await field.trigger('change')
      await flushPromises()
    },
    /** A block of `kind` added. */
    async add(kind: Kind) {
      shown.get('.add').getComponent(Select).vm.$emit('update:modelValue', kind)
      await flushPromises()
      const adding = button('add')
      ;(adding.element as HTMLButtonElement).focus()
      await adding.trigger('click')
      await flushPromises()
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

const dialog = () => document.querySelector('[role="alertdialog"], [role="dialog"]')
const template = (shown: VueWrapper) => shown.getComponent(TemplateEditor).props('template')

describe('the library', () => {
  it('lists Tetera’s own, then the user’s with when each changed, kept current', async () => {
    const world = reportsWorld()
    world.world.templates.push(savedOf(MINE))
    const { shown } = await page(world)
    const links = () =>
      shown.findAll('a[data-template]').map((a) => [a.attributes('data-template'), a.text()])
    expect(links()).toEqual([
      [DATASET, `${DATASET}${STOCK_TEMPLATES[0]!.summary}`],
      [RECOGNITION, `${RECOGNITION}${STOCK_TEMPLATES[1]!.summary}`],
      ['Mine', expect.stringMatching(/^Minechanged 2026-12-14 \d\d:05:07$/)],
    ])
    expect(shown.get(`a[data-template="${RECOGNITION}"]`).attributes('href')).toBe(
      `/reports/${encodeURIComponent(RECOGNITION)}`,
    )
    expect(shown.get('.waiting').text()).toBe('choose')
    // One saved after the page opened comes in at the next read.
    world.world.templates.push(savedOf({ ...MINE, name: 'Later' }))
    await vi.advanceTimersByTimeAsync(EVERY)
    await flushPromises()
    expect(links().at(-1)?.[0]).toBe('Later')
  })

  it('opens a template at its address, and comes back to it', async () => {
    const { shown, router, world, kinds, heading } = await page(undefined, '/reports/' + DATASET)
    expect([heading(), kinds()]).toEqual([DATASET, ['text', 'frame', 'measurements']])
    expect(shown.get('a[aria-current]').attributes('data-template')).toBe(DATASET)
    expect(shown.get('.note').text()).toBe('stock')
    await router.push('/reports/' + RECOGNITION)
    await flushPromises()
    expect([heading(), kinds()]).toEqual([
      RECOGNITION,
      ['text', 'report', 'annotations', 'chart', 'table'],
    ])
    // The page's own address comes back to the one open.
    await router.push('/reports')
    await flushPromises()
    expect(router.currentRoute.value.params.template).toBe(RECOGNITION)
    expect(world.opened()).toEqual([DATASET, RECOGNITION])
  })

  it('begins one from nothing, and says why one can’t be opened', async () => {
    const world = reportsWorld()
    world.world.refuses.Broken = 'internal: a saved template that can’t be read'
    const { shown, router, press, heading, kinds } = await page(world, '/reports/Broken')
    expect(shown.get('.unread').text()).toBe(
      'Broken unopened: internal: a saved template that can’t be read',
    )
    await press('new')
    expect(router.currentRoute.value.params.template ?? '').toBe('')
    expect([heading(), kinds()]).toEqual(['untitled', []])
    expect(shown.get('.blocks .none').text()).toBe('no blocks')
    expect(template(shown).title).toBe('{name}')
    expect(shown.text()).toContain('filled: {name}, {project}, {frames}, {date}')
  })
})

describe('the editor', () => {
  it('names it, says what it makes and titles it, each change one to undo', async () => {
    const { shown, press, about, heading } = await page()
    await press('new')
    await about(0, 'Mine')
    await about(1, 'Of mine.')
    await about(2, 'Of {name}, {date}')
    expect(template(shown)).toMatchObject({
      name: 'Mine',
      summary: 'Of mine.',
      title: 'Of {name}, {date}',
    })
    expect(heading()).toBe('Mine')
    // The same again is no edit.
    await about(2, 'Of {name}, {date}')
    await press('undo')
    expect(template(shown).title).toBe('{name}')
    await press('undo')
    await press('undo')
    expect(template(shown)).toMatchObject({ name: '', summary: '' })
    expect(shown.findComponent({ name: 'IconButton' }).exists()).toBe(true)
  })

  it('adds a block of the kind chosen, the focus on its first field', async () => {
    const { shown, press, add, kinds, focused } = await page()
    await press('new')
    await add('text')
    expect(kinds()).toEqual(['text'])
    expect(focused()).toBe('0 markdown')
    expect(document.activeElement?.tagName).toBe('TEXTAREA')
    await add('chart')
    expect(kinds()).toEqual(['text', 'chart'])
    expect(focused()).toBe('1 artifact')
    expect(template(shown).blocks[1]).toEqual({
      kind: 'chart',
      artifact: '',
      column: '',
      chart: 'histogram',
    })
    expect(shown.get('[data-block="1"]').attributes('aria-label')).toBe('block 2, C')
  })

  it('moves blocks by button and by key, the focus with them, and removes them', async () => {
    const { press, key, kinds, focused } = await page(undefined, '/reports/' + RECOGNITION)
    await press('down 1')
    expect(kinds()).toEqual(['report', 'text', 'annotations', 'chart', 'table'])
    expect(focused()).toBe('1 down')
    await key('ArrowDown', { altKey: true })
    expect(kinds()).toEqual(['report', 'annotations', 'text', 'chart', 'table'])
    expect(focused()).toBe('2 down')
    await key('ArrowUp', { altKey: true })
    await press('up 2')
    expect(kinds()).toEqual(['text', 'report', 'annotations', 'chart', 'table'])
    // At the top, *Up* is disabled: the focus goes to the block's first field.
    expect(focused()).toBe('0 markdown')
    await press('down 5')
    expect(kinds()).toEqual(['text', 'report', 'annotations', 'chart', 'table'])
    // Removed: the focus on the block after, or the one before at the end, or *Add* at none.
    await press('remove 2')
    expect(kinds()).toEqual(['text', 'annotations', 'chart', 'table'])
    expect(focused()).toBe('1 artifact')
    await press('remove 4')
    expect(focused()).toBe('2 artifact')
    for (const n of [3, 2, 1]) await press(`remove ${n}`)
    expect(kinds()).toEqual([])
    expect(focused()).toBe('add')
  })

  it('sets a block by its form: a line typed is one edit as it is left, or as its block moves', async () => {
    const { shown, press, add, key, kinds } = await page()
    await press('new')
    await add('heading')
    await add('text')
    const blocks = () => template(shown).blocks
    const text = () => shown.get<HTMLInputElement>('[data-block="0"] [data-field="text"] input')
    text().element.focus()
    await text().setValue('Fo')
    await text().setValue('Found')
    // Typed, not yet an edit.
    expect(blocks()[0]).toEqual({ kind: 'heading', text: '', level: 2 })
    // The line left, for another field of the block: one edit.
    const level = shown.get<HTMLInputElement>('[data-block="0"] [data-field="level"] input')
    level.element.focus()
    await flushPromises()
    expect(blocks()[0]).toEqual({ kind: 'heading', text: 'Found', level: 2 })
    // A number committed: an edit at once.
    await level.setValue('3')
    await level.trigger('keydown', { key: 'Enter' })
    await flushPromises()
    expect(blocks()[0]).toEqual({ kind: 'heading', text: 'Found', level: 3 })
    // A line typed, its block then moved by key from it: the line an edit first, moved with it.
    text().element.focus()
    await text().setValue('Found, again')
    await key('ArrowDown', { altKey: true })
    expect(kinds()).toEqual(['text', 'heading'])
    expect(blocks()[1]).toEqual({ kind: 'heading', text: 'Found, again', level: 3 })
    await press('undo')
    expect(kinds()).toEqual(['heading', 'text'])
    expect(blocks()[0]).toEqual({ kind: 'heading', text: 'Found, again', level: 3 })
    await press('undo')
    expect(blocks()[0]).toEqual({ kind: 'heading', text: 'Found', level: 3 })
    await press('undo')
    await press('undo')
    expect(blocks()[0]).toEqual({ kind: 'heading', text: '', level: 2 })
    // Typed, then removed by its button: the line an edit, and the block gone.
    const markdown = shown.get<HTMLTextAreaElement>('[data-block="1"] textarea')
    markdown.element.focus()
    await markdown.setValue('# Found')
    await shown.get('[data-block="1"] [data-move="remove"]').trigger('click')
    await flushPromises()
    expect(kinds()).toEqual(['heading'])
    await press('undo')
    expect(blocks()[1]).toEqual({ kind: 'text', markdown: '# Found' })
  })

  it('says what a block lacks, and makes no edit of it until it lacks nothing', async () => {
    const { shown, press, add } = await page()
    await press('new')
    await add('chart')
    const lacking = () => shown.find('[data-block="0"] .lacking')
    expect(lacking().text()).toBe('lacks Artifact, Column')
    const type = async (name: string, text: string) => {
      const field = shown.get<HTMLInputElement>(`[data-block="0"] [data-field="${name}"] input`)
      field.element.focus()
      await field.setValue(text)
      field.element.blur()
      await flushPromises()
    }
    await type('artifact', 'nuclei')
    expect(lacking().text()).toBe('lacks Column')
    expect(template(shown).blocks[0]).toMatchObject({ artifact: '', column: '' })
    await type('column', 'area')
    expect(lacking().exists()).toBe(false)
    expect(template(shown).blocks[0]).toEqual({
      kind: 'chart',
      artifact: 'nuclei',
      column: 'area',
      chart: 'histogram',
      bins: null,
      caption: null,
    })
    // The two fields one edit: one undo, and it lacks them again.
    await press('undo')
    expect(template(shown).blocks[0]).toMatchObject({ artifact: '', column: '' })
    expect(lacking().text()).toBe('lacks Artifact, Column')
  })

  it('undoes and redoes by button and by key, but not in a text field', async () => {
    const { shown, press, add, key, kinds } = await page()
    await press('new')
    await add('text')
    await add('table')
    // In a text field, the field's own.
    const markdown = shown.get<HTMLTextAreaElement>('[data-block="0"] textarea')
    markdown.element.focus()
    expect((await key('z', { ctrlKey: true })).defaultPrevented).toBe(false)
    expect(kinds()).toEqual(['text', 'table'])
    ;(shown.get('[data-block="1"] [data-move="up"]').element as HTMLElement).focus()
    expect((await key('z', { ctrlKey: true })).defaultPrevented).toBe(true)
    expect(kinds()).toEqual(['text'])
    await key('Z', { ctrlKey: true, shiftKey: true })
    expect(kinds()).toEqual(['text', 'table'])
    await key('z', { ctrlKey: true })
    await key('y', { ctrlKey: true })
    expect(kinds()).toEqual(['text', 'table'])
    // Alt with it, or another letter: not taken.
    expect((await key('z', { ctrlKey: true, altKey: true })).defaultPrevented).toBe(false)
    expect((await key('x', { ctrlKey: true })).defaultPrevented).toBe(false)
    expect(kinds()).toEqual(['text', 'table'])
  })
})

describe('saved', () => {
  it('says why it can’t be saved under its name, while it can’t', async () => {
    const world = reportsWorld()
    world.world.templates.push(savedOf(MINE))
    const { press, about, why } = await page(world, '/reports/' + DATASET)
    expect(why()).toBe('stock name')
    await press('new')
    expect(why()).toBe('unnamed')
    await about(0, ' x')
    expect(why()).toBe('malformed')
    await about(0, 'Mine')
    expect(why()).toBe('name taken')
    await about(0, 'Yours')
    expect(why()).toBe('')
  })

  it('is saved under its name, or as another, which its address then is', async () => {
    const world = reportsWorld()
    world.world.templates.push(savedOf(MINE))
    const { shown, router, press, about, why, heading } = await page(world, '/reports/Mine')
    expect(why()).toBe('as saved')
    await about(1, 'Mine now.')
    await press('save')
    expect(world.saved().map(({ name, summary }) => [name, summary])).toEqual([
      ['Mine', 'Mine now.'],
    ])
    expect(why()).toBe('as saved')
    // Refused by the server: said.
    world.world.refusesSaving =
      'invalid_argument: a heading of level 7: 2 to 6 under the report’s title'
    await about(1, 'Mine, again.')
    await press('save')
    expect(shown.get('.template-editor > .refused').text()).toBe(
      'unsaved: invalid_argument: a heading of level 7: 2 to 6 under the report’s title',
    )
    world.world.refusesSaving = undefined
    // As another: a name taken refused at the dialog's field, then a free one.
    await press('save as')
    const field = () => shown.getComponent(NameDialog).getComponent(TextField)
    expect(field().props('modelValue')).toBe('Mine')
    for (const [name, said] of [
      [DATASET, 'name taken'],
      ['', 'unnamed'],
      [' x', 'malformed'],
    ]) {
      await field().setValue(name)
      await press('save')
      expect(dialog()!.textContent).toContain(said)
    }
    const editing = shown.findComponent(TemplateEditor).vm.$.uid
    await field().setValue('Copy')
    await press('save')
    await flushPromises()
    expect(dialog()).toBeNull()
    expect(world.saved().at(-1)).toMatchObject({ name: 'Copy', summary: 'Mine, again.' })
    expect(router.currentRoute.value.params.template).toBe('Copy')
    expect(heading()).toBe('Copy')
    expect(shown.findComponent(TemplateEditor).vm.$.uid).toBe(editing)
    // One of Tetera's own, as another: its blocks with it.
    await router.push('/reports/' + RECOGNITION)
    await flushPromises()
    await press('save as')
    await field().setValue('Found')
    await press('save')
    await flushPromises()
    expect(world.saved().at(-1)!.blocks).toEqual(STOCK_TEMPLATES[1]!.blocks)
    expect(router.currentRoute.value.params.template).toBe('Found')
  })

  it('deletes one of the user’s, asking first; Tetera’s own can’t be', async () => {
    const world = reportsWorld()
    world.world.templates.push(savedOf(MINE))
    const {
      shown,
      router,
      world: { asked },
    } = await page(world, '/reports/Mine')
    const { press } = parts(shown)
    await press('delete')
    expect(dialog()!.textContent).toContain('delete Mine?')
    await press('cancel')
    expect(dialog()).toBeNull()
    expect(asked.some((one) => one.startsWith('POST /reports/delete_template'))).toBe(false)
    // Refused: said, and still open.
    world.world.refusesSaving = 'unavailable: locked'
    await press('delete')
    await press('delete')
    expect(shown.get('.template-editor > .refused').text()).toBe('undeleted: unavailable: locked')
    world.world.refusesSaving = undefined
    await press('delete')
    await press('delete')
    expect(world.world.templates.some(({ listed }) => listed.name === 'Mine')).toBe(false)
    expect(router.currentRoute.value.params.template ?? '').toBe('')
    expect(shown.find('.template-editor').exists()).toBe(false)
    // Tetera's own: no delete.
    await router.push('/reports/' + DATASET)
    await flushPromises()
    expect(shown.findAllComponents(Button).some((one) => one.props('label') === 'delete')).toBe(
      false,
    )
  })

  it('asks before changes are dropped: by another template, by a new one, and by the page', async () => {
    const world = reportsWorld()
    world.world.templates.push(savedOf(MINE))
    const { shown, router, press, about, heading } = await page(world, '/reports/Mine')
    const unloading = () => {
      const event = new Event('beforeunload', { cancelable: true })
      window.dispatchEvent(event)
      return event.defaultPrevented
    }
    expect(unloading()).toBe(false)
    await router.push('/reports/' + DATASET)
    await flushPromises()
    expect(dialog()).toBeNull()
    await router.push('/reports/Mine')
    await flushPromises()
    await about(1, 'changed')
    expect(unloading()).toBe(true)
    await router.push('/reports/' + DATASET)
    await flushPromises()
    expect(dialog()!.textContent).toContain('drop Mine?')
    expect(router.currentRoute.value.params.template).toBe('Mine')
    await press('cancel')
    expect(template(shown).summary).toBe('changed')
    await router.push('/reports/' + DATASET)
    await flushPromises()
    await press('drop')
    await flushPromises()
    expect(router.currentRoute.value.params.template).toBe(DATASET)
    expect(heading()).toBe(DATASET)
    expect(unloading()).toBe(false)
    // A new one, over changes: asked, and begun once they are dropped.
    await about(1, 'changed too')
    await press('new')
    expect(dialog()!.textContent).toContain(`drop ${DATASET}?`)
    await press('drop')
    await flushPromises()
    expect(router.currentRoute.value.params.template ?? '').toBe('')
    expect(heading()).toBe('untitled')
  })
})

/** The page over a server with a project *Kidney*: a capture and its result, and one being
 * written; a capture without frames, and its result; and a project *Empty* of none to make a
 * report of. */
function kidney() {
  const world = reportsWorld()
  world.world.projects = [projectOf('Kidney'), projectOf('Empty')]
  world.world.datasets = [
    datasetOf('Kidney', 'cortex', { frames: 3 }),
    datasetOf('Kidney', 'no frames', { frames: 0 }),
    datasetOf('Empty', 'being written too', { complete: false }),
  ]
  world.world.results = {
    'id-cortex': [
      datasetOf('Kidney', 'nuclei: image', { kind: 'result', source: 'id-cortex' }),
      datasetOf('Kidney', 'being written', {
        kind: 'result',
        source: 'id-cortex',
        complete: false,
      }),
    ],
    'id-no frames': [datasetOf('Kidney', 'orphan', { kind: 'result', source: 'id-no frames' })],
  }
  return world
}
const found = (selector: string) => {
  const one = document.querySelector<HTMLElement>(selector)
  if (one === null) throw new Error(`nothing is ${selector}`)
  return one
}
/** The button labelled `label` in `within`, by its label or its text. */
function labelled(label: string, within: ParentNode = document): HTMLButtonElement {
  const one = [...within.querySelectorAll('button')].find(
    (b) => b.getAttribute('aria-label') === label || b.textContent?.trim() === label,
  )
  if (one === undefined) throw new Error(`no button ${label}`)
  return one
}
async function click(label: string, within?: ParentNode): Promise<void> {
  labelled(label, within).click()
  await flushPromises()
}
/** The datasets the dialog offers, by project. */
const offered = () =>
  [...found('[data-make-dialog]').querySelectorAll<HTMLElement>('fieldset')].map((one) => [
    one.dataset.project,
    [...one.querySelectorAll<HTMLElement>('[data-dataset]')].map((li) => li.dataset.dataset),
  ])
async function tick(name: string): Promise<void> {
  found(`[data-dataset="${name}"] button[role="checkbox"]`).click()
  await flushPromises()
}
/** `text` as it reads, its spaces one. */
const read = (text: string | null | undefined) => (text ?? '').replace(/\s+/g, ' ').trim()
/** The reports made, each as its parts read: what, how it stands, its link, why a cancel was
 * refused. */
const made = () =>
  [...document.querySelectorAll<HTMLElement>('[data-made]')].map((li) =>
    [...li.querySelectorAll('.what, .standing, a, .refused')]
      .map((one) => read(one.textContent))
      .join(' | '),
  )

describe('Make on…', () => {
  it('makes a template of the datasets chosen, results among them, a report each', async () => {
    const { world } = await page(kidney())
    // Nothing made, the pane has no list.
    expect(document.querySelector('.made')).toBeNull()
    await click(`make ${RECOGNITION}`)
    expect(found('[role="dialog"] h2').textContent).toBe(`make ${RECOGNITION}?`)
    // A capture followed by its result; one being written, one without frames, its result, and a
    // project of none aren't offered.
    expect(offered()).toEqual([['Kidney', ['cortex', 'nuclei: image']]])
    expect(read(found('[data-dataset="cortex"] .about').textContent)).toMatch(/^3 frames, /)
    expect(read(found('[data-dataset="nuclei: image"] .about').textContent)).toMatch(
      /^a result, one frame, /,
    )
    expect(labelled('make', dialog()!).disabled).toBe(true)
    await tick('cortex')
    await tick('nuclei: image')
    expect(labelled('make 2', dialog()!).disabled).toBe(false)
    await tick('cortex')
    await tick('cortex')
    await click('make 2', dialog()!)
    // In the order listed, the newest first.
    expect(world.made()).toEqual([
      { template: RECOGNITION, dataset: 'id-cortex' },
      { template: RECOGNITION, dataset: 'id-nuclei: image' },
    ])
    expect(dialog()).toBeNull()
    expect(made()).toEqual([
      `${RECOGNITION} of nuclei: image | waiting`,
      `${RECOGNITION} of cortex | waiting`,
    ])
    // Opened again, nothing is chosen, though one was as it was last put away.
    await click(`make ${DATASET}`)
    expect(found('[role="dialog"] h2').textContent).toBe(`make ${DATASET}?`)
    expect(labelled('make', dialog()!).disabled).toBe(true)
    await tick('cortex')
    await click('cancel', dialog()!)
    await click(`make ${DATASET}`)
    expect(labelled('make', dialog()!).disabled).toBe(true)
  })

  it('keeps one refused chosen, with why, and closes once each has started', async () => {
    const world = kidney()
    world.world.refusesMake['id-cortex'] = 'not_found: no dataset id-cortex'
    await page(world)
    await click(`make ${RECOGNITION}`)
    await tick('cortex')
    await tick('nuclei: image')
    await click('make 2', dialog()!)
    expect(found('[data-dataset="cortex"] .refused').textContent).toBe(
      'not_found: no dataset id-cortex',
    )
    expect(found('[data-make-dialog] > [role="alert"]').textContent?.trim()).toBe('one refused')
    expect(
      found('[data-dataset="cortex"] button[role="checkbox"]').getAttribute('aria-checked'),
    ).toBe('true')
    expect(
      found('[data-dataset="nuclei: image"] button[role="checkbox"]').getAttribute('aria-checked'),
    ).toBe('false')
    expect(made()).toHaveLength(1)
    delete world.world.refusesMake['id-cortex']
    await click('make one', dialog()!)
    expect(dialog()).toBeNull()
    expect(made()).toHaveLength(2)
  })

  it('says when there is nothing to make it of, or the datasets can’t be read', async () => {
    const world = kidney()
    world.world.datasets = []
    await page(world)
    await click(`make ${RECOGNITION}`)
    expect(found('[data-make-dialog] .none').textContent).toBe('none to make it of')
    await click('cancel', dialog()!)
    world.world.datasets = kidney().world.datasets
    world.world.refusesLists = 'unavailable: the index is busy'
    await click(`make ${RECOGNITION}`)
    expect(found('[data-make-dialog] [role="alert"]').textContent?.trim()).toBe(
      'unread: unavailable: the index is busy',
    )
  })

  it('reads the datasets as it opens, once the projects are known, the latest read kept', async () => {
    const world = kidney()
    world.world.projects = [projectOf('Kidney')]
    let known!: () => void
    world.world.projectsAfter = new Promise((go) => (known = go))
    await page(world)
    await click(`make ${RECOGNITION}`)
    // The projects not yet known, it says it is reading, not that there is nothing.
    expect(found('[data-make-dialog]').textContent).toContain('reading')
    known()
    await flushPromises()
    expect(offered()).toEqual([['Kidney', ['cortex', 'nuclei: image']]])
    // Put away and opened again before its read is answered: that read, answered last, isn't
    // kept, nor its refusal.
    const held: (() => void)[] = []
    const hold = () => world.world.listsAfter.push(new Promise((go) => held.push(go)))
    hold()
    hold()
    await click('cancel', dialog()!)
    await click(`make ${RECOGNITION}`)
    await click('cancel', dialog()!)
    await click(`make ${RECOGNITION}`)
    held[1]!()
    await flushPromises()
    expect(offered()).toEqual([['Kidney', ['cortex', 'nuclei: image']]])
    world.world.datasets.unshift(datasetOf('Kidney', 'late'))
    held[0]!()
    await flushPromises()
    expect(offered()).toEqual([['Kidney', ['cortex', 'nuclei: image']]])
    // Again, the late read refused.
    hold()
    hold()
    await click('cancel', dialog()!)
    await click(`make ${RECOGNITION}`)
    await click('cancel', dialog()!)
    await click(`make ${RECOGNITION}`)
    held[3]!()
    await flushPromises()
    world.world.refusesLists = 'unavailable: the index is busy'
    held[2]!()
    await flushPromises()
    expect(offered()).toEqual([['Kidney', ['late', 'cortex', 'nuclei: image']]])
    expect(document.querySelector('[data-make-dialog] [role="alert"]')).toBeNull()
  })

  it('is for a template as saved, from the editor too: not one new or changed', async () => {
    const world = kidney()
    world.world.templates.push(savedOf(MINE))
    const { press, about, router } = await page(world, '/reports/Mine')
    const making = () => labelled('make on')
    expect([making().disabled, found('#template-unmakeable').textContent]).toEqual([false, ''])
    await about(1, 'changed')
    expect([making().disabled, found('#template-unmakeable').textContent]).toEqual([
      true,
      'changed',
    ])
    await press('undo')
    expect(making().disabled).toBe(false)
    await click('make on')
    expect(found('[role="dialog"] h2').textContent).toBe('make Mine?')
    await click('cancel', dialog()!)
    // One of Tetera's own, as it is.
    await router.push('/reports/' + DATASET)
    await flushPromises()
    expect(making().disabled).toBe(false)
    await press('new')
    expect([making().disabled, found('#template-unmakeable').textContent]).toEqual([true, 'unmade'])
  })
})

describe('the reports made', () => {
  it('are followed in the pane: running, made and linked, failed, or cancelled', async () => {
    const world = kidney()
    const { router } = await page(world)
    await click(`make ${RECOGNITION}`)
    await tick('cortex')
    await tick('nuclei: image')
    await click('make 2', dialog()!)
    const [result, cortex] = [...document.querySelectorAll<HTMLElement>('[data-made]')].map(
      (li) => li.dataset.made!,
    )
    expect(document.querySelector('.made h2')?.textContent).toBe('made')
    world.move(result!, { state: 'running', progress: 0.42 })
    await flushPromises()
    expect(made()[0]).toBe(`${RECOGNITION} of nuclei: image | running 42`)
    // Made: linked to the report at its own address.
    world.move(result!, { state: 'succeeded', result: { artifact: 'report-1' } })
    await flushPromises()
    expect(made()[0]).toBe(`${RECOGNITION} of nuclei: image | made | see it`)
    // Made, it can't be cancelled.
    expect(document.querySelector(`[data-made="${result}"] button`)).toBeNull()
    expect(found(`[data-made="${result}"] a`).getAttribute('href')).toBe(
      '/report/id-nuclei:%20image/report-1',
    )
    found(`[data-made="${result}"] a`).click()
    await flushPromises()
    expect(router.currentRoute.value.name).toBe('report')
    await router.push('/reports')
    await flushPromises()
    // Failed: why.
    world.move(cortex!, { state: 'failed', error: 'invalid_argument: frame 3: it has 1' })
    await flushPromises()
    expect(made()[1]).toBe(`${RECOGNITION} of cortex | failed: invalid_argument: frame 3: it has 1`)
    expect(found(`[data-made="${cortex}"]`).dataset.state).toBe('failed')
  })

  it('are cancelled while queued at once, and while running once they stop', async () => {
    const world = kidney()
    await page(world)
    await click(`make ${RECOGNITION}`)
    await tick('cortex')
    await tick('nuclei: image')
    await click('make 2', dialog()!)
    const [result, cortex] = [...document.querySelectorAll<HTMLElement>('[data-made]')].map(
      (li) => li.dataset.made!,
    )
    await click(`cancel ${RECOGNITION} of cortex`)
    expect(made()[1]).toBe(`${RECOGNITION} of cortex | cancelled`)
    world.move(result!, { state: 'running', progress: 0.1 })
    await flushPromises()
    await click(`cancel ${RECOGNITION} of nuclei: image`)
    expect(made()[0]).toBe(`${RECOGNITION} of nuclei: image | cancelling`)
    expect(labelled(`cancel ${RECOGNITION} of nuclei: image`).disabled).toBe(true)
    world.move(result!, { state: 'cancelled' })
    await flushPromises()
    expect(made()[0]).toBe(`${RECOGNITION} of nuclei: image | cancelled`)
    expect(world.cancelled()).toEqual([cortex, result])
  })

  it('say why a cancel was refused', async () => {
    const world = kidney()
    await page(world)
    await click(`make ${RECOGNITION}`)
    await tick('cortex')
    await click('make one', dialog()!)
    world.world.refusesCancel = 'unavailable: shutting down'
    await click(`cancel ${RECOGNITION} of cortex`)
    expect(found('[data-made] .refused').textContent).toBe('unavailable: shutting down')
    expect(made()[0]).toContain('waiting')
    // Asked again, and cancelled: why it was refused is gone.
    world.world.refusesCancel = undefined
    await click(`cancel ${RECOGNITION} of cortex`)
    expect(made()[0]).toBe(`${RECOGNITION} of cortex | cancelled`)
  })
})
