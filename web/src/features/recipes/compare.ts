// Two runs compared (P4.09b′; OScope's W7.4): what each ran, flattened to paths, and the paths
// whose values differ. A run's steps by their id, each with its node, the version that ran, each of
// its parameters to its leaves, nested objects by name and lists by place, and what feeds each of
// its inputs; the recipe's inputs and outputs; and how it ran: its calibration, tiles, backend and
// Tetera's version. And what has changed in a saved recipe since a run of it. No Vue in it.
import type { Recipe } from './recipe'
import type { Provenance, RanOn } from './runs'

/** A path, and the value at it, as text. */
type Facets = Map<string, { path: string[]; text: string }>

/** A path whose value differs: its value in each, if it has one there. */
export interface Difference {
  path: string[]
  a: string | undefined
  b: string | undefined
}

const keyOf = (path: readonly string[]) => path.join('\u0000')

function put(into: Facets, path: string[], text: string): void {
  into.set(keyOf(path), { path, text })
}

/** `value` to its leaves under `path`: an object's parts by name, a list's by place, and an empty
 * one as itself, so that a part added to it is seen. */
export function leaves(value: unknown, path: string[], into: Facets = new Map()): Facets {
  const parts: [string, unknown][] | undefined = Array.isArray(value)
    ? value.map((one, i) => [String(i), one])
    : typeof value === 'object' && value !== null
      ? Object.entries(value)
      : undefined
  if (parts === undefined || parts.length === 0) put(into, path, JSON.stringify(value) ?? 'null')
  else for (const [name, part] of parts) leaves(part, [...path, name], into)
  return into
}

/** `recipe`'s steps, inputs and outputs; each step's version as `version` says. */
function recipeFacets(
  recipe: Recipe,
  version: (id: string) => number | null | undefined,
  into: Facets = new Map(),
): Facets {
  for (const { id, node, params, inputs } of recipe.nodes) {
    put(into, [id, 'node'], node)
    const v = version(id)
    if (v !== undefined && v !== null) put(into, [id, 'version'], String(v))
    leaves(params ?? {}, [id, 'parameters'], into)
    for (const [port, feed] of Object.entries(inputs ?? {})) put(into, [id, 'inputs', port], feed)
  }
  for (const [name, type] of Object.entries(recipe.inputs ?? {}))
    put(into, ['inputs', name], JSON.stringify(type))
  for (const [name, feed] of Object.entries(recipe.outputs)) put(into, ['outputs', name], feed)
  return into
}

/** What is compared of a run of `provenance`. */
export function facets(provenance: Provenance): Facets {
  const { recipe, nodes, tiles, backend, tetera } = provenance
  const ran = (id: string) => nodes.find((one) => one.id === id)?.version
  const into = recipeFacets(
    recipe,
    (id) => ran(id) ?? recipe.nodes.find((n) => n.id === id)?.version,
  )
  const set = ((provenance.inputs ?? {}) as RanOn).calibration
  put(into, ['calibration'], set ? `${set.objective ?? '?'}, ${set.version ?? '?'}` : 'none')
  put(into, ['tiles'], tiles ? tiles.join(' × ') : 'whole')
  put(into, ['backend'], backend)
  put(into, ['tetera'], tetera)
  return into
}

/** Whether `facets` has a path at `path` or under it. */
function under(facets: Facets, path: readonly string[]): boolean {
  const key = keyOf(path)
  return [...facets.keys()].some((one) => one === key || one.startsWith(`${key}\u0000`))
}

/** The paths of `a` and `b` whose values differ, `a`'s in its order, then `b`'s own. One empty in
 * one, where the other has parts under it, is left to its parts. */
function differing(a: Facets, b: Facets, skip: (key: string) => boolean = () => false) {
  const hollow = (one: { path: string[]; text: string } | undefined, other: Facets) =>
    one !== undefined && ['{}', '[]'].includes(one.text) && under(other, one.path)
  const found: Difference[] = []
  for (const key of new Set([...a.keys(), ...b.keys()])) {
    const [x, y] = [a.get(key), b.get(key)]
    if (x?.text === y?.text || skip(key)) continue
    if ((y === undefined && hollow(x, b)) || (x === undefined && hollow(y, a))) continue
    found.push({ path: (x ?? y)!.path, a: x?.text, b: y?.text })
  }
  return found
}

/** What differs between runs of `a` and `b`. */
export const differences = (a: Provenance, b: Provenance): Difference[] =>
  differing(facets(a), facets(b))

/** What has changed in `saved` since a run of it as `ran`: `a` as it ran, `b` as saved. What the
 * run filled in isn't a change: a version, or a parameter, that the saved recipe doesn't name. */
export function changes(ran: Provenance, saved: Recipe): Difference[] {
  const was = recipeFacets(ran.recipe, (id) => ran.recipe.nodes.find((n) => n.id === id)?.version)
  const now = recipeFacets(saved, (id) => saved.nodes.find((n) => n.id === id)?.version)
  const kept = new Set(saved.nodes.map(({ id }) => id))
  const filled = (key: string) => {
    const x = was.get(key)
    if (x === undefined || now.has(key)) return false
    const [id, part, name] = x.path
    if (id === undefined || !kept.has(id)) return false
    if (part === 'version') return true
    return part === 'parameters' && name !== undefined && !under(now, [id, part, name])
  }
  return differing(was, now, filled)
}
