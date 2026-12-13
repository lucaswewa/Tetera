// The `pipeline` Thing by hand (P4.09a′): its recipes, Tetera's own and those saved, which the test
// changes; its catalogue; and each recipe answered as the server gives it, held until let go, or
// refused in the server's words. The description is the one recorded. A recipe checked, its
// problems the test's, each answer held until let go; saved, as the server refuses it, or kept;
// and deleted (P4.09a‴). The projects and their datasets, a run of a recipe on one made a job, which
// the test moves along, telling the active jobs, and a dataset's results (P4.09b). A dataset's
// frames, as many at a time as asked, or refused (P4.09b′).
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type { components } from '../src/api/schema'
import type { Dataset, Project } from '../src/features/gallery/datasets'
import type { Frame } from '../src/features/recipes/table'
import type { Listed } from '../src/features/recipes/library'
import type { Catalogue } from '../src/features/recipes/ports'
import type { Problem, Recipe } from '../src/features/recipes/recipe'
import type { Job, Result } from '../src/features/recipes/runs'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { STOCK_CATALOGUE, STOCK_RECIPES } from './recipes'
import { detailsOf } from './gallery'
import { job } from './jobs'
import { eventOf, fakeSockets, valueOf } from './sockets'
import things from './things.json'

type Change = components['schemas']['datasets_changed_data']

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** Tetera's own recipes' files, in the order the server lists them (`tetera-pipeline`'s
 * `recipe.rs`). */
const STOCK_ORDER = [
  'live-chain',
  'crop-and-measure',
  'denoise',
  'denoise-and-colour',
  'raw-to-colour',
]

/** A recipe of the user's, saved at `changed`. */
export const savedOf = (recipe: Recipe, changed = '2026-12-13T09:05:07Z') => ({
  recipe,
  listed: {
    name: recipe.name,
    summary: recipe.summary ?? '',
    stock: false,
    created: changed,
    changed,
  },
})

