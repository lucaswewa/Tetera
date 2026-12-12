<script setup lang="ts">
// The Control and Live View tab (P4.04a, P4.05a): the control pane, with the camera's panel
// (P4.06a) and the stage's to come with P4.06b, and the camera's live view beside it. Made here,
// in `app/`, as the tab joins features.
import { useI18n } from 'vue-i18n'
import CameraPanel from '../features/camera/CameraPanel.vue'
import LiveView from '../features/live/LiveView.vue'
import PaneLayout from '../ui/PaneLayout.vue'

const { t } = useI18n()
</script>

<template>
  <PaneLayout>
    <template #pane>
      <h1>{{ t('tabs.control.title') }}</h1>
      <CameraPanel />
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
