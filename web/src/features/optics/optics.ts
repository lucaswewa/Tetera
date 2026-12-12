// The objective and the light as the panels show them (P4.06c): the catalogue's choices, with
// *None fitted*; the light's channel, and its intensity in per cent. Pure, so they are tested
// without a page.
import type { components } from '../../api/schema'

/** An objective in the catalogue. */
export type Objective = components['schemas']['objective_catalogue_value'][number]
/** What the light can do. */
export type LightCapabilities = components['schemas']['illumination_capabilities_value']
/** A channel of the light. */
export type Channel = LightCapabilities['channels'][number]
/** How the light is set. */
export type LightState = NonNullable<components['schemas']['illumination_state_value']>

/** The chooser's value for none fitted: not a name, as a catalogue's names are words. */
export const NONE = '∅'

/** The catalogue's objectives as choices, in its order, and none fitted last. */
export function objectiveChoices(
  catalogue: readonly Objective[],
): { value: string; objective: Objective | undefined }[] {
  return [
    ...catalogue.map((objective) => ({ value: objective.name, objective })),
    { value: NONE, objective: undefined },
  ]
}

/** The channel the illumination Thing sets: `transmitted`, or else the light's first. */
export function channelOf(capabilities: LightCapabilities): Channel | undefined {
  return capabilities.channels.find((c) => c.name === 'transmitted') ?? capabilities.channels[0]
}

/** An intensity, 0 to 1, as a per cent to a tenth. */
export const percent = (intensity: number) => Math.round(intensity * 1000) / 10
