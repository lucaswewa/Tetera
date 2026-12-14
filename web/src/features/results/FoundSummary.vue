<script setup lang="ts">
// The report of the run that found a frame's outlines (P4.10b′), under its picture: its Markdown
// shown as the text it is, until P4.10d renders it.
import { useId } from 'vue'
import { useI18n } from 'vue-i18n'
import { useApi } from '../../api/client'
import { useFile } from './useFile'

const props = defineProps<{
  /** The report: its artifact's id and name, and its file. */
  report: { artifact: string; name: string; dataset: string; path: string }
}>()
const { t } = useI18n()
const title = useId()
const file = useFile(useApi(), () => props.report)
</script>

<template>
  <!-- Its text is the region its heading names, not the whole: one landmark of that name. The
  heading is for those who hear it: the switch over it shows its name. -->
  <section class="summary">
    <h2 :id="title" class="visually-hidden">{{ report.name }}</h2>
    <p v-if="file.unread.value" class="refused" role="alert">
      {{ t('outlines.summary.unread', { why: file.unread.value }) }}
    </p>
    <p v-else-if="file.text.value === undefined" class="none" role="status">
      {{ t('outlines.summary.reading') }}
    </p>
    <pre v-else class="scroll" tabindex="0" role="region" :aria-labelledby="title">{{
      file.text.value
    }}</pre>
  </section>
</template>

<style scoped>
.summary {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  block-size: 100%;
}

.scroll {
  flex: 1;
  min-block-size: 0;
  margin: 0;
  overflow: auto;
  font-family: inherit;
  font-size: var(--font-size-small);
  white-space: pre-wrap;
}

p {
  margin: 0;
}

.none {
  color: var(--text-muted);
}

.refused {
  color: var(--danger);
}
</style>
