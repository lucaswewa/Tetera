<script setup lang="ts">
// A step's parameters (P4.09a″), by a form from its node's schema (P4.07c), in a disclosure that
// shows them as they are. What is typed is the form's own until it lacks nothing; then it is an
// edit. The form follows the step's parameters as an undo changes them. The check's problems with
// them (P4.09a‴) are at the fields they name, and counted in the summary, so they are seen shut.
import { computed, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  given,
  initial,
  isValues,
  labelOf,
  lacks,
  read,
  type Schema,
  type Value,
} from '../../ui/schema/schema'
import Icon from '../../ui/Icon.vue'
import SchemaForm from '../../ui/schema/SchemaForm.vue'
import type { Entry } from './ports'
import ProblemList from './ProblemList.vue'

const props = defineProps<{
  /** Its step's id. */
  id: string
  params: unknown
  /** Its node's entry, if the catalogue has it: without one, the parameters are only shown. */
  entry: Entry | undefined
  /** The check's problems with them, each at a JSON Pointer. */
  problems: readonly { pointer: string; message: string }[]
}>()
const emit = defineEmits<{ set: [params: unknown] }>()
const { t } = useI18n()

const field = computed(() => (props.entry ? read(props.entry.parameters as Schema) : undefined))
const none = computed(() => field.value?.kind === 'object' && field.value.fields.length === 0)
const shown = computed(() => JSON.stringify(props.params))

/** The form's value: what the schema starts with, and over it what the step has. */
function draftOf(params: unknown): Value {
  const start = field.value ? initial(field.value) : undefined
  const have = params as Value
  return isValues(start) && isValues(have) ? { ...start, ...have } : have
}
const draft = shallowRef<Value>(draftOf(props.params))
watch([() => props.params, field], ([params]) => (draft.value = draftOf(params)))

/** What the form lacks, a field by its label as the form has it, one inside another by its path. */
const lacking = computed(() =>
  (field.value ? lacks(field.value, draft.value) : []).map((path) =>
    path.includes('.') ? path : labelOf(path),
  ),
)

function typed(now: Value): void {
  draft.value = now
  if (field.value === undefined || lacks(field.value, now).length > 0) return
  emit('set', given(now))
}
</script>

<template>
  <details v-if="field && !none" class="parameters" :data-parameters="id">
    <summary>
      <span>{{ t('recipes.parameters') }}</span>
      <code>{{ shown }}</code>
      <span v-if="problems.length > 0" class="counted">
        <Icon name="warning" />{{
          t('recipes.problemsIn', { n: problems.length }, problems.length)
        }}
      </span>
    </summary>
    <SchemaForm
      class="form"
      :model-value="draft"
      :field="field"
      :label="t('recipes.parametersOf', { id })"
      :problems="problems"
      @update:model-value="typed"
    />
    <p v-if="lacking.length > 0" class="lacking" role="status">
      {{ t('recipes.lacking', { fields: lacking.join(', ') }) }}
    </p>
  </details>
  <p v-else class="parameters plain" :data-parameters="id">
    <span>{{ t('recipes.parameters') }}</span>
    <span v-if="none">{{ t('recipes.noParameters') }}</span>
    <code v-else>{{ shown }}</code>
  </p>
  <ProblemList v-if="!(field && !none)" :problems="problems.map(({ message }) => message)" />
</template>

<style scoped>
.parameters {
  min-inline-size: 0;
}

summary,
.plain {
  display: flex;
  gap: var(--space-2);
  align-items: baseline;
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

summary {
  cursor: pointer;
}

.plain {
  margin: 0;
}

summary code,
.plain code {
  overflow: hidden;
  color: var(--text);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.parameters[open] > :not(summary) {
  margin-block-start: var(--space-2);
}

.form {
  max-inline-size: 32rem;
}

.counted {
  display: inline-flex;
  gap: var(--space-1);
  align-items: center;
  color: var(--warning);
}

.lacking {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--font-size-small);
}
</style>
