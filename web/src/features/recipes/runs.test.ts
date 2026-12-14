// Runs and their results (P4.09b) over a server by hand: a saved recipe run on the datasets chosen,
// from the editor and from the library, a job each, in tiles or whole frames, its colour chosen; a
// refusal said at its dataset; the runs followed to their end, reused or not; a dataset's results
// by run, each with where it came from; and *Run again*, the recipe by its name, as it ran.
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia, disposePinia, type Pinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { createI18n } from 'vue-i18n'
import { createMemoryHistory, createRouter, RouterView } from 'vue-router'
import { datasetOf, frameOf, projectOf } from '../../../test/gallery'
import { pipelineWorld, savedOf } from '../../../test/pipeline'
import { valueOf } from '../../../test/sockets'
import NumberField from '../../ui/NumberField.vue'
import Select from '../../ui/Select.vue'
import type { Recipe } from './recipe'
import RecipesTab from './RecipesTab.vue'
import ResultsPage from './ResultsPage.vue'
import { byRun, type Batch, type Provenance, type Result } from './runs'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        recipes: { readOnly: 'read only', begin: 'new', save: 'save', why: { saved: 'as saved' } },
        overlays: { cancel: 'cancel' },
        runs: {
          runOn: 'run on',
          runNamed: 'run {recipe} on',
          why: { unsaved: 'save to run', changed: 'save the changes to run' },
          dialog: {
            title: 'run {recipe}?',
            description: 'a job each',
            reading: 'reading',
            unread: 'unread: {why}',
            none: 'nothing to run on',
            dataset: '{frames}, {time}',
            frames: 'one frame | {n} frames',
            framesLabel: 'frames',
            tiles: 'tiles',
            whole: 'whole',
            colourLabel: 'colour',
            calibration: 'calibration',
            asRecipe: 'as the recipe',
            refused: 'one refused | {n} refused',
            run: 'run | run on one | run on {n}',
          },
          title: 'runs',
          on: '{recipe} on {dataset}',
          queued: 'waiting',
          running: 'running {percent}%',
          cancelled: 'cancelled',
          failed: 'failed: {why}',
          done: 'done in {seconds} s: none | done in {seconds} s: one | done in {seconds} s: {n}',
          reused: 'reused',
          results: 'results of {dataset}',
        },
        results: {
          title: 'results of {dataset}',
          reading: 'reading',
          unread: 'unread: {why}',
          gallery: 'gallery',
          isResult: 'a result',
          source: 'its source',
          none: 'no results',
          ran: 'ran {time}',
          reused: 'reused now',
          view: 'view {output}',
          provenance: 'provenance',
          again: 'again',
          againAbout: '{recipe} as saved',
          changed: '{recipe} changed:',
          change: '{was} to {now}',
          gone: '{recipe} gone',
          values: {
            title: 'values',
            reading: 'reading values',
            unread: 'values unread: {why}',
            none: 'no values',
            frame: 'frame',
            name: 'name',
            shown: '{shown} of one | {shown} of {n}',
            more: '{n} more',
          },
          compare: {
            title: 'compared',
            a: 'first',
            b: 'second',
            run: '{recipe} at {time}',
            same: 'choose two',
            alike: 'alike',
            differ: 'one differs | {n} differ',
            what: 'what',
            values: 'their values',
            frame: 'frame of {n}',
            value: 'value',
            differs: 'differs',
          },
          steps: 'steps',
          node: '{node} v{version}',
          facts: {
            recipe: 'recipe',
            frames: 'frames',
            given: 'given',
            calibration: 'calibration',
            tetera: 'tetera',
            backend: 'backend',
            key: 'key',
          },
          tiles: 'tiles {w} × {h}',
          whole: 'whole',
          given: '{input}: {what}',
          gives: { frames: 'frames', dark: 'dark', flat: 'flat' },
          calibration: '{objective} v{version}',
          noCalibration: 'none',
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

const pinias: Pinia[] = []
const mounted: VueWrapper[] = []
afterEach(() => {
  mounted.splice(0).forEach((one) => one.unmount())
  pinias.splice(0).forEach(disposePinia)
  document.body.replaceChildren()
})

/** A recipe of the user's for raw frames. */
const DEVELOPED: Recipe = {
  name: 'developed',
  inputs: { raw: { kind: 'raw' } },
  nodes: [
    { id: 'rgb', node: 'tetera.demosaic', params: {}, inputs: { raw: 'raw' } },
    {
      id: 'show',
      node: 'tetera.display',
      params: { levels: [{ black: 0, white: 4095 }], curve: 'srgb' },
      inputs: { image: 'rgb.image' },
    },
  ],
  outputs: { image: 'show.image' },
}

/** The provenance of a run of `DEVELOPED` known by `key`. */
const provenanceOf = (key: string, given: Partial<Provenance> = {}): Provenance => ({
  recipe: { ...DEVELOPED, nodes: DEVELOPED.nodes.map((one) => ({ ...one, version: 1 })) },
  nodes: [
    { id: 'rgb', node: 'tetera.demosaic', version: 1 },
    { id: 'show', node: 'tetera.display', version: 2 },
  ],
  inputs: { dataset: 'id-first', calibration: null, given: { raw: 'frames' } },
  tetera: '0.1.0',
  backend: 'cuda',
  tiles: [1024, 1024],
  key,
  ...given,
})

/** Output `output` of `source` by the run of `provenance`, made at `created`. */
const resultOf = (
  source: string,
  output: string,
  provenance: Provenance,
  created = '2026-12-13T09:00:00Z',
): Result => ({
  output,
  dataset: datasetOf('slides', `${provenance.key}: ${output}`, {
    kind: 'result',
    source,
    created,
  }),
  provenance,
})

/** A server with a project of two captures, a result, one being written and one without frames,
 * another project with nothing to run on, and `DEVELOPED` saved. */
function world() {
  const made = pipelineWorld()
  made.world.recipes.push(savedOf(DEVELOPED))
  made.world.projects = [projectOf('slides'), projectOf('empty')]
  made.world.datasets = [
    datasetOf('slides', 'second', { frames: 3 }),
    datasetOf('slides', 'first'),
    datasetOf('slides', 'made of first', { kind: 'result', source: 'id-first' }),
    datasetOf('slides', 'being written', { complete: false }),
    datasetOf('slides', 'no frames', { frames: 0 }),
    datasetOf('empty', 'a result', { kind: 'result', source: 'id-first' }),
  ]
  return made
}

/** The app's routes that these pages use, at `path`, over `made`. */
async function app(made = world(), path = '/workspace/developed') {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/workspace/:recipe?', name: 'workspace', component: RecipesTab },
      { path: '/results/:dataset', name: 'results', component: ResultsPage, props: true },
      { path: '/reports', name: 'reports', component: { render: () => null } },
    ],
  })
  await router.push(path)
  const pinia = createPinia()
  pinias.push(pinia)
  const shown = mount(defineComponent({ render: () => h(RouterView) }), {
    global: { plugins: [strings(), pinia, router], provide: made.provide },
    attachTo: document.body,
  })
  mounted.push(shown)
  await flushPromises()
  made.fake.last('jobs').open()
  return { ...made, router, shown }
}

