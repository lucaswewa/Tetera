<script setup lang="ts">
// An object's fields (P4.07c): those it must have, in the order they were declared, then the rest
// under *More settings*; one alone is shown, as hiding it saves nothing.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Named, Value, Values } from './schema'
import SchemaField from './SchemaField.vue'

const props = defineProps<{ fields: readonly Named[]; path: string }>()
const value = defineModel<Values>({ required: true })
const { t } = useI18n()

const needed = computed(() => props.fields.filter((one) => one.required))
/** Those put under *More settings*: none of them is required. */
const more = computed(() => {
  const rest = props.fields.filter((one) => !one.required)
  return needed.value.length > 0 && rest.length > 1 ? rest : []
})
const shown = computed(() => (more.value.length > 0 ? needed.value : props.fields))

function set(name: string, now: Value): void {
  value.value = { ...value.value, [name]: now }
}
</script>

<template>
  <div class="fields">
    <SchemaField
      v-for="one in shown"
      :key="one.name"
      :field="one.field"
      :path="path === '' ? one.name : `${path}.${one.name}`"
      :model-value="value[one.name]"
      @update:model-value="(now: Value) => set(one.name, now)"
    />
    <details v-if="more.length > 0">
      <summary>{{ t('controls.schema.more') }}</summary>
      <SchemaFields v-model="value" :fields="more" :path="path" />
    </details>
  </div>
</template>

<style scoped>
.fields {
  display: grid;
  gap: var(--space-3);
}

summary {
  min-block-size: var(--control-least);
  margin-block-end: var(--space-2);
  cursor: pointer;
}
</style>
