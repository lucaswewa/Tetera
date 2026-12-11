<script setup lang="ts">
// A tab still to come (P4.04a): its heading, and the phase that fills it. The heading is in the
// control pane, with the view beside it, when the tab is to have one.
import { useI18n } from 'vue-i18n'
import PaneLayout from './PaneLayout.vue'

withDefaults(defineProps<{ title: string; phase: string; pane?: boolean }>(), { pane: false })

const { t } = useI18n()
</script>

<template>
  <PaneLayout v-if="pane">
    <template #pane>
      <h1>{{ title }}</h1>
    </template>
    <p class="coming">{{ t('tabs.coming', { phase }) }}</p>
  </PaneLayout>
  <section v-else class="alone">
    <h1>{{ title }}</h1>
    <p class="coming">{{ t('tabs.coming', { phase }) }}</p>
  </section>
</template>

<style scoped>
.alone {
  display: grid;
  align-content: start;
  gap: var(--space-4);
  padding: var(--space-6);
}

/* The heading takes the focus after a change of tab: its ring is around its words. */
h1 {
  justify-self: start;
}

.coming {
  color: var(--text-muted);
}
</style>
