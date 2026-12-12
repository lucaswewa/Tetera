// What the extensions offer the Scan tab, as the server has it now, and which is chosen (P4.07c′).
// The extensions are loaded as the server starts, so it is read again only now and then, and as the
// server is back.
import { computed } from 'vue'
import { useProperty } from '../../api/live'
import { offersOf, type Panel, type Workflow } from './offers'
import { useWorkflows } from './store'

/** How often it is read again, ms. */
const EVERY = 600_000

export function useOffers() {
  const workflows = useWorkflows()
  const catalogue = useProperty('workflows', 'catalogue', EVERY)
  const panels = useProperty('extensions', 'panels', EVERY)
  const offers = computed(() =>
    offersOf(
      (catalogue.state.value?.value as Workflow[] | undefined) ?? [],
      (panels.state.value?.value as Panel[] | undefined) ?? [],
    ),
  )
  /** The one chosen; none is the scan, as for one whose extension is gone. */
  const offer = computed(() => offers.value.find((one) => one.key === workflows.chosen))
  return { offers, offer }
}
