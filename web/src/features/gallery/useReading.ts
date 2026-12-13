// What the server says of one thing at a time (P4.08a″, from P4.08a′'s list): read as the thing
// changes, after each change the server tells that bears on it, and as the server is back. One
// read of a thing at a time, and one more after it if told meanwhile; a thing left stops its read,
// and an answer that comes late all the same is let go. A read that fails keeps what was read.
import { computed, onScopeDispose, shallowRef, watch, type WatchSource } from 'vue'
import { ApiError } from '../../api/errors'
import { useConnection } from '../../api/connection'
import { useThings } from '../../api/live'
import type { components } from '../../api/schema'

export type Change = components['schemas']['datasets_changed_data']

/** What `ask` answers of the thing `of` names, read again as any of `also` changes, and after
 * each change that `bears` on it. */
export function useReading<T>(
  of: () => string | undefined,
  ask: (signal: AbortSignal) => Promise<T>,
  {
    also = [],
    bears = () => true,
  }: { also?: WatchSource[]; bears?: (change: Change) => boolean } = {},
) {
  const things = useThings()
  const connection = useConnection()
  const held = shallowRef<{ of: string; value: T }>()
  const refused = shallowRef<{ of: string; why: string }>()
  let reading: { of: string; again: boolean; stop: AbortController } | undefined

  async function read(): Promise<void> {
    const now = of()
    if (reading !== undefined && reading.of === now) {
      reading.again = true
      return
    }
    reading?.stop.abort()
    reading = undefined
    if (now === undefined) return
    const mine = { of: now, again: false, stop: new AbortController() }
    reading = mine
    do {
      mine.again = false
      try {
        const value = await ask(mine.stop.signal)
        if (reading !== mine) return
        held.value = { of: now, value }
        refused.value = undefined
      } catch (e) {
        if (reading !== mine) return
        // Gone, it isn't shown as it was.
        if (e instanceof ApiError && e.reason === 'not_found') held.value = undefined
        refused.value = { of: now, why: e instanceof Error ? e.message : String(e) }
      }
    } while (mine.again)
    reading = undefined
  }

  let leave: (() => void) | undefined
  let gone = false
  void things
    .load()
    .then(() => {
      if (gone) return
      leave = things.thing('datasets')?.onEvent('changed', ({ data }) => {
        if (bears(data as Change)) void read()
      })
    })
    .catch(() => undefined)
  onScopeDispose(() => {
    gone = true
    leave?.()
    reading?.stop.abort()
    reading = undefined
  })

  watch([of, ...also], () => void read(), { immediate: true })
  watch(connection.state, (now) => {
    if (now === 'online') void read()
  })

  /** What is kept of the thing now named, and not of the one before it. */
  const ofIt = <K extends { of: string }>(kept: K | undefined) =>
    kept?.of === of() ? kept : undefined
  return {
    value: computed(() => ofIt(held.value)?.value),
    unread: computed(() => ofIt(refused.value)?.why),
    read,
  }
}
