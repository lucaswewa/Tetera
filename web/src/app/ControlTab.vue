<script setup lang="ts">
// The Control and Live View tab (P4.04a, P4.05a): the control pane, with the camera's panel
// (P4.06a) and the stage's (P4.06b), Halt pinned at its foot, nothing scrolled to under it, and
// the camera's live view beside it. Made here, in `app/`, as the tab joins features.
import { useI18n } from 'vue-i18n'
import CameraPanel from '../features/camera/CameraPanel.vue'
import LiveView from '../features/live/LiveView.vue'
import HaltButton from '../features/stage/HaltButton.vue'
import StagePanel from '../features/stage/StagePanel.vue'
import PaneLayout from '../ui/PaneLayout.vue'

const { t } = useI18n()
</script>

<template>
  <PaneLayout>
    <template #pane>
      <h1>{{ t('tabs.control.title') }}</h1>
      <CameraPanel />
      <StagePanel />
      <p class="coming">{{ t('live.controls') }}</p>
      <HaltButton />
    </template>
    <LiveView />
  </PaneLayout>
</template>

<style scoped>
/* Halt is pinned at the pane's foot, above its padding: a control scrolled into view, by Tab or
   by a page, stops above it, not under it (WCAG 2.4.11). */
:deep(.pane) {
  scroll-padding-block-end: calc(var(--control) + 2 * var(--space-2) + var(--space-6));
}

.coming {
  color: var(--text-muted);
}
</style>
