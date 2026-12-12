<script setup lang="ts">
// A z pattern's plan, drawn (P4.07a′): a ruler of its planes, +z up, its ends named, the highest
// plane and the lowest, and where the stage is, at the ruler's end when it is beyond it. Of a scan
// being run (P4.07b), the planes taken are thicker, and the next is marked, or the one it failed
// at.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Position } from '../../api/stage'
import type { Plan } from './form'
import { planesPath, ruler } from './map'
import type { Filled } from './run'

const props = defineProps<{
  plan: Plan
  at: Position
  shown: (value: number) => string
  /** How far the scan has got, of one being run. */
  filled?: Filled | undefined
}>()
const { t } = useI18n()

const scale = computed(() => ruler(props.plan))
const planes = computed(() => planesPath(props.plan, scale.value))
/** The planes taken, and the one after them. */
const taken = computed(() => props.filled?.taken ?? 0)
const done = computed(() => planesPath(props.plan, scale.value, 0, taken.value))
const next = computed(() => planesPath(props.plan, scale.value, taken.value, taken.value + 1))
const stage = computed(() => scale.value.down(props.at.z))
const held = computed(() => Math.min(1, Math.max(0, stage.value)))
const beyond = computed(() => (stage.value < 0 ? 'above' : stage.value > 1 ? 'below' : 'on'))
</script>

<template>
  <div class="ruler" data-ruler>
    <span class="end">{{ t('scan.ruler.z', { z: shown(scale.top) }) }}</span>
    <svg
      class="planes"
      viewBox="0 0 100 1000"
      preserveAspectRatio="none"
      role="img"
      :aria-label="t('scan.ruler.label', { n: plan.positions.length }, plan.positions.length)"
    >
      <path :d="planes" data-planes />
      <path v-if="filled" class="taken" :d="done" data-taken />
      <path v-if="filled?.mark" :class="filled.mark" :d="next" :data-mark="filled.mark" />
    </svg>
    <span class="end foot">{{ t('scan.ruler.z', { z: shown(scale.foot) }) }}</span>
    <div class="beside">
      <span class="stage" :style="{ insetBlockStart: `${held * 100}%` }" :data-stage="beyond">
        {{ t(`scan.ruler.stage.${beyond}`, { z: shown(at.z) }) }}
      </span>
    </div>
  </div>
</template>

<style scoped>
.ruler {
  display: grid;
  grid-template: auto minmax(0, 1fr) auto / 10rem minmax(0, 1fr);
  gap: var(--space-2) var(--space-3);
  block-size: 100%;
  font-variant-numeric: tabular-nums;
}

.end {
  grid-column: 1;
  text-align: center;
}

.planes {
  grid-row: 2;
  inline-size: 100%;
  block-size: 100%;
  /* The first and the last plane's lines whole. */
  overflow: visible;
}

.planes path {
  fill: none;
  stroke: var(--accent-text);
  vector-effect: non-scaling-stroke;
}

.planes .taken {
  stroke-width: 5;
}

.planes .next {
  stroke: var(--text);
  stroke-width: 3;
}

.planes .fault {
  stroke: var(--danger);
  stroke-width: 5;
}

.beside {
  position: relative;
  grid-area: 2 / 2;
}

/* The stage's place, its line at the plane it is level with. */
.stage {
  position: absolute;
  inset-inline-start: 0;
  padding-inline-start: calc(var(--space-4) + var(--space-2));
  transform: translateY(-50%);
}

.stage::before {
  content: '';
  position: absolute;
  inset-block-start: 50%;
  inset-inline-start: 0;
  inline-size: var(--space-4);
  border-block-start: 2px solid var(--text);
}
</style>
