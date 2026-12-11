// Whether the page is shown (Page Visibility's `document.visibilityState`), and its changes: a
// hidden page's live view rests (P4.05a).
import { onScopeDispose, shallowRef, type Ref } from 'vue'

/** Whether the page is shown now, followed until the caller's scope ends. */
export function useVisible(): Readonly<Ref<boolean>> {
  const visible = shallowRef(document.visibilityState === 'visible')
  const changed = () => (visible.value = document.visibilityState === 'visible')
  document.addEventListener('visibilitychange', changed)
  onScopeDispose(() => document.removeEventListener('visibilitychange', changed))
  return visible
}
