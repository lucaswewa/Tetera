<script setup lang="ts">
// What feeds a step's input, or an output (P4.09a″; OScope's ADR-0053): chosen from what may, of
// a type it takes, as P4.09a's filter has it, or nothing, for a step's input. What feeds it now is
// kept among the choices when it isn't offered, and why it can't feed it is said under it.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import Icon from '../../ui/Icon.vue'
import Select, { type Option } from '../../ui/Select.vue'
import type { Source } from './ports'
import type { Unfed } from './recipe'

const props = defineProps<{
  /** What it feeds, as a reader hears it. */
  label: string
  /** What feeds it now, if anything. */
  reference: string | undefined
  /** What may feed it. */
  sources: readonly Source[]
  /** Why what feeds it can't, if it can't. */
  why: Unfed | undefined
  /** Whether it may be fed by nothing: a step's input may, before it is chosen. */
  optional?: boolean
}>()
const emit = defineEmits<{ feed: [reference: string | undefined] }>()
const { t } = useI18n()

/** Nothing, as a choice: no name holds a dot, so no reference is one alone. */
const NOTHING = '.'

const options = computed<Option[]>(() => {
  const offered = props.sources.map(({ reference }) => ({ value: reference, label: reference }))
  const now = props.reference
  const kept =
    now !== undefined && !offered.some(({ value }) => value === now)
      ? [{ value: now, label: now }]
      : []
  const nothing = props.optional ? [{ value: NOTHING, label: t('recipes.nothing') }] : []
  return [...nothing, ...kept, ...offered]
})

const chosen = computed({
  get: () => props.reference ?? NOTHING,
  set: (now: string) => emit('feed', now === NOTHING ? undefined : now),
})
</script>

<template>
  <div class="source" :data-unfed="why">
    <Select v-model="chosen" :options="options" :label="label" :placeholder="t('recipes.feed')" />
    <p v-if="why" class="why">
      <Icon name="warning" />
      {{ t(`recipes.unfed.${why}`, { source: reference }) }}
    </p>
  </div>
</template>

<style scoped>
.source {
  display: grid;
  gap: var(--space-1);
  min-inline-size: 0;
}

.why {
  display: flex;
  gap: var(--space-1);
  align-items: center;
  margin: 0;
  color: var(--warning);
  font-size: var(--font-size-small);
}
</style>
