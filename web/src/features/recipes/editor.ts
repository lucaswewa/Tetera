// The recipe open in the editor (P4.09a′), kept as the Workspace is left: its name in the library,
// none for one begun from nothing, and its history, whose `now` is the recipe. It is read from the
// server, put in running order, and then only changed by P4.09a's pure edits; one opened while
// another is read wins.
import { defineStore } from 'pinia'
import { computed, ref, shallowRef } from 'vue'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { begun, did, redone, undone, type History } from './history'
import { ordered, type Recipe } from './recipe'

/** A recipe begun from nothing. */
export const BLANK: Recipe = { name: '', summary: '', inputs: {}, nodes: [], outputs: {} }

export const useEditor = defineStore('recipe-editor', () => {
  const api = useApi()
  /** The open recipe's name in the library; undefined for one begun from nothing. */
  const name = ref<string>()
  const history = shallowRef<History>()
  /** The name being read, while it is. */
  const reading = ref<string>()
  /** Why the recipe being opened couldn't be read, if it couldn't. */
  const unread = ref<string>()
  let asked = 0

  /** Opens `named` from the library, unless it is open already. */
  async function open(named: string): Promise<void> {
    if (history.value !== undefined && name.value === named) return
    const mine = ++asked
    reading.value = named
    unread.value = undefined
    try {
      const recipe = await act(api, '/pipeline/get_recipe', { name: named })
      if (mine !== asked) return
      name.value = named
      history.value = begun(ordered(recipe))
    } catch (e) {
      if (mine === asked) unread.value = e instanceof Error ? e.message : String(e)
    } finally {
      if (mine === asked) reading.value = undefined
    }
  }

  /** Begins a recipe from nothing. */
  function begin(): void {
    asked++
    reading.value = undefined
    unread.value = undefined
    name.value = undefined
    history.value = begun(BLANK)
  }

  /** `change` done to the open recipe, if one is open. */
  function edit(change: (recipe: Recipe) => Recipe): void {
    if (history.value !== undefined) history.value = did(history.value, change)
  }

  const undo = () => void (history.value && (history.value = undone(history.value)))
  const redo = () => void (history.value && (history.value = redone(history.value)))

  return {
    name,
    history,
    reading,
    unread,
    recipe: computed(() => history.value?.now),
    canUndo: computed(() => (history.value?.past.length ?? 0) > 0),
    canRedo: computed(() => (history.value?.future.length ?? 0) > 0),
    open,
    begin,
    edit,
    undo,
    redo,
  }
})