/** The element `selector` finds in the page, the dialogs' layer too. */
function found(selector: string): HTMLElement {
  const one = document.querySelector<HTMLElement>(selector)
  if (one === null) throw new Error(`nothing is ${selector}`)
  return one
}
/** The button labelled `label`, in the page or a dialog. */
function button(label: string, within: ParentNode = document): HTMLButtonElement {
  const one = [...within.querySelectorAll('button')].find(
    (b) => b.getAttribute('aria-label') === label || b.textContent?.trim() === label,
  )
  if (one === undefined) throw new Error(`no button ${label}`)
  return one
}
async function press(label: string, within?: ParentNode): Promise<void> {
  button(label, within).click()
  await flushPromises()
}
const dialog = () => document.querySelector<HTMLElement>('[role="dialog"]')
/** The datasets the dialog offers, by project. */
const offered = () =>
  [...found('[data-run-dialog]').querySelectorAll<HTMLElement>('fieldset')].map((one) => [
    one.dataset.project,
    [...one.querySelectorAll<HTMLElement>('[data-dataset]')].map((li) => li.dataset.dataset),
  ])
async function choose(name: string): Promise<void> {
  found(`[data-dataset="${name}"] button[role="checkbox"]`).click()
  await flushPromises()
}
/** `text` as it reads, its spaces one. */
const read = (text: string | null | undefined) => (text ?? '').replace(/\s+/g, ' ').trim()
const runs = () =>
  [...document.querySelectorAll<HTMLElement>('[data-run]')].map((li) => read(li.textContent))

