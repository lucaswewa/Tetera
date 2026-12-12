// The scan's form and its plan (P4.07a), kept while the app is open, so both are as they were
// left when the tab is come back to. The plan is the server's, `scan.preview`: asked 300 ms after
// the last change, or at once; only the latest's answer is kept, the one before it cancelled; and
// not at all while a field is refused, as the form then doesn't say what the page shows. The tab
// says when: it asks as it opens, as what it plans from may have changed meanwhile (OScope's plan
// was no longer asked once its tab had been left), and stops as it goes.
import { defineStore } from 'pinia'
import { computed, reactive, ref, shallowRef } from 'vue'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { fresh, isPlaced, request, type Plan } from './form'

/** How long after the last change the plan is asked, ms. */
export const AFTER = 300

/** What the server made of the form: its plan, or why it can't. */
export type Answer = { readonly plan: Plan } | { readonly refused: string }

/** How the plan stands: the stage's place not known yet, a field refused, being asked, or the
 * server's answer. */
export type PlanState = 'waiting' | 'unsettled' | 'asking' | 'planned' | 'refused'

export const useScan = defineStore('scan', () => {
  const api = useApi()
  const form = reactive(fresh())
  /** The fields whose value, as typed, is refused. */
  const unsettled = reactive(new Set<string>())
  /** The last answer, kept while another is asked. */
  const answer = shallowRef<Answer>()
  const asking = ref(false)
  /** How often a scan was to be started with no project chosen (P4.07b): said at its field. */
  const unplaced = ref(0)
  let timer: ReturnType<typeof setTimeout> | undefined
  let asked: AbortController | undefined

  /** Asks no more: what waits is dropped, and what is on its way cancelled. */
  function stop(): void {
    clearTimeout(timer)
    asked?.abort()
    asked = undefined
    asking.value = false
  }

  /** Asks for the plan now, if the form has its places and no field is refused. */
  async function ask(): Promise<void> {
    stop()
    if (!isPlaced(form) || unsettled.size > 0) return
    const mine = new AbortController()
    asked = mine
    asking.value = true
    let now: Answer
    try {
      now = { plan: await act(api, '/scan/preview', request(form), { signal: mine.signal }) }
    } catch (e) {
      now = { refused: e instanceof Error ? e.message : String(e) }
    }
    // Asked again, or stopped, meanwhile.
    if (asked !== mine) return
    asked = undefined
    asking.value = false
    answer.value = now
  }

  /** Asks for the plan once nothing has changed for `AFTER`. */
  function askSoon(): void {
    stop()
    asking.value = true
    timer = setTimeout(() => void ask(), AFTER)
  }

  const state = computed<PlanState>(() => {
    if (unsettled.size > 0) return 'unsettled'
    if (asking.value) return 'asking'
    if (answer.value === undefined) return 'waiting'
    return 'plan' in answer.value ? 'planned' : 'refused'
  })

  return { form, unsettled, answer, state, unplaced, ask, askSoon, stop }
})
