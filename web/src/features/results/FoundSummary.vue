<script setup lang="ts">
// The report of the run that found a frame's outlines (P4.10b′), under its picture: its Markdown
// made into a page by the server (P4.10d), shown in a frame that runs nothing and fetches nothing,
// as the server's policy for it says too.
import { useId } from 'vue'
import { reportPath } from '../../api/media'

defineProps<{
  /** The report: its artifact's id and name, and its file. */
  report: { artifact: string; name: string; dataset: string; path: string }
}>()
const title = useId()
</script>

<template>
  <!-- The heading is for those who hear it: the switch over it shows its name. -->
  <section class="summary" :aria-labelledby="title">
    <h2 :id="title" class="visually-hidden">{{ report.name }}</h2>
    <iframe :src="reportPath(report.artifact)" :title="report.name" sandbox="" data-report />
  </section>
</template>

<style scoped>
.summary {
  display: flex;
  flex-direction: column;
  block-size: 100%;
}

iframe {
  flex: 1;
  min-block-size: 0;
  inline-size: 100%;
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-raised);
}
</style>
