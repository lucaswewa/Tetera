// Power's two steps (P4.11a): an action asked for, never as a dry run of the page's own making,
// and the request confirmed by its token; each refusal in the server's words. A restart's
// confirmation expects the restart before it is sent, and forgets it if refused; the server gone
// before it answers is the restart under way (P4.12a).
import { describe, expect, it } from 'vitest'
import { powerWorld } from '../../test/power'
import { settingsWorld } from '../../test/settings'
import { failure } from '../../test/fetch'
import { askPower, confirmExpecting, confirmPower, GONE, type PowerAction } from './power'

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

describe('a confirmation that may restart the server', () => {
  /** The connection as the confirmation finds it: whether it expects a restart, at each call. */
  function following() {
    const seen: string[] = []
    let expected = false
    return {
      seen,
      restarts: {
        expectRestart: () => {
          expected = true
          seen.push('expect')
        },
        forgetRestart: () => {
          expected = false
          seen.push('forget')
        },
      },
      expected: () => expected,
    }
  }
  /** A request for `action` asked of `world`'s server. */
  async function asked(at: ReturnType<typeof powerWorld>, action: PowerAction, dryRun = false) {
    return askPower(at.api, action, { dryRun })
  }

  it('expects the restart before the confirmation is sent, and keeps it once confirmed', async () => {
    const at = powerWorld()
    const by = following()
    const request = await asked(at, 'restart_service')
    let expectedWhenSent: boolean | undefined
    at.world.confirmAfter = Promise.resolve().then(() => void (expectedWhenSent = by.expected()))
    const outcome = await confirmExpecting(at.api, request, by.restarts)
    expect(expectedWhenSent).toBe(true)
    expect(outcome).toMatchObject({ action: 'restart_service', dry_run: false })
    expect(by.seen).toEqual(['expect'])
  })

  it('is the restart under way when the server goes before it answers', async () => {
    const at = powerWorld()
    at.world.confirmGone = true
    const by = following()
    expect(await confirmExpecting(at.api, await asked(at, 'restart_wsl'), by.restarts)).toBe(GONE)
    expect(by.expected()).toBe(true)
  })

  it('forgets the restart when the server refuses, in its words', async () => {
    const at = powerWorld()
    const by = following()
    const request = await asked(at, 'restart_service')
    at.world.refusesConfirm = 'not_found: no request waits'
    const refused = await failure(confirmExpecting(at.api, request, by.restarts))
    expect(refused.message).toBe('not_found: no request waits')
    expect(by.seen).toEqual(['expect', 'forget'])
    expect(by.expected()).toBe(false)
  })

  it('expects nothing of a dry run, nor of an action that restarts no server', async () => {
    for (const [action, dryRun] of [
      ['restart_service', true],
      ['reboot', false],
      ['shutdown', false],
    ] as const) {
      const at = powerWorld()
      at.world.confirmGone = true
      const by = following()
      const request = await asked(at, action, dryRun)
      expect((await failure(confirmExpecting(at.api, request, by.restarts))).kind).toBe('network')
      expect(by.seen, action).toEqual([])
    }
  })
})
