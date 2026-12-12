<script setup lang="ts">
// An offer's run (P4.07c′), from its job: waiting, how far it has got and what it is doing; then
// the datasets it made, each a link to the Gallery, with how long it took and what else it gave; or
// why it failed. How it stands is a live region; its progress, changing often, isn't.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { duration } from '../../ui/time'
import { isOn, type Job } from './store'

const props = defineProps<{ job: Job | undefined }>()
const { t } = useI18n()

interface Made {
  readonly id: string
  readonly name: string
  readonly project: string
}
/** What it gave: a workflow's own result, the datasets it made and its time; a node's is its own. */
const gave = computed(() => {
  const result = props.job?.result
  const { datasets, seconds, result: own } = (result ?? {}) as Record<string, unknown>
  const made = Array.isArray(datasets)
  return {
    datasets: made ? (datasets as Made[]) : [],
    seconds: typeof seconds === 'number' ? seconds : undefined,
    own: made ? own : result,
  }
})

const said = computed(() => {
  const { job } = props
  if (job === undefined) return ''
  if (job.state === 'failed') return job.error ?? t('workflows.failed')
  if (job.state !== 'succeeded') return t(`workflows.${job.state}`)
  const { seconds } = gave.value
  return seconds === undefined
    ? t('workflows.succeeded')
    : t('workflows.doneIn', { time: duration(seconds) })
})
</script>

<template>
  <div class="run" :data-run="job?.state">
    <p role="status">{{ said }}</p>
    <template v-if="job && isOn(job)">
      <progress :value="job.progress" max="1" :aria-label="t('workflows.progress')" />
      <p class="doing">{{ job.message }}</p>
    </template>
    <ul v-if="gave.datasets.length > 0">
      <li v-for="one in gave.datasets" :key="one.id">
        <a :href="`#/gallery/${one.id}`">{{
          t('workflows.open', { name: one.name, project: one.project })
        }}</a>
      </li>
    </ul>
    <details v-if="gave.own !== undefined && gave.own !== null">
      <summary>{{ t('workflows.result') }}</summary>
      <pre tabindex="0" :aria-label="t('workflows.result')">{{
        JSON.stringify(gave.own, null, 2)
      }}</pre>
    </details>
  </div>
</template>

<style scoped>
.run {
  display: grid;
  gap: var(--space-2);
  inline-size: 100%;
  font-variant-numeric: tabular-nums;
}

.run[data-run='failed'] > [role='status'] {
  color: var(--danger);
}

p,
ul,
pre {
  margin: 0;
}

ul {
  padding: 0;
  list-style: none;
}

.doing {
  min-block-size: 1lh;
  color: var(--text-muted);
}

progress {
  inline-size: 100%;
  max-inline-size: 30rem;
  accent-color: var(--accent-fill);
}

summary {
  min-block-size: var(--control-least);
  cursor: pointer;
}

pre {
  overflow: auto;
  max-block-size: 30rem;
}
</style>
