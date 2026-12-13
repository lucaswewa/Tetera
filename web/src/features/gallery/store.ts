// What the Gallery is at, kept as its tab is left (P4.08a′): the project, by its id, as its name
// may change; what is searched for, and the sort; and the card last in the focus.
import { defineStore } from 'pinia'
import { ref } from 'vue'
import type { Sort } from './datasets'

export const useGallery = defineStore('gallery', () => {
  /** The project chosen; none until one is, and the first is shown. */
  const project = ref<string>()
  const search = ref('')
  const sort = ref<Sort>('newest')
  /** The card the keyboard is at. */
  const at = ref<string>()
  return { project, search, sort, at }
})
