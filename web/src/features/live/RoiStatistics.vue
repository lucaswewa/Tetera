<script setup lang="ts">
// The ROI's statistics (P4.05b′, ADR-0040): each colour's mean, standard deviation, least and
// greatest, as the server works them out for the ROI, from `preview.statistics`, which its socket
// tells up to 10 times a second while the camera streams. Each set says the region it is of, so
// they are shown only once they are this ROI's: until then, as after each move, they are being
// worked out. Followed only while shown.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useProperty } from '../../api/live'
import type { components } from '../../api/schema'
import { same } from './roi'
import type { Box } from './view'

/** A frame's live statistics, as the server sends them. */
export type LiveStatistics = components['schemas']['preview_statistics_value']

const props = defineProps<{ roi: Box }>()
const { t } = useI18n()
const statistics = useProperty('preview', 'statistics')

/** The server's statistics of this ROI; `undefined` until they come. */
const latest = computed(() => {
  const now = statistics.state.value?.value as LiveStatistics | null | undefined
  return now !== null && now !== undefined && same(now.region, props.roi) ? now : undefined
})
/** Red's, green's and blue's. */
const ours = computed(() => latest.value?.roi)

const COLOURS = ['red', 'green', 'blue'] as const
const tenths = (value: number) => value.toFixed(1)
</script>

<template>
  <table
    class="statistics"
    :data-statistics="ours === undefined ? 'working' : 'shown'"
    :data-seq="latest?.seq"
  >
    <caption>
      {{
        t('live.roiStatistics', { ...roi })
      }}
      <span v-if="ours === undefined" class="visually-hidden">{{ t('live.working') }}</span>
    </caption>
    <thead>
      <tr>
        <th scope="col">{{ t('live.colour') }}</th>
        <th scope="col">{{ t('live.mean') }}</th>
        <th scope="col">{{ t('live.std') }}</th>
        <th scope="col">{{ t('live.least') }}</th>
        <th scope="col">{{ t('live.greatest') }}</th>
      </tr>
    </thead>
    <!-- Its rows the same while worked out, each a line, so the view above keeps its size. -->
    <tbody>
      <tr v-for="(colour, i) in COLOURS" :key="colour" :data-colour="colour">
        <th scope="row">{{ t(`live.${colour}`) }}</th>
        <template v-if="ours !== undefined">
          <td>{{ tenths(ours[i]!.mean) }}</td>
          <td>{{ tenths(ours[i]!.std) }}</td>
          <td>{{ ours[i]!.min }}</td>
          <td>{{ ours[i]!.max }}</td>
        </template>
        <template v-else>
          <td v-for="k in 4" :key="k" class="none">{{ t('live.none') }}</td>
        </template>
      </tr>
    </tbody>
  </table>
</template>

<style scoped>
.statistics {
  justify-self: start;
  border-collapse: collapse;
  font-size: var(--font-size-small);
  font-variant-numeric: tabular-nums;
}
caption {
  padding-block-end: var(--space-1);
  color: var(--text-muted);
  text-align: start;
}
caption,
th,
td {
  white-space: nowrap;
}
th,
td {
  padding: var(--space-1) var(--space-3);
  border-block-end: var(--hairline) solid var(--line-hairline);
  text-align: end;
}
th:first-child {
  text-align: start;
}
.none {
  color: var(--text-muted);
}
thead th {
  color: var(--text-muted);
  font-weight: var(--weight-regular);
}
</style>
