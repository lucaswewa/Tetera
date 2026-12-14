<script setup lang="ts">
// Lines of text (ADR-0038, P4.10d‴): the five props, its value as `v-model`, changed as it is
// typed; `rows` lines tall, and taller as its corner is dragged.
import { CONTROL_DEFAULTS, useControl, type ControlProps } from './control'

const props = withDefaults(defineProps<ControlProps & { placeholder?: string; rows?: number }>(), {
  ...CONTROL_DEFAULTS,
  placeholder: undefined,
  rows: 5,
})
const value = defineModel<string>({ default: '' })
const control = useControl(props)
</script>

<template>
  <textarea
    :id="control.id.value"
    v-model="value"
    class="input lines"
    :rows="rows"
    :placeholder="placeholder"
    :aria-label="control.ariaLabel.value"
    :aria-describedby="control.describedBy.value"
    :aria-invalid="control.ariaInvalid.value"
    :disabled="disabled"
    :readonly="readonly"
  />
</template>

<style scoped src="./input.css"></style>

<style scoped>
.lines {
  height: auto;
  padding-block: var(--space-1);
  line-height: var(--line-height);
  resize: vertical;
}
</style>
