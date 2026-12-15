// The Power tab's model (P4.11d): the seconds left to confirm, a refusal for a hardware job told
// from another, and the output worth showing.
import { describe, expect, it } from 'vitest'
import { ApiError } from '../../api/errors'
import { refusal, said, secondsLeft } from './power'

describe('the seconds left', () => {
  it('count down in whole seconds from the answer, none once the time is up', () => {
    expect(secondsLeft(1_000, 30, 1_000)).toBe(30)
    expect(secondsLeft(1_000, 30, 1_999)).toBe(30)
    expect(secondsLeft(1_000, 30, 2_000)).toBe(29)
    expect(secondsLeft(1_000, 30, 30_001)).toBe(1)
    expect(secondsLeft(1_000, 30, 31_000)).toBe(0)
    expect(secondsLeft(1_000, 30, 99_000)).toBe(0)
    expect(secondsLeft(0, 2.5, 0)).toBe(3)
  })
})

describe('a refusal', () => {
  it('for a hardware job is told by its kind, busy, and said in the server’s words', () => {
    const busy = new ApiError('failed', 'busy: reboot is refused', { reason: 'busy' })
    expect(refusal(busy)).toEqual({ refused: 'busy: reboot is refused', forJob: true })
    const other = new ApiError('failed', 'not_found: no request', { reason: 'not_found' })
    expect(refusal(other)).toEqual({ refused: 'not_found: no request', forJob: false })
    expect(refusal(new Error('busy: like one'))).toEqual({
      refused: 'busy: like one',
      forJob: false,
    })
    expect(refusal('gone')).toEqual({ refused: 'gone', forJob: false })
  })
})

it("shows the commands' output that says something, trimmed", () => {
  const outcome = {
    action: 'reboot' as const,
    dry_run: false,
    commands: [],
    output: [' a \n', '', '  ', 'b'],
  }
  expect(said(outcome)).toEqual(['a', 'b'])
})
