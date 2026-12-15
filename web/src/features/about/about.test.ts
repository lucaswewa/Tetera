// About's model (P4.11c′): the commit as shown, the links to the commit and the user's guide
// from the build's repository, and packages counted by licence and listed in order.
import { describe, expect, it } from 'vitest'
import { REPOSITORY } from '../../../test/about'
import { byLicence, commitLink, guideLink, shortCommit, sorted } from './about'

const build = {
  commit: '0123456789abcdef0123456789abcdef01234567',
  committed: '2026-12-15T09:00:00Z',
  repository: `${REPOSITORY}/`,
}

describe('the build', () => {
  it('is shown by its first seven, and linked to its commit and its guide', () => {
    expect(shortCommit(build.commit)).toBe('0123456')
    expect(commitLink(build)).toBe(`${REPOSITORY}/commit/0123456789abcdef0123456789abcdef01234567`)
    expect(guideLink(build)).toBe(
      `${REPOSITORY}/tree/0123456789abcdef0123456789abcdef01234567/docs/user-guide`,
    )
  })

  it("links the guide on main when the commit isn't known, and nothing without the repository", () => {
    expect(guideLink({ ...build, commit: null })).toBe(`${REPOSITORY}/tree/main/docs/user-guide`)
    expect(guideLink({ ...build, commit: '' })).toBe(`${REPOSITORY}/tree/main/docs/user-guide`)
    expect(commitLink({ ...build, commit: null })).toBeUndefined()
    expect(guideLink({ ...build, repository: null })).toBeUndefined()
    expect(commitLink({ ...build, repository: null })).toBeUndefined()
    expect(guideLink(undefined)).toBeUndefined()
    expect(commitLink(undefined)).toBeUndefined()
  })
})

describe('the packages', () => {
  const one = (name: string, licence: string | null, version = '1.0.0') => ({
    name,
    version,
    licence,
  })

  it('are counted by licence, the most first, then by name, those without one last', () => {
    expect(
      byLicence([
        one('a', 'MIT'),
        one('b', null),
        one('c', 'ISC'),
        one('d', 'MIT'),
        one('e', 'Apache-2.0'),
        one('f', null),
        one('g', 'MIT'),
      ]),
    ).toEqual([
      { licence: 'MIT', count: 3 },
      { licence: 'Apache-2.0', count: 1 },
      { licence: 'ISC', count: 1 },
      { licence: undefined, count: 2 },
    ])
    expect(byLicence([one('a', null)])).toEqual([{ licence: undefined, count: 1 }])
    expect(byLicence([])).toEqual([])
  })

  it('are listed by name, then version, the list given left as it was', () => {
    const given = [one('vue', 'MIT', '3.5.0'), one('pinia', 'MIT'), one('vue', 'MIT', '3.4.0')]
    expect(sorted(given).map((p) => `${p.name}@${p.version}`)).toEqual([
      'pinia@1.0.0',
      'vue@3.4.0',
      'vue@3.5.0',
    ])
    expect(given[0]!.name).toBe('vue')
  })
})
