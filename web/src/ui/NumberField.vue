<script setup lang="ts">
// A number, typed (ADR-0038): the app's own, as reka-ui's moved a value into its range unsaid
// and read numbers by the computer's locale. It commits on Enter or when it loses focus; a value
// that isn't a number, has a comma, or is out of range is refused, and it says why, aloud too;
// Escape takes back what was typed; the arrows step it. It tells when a refusal is gone, so a
// form can wait for its fields (P4.06b).
import { computed, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { CONTROL_DEFAULTS, useControl, type ControlProps } from './control'
import { formatNumber, readNumber, stepNumber, type Refusal } from './number'

const props = withDefaults(
  defineProps<ControlProps & { min?: number; max?: number; step?: number }>(),
  { ...CONTROL_DEFAULTS, min: undefined, max: undefined, step: 1 },
)
const value = defineModel<number>({ required: true })
const emit = defineEmits<{ refused: [refusal: Refusal]; settled: [] }>()
const { t } = useI18n()

const draft = ref(formatNumber(value.value))
const refusal = ref<Refusal>()
const refusalId = useId()
const control = useControl(
  props,
  computed(() => (refusal.value === undefined ? undefined : refusalId)),
)
const range = computed(() => ({ min: props.min, max: props.max }))
const changeable = computed(() => !props.disabled && !props.readonly)

const said = computed(() => {
  const r = refusal.value
  if (r === undefined) return ''
  if (r.reason === 'below') return t('controls.refused.below', { min: formatNumber(r.min) })
  if (r.reason === 'above') return t('controls.refused.above', { max: formatNumber(r.max) })
  return t(r.reason === 'comma' ? 'controls.refused.comma' : 'controls.refused.notANumber')
})

// A refusal gone, however it went.
watch(refusal, (now) => {
  if (now === undefined) emit('settled')
})

// A value set from outside is shown, and whatever was refused is gone.
watch(value, (now) => {
  draft.value = formatNumber(now)
  refusal.value = undefined
})

function commit(): void {
  if (!changeable.value) return
  const read = readNumber(draft.value, range.value)
  if (!read.ok) {
    refusal.value = read.refusal
    emit('refused', read.refusal)
    return
  }
  refusal.value = undefined
  if (read.value === value.value) draft.value = formatNumber(read.value)
  else value.value = read.value
}

function revert(): void {
  draft.value = formatNumber(value.value)
  refusal.value = undefined
}

function stepBy(steps: number): void {
  if (!changeable.value) return
  const typed = readNumber(draft.value)
  const from = typed.ok ? typed.value : value.value
  const next = stepNumber(from, steps, props.step, range.value)
  refusal.value = undefined
  if (next === value.value) draft.value = formatNumber(next)
  else value.value = next
}
</script>

<template>
  <span class="number">
    <input
      :id="control.id.value"
      v-model="draft"
      class="input"
      type="text"
      role="spinbutton"
      inputmode="decimal"
      autocomplete="off"
      :aria-valuenow="value"
      :aria-valuemin="min"
      :aria-valuemax="max"
      :aria-label="control.ariaLabel.value"
      :aria-describedby="control.describedBy.value"
      :aria-invalid="refusal !== undefined ? 'true' : control.ariaInvalid.value"
      :disabled="disabled"
      :readonly="readonly"
      @keydown.enter="commit"
      @keydown.esc="revert"
      @keydown.up.prevent="stepBy(1)"
      @keydown.down.prevent="stepBy(-1)"
      @blur="commit"
    />
    <span :id="refusalId" class="refusal" aria-live="polite">{{ said }}</span>
  </span>
</template>

<style scoped src="./input.css"></style>

<style scoped>
.number {
  display: block;
  min-width: 0;
}

/* Always there, as a live region is heard only once it exists; empty, it takes no room. */
.refusal {
  display: block;
  color: var(--danger);
  font-size: var(--font-size-small);
}

.refusal:not(:empty) {
  margin-top: var(--space-1);
}
</style>