describe('Run on…', () => {
  it('runs a saved recipe on the datasets chosen, a job each, as the options say', async () => {
    const made = await app()
    expect(button('run on').disabled).toBe(false)
    await press('run on')
    expect(found('[role="dialog"] h2').textContent).toBe('run developed?')
    // A result, one being written and one without frames aren't offered, nor a project of none.
    expect(offered()).toEqual([['slides', ['second', 'first']]])
    expect(found('[data-dataset="second"]').textContent).toContain('3 frames')
    expect(button('run', dialog()!).disabled).toBe(true)
    await choose('first')
    await choose('second')
    expect(button('run on 2', dialog()!).disabled).toBe(false)
    await choose('second')
    expect(button('run on one', dialog()!).disabled).toBe(false)
    await choose('second')
    expect(document.querySelector('[data-run-dialog] > [role="alert"]')).toBeNull()
    await press('whole', dialog()!)
    await press('as the recipe', dialog()!)
    await press('run on 2', dialog()!)
    // In the order listed, the newest first.
    expect(made.runs()).toEqual([
      { dataset: 'id-second', recipe: 'developed', colour: 'recipe', whole: true },
      { dataset: 'id-first', recipe: 'developed', colour: 'recipe', whole: true },
    ])
    expect(dialog()).toBeNull()
    expect(runs()).toEqual(['developed on first waiting', 'developed on second waiting'])
    // Opened again, nothing is chosen, though one was when it was last put away.
    await press('run on')
    await choose('first')
    await press('cancel', dialog()!)
    await press('run on')
    expect(button('run', dialog()!).disabled).toBe(true)
  })

  it('runs in tiles with the calibration’s colour unless told; one refused stays, with why', async () => {
    const made = world()
    made.world.refusesRun['id-second'] = 'invalid_argument: the frames are raw'
    await app(made)
    await press('run on')
    await choose('second')
    await choose('first')
    await press('run on 2', dialog()!)
    expect(made.runs()).toEqual([
      { dataset: 'id-second', recipe: 'developed', colour: 'calibration' },
      { dataset: 'id-first', recipe: 'developed', colour: 'calibration' },
    ])
    expect(found('[data-dataset="second"] .refused').textContent).toBe(
      'invalid_argument: the frames are raw',
    )
    expect(found('[data-run-dialog] > [role="alert"]').textContent?.trim()).toBe('one refused')
    // The one started is no longer chosen; the one refused is, to try again.
    expect(
      found('[data-dataset="first"] button[role="checkbox"]').getAttribute('aria-checked'),
    ).toBe('false')
    expect(runs()).toEqual(['developed on first waiting'])
    // Put away and opened again, the refusal is gone with the choice.
    await press('cancel', dialog()!)
    await press('run on')
    expect(document.querySelector('[data-run-dialog] .refused')).toBeNull()
    await choose('second')
    delete made.world.refusesRun['id-second']
    await press('run on one', dialog()!)
    expect(made.runs().at(-1)).toEqual({
      dataset: 'id-second',
      recipe: 'developed',
      colour: 'calibration',
    })
    expect(dialog()).toBeNull()
  })

  it('is for a recipe as saved: from the library’s row too, but not one new or changed', async () => {
    const made = await app()
    await press('run denoise on')
    expect(found('[role="dialog"] h2').textContent).toBe('run denoise?')
    await press('cancel', dialog()!)
    // Changed, it can't, and says why.
    const name = made.shown.get<HTMLInputElement>('.about input')
    await name.setValue('developed, again')
    await name.trigger('change')
    await flushPromises()
    expect(button('run on').disabled).toBe(true)
    expect(found('#recipe-unrunnable').textContent).toBe('save the changes to run')
    expect(button('run on').getAttribute('aria-describedby')).toBe('recipe-unrunnable')
    await made.router.push('/workspace')
    await flushPromises()
    await press('Drop them').catch(() => undefined)
  })

  it('says why it can’t for a recipe begun from nothing', async () => {
    await app(world(), '/workspace')
    await press('new')
    expect(button('run on').disabled).toBe(true)
    expect(found('#recipe-unrunnable').textContent).toBe('save to run')
  })

  it('says when there is nothing to run on, or the datasets can’t be read', async () => {
    const made = world()
    made.world.datasets = [datasetOf('slides', 'made of first', { kind: 'result', source: 'x' })]
    await app(made)
    await press('run on')
    expect(found('[data-run-dialog]').textContent).toContain('nothing to run on')
    await press('cancel', dialog()!)
    made.world.refusesLists = 'internal: no disk'
    await press('run on')
    expect(found('[data-run-dialog] [role="alert"]').textContent?.trim()).toBe(
      'unread: internal: no disk',
    )
    // Read again as the projects change, after the server tells of a change, it is gone.
    made.world.refusesLists = undefined
    made.world.projects = [projectOf('slides'), projectOf('more')]
    made.fake.last('datasets').open()
    made.tell('made', made.world.datasets[0]!)
    await vi.waitFor(() =>
      expect(document.querySelector('[data-run-dialog] [role="alert"]')).toBeNull(),
    )
    expect(found('[data-run-dialog]').textContent).toContain('nothing to run on')
  })

  it('reads the datasets as it opens, once the projects are known, the latest read kept', async () => {
    const made = world()
    made.world.projects = [projectOf('slides')]
    let known!: () => void
    made.world.projectsAfter = new Promise((go) => (known = go))
    await app(made)
    await press('run on')
    // The projects not yet known, it says it is reading, not that there is nothing.
    expect(found('[data-run-dialog]').textContent).toContain('reading')
    known()
    await flushPromises()
    expect(offered()).toEqual([['slides', ['second', 'first']]])
    // Opened again, it reads them again, and says so, rather than show the last.
    await press('cancel', dialog()!)
    const held: (() => void)[] = []
    const hold = () => made.world.listsAfter.push(new Promise((go) => held.push(go)))
    hold()
    await press('run on')
    expect(found('[data-run-dialog]').textContent).toContain('reading')
    held.shift()!()
    await flushPromises()
    expect(offered()).toHaveLength(1)
    // Put away and opened again before its read is answered: that read, answered last, isn't kept.
    hold()
    hold()
    await press('cancel', dialog()!)
    await press('run on')
    await press('cancel', dialog()!)
    await press('run on')
    held[1]!()
    await flushPromises()
    expect(offered()).toEqual([['slides', ['second', 'first']]])
    made.world.datasets.unshift(datasetOf('slides', 'late'))
    held[0]!()
    await flushPromises()
    expect(offered()).toEqual([['slides', ['second', 'first']]])
  })
})

/** What a run's job gives: its result of `output`, reused or not. */
const batchOf = (source: string, key: string, reused = false): Batch => ({
  results: [{ output: 'image', dataset: resultOf(source, 'image', provenanceOf(key)).dataset }],
  reused,
  provenance: provenanceOf(key),
  frames: 1,
  seconds: 1.24,
})

