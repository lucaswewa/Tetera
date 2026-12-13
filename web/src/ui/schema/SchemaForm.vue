<script setup lang="ts">
// A form from a schema (Q87, P4.07c): `field`, as `read` gives it, and its value as `v-model`.
// `check`, before it is sent, says at each field what it lacks, and takes the focus to the first.
// The server's check is the last word: its refusal, `refused`, is shown at the field it names, else
// above the form. The page takes it away once the value changes.
import { computed, nextTick, provide, reactive, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { FORM } from './context'
import { lacks, namedBy, type Field, type Value } from './schema'
import SchemaField from './SchemaField.vue'

const props = defineProps<{
  field: Field
  /** Its name. */
  label: string
  /** Whether it waits: nothing in it can be changed. */
  disabled?: boolean
  refused?: string | undefined
}>()
const value = defineModel<Value>()
const { t } = useI18n()

/** The form's own field: what is said of it, its page says; of one kind alone, its name is the
 * form's, as a field has one. */
const root = computed<Field>(() => {
  const { field, label } = props
  const named = field.kind === 'object' || field.kind === 'variants'
  return { ...field, hint: undefined, label: named ? '' : label }
})

const unsettled = reactive(new Set<string>())
/** Whether it was to be sent: what it lacks is said from then on. */
const tried = ref(false)
const refusedAt = computed(() =>
  props.refused === undefined ? undefined : namedBy(props.field, value.value, props.refused),
)
const errors = computed(() => {
  const missing = tried.value ? lacks(props.field, value.value) : []
  const all = new Map(missing.map((path) => [path, t('controls.schema.needed')]))
  if (refusedAt.value !== undefined) all.set(refusedAt.value, props.refused!)
  return all
})
provide(FORM, { errors, unsettled })

/** Takes the focus to the first control that is wrong, opening what it is in. */
const form = useTemplateRef('form')
async function toWrong(): Promise<void> {
  await nextTick()
  const wrong = form.value?.querySelector<HTMLElement>(
    '[aria-invalid="true"], [data-wrong] :is(button, input, textarea):not(:disabled)',
  )
  for (let at = wrong?.closest('details'); at; at = at.parentElement?.closest('details')) {
    at.open = true
  }
  wrong?.focus()
}
watch(refusedAt, (path) => path !== undefined && void toWrong())

/** Whether its value can be sent: if not, what it lacks is said. */
function check(): boolean {
  tried.value = true
  const ready = unsettled.size === 0 && lacks(props.field, value.value).length === 0
  if (!ready) void toWrong()
  return ready
}
defineExpose({ check })
</script>

<template>
  <fieldset ref="form" class="form" :disabled="disabled" :aria-label="label">
    <p class="refused" role="alert">{{ refusedAt === undefined ? refused : '' }}</p>
    <SchemaField v-model="value" :field="root" path="" />
  </fieldset>
</template>

<style scoped>
.form {
  min-inline-size: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

.refused:not(:empty) {
  margin-block-end: var(--space-3);
  color: var(--danger);
}
</style>
