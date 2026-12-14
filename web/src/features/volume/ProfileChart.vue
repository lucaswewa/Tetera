<script setup lang="ts">
// A depth map's profile (P4.10c‴, ADR-0042): the distance along its line against its heights,
// its gaps unjoined, round numbers along both axes. A sample is chosen by the pointer over the
// chart, or by the arrows as a slider's, and read out; its ends' heights and their rise are said;
// and its samples are in a table, made only as it is opened, as a line across a camera's map has
// thousands.
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { chartOf, endsOf, nearestTo, PLOT, SIZE, type Profile } from './profile'

const props = defineProps<{
  profile: Profile
  /** Whether a pixel's size is known, so that distances are µm, not pixels. */
  known: boolean
}>()
/** The sample chosen, by its place along the line. */
const chosen = defineModel<number>('chosen')
const { t } = useI18n()

const chart = computed(() => chartOf(props.profile))
const ends = computed(() => endsOf(props.profile))
const count = computed(() => props.profile.samples.length)
/** Whether the table is open, so its rows are made. */
const open = ref(false)

/** A length or a height, µm, to six figures at most, without a binary fraction's tail. */
const figures = (value: number) => String(Number(value.toPrecision(6)))
const um = (value: number) => t('surface.um', { um: figures(value) })
const along = (value: number) =>
  props.known ? um(value) : t('surface.profile.pixels', { n: figures(value) })
const height = (value: number) => (Number.isFinite(value) ? um(value) : t('surface.profile.gap'))
/** A rise between heights near `of`, to the places the heights are said to: no more. */
const rise = (value: number, of: number) => {
  const places = Math.max(0, 5 - Math.floor(Math.log10(of || 1)))
  return um(Number(value.toFixed(places)))
}

/** What the sample chosen is, said. */
const said = computed(() => {
  const sample = chosen.value === undefined ? undefined : props.profile.samples[chosen.value]
  if (sample === undefined) return undefined
  const { x, y } = sample
  return t('surface.profile.at', {
    along: along(sample.along),
    x,
    y,
    height: height(sample.height),
  })
})

function point(event: PointerEvent): void {
  const svg = event.currentTarget as SVGSVGElement
  const box = svg.getBoundingClientRect()
  if (box.width === 0) return
  chosen.value = nearestTo(((event.clientX - box.left) / box.width) * SIZE.width, count.value)
}

function key(event: KeyboardEvent): void {
  const last = count.value - 1
  const now = chosen.value ?? 0
  const step = event.shiftKey ? 10 : 1
  const next: Record<string, number> = {
    ArrowLeft: now - step,
    ArrowDown: now - step,
    ArrowRight: now + step,
    ArrowUp: now + step,
    Home: 0,
    End: last,
  }
  const to = next[event.key]
  if (to === undefined) return
  event.preventDefault()
  chosen.value = Math.min(Math.max(to, 0), last)
}
</script>