describe('the runs', () => {
  it('are followed to their end: running, done or reused, failed, or cancelled', async () => {
    const made = await app()
    await press('run on')
    for (const name of ['second', 'first']) await choose(name)
    await press('run on 2', dialog()!)
    const [second, first] = Object.keys(made.world.jobs)
    made.move(first!, { state: 'running', progress: 0.4 })
    made.move(second!, { state: 'running', progress: 0.1 })
    await flushPromises()
    expect(runs()).toEqual(['developed on first running 40%', 'developed on second running 10%'])
    // Ended, it leaves the active jobs, and its end is read.
    made.move(first!, { state: 'succeeded', progress: 1, result: batchOf('id-first', 'k1') })
    await flushPromises()
    expect(runs()).toEqual([
      'developed on first done in 1.2 s: oneresults of first',
      expect.any(String),
    ])
    expect(found('[data-run] a').getAttribute('href')).toBe('/results/id-first')
    made.move(second!, { state: 'succeeded', result: batchOf('id-second', 'k2', true) })
    await flushPromises()
    expect(runs()[1]).toBe('developed on second reusedresults of second')
    expect(document.querySelectorAll('[data-run] .mark')).toHaveLength(1)
    // Once ended, a run's job isn't read again.
    const reads = () => made.asked.filter((one) => one.startsWith('POST /jobs/get ')).length
    const before = reads()
    made.fake.last('jobs').tell(valueOf('active', []))
    await flushPromises()
    expect(reads()).toBe(before)
  })

  it('are read at once as they start: one may be over before it is told among the active', async () => {
    const made = world()
    made.world.ends = { state: 'succeeded', result: batchOf('id-first', 'k1') }
    await app(made)
    await press('run on')
    await choose('first')
    await press('run on one', dialog()!)
    expect(runs()).toEqual(['developed on first done in 1.2 s: oneresults of first'])
  })

  it('of other datasets aren’t among a dataset’s results', async () => {
    const made = await app()
    await press('run on')
    await choose('second')
    await press('run on one', dialog()!)
    await made.router.push('/results/id-first')
    await flushPromises()
    expect(made.shown.get('h1').text()).toBe('results of first')
    expect(runs()).toEqual([])
  })

  it('say why one failed, or that it was cancelled; one the server forgets is let go', async () => {
    const made = await app()
    await press('run on')
    for (const name of ['second', 'first']) await choose(name)
    await press('run on 2', dialog()!)
    const [second, first] = Object.keys(made.world.jobs)
    made.move(first!, { state: 'failed', error: 'the disk is full' })
    made.move(second!, { state: 'cancelled' })
    await flushPromises()
    expect(runs()).toEqual([
      'developed on first failed: the disk is full',
      'developed on second cancelled',
    ])
    expect(found('[data-run]').dataset.state).toBe('failed')
    await press('run on')
    await choose('first')
    await press('run on one', dialog()!)
    const third = Object.keys(made.world.jobs)[2]!
    made.move(third, { state: 'running' })
    await flushPromises()
    delete made.world.jobs[third]
    made.fake.last('jobs').tell({ messageType: 'propertyStatus', data: { active: [] } })
    await flushPromises()
    expect(runs()).toHaveLength(2)
  })
})

