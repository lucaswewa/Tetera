// What every unit test shares (ADR-0035): it fails on any console output, and what it mounts
// is unmounted after it.
import { enableAutoUnmount } from '@vue/test-utils'
import { afterEach, beforeEach } from 'vitest'
import { takeConsole, watchConsole } from './console'

beforeEach(watchConsole)

enableAutoUnmount(afterEach)

afterEach(() => {
  const said = takeConsole()
  if (said.length > 0) {
    throw new Error(`The test wrote to the console:\n${said.join('\n')}`)
  }
})
