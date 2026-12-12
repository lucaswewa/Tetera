// The scan being run, or the last one until it is put away (P4.07b), kept while the app is open.
// It is started here, or found running: started on another page, or before this one was loaded
// again. The tab tells it what it reads: `scan.running`, each step of it, and the active jobs,
// whose list a job leaves as it ends, which is when its end is read. Neither an event nor a step
// missed leaves it wrong for longer than the next.
import { defineStore } from 'pinia'
import { computed, ref, shallowRef } from 'vue'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { ApiError } from '../../api/errors'
import { stamp } from '../../ui/time'
import { request, type Plan, type ScanForm } from './form'
import { begun, ended, isOver, told, type Run, type Running } from './run'

/** What was asked of the run, until it shows. */
export type Asked = 'pause' | 'resume' | 'cancel'

export const useRuns = defineStore('scan-runs', () => {
  const api = useApi()
  const run = shallowRef<Run>()
  let starting = false
  const asked = ref<Asked>()
  /** The job whose plan was asked for. */
  let planned: string | undefined

  /** Whether a scan waits or runs. */
  const busy = computed(() => run.value !== undefined && !isOver(run.value))

  /** Starts `form`'s scan, planned as `plan`; what the server refuses is thrown. */
  async function start(form: ScanForm, plan: Plan): Promise<void> {
    if (starting || busy.value) return
    starting = true
    try {
      const job = await act(api, '/scan/scan', {
        ...request(form),
        project: form.project,
        name: form.name.trim() || stamp(new Date()),
      })
      // Told of already, as its first tile may be under way.
      if (run.value?.job !== job.id) run.value = begun(job.id, plan)
      // Over already, it may never be told among the active jobs.
      await settle()
    } finally {
      starting = false
    }
  }

  /** Takes the scan's own plan, made from where the stage was as it began. */
  async function readPlan(job: string): Promise<void> {
    planned = job
    try {
      const plan = await api.read('/scan/plan')
      if (plan && run.value?.job === job) run.value = { ...run.value, plan }
    } catch {
      // Asked for again at the next step.
      planned = undefined
    }
  }

  /** Takes a step the server tells: of the run, or of one started elsewhere. */
  function tell(now: Running | null | undefined): void {
    if (!now) return
    const known = run.value?.job === now.job
    const mine = known && run.value ? run.value : begun(now.job)
    // What was asked was of the one before it.
    if (!known) asked.value = undefined
    // One told late, after its end.
    if (isOver(mine)) return
    run.value = told(mine, now)
    const { state } = run.value
    if (asked.value === 'pause' && state !== 'running') asked.value = undefined
    if (asked.value === 'resume' && state === 'running') asked.value = undefined
    if (planned !== now.job) void readPlan(now.job)
  }

  /** Reads whether the run has ended, unless it is among the `active` jobs. */
  async function settle(active: readonly { id: string }[] = []): Promise<void> {
    const mine = run.value
    if (mine === undefined || isOver(mine) || active.some((job) => job.id === mine.job)) return
    // Not read, it is read again as the active jobs are next told, as once the server is back;
    // one the server no longer knows of can't be followed.
    const job = await act(api, '/jobs/get', { id: mine.job }).catch((e: unknown) =>
      e instanceof ApiError && e.reason === 'not_found' ? null : undefined,
    )
    if (job === undefined || run.value?.job !== mine.job) return
    run.value = job === null ? undefined : ended(run.value, job)
    if (!busy.value) asked.value = undefined
  }

  /** Asks `what` of the run; what the server refuses is thrown. */
  async function ask(what: Asked): Promise<void> {
    const mine = run.value
    if (mine === undefined || asked.value === 'cancel') return
    asked.value = what
    try {
      if (what === 'cancel') await act(api, '/jobs/cancel', { id: mine.job })
      else if (what === 'pause') await act(api, '/scan/pause', null)
      else await act(api, '/scan/resume', null)
    } catch (e) {
      asked.value = undefined
      throw e
    }
  }

  /** Puts the run away, once it is over. */
  function clear(): void {
    if (!busy.value) run.value = undefined
  }

  return { run, asked, busy, start, tell, settle, ask, clear }
})
