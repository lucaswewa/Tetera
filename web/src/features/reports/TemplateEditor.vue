<script setup lang="ts">
// The open template edited as a list (P4.10d‴), as a recipe is (P4.09a′): its name, what it makes,
// and its title, with the placeholders a dataset fills said under it; its blocks, one of each kind
// added at the end, moved, removed, and each set by its form. Undo and Redo by their buttons, or
// Ctrl+Z, and Ctrl+Shift+Z or Ctrl+Y, anywhere in it but a text field, which keeps its own. The
// focus follows what is edited: a block moved, the block after one removed, a block added; and the
// heading once what had it is gone. Saved under its name, or as another, and deleted, asking first;
// one of Tetera's own is saved only as another. The server checks it as it is saved (P4.10d″), and
// says why it refuses. *Make on…* makes it of datasets, as it is saved (P4.10d⁗).
import { computed, nextTick, ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import AlertDialog from '../../ui/AlertDialog.vue'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import IconButton from '../../ui/IconButton.vue'
import NameDialog from '../../ui/NameDialog.vue'
import Select from '../../ui/Select.vue'
import TextField from '../../ui/TextField.vue'
import { useTemplateEditor } from './editor'
import { useBlockField, type Listed } from './library'
import TemplateBlock from './TemplateBlock.vue'
import {
  changedBlock,
  KINDS,
  movedBlock,
  nameFault,
  named,
  PLACEHOLDERS,
  summarised,
  titled,
  withBlock,
  withoutBlock,
  type Kind,
  type Template,
} from './template'

const emit = defineEmits<{ make: [template: string] }>()
const props = defineProps<{
  template: Template
  /** Whether it is one of Tetera's own. */
  stock: boolean
  /** The library's templates, as last read. */
  library: readonly Listed[]
}>()
const { t } = useI18n()
const router = useRouter()
const editor = useTemplateEditor()
const field = useBlockField()
const heading = useTemplateRef('heading')
const blocks = useTemplateRef('blocks')
const adding = useTemplateRef('adding')

/** The kind of block *Add* adds. */
const kind = ref<Kind>('heading')
const kinds = computed(() => KINDS.map((value) => ({ value, label: t(`reports.kinds.${value}`) })))

/** Why it can't be saved under its name, if it can't: what would keep *Save as* from it too. */
const unsavable = computed(() => {
  const { name } = props.template
  const others = props.library.filter((one) => one.name === name)
  if (editor.saving) return t('reports.why.saving')
  const fault = nameFault(name)
  if (fault !== undefined) return t(`reports.why.${fault}`)
  if (others.some(({ stock }) => stock)) return t('reports.why.stock')
  if (name !== editor.name && others.length > 0) return t('reports.why.taken')
  if (!editor.unsaved) return t('reports.why.saved')
  return undefined
})
/** Whether it is one of the user's, saved: one that can be deleted. */
const deletable = computed(() => editor.name !== undefined && !props.stock)
/** Why *Make on…* can't, if it can't: a report is made of the template as saved. */
const unmakeable = computed(() => {
  if (editor.name === undefined) return t('reports.why.unmade')
  if (editor.unsaved) return t('reports.why.changed')
  return undefined
})
/** Why the last save or deletion was refused, if it was. */
const refused = ref<string>()
const naming = ref(false)
const deleting = ref(false)

const why = (e: unknown) => (e instanceof Error ? e.message : String(e))

async function save(): Promise<void> {
  refused.value = undefined
  try {
    await editor.save()
  } catch (e) {
    refused.value = t('reports.unsaved', { why: why(e) })
  }
}

/** Saved as `name`, which is refused at the dialog's field if it is wrong, or taken. */
async function saveAs(name: string): Promise<void> {
  const fault = nameFault(name)
  if (fault !== undefined) throw new Error(t(`reports.why.${fault}`))
  if (props.library.some((one) => one.name === name)) throw new Error(t('reports.why.taken'))
  refused.value = undefined
  await editor.save(name)
}

async function erase(): Promise<void> {
  refused.value = undefined
  try {
    await editor.remove()
    await router.push({ name: 'reports' })
  } catch (e) {
    refused.value = t('reports.undeleted', { why: why(e) })
  }
}

const text = (event: Event) => (event.target as HTMLInputElement).value

/** The focus put back where it was, or on the heading if what had it is gone, or disabled. */
async function keepFocus(): Promise<void> {
  const had = document.activeElement as HTMLElement | null
  await nextTick()
  if (had?.isConnected === true && !had.matches(':disabled')) had.focus()
  else heading.value?.focus()
}

/** The focus on the block at `at`: on what is marked `what` in it, else its first field. */
function focusBlock(at: number, what?: string): void {
  const block = blocks.value?.querySelector<HTMLElement>(`[data-block="${at}"]`)
  const one = what === undefined ? undefined : block?.querySelector<HTMLElement>(what)
  const first = block?.querySelector<HTMLElement>('input, textarea, button[role="combobox"]')
  const to = one !== undefined && one !== null && !one.matches(':disabled') ? one : first
  ;(to ?? block?.querySelector<HTMLElement>('button'))?.focus()
}

/** The block at `at` moved, the focus going with it: on the same button, if it still can. */
async function move(at: number, by: -1 | 1): Promise<void> {
  const button = (document.activeElement as HTMLElement | null)?.dataset.move
  editor.edit((one) => movedBlock(one, at, by))
  await nextTick()
  const to = Math.max(0, Math.min(at + by, props.template.blocks.length - 1))
  focusBlock(to, button === undefined ? undefined : `[data-move="${button}"]`)
}

async function remove(at: number): Promise<void> {
  editor.edit((one) => withoutBlock(one, at))
  await nextTick()
  const left = props.template.blocks.length
  if (left > 0) focusBlock(Math.min(at, left - 1))
  else adding.value?.$el.focus()
}

async function add(): Promise<void> {
  editor.edit((one) => withBlock(one, kind.value))
  await nextTick()
  focusBlock(props.template.blocks.length - 1)
}

function undo(): void {
  editor.undo()
  void keepFocus()
}

function redo(): void {
  editor.redo()
  void keepFocus()
}

function shortcut(event: KeyboardEvent): void {
  if (!(event.ctrlKey || event.metaKey) || event.altKey) return
  if ((event.target as HTMLElement).closest('input, textarea')) return
  const key = event.key.toLowerCase()
  if (key === 'z' && !event.shiftKey) undo()
  else if ((key === 'z' && event.shiftKey) || key === 'y') redo()
  else return
  event.preventDefault()
}
</script>

<template>
  <section class="template-editor" aria-labelledby="template-heading" @keydown="shortcut">
    <header>
      <h2 id="template-heading" ref="heading" tabindex="-1">
        {{ template.name || t('reports.untitled') }}
      </h2>
      <div class="history">
        <IconButton
          icon="undo"
          :label="t('reports.undo')"
          :disabled="!editor.canUndo"
          @click="undo"
        />
        <IconButton
          icon="redo"
          :label="t('reports.redo')"
          :disabled="!editor.canRedo"
          @click="redo"
        />
      </div>
    </header>
    <div class="saving">
      <Button
        :label="t('reports.save')"
        kind="primary"
        :disabled="unsavable !== undefined"
        aria-describedby="template-unsavable"
        @click="save"
      />
      <Button :label="t('reports.saveAs')" :disabled="editor.saving" @click="naming = true" />
      <Button
        v-if="deletable"
        :label="t('reports.delete')"
        kind="danger"
        :disabled="editor.saving"
        @click="deleting = true"
      />
      <Button
        icon="start"
        :label="t('reports.makeOn')"
        :disabled="unmakeable !== undefined"
        aria-describedby="template-unmakeable"
        @click="editor.name !== undefined && emit('make', editor.name)"
      />
      <p id="template-unsavable" class="why" role="status">{{ unsavable }}</p>
      <p id="template-unmakeable" class="why">{{ unmakeable }}</p>
    </div>
    <p v-if="refused" class="refused" role="alert">{{ refused }}</p>
    <p v-if="stock" class="note">{{ t('reports.stockNote') }}</p>
    <p class="keys">{{ t('reports.keys') }}</p>
    <div class="about">
      <Field :label="t('reports.name')">
        <TextField
          :model-value="template.name"
          @change="editor.edit((one) => named(one, text($event)))"
        />
      </Field>
      <Field :label="t('reports.summary')">
        <TextField
          :model-value="template.summary"
          @change="editor.edit((one) => summarised(one, text($event)))"
        />
      </Field>
      <Field
        class="title"
        :label="t('reports.title')"
        :hint="t('reports.placeholders', { names: PLACEHOLDERS.join(', ') })"
      >
        <TextField
          :model-value="template.title"
          @change="editor.edit((one) => titled(one, text($event)))"
        />
      </Field>
    </div>
    <section class="blocks" :aria-label="t('reports.blocks')">
      <h3>{{ t('reports.blocks') }}</h3>
      <p class="note">{{ t('reports.blocksNote') }}</p>
      <p v-if="template.blocks.length === 0" class="none">{{ t('reports.noBlocks') }}</p>
      <ol v-else ref="blocks">
        <TemplateBlock
          v-for="(block, at) in template.blocks"
          :key="at"
          :block="block"
          :at="at"
          :count="template.blocks.length"
          :field="field"
          @move="move(at, $event)"
          @remove="remove(at)"
          @change="(now) => editor.edit((one) => changedBlock(one, at, now))"
        />
      </ol>
      <div class="add">
        <Field :label="t('reports.kind')">
          <Select v-model="kind" :options="kinds" />
        </Field>
        <Button ref="adding" icon="add" :label="t('reports.addBlock')" @click="add" />
      </div>
    </section>
    <NameDialog
      v-model:open="naming"
      data-field="save-as"
      :title="t('reports.saveAsDialog.title')"
      :description="t('reports.saveAsDialog.description')"
      :label="t('reports.name')"
      :action="t('reports.save')"
      :from="template.name"
      :give="saveAs"
    />
    <AlertDialog
      v-model:open="deleting"
      :title="t('reports.deleteDialog.title', { name: editor.name })"
      :description="t('reports.deleteDialog.description')"
      :confirm="t('reports.delete')"
      danger
      @confirm="erase"
    />
  </section>
</template>

<style scoped>
.template-editor,
.blocks,
ol {
  display: grid;
  gap: var(--space-3);
}

.template-editor {
  gap: var(--space-4);
  max-inline-size: 56rem;
}

header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

h2 {
  margin: 0;
  font-size: var(--font-size-title);
  overflow-wrap: anywhere;
}

h3 {
  margin: 0;
  font-size: var(--font-size-body);
}

.history {
  display: flex;
  gap: var(--space-1);
}

.saving {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
}

.why {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.refused {
  margin: 0;
  color: var(--danger);
}

.note,
.keys,
.none {
  margin: 0;
  color: var(--text-muted);
}

.keys {
  font-size: var(--font-size-small);
}

.about {
  display: grid;
  grid-template-columns: minmax(12rem, 1fr) minmax(16rem, 2fr);
  gap: var(--space-3);
}

.title {
  grid-column: 1 / -1;
}

ol {
  margin: 0;
  padding: 0;
  list-style: none;
}

.add {
  display: flex;
  align-items: flex-end;
  gap: var(--space-2);
}
</style>
