/**
 * A press and a hold told apart (P4.06b′): let go within `HOLD_MS`, it is a step; held past it, a
 * jog, asked for again every `RENEW_MS` while held, as the server stops one not asked for within
 * its hold (ADR-0041), and ended on release. A press lost without a release, the page hidden or
 * the focus gone, ends its jog and makes no step.
 */

/** How long a press is held before it jogs, ms. */
export const HOLD_MS = 300
/** How often a held jog is asked for again, ms. */
export const RENEW_MS = 200
/** How long the server holds a jog not asked for again, ms: more than two renewals. */
export const JOG_HOLD_MS = 500

/** What a press does: a step; a jog, started and then renewed by the same call; its end. */
export interface PressActions {
  step(): void
  jog(): void
  stop(): void
}

/** One press, from its start to its release. */
export class Press {
  #timer: ReturnType<typeof setTimeout> | undefined
  #renewing: ReturnType<typeof setInterval> | undefined
  #held = false
  #ended = false
  readonly actions: PressActions

  /** Pressed now: a step if let go soon, a jog if held. */
  constructor(actions: PressActions) {
    this.actions = actions
    this.#timer = setTimeout(() => {
      this.#held = true
      this.actions.jog()
      this.#renewing = setInterval(() => this.actions.jog(), RENEW_MS)
    }, HOLD_MS)
  }

  /** Whether it has jogged. */
  get held(): boolean {
    return this.#held
  }

  /** Let go: the step if it wasn't held, the jog's end if it was. Once only. */
  release(): void {
    if (this.#end()) return
    if (this.#held) this.actions.stop()
    else this.actions.step()
  }

  /** Lost without a release: the jog's end if it was held, and no step. Once only. */
  cancel(): void {
    if (this.#end()) return
    if (this.#held) this.actions.stop()
  }

  /** Stops the timers; whether it had ended already. */
  #end(): boolean {
    clearTimeout(this.#timer)
    clearInterval(this.#renewing)
    const was = this.#ended
    this.#ended = true
    return was
  }
}
