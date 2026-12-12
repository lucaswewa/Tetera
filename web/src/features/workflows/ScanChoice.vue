<script setup lang="ts">
// What the Scan tab runs (P4.07c′): Tetera's own scan, or one of the workflows and panels that the
// extensions offer it; not there while there are none. What is chosen changes the page under it, so
// the keyboard's focus is put back on its field.
import { computed, onMounted, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import Field from '../../ui/Field.vue'
import Select from '../../ui/Select.vue'
import type { Offer } from './offers'
import { SCAN, useWorkflows } from './store'

const props = defineProps<{ offers: readonly Offer[] }>()
const { t } = useI18n()
const workflows = useWorkflows()

const options = computed(() => [
  { value: SCAN, label: t('workflows.scan') },
  ...props.offers.map(({ key, name }) => ({ value: key, label: name })),
])
const chosen = computed({
  get: () =>
    options.value.some((one) => one.value === workflows.chosen) ? workflows.chosen : SCAN,
  set: (now) => {
    workflows.moved = now !== workflows.chosen
    workflows.chosen = now
  },
})

const area = useTemplateRef('area')
onMounted(() => {
  if (workflows.moved) area.value?.querySelector<HTMLElement>('[role="combobox"]')?.focus()
  workflows.moved = false
})
</script>

<template>
  <div v-if="offers.length > 0" ref="area">
    <Field data-field="runs" :label="t('workflows.choose')" :hint="t('workflows.chooseHint')">
      <Select v-model="chosen" :options="options" />
    </Field>
  </div>
</template>
