// The keyboard's focus kept where it was (P4.07b′, from P4.07b's Scan tab): a button that goes, or
// waits, as what it did shows, drops it to the top of the page.
import { nextTick, watch, type ShallowRef, type WatchSource } from 'vue'

/** As any of `on` changes, the focus within `area` stays within it: where it was if that can still
 * take it, and on `area` itself if not, which takes `tabindex="-1"`. From elsewhere, it is let be. */
export function useKeptFocus(area: Readonly<ShallowRef<HTMLElement | null>>, on: WatchSource[]) {
  const held = () => {
    const at = document.activeElement
    return area.value?.contains(at) === true && at?.matches(':disabled') === false
  }
  watch(on, async () => {
    if (area.value?.contains(document.activeElement) !== true) return
    await nextTick()
    if (!held()) area.value?.focus()
  })
}
