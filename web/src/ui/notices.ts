// The notices (ADR-0038): what the app tells, raised from anywhere through one store. Three
// show at once, oldest first, and the rest wait their turn. Information and success go after a
// while, which runs only while a notice shows and stops while the notices are looked at; a
// warning and a failure stay until closed (WCAG 2.2.1). Each is kept in the history too, newest
// first, which the status panel reads (P4.04b). A refusal, or any failure, is raised by one
// call, `refused`, in its own words.
import { defineStore } from 'pinia'
import { computed, ref, shallowRef, watch } from 'vue'

/** What a notice tells of: news, something done, something to watch, something that failed. */
export type Level = 'info' | 'success' | 'warning' | 'failure'

export const LEVELS: readonly Level[] = ['info', 'success', 'warning', 'failure']

export interface Notice {
  /** Its number, never used twice. */
  readonly id: number
  readonly level: Level
  readonly text: string
  /** When it was raised, as `Date.now()`. */
  readonly at: number
}

/** How long a notice of each level shows, in milliseconds; none for those that stay. */
export const LASTS: Readonly<Record<Level, number | undefined>> = {
  info: 6000,
  success: 6000,
  warning: undefined,
  failure: undefined,
}

/** How many show at once. */
export const SHOWN = 3

/** How many the history keeps. */
export const KEPT = 100

/** A shown notice's time: what is left of it, and, while it runs, since when and its timer. */
interface Time {
  left: number
  since: number
  timer: ReturnType<typeof setTimeout> | undefined
}

export const useNotices = defineStore('notices', () => {
  const open = shallowRef<readonly Notice[]>([])
  const history = shallowRef<readonly Notice[]>([])
  const paused = ref(false)
  const shown = computed(() => open.value.slice(0, SHOWN))
  const times = new Map<number, Time>()
  let last = 0

  /** Tells `text` at `level`; its number. */
  function raise(level: Level, text: string): number {
    last += 1
    const notice: Notice = { id: last, level, text, at: Date.now() }
    open.value = [...open.value, notice]
    history.value = [notice, ...history.value].slice(0, KEPT)
    return notice.id
  }

  /** Tells what `error` says, as a failure: a server's refusal in its words; its number. */
  function refused(error: unknown): number {
    return raise('failure', error instanceof Error ? error.message : String(error))
  }

  /** Sends notice `id` away, shown or waiting; nothing if it has gone. */
  function close(id: number) {
    stop(id)
    times.delete(id)
    open.value = open.value.filter((notice) => notice.id !== id)
  }

  function run(id: number) {
    const time = times.get(id)
    if (time === undefined || time.timer !== undefined || paused.value) return
    time.since = Date.now()
    time.timer = setTimeout(() => close(id), time.left)
  }

  function stop(id: number) {
    const time = times.get(id)
    if (time?.timer === undefined) return
    clearTimeout(time.timer)
    time.timer = undefined
    time.left = Math.max(0, time.left - (Date.now() - time.since))
  }

  // A notice's time starts when it shows, not when it is raised.
  watch(
    shown,
    (now) => {
      for (const notice of now) {
        const lasts = LASTS[notice.level]
        if (lasts === undefined || times.has(notice.id)) continue
        times.set(notice.id, { left: lasts, since: 0, timer: undefined })
        run(notice.id)
      }
    },
    { flush: 'sync' },
  )

  /** Stops every shown notice's time, while they are looked at. */
  function pause() {
    paused.value = true
    for (const id of times.keys()) stop(id)
  }

  /** Lets their time run again, each from what was left of it. */
  function resume() {
    paused.value = false
    for (const id of times.keys()) run(id)
  }

  return { open, shown, history, paused, raise, refused, close, pause, resume }
})