export function pipelineWorld() {
  const asked: string[] = []
  const world = {
    /** The recipes, by name: Tetera's own in the server's order, then any saved. */
    recipes: STOCK_ORDER.map((file) => STOCK_RECIPES[file]!).map((recipe) => ({
      recipe,
      listed: { name: recipe.name, summary: recipe.summary ?? '', stock: true } as Listed,
    })),
    catalogue: STOCK_CATALOGUE as Catalogue,
    /** Why a recipe can't be read, by its name, if it can't. */
    refuses: {} as Record<string, string>,
    /** What a recipe's answer waits for, by its name, if for anything. */
    slow: {} as Record<string, Promise<void>>,
    /** What the catalogue's answer waits for, if anything. */
    catalogueAfter: undefined as Promise<void> | undefined,
    /** A recipe's problems, as the check gives them; what it throws, the check's refusal. */
    problems: (() => []) as (recipe: Recipe) => Problem[],
    /** What each check's answer waits for, in turn, if anything. */
    checksAfter: [] as Promise<void>[],
    /** Why saving or deleting is refused, if it is. */
    refusesSaving: undefined as string | undefined,
    /** What a save's answer waits for, if anything. */
    saveAfter: undefined as Promise<void> | undefined,
    projects: [] as Project[],
    datasets: [] as Dataset[],
    /** Why the datasets' lists can't be read, if they can't. */
    refusesLists: undefined as string | undefined,
    /** What the projects' answer waits for, if anything; and each list's, in turn. */
    projectsAfter: undefined as Promise<void> | undefined,
    listsAfter: [] as Promise<void>[],
    /** Each dataset's results, by its id. */
    results: {} as Record<string, Result[]>,
    /** Why a run is refused, by its dataset's id. */
    refusesRun: {} as Record<string, string>,
    /** The runs' jobs, by their id. */
    jobs: {} as Record<string, Job>,
    /** How a run's job stands by the time it is first read, if it isn't as it was made. */
    ends: undefined as Partial<Job> | undefined,
    /** Each dataset's frames, by its id; and why they can't be read, if they can't. */
    frames: {} as Record<string, Frame[]>,
    refusesFrames: undefined as string | undefined,
  }
  /** An action's answer: its output, or its refusal in the server's words. */
  const answer = (path: string, output: unknown, detail?: string) => {
    if (detail === undefined)
      return response(json({ ...answers.completed.body, action: path, output }, 201))
    const error = { ...answers.failed.body.error, detail }
    return response(json({ ...answers.failed.body, action: path, error }, 201))
  }
  const named = (name: string) => world.recipes.findIndex(({ listed }) => listed.name === name)
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    const body = request.method === 'POST' ? await request.text() : ''
    asked.push(body === '' ? `${request.method} ${path}` : `${request.method} ${path} ${body}`)
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/datasets/projects') {
      await world.projectsAfter
      return response(json(world.projects))
    }
    if (path === '/datasets/list') {
      const { project } = JSON.parse(body) as { project: string }
      // Read as it is when answered.
      await world.listsAfter.shift()
      const listed = world.datasets.filter((one) => one.project === project)
      return answer(path, listed, world.refusesLists)
    }
    if (path === '/datasets/get') {
      const { id } = JSON.parse(body) as { id: string }
      const info = world.datasets.find((one) => one.id === id)
      return answer(path, info && detailsOf(info), info ? undefined : `not_found: no dataset ${id}`)
    }
    if (path === '/datasets/frames') {
      const { id, from, count } = JSON.parse(body) as { id: string; from: number; count: number }
      const page = (world.frames[id] ?? []).slice(from, from + count)
      return answer(path, page, world.refusesFrames)
    }
    if (path === '/pipeline/results') {
      const { dataset } = JSON.parse(body) as { dataset: string }
      return answer(path, world.results[dataset] ?? [])
    }
    if (path === '/pipeline/run') {
      const { dataset, recipe } = JSON.parse(body) as { dataset: string; recipe: string }
      const why = world.refusesRun[dataset]
      if (why !== undefined) return answer(path, null, why)
      const made = job({ kind: 'compute', name: `batch ${recipe}`, state: 'queued' })
      world.jobs[made.id] = { ...made, ...world.ends }
      return answer(path, made)
    }
    if (path === '/jobs/get') {
      const { id } = JSON.parse(body) as { id: string }
      const found = world.jobs[id]
      return answer(path, found, found ? undefined : `not_found: no job ${id}`)
    }
    if (path === '/pipeline/recipes')
      return response(json(world.recipes.map(({ listed }) => listed)))
    if (path === '/pipeline/catalogue') {
      await world.catalogueAfter
      return response(json(world.catalogue))
    }
    if (path === '/pipeline/check') {
      const { recipe } = JSON.parse(body) as { recipe: Recipe }
      await world.checksAfter.shift()
      try {
        return answer(path, world.problems(recipe))
      } catch (e) {
        return answer(path, null, (e as Error).message)
      }
    }
    if (path === '/pipeline/save_recipe') {
      const { recipe } = JSON.parse(body) as { recipe: Recipe }
      await world.saveAfter
      const at = named(recipe.name)
      const why =
        world.refusesSaving ??
        (world.recipes[at]?.listed.stock
          ? `invalid_argument: recipe \`${recipe.name}\` is Tetera's own`
          : undefined) ??
        (world.problems(recipe).length > 0 ? 'invalid_argument: it has problems' : undefined)
      if (why !== undefined) return answer(path, null, why)
      const saved = savedOf(recipe)
      if (at === -1) world.recipes.push(saved)
      else world.recipes[at] = saved
      return answer(path, saved.listed)
    }
    if (path === '/pipeline/delete_recipe') {
      const { name } = JSON.parse(body) as { name: string }
      if (world.refusesSaving !== undefined) return answer(path, null, world.refusesSaving)
      world.recipes.splice(named(name), 1)
      return answer(path, null)
    }
    if (path !== '/pipeline/get_recipe') return response(answers.notFound as Recorded)
    const { name } = JSON.parse(body) as { name: string }
    await world.slow[name]
    const found = world.recipes[named(name)]
    const detail = world.refuses[name] ?? (found ? undefined : `not_found: no recipe \`${name}\``)
    return answer(path, found?.recipe, detail)
  })
  const state = shallowRef<ConnectionState>('online')
  const fake = fakeSockets()
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** The recipes asked for, by name. */
  const opened = () =>
    asked
      .filter((one) => one.startsWith('POST /pipeline/get_recipe '))
      .map((one) => (JSON.parse(one.slice(26)) as { name: string }).name)
  /** The recipes checked, each as it was sent. */
  const checked = () =>
    asked
      .filter((one) => one.startsWith('POST /pipeline/check '))
      .map((one) => (JSON.parse(one.slice(21)) as { recipe: Recipe }).recipe)
  /** The frames asked for, each as it was sent. */
  const framesAsked = () =>
    asked
      .filter((one) => one.startsWith('POST /datasets/frames '))
      .map((one) => JSON.parse(one.slice(22)) as { id: string; from: number; count: number })
  /** The runs asked for, each as it was sent. */
  const runs = () =>
    asked
      .filter((one) => one.startsWith('POST /pipeline/run '))
      .map((one) => JSON.parse(one.slice(19)) as Record<string, unknown>)
  /** Job `id` moved along as `given`, and the active jobs told: those queued and running. */
  const move = (id: string, given: Partial<Job>) => {
    world.jobs[id] = { ...world.jobs[id]!, ...given }
    const active = Object.values(world.jobs).filter(({ state }) =>
      ['queued', 'running'].includes(state),
    )
    fake.last('jobs').tell(valueOf('active', active))
  }
  /** The server tells that `dataset` changed; a result of `source`'s. */
  const tell = (what: Change['what'], { project, id }: Dataset, source: string | null = null) =>
    fake
      .last('datasets')
      .tell(eventOf('changed', { what, project, dataset: id, source } satisfies Change))
  return { world, asked, api, state, fake, provide, opened, checked, runs, framesAsked, move, tell }
}
