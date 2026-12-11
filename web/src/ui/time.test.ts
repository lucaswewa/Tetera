import { describe, expect, it } from 'vitest'
import { clockTime } from './time'

describe('a time of day', () => {
  it('is hours, minutes and seconds on 24 hours, from a number or a text', () => {
    expect(clockTime(new Date(2026, 11, 11, 9, 5, 7).getTime())).toBe('09:05:07')
    expect(clockTime(new Date(2026, 11, 11, 21, 0, 0).toISOString())).toBe('21:00:00')
  })

  it('leaves what it cannot read as it is', () => {
    expect(clockTime('soon')).toBe('soon')
  })
})
