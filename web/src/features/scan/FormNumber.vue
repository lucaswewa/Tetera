<script setup lang="ts">
// A number of the scan's form (P4.07a): its field, with its range as its hint, and the store told
// while what is typed in it is refused, so no plan is asked for what the page doesn't say.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Range } from '../../api/stage'
import Field from '../../ui/Field.vue'
import NumberField from '../../ui/NumberField.vue'
import { useScan } from './store'

const props = withDefaults(
  defineProps<{
    /** The field's name, as the store and the specs know it. */
    name: string
    label: string
    range?: Range
    step?: number
    /** Whether it is a count. */
    whole?: boolean
  }>(),
  { range: undefined, step: 1, whole: false },
)
const value = defineModel<number>({ required: true })
const { t } = useI18n()
const scan = useScan()
const hint = computed(() =>
  props.range === undefined ? undefined : t('scan.range', { ...props.range }),
)
</script>

<template>
  <Field :data-field="name" :label="label" :hint="hint">
    <NumberField
      v-model="value"
      :min="range?.min"
      :max="range?.max"
      :step="step"
      :whole="whole"
      @refused="scan.unsettled.add(name)"
      @settled="scan.unsettled.delete(name)"
    />
  </Field>
</template>
