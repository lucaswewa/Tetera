<script setup lang="ts">
// A value typed as JSON (P4.07c), for what a schema says that the form has no control for. It
// commits as it loses focus; what isn't JSON is refused, and it says why, as a number field does.
// Empty, it is none.
import { computed, onBeforeUnmount, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { CONTROL_DEFAULTS, useControl, type ControlProps } from '../control'
import type { Value } from './schema'

const props = withDefaults(defineProps<ControlProps & { placeholder?: string }>(), {
  ...CONTROL_DEFAULTS,
  placeholder: undefined,
})
const value = defineModel<Value>()
const emit = defineEmits<{ refused: []; settled: [] }>()
const { t } = useI18n()

const shown = (now: Value) => (now === undefined ? '' : JSON.stringify(now, null, 2))
const draft = ref(shown(value.value))
const refusal = ref('')
const refusalId = useId()
const control = useControl(
  props,
  computed(() => (refusal.value === '' ? undefined : refusalId)),
)

watch(value, (now) => {
  draft.value = shown(now)
  settle()
})
onBeforeUnmount(settle)

function settle(): void {
  if (refusal.value !== '') emit('settled')
  refusal.value = ''
}

function commit(): void {
  try {
    const read = draft.value.trim() === '' ? undefined : (JSON.parse(draft.value) as Value)
    settle()
    if (shown(read) !== shown(value.value)) value.value = read
  } catch (e) {
    refusal.value = t('controls.schema.notJson', { why: (e as Error).message })
    emit('refused')
  }
}
</script>

<template>
  <span>
    <textarea
      :id="control.id.value"
      v-model="draft"
      class="input json"
      rows="4"
      spellcheck="false"
      :placeholder="placeholder"
      :aria-label="control.ariaLabel.value"
      :aria-describedby="control.describedBy.value"
      :aria-invalid="refusal !== '' ? 'true' : control.ariaInvalid.value"
      :disabled="disabled"
      :readonly="readonly"
      @blur="commit"
    />
    <span :id="refusalId" class="refusal" aria-live="polite">{{ refusal }}</span>
  </span>
</template>

<style scoped src="../input.css"></style>

<style scoped>
.json {
  height: auto;
  padding-block: var(--space-1);
  font-family: monospace;
  resize: vertical;
}

.refusal {
  display: block;
  color: var(--danger);
  font-size: var(--font-size-small);
}
</style>
