<script setup lang="ts">
// A z pattern's plan, drawn (P4.07a′): a ruler of its planes, +z up, its ends named, the highest
// plane and the lowest, and where the stage is, at the ruler's end when it is beyond it.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Position } from '../../api/stage'
import type { Plan } from './form'
import { ruler } from './map'

const props = defineProps<{ plan: Plan; at: Position; shown: (value: number) => string }>()
const { t } = useI18n()

const scale = computed(() => ruler(props.plan))
/** Each plane a line across, from the top. */
const planes = computed(() =>
  props.plan.positions
    .map((p) => `M0 ${Number((scale.value.down(p.z) * 1_000).toFixed(3))}H100`)
    .join(''),
)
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