describe('a dataset’s results', () => {
  it('are by run, the newest first, each with its outputs and where it came from', async () => {
    const made = world()
    const older = provenanceOf('k1', {
      tiles: null,
      nodes: [{ id: 'rgb', node: 'tetera.demosaic', version: 1 }],
      inputs: {
        dataset: 'id-first',
        calibration: { objective: '10x', version: 4 },
        given: { raw: 'frames', dark: 'calibration.dark' },
      },
    })
    made.world.results['id-first'] = [
      resultOf('id-first', 'image', provenanceOf('k2'), '2026-12-13T10:00:00Z'),
      resultOf('id-first', 'mask', provenanceOf('k2'), '2026-12-13T09:59:00Z'),
      resultOf('id-first', 'image', older, '2026-12-13T08:00:00Z'),
    ]
    made.world.results['id-first'][1]!.dataset.frames = 0
    const { shown } = await app(made, '/results/id-first')
    expect(shown.get('h1').text()).toBe('results of first')
    expect(shown.get('header a').attributes('href')).toBe('#/gallery/id-first')
    const ran = shown.findAll('[data-key]')
    expect(ran.map((one) => one.attributes('data-key'))).toEqual(['k2', 'k1'])
    expect(ran[0]!.findAll('[data-output]').map((one) => one.text())).toEqual([
      'imagek2: imageview image',
      'maskk2: mask',
    ])
    expect(ran[0]!.get('[data-output="image"] a').attributes('href')).toBe('#/gallery/id-k2: image')
    expect(ran[0]!.findAll('[data-output="image"] a')[1]!.attributes('href')).toBe(
      '#/gallery/id-k2: image/view/1',
    )
    const facts = (at: number) =>
      ran[at]!.findAll('[data-fact]').map((one) => [one.attributes('data-fact'), one.text()])
    expect(facts(0)).toEqual([
      ['recipe', 'developed'],
      ['frames', 'tiles 1,024 × 1,024'],
      ['given', 'raw: frames'],
      ['calibration', 'none'],
      ['tetera', '0.1.0'],
      ['backend', 'cuda'],
      ['key', 'k2'],
    ])
    expect(facts(1).slice(1, 4)).toEqual([
      ['frames', 'whole'],
      ['given', 'raw: frames; dark: dark'],
      ['calibration', '10x v4'],
    ])
    // Each step with the version that ran, which the recipe may leave to the server.
    expect(ran[0]!.findAll('[data-step]').map((one) => one.text())).toEqual([
      'rgbtetera.demosaic v1{}',
      'showtetera.display v2{"levels":[{"black":0,"white":4095}],"curve":"srgb"}',
    ])
    expect(ran[1]!.findAll('[data-step]')[1]!.text()).toMatch(/^showtetera.display v\?/)
    expect(shown.find('[data-reused]').exists()).toBe(false)
  })

  it('are read again as one is made, and say when there are none', async () => {
    const made = world()
    const { shown } = await app(made, '/results/id-first')
    expect(shown.text()).toContain('no results')
    made.fake.last('datasets').open()
    made.world.results['id-first'] = [resultOf('id-first', 'image', provenanceOf('k1'))]
    const first = made.world.datasets[1]!
    made.tell('made', { ...first, id: 'id-k1: image' }, first.id)
    await flushPromises()
    expect(shown.findAll('[data-key]')).toHaveLength(1)
    expect(shown.text()).not.toContain('no results')
  })

  it('of a result send to its source, and it isn’t run again', async () => {
    const made = world()
    made.world.results['id-made of first'] = []
    const { shown } = await app(made, '/results/id-made of first')
    expect(shown.text()).toContain('a result')
    expect(shown.get('p.none a').attributes('href')).toBe('/results/id-first')
  })

  it('say why they can’t be read', async () => {
    const { shown } = await app(world(), '/results/id-gone')
    expect(shown.get('[role="alert"]').text()).toBe('unread: not_found: no dataset id-gone')
  })

  it('group a run’s outputs under its key, its time its first', () => {
    const p = provenanceOf('k')
    const all = byRun([
      resultOf('s', 'b', p, '2026-12-13T10:00:00Z'),
      resultOf('s', 'a', p, '2026-12-13T09:00:00Z'),
    ])
    expect(
      all.map(({ key, created, outputs }) => [key, created, outputs.map((o) => o.output)]),
    ).toEqual([['k', '2026-12-13T09:00:00Z', ['b', 'a']]])
  })
})

describe('Run again', () => {
  it('runs the recipe by its name on the dataset, as it ran; reused, it says so', async () => {
    const made = world()
    made.world.results['id-first'] = [
      resultOf('id-first', 'image', provenanceOf('k2')),
      resultOf('id-first', 'image', provenanceOf('k1', { tiles: null })),
    ]
    const { shown } = await app(made, '/results/id-first')
    await press('again', shown.get('[data-key="k1"]').element)
    await press('again', shown.get('[data-key="k2"]').element)
    // It says it runs the recipe as it is saved now, which the server runs by its name.
    const older = shown.get('[data-key="k1"]')
    expect(older.get('#again-k1').text()).toBe('developed as saved')
    expect(older.get('.again button').attributes('aria-describedby')).toBe('again-k1')
    expect(made.runs()).toEqual([
      { dataset: 'id-first', recipe: 'developed', colour: 'calibration', whole: true },
      { dataset: 'id-first', recipe: 'developed', colour: 'calibration', tile: [1024, 1024] },
    ])
    // This dataset's runs, followed here, not linked to the page they're on.
    expect(runs()).toEqual(['developed on first waiting', 'developed on first waiting'])
    const [k1, k2] = Object.keys(made.world.jobs)
    made.move(k1!, { state: 'succeeded', result: batchOf('id-first', 'k1', true) })
    made.move(k2!, { state: 'succeeded', result: batchOf('id-first', 'k9') })
    await flushPromises()
    expect(document.querySelectorAll('[data-run] a')).toHaveLength(0)
    expect(shown.get('[data-key="k1"] [data-reused]').text()).toBe('reused now')
    expect(shown.find('[data-key="k2"] [data-reused]').exists()).toBe(false)
  })

  it('says why the server refused it', async () => {
    const made = world()
    made.world.results['id-first'] = [resultOf('id-first', 'image', provenanceOf('k1'))]
    made.world.refusesRun['id-first'] = 'not_found: no recipe `developed`'
    const { shown } = await app(made, '/results/id-first')
    await press('again', shown.get('[data-key="k1"]').element)
    expect(shown.get('[data-key="k1"] [role="alert"]').text()).toBe(
      'not_found: no recipe `developed`',
    )
    delete made.world.refusesRun['id-first']
    await press('again', shown.get('[data-key="k1"]').element)
    expect(shown.find('[data-key="k1"] [role="alert"]').exists()).toBe(false)
  })
})

/** Frames of `values` each. */
const framesOf = (...values: unknown[]) =>
  values.map((one, i) => frameOf(i, { values: one } as never))

/** A run of `DEVELOPED` known by `key` on `first`, its white `white`, made at `created` after
 * those before, and its result's frames `frames`. */
