import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick, shallowRef } from 'vue'
import type { ConnectionState } from '../../api/connection'
import { AWAY_AFTER, useAway } from './away'

/** The wait, in a scope of its own, on a state the test sets. */
function watched(first: ConnectionState) {
  const state = shallowRef(first)
  const scope = effectScope()
  const away = scope.run(() => useAway(() => state.value))!
  return { state, away, scope }
}

describe('the page without a server', () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  it('waits 2 s for the first answer, so that it never flashes as the app opens', async () => {
    const { state, away } = watched('waiting')
    vi.advanceTimersByTime(AWAY_AFTER - 1)
    expect(away.value).toBe(false)
    state.value = 'online'
    await nextTick()
    vi.advanceTimersByTime(AWAY_AFTER)
    expect(away.value).toBe(false)
  })

  it('is shown 2 s after the server is lost, and gone as soon as it answers', async () => {
    const { state, away } = watched('online')
    state.value = 'lost'
    await nextTick()
    vi.advanceTimersByTime(AWAY_AFTER - 1)
    expect(away.value).toBe(false)
    vi.advanceTimersByTime(1)
    expect(away.value).toBe(true)
    state.value = 'online'
    await nextTick()
    expect(away.value).toBe(false)
  })

  it('counts its 2 s from the first silence, Waiting then Lost', async () => {
    const { state, away } = watched('waiting')
    vi.advanceTimersByTime(AWAY_AFTER / 2)
    state.value = 'lost'
    await nextTick()
    vi.advanceTimersByTime(AWAY_AFTER / 2)
    expect(away.value).toBe(true)
  })

  it('is not shown for a short silence, nor for a server of another version', async () => {
    const { state, away } = watched('online')
    state.value = 'lost'
    await nextTick()
    vi.advanceTimersByTime(AWAY_AFTER / 2)
    state.value = 'online'
    await nextTick()
    state.value = 'mismatch'
    await nextTick()
    vi.advanceTimersByTime(AWAY_AFTER * 2)
    expect(away.value).toBe(false)
  })

  it('stops waiting when its scope ends', () => {
    const { away, scope } = watched('waiting')
    scope.stop()
    vi.advanceTimersByTime(AWAY_AFTER)
    expect(away.value).toBe(false)
    expect(vi.getTimerCount()).toBe(0)
  })
})
