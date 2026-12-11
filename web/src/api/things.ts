/**
 * The Things' descriptions (P4.03a′): the server's document gives them no schema, so they are
 * typed here by hand, after W3C's Thing Description 1.1, as far as the app reads them: each
 * Thing's properties and actions, and the paths their forms give. `e2e/media.spec.ts` holds
 * them to a real server's.
 *
 * A Thing read from its description, not from the generated paths, is reached through these
 * calls, which take its forms' paths as they come.
 */
import { start, type ActionPath, type Invocation } from './actions'
import type { Api, Limits, ReadPath, WritePath } from './client'

/** How an affordance is reached: its path, and what it does there. */
export interface Form {
  href: string
  op: string | string[]
  subprotocol?: string
}

/** What a property and an action share. */
export interface Affordance {
  title?: string
  description?: string
  forms: Form[]
}

/** A property: its value's type, whether it is only read, or only written, and whether its
 * socket tells its changes (P4.03b′). */
export interface PropertyAffordance extends Affordance {
  type?: string
  readOnly?: boolean
  writeOnly?: boolean
  observable?: boolean
}

/** An action: its input's and output's schemas. */
export interface ActionAffordance extends Affordance {
  input?: unknown
  output?: unknown
}

/** A Thing, as its description gives it. */
export interface ThingDescription {
  id?: string
  title: string
  description?: string
  properties?: Record<string, PropertyAffordance>
  actions?: Record<string, ActionAffordance>
  events?: Record<string, Affordance>
}

/** Each Thing's description, by its name. */
export async function descriptions(
  api: Api,
  limits?: Limits,
): Promise<Record<string, ThingDescription>> {
  // The document types each one as an empty object.
  const read = await api.read('/thing_descriptions/', limits)
  return read as unknown as Record<string, ThingDescription>
}

/** The path of `affordance`'s form for `op`: `readproperty`, `writeproperty` or
 * `invokeaction`; none if it has no such form. */
export function formFor(affordance: Affordance, op: string): string | undefined {
  return affordance.forms.find((form) => [form.op].flat().includes(op))?.href
}

/** The value of the property at `path`, as a form gives it. */
export function readAt(api: Api, path: string, limits?: Limits): Promise<unknown> {
  // A description's path is the document's own, untyped here as it came from the server.
  return api.read(path as ReadPath, limits)
}

/** Writes `value` to the property at `path`, as a form gives it. */
export function writeAt(api: Api, path: string, value: unknown, limits?: Limits): Promise<void> {
  return api.write(path as WritePath, value as never, limits)
}

/** Starts the action at `path`, as a form gives it, with `input`: its invocation. */
export function startAt(
  api: Api,
  path: string,
  input: unknown,
  limits?: Limits,
): Promise<Invocation> {
  return start(api, path as ActionPath, input as never, limits)
}
