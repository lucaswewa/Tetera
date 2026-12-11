<script setup lang="ts">
// The Control and Live View tab (P4.04a, P4.05a): the control pane, its controls to come with
// P4.05a′ and P4.06, and the camera's live view beside it. Made here, in `app/`, as the tab joins
// features: the live view now, the camera's and the stage's panels with P4.06.
import { useI18n } from 'vue-i18n'
import LiveView from '../features/live/LiveView.vue'
import PaneLayout from '../ui/PaneLayout.vue'

const { t } = useI18n()
</script>

<template>
  <PaneLayout>
    <template #pane>
      <h1>{{ t('tabs.control.title') }}</h1>
      <p class="coming">{{ t('live.controls') }}</p>
    </template>
    <LiveView />
  </PaneLayout>
</template>

<style scoped>
.coming {
  color: var(--text-muted);
}
</style>