<template>
  <figure class="profile" data-profile>
    <figcaption>{{ t('surface.profile.title') }}</figcaption>
    <p v-if="chart === undefined" class="none">{{ t('surface.profile.none') }}</p>
    <svg
      v-else
      :viewBox="`0 0 ${SIZE.width} ${SIZE.height}`"
      :style="{ aspectRatio: `${SIZE.width} / ${SIZE.height}` }"
      tabindex="0"
      role="slider"
      :aria-label="t('surface.profile.along')"
      :aria-valuemin="1"
      :aria-valuemax="count"
      :aria-valuenow="(chosen ?? 0) + 1"
      :aria-valuetext="said ?? t('surface.profile.unchosen', { n: count })"
      @pointermove="point"
      @pointerdown="point"
      @keydown="key"
    >
      <g v-for="{ at, value } in chart.up" :key="`up ${value}`" data-up>
        <path class="grid" :d="`M${PLOT.left} ${at}H${PLOT.right}`" />
        <text class="up" :x="PLOT.left - 8" :y="at" dy="0.35em">{{ figures(value) }}</text>
      </g>
      <text
        v-for="{ at, value } in chart.along"
        :key="`along ${value}`"
        class="along"
        :x="at"
        :y="PLOT.bottom + 18"
        data-along
      >
        {{ figures(value) }}
      </text>
      <text class="unit" :x="PLOT.right" :y="SIZE.height - 2">
        {{ known ? t('surface.profile.alongUm') : t('surface.profile.alongPixels') }}
      </text>
      <text class="unit up" :x="PLOT.left - 8" :y="PLOT.top - 16">µm</text>
      <path v-for="(run, k) in chart.runs" :key="`run ${k}`" class="run" :d="run" data-run />
      <circle
        v-for="(dot, k) in chart.dots"
        :key="`dot ${k}`"
        class="dot"
        :cx="dot.x"
        :cy="dot.y"
        r="2"
        data-dot
      />
      <g v-if="chosen !== undefined && chart.at[chosen]" data-chosen>
        <path class="cursor" :d="`M${chart.at[chosen]!.x} ${PLOT.top}V${PLOT.bottom}`" />
        <circle
          v-if="chart.at[chosen]!.y !== undefined"
          class="chosen"
          :cx="chart.at[chosen]!.x"
          :cy="chart.at[chosen]!.y"
          r="4"
        />
      </g>
    </svg>
    <p class="readout" aria-live="polite" data-readout>{{ said ?? '' }}</p>
    <p v-if="ends" class="ends" data-ends>
      {{
        t('surface.profile.ends', {
          first: um(ends.first.height),
          last: um(ends.last.height),
          rise: rise(ends.rise, Math.max(Math.abs(ends.first.height), Math.abs(ends.last.height))),
        })
      }}
    </p>
    <details @toggle="open = ($event.target as HTMLDetailsElement).open">
      <summary>{{ t('surface.profile.table', { n: count }) }}</summary>
      <table v-if="open">
        <thead>
          <tr>
            <th scope="col">
              {{ known ? t('surface.profile.alongUm') : t('surface.profile.alongPixels') }}
            </th>
            <th scope="col">x</th>
            <th scope="col">y</th>
            <th scope="col">{{ t('surface.profile.height') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(sample, k) in profile.samples" :key="k">
            <td>{{ figures(sample.along) }}</td>
            <td>{{ sample.x }}</td>
            <td>{{ sample.y }}</td>
            <td>
              {{
                Number.isFinite(sample.height) ? figures(sample.height) : t('surface.profile.gap')
              }}
            </td>
          </tr>
        </tbody>
      </table>
    </details>
  </figure>
</template>

<style scoped>
/* A column that scrolls once its table is open, nothing in it shrunk to make room. */
.profile {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  min-block-size: 0;
  margin: 0;
  overflow: auto;
  font-size: var(--font-size-small);
  font-variant-numeric: tabular-nums;
}

.profile > * {
  flex: none;
}

figcaption {
  color: var(--text-muted);
}

svg {
  display: block;
  inline-size: 100%;
  max-inline-size: 40rem;
  block-size: auto;
  touch-action: none;
}

.grid {
  stroke: var(--line-hairline);
}

text {
  fill: var(--text-muted);
  text-anchor: middle;
}

.up {
  text-anchor: end;
}

.unit {
  text-anchor: end;
}

.run {
  fill: none;
  stroke: var(--accent-text);
  stroke-width: 1.5;
}

.dot {
  fill: var(--accent-text);
}

.cursor {
  stroke: var(--text-muted);
  stroke-dasharray: 3 3;
}

.chosen {
  fill: var(--accent-text);
  stroke: var(--surface-rail);
  stroke-width: 2;
}

.readout,
.ends,
.none {
  margin: 0;
}

.readout:empty {
  display: none;
}

summary {
  min-block-size: var(--control-least);
  cursor: pointer;
}

table {
  border-collapse: collapse;
}

th,
td {
  padding: var(--space-1) var(--space-2);
  text-align: end;
}

th {
  color: var(--text-muted);
  font-weight: normal;
}
</style>
