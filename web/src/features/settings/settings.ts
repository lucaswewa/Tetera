// The settings as the tab shows them (P4.11a): the server's view of them, its sections, and what
// a field's text sends. Pure, so they are tested without a page.
import type { components } from '../../api/schema'

/** The settings, and what they make of the server. */
export type SettingsView = components['schemas']['settings_settings_value']

/** A change that waits for the next start, and why. */
export type RestartReason = SettingsView['restart_needed'][number]

/** A root the settings keep. */
export type Root = 'data' | 'scratch'

/** The tab's sections, in its order: the System's (P4.11a); the display's, the camera's and the
 * stage's (P4.11a′); calibration's (P4.11b); the extensions' (P4.11b″); the simulator's
 * (P4.11b′), only when the instrument is simulated. */
export const SECTIONS = [
  'system',
  'display',
  'camera',
  'stage',
  'calibration',
  'extensions',
  'simulator',
] as const

/** A section of the tab. */
export type Section = (typeof SECTIONS)[number]

/** The sections whose body is another feature's, which the app gives in a slot by the section's
 * name (ADR-0035): the tab gives each its heading and its words. */
export const SLOTTED = [
  'display',
  'calibration',
  'extensions',
  'simulator',
] as const satisfies readonly Section[]

/** Whether `section`'s body is the app's to give. */
export const slotted = (section: Section): section is (typeof SLOTTED)[number] =>
  (SLOTTED as readonly Section[]).includes(section)

/** The sections shown: the simulator's only when the instrument is simulated, or while that
 * isn't known yet. */
export const shownSections = (simulated: boolean | undefined): readonly Section[] =>
  SECTIONS.filter((section) => section !== 'simulator' || simulated !== false)

/** The section `asked` names, as the address gives it, of those `shown`: the first if it names
 * none of them. */
export function sectionOf(asked: unknown, shown: readonly Section[] = SECTIONS): Section {
  return shown.find((section) => section === asked) ?? shown[0] ?? SECTIONS[0]
}

/** What a field's `text` sends: the text without the spaces around it, or `null`, the
 * configuration's, for none. */
export function given(text: string): string | null {
  const trimmed = text.trim()
  return trimmed === '' ? null : trimmed
}

/** Root `root` as the settings keep it: a path, or `null` for the configuration's. */
export function keptRoot(view: SettingsView, root: Root): string | null {
  return (root === 'data' ? view.settings.data.root : view.settings.data.scratch) ?? null
}

/** Root `root` as the server runs with it now. */
export function runningRoot(view: SettingsView, root: Root): string {
  return root === 'data' ? view.data_root : view.scratch_root
}

/** Whether root `root` waits for the next start. */
export function rootWaits(view: SettingsView, root: Root): boolean {
  const what = root === 'data' ? 'data_root' : 'scratch_root'
  return view.restart_needed.some((reason) => reason.what === what)
}

/** How often the settings are read, ms, besides after each change they tell of: an extension's
 * change, which they don't tell of, shows within it. */
export const EVERY = 5_000

/** What `error` says: a server's refusal in its words. */
export const said = (error: unknown) => (error instanceof Error ? error.message : String(error))

/** A white balance's gains, as the camera keeps them. */
export interface Balance {
  readonly red: number
  readonly green: number
  readonly blue: number
}

/** The balance's channels, in their order. */
export const CHANNELS = ['red', 'green', 'blue'] as const

/** What a page's live view starts from, as the preview keeps it. */
export type PreviewDefaults = components['schemas']['preview_defaults_value']

/** The defaults' parts the Camera section sets: each page asks for its own size and region. */
export type PreviewPart = 'quality' | 'max_rate'

/** A range a field takes. */
export interface Range {
  readonly min: number
  readonly max?: number
}

/** The least gain: the preview takes gains above zero. */
export const GAINS: Range = { min: 0.01 }
/** The JPEG's quality, as the preview takes it. */
export const QUALITY: Range = { min: 1, max: 100 }
/** The most frames a second: above zero for the preview; the camera's own rate caps it. */
export const RATES: Range = { min: 1, max: 120 }
/** The stage's speed, µm/s, as it takes it. */
export const SPEEDS: Range = { min: 1, max: 100_000 }

/** A gain as shown: to three places, as the server's balance has many more. */
export const shownGain = (gain: number) => Math.round(gain * 1000) / 1000

/** `balance` with `channel`'s gain made `value`. */
export const withGain = (balance: Balance, channel: (typeof CHANNELS)[number], value: number) => ({
  ...balance,
  [channel]: value,
})

/** `defaults` with `part` made `value`, the rest as kept. */
export const withPart = (defaults: PreviewDefaults, part: PreviewPart, value: number) => ({
  ...defaults,
  [part]: value,
})
