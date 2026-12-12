import { describe, expect, it } from 'vitest'
import { clockTime, duration, stamp } from './time'

describe('a time of day', () => {
  it('is hours, minutes and seconds on 24 hours, from a number or a text', () => {
    expect(clockTime(new Date(2026, 11, 11, 9, 5, 7).getTime())).toBe('09:05:07')
    expect(clockTime(new Date(2026, 11, 11, 21, 0, 0).toISOString())).toBe('21:00:00')
  })

  it('leaves what it cannot read as it is', () => {
    expect(clockTime('soon')).toBe('soon')
  })
})

describe('a name by the date and time', () => {
  it('is the day and the time of day, each part in its places, so names sort by time', () => {
    expect(stamp(new Date(2026, 0, 2, 3, 4, 5))).toBe('2026-01-02 03:04:05')
    expect(stamp(new Date(2026, 11, 12, 18, 5, 7))).toBe('2026-12-12 18:05:07')
  })
})

describe('how long something takes', () => {
  it('is in seconds under an hour, and in minutes from there, a part of none left out', () => {
    const cases: [number, string][] = [
      [0, '1 s'],
      [0.4, '1 s'],
      [12.4, '12 s'],
      [59.4, '59 s'],
      [59.5, '1 min'],
      [200, '3 min 20 s'],
      [3_599.4, '59 min 59 s'],
      [3_599.5, '1 h'],
      [7_500, '2 h 5 min'],
      [7_529, '2 h 5 min'],
      [7_530, '2 h 6 min'],
      [100_000, '27 h 47 min'],
    ]
    for (const [seconds, said] of cases) expect(duration(seconds), `${seconds}`).toBe(said)
  })
})