function runOf(
  made: ReturnType<typeof world>,
  key: string,
  white: number,
  created: string,
  frames: unknown[],
) {
  const provenance = provenanceOf(key, { tiles: null })
  provenance.recipe.nodes[1]!.params = { levels: [{ black: 0, white }], curve: 'srgb' }
  const result = resultOf('id-first', 'image', provenance, created)
  result.dataset.frames = frames.length
  made.world.frames[result.dataset.id] = framesOf(...frames)
  // As the server gives them, the newest first.
  ;(made.world.results['id-first'] ??= []).unshift(result)
  return result
}

/** The table's rows as they read, a cell a string. */
const rowsOf = (within: VueWrapper | ReturnType<VueWrapper['get']>) =>
  within.findAll('tbody tr').map((tr) => tr.findAll('th, td').map((cell) => read(cell.text())))

describe('a run’s values', () => {
  it('are a table, a row a frame, read once opened, a thousand frames at a time', async () => {
    const made = world()
    const frames = Array.from({ length: 1_050 }, (_, i) => ({
      count: (i * 7) % 11,
      stats: { mean: i / 4, pixels: 10 },
    }))
    const result = runOf(made, 'k1', 4095, '2026-12-13T09:00:00Z', frames)
    const { shown } = await app(made, '/results/id-first')
    expect(made.framesAsked()).toEqual([])
    const values = shown.get('[data-values-of]')
    expect(values.get('summary').text()).toBe('values')
    ;(values.element as HTMLDetailsElement).open = true
    await values.trigger('toggle')
    await flushPromises()
    expect(made.framesAsked()).toEqual([
      { id: result.dataset.id, from: 0, count: 1_000 },
      { id: result.dataset.id, from: 1_000, count: 50 },
    ])
    expect(values.findAll('thead th').map((th) => th.text())).toEqual([
      'frame',
      'count',
      'stats.mean',
      'stats.pixels',
    ])
    // A hundred at a time, by their place.
    expect(rowsOf(values)).toHaveLength(100)
    expect(rowsOf(values).slice(0, 2)).toEqual([
      ['1', '0', '0', '10'],
      ['2', '7', '0.25', '10'],
    ])
    expect(read(values.get('.counted').text())).toBe('100 of 1050 100 more')
    await press('100 more', values.element)
    expect(rowsOf(values)).toHaveLength(200)
    expect(rowsOf(values)[199]![0]).toBe('200')
    for (let i = 0; i < 8; i++) await press('100 more', values.element)
    expect(read(values.get('.counted').text())).toBe('1000 of 1050 50 more')
    await press('50 more', values.element)
    expect(read(values.get('.counted').text())).toBe('1050 of 1050')
    // No name column when no frame has a name.
    expect(values.text()).not.toContain('name')
  })

  it('are sorted by a column, ascending, then descending, and by their place again', async () => {
    const made = world()
    runOf(made, 'k1', 4095, '2026-12-13T09:00:00Z', [
      { count: 3 },
      { count: 1 },
      {},
      { count: 2 },
      { count: 105 },
    ])
    made.world.frames['id-k1: image']![1]!.name = 'second'
    const { shown } = await app(made, '/results/id-first')
    const values = shown.get('[data-values-of]')
    ;(values.element as HTMLDetailsElement).open = true
    await values.trigger('toggle')
    await flushPromises()
    const order = () => rowsOf(values).map((row) => row[0])
    const sort = (column: string) => values.get(`[data-column="${column}"]`)
    expect(values.findAll('thead th').map((th) => th.text())).toEqual(['frame', 'name', 'count'])
    expect(rowsOf(values).slice(1, 3)).toEqual([
      ['2', 'second', '1'],
      ['3', '', ''],
    ])
    expect(sort('count').attributes('aria-sort')).toBe('none')
    expect(values.get('thead th').attributes('aria-sort')).toBe('ascending')
    await sort('count').get('button').trigger('click')
    expect(order()).toEqual(['2', '4', '1', '5', '3'])
    expect(sort('count').attributes('aria-sort')).toBe('ascending')
    expect(values.get('thead th').attributes('aria-sort')).toBe('none')
    await sort('count').get('button').trigger('click')
    expect(order()).toEqual(['5', '1', '4', '2', '3'])
    expect(sort('count').attributes('aria-sort')).toBe('descending')
    // Another column, ascending first, whichever way the last was.
    await values.get('thead th button').trigger('click')
    expect(order()).toEqual(['1', '2', '3', '4', '5'])
    await values.get('thead th button').trigger('click')
    expect(order()).toEqual(['5', '4', '3', '2', '1'])
    expect(values.get('thead th').attributes('aria-sort')).toBe('descending')
    // And each click on it after, the other way.
    for (const way of ['ascending', 'descending', 'ascending']) {
      await sort('count').get('button').trigger('click')
      expect(sort('count').attributes('aria-sort')).toBe(way)
    }
    expect(read(values.get('.counted').text())).toBe('5 of 5')
  })

  it('say when the run gave none, or can’t be read; and a run without frames has none', async () => {
    const made = world()
    runOf(made, 'k1', 4095, '2026-12-13T09:00:00Z', [{}, { text: 'x' }])
    runOf(made, 'k2', 2047, '2026-12-13T10:00:00Z', [{ n: 1 }])
    made.world.results['id-first']!.push(
      resultOf('id-first', 'image', provenanceOf('k3'), '2026-12-13T08:00:00Z'),
    )
    made.world.results['id-first']![2]!.dataset.frames = 0
    made.world.refusesFrames = undefined
    const { shown } = await app(made, '/results/id-first')
    expect(shown.find('[data-key="k3"] [data-values-of]').exists()).toBe(false)
    const open = async (key: string) => {
      const values = shown.get(`[data-key="${key}"] [data-values-of]`)
      ;(values.element as HTMLDetailsElement).open = true
      await values.trigger('toggle')
      await flushPromises()
      return values
    }
    expect((await open('k1')).get('[data-values]').text()).toBe('no values')
    made.world.refusesFrames = 'internal: the disk'
    expect((await open('k2')).get('[role="alert"]').text()).toBe(
      'values unread: internal: the disk',
    )
    // Closed, it is let go; opened again, read again.
    const k2 = shown.get('[data-key="k2"] [data-values-of]')
    ;(k2.element as HTMLDetailsElement).open = false
    await k2.trigger('toggle')
    expect(k2.find('[data-values]').exists()).toBe(false)
    made.world.refusesFrames = undefined
    expect(rowsOf(await open('k2'))).toEqual([['1', '1']])
  })
})

