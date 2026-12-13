// What may feed what in a recipe (P4.09a): a port's type against a value's, as the server's
// `PortType::accepts` and `following` decide; each step's outputs' types, known as far as its
// sources' are; and the sources a step's input may take, the recipe's inputs and earlier steps'
// outputs of a type it accepts. No Vue in it.
import type { components } from '../../api/schema'
import type { PortType, Recipe, Step } from './recipe'

export type Entry = components['schemas']['pipeline_catalogue_value'][number]
export type Catalogue = readonly Entry[]

/** Whether a port of type `port` takes a value of `given`, a type with nothing left open: an
 * image's channels and samples left out on the port take any. */
export function accepts(port: PortType, given: PortType): boolean {
  if (port.kind === 'image' && given.kind === 'image')
    return (
      (!said(port.channels) || port.channels === given.channels) &&
      (!said(port.sample) || port.sample === given.sample)
    )
  if (port.kind === 'encoded' && given.kind === 'encoded') return port.format === given.format
  return port.kind === given.kind
}

/** Whether a part of a type is given: left out, or `null`, it is open. */
const said = <T>(part: T | null | undefined): part is T => part !== null && part !== undefined

/** Whether `type` leaves nothing open, as a recipe's input must. */
export const isConcrete = (type: PortType): boolean =>
  type.kind !== 'image' || (said(type.channels) && said(type.sample))

/** `type` with what it leaves open taken from `input`'s. */
export function following(type: PortType, input: PortType): PortType {
  if (type.kind !== 'image' || input.kind !== 'image') return type
  return {
    kind: 'image',
    channels: type.channels ?? input.channels ?? null,
    sample: type.sample ?? input.sample ?? null,
  }
}

/** The catalogue's entry for `step`'s node: the version it asks for, or the latest. */
export function entryOf(catalogue: Catalogue, step: Pick<Step, 'node' | 'version'>) {
  const all = catalogue.filter(({ id }) => id === step.node)
  if (said(step.version)) return all.find(({ version }) => version === step.version)
  return all.reduce<Entry | undefined>(
    (latest, one) => (latest && latest.version > one.version ? latest : one),
    undefined,
  )
}

/** Where a value comes from, and its type. */
export interface Source {
  /** As a step's input names it: an input's name, or `step.port`. */
  readonly reference: string
  readonly type: PortType
}

/** Each step's outputs' types, by its id, in the list's order: one known when every input is fed
 * from above by a type it accepts, as the server knows it; otherwise none of them. */
export function typesOf(
  recipe: Recipe,
  catalogue: Catalogue,
): ReadonlyMap<string, readonly PortType[]> {
  const known = new Map<string, readonly PortType[]>()
  const typeOf = (reference: string): PortType | undefined => {
    const dot = reference.indexOf('.')
    if (dot < 0) return recipe.inputs[reference]
    const index = known.get(reference.slice(0, dot))
    const entry = index && entryFor(reference.slice(0, dot))
    const at = entry?.outputs.findIndex(({ name }) => name === reference.slice(dot + 1)) ?? -1
    return at < 0 ? undefined : index![at]
  }
  const entryFor = (id: string) => {
    const one = recipe.nodes.find((step) => step.id === id)
    return one && entryOf(catalogue, one)
  }
  for (const step of recipe.nodes) {
    if (known.has(step.id)) continue
    const entry = entryOf(catalogue, step)
    if (entry === undefined) continue
    const given = entry.inputs.map(({ name, type }) => {
      const reference = step.inputs[name]
      const one = reference === undefined ? undefined : typeOf(reference)
      return one !== undefined && accepts(type, one) ? one : undefined
    })
    if (given.some((one) => one === undefined)) continue
    known.set(
      step.id,
      entry.outputs.map(({ type, follows }) => {
        const input = entry.inputs.findIndex(({ name }) => name === follows)
        return input < 0 ? type : following(type, given[input]!)
      }),
    )
  }
  return known
}

/** What may feed step `id`'s input `port`: the recipe's inputs, then each earlier step's outputs
 * whose type is known, of a type the port accepts. None for a step or port that isn't. */
export function sourcesFor(
  recipe: Recipe,
  catalogue: Catalogue,
  id: string,
  port: string,
): readonly Source[] {
  const at = recipe.nodes.findIndex((step) => step.id === id)
  const entry = at < 0 ? undefined : entryOf(catalogue, recipe.nodes[at]!)
  const wanted = entry?.inputs.find(({ name }) => name === port)?.type
  if (wanted === undefined) return []
  return earlier(recipe, catalogue, at, true).filter(({ type }) => accepts(wanted, type))
}

/** What may feed the recipe's outputs: every step's outputs whose type is known. */
export const outputSources = (recipe: Recipe, catalogue: Catalogue): readonly Source[] =>
  earlier(recipe, catalogue, recipe.nodes.length, false)

/** The inputs, if `inputs`, then the outputs of the steps before `at`, whose types are known. */
function earlier(recipe: Recipe, catalogue: Catalogue, at: number, inputs: boolean): Source[] {
  const types = typesOf(recipe, catalogue)
  const given = inputs
    ? Object.entries(recipe.inputs)
        .filter(([, type]) => isConcrete(type))
        .map(([reference, type]) => ({ reference, type }))
    : []
  const made = recipe.nodes.slice(0, at).flatMap((step) => {
    const out = types.get(step.id)
    const entry = entryOf(catalogue, step)
    return out === undefined || entry === undefined
      ? []
      : entry.outputs.map(({ name }, i) => ({ reference: `${step.id}.${name}`, type: out[i]! }))
  })
  return [...given, ...made]
}
