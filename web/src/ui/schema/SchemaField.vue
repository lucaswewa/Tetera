<script setup lang="ts">
// One field of a form from a schema (P4.07c), drawn by its kind, and the fields in it in their
// turn. What may be unset is so when it is emptied, or by a choice of its own, or a button.
import { computed, inject, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../Button.vue'
import Field from '../Field.vue'
import NumberField from '../NumberField.vue'
import Select from '../Select.vue'
import Switch from '../Switch.vue'
import TextArea from '../TextArea.vue'
import TextField from '../TextField.vue'
import { FORM } from './context'
import JsonText from './JsonText.vue'
import {
  blank,
  chosen,
  isValues,
  labelOf,
  variantOf,
  type Field as SchemaField,
  type Value,
  type Values,
} from './schema'
import SchemaFields from './SchemaFields.vue'
import SchemaList from './SchemaList.vue'

/** What a chooser has for *Unset*: reka-ui takes no empty value. */
const UNSET = ' unset'

const props = defineProps<{
  field: SchemaField
  path: string
  /** Its name, if not its own: an item's, by its place. */
  label?: string
}>()
const value = defineModel<Value>()
const { t } = useI18n()
const form = inject(FORM)!
const own = useId()

const error = computed(() => form.errors.value.get(props.path))
const named = computed(() => props.label ?? props.field.label)
const optional = computed(() => props.field.unset !== undefined)
const none = computed(() => (props.field.unset === 'null' ? null : undefined))
const isUnset = computed(() => value.value === null || value.value === undefined)
const placeholder = computed(() => (optional.value ? t('controls.schema.unset') : undefined))

const numeric = computed({
  get: () => (typeof value.value === 'number' ? value.value : NaN),
  set: (now) => (value.value = optional.value && Number.isNaN(now) ? none.value : now),
})
const text = computed({
  get: () => (typeof value.value === 'string' ? value.value : ''),
  set: (now) => (value.value = optional.value && now === '' ? none.value : now),
})

/** What a chooser offers: its constants, its variants' tags, or on and off; and *Unset*. */
const options = computed(() => {
  const { field } = props
  const all =
    field.kind === 'choice'
      ? field.options
      : field.kind === 'variants'
        ? field.variants
        : (['on', 'off'] as const).map((state) => ({ value: state, hint: undefined }))
  const label = (one: string) =>
    field.kind === 'switch' ? t(`controls.schema.${one}`) : labelOf(one)
  const shown = all.map((one) => ({ value: one.value, label: label(one.value), hint: one.hint }))
  const unset = { value: UNSET, label: t('controls.schema.unset'), hint: undefined }
  return optional.value ? [unset, ...shown] : shown
})
const choice = computed({
  get: () => {
    if (isUnset.value) return optional.value ? UNSET : ''
    if (props.field.kind === 'switch') return value.value === true ? 'on' : 'off'
    const now = props.field.kind === 'variants' ? variant.value?.value : value.value
    return typeof now === 'string' ? now : ''
  },
  set: (now) => {
    if (now === UNSET) value.value = none.value
    else if (props.field.kind === 'switch') value.value = now === 'on'
    else value.value = props.field.kind === 'variants' ? chosen(props.field, now) : now
  },
})
/** What is said of it, and of what is chosen. */
const hint = computed(
  () =>
    [props.field.hint, options.value.find((one) => one.value === choice.value)?.hint]
      .filter((said) => said !== undefined)
      .join(' ') || undefined,
)

const variant = computed(() =>
  props.field.kind === 'variants' ? variantOf(props.field, value.value) : undefined,
)
const items = computed(() => (Array.isArray(value.value) ? value.value : []))
const values = computed<Values>(() => (isValues(value.value) ? value.value : {}))
const hintId = useId()
const errorId = useId()
/** What describes a group, as a field's does its control. */
const describedBy = computed(
  () =>
    [props.field.hint !== undefined && hintId, error.value !== undefined && errorId]
      .filter((id) => id !== false)
      .join(' ') || undefined,
)
</script>

<template>
  <Field
    v-if="field.kind === 'number' || field.kind === 'text' || field.kind === 'json'"
    :data-field="path"
    :label="named"
    :hint="field.hint"
    :error="error"
  >
    <NumberField
      v-if="field.kind === 'number'"
      v-model="numeric"
      :min="field.min"
      :max="field.max"
      :whole="field.whole"
      :optional="optional"
      :placeholder="placeholder"
      @refused="form.unsettled.add(own)"
      @settled="form.unsettled.delete(own)"
    />
    <TextArea
      v-else-if="field.kind === 'text' && field.lines"
      v-model="text"
      :placeholder="placeholder"
    />
    <TextField v-else-if="field.kind === 'text'" v-model="text" :placeholder="placeholder" />
    <JsonText
      v-else
      v-model="value"
      :placeholder="placeholder"
      @refused="form.unsettled.add(own)"
      @settled="form.unsettled.delete(own)"
    />
  </Field>
  <Field
    v-else-if="field.kind === 'switch' && !optional"
    :data-field="path"
    :label="named"
    :hint="field.hint"
    :error="error"
  >
    <Switch :model-value="value === true" @update:model-value="(now: boolean) => (value = now)" />
  </Field>
  <Field
    v-else-if="field.kind === 'choice' || field.kind === 'switch'"
    :data-field="path"
    :label="named"
    :hint="hint"
    :error="error"
  >
    <Select v-model="choice" :options="options" :placeholder="t('controls.schema.choose')" />
  </Field>
  <div
    v-else-if="field.kind === 'variants'"
    class="group"
    role="group"
    :data-field="path"
    :aria-label="named || labelOf(field.tag)"
  >
    <Field :label="named || labelOf(field.tag)" :hint="hint" :error="error">
      <Select v-model="choice" :options="options" />
    </Field>
    <SchemaFields
      v-if="variant !== undefined && variant.fields.length > 0"
      :key="choice"
      :fields="variant.fields"
      :path="path"
      :model-value="values"
      @update:model-value="(now: Values) => (value = now)"
    />
  </div>
  <fieldset
    v-else
    class="group"
    :data-field="path"
    :data-wrong="error === undefined ? undefined : ''"
    :aria-describedby="describedBy"
  >
    <legend v-if="named !== ''">{{ named }}</legend>
    <p v-if="field.hint !== undefined" :id="hintId" class="hint">{{ field.hint }}</p>
    <p v-if="error !== undefined" :id="errorId" class="error">{{ error }}</p>
    <div v-if="optional" class="unset">
      <span v-if="isUnset">{{ t('controls.schema.unset') }}</span>
      <Button
        :label="t(isUnset ? 'controls.schema.set' : 'controls.schema.clear')"
        @click="value = isUnset ? blank(field) : none"
      />
    </div>
    <template v-if="!optional || !isUnset">
      <SchemaFields
        v-if="field.kind === 'object'"
        :fields="field.fields"
        :path="path"
        :model-value="values"
        @update:model-value="(now: Values) => (value = now)"
      />
      <SchemaList
        v-else-if="field.kind === 'list'"
        :label="named"
        :item="field.item"
        :path="path"
        :model-value="items"
        @update:model-value="(now: Value[]) => (value = now)"
      />
      <div v-else-if="field.kind === 'tuple'" class="parts">
        <SchemaField
          v-for="(part, i) in items"
          :key="i"
          :field="field.item"
          :label="String(i + 1)"
          :path="`${path}.${i}`"
          :model-value="part"
          @update:model-value="
            (now: Value) => (value = items.map((other, n) => (n === i ? now : other)))
          "
        />
      </div>
    </template>
  </fieldset>
</template>

<style scoped>
.group {
  display: grid;
  gap: var(--space-3);
  min-inline-size: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

/* What is in a field, set in from it: not the whole form, which has no name. */
fieldset.group:has(> legend) > :not(legend, .hint, .error),
[role='group'] > :not(:first-child) {
  margin-inline-start: var(--space-3);
}

legend {
  margin-block-end: var(--space-1);
  padding: 0;
  font-weight: var(--weight-semibold);
}

.hint,
.error {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.error {
  color: var(--danger);
}

.unset {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.parts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(5rem, 1fr));
  gap: var(--space-2);
}
</style>
