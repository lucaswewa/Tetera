// The recipe open in the editor (P4.09a′), kept as the Workspace is left: its name in the library,
// none for one begun from nothing, and its history, whose `now` is the recipe. It is read from the
// server, put in running order, and then only changed by P4.09a's pure edits; one opened while
// another is read wins. It is saved under its name, or another, and deleted (P4.09a‴); what was
// last saved, or opened, is kept, so the page knows when there are changes to lose, and the
// browser asks before a reload or a close loses them.
import { defineStore } from 'pinia'
import { computed, onScopeDispose, ref, shallowRef } from 'vue'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { begun, did, redone, undone, type History } from '../../ui/history'
import { named, ordered, type Recipe } from './recipe'

/** A recipe begun from nothing. */
export const BLANK: Recipe = { name: '', summary: '', inputs: {}, nodes: [], outputs: {} }

export const useEditor = defineStore('recipe-editor', () => {
  const api = useApi()
  /** The open recipe's name in the library; undefined for one begun from nothing. */
  const name = ref<string>()
  const history = shallowRef<History<Recipe>>()
  /** The name being read, while it is. */
  const reading = ref<string>()
  /** Why the recipe being opened couldn't be read, if it couldn't. */
  const unread = ref<string>()
  /** The recipe as it was last saved, or opened, or begun. */
  const saved = shallowRef<Recipe>()
  /** The name it was saved from, while its address is still that name's. */
  const moved = ref<{ from: string | undefined }>()
  const saving = ref(false)
  let asked = 0

  const unsaved = computed(() => history.value !== undefined && history.value.now !== saved.value)
  const unloading = (event: BeforeUnloadEvent) => void (unsaved.value && event.preventDefault())
  window.addEventListener('beforeunload', unloading)
  onScopeDispose(() => window.removeEventListener('beforeunload', unloading))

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
      saved.value = history.value.now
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
    saved.value = BLANK
  }

  /** The open recipe saved under its name, or, as `as`, under another, which it then has. */
  async function save(as?: string): Promise<void> {
    if (history.value === undefined || saving.value) return
    const recipe = as === undefined ? history.value.now : named(history.value.now, as)
    saving.value = true
    try {
      await act(api, '/pipeline/save_recipe', { recipe })
    } finally {
      saving.value = false
    }
    if (as !== undefined) history.value = did(history.value, () => recipe)
    if (recipe.name !== name.value) moved.value = { from: name.value }
    name.value = recipe.name
    saved.value = recipe
  }

  /** The open recipe, one of the user's, deleted, and closed. */
  async function remove(): Promise<void> {
    if (name.value === undefined || saving.value) return
    saving.value = true
    try {
      await act(api, '/pipeline/delete_recipe', { name: name.value })
    } finally {
      saving.value = false
    }
    asked++
    name.value = undefined
    history.value = undefined
    saved.value = undefined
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
    saved,
    moved,
    saving,
    unsaved,
    recipe: computed(() => history.value?.now),
    canUndo: computed(() => (history.value?.past.length ?? 0) > 0),
    canRedo: computed(() => (history.value?.future.length ?? 0) > 0),
    open,
    begin,
    save,
    remove,
    edit,
    undo,
    redo,
  }
})
