<script setup lang="ts">
// One of a few, as buttons side by side (ADR-0038), on reka-ui's: the five props, the chosen
// value as `v-model`; Tab reaches the chosen one, the arrows the others. Never none: reka-ui
// takes a press on the chosen one as none, `undefined`, and that changes nothing. Read-only, its buttons
// are reached and a press changes nothing; ARIA has no read-only group of buttons, so only its
// look says so. A field's label names it by id, as `<label for>` can't name a group.
import { ToggleGroupItem, ToggleGroupRoot } from 'reka-ui'
import Icon from './Icon.vue'
import { CONTROL_DEFAULTS, useControl, type ControlProps } from './control'
import type { IconName } from './icons'

/** A choice: its value, its label as shown, and an icon before it if asked. */
export interface Choice {
  readonly value: string
  readonly label: string
  readonly icon?: IconName
}

const props = withDefaults(
  defineProps<ControlProps & { options: readonly Choice[] }>(),
  CONTROL_DEFAULTS,
)
const value = defineModel<string>({ default: '' })
const control = useControl(props)

function choose(next: unknown) {
  if (!props.readonly && typeof next === 'string') value.value = next
}
</script>

<template>
  <ToggleGroupRoot
    :id="control.id.value"
    class="group"
    type="single"
    :model-value="value"
    :disabled="disabled"
    :aria-label="control.ariaLabel.value"
    :aria-labelledby="control.labelledBy"
    :aria-describedby="control.describedBy.value"
    :aria-invalid="control.ariaInvalid.value"
    :data-readonly="readonly ? '' : undefined"
    @update:model-value="choose"
  >
    <ToggleGroupItem
      v-for="option in options"
      :key="option.value"
      class="choice"
      :value="option.value"
    >
      <Icon v-if="option.icon !== undefined" :name="option.icon" />
      {{ option.label }}
    </ToggleGroupItem>
  </ToggleGroupRoot>
</template>

<style scoped>
.group {
  display: inline-flex;
  justify-self: start;
  /* The focused button is raised over its neighbours, and over nothing outside the group. */
  isolation: isolate;
}

.choice {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  min-height: var(--control);
  padding: 0 var(--space-3);
  border: var(--hairline) solid var(--line-field);
  background: var(--surface-field);
  color: var(--text);
  font: inherit;
  cursor: pointer;
}

.choice + .choice {
  margin-inline-start: calc(-1 * var(--hairline));
}

.choice:first-child {
  border-start-start-radius: var(--radius-control);
  border-end-start-radius: var(--radius-control);
}

.choice:last-child {
  border-start-end-radius: var(--radius-control);
  border-end-end-radius: var(--radius-control);
}

.choice:hover:not(:disabled) {
  background: var(--surface-hover);
}

.choice[data-state='on'] {
  position: relative;
  border-color: var(--accent-text);
  background: var(--accent-tint);
  color: var(--accent-text);
  font-weight: var(--weight-semibold);
  /* Clear but for contrast themes, which override the tint and draw the line. */
  text-decoration: underline var(--hairline) var(--line-clear);
  text-underline-offset: var(--space-1);
}

.choice:focus-visible {
  position: relative;
  z-index: 1;
}

.group[aria-invalid='true'] .choice {
  border-color: var(--danger);
}

.group[data-readonly] .choice {
  border-color: var(--line-hairline);
  background: var(--surface-open);
  color: var(--text);
  cursor: default;
}

.group[data-readonly] .choice[data-state='on'] {
  border-color: var(--line-field);
}

.choice:disabled {
  border-color: var(--line-hairline);
  background: var(--surface-pane);
  color: var(--text-muted);
  cursor: not-allowed;
}
</style>
