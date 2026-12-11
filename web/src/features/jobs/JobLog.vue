<script setup lang="ts">
// A job's log, on asking (P4.04b′): a button that shows and hides its lines, each with its time.
import { ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import { clockTime } from '../../ui/time'
import type { Job } from './jobs'

defineProps<{ job: Job }>()

const { t } = useI18n()
const open = ref(false)
const id = useId()
</script>

<template>
  <div class="job-log">
    <button
      type="button"
      class="toggle"
      :aria-expanded="open"
      :aria-controls="id"
      @click="open = !open"
    >
      {{ t('jobs.log', job.log.length) }}
    </button>
    <ol v-if="open" :id="id">
      <li v-if="job.log.length === 0" class="empty">{{ t('jobs.logEmpty') }}</li>
      <li v-for="(line, index) in job.log" :key="index">
        <time :datetime="line.time">{{ clockTime(line.time) }}</time>
        <span>{{ line.text }}</span>
      </li>
    </ol>
  </div>
</template>

<style scoped>
.toggle {
  min-block-size: 24px;
  padding: 0;
  border: none;
  background: none;
  color: var(--accent-text);
  font: inherit;
  font-size: var(--font-size-small);
  text-decoration: underline;
  cursor: pointer;
}

ol {
  display: grid;
  gap: var(--space-1);
  margin: var(--space-1) 0 0;
  padding: 0;
  list-style: none;
  font-size: var(--font-size-small);
}

li {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  gap: var(--space-2);
  overflow-wrap: anywhere;
}

time,
.empty {
  color: var(--text-muted);
}
</style>
