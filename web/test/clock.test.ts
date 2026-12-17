// The tests' clock (R11): stepped back, the wall clock doesn't move it; and it is the tests'
// `Date.now()`.
import { describe, expect, it } from 'vitest'
import { steady } from './clock'

describe('the steady clock', () => {
  it('starts at the wall clock and moves only with the monotonic clock', () => {
    let wall = 1_000_000
    let monotonic = 50.5
    const now = steady(
      () => wall,
      () => monotonic,
    )
    expect(now()).toBe(1_000_000)
    monotonic += 10
    expect(now()).toBe(1_000_010)
    // WSL's step back, while its clock runs fast: the time goes on.
    wall -= 2_500
    monotonic += 1.25
    expect(now()).toBe(1_000_011)
    // A step forward isn't taken either.
    wall += 5_000
    expect(now()).toBe(1_000_011)
  })

  it('is the tests’ Date.now(), on the monotonic clock, from the wall clock', () => {
    const offset = Date.now() - performance.now()
    let spun = 0
    for (let i = 0; i < 200_000; i += 1) spun += i
    expect(spun).toBeGreaterThan(0)
    expect(Math.abs(Date.now() - performance.now() - offset)).toBeLessThan(2)
    expect(Math.abs(Date.now() - new Date().getTime())).toBeLessThan(1_000)
  })
})