describe('two runs compared', () => {
  it('isn’t offered for one run', async () => {
    const made = world()
    runOf(made, 'k1', 4095, '2026-12-13T09:00:00Z', [{ n: 1 }])
    const { shown } = await app(made, '/results/id-first')
    expect(shown.find('[data-compared]').exists()).toBe(false)
  })

  it('names what differs between the one before and the newest, and their values', async () => {
    const made = world()
    runOf(made, 'k1', 4095, '2026-12-13T08:00:00Z', [{ n: 1, t: { a: 2 } }])
    runOf(made, 'k2', 2047, '2026-12-13T09:00:00Z', [
      { n: 1, t: { a: 3 } },
      { n: 4, t: { a: 1 } },
    ])
    runOf(made, 'k3', 1023, '2026-12-13T10:00:00Z', [{ n: 9 }])
    made.world.results['id-first']![0]!.provenance.tiles = [512, 512]
    const { shown } = await app(made, '/results/id-first')
    const compared = shown.get('[data-compared]')
    expect(compared.get('h2').text()).toBe('compared')
    const [a, b] = compared.findAllComponents(Select)
    expect([a!.props('modelValue'), b!.props('modelValue')]).toEqual(['k2', 'k3'])
    expect(a!.props('options')).toEqual([
      { value: 'k3', label: expect.stringMatching(/^developed at 2026-12-13 /) as string },
      { value: 'k2', label: expect.stringMatching(/^developed at /) as string },
      { value: 'k1', label: expect.stringMatching(/^developed at /) as string },
    ])
    expect(compared.get('caption').text()).toBe('2 differ')
    expect(rowsOf(compared.get('[data-differences]'))).toEqual([
      ['show.parameters.levels.0.white', '2047', '1023'],
      ['tiles', 'whole', '512 × 512'],
    ])
    // The older two: their values at frame 1, then 2.
    a!.vm.$emit('update:modelValue', 'k1')
    b!.vm.$emit('update:modelValue', 'k2')
    await flushPromises()
    expect(rowsOf(compared.get('[data-differences]'))).toEqual([
      ['show.parameters.levels.0.white', '4095', '2047'],
    ])
    expect(compared.get('caption').text()).toBe('one differs')
    expect(compared.get('.frame label').text()).toBe('frame of 2')
    const side = () => rowsOf(compared.get('[data-side]'))
    expect(side()).toEqual([
      ['n', '1', '1'],
      ['t.a differs', '2', '3'],
    ])
    compared.getComponent(NumberField).vm.$emit('update:modelValue', 2)
    await flushPromises()
    expect(side()).toEqual([
      ['n differs', '—', '4'],
      ['t.a differs', '—', '1'],
    ])
    expect(compared.get('[data-value="n"]').attributes('data-differs')).toBe('true')
    // Two of a frame each: frame 1 again; the second's values too.
    a!.vm.$emit('update:modelValue', 'k3')
    b!.vm.$emit('update:modelValue', 'k1')
    await flushPromises()
    expect(compared.get('.frame label').text()).toBe('frame of 1')
    expect(compared.getComponent(NumberField).props('modelValue')).toBe(1)
    expect(side()).toEqual([
      ['n differs', '9', '1'],
      ['t.a differs', '—', '2'],
    ])
    b!.vm.$emit('update:modelValue', 'k3')
    await flushPromises()
    expect(compared.get('p.none').text()).toBe('choose two')
  })

  it('says when they ran alike, and when they gave no values', async () => {
    const made = world()
    runOf(made, 'k1', 4095, '2026-12-13T08:00:00Z', [{}])
    runOf(made, 'k2', 4095, '2026-12-13T09:00:00Z', [{}])
    const { shown } = await app(made, '/results/id-first')
    const compared = shown.get('[data-compared]')
    expect(compared.get('[data-differences="none"]').text()).toBe('alike')
    expect(compared.find('[data-side]').exists()).toBe(false)
    expect(compared.findAll('p.none').map((p) => p.text())).toEqual(['alike', 'no values'])
  })

  it('keeps a run chosen while it is there, and chooses again when it is gone', async () => {
    const made = world()
    runOf(made, 'k1', 4095, '2026-12-13T08:00:00Z', [{}])
    runOf(made, 'k2', 2047, '2026-12-13T09:00:00Z', [{}])
    runOf(made, 'k3', 1023, '2026-12-13T10:00:00Z', [{}])
    runOf(made, 'k4', 511, '2026-12-13T11:00:00Z', [{}])
    const { shown, tell } = await app(made, '/results/id-first')
    const compared = () => shown.get('[data-compared]')
    // The page's only choices are the comparison's.
    const chosen = () =>
      shown.findAllComponents(Select).map((one) => one.props('modelValue') as string)
    const gone = (key: string) => {
      const all = made.world.results['id-first']!
      all.splice(
        all.findIndex(({ provenance }) => provenance.key === key),
        1,
      )
      tell('deleted', made.world.datasets[0]!, 'id-first')
    }
    expect(chosen()).toEqual(['k3', 'k4'])
    const [a, b] = compared().findAllComponents(Select)
    a!.vm.$emit('update:modelValue', 'k1')
    b!.vm.$emit('update:modelValue', 'k2')
    await flushPromises()
    expect(chosen()).toEqual(['k1', 'k2'])
    // The first gone: another than the second.
    gone('k1')
    await vi.waitFor(() => expect(chosen()).toEqual(['k4', 'k2']))
    // The second gone: the newest, and the first then another.
    gone('k2')
    await vi.waitFor(() => expect(chosen()).toEqual(['k3', 'k4']))
    gone('k3')
    await vi.waitFor(() => expect(shown.find('[data-compared]').exists()).toBe(false))
  })

  it('says why their values can’t be read', async () => {
    const made = world()
    runOf(made, 'k1', 4095, '2026-12-13T08:00:00Z', [{ n: 1 }])
    runOf(made, 'k2', 2047, '2026-12-13T09:00:00Z', [{ n: 2 }])
    made.world.refusesFrames = 'internal: the disk'
    const { shown } = await app(made, '/results/id-first')
    expect(shown.get('[data-compared] [role="alert"]').text()).toBe(
      'values unread: internal: the disk',
    )
  })
})

