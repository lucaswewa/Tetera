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
import { datasetOf, projectOf } from '../../../test/gallery'
import { pipelineWorld, savedOf } from '../../../test/pipeline'
import { valueOf } from '../../../test/sockets'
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
