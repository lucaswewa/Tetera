<script setup lang="ts">
// The Scan workflow tab (P4.07a): the scan's form, and beside it, so it stays in sight however
// long the form is, what the scan will take: the server's plan. It is asked as the tab opens, and
// again 300 ms after the last change to anything it is made from: the form, where the stage is,
// the objective, its pixel size, the live view's exposure, and the server, back after being lost.
// Under it, what may spoil the scan (P4.07a″), and the plan drawn (P4.07a′).
import { computed, onMounted, onScopeDispose, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useCalibration } from '../../api/calibration'
import { useConnection } from '../../api/connection'
import { useProperty } from '../../api/live'
import type { components } from '../../api/schema'
import { CAPABILITIES_EVERY, type Capabilities, type Position } from '../../api/stage'
import PaneLayout from '../../ui/PaneLayout.vue'
import { isPlaced, place, request } from './form'
import PlanLine from './PlanLine.vue'
import PlanView from './PlanView.vue'
import PlanWarnings from './PlanWarnings.vue'
import ScanForm from './ScanForm.vue'
import { useScan } from './store'
import { free, size, warnings, type Disk } from './warnings'

type Camera = components['schemas']['camera_capabilities_value']
type Configured = components['schemas']['camera_configured_value']

/** How often the disks are read, ms. */
const DISKS_EVERY = 10_000

const { t } = useI18n()
const scan = useScan()
const connection = useConnection()
const position = useProperty('stage', 'position')
const capabilities = useProperty('stage', 'capabilities', CAPABILITIES_EVERY)
const camera = useProperty('camera', 'configured')
const sensor = useProperty('camera', 'capabilities', CAPABILITIES_EVERY)
const disks = useProperty('system', 'disks', DISKS_EVERY)
const { objective, geometry, nominal } = useCalibration()

const at = computed(() => position.state.value?.value as Position | undefined)
/** The plan last made, while nothing is refused since. */
const plan = computed(() => {
  const answer = scan.answer
  return answer !== undefined && 'plan' in answer ? answer.plan : undefined
})
/** What it holds, bytes before compression. */
const needs = computed(() => {
  const known = sensor.state.value?.value as Camera | undefined
  return plan.value && known && size(plan.value, known)
})
const spoilt = computed(() => {
  const now = objective.value
  return warnings({
    objective: now === null ? null : now?.name,
    nominal: nominal.value,
    area: scan.form.kind === 'snake',
    needs: needs.value,
    free: free((disks.state.value?.value as Disk[] | undefined) ?? []),
  })
})
const caps = computed(() => capabilities.state.value?.value as Capabilities | undefined)

watch(
  [at, caps],
  ([now, known]) => {
    if (now !== undefined && known !== undefined) place(scan.form, now, known)
  },
  { immediate: true },
)

watch(
  () =>
    JSON.stringify([
      request(scan.form),
      scan.unsettled.size > 0,
      at.value,
      objective.value?.name,
      geometry.value?.camera_to_stage,
      (camera.state.value?.value as Configured | null | undefined)?.exposure,
      connection.state.value === 'online',
    ]),
  () => scan.askSoon(),
)
onMounted(() => void scan.ask())
onScopeDispose(() => scan.stop())
</script>

<template>
  <PaneLayout>
    <template #pane>
      <h1>{{ t('tabs.scan.title') }}</h1>
      <p v-if="at === undefined || caps === undefined || !isPlaced(scan.form)" class="waiting">
        {{ t('scan.waiting') }}
      </p>
      <ScanForm v-else :at="at" :caps="caps" />
    </template>
    <div class="planned">
      <div class="said">
        <PlanLine :size="needs" />
        <PlanWarnings :warnings="spoilt" />
      </div>
      <PlanView
        v-if="at && caps && plan"
        :plan="plan"
        :at="at"
        :caps="caps"
        :stale="scan.state !== 'planned'"
      />
    </div>
  </PaneLayout>
</template>

<style scoped>
/* The plan's line, what may spoil it, and its drawing in what is left of the window. */
.planned {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  gap: var(--space-4);
  block-size: 100%;
}

.said {
  display: grid;
  justify-items: start;
}

.waiting {
  color: var(--text-muted);
}
</style>
