// The notices' store, on a hand-turned clock: what shows, what waits, and each one's time.
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { KEPT, LASTS, SHOWN, useNotices } from './notices'

beforeEach(() => {
  vi.useFakeTimers()
  setActivePinia(createPinia())
})
afterEach(() => vi.useRealTimers())

const texts = (list: readonly { text: string }[]) => list.map((notice) => notice.text)

describe('the notices', () => {
  it("raise a refusal as a failure, in the error's own words", () => {
    const notices = useNotices()
    notices.refused(new Error('Z -29 µm is beyond the stage’s travel'))
    notices.refused('no stage')
    expect(notices.history.map((n) => [n.level, n.text])).toEqual([
      ['failure', 'no stage'],
      ['failure', 'Z -29 µm is beyond the stage’s travel'],
    ])
  })

  it('show three at once, oldest first, and the rest wait their turn', () => {
    const notices = useNotices()
    const ids = ['a', 'b', 'c', 'd'].map((text) => notices.raise('failure', text))
    expect(SHOWN).toBe(3)
    expect(texts(notices.shown)).toEqual(['a', 'b', 'c'])
    expect(texts(notices.open)).toEqual(['a', 'b', 'c', 'd'])
    notices.close(ids[1] ?? 0)
    expect(texts(notices.shown)).toEqual(['a', 'c', 'd'])
    notices.close(ids[3] ?? 0)
    notices.close(ids[3] ?? 0)
    expect(texts(notices.open)).toEqual(['a', 'c'])
  })

  it('number each once, and keep each in the history, newest first, the last hundred', () => {
    const notices = useNotices()
    const first = notices.raise('info', 'one')
    notices.close(first)
    const second = notices.raise('success', 'two')
    expect(second).toBeGreaterThan(first)
    expect(notices.history.map((n) => [n.id, n.level, n.text])).toEqual([
      [second, 'success', 'two'],
      [first, 'info', 'one'],
    ])
    expect(notices.history[0]?.at).toBe(Date.now())
    for (let i = 0; i < KEPT + 5; i += 1) notices.raise('info', `${i}`)
    expect(notices.history).toHaveLength(KEPT)
    expect(notices.history[0]?.text).toBe(`${KEPT + 4}`)
  })

  it('send information and success away after their time, and keep a warning and a failure', () => {
    const notices = useNotices()
    expect(LASTS).toEqual({ info: 6000, success: 6000, warning: undefined, failure: undefined })
    notices.raise('info', 'news')
    notices.raise('warning', 'warm')
    notices.raise('success', 'done')
    vi.advanceTimersByTime(5999)
    expect(texts(notices.shown)).toEqual(['news', 'warm', 'done'])
    vi.advanceTimersByTime(1)
    expect(texts(notices.shown)).toEqual(['warm'])
    notices.raise('failure', 'broke')
    vi.advanceTimersByTime(60_000)
    expect(texts(notices.shown)).toEqual(['warm', 'broke'])
  })

  it("run a notice's time only once it shows", () => {
    const notices = useNotices()
    const first = notices.raise('failure', 'a')
    notices.raise('failure', 'b')
    notices.raise('failure', 'c')
    notices.raise('info', 'waits')
    vi.advanceTimersByTime(10_000)
    expect(texts(notices.open)).toContain('waits')
    notices.close(first)
    vi.advanceTimersByTime(5999)
    expect(texts(notices.shown)).toContain('waits')
    vi.advanceTimersByTime(1)
    expect(texts(notices.shown)).not.toContain('waits')
  })

  it('stop their time while looked at, and go on from what was left', () => {
    const notices = useNotices()
    notices.raise('info', 'news')
    vi.advanceTimersByTime(4000)
    notices.pause()
    expect(notices.paused).toBe(true)
    vi.advanceTimersByTime(60_000)
    expect(texts(notices.shown)).toEqual(['news'])
    notices.raise('success', 'later')
    vi.advanceTimersByTime(60_000)
    expect(texts(notices.shown), 'nor does a new one run').toEqual(['news', 'later'])
    notices.resume()
    vi.advanceTimersByTime(1999)
    expect(texts(notices.shown)).toEqual(['news', 'later'])
    vi.advanceTimersByTime(1)
    expect(texts(notices.shown)).toEqual(['later'])
    vi.advanceTimersByTime(4000)
    expect(texts(notices.shown)).toEqual([])
  })

  it('forget the time of one closed before it ran out', () => {
    const notices = useNotices()
    const id = notices.raise('info', 'news')
    notices.close(id)
    expect(vi.getTimerCount()).toBe(0)
    notices.pause()
    notices.resume()
    expect(vi.getTimerCount()).toBe(0)
  })
})
