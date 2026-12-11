// Each job's end as a notice (P4.04b′): succeeded, failed or cancelled, once, from the ended
// jobs as they are read. Those ended before the first read are not told; one that ended while
// the server was away is, as it is read once the server is back. The shell calls it.
import { watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNotices } from '../../ui/notices'
import { NOTICES } from './jobs'
import { useJobs } from './store'

export function useJobEnds(): void {
  const { t } = useI18n()
  const jobs = useJobs()
  const notices = useNotices()
  /** The ended jobs told, or known at the first read. */
  let known: Set<string> | undefined
  watch(
    () => jobs.ended,
    (now) => {
      if (now === undefined) return
      if (known === undefined) {
        known = new Set(now.map((job) => job.id))
        return
      }
      // Oldest first, so the newest is the newest notice.
      for (const job of [...now].reverse()) {
        if (known.has(job.id)) continue
        known.add(job.id)
        const said = t(`jobs.said.${job.state}`, { name: job.name, error: job.error ?? '' })
        notices.raise(NOTICES[job.state], said)
      }
    },
    { immediate: true },
  )
}
