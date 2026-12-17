// What every unit test shares (ADR-0035): it fails on any console output, and what it mounts
// is unmounted after it; and `Date.now()` is on the monotonic clock, which WSL doesn't step (R11).
import { enableAutoUnmount } from '@vue/test-utils'
import { afterEach, beforeEach } from 'vitest'
import { steady } from './clock'
import { takeConsole, watchConsole } from './console'

// The real clocks, kept before a test's fake timers can replace them; a test that fakes `Date`
// has its own `now` until it puts the real one back.
const monotonic = performance.now.bind(performance)
Date.now = steady(() => new Date().getTime(), monotonic)

beforeEach(watchConsole)

enableAutoUnmount(afterEach)

afterEach(() => {
  const said = takeConsole()
  if (said.length > 0) {
    throw new Error(`The test wrote to the console:\n${said.join('\n')}`)
  }
})