describe('Run again’s note', () => {
  it('names what has changed in the recipe since it ran', async () => {
    const made = world()
    runOf(made, 'k1', 4095, '2026-12-13T08:00:00Z', [{}])
    runOf(made, 'k2', 2047, '2026-12-13T09:00:00Z', [{}])
    made.world.recipes[made.world.recipes.length - 1] = savedOf({
      ...DEVELOPED,
      nodes: [
        DEVELOPED.nodes[0]!,
        { ...DEVELOPED.nodes[1]!, params: { levels: [{ black: 0, white: 2047 }], curve: 'srgb' } },
      ],
    })
    const { shown } = await app(made, '/results/id-first')
    expect(read(shown.get('#again-k2').text())).toBe('developed as saved')
    expect(shown.get('#again-k1 p').text()).toBe('developed changed:')
    expect(read(shown.get('#again-k1 li').text())).toBe(
      'show.parameters.levels.0.white 4095 to 2047',
    )
    expect(shown.get('[data-key="k1"] [data-change]').attributes('data-change')).toBe(
      'show.parameters.levels.0.white',
    )
    expect(made.opened()).toEqual(['developed'])
  })

  it('says the recipe is gone, and can’t be run again; a recipe unread says nothing more', async () => {
    const made = world()
    runOf(made, 'k1', 4095, '2026-12-13T08:00:00Z', [{}])
    made.world.recipes.pop()
    const { shown, tell } = await app(made, '/results/id-first')
    expect(shown.get('#again-k1').text()).toBe('developed gone')
    expect(shown.get('[data-key="k1"] .again button').attributes('disabled')).toBeDefined()
    // Read again with the results.
    made.world.recipes.push(savedOf(DEVELOPED))
    made.world.refuses.developed = 'internal: the disk'
    tell('made', made.world.datasets[0]!, 'id-first')
    await vi.waitFor(() => expect(made.opened()).toHaveLength(2))
    await flushPromises()
    expect(shown.get('#again-k1').text()).toBe('developed as saved')
    expect(shown.get('[data-key="k1"] .again button').attributes('disabled')).toBeUndefined()
  })

  it('keeps the latest read of the recipes', async () => {
    const made = world()
    runOf(made, 'k1', 4095, '2026-12-13T08:00:00Z', [{}])
    let go = () => undefined as void
    made.world.slow.developed = new Promise<void>((resolve) => (go = resolve))
    made.world.recipes.pop()
    const { shown, tell } = await app(made, '/results/id-first')
    made.world.slow = {}
    made.world.recipes.push(savedOf(DEVELOPED))
    tell('made', made.world.datasets[0]!, 'id-first')
    await vi.waitFor(() => expect(made.opened()).toHaveLength(2))
    await flushPromises()
    expect(shown.get('#again-k1').text()).toBe('developed as saved')
    // The first answered last, the recipe gone by then: let go.
    made.world.recipes.pop()
    go()
    await flushPromises()
    expect(shown.get('#again-k1').text()).toBe('developed as saved')
  })
})
