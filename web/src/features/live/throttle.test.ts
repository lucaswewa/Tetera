// A throttled call (P4.05b′): the first at once, those soon after it one call once the time is
// up, and none lost or made after it is cancelled.
import { afterEach, expect, it, vi } from 'vitest'
import { throttled } from './throttle'

afterEach(() => {
  vi.useRealTimers()
})

it('runs the first call at once, and those within its time once, when it is up', () => {
  vi.useFakeTimers()
  const run = vi.fn()
  const call = throttled(run, 100)
  call()
  expect(run).toHaveBeenCalledTimes(1)
  call()
  call()
  vi.advanceTimersByTime(99)
  expect(run).toHaveBeenCalledTimes(1)
  vi.advanceTimersByTime(1)
  expect(run).toHaveBeenCalledTimes(2)
  // That one began another time: a call in it waits for its end.
  call()
  vi.advanceTimersByTime(99)
  expect(run).toHaveBeenCalledTimes(2)
  vi.advanceTimersByTime(1)
  expect(run).toHaveBeenCalledTimes(3)
  // Quiet for a time, the next call runs at once.
  vi.advanceTimersByTime(100)
  call()
  expect(run).toHaveBeenCalledTimes(4)
})

it('drops the call waiting once cancelled, and runs the next at once', () => {
  vi.useFakeTimers()
  const run = vi.fn()
  const call = throttled(run, 100)
  call()
  call()
  call.cancel()
  // At once, though its time isn't up: the time went with it, and so did the call waiting.
  call()
  expect(run).toHaveBeenCalledTimes(2)
  vi.advanceTimersByTime(500)
  expect(run).toHaveBeenCalledTimes(2)
})
