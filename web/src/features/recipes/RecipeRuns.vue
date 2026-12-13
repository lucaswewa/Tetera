<script setup lang="ts">
// The runs made while the app is open, in the Workspace's pane (P4.09b), the newest first: each
// recipe on its dataset, how its job stands, and once it has ended, what it gave: its results,
// new or there already from a run of the same recipe on the same inputs, linked to the dataset's
// results; or why it failed.
import { useI18n } from 'vue-i18n'
import Icon from '../../ui/Icon.vue'
import { batchOf, type Run } from './runs'

withDefaults(
  defineProps<{
    runs: readonly Run[]
    /** Whether each links to its dataset's results: not on that page. */
    linked?: boolean
  }>(),
  { linked: true },
)
const { t } = useI18n()

/** How `run` stands, in words. */
function standing(run: Run): string {
  const { job } = run
  const batch = batchOf(job)
  if (batch !== undefined)
    return batch.reused
      ? t('runs.reused')
      : t('runs.done', { seconds: batch.seconds.toFixed(1) }, batch.results.length)
  if (job.state === 'running') return t('runs.running', { percent: Math.round(job.progress * 100) })
  if (job.state === 'failed') return t('runs.failed', { why: job.error ?? '' })
  return t(`runs.${job.state}`)
}
</script>

<template>
  <section v-if="runs.length > 0" class="runs" :aria-label="t('runs.title')">
    <h2>{{ t('runs.title') }}</h2>
    <ul>
      <li v-for="run in runs" :key="run.job.id" :data-run="run.job.id" :data-state="run.job.state">
        <span class="what">{{
          t('runs.on', { recipe: run.recipe, dataset: run.dataset.name })
        }}</span>
        <span class="standing">
          <Icon v-if="batchOf(run.job)?.reused" name="success" class="mark" />
          {{ standing(run) }}
        </span>
        <RouterLink
          v-if="linked && run.job.state === 'succeeded'"
          :to="{ name: 'results', params: { dataset: run.dataset.id } }"
        >
          {{ t('runs.results', { dataset: run.dataset.name }) }}
        </RouterLink>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.runs {
  display: grid;
  gap: var(--space-2);
}

h2 {
  margin: 0;
}

ul {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: grid;
  gap: 2px;
}

.what {
  overflow-wrap: anywhere;
}

.standing {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

li[data-state='failed'] .standing {
  color: var(--danger);
}

.mark {
  color: var(--success);
}
</style>
