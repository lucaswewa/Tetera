/**
 * Halting the stage (P4.06b, P4.06b′): by *Halt* and by Escape. The server never refuses it, so
 * a failure, the server not reached, is a notice.
 */
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useNotices } from '../../ui/notices'

/** A halt, for the calling component. */
export function useHalt(): () => Promise<void> {
  const api = useApi()
  const notices = useNotices()
  return async () => {
    try {
      await act(api, '/stage/halt', null)
    } catch (e) {
      notices.refused(e)
    }
  }
}
