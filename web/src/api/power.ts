/**
 * Power's two steps (P4.11a, ADR-0024): an action asked for, then confirmed with the request's
 * token, once, within 30 s. The request says what would run, and whether it is a dry run, for a
 * person to read before confirming; nothing runs until they do. The Settings tab's restart asks
 * through them, and the Power tab will (P4.11d), as one feature never imports another.
 */
import { act } from './actions'
import type { Api, Limits } from './client'
import type { components } from './schema'

/** A power action. */
export type PowerAction = components['schemas']['power_request_input']['action']

/** A request, waiting for its confirmation. */
export type PowerRequest = components['schemas']['power_request_output']

/** A confirmed request's end: what it ran, or would have, and each command's output. */
export type PowerOutcome = components['schemas']['power_confirm_output']

/** Asks for `action`: the request to confirm. A server that makes every request a dry run
 * says so in it. */
export function askPower(api: Api, action: PowerAction, limits?: Limits): Promise<PowerRequest> {
  return act(api, '/power/request', { action, dry_run: false }, limits)
}

/** Confirms `request`, by its token: what it ran, or would have. */
export function confirmPower(
  api: Api,
  request: PowerRequest,
  limits?: Limits,
): Promise<PowerOutcome> {
  return act(api, '/power/confirm', { token: request.token }, limits)
}
