<script setup lang="ts">
// A line of text (ADR-0038): the five props, its value as `v-model`, changed as it is typed.
import { CONTROL_DEFAULTS, useControl, type ControlProps } from './control'

const props = withDefaults(defineProps<ControlProps & { placeholder?: string }>(), {
  ...CONTROL_DEFAULTS,
  placeholder: undefined,
})
const value = defineModel<string>({ default: '' })
const control = useControl(props)
</script>

<template>
  <input
    :id="control.id.value"
    v-model="value"
    class="input"
    type="text"
    :placeholder="placeholder"
    :aria-label="control.ariaLabel.value"
    :aria-describedby="control.describedBy.value"
    :aria-invalid="control.ariaInvalid.value"
    :disabled="disabled"
    :readonly="readonly"
  />
</template>

<style scoped src="./input.css"></style>
