// The recipes and the nodes as the server has them (P4.09a′). The list isn't told as it changes,
// so it is read every few seconds while the library is shown, and a recipe saved elsewhere, or
// after the tab opened, comes into it (OScope's lesson: its Workspace's lists missed a project
// made after the tab opened). The catalogue changes only as extensions come and go.
import { computed } from 'vue'
import { useProperty } from '../../api/live'
import type { components } from '../../api/schema'
import type { Catalogue } from './ports'

/** A recipe as the library lists it. */
export type Listed = components['schemas']['pipeline_recipes_value'][number]

/** How often the recipes are read, ms. */
export const EVERY = 5_000

/** How often the catalogue is read, ms. */
export const CATALOGUE_EVERY = 60_000

/** The server's recipes, Tetera's own first; undefined until read. */
export function useLibrary() {
  const { state } = useProperty('pipeline', 'recipes', EVERY)
  return computed(() => state.value?.value as Listed[] | undefined)
}

/** The nodes a step may be; undefined until read. */
export function useCatalogue() {
  const { state } = useProperty('pipeline', 'catalogue', CATALOGUE_EVERY)
  return computed(() => state.value?.value as Catalogue | undefined)
}
