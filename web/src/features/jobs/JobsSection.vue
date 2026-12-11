<script setup lang="ts">
// The jobs in the status panel (P4.04b′, Q6): those running and queued, with their kind, state,
// progress and message, and a Cancel; and the last ten ended, with how, when, and why one
// failed or was cancelled, as the server says. Each has its log on asking. A Cancel the server refuses is a notice, in its words.
import { reactive } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import Icon from '../../ui/Icon.vue'
import type { IconName } from '../../ui/icons'
import { useNotices } from '../../ui/notices'
import { clockTime } from '../../ui/time'
import JobLog from './JobLog.vue'
import { percent, type End, type Job } from './jobs'
import { useJobs } from './store'

const { t } = useI18n()
const jobs = useJobs()
const notices = useNotices()
/** The jobs whose cancel has been asked for here, until the server says so. */
const asked = reactive(new Set<string>())

const ENDS: Readonly<Record<End, { icon: IconName; colour: string }>> = {
  succeeded: { icon: 'success', colour: 'var(--success)' },
  failed: { icon: 'failure', colour: 'var(--danger)' },
  cancelled: { icon: 'cancelled', colour: 'var(--text-muted)' },
}

const cancelling = (job: Job) => job.cancel_requested || asked.has(job.id)

async function cancel(job: Job) {
  asked.add(job.id)
  try {
    await jobs.cancel(job.id)
  } catch (e) {
    asked.delete(job.id)
    notices.refused(e)
  }
}
</script>

<template>
  <section class="jobs">
    <h3>{{ t('jobs.title') }}</h3>
    <p v-if="jobs.active === undefined" class="none">{{ t('jobs.unknown') }}</p>
    <template v-else>
      <h4>{{ t('jobs.active') }}</h4>
      <p v-if="jobs.active.length === 0" class="none">{{ t('jobs.noneActive') }}</p>
      <ul v-else>
        <li v-for="job in jobs.active" :key="job.id" :data-job="job.id" :data-state="job.state">
          <p class="head">
            <strong>{{ job.name }}</strong>
            <span class="muted">{{ t(`jobs.kinds.${job.kind}`) }}</span>
            <span class="state">{{ t(`jobs.states.${job.state}`) }}</span>
          </p>
          <p v-if="job.state === 'running'" class="progress">
            <progress
              :value="job.progress"
              max="1"
              :aria-label="t('jobs.progress', { name: job.name })"
            />
            <span>{{ t('jobs.percent', { percent: percent(job.progress) }) }}</span>
          </p>
          <p v-if="job.message !== ''" class="muted">{{ job.message }}</p>
          <div class="actions">
            <Button
              :label="cancelling(job) ? t('jobs.cancelling') : t('jobs.cancel')"
              :aria-label="
                cancelling(job) ? t('jobs.cancelling') : t('jobs.cancelName', { name: job.name })
              "
              :disabled="cancelling(job)"
              kind="outlined"
              @click="cancel(job)"
            />
            <JobLog :job />
          </div>
        </li>
      </ul>
      <h4>{{ t('jobs.ended') }}</h4>
      <p v-if="jobs.ended === undefined" class="none">{{ t('jobs.reading') }}</p>
      <p v-else-if="jobs.ended.length === 0" class="none">{{ t('jobs.noneEnded') }}</p>
      <ul v-else>
        <li v-for="job in jobs.ended" :key="job.id" :data-job="job.id" :data-state="job.state">
          <p class="head">
            <span class="icon" :style="{ color: ENDS[job.state].colour }">
              <Icon :name="ENDS[job.state].icon" />
            </span>
            <strong>{{ job.name }}</strong>
            <span class="muted">{{ t(`jobs.kinds.${job.kind}`) }}</span>
            <span class="state">{{ t(`jobs.states.${job.state}`) }}</span>
          </p>
          <p v-if="job.finished" class="muted">
            {{ t('jobs.finished', { time: clockTime(job.finished) }) }}
          </p>
          <p v-if="job.state !== 'succeeded' && job.error" class="why" :data-state="job.state">
            {{ job.error }}
          </p>
          <JobLog :job />
        </li>
      </ul>
    </template>
  </section>
</template>

<style scoped>
.jobs,
ul {
  display: grid;
  gap: var(--space-3);
}

ul {
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: grid;
  gap: var(--space-1);
}

h4 {
  font-size: var(--font-size-small);
  font-weight: 600;
}

.head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
}

.icon {
  display: flex;
}

.muted,
.none {
  color: var(--text-muted);
  font-size: var(--font-size-small);
  overflow-wrap: anywhere;
}

.why {
  overflow-wrap: anywhere;
  font-size: var(--font-size-small);
}
.why[data-state='cancelled'] {
  color: var(--text-muted);
}

.progress {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

progress {
  flex: 1;
  accent-color: var(--accent-fill);
}

.actions {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
</style>
