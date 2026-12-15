// Power's two steps (P4.11a): an action asked for, never as a dry run of the page's own making,
// and the request confirmed by its token; each refusal in the server's words.
import { describe, expect, it } from 'vitest'
import { settingsWorld } from '../../test/settings'
import { failure } from '../../test/fetch'
import { askPower, confirmPower } from './power'

describe("power's two steps", () => {
  it('asks for an action, then confirms the request by its token', async () => {
    const { api, sent, world } = settingsWorld()
    const request = await askPower(api, 'restart_service')
    expect(request).toMatchObject({ token: 'token-1', dry_run: true })
    expect(await confirmPower(api, request)).toMatchObject({ dry_run: true, output: [] })
    expect(sent()).toEqual([
      ['/power/request', { action: 'restart_service', dry_run: false, force: false }],
      ['/power/confirm', { token: 'token-1' }],
    ])
    world.refusesConfirm = 'not_found: the request has expired'
    expect((await failure(confirmPower(api, request))).message).toBe(
      'not_found: the request has expired',
    )
  })
})
