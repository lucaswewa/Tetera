// Whether the page without a server is shown (P4.04a): once the connection has been Waiting or
// Lost for `AWAY_AFTER`, so that it doesn't flash as the app opens, nor at a short silence; and
// gone as soon as the server answers. OScope's W2.2 waited the same.
import { onScopeDispose, readonly, ref, watch, type Ref } from 'vue'
import type { ConnectionState } from '../../api/connection'

/** How long the server may be away before the page says so, ms. */
export const AWAY_AFTER = 2_000

/** Whether the server has been away for `AWAY_AFTER`, in the scope it is called in. */
export function useAway(state: () => ConnectionState): Readonly<Ref<boolean>> {
  const away = ref(false)
  let timer: ReturnType<typeof setTimeout> | undefined
  watch(
    () => state() === 'waiting' || state() === 'lost',
    (gone) => {
      clearTimeout(timer)
      timer = undefined
      // Told only as it changes: when the server goes, the page isn't shown yet.
      if (!gone) away.value = false
      else timer = setTimeout(() => (away.value = true), AWAY_AFTER)
    },
    { immediate: true },
  )
  onScopeDispose(() => clearTimeout(timer))
  return readonly(away)
}
