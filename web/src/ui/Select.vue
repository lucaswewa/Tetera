<script setup lang="ts">
// One choice from a list that opens (ADR-0038), on reka-ui's: the five props, the chosen value
// as `v-model`. Its field shows the chosen option's label, written from its own options: reka-ui
// reads it from the list's items, which go as the list closes, and its placeholder showed for a
// moment after each choice (OScope's finding). Read-only, it is reached and doesn't open; closed,
// reka-ui takes no key as a choice.
import {
  SelectContent,
  SelectItem,
  SelectItemIndicator,
  SelectItemText,
  SelectPortal,
  SelectRoot,
  SelectTrigger,
  SelectViewport,
} from 'reka-ui'
import { computed, ref } from 'vue'
import Icon from './Icon.vue'
import { CONTROL_DEFAULTS, useControl, type ControlProps } from './control'

/** An option: its value, and its label as shown. */
export interface Option {
  readonly value: string
  readonly label: string
  readonly disabled?: boolean
}

const props = withDefaults(
  defineProps<ControlProps & { options: readonly Option[]; placeholder?: string }>(),
  { ...CONTROL_DEFAULTS, placeholder: undefined },
)
const value = defineModel<string>({ default: '' })
const control = useControl(props)
const open = ref(false)

const chosen = computed(() => props.options.find((o) => o.value === value.value))

function opening(next: boolean) {
  open.value = next && !props.readonly
}

function choose(next: unknown) {
  if (typeof next === 'string') value.value = next
}
</script>

<template>
  <SelectRoot
    :model-value="value"
    :open="open"
    :disabled="disabled"
    @update:open="opening"
    @update:model-value="choose"
  >
    <SelectTrigger
      :id="control.id.value"
      class="input select"
      :aria-label="control.ariaLabel.value"
      :aria-describedby="control.describedBy.value"
      :aria-invalid="control.ariaInvalid.value"
      :aria-readonly="readonly ? 'true' : undefined"
    >
      <span class="chosen" :class="{ placeholder: chosen === undefined }">
        {{ chosen?.label ?? placeholder }}
      </span>
      <Icon name="chevron-down" />
    </SelectTrigger>
    <SelectPortal>
      <SelectContent class="ui-list" position="popper" :side-offset="4">
        <SelectViewport>
          <SelectItem
            v-for="option in options"
            :key="option.value"
            class="ui-option"
            :value="option.value"
            :disabled="option.disabled"
          >
            <span class="ui-mark">
              <SelectItemIndicator><Icon name="check" /></SelectItemIndicator>
            </span>
            <SelectItemText>{{ option.label }}</SelectItemText>
          </SelectItem>
        </SelectViewport>
      </SelectContent>
    </SelectPortal>
  </SelectRoot>
</template>

<style scoped src="./input.css"></style>
<style scoped>
.select {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  text-align: start;
  cursor: pointer;
}

.select[aria-readonly='true'] {
  cursor: default;
}

.chosen {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.placeholder {
  color: var(--text-muted);
}
</style>
