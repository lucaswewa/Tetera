// Autofocus's settings as the panel has them (P4.07b′), kept while the app is open, as a tab is
// taken down as it is left. The server's defaults at first; it keeps none.
import { defineStore } from 'pinia'
import { reactive } from 'vue'
import type { Autofocus } from './curve'

/** The measures of sharpness, the server's default first. */
export const MEASURES: readonly Autofocus['measure'][] = [
  'normalised_variance',
  'tenengrad',
  'brenner',
  'laplacian_variance',
]

/** How far either side of where it starts the search may reach, depths of field. */
export const REACH = { min: 1, max: 100 } as const

export const useFocusSettings = defineStore('autofocus', () =>
  reactive({ measure: MEASURES[0]!, range: 8 }),
)
