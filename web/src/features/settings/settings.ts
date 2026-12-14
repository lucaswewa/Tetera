// The settings as the tab shows them (P4.11a): the server's view of them, its sections, and what
// a field's text sends. Pure, so they are tested without a page.
import type { components } from '../../api/schema'

/** The settings, and what they make of the server. */
export type SettingsView = components['schemas']['settings_settings_value']

/** A change that waits for the next start, and why. */
export type RestartReason = SettingsView['restart_needed'][number]

/** A root the settings keep. */
export type Root = 'data' | 'scratch'

/** The tab's sections, in its order: the System's now; the display's, the camera's and the
 * stage's next (P4.11a′); calibration's, the simulator's and the extensions' after (P4.11b). */
export const SECTIONS = ['system'] as const

/** A section of the tab. */
export type Section = (typeof SECTIONS)[number]

/** The section `asked` names, as the address gives it: the first if it names none. */
export function sectionOf(asked: unknown): Section {
  return SECTIONS.find((section) => section === asked) ?? SECTIONS[0]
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
