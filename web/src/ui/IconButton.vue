<script setup lang="ts">
// A button that is only an icon (ADR-0038): its label is its name, as `aria-label`, and is
// required, as nothing else names it. One control square; bare unless asked otherwise.
import Icon from './Icon.vue'
import type { ButtonKind } from './Button.vue'
import type { IconName } from './icons'

withDefaults(
  defineProps<{
    icon: IconName
    label: string
    id?: string
    disabled?: boolean
    kind?: ButtonKind
  }>(),
  { id: undefined, disabled: false, kind: 'bare' },
)
const emit = defineEmits<{ click: [event: MouseEvent] }>()
</script>

<template>
  <button
    :id="id"
    class="button alone"
    :class="kind"
    type="button"
    :aria-label="label"
    :disabled="disabled"
    @click="emit('click', $event)"
  >
    <Icon :name="icon" />
  </button>
</template>

<style scoped src="./button.css"></style>
