import { describe, expect, it } from 'vitest'
import { LOOKS, readStatus, said, type Status } from './levels'

const status = (level: Status['level'], ...subsystems: Status['subsystems']): Status => ({
  level,
  subsystems,
  at: '2026-12-11T09:05:07Z',
})

describe("the instrument's levels", () => {
  it('reads a status as the server says it, and nothing of another shape', () => {
    const said = {
      level: 'fault',
      subsystems: [
        { name: 'stage', level: 'fault', reasons: ['in alarm: home it to clear it'] },
        { name: 'camera', level: 'ok', reasons: [] },
      ],
      at: '2026-12-11T09:05:07Z',
    }
    expect(readStatus(said)).toEqual(said)
    for (const wrong of [
      undefined,
      [],
      { ...said, level: 'bad' },
      { ...said, at: 7 },
      { ...said, subsystems: {} },
      { ...said, subsystems: [{ name: 'stage', level: 'ok' }] },
      { ...said, subsystems: [{ name: 'stage', level: 'unknown', reasons: [] }] },
      { ...said, subsystems: [{ name: 'stage', level: 'ok', reasons: [3] }] },
      { ...said, subsystems: [{ level: 'ok', reasons: [] }] },
    ]) {
      expect(readStatus(wrong)).toBeUndefined()
    }
  })

  it('gives each level its own icon, Unknown too', () => {
    const icons = Object.values(LOOKS).map((look) => look.icon)
    expect(new Set(icons).size).toBe(4)
  })

  it('says nothing for the first level known, nor for the same again', () => {
    expect(said(undefined, status('fault'))).toBeUndefined()
    expect(said('degraded', status('degraded'))).toBeUndefined()
  })

  it('says Fault as a failure, Degraded as a warning, and OK again as a success', () => {
    const stage = { name: 'stage', level: 'fault' as const, reasons: ['in alarm', 'homed: no'] }
    const wsl = { name: 'wsl', level: 'degraded' as const, reasons: ['the clock drifted'] }
    const disks = { name: 'disks', level: 'degraded' as const, reasons: ['9 GB free'] }
    expect(said('ok', status('fault', stage, wsl))).toEqual({
      level: 'failure',
      key: 'fault',
      why: 'stage: in alarm, homed: no',
    })
    expect(said('fault', status('degraded', wsl, disks))).toEqual({
      level: 'warning',
      key: 'degraded',
      why: 'wsl: the clock drifted; disks: 9 GB free',
    })
    expect(said('degraded', status('ok'))).toEqual({ level: 'success', key: 'ok', why: '' })
  })
})
