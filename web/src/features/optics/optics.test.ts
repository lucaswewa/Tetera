// The objective and the light as the panels show them (P4.06c): the catalogue's choices, the
// light's channel, and its intensity in per cent.
import { describe, expect, it } from 'vitest'
import { CATALOGUE, LIGHT } from '../../../test/optics'
import { NONE, channelOf, objectiveChoices, percent } from './optics'

describe("the optics' sums", () => {
  it("give the catalogue's objectives in its order, and none fitted last", () => {
    const choices = objectiveChoices(CATALOGUE)
    expect(choices.map((c) => c.value)).toEqual(['5x', '10x', '20x', '50x', NONE])
    expect(choices[2]?.objective).toBe(CATALOGUE[2])
    expect(choices[4]?.objective).toBeUndefined()
    expect(objectiveChoices([])).toEqual([{ value: NONE, objective: undefined }])
    expect(CATALOGUE.some((o) => o.name === NONE)).toBe(false)
  })

  it('find the transmitted channel, or else the first', () => {
    const other = { name: 'reflected', dimmable: false, colour_temperature_k: null }
    const [transmitted] = LIGHT.channels
    expect(channelOf(LIGHT)).toBe(transmitted)
    expect(channelOf({ ...LIGHT, channels: [other, transmitted!] })).toBe(transmitted)
    expect(channelOf({ ...LIGHT, channels: [other] })).toBe(other)
    expect(channelOf({ ...LIGHT, channels: [] })).toBeUndefined()
  })

  it('give an intensity as a per cent, to a tenth', () => {
    expect([0, 0.25, 0.3333, 0.12345, 1].map(percent)).toEqual([0, 25, 33.3, 12.3, 100])
  })
})
