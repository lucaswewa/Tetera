// A recipe edited as a list (P4.09a, Q39: a list first; OScope's ADR-0052 and ADR-0053): the
// recipe is the only state, and every edit a pure function from one recipe to the next, which
// never changes the one it is given. Its steps are its nodes in running order, each after those
// that feed it. What an edit leaves unfed is marked, not mended: the server's check says the
// rest. No Vue in it.
import type { components } from '../../api/schema'
import { entryOf, type Catalogue } from './ports'

export type Recipe = components['schemas']['pipeline_get_recipe_output']
export type Step = Recipe['nodes'][number]
export type PortType = Recipe['inputs'][string]
export type Problem = components['schemas']['pipeline_check_output'][number]
export type Place = Problem['place']

/** A reference's parts: a step's id and its output's name, or a recipe input's name alone. As
 * the server splits it, at its first dot. */
export function parts(reference: string): { readonly from: string; readonly port?: string } {
  const dot = reference.indexOf('.')
  return dot < 0
    ? { from: reference }
    : { from: reference.slice(0, dot), port: reference.slice(dot + 1) }
}

/** `recipe` with its steps in running order: each after the steps that feed it, ties in the
 * recipe's order, and the steps of a cycle where they stand. The same recipe if they are. */
export function ordered(recipe: Recipe): Recipe {
  const steps = recipe.nodes
  const index = new Map<string, number>()
  steps.forEach(({ id }, i) => index.has(id) || index.set(id, i))
  const feeding = steps.map((step) =>
    Object.values(step.inputs).flatMap((reference) => {
      const { from, port } = parts(reference)
      const at = port === undefined ? undefined : index.get(from)
      return at === undefined ? [] : [at]
    }),
  )
  const placed = steps.map(() => false)
  const order: number[] = []
  while (order.length < steps.length) {
    const ready = steps.findIndex((_, i) => !placed[i] && feeding[i]!.every((d) => placed[d]))
    // None ready: a cycle, whose first step is set down where it is.
    const next = ready >= 0 ? ready : placed.indexOf(false)
    placed[next] = true
    order.push(next)
  }
  return order.every((at, i) => at === i)
    ? recipe
    : { ...recipe, nodes: order.map((at) => steps[at]!) }
}

const step = (recipe: Recipe, id: string) => recipe.nodes.find((one) => one.id === id)

/** Each step's references, and the outputs' if `outputs`, `change`d: a step whose references
 * come back unchanged is kept. */
function referring(recipe: Recipe, change: (reference: string) => string, outputs = true): Recipe {
  const nodes = recipe.nodes.map((one) => {
    const entries = Object.entries(one.inputs)
    const changed = entries.map(([port, reference]) => [port, change(reference)] as const)
    return changed.every(([, r], i) => r === entries[i]![1])
      ? one
      : { ...one, inputs: Object.fromEntries(changed) }
  })
  if (!outputs) return { ...recipe, nodes }
  return {
    ...recipe,
    nodes,
    outputs: Object.fromEntries(
      Object.entries(recipe.outputs).map(([name, reference]) => [name, change(reference)]),
    ),
  }
}

/** `object` with key `from` called `to`, in its place. */
const renamedKey = <T>(object: Record<string, T>, from: string, to: string): Record<string, T> =>
  Object.fromEntries(Object.entries(object).map(([key, value]) => [key === from ? to : key, value]))

const without = <T>(object: Record<string, T>, name: string): Record<string, T> =>
  Object.fromEntries(Object.entries(object).filter(([key]) => key !== name))

/** The recipe named `name`: the same recipe if it is already. */
export const named = (recipe: Recipe, name: string): Recipe =>
  recipe.name === name ? recipe : { ...recipe, name }

/** The recipe saying what it does, `summary`: the same recipe if it says it already. */
export const summarised = (recipe: Recipe, summary: string): Recipe =>
  (recipe.summary ?? '') === summary ? recipe : { ...recipe, summary }

/** The recipe with an input `name` of type `type`: added, or retyped. */
export const withInput = (recipe: Recipe, name: string, type: PortType): Recipe => ({
  ...recipe,
  inputs: { ...recipe.inputs, [name]: type },
})

/** Input `from` called `to`, and the steps that used it following. An output comes from a step,
 * as the server has it, so one from an input is left as it was, marked. */
export function renamedInput(recipe: Recipe, from: string, to: string): Recipe {
  if (!(from in recipe.inputs) || from === to) return recipe
  const followed = referring(recipe, (reference) => (reference === from ? to : reference), false)
  return { ...followed, inputs: renamedKey(recipe.inputs, from, to) }
}

/** Input `name` gone; what used it is left unfed. */
export const withoutInput = (recipe: Recipe, name: string): Recipe => ({
  ...recipe,
  inputs: without(recipe.inputs, name),
})

/** An id for a step of node `node` that no step or input has: the node's last word, then
 * numbered, as `crop`, `crop_2`. */
export function freeId(recipe: Recipe, node: string): string {
  const word = node.slice(node.lastIndexOf('.') + 1) || 'step'
  const taken = (id: string) => id in recipe.inputs || step(recipe, id) !== undefined
  if (!taken(word)) return word
  for (let n = 2; ; n++) if (!taken(`${word}_${n}`)) return `${word}_${n}`
}

/** A step of node `node`, fed by nothing yet and with no parameters, after step `after`, or at
 * the end. */
export function withStep(recipe: Recipe, node: string, after?: string): Recipe {
  const added: Step = { id: freeId(recipe, node), node, params: {}, inputs: {} }
  const at = after === undefined ? -1 : recipe.nodes.findIndex(({ id }) => id === after)
  const nodes = [...recipe.nodes]
  nodes.splice(at < 0 ? nodes.length : at + 1, 0, added)
  return { ...recipe, nodes }
}

