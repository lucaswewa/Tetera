// The settings as the tab shows them (P4.11a): its sections, what a field's text sends, and each
// root kept, in use and waiting; a gain as shown, and a balance's or the defaults' part changed
// alone (P4.11a′).
import { describe, expect, it } from 'vitest'
import {
  DATA_ROOT,
  freshDefaults,
  freshView,
  SCRATCH_ROOT,
  STARTED_BALANCE,
} from '../../../test/settings'
import {
  given,
  keptRoot,
  rootWaits,
  runningRoot,
  SECTIONS,
  sectionOf,
  shownSections,
  slotted,
  shownGain,
  withGain,
  withPart,
} from './settings'

describe('the settings, as the tab shows them', () => {
  it('names a section by the address, the first for any other', () => {
    expect(SECTIONS).toEqual([
      'system',
      'display',
      'camera',
      'stage',
      'calibration',
      'extensions',
      'simulator',
    ])
    expect(SECTIONS.filter(slotted)).toEqual(['display', 'calibration', 'extensions', 'simulator'])
    for (const section of SECTIONS) expect(sectionOf(section)).toBe(section)
    for (const asked of [undefined, '', 'nowhere', ['camera'], 'Camera'])
      expect(sectionOf(asked), String(asked)).toBe('system')
  })

  it("shows the simulator's section only when the instrument is simulated, or not yet known", () => {
    expect(shownSections(true)).toEqual(SECTIONS)
    expect(shownSections(undefined)).toEqual(SECTIONS)
    expect(shownSections(false)).toEqual([
      'system',
      'display',
      'camera',
      'stage',
      'calibration',
      'extensions',
    ])
    expect(sectionOf('simulator', shownSections(false))).toBe('system')
    expect(sectionOf('stage', shownSections(false))).toBe('stage')
    expect(sectionOf('simulator', shownSections(true))).toBe('simulator')
  })

  it('shows a gain to three places, and changes one part of a balance or the defaults alone', () => {
    expect([1.0361588, 2.2527486, 1, 0.0004].map(shownGain)).toEqual([1.036, 2.253, 1, 0])
    expect(withGain(STARTED_BALANCE, 'blue', 1.5)).toEqual({ ...STARTED_BALANCE, blue: 1.5 })
    expect(withGain(STARTED_BALANCE, 'red', 2)).toEqual({ ...STARTED_BALANCE, red: 2 })
    const defaults = freshDefaults()
    expect(withPart(defaults, 'quality', 55)).toEqual({ ...defaults, quality: 55 })
    expect(withPart(defaults, 'max_rate', 24)).toEqual({ ...defaults, max_rate: 24 })
    expect(defaults).toEqual(freshDefaults())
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
