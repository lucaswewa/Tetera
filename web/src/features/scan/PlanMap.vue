<script setup lang="ts">
// An area's plan, drawn (P4.07a′): its tiles, each the field's size, the way between them, the
// first marked, and the stage and its field now, all in the stage's µm and fitted to the plan;
// and the travel's edge, where the plan comes near it. Of more tiles than can be told apart, the
// area only. Lines and marks are as thick on the screen whatever the scale. Of a scan being run
// (P4.07b), the tiles taken are filled and the next is marked, or the one it failed at.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Position } from '../../api/stage'
import type { Plan } from './form'
import type { Filled } from './run'
import { covered, MOST_OUTLINED, routePath, tilesPath, viewBox, type Box } from './map'

const props = defineProps<{
  plan: Plan
  at: Position
  travel: Box
  /** How far the scan has got, of one being run. */
  filled?: Filled | undefined
}>()
const { t } = useI18n()

// Apart from the stage's place, which changes many times a second as it moves: the paths, of up
// to 100,000 tiles, are made once a plan.
// The margin takes the stage's field with the stage at a corner of the area.
const view = computed(() => viewBox(covered(props.plan), 0.55 * Math.max(...props.plan.field)))
const tiles = computed(() => tilesPath(props.plan))
const route = computed(() => routePath(props.plan))
const outlined = computed(() => props.plan.positions.length <= MOST_OUTLINED)
const first = computed(() => (props.filled === undefined ? props.plan.positions[0] : undefined))
/** The tiles taken, and the one after them. */
const taken = computed(() => props.filled?.taken ?? 0)
const done = computed(() => tilesPath(props.plan, 0, taken.value))
const next = computed(() => tilesPath(props.plan, taken.value, taken.value + 1))
const field = computed(() => ({
  width: props.plan.field[0] ?? 0,
  height: props.plan.field[1] ?? 0,
}))
</script>

<template>
  <svg
    class="map"
    :viewBox="view"
    preserveAspectRatio="xMidYMin meet"
    role="img"
    :aria-label="t('scan.map.label', { n: plan.positions.length }, plan.positions.length)"
    data-map
  >
    <rect class="travel" v-bind="travel" />
    <path class="tiles" :class="{ outlined }" :d="tiles" data-tiles />
    <path v-if="filled" class="taken" :d="done" data-taken />
    <path v-if="outlined" class="route" :d="route" data-route />
    <path v-if="first" class="first" :d="`M${first.x} ${first.y}h0`" />
    <path v-if="filled?.mark" :class="filled.mark" :d="next" :data-mark="filled.mark" />
    <g :transform="`translate(${at.x} ${at.y})`" data-stage>
      <rect class="field" :x="-field.width / 2" :y="-field.height / 2" v-bind="field" />
      <path class="stage" d="M0 0h0" />
    </g>
  </svg>
</template>

<style scoped>
.map {
  display: block;
  inline-size: 100%;
  block-size: 100%;
}

.map * {
  fill: none;
  vector-effect: non-scaling-stroke;
}

.map .travel {
  stroke: var(--line-field);
  stroke-dasharray: 6 4;
}

/* What neighbours share is between their outlines. */
.map .tiles {
  fill: var(--accent-text);
  fill-opacity: 0.35;
}

.map .tiles.outlined {
  fill-opacity: 0.12;
  stroke: var(--accent-text);
}

.map .taken {
  fill: var(--accent-text);
  fill-opacity: 0.55;
}

.map .next {
  stroke: var(--accent-text);
  stroke-width: 4;
}

.map .fault {
  fill: var(--danger);
  fill-opacity: 0.35;
  stroke: var(--danger);
  stroke-width: 4;
}

.map .route {
  stroke: var(--text-muted);
}

/* A line of no length with round ends: a dot as large at every scale. */
.map .first {
  stroke: var(--accent-text);
  stroke-width: 10;
  stroke-linecap: round;
}

.map .field {
  stroke: var(--text);
  stroke-width: 2;
  stroke-dasharray: 2 4;
}

.map .stage {
  stroke: var(--text);
  stroke-width: 8;
  stroke-linecap: square;
}
</style>
