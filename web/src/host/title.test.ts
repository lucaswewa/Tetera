import { describe, expect, it } from 'vitest'
import { nameWindow } from './title'

describe("the window's title", () => {
  it('is the name given', () => {
    nameWindow('Scan workflow · Tetera')
    expect(document.title).toBe('Scan workflow · Tetera')
  })
})
