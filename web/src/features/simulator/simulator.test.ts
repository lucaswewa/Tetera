// The simulator's model (P4.11b′): what `load` and `load_target` are sent, the levels with words,
// and what the status says of a part.
import { describe, expect, it } from 'vitest'
import { FAULTS, known, loadInput, PARTS, TARGETS, targetInput, told } from './simulator'

describe('the simulator', () => {
  it('lists its targets, its faults and the parts of the status they show in, in order', () => {
    expect(TARGETS).toEqual(['micrometer', 'colour_chart', 'checkerboard'])
    expect(FAULTS).toEqual(['stage_stall', 'stage_alarm', 'stage_limit', 'camera_stall'])
    expect(PARTS).toEqual(['stage', 'camera'])
  })

  it('loads a sample by its three parts, over the whole slide, on its own surface', () => {
    const asked = { seed: 3, thickness: 3.5, folds: true, extra: 1 }
    expect(loadInput(asked)).toEqual({ seed: 3, thickness: 3.5, folds: true, pieces: [] })
  })

  it('puts a target at a place, or under the objective without both of x and y', () => {
    expect(targetInput('micrometer', 100, -250)).toEqual({ kind: 'micrometer', x: 100, y: -250 })
    expect(targetInput('colour_chart', 0, 0)).toEqual({ kind: 'colour_chart', x: 0, y: 0 })
    expect(targetInput('colour_chart', Number.NaN, Number.NaN)).toEqual({ kind: 'colour_chart' })
    expect(targetInput('micrometer', 100, Number.NaN)).toEqual({ kind: 'micrometer' })
    expect(targetInput('micrometer', Number.NaN, 100)).toEqual({ kind: 'micrometer' })
  })

  it('has words for the levels the server says', () => {
    expect(['ok', 'degraded', 'fault'].every(known)).toBe(true)
    expect(known('unknown')).toBe(false)
    expect(known('')).toBe(false)
  })

  it('reads what the status says of a part: its level, and its reasons that are words', () => {
    const status = {
      level: 'fault',
      subsystems: [
        { name: 'camera', level: 'ok', reasons: ['not streaming'] },
        { name: 'stage', level: 'fault', reasons: ['in alarm', 3, 'home it'] },
      ],
    }
    expect(told(status, 'stage')).toEqual({ level: 'fault', reasons: ['in alarm', 'home it'] })
    expect(told(status, 'camera')).toEqual({ level: 'ok', reasons: ['not streaming'] })
  })

  it('reads nothing of a part the status doesn’t say, or says without a level', () => {
    expect(told(undefined, 'stage')).toBeUndefined()
    expect(told(null, 'stage')).toBeUndefined()
    expect(told({ level: 'ok' }, 'stage')).toBeUndefined()
    expect(told({ subsystems: 'none' }, 'stage')).toBeUndefined()
    expect(
      told({ subsystems: [{ name: 'gpu', level: 'ok', reasons: [] }] }, 'stage'),
    ).toBeUndefined()
    expect(told({ subsystems: [{ name: 'stage', reasons: ['idle'] }] }, 'stage')).toBeUndefined()
    expect(told({ subsystems: [{ name: 'stage', level: 'ok' }] }, 'stage')).toEqual({
      level: 'ok',
      reasons: [],
    })
  })
})
