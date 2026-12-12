<script setup lang="ts">
// The live histogram (P4.05b″): each colour's counts from the server's statistics, from 0 to the
// full scale, linear or logarithmic, in a panel over the view's corner. A press on it is its own,
// not the view's: it neither pans nor picks the profiles' point.
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import { heights, line, type LiveStatistics, type Scale } from './readings'

const props = defineProps<{ statistics: LiveStatistics | undefined }>()
const { t } = useI18n()

/** The drawing's size, in its own units: one across for each of the server's 256 bins. */
const [WIDTH, HEIGHT] = [256, 96]
const COLOURS = ['red', 'green', 'blue'] as const

const scale = ref<Scale>('linear')

/** Each colour's line, once there are statistics. */
const lines = computed(() => {
  const histogram = props.statistics?.histogram
  if (histogram === undefined) return undefined
  return COLOURS.map((colour, i) => ({
    colour,
    points: line(heights(histogram[i] ?? [], scale.value), WIDTH, HEIGHT),
  }))
})
const percent = computed(() => {
  const fraction = props.statistics?.saturated_fraction
  return fraction === undefined ? undefined : (fraction * 100).toFixed(2)
})
</script>

<template>
  <figure
    class="histogram"
    data-overlay="histogram"
    :data-scale="scale"
    :data-seq="statistics?.seq"
    @pointerdown.stop
    @dblclick.stop
  >
    <figcaption>
      {{
        t('live.histogramOf', { full: statistics?.full_scale ?? '…', scale: t(`live.${scale}`) })
      }}
    </figcaption>
    <svg :viewBox="`0 0 ${WIDTH} ${HEIGHT}`" preserveAspectRatio="none" aria-hidden="true">
      <polyline
        v-for="drawn in lines ?? []"
        :key="drawn.colour"
        :class="drawn.colour"
        :data-colour="drawn.colour"
        :points="drawn.points"
      />
    </svg>
    <span class="saturated">{{
      percent === undefined ? '' : t('live.saturated', { percent })
    }}</span>
    <Button
      :label="t('live.logarithmic')"
      :aria-pressed="scale === 'log'"
      @click="scale = scale === 'log' ? 'linear' : 'log'"
    />
  </figure>
</template>

<style scoped>
.histogram {
  position: absolute;
  inset-block-start: var(--space-3);
  inset-inline-start: var(--space-3);
  display: grid;
  grid-template-columns: 1fr auto;
  gap: var(--space-2);
  inline-size: 18rem;
  margin: 0;
  padding: var(--space-2) var(--space-3);
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-raised);
  background: var(--surface-raised);
  box-shadow: 0 1px 4px var(--shadow-colour);
  font-size: var(--font-size-small);
}
figcaption {
  grid-column: 1 / -1;
}
.saturated {
  align-self: center;
  color: var(--text-muted);
}
svg {
  grid-column: 1 / -1;
  inline-size: 100%;
  block-size: 6rem;
}
polyline {
  fill: none;
  stroke-width: 1.5px;
  vector-effect: non-scaling-stroke;
}
.red {
  stroke: var(--channel-red);
}
.green {
  stroke: var(--channel-green);
}
.blue {
  stroke: var(--channel-blue);
}
.histogram :deep(button) {
  grid-column: 2;
  justify-self: end;
}
</style>
