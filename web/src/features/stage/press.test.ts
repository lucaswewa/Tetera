// A press and a hold told apart (P4.06b′), on a clock by hand: let go soon, a step; held past
// `HOLD_MS`, a jog, asked for again every `RENEW_MS`, and stopped on release; lost, the jog's stop
// and no step; each end once only. Then the same over presses of lengths drawn from a seeded
// generator, each counted as it must be.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { HOLD_MS, JOG_HOLD_MS, Press, RENEW_MS } from './press'

beforeEach(() => {
  vi.useFakeTimers()
})
afterEach(() => {
  vi.useRealTimers()
})

/** A press, what it did kept in order. */
function pressed() {
  const did: string[] = []
  const press = new Press({
    step: () => did.push('step'),
    jog: () => did.push('jog'),
    stop: () => did.push('stop'),
  })
  return { did, press }
}

/** Numbers from 0 to 1, the same each run: mulberry32, from `seed`. */
function numbers(seed: number): () => number {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4_294_967_296
  }
}

describe('a press', () => {
  it('renews a jog well within the server holds it', () => {
    expect(RENEW_MS * 2).toBeLessThan(JOG_HOLD_MS)
    expect(HOLD_MS).toBe(300)
  })

  it('let go before it is held, steps, and does nothing else', () => {
    const { did, press } = pressed()
    vi.advanceTimersByTime(HOLD_MS - 1)
    press.release()
    vi.advanceTimersByTime(HOLD_MS * 10)
    expect(did).toEqual(['step'])
    expect(press.held).toBe(false)
  })

  it('held, jogs at once, and again each renewal, until let go; then stops, and never steps', () => {
    const { did, press } = pressed()
    vi.advanceTimersByTime(HOLD_MS)
    expect(did).toEqual(['jog'])
    expect(press.held).toBe(true)
    vi.advanceTimersByTime(RENEW_MS - 1)
    expect(did).toEqual(['jog'])
    vi.advanceTimersByTime(1)
    expect(did).toEqual(['jog', 'jog'])
    vi.advanceTimersByTime(RENEW_MS * 3)
    expect(did).toEqual(['jog', 'jog', 'jog', 'jog', 'jog'])
    press.release()
    vi.advanceTimersByTime(RENEW_MS * 10)
    expect(did).toEqual(['jog', 'jog', 'jog', 'jog', 'jog', 'stop'])
  })

  it('lost before it is held, does nothing; lost while held, stops', () => {
    const soon = pressed()
    soon.press.cancel()
    vi.advanceTimersByTime(HOLD_MS * 10)
    expect(soon.did).toEqual([])

    const held = pressed()
    vi.advanceTimersByTime(HOLD_MS)
    held.press.cancel()
    vi.advanceTimersByTime(RENEW_MS * 10)
    expect(held.did).toEqual(['jog', 'stop'])
  })

  it('ends once, however often it is let go or lost', () => {
    const stepped = pressed()
    stepped.press.release()
    stepped.press.release()
    stepped.press.cancel()
    expect(stepped.did).toEqual(['step'])

    const held = pressed()
    vi.advanceTimersByTime(HOLD_MS)
    held.press.cancel()
    held.press.release()
    held.press.cancel()
    expect(held.did).toEqual(['jog', 'stop'])
  })

  it('over presses of many lengths, steps or jogs as long as it is held, and stops once', () => {
    const next = numbers(0x51a6e)
    for (let n = 0; n < 200; n++) {
      const { did, press } = pressed()
      const lasting = Math.floor(next() * 2_000)
      const lost = next() < 0.3
      vi.advanceTimersByTime(lasting)
      if (lost) press.cancel()
      else press.release()
      vi.advanceTimersByTime(2_000)
      const held = lasting >= HOLD_MS
      const jogs = held ? 1 + Math.floor((lasting - HOLD_MS) / RENEW_MS) : 0
      const expected = [
        ...Array<string>(jogs).fill('jog'),
        ...(held ? ['stop'] : lost ? [] : ['step']),
      ]
      expect(did, `held ${lasting} ms, ${lost ? 'lost' : 'let go'}`).toEqual(expected)
    }
  })
})
