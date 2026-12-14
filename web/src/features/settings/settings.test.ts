// The settings as the tab shows them (P4.11a): its sections, what a field's text sends, and each
// root kept, in use and waiting.
import { describe, expect, it } from 'vitest'
import { DATA_ROOT, freshView, SCRATCH_ROOT } from '../../../test/settings'
import { given, keptRoot, rootWaits, runningRoot, SECTIONS, sectionOf } from './settings'

describe('the settings, as the tab shows them', () => {
  it('names a section by the address, the first for any other', () => {
    expect(SECTIONS).toEqual(['system'])
    for (const asked of ['system', undefined, '', 'nowhere', ['system']])
      expect(sectionOf(asked), String(asked)).toBe('system')
  })

  it("sends a field's text without its spaces, and none as the configuration's", () => {
    expect(given('  /big/data ')).toBe('/big/data')
    expect(given('info,tetera_api=debug')).toBe('info,tetera_api=debug')
    for (const none of ['', '   ', '\t\n']) expect(given(none)).toBe(null)
  })

  it('reads each root as kept, in use, and whether it waits for the next start', () => {
    const view = freshView()
    view.settings.data.scratch = '/fast'
    view.restart_needed = [{ what: 'scratch_root', why: 'moves' }]
    expect([keptRoot(view, 'data'), keptRoot(view, 'scratch')]).toEqual([null, '/fast'])
    expect([runningRoot(view, 'data'), runningRoot(view, 'scratch')]).toEqual([
      DATA_ROOT,
      SCRATCH_ROOT,
    ])
    expect([rootWaits(view, 'data'), rootWaits(view, 'scratch')]).toEqual([false, true])
    view.restart_needed = [{ what: 'extension', extension: 'ext-hello', why: 'loads' }]
    expect([rootWaits(view, 'data'), rootWaits(view, 'scratch')]).toEqual([false, false])
  })
})
