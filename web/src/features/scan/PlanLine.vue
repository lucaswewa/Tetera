<script setup lang="ts">
// What a scan will take (P4.07a), said before anything moves: the server's plan's tiles or planes,
// its time, and its bytes before compression (P4.07a″); or, in its words, why it can't be done. While another is asked, the last one is
// kept, muted; a live region, heard once it has settled.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { bytes } from '../../ui/bytes'
import { duration } from '../../ui/time'
import { useScan } from './store'

/** What the plan's tiles hold, once the camera's sensor is known. */
const props = defineProps<{ size: number | undefined }>()
const { t } = useI18n()
const scan = useScan()

const said = computed(() => {
  if (scan.state === 'unsettled') return t('scan.unsettled')
  const answer = scan.answer
  if (answer === undefined) return t('scan.asking')
  if ('refused' in answer) return t('scan.refused', { why: answer.refused })
  const { pattern, positions, grid, estimate_s } = answer.plan
  const count = positions.length
  const what =
    pattern.kind === 'snake'
      ? t('scan.tiles', { n: count, across: grid[0], down: grid[1] }, count)
      : t('scan.planesPlanned', { n: count }, count)
  const time = duration(estimate_s)
  return props.size === undefined
    ? t('scan.takes', { what, time })
    : t('scan.holds', { what, time, size: bytes(props.size) })
})
</script>

<template>
  <p class="plan" role="status" :aria-busy="scan.state === 'asking'" :data-plan="scan.state">
    {{ said }}
  </p>
</template>

<style scoped>
.plan {
  margin: 0;
  padding: var(--space-3);
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-raised);
  font-variant-numeric: tabular-nums;
}

.plan[data-plan='asking'],
.plan[data-plan='unsettled'] {
  color: var(--text-muted);
}

.plan[data-plan='refused'] {
  border-color: var(--danger);
  color: var(--danger);
}
</style>
