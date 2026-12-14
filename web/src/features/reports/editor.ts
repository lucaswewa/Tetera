// The template open in the page (P4.10d‴), kept as it is left, as the recipes' editor is (P4.09a′):
// its name in the library, none for one begun from nothing, and its history, whose `now` is the
// template. It is read from the server, and then only changed by the template's pure edits; one
// opened while another is read wins. It is saved under its name, or another, and deleted; what was
// last saved, or opened, is kept, so the page knows when there are changes to lose, and the
// browser asks before a reload or a close loses them.
import { defineStore } from 'pinia'
import { computed, onScopeDispose, ref, shallowRef } from 'vue'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { begun, did, redone, undone, type History } from '../../ui/history'
import { BLANK, named, type Template } from './template'

export const useTemplateEditor = defineStore('template-editor', () => {
  const api = useApi()
  /** The open template's name in the library; undefined for one begun from nothing. */
  const name = ref<string>()
  const history = shallowRef<History<Template>>()
  /** The name being read, while it is. */
  const reading = ref<string>()
  /** Why the template being opened couldn't be read, if it couldn't. */
  const unread = ref<string>()
  /** The template as it was last saved, or opened, or begun. */
  const saved = shallowRef<Template>()
  /** The name it was saved from, while its address is still that name's. */
  const moved = ref<{ from: string | undefined }>()
  const saving = ref(false)
  let asked = 0

  const unsaved = computed(() => history.value !== undefined && history.value.now !== saved.value)
  const unloading = (event: BeforeUnloadEvent) => void (unsaved.value && event.preventDefault())
  window.addEventListener('beforeunload', unloading)
  onScopeDispose(() => window.removeEventListener('beforeunload', unloading))

  /** Opens `named` from the library, unless it is open already. */
  async function open(called: string): Promise<void> {
    if (history.value !== undefined && name.value === called) return
    const mine = ++asked
    reading.value = called
    unread.value = undefined
    try {
      const template = await act(api, '/reports/get_template', { name: called })
      if (mine !== asked) return
      name.value = called
      history.value = begun(template)
      saved.value = template
    } catch (e) {
      if (mine === asked) unread.value = e instanceof Error ? e.message : String(e)
    } finally {
      if (mine === asked) reading.value = undefined
    }
  }

  /** Begins a template from nothing. */
  function begin(): void {
    asked++
    reading.value = undefined
    unread.value = undefined
    name.value = undefined
    history.value = begun(BLANK)
    saved.value = BLANK
  }

  /** The open template saved under its name, or, as `as`, under another, which it then has. */
  async function save(as?: string): Promise<void> {
    if (history.value === undefined || saving.value) return
    const template = as === undefined ? history.value.now : named(history.value.now, as)
    saving.value = true
    try {
      await act(api, '/reports/save_template', { template })
    } finally {
      saving.value = false
    }
    if (as !== undefined) history.value = did(history.value, () => template)
    if (template.name !== name.value) moved.value = { from: name.value }
    name.value = template.name
    saved.value = template
  }

  /** The open template, one of the user's, deleted, and closed. */
  async function remove(): Promise<void> {
    if (name.value === undefined || saving.value) return
    saving.value = true
    try {
      await act(api, '/reports/delete_template', { name: name.value })
    } finally {
      saving.value = false
    }
    // A template still being read opens nothing now, as one begun.
    asked++
    reading.value = undefined
    unread.value = undefined
    name.value = undefined
    history.value = undefined
    saved.value = undefined
  }

  /** `change` done to the open template, if one is open. */
  function edit(change: (template: Template) => Template): void {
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
    template: computed(() => history.value?.now),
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
