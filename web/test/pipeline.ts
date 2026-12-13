// The `pipeline` Thing by hand (P4.09a′): its recipes, Tetera's own and those saved, which the test
// changes; its catalogue; and each recipe answered as the server gives it, held until let go, or
// refused in the server's words. The description is the one recorded. A recipe checked, its
// problems the test's, each answer held until let go; saved, as the server refuses it, or kept;
// and deleted (P4.09a‴).
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type { Listed } from '../src/features/recipes/library'
import type { Catalogue } from '../src/features/recipes/ports'
import type { Problem, Recipe } from '../src/features/recipes/recipe'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { STOCK_CATALOGUE, STOCK_RECIPES } from './recipes'
import { fakeSockets } from './sockets'
import things from './things.json'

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
  return { world, asked, api, state, fake, provide, opened, checked }
}
