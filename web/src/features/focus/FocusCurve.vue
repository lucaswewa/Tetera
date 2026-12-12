<script setup lang="ts">
// The last autofocus's curve (P4.07b′): how sharp the image was at each z it measured, its coarse
// sweep and its fine one, told apart by their points' shape as well as their colour, and the focus
// it found marked. The same numbers are in a table under it, for whoever can't read them off the
// drawing. While another runs, the drawing fades; its words don't, which must stay legible.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { drawing, PLOT, SIZE, type Autofocus } from './curve'

const props = defineProps<{ result: Autofocus; stale: boolean }>()
const { t } = useI18n()

/** Numbers as the axes and the table have them, whatever the computer's locale. */
const compact = new Intl.NumberFormat('en', { notation: 'compact', maximumSignificantDigits: 4 })

const drawn = computed(() => drawing(props.result.focus))
/** The focus's label, held within the plot. */
const label = computed(() => {
  const at = drawn.value?.focus
  return at === undefined ? undefined : Math.min(Math.max(at, PLOT.left + 48), PLOT.right - 48)
})
</script>

<template>
  <figure v-if="drawn" class="curve" data-curve>
    <figcaption>
      {{ t('autofocus.sharpness', { measure: t(`autofocus.measures.${result.measure}`) }) }}
    </figcaption>
    <svg
      :class="{ stale }"
      :viewBox="`0 0 ${SIZE.width} ${SIZE.height}`"
      role="img"
      :aria-label="t('autofocus.curveOf', { n: result.focus.curve.length })"
    >
      <g v-for="{ at, value } in drawn.up" :key="value" data-up>
        <path class="grid" :d="`M${PLOT.left} ${at}H${PLOT.right}`" />
        <text class="up" :x="PLOT.left - 6" :y="at" dy="0.35em">{{ compact.format(value) }}</text>
      </g>
      <text
        v-for="{ at, value } in drawn.along"
        :key="value"
        :x="at"
        :y="PLOT.bottom + 18"
        data-along
      >
        {{ value }}
      </text>
      <g v-if="drawn.focus !== undefined" data-focus>
        <path class="focus" :d="`M${drawn.focus} ${PLOT.top - 6}V${PLOT.bottom}`" />
        <text class="found" :x="label" :y="PLOT.top - 11">
          {{ t('autofocus.focusAt', { z: result.focus.z?.toFixed(1) }) }}
        </text>
      </g>
      <g v-for="sweep in drawn.sweeps" :key="sweep.sweep" :class="sweep.sweep">
        <path class="line" :d="sweep.line" :data-sweep="sweep.sweep" />
        <circle
          v-for="point in sweep.points"
          :key="point.z"
          :cx="point.x"
          :cy="point.y"
          :r="sweep.radius"
        >
          <title>
            {{
              t('autofocus.point', { z: point.z.toFixed(2), value: compact.format(point.value) })
            }}
          </title>
        </circle>
      </g>
    </svg>
    <ul v-if="drawn.sweeps.length > 1" class="legend">
      <li v-for="{ sweep } in drawn.sweeps" :key="sweep" :class="sweep">
        <svg viewBox="0 0 24 10" aria-hidden="true">
          <path class="line" d="M0 5H24" />
          <circle cx="12" cy="5" r="4" />
        </svg>
        {{ t(`autofocus.sweeps.${sweep}`) }}
      </li>
    </ul>
    <details>
      <summary>{{ t('autofocus.table') }}</summary>
      <table>
        <thead>
          <tr>
            <th scope="col">z, µm</th>
            <th scope="col">{{ t('autofocus.value') }}</th>
            <th scope="col">{{ t('autofocus.sweep') }}</th>
          </tr>
        </thead>
        <tbody>
          <template v-for="{ sweep, points } in drawn.sweeps" :key="sweep">
            <tr v-for="point in points" :key="point.z">
              <td>{{ point.z.toFixed(2) }}</td>
              <td>{{ compact.format(point.value) }}</td>
              <td>{{ t(`autofocus.sweeps.${sweep}`) }}</td>
            </tr>
          </template>
        </tbody>
      </table>
    </details>
  </figure>
</template>

<style scoped>
.curve {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  font-size: var(--font-size-small);
  font-variant-numeric: tabular-nums;
}

svg {
  inline-size: 100%;
}

.stale .line,
.stale circle,
.stale .focus {
  opacity: 0.4;
}

text {
  fill: var(--text-muted);
  font-size: 12px;
  text-anchor: middle;
}

text.up {
  text-anchor: end;
}

text.found {
  fill: var(--text);
}

path {
  fill: none;
}

.grid {
  stroke: var(--line-hairline);
}

.focus {
  stroke: var(--text-muted);
  stroke-width: 1.5;
  stroke-dasharray: 6 4;
}

.line {
  stroke-linejoin: round;
  stroke-width: 2;
}

/* The coarse sweep is what the fine one is seen against: hollow, in the text's grey. */
.coarse .line {
  stroke: var(--line-field);
}

.coarse circle {
  fill: var(--surface-pane);
  stroke: var(--text-muted);
  stroke-width: 1.5;
}

.fine .line {
  stroke: var(--accent-text);
}

.fine circle {
  fill: var(--accent-text);
  stroke: var(--surface-pane);
}

.legend {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
}

.legend li {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.legend svg {
  inline-size: 1.5rem;
}

table {
  border-collapse: collapse;
  inline-size: 100%;
}

th,
td {
  padding: var(--space-1) var(--space-2);
  border-block-end: var(--hairline) solid var(--line-hairline);
  text-align: start;
}
</style>
