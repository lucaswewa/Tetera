<script setup lang="ts">
// The scan's plan, seen before anything moves (P4.07a′): an area as a map of its tiles, with the
// whole travel beside it, the plan and the stage in it, as a plan of some hundred µm can't be seen
// at the travel's scale; a z pattern as a ruler of its planes; and in numbers, what it covers and
// where the stage is. Once the form has changed, the last plan is kept, muted, until the next.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { places, travel as travelOf, type Capabilities, type Position } from '../../api/stage'
import { covered, ends, viewBox, type Box } from './map'
import type { Plan } from './form'
import PlanMap from './PlanMap.vue'
import PlanRuler from './PlanRuler.vue'
import type { Filled } from './run'

const props = defineProps<{
  plan: Plan
  at: Position
  caps: Capabilities
  /** Whether the form has changed since: another is asked, or waits for a field. */
  stale: boolean
  /** How far the scan has got, of one being run (P4.07b). */
  filled?: Filled | undefined
}>()
const { t } = useI18n()

const shown = (value: number) => value.toFixed(places(props.caps.resolution))
const area = computed(() => (props.plan.pattern.kind === 'snake' ? covered(props.plan) : undefined))
/** The travel in x and y. */
const travel = computed<Box>(() => {
  const [x, y] = [travelOf(props.caps, 'x'), travelOf(props.caps, 'y')]
  const [x0, y0] = [x?.min ?? 0, y?.min ?? 0]
  return { x: x0, y: y0, width: (x?.max ?? 0) - x0, height: (y?.max ?? 0) - y0 }
})

const facts = computed(() => {
  const { plan, at } = props
  const span = ([from, to]: [number, number]) =>
    from === to
      ? t('scan.map.at', { at: shown(from) })
      : t('scan.map.span', { from: shown(from), to: shown(to) })
  const box = area.value
  if (box === undefined) {
    return [
      ['z', span(ends(plan.positions.map((p) => p.z)))],
      ['stage', t('scan.map.at', { at: shown(at.z) })],
    ] as const
  }
  return [
    ['x', span([box.x, box.x + box.width])],
    ['y', span([box.y, box.y + box.height])],
    [
      'tile',
      t('scan.map.size', { width: shown(plan.field[0] ?? 0), height: shown(plan.field[1] ?? 0) }),
    ],
    ['stage', t('scan.map.at', { at: `${shown(at.x)}, ${shown(at.y)}` })],
  ] as const
})
</script>

<template>
  <div class="view">
    <div class="drawing" :class="{ stale }">
      <PlanMap v-if="area" :plan="plan" :at="at" :travel="travel" :filled="filled" />
      <PlanRuler v-else :plan="plan" :at="at" :shown="shown" :filled="filled" />
    </div>
    <div class="beside">
      <svg
        v-if="area"
        class="travel"
        :viewBox="viewBox(travel)"
        role="img"
        :aria-label="t('scan.map.travel')"
        data-travel
      >
        <rect class="edge" v-bind="travel" />
        <rect class="plan" v-bind="area" />
        <path class="plan" :d="`M${area.x + area.width / 2} ${area.y + area.height / 2}h0`" />
        <path class="stage" :d="`M${at.x} ${at.y}h0`" />
      </svg>
      <dl data-facts>
        <div v-for="[name, value] in facts" :key="name" :data-fact="name">
          <dt>{{ t(`scan.map.facts.${name}`) }}</dt>
          <dd>{{ value }}</dd>
        </div>
      </dl>
    </div>
  </div>
</template>

<style scoped>
.view {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 14rem;
  gap: var(--space-6);
  min-block-size: 20rem;
}

.drawing {
  min-block-size: 0;
}

/* What is drawn only: the words beside a ruler stay as easy to read. */
.stale :deep(svg) {
  opacity: 0.5;
}

.beside {
  display: grid;
  align-content: start;
  gap: var(--space-4);
}

.travel {
  inline-size: 100%;
  overflow: visible;
}

.travel * {
  fill: none;
  vector-effect: non-scaling-stroke;
}

.travel .edge {
  stroke: var(--line-field);
}

/* The plan, and a mark at its middle, seen however small it is. */
.travel .plan {
  fill: var(--accent-text);
  stroke: var(--accent-text);
}

.travel path.plan {
  stroke-width: 8;
  stroke-linecap: square;
}

.travel .stage {
  stroke: var(--text);
  stroke-width: 5;
  stroke-linecap: round;
}

dl {
  display: grid;
  gap: var(--space-2);
  margin: 0;
}

dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  font-variant-numeric: tabular-nums;
}
</style>
