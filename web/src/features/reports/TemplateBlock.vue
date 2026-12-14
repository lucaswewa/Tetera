<script setup lang="ts">
// A block of the open template (P4.10d‴): its place, its kind and what it shows; set by a form from
// the server's own schema of its kind (P4.07c), as a step's parameters are (P4.09a″); moved up and
// down by its buttons, or by Alt and an arrow anywhere in it, and removed. What is typed in a line
// of text is the form's own until the line is left, or the block moved, so that a word is one edit
// to undo, not a letter; what is chosen, switched or committed is an edit at once. What the form
// lacks isn't an edit, and it says so.
import { computed, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import IconButton from '../../ui/IconButton.vue'
import {
  given,
  initial,
  isValues,
  labelOf,
  lacks,
  type Field,
  type Value,
} from '../../ui/schema/schema'
import SchemaForm from '../../ui/schema/SchemaForm.vue'
import type { BlockField } from './library'
import type { Block } from './template'

const props = defineProps<{
  block: Block
  /** Its place in the list, from 0, of `count`. */
  at: number
  count: number
  /** The form of a block; none until the server's description is read. */
  field: BlockField | undefined
}>()
const emit = defineEmits<{ move: [by: -1 | 1]; remove: []; change: [block: Block] }>()
const { t } = useI18n()

/** Its kind's form: its fields, the kind not among them. */
const form = computed<Field | undefined>(() => {
  const variant = props.field?.variants.find(({ value }) => value === props.block.kind)
  if (variant === undefined) return undefined
  return { kind: 'object', fields: variant.fields, label: '', hint: undefined, start: undefined }
})

/** The form's value: what its fields start with, and over it what the block has. */
function draftOf(block: Block): Value {
  const start = form.value ? initial(form.value) : {}
  const rest = Object.fromEntries(Object.entries(block).filter(([key]) => key !== 'kind'))
  return isValues(start) ? { ...start, ...(rest as Record<string, Value>) } : (rest as Value)
}
const draft = shallowRef<Value>(draftOf(props.block))
watch([() => props.block, form], ([block]) => (draft.value = draftOf(block)))
/** Whether what was typed waits for its line to be left. */
let held = false

/** What the form lacks, a field by its label, one inside another by its path. */
const lacking = computed(() =>
  (form.value ? lacks(form.value, draft.value) : []).map((path) =>
    path.includes('.') ? path : labelOf(path),
  ),
)

function commit(): void {
  held = false
  if (form.value === undefined || lacks(form.value, draft.value).length > 0) return
  emit('change', { kind: props.block.kind, ...(given(draft.value) as object) } as Block)
}

function typed(now: Value): void {
  draft.value = now
  // A number is told as it is committed; a line of text, as each letter is typed.
  const line = 'input[type="text"]:not([role="spinbutton"]), textarea'
  const typing = document.activeElement?.matches(line) === true
  if (typing) held = true
  else commit()
}

/** A line left: what was typed in it is an edit. */
function left(): void {
  if (held) commit()
}

/** Moved or removed, what was typed in it first an edit, as the block under it changes. */
function then(what: () => void): void {
  left()
  what()
}

const kindName = computed(() => t(`reports.kinds.${props.block.kind}`))
</script>

<template>
  <li
    class="block"
    :data-block="at"
    :data-kind="block.kind"
    :aria-label="t('reports.blockOf', { n: at + 1, kind: kindName })"
    @focusout="left"
    @keydown.alt.up.prevent="then(() => emit('move', -1))"
    @keydown.alt.down.prevent="then(() => emit('move', 1))"
  >
    <div class="head">
      <span class="at" aria-hidden="true">{{ at + 1 }}</span>
      <div class="what">
        <h4>{{ kindName }}</h4>
        <p class="about">{{ t(`reports.kindsAbout.${block.kind}`) }}</p>
      </div>
      <div class="moves">
        <IconButton
          icon="up"
          :label="t('reports.moveUp', { n: at + 1 })"
          :disabled="at === 0"
          data-move="up"
          @click="then(() => emit('move', -1))"
        />
        <IconButton
          icon="down"
          :label="t('reports.moveDown', { n: at + 1 })"
          :disabled="at === count - 1"
          data-move="down"
          @click="then(() => emit('move', 1))"
        />
        <IconButton
          icon="remove"
          :label="t('reports.removeBlock', { n: at + 1 })"
          data-move="remove"
          @click="then(() => emit('remove'))"
        />
      </div>
    </div>
    <SchemaForm
      v-if="form && form.kind === 'object' && form.fields.length > 0"
      class="form"
      :model-value="draft"
      :field="form"
      :label="t('reports.blockOf', { n: at + 1, kind: kindName })"
      @update:model-value="typed"
    />
    <pre v-else-if="!form" class="raw">{{ JSON.stringify(block) }}</pre>
    <p v-if="lacking.length > 0" class="lacking" role="status">
      {{ t('reports.lacking', { fields: lacking.join(', ') }) }}
    </p>
  </li>
</template>

<style scoped>
.block {
  display: grid;
  gap: var(--space-2);
  padding: var(--space-3);
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-raised);
  background: var(--surface-raised);
}

.head {
  display: flex;
  align-items: flex-start;
  gap: var(--space-2);
}

.at {
  min-inline-size: 1.5rem;
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}

.what {
  flex: 1;
  min-inline-size: 0;
}

h4 {
  margin: 0;
  font-size: var(--font-size-body);
}

.about,
.lacking {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.moves {
  display: flex;
  gap: var(--space-1);
}

.raw {
  margin: 0;
  font-size: var(--font-size-small);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
</style>
