// The open recipe checked by the server (P4.09a‴, from OScope's ADR-0052 and ADR-0053): `check`
// asked once the edits pause for `PAUSE`, all its problems at once, each with its place. Only the
// latest asked is kept, and only for the recipe it was asked of: until the next comes, the last
// problems stay, and the recipe is being checked.
import { computed, onScopeDispose, ref, shallowRef, watch, type Ref } from 'vue'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import type { Problem, Recipe, Unfed } from './recipe'

/** How long the edits pause before the recipe is checked, ms. */
export const PAUSE = 300

export function useCheck(recipe: Ref<Recipe>) {
  const api = useApi()
  const problems = shallowRef<readonly Problem[]>([])
  /** The recipe the problems are of. */
  const of = shallowRef<Recipe>()
  /** Why it couldn't be checked, if it couldn't. */
  const failed = ref<string>()
  let timer: ReturnType<typeof setTimeout> | undefined
  let asked = 0

  async function ask(now: Recipe): Promise<void> {
    const mine = ++asked
    try {
      const found = await act(api, '/pipeline/check', { recipe: now })
      if (mine !== asked) return
      problems.value = found
      failed.value = undefined
    } catch (e) {
      if (mine !== asked) return
      failed.value = e instanceof Error ? e.message : String(e)
    }
    of.value = now
  }

  watch(
    recipe,
    (now) => {
      clearTimeout(timer)
      timer = setTimeout(() => void ask(now), PAUSE)
    },
    { immediate: true },
  )
  onScopeDispose(() => clearTimeout(timer))

  return { problems, failed, checked: computed(() => of.value === recipe.value) }
}

/** A step's problems: its own, its inputs' by port, and its parameters' by JSON Pointer. */
export interface StepProblems {
  readonly own: string[]
  readonly ports: Map<string, string[]>
  readonly parameters: { pointer: string; message: string }[]
}

/** `problems` by where the editor shows them: the recipe's, above the steps; an input's, a step's,
 * a port's, a parameter's and an output's, there. A port or an output the editor marks unfed
 * (`marks`) has its mark alone, which says the same, sooner. */
export function placed(
  problems: readonly Problem[],
  marks: {
    readonly ports: ReadonlyMap<string, ReadonlyMap<string, Unfed>>
    readonly outputs: ReadonlyMap<string, Unfed>
  },
) {
  const recipe: string[] = []
  const inputs = new Map<string, string[]>()
  const outputs = new Map<string, string[]>()
  const steps = new Map<string, StepProblems>()
  const add = (to: Map<string, string[]>, key: string, message: string) =>
    to.set(key, [...(to.get(key) ?? []), message])
  const step = (id: string): StepProblems => {
    const found: StepProblems = steps.get(id) ?? { own: [], ports: new Map(), parameters: [] }
    steps.set(id, found)
    return found
  }
  for (const { place, message } of problems) {
    if (place.kind === 'recipe') recipe.push(message)
    else if (place.kind === 'input') add(inputs, place.name, message)
    else if (place.kind === 'output') {
      if (!marks.outputs.has(place.name)) add(outputs, place.name, message)
    } else if (place.kind === 'node') step(place.node).own.push(message)
    else if (place.kind === 'port') {
      if (!marks.ports.get(place.node)?.has(place.port))
        add(step(place.node).ports, place.port, message)
    } else step(place.node).parameters.push({ pointer: place.pointer ?? '', message })
  }
  return { recipe, inputs, outputs, steps }
}