/** Step `id` changed by `change`. */
function changedStep(recipe: Recipe, id: string, change: (one: Step) => Step): Recipe {
  if (step(recipe, id) === undefined) return recipe
  return { ...recipe, nodes: recipe.nodes.map((one) => (one.id === id ? change(one) : one)) }
}

/** What is wrong with `name` as a recipe's, as the server has it: none, `unnamed`, or `malformed`,
 * past 64 characters, beginning or ending with a space, or holding a control character. */
export function nameFault(name: string): 'unnamed' | 'malformed' | undefined {
  if (name === '') return 'unnamed'
  const fine =
    [...name].length <= 64 && !name.startsWith(' ') && !name.endsWith(' ') && !/\p{Cc}/u.test(name)
  return fine ? undefined : 'malformed'
}

/** Step `id`'s parameters, `params`: the same recipe if they are what it has. */
export const withParams = (recipe: Recipe, id: string, params: unknown): Recipe =>
  JSON.stringify(step(recipe, id)?.params) === JSON.stringify(params)
    ? recipe
    : changedStep(recipe, id, (one) => ({ ...one, params }))

/** Step `id` at its node's `version`, or at the latest the catalogue has. */
export const withVersion = (recipe: Recipe, id: string, version: number | undefined) =>
  changedStep(recipe, id, (one) => {
    if (version !== undefined) return { ...one, version }
    const latest = { ...one }
    delete latest.version
    return latest
  })

/** Step `id`'s input `port` fed by `reference`, or by nothing. */
export const fed = (recipe: Recipe, id: string, port: string, reference: string | undefined) =>
  changedStep(recipe, id, (one) => ({
    ...one,
    inputs:
      reference === undefined ? without(one.inputs, port) : { ...one.inputs, [port]: reference },
  }))

/** Step `from` called `to`, and what used its outputs following. */
export function renamedStep(recipe: Recipe, from: string, to: string): Recipe {
  if (step(recipe, from) === undefined || from === to) return recipe
  const followed = referring(recipe, (reference) => {
    const { from: id, port } = parts(reference)
    return port !== undefined && id === from ? `${to}.${port}` : reference
  })
  return changedStep(followed, from, (one) => ({ ...one, id: to }))
}

/** Step `id` moved `by` places, one up or one down; the same recipe at either end. What a step
 * moved above its source leaves is marked. */
export function movedStep(recipe: Recipe, id: string, by: -1 | 1): Recipe {
  const at = recipe.nodes.findIndex((one) => one.id === id)
  const to = at + by
  if (at < 0 || to < 0 || to >= recipe.nodes.length) return recipe
  const nodes = [...recipe.nodes]
  ;[nodes[at], nodes[to]] = [nodes[to]!, nodes[at]!]
  return { ...recipe, nodes }
}

/** Step `id` gone; what used it is left unfed. */
export const withoutStep = (recipe: Recipe, id: string): Recipe => ({
  ...recipe,
  nodes: recipe.nodes.filter((one) => one.id !== id),
})

/** The recipe with an output `name` from `reference`: added, or fed anew. */
export const withOutput = (recipe: Recipe, name: string, reference: string): Recipe => ({
  ...recipe,
  outputs: { ...recipe.outputs, [name]: reference },
})

/** Output `from` called `to`. */
export const renamedOutput = (recipe: Recipe, from: string, to: string): Recipe =>
  from in recipe.outputs && from !== to
    ? { ...recipe, outputs: renamedKey(recipe.outputs, from, to) }
    : recipe

/** Output `name` gone. */
export const withoutOutput = (recipe: Recipe, name: string): Recipe => ({
  ...recipe,
  outputs: without(recipe.outputs, name),
})

/** Why a reference doesn't feed: nothing does; what it names isn't there; or it is a step at or
 * after the one it feeds. */
export type Unfed = 'nothing' | 'gone' | 'later'

/** What is left unfed, in the list's order: each step's inputs its node has, then the outputs. A
 * step whose node the catalogue hasn't is let be: the check says why. */
export function unfed(
  recipe: Recipe,
  catalogue: Catalogue,
): readonly { readonly place: Place; readonly why: Unfed }[] {
  const found: { place: Place; why: Unfed }[] = []
  const position = (id: string) => recipe.nodes.findIndex((one) => one.id === id)
  /** Why `reference` can't feed what is at `at` in the list, if it can't. */
  const why = (reference: string | undefined, at: number, input: boolean): Unfed | undefined => {
    if (reference === undefined) return 'nothing'
    const { from, port } = parts(reference)
    if (port === undefined) return input && from in recipe.inputs ? undefined : 'gone'
    const source = position(from)
    if (source < 0) return 'gone'
    const entry = entryOf(catalogue, recipe.nodes[source]!)
    if (entry !== undefined && !entry.outputs.some(({ name }) => name === port)) return 'gone'
    return source >= at ? 'later' : undefined
  }
  recipe.nodes.forEach((one, at) => {
    for (const { name } of entryOf(catalogue, one)?.inputs ?? []) {
      const said = why(one.inputs[name], at, true)
      if (said !== undefined)
        found.push({ place: { kind: 'port', node: one.id, port: name }, why: said })
    }
  })
  for (const [name, reference] of Object.entries(recipe.outputs)) {
    const said = why(reference, recipe.nodes.length, false)
    if (said !== undefined) found.push({ place: { kind: 'output', name }, why: said })
  }
  return found
}
