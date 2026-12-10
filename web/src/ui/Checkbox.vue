<script setup lang="ts">
// A checkbox (ADR-0038), on reka-ui's: a button in the role of a checkbox, Space to change it,
// on the five props, its state as `v-model`. reka-ui has no read-only state: ours stays
// reached and says it is read-only, and what reka-ui asks to change is not taken. Its target is
// the least a control may be; the box in it, the tokens'.
import { CheckboxIndicator, CheckboxRoot } from 'reka-ui'
import Icon from './Icon.vue'
import { CONTROL_DEFAULTS, useControl, type ControlProps } from './control'

const props = withDefaults(defineProps<ControlProps>(), CONTROL_DEFAULTS)
const checked = defineModel<boolean>({ default: false })
const control = useControl(props)

function change(next: boolean | 'indeterminate') {
  if (!props.readonly && typeof next === 'boolean') checked.value = next
}
</script>

<template>
  <CheckboxRoot
    :id="control.id.value"
    class="toggle"
    :model-value="checked"
    :disabled="disabled"
    :aria-label="control.ariaLabel.value"
    :aria-describedby="control.describedBy.value"
    :aria-invalid="control.ariaInvalid.value"
    :aria-readonly="readonly ? 'true' : undefined"
    @update:model-value="change"
  >
    <span class="box">
      <CheckboxIndicator class="mark"><Icon name="check" /></CheckboxIndicator>
    </span>
  </CheckboxRoot>
</template>

<style scoped src="./toggle.css"></style>
<style scoped>
.box {
  display: grid;
  place-items: center;
  width: var(--checkbox);
  height: var(--checkbox);
  border: var(--hairline) solid var(--line-field);
  border-radius: var(--radius-control);
  background: var(--surface-field);
  color: var(--accent-on-fill);
}

.mark,
.mark .icon {
  display: block;
  width: 100%;
  height: 100%;
}

[data-state='checked'] .box {
  border-color: var(--accent-fill);
  background: var(--accent-fill);
}

.toggle:hover:not(:disabled, [aria-readonly='true'], [data-state='checked']) .box {
  border-color: var(--text);
}

/* Doubled by a ring outside it, so it shows on the accent's fill too. */
[aria-invalid='true'] .box {
  border-color: var(--danger);
  box-shadow: 0 0 0 var(--hairline) var(--danger);
}

[aria-readonly='true'] .box {
  border-color: var(--line-hairline);
  background: var(--surface-open);
  color: var(--text);
}

.toggle:disabled .box {
  border-color: var(--line-hairline);
  background: var(--surface-pane);
  color: var(--text-muted);
}
</style>
