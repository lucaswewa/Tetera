import { describe, expect, it } from 'vitest'
import { formatNumber, readNumber, stepNumber } from './number'

describe('a typed number', () => {
  it('is read with a point, a sign, an exponent, and space around it', () => {
    const read: [string, number][] = [
      ['2.5', 2.5],
      [' 2.5 ', 2.5],
      ['-3', -3],
      ['+4', 4],
      ['.5', 0.5],
      ['5.', 5],
      ['1e3', 1000],
      ['2.5E-3', 0.0025],
    ]
    for (const [text, value] of read) expect(readNumber(text), text).toEqual({ ok: true, value })
    expect(Object.is((readNumber('-0') as { value: number }).value, 0)).toBe(true)
  })

  it('is refused when it is not a number, and told to use a point where a comma would do', () => {
    for (const text of [
      '',
      ' ',
      'abc',
      '1.2.3',
      '1 000',
      '--1',
      'Infinity',
      'NaN',
      '0x10',
      '1e999',
      '1,000.5',
    ]) {
      expect(readNumber(text), text).toEqual({ ok: false, refusal: { reason: 'not-a-number' } })
    }
    for (const text of ['1,5', ',5', '-2,25', '1,000']) {
      expect(readNumber(text), text).toEqual({ ok: false, refusal: { reason: 'comma' } })
    }
  })

  it('is refused out of its range, and never moved into it; the ends are in it', () => {
    const range = { min: 0, max: 100 }
    expect(readNumber('-0.5', range)).toEqual({ ok: false, refusal: { reason: 'below', min: 0 } })
    expect(readNumber('100.5', range)).toEqual({
      ok: false,
      refusal: { reason: 'above', max: 100 },
    })
    expect(readNumber('0', range)).toEqual({ ok: true, value: 0 })
    expect(readNumber('100', range)).toEqual({ ok: true, value: 100 })
    expect(readNumber('-5', { max: 1 })).toEqual({ ok: true, value: -5 })
    expect(readNumber('1e6', { min: 1 })).toEqual({ ok: true, value: 1e6 })
  })

  it('is refused when it is a fraction of a count, however it is written', () => {
    const count = { min: 1, whole: true }
    for (const text of ['2.5', '0.5', '1e-1'])
      expect(readNumber(text, count), text).toEqual({ ok: false, refusal: { reason: 'not-whole' } })
    for (const text of ['3', '3.0', '3e0'])
      expect(readNumber(text, count), text).toEqual({ ok: true, value: 3 })
    expect(readNumber('0', count)).toEqual({ ok: false, refusal: { reason: 'below', min: 1 } })
    expect(readNumber('2.5', { whole: false })).toEqual({ ok: true, value: 2.5 })
  })

  it('steps as written, and stops at the ends', () => {
    expect(stepNumber(0.2, 1, 0.1)).toBe(0.3)
    expect(stepNumber(0.3, -1, 0.1)).toBe(0.2)
    expect(stepNumber(10, 1, 0.5)).toBe(10.5)
    expect(stepNumber(10, -3, 0.5)).toBe(8.5)
    expect(stepNumber(99.8, 1, 0.5, { max: 100 })).toBe(100)
    expect(stepNumber(0.2, -1, 0.5, { min: 0 })).toBe(0)
    expect(stepNumber(123456789012, 1, 1)).toBe(123456789013)
  })

  it('is shown with a point, whatever the locale', () => {
    expect(formatNumber(2.5)).toBe('2.5')
    expect(formatNumber(-0.25)).toBe('-0.25')
    expect(formatNumber(1e-7)).toBe('1e-7')
  })
})
