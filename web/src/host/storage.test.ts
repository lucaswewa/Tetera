import { afterEach, describe, expect, it, vi } from 'vitest'
import { browserStorage } from './storage'

describe("the browser's storage", () => {
  afterEach(() => localStorage.clear())

  it('keeps a value between reads, and has none for a key never kept', () => {
    expect(browserStorage.read('tetera.test')).toBeUndefined()
    browserStorage.keep('tetera.test', 'kept')
    expect(browserStorage.read('tetera.test')).toBe('kept')
    expect(localStorage.getItem('tetera.test')).toBe('kept')
  })

  it("takes a browser that won't keep as no error", () => {
    vi.stubGlobal('localStorage', {
      getItem() {
        throw new DOMException('refused', 'SecurityError')
      },
      setItem() {
        throw new DOMException('full', 'QuotaExceededError')
      },
    })
    try {
      expect(() => browserStorage.keep('tetera.test', 'x')).not.toThrow()
      expect(browserStorage.read('tetera.test')).toBeUndefined()
    } finally {
      vi.unstubAllGlobals()
    }
  })
})
