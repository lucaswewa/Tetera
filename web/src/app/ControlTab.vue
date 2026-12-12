<script setup lang="ts">
// The Control and Live View tab (P4.04a, P4.05a): the control pane, with the camera's panel
// (P4.06a), the stage's (P4.06b), autofocus's (P4.07b′), the objective's and the light's (P4.06c),
// Halt pinned at its foot, nothing scrolled to under it, and the camera's live view beside it. While a hardware job
// holds the instrument, the panels' controls wait, and the pane says which job; Halt doesn't
// (P4.06c). Made here, in `app/`, as the tab joins features.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import CameraPanel from '../features/camera/CameraPanel.vue'
import FocusPanel from '../features/focus/FocusPanel.vue'
import { hardwareJob } from '../features/jobs/jobs'
import { useJobs } from '../features/jobs/store'
import LiveView from '../features/live/LiveView.vue'
import LightPanel from '../features/optics/LightPanel.vue'
import ObjectivePanel from '../features/optics/ObjectivePanel.vue'
import HaltButton from '../features/stage/HaltButton.vue'
import StagePanel from '../features/stage/StagePanel.vue'
import PaneLayout from '../ui/PaneLayout.vue'

const { t } = useI18n()
const jobs = useJobs()
/** The hardware job running, which holds the instrument. */
const job = computed(() => hardwareJob(jobs.active))
const held = computed(() => job.value !== undefined)
</script>

<template>
  <PaneLayout>
    <template #pane>
      <div class="head">
        <h1>{{ t('tabs.control.title') }}</h1>
        <p class="held" role="status" data-held>
          <template v-if="job">{{ t('control.held', { job: job.name }) }}</template>
        </p>
      </div>
      <CameraPanel :held="held" />
      <StagePanel :held="held" />
      <FocusPanel :held="held" />
      <ObjectivePanel :held="held" />
      <LightPanel :held="held" />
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

/* The job's line is always there, as a live region is heard only once it exists; empty, it
   takes no room, under the title rather than a gap of the pane's own. */
.head {
  display: grid;
}

.held {
  margin: 0;
  border-radius: var(--radius-raised);
}

.held:not(:empty) {
  margin-block-start: var(--space-3);
  padding: var(--space-2) var(--space-3);
  background: var(--accent-tint);
}
</style>
