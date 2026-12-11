// The page's visibility (P4.05a): followed as it changes, and no longer once its scope ends.
import { afterEach, describe, expect, it } from 'vitest'
import { effectScope } from 'vue'
import { useVisible } from './visibility'

/** The page shown or hidden, as the browser says it. */
function show(state: DocumentVisibilityState) {
  Object.defineProperty(document, 'visibilityState', { value: state, configurable: true })
  document.dispatchEvent(new Event('visibilitychange'))
}

afterEach(() => show('visible'))

describe("the page's visibility", () => {
  it('is followed as the page is hidden and shown, until its scope ends', () => {
    const scope = effectScope()
    const visible = scope.run(useVisible)!
    expect(visible.value).toBe(true)
    show('hidden')
    expect(visible.value).toBe(false)
    show('visible')
    expect(visible.value).toBe(true)
    scope.stop()
    show('hidden')
    expect(visible.value).toBe(true)
  })

  it('starts hidden in a page that is', () => {
    show('hidden')
    const scope = effectScope()
    expect(scope.run(useVisible)!.value).toBe(false)
    scope.stop()
  })
})
