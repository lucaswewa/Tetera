<script setup lang="ts">
// The Scan workflow tab (P4.07a): the scan's form, and beside it, so it stays in sight however
// long the form is, what the scan will take: the server's plan. It is asked as the tab opens, and
// again 300 ms after the last change to anything it is made from: the form, where the stage is,
// the objective, its pixel size, the live view's exposure, and the server, back after being lost.
// Under it, what may spoil the scan (P4.07a″), and the plan drawn (P4.07a′). Started, the scan is
// shown in the plan's place until it is put away or the form is changed (P4.07b); while it runs the
// form waits, and no plan is asked for, as the stage goes from tile to tile.
import { computed, nextTick, onMounted, onScopeDispose, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useCalibration } from '../../api/calibration'
import { useConnection } from '../../api/connection'
import { useProperty } from '../../api/live'
import type { components } from '../../api/schema'
import { CAPABILITIES_EVERY, type Capabilities, type Position } from '../../api/stage'
import PaneLayout from '../../ui/PaneLayout.vue'
import Button from '../../ui/Button.vue'
import { useNotices } from '../../ui/notices'
import { isPlaced, place, request } from './form'
import PlanLine from './PlanLine.vue'
import PlanView from './PlanView.vue'
import PlanWarnings from './PlanWarnings.vue'
import { filled, type Running } from './run'
import { useRuns } from './runs'
import ScanForm from './ScanForm.vue'
import ScanRun from './ScanRun.vue'
import { useScan } from './store'
import { free, size, warnings, type Disk } from './warnings'

type Camera = components['schemas']['camera_capabilities_value']
type Configured = components['schemas']['camera_configured_value']

/** How often the disks are read, ms. */
const DISKS_EVERY = 10_000

const { t } = useI18n()
const scan = useScan()
const runs = useRuns()
const notices = useNotices()
const connection = useConnection()
const position = useProperty('stage', 'position')
const capabilities = useProperty('stage', 'capabilities', CAPABILITIES_EVERY)
const camera = useProperty('camera', 'configured')
const sensor = useProperty('camera', 'capabilities', CAPABILITIES_EVERY)
const disks = useProperty('system', 'disks', DISKS_EVERY)
const running = useProperty('scan', 'running')
const active = useProperty('jobs', 'active')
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
      runs.busy,
    ]),
  () => (runs.busy ? scan.stop() : scan.askSoon()),
)
onMounted(() => {
  if (!runs.busy) void scan.ask()
})

// The run, told as the server says it; its end read as its job leaves the active ones.
watch(
  () => running.state.value?.value as Running | null | undefined,
  (now) => runs.tell(now),
  { immediate: true },
)
watch(
  () => active.state.value?.value as { id: string }[] | undefined,
  (now) => now && void runs.settle(now),
  { immediate: true },
)
// One that is over makes way for the plan of a form that was changed.
watch(
  () => JSON.stringify(request(scan.form)),
  () => runs.clear(),
)

// A button that goes as the scan starts, ends or is put away leaves the focus by its line.
const beside = useTemplateRef('beside')
watch([() => runs.run?.job, () => runs.busy], async () => {
  if (beside.value?.contains(document.activeElement) !== true) return
  await nextTick()
  if (beside.value?.contains(document.activeElement) !== true) beside.value?.focus()
})

/** Starts the scan planned, if it has a project to go in. */
async function start(): Promise<void> {
  if (plan.value === undefined) return
  if (scan.form.project === '') {
    scan.unplaced += 1
    return
  }
  try {
    await runs.start(scan.form, plan.value)
  } catch (e) {
    notices.refused(e)
  }
}
onScopeDispose(() => scan.stop())
</script>

<template>
  <PaneLayout :held="runs.busy ? t('scan.form') : undefined">
    <template #pane>
      <h1>{{ t('tabs.scan.title') }}</h1>
      <p v-if="at === undefined || caps === undefined || !isPlaced(scan.form)" class="waiting">
        {{ t('scan.waiting') }}
      </p>
      <ScanForm v-else :at="at" :caps="caps" :held="runs.busy" />
    </template>
    <div class="planned">
      <div ref="beside" class="said" tabindex="-1">
        <ScanRun v-if="runs.run" :run="runs.run" />
        <template v-else>
          <div class="start">
            <PlanLine :size="needs" />
            <Button
              kind="primary"
              :label="t('scan.start')"
              :disabled="scan.state !== 'planned'"
              @click="start"
            />
          </div>
          <PlanWarnings :warnings="spoilt" />
        </template>
      </div>
      <PlanView
        v-if="runs.run && at && caps && runs.run.plan"
        :plan="runs.run.plan"
        :at="at"
        :caps="caps"
        :stale="false"
        :filled="filled(runs.run)"
      />
      <PlanView
        v-else-if="!runs.run && at && caps && plan"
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

.start {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-3);
}

.waiting {
  color: var(--text-muted);
}
</style>
