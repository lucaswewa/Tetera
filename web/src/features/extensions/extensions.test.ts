// The extensions' model (P4.11b″): what may be asked of each, and the section's rows, by name,
// with what this start did, what the next will, and whether that waits.
import { describe, expect, it } from 'vitest'
import { ARTIFACTS } from '../../../test/extensions'
import {
  ACTIONS,
  changesOf,
  knownKind,
  rowsOf,
  type About,
  type Installed,
  type Planned,
} from './extensions'

const state = (enabled: boolean, remove = false) => ({
  version: '0.2.0',
  sha256: 'ab',
  enabled,
  remove,
})

const one = (
  id: string,
  about: About | null,
  next: Partial<Installed['next']> = {},
): Installed => ({
  id,
  state: state(true),
  about,
  next: { version: '0.2.0', does: 'load', why: null, ...next },
})

describe("an extension's changes", () => {
  it('are its removal undone once asked; else enabled or disabled, and removed', () => {
    expect(changesOf(state(true))).toEqual(['disable', 'remove'])
    expect(changesOf(state(false))).toEqual(['enable', 'remove'])
    expect(changesOf(state(true, true))).toEqual(['keep'])
    expect(changesOf(state(false, true))).toEqual(['keep'])
    // One whose state can't be read may only be removed.
    expect(changesOf(null)).toEqual(['remove'])
    expect(changesOf(undefined)).toEqual(['remove'])
  })

  it('each ask for an action: Keep is enable, which withdraws a removal', () => {
    expect(ACTIONS).toEqual({
      enable: 'enable',
      disable: 'disable',
      remove: 'remove',
      keep: 'enable',
    })
  })
})

describe("the section's rows", () => {
  it('are each extension, by its name, then its id, with what its manifest says it adds', () => {
    const python: About = {
      ...ARTIFACTS,
      name: 'Beta',
      kind: 'python',
      nodes: [],
      workflows: [],
      panels: ['beta.panel'],
      permissions: ['instrument', 'gpu'],
    }
    const rows = rowsOf(
      [
        one('z.beta', python),
        one('0.zed', { ...ARTIFACTS, name: 'Zed' }),
        one('a.artifacts', ARTIFACTS),
        one('b.beta', python),
      ],
      [],
      [],
    )
    expect(rows.map((row) => row.id)).toEqual(['a.artifacts', 'b.beta', 'z.beta', '0.zed'])
    expect(rows[0]).toMatchObject({
      name: 'Artifacts',
      publisher: 'Example',
      license: 'MIT',
      kind: 'rust',
      description: 'Makes the artifacts its parameters say.',
      adds: [
        { kind: 'nodes', names: ['fixture.makes'] },
        { kind: 'workflows', names: ['fixture.keeps'] },
      ],
      changes: ['disable', 'remove'],
    })
    expect(rows[1]!.adds).toEqual([
      { kind: 'panels', names: ['beta.panel'] },
      { kind: 'permissions', names: ['instrument', 'gpu'] },
    ])
  })

  it('name one by its id when its manifest is unknown, or as it was last known', () => {
    const removed = { ...one('a.artifacts', null, { does: 'removed' }), state: state(true, true) }
    let [row] = rowsOf([removed], [], [])
    expect(row).toMatchObject({ name: 'a.artifacts', publisher: undefined, adds: [] })
    ;[row] = rowsOf([removed], [], [], new Map([['a.artifacts', ARTIFACTS]]))
    expect(row).toMatchObject({ name: 'Artifacts', publisher: 'Example', changes: ['keep'] })
    // What its manifest says now is taken over what was known.
    ;[row] = rowsOf(
      [one('a.artifacts', { ...ARTIFACTS, name: 'Now' })],
      [],
      [],
      new Map([['a.artifacts', ARTIFACTS]]),
    )
    expect(row!.name).toBe('Now')
  })

  it('say what this start did, what the next will, and why when either says', () => {
    const plan: Planned[] = [
      { id: 'a', version: '0.1.0', does: 'load', why: null },
      { id: 'b', version: '0.2.0', does: 'failed', why: 'its library is missing' },
      { id: 'c', version: '0.2.0', does: 'disabled', why: '' },
    ]
    const rows = rowsOf(
      [
        one('a', { ...ARTIFACTS, name: 'A' }),
        one('b', { ...ARTIFACTS, name: 'B' }, { does: 'failed', why: 'its library is missing' }),
        one('c', { ...ARTIFACTS, name: 'C' }, { does: 'disabled', why: '' }),
        one('d', { ...ARTIFACTS, name: 'D' }),
      ],
      plan,
      [],
    )
    expect(rows.map((row) => [row.now, row.next])).toEqual([
      [
        { version: '0.1.0', does: 'load', why: undefined },
        { version: '0.2.0', does: 'load', why: undefined },
      ],
      [
        { version: '0.2.0', does: 'failed', why: 'its library is missing' },
        { version: '0.2.0', does: 'failed', why: 'its library is missing' },
      ],
      [
        { version: '0.2.0', does: 'disabled', why: undefined },
        { version: '0.2.0', does: 'disabled', why: undefined },
      ],
      // One installed since this start: none.
      [undefined, { version: '0.2.0', does: 'load', why: undefined }],
    ])
  })

  it('wait for a restart as the server says, by their id', () => {
    const rows = rowsOf(
      [one('a', { ...ARTIFACTS, name: 'A' }), one('b', { ...ARTIFACTS, name: 'B' })],
      [],
      [{ id: 'b', now: null, next: { version: '0.2.0', does: 'load' } }],
    )
    expect(rows.map((row) => row.waits)).toEqual([false, true])
  })
})

it('knows the kinds the section names', () => {
  expect(['rust', 'python', 'wasm', ''].map(knownKind)).toEqual([true, true, false, false])
})
