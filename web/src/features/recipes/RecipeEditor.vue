<script setup lang="ts">
// The open recipe edited as a list (P4.09a′, Q39): its name and what it does; its inputs; its
// steps in running order, added from the palette, renamed, moved and removed, each fed from what
// may feed it, of a type it takes, at its version, and set by its parameters' form (P4.09a″); its
// outputs, chosen and added; and the recipe as JSON. What an edit leaves unfed is marked where it
// is. Undo and Redo by their buttons, or Ctrl+Z, and
// Ctrl+Shift+Z or Ctrl+Y, anywhere in it but a text field, which keeps its own. The focus follows
// what is edited: a step moved, the step after one removed, a step added; and the heading once
// what had it is gone. Checked by the server once the edits pause, each problem shown at its place
// (P4.09a‴); saved under its name, or as another, and deleted, asking first. *Save* is disabled,
// with the reason, while the server would refuse it.
import { computed, nextTick, ref, toRef, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import AlertDialog from '../../ui/AlertDialog.vue'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import IconButton from '../../ui/IconButton.vue'
import NameDialog from '../../ui/NameDialog.vue'
import TextField from '../../ui/TextField.vue'
import { placed, useCheck, type StepProblems } from './check'
import { useEditor } from './editor'
import { stableKeys } from './keys'
import { useCatalogue, type Listed } from './library'
import NodePalette from './NodePalette.vue'
import { entryOf, outputSources, sourcesFor, type Source } from './ports'
import {
  fed,
  freeId,
  movedStep,
  nameFault,
  named,
  renamedStep,
  summarised,
  unfed,
  withoutStep,
  withParams,
  withStep,
  withVersion,
  type Recipe,
  type Unfed,
} from './recipe'
import ProblemList from './ProblemList.vue'
import RecipeInputs from './RecipeInputs.vue'
import RecipeJson from './RecipeJson.vue'
import RecipeOutputs from './RecipeOutputs.vue'
import RecipeStep from './RecipeStep.vue'

const props = defineProps<{
  recipe: Recipe
  /** Whether it is one of Tetera's own. */
  stock: boolean
  /** The library's recipes, as last read. */
  library: readonly Listed[]
}>()
const emit = defineEmits<{ run: [recipe: string] }>()
const { t } = useI18n()
const router = useRouter()
const editor = useEditor()
const catalogue = useCatalogue()
const heading = useTemplateRef('heading')
const steps = useTemplateRef('steps')
const adding = useTemplateRef('adding')
const keys = stableKeys()
const palette = ref(false)

/** What is unfed, by step and port, and by output. */
const marks = computed(() => {
  const ports = new Map<string, Map<string, Unfed>>()
  const outputs = new Map<string, Unfed>()
  for (const { place, why } of unfed(props.recipe, catalogue.value ?? [])) {
    if (place.kind === 'output') outputs.set(place.name, why)
    if (place.kind !== 'port') continue
    const of = ports.get(place.node) ?? new Map<string, Unfed>()
    ports.set(place.node, of.set(place.port, why))
  }
  return { ports, outputs }
})
const NONE: ReadonlyMap<string, Unfed> = new Map()

const check = useCheck(toRef(props, 'recipe'))
/** The check's problems, each where it is shown. */
const where = computed(() => placed(check.problems.value, marks.value))
const NO_PROBLEMS: StepProblems = { own: [], ports: new Map(), parameters: [] }

/** Why it can't be saved under its name, if it can't: what the server would refuse first, and what
 * would keep *Save as* from saving too. */
const unsavable = computed(() => {
  const { name } = props.recipe
  const others = props.library.filter((one) => one.name === name)
  if (editor.saving) return t('recipes.why.saving')
  if (check.failed.value !== undefined)
    return t('recipes.why.unchecked', { why: check.failed.value })
  if (!check.checked.value) return t('recipes.why.checking')
  const n = check.problems.value.length
  if (n > 0) return t('recipes.why.problems', { n }, n)
  const fault = nameFault(name)
  if (fault !== undefined) return t(`recipes.why.${fault}`)
  if (others.some(({ stock }) => stock)) return t('recipes.why.stock')
  if (name !== editor.name && others.length > 0) return t('recipes.why.taken')
  if (!editor.unsaved) return t('recipes.why.saved')
  return undefined
})
/** Whether *Save as* waits: for the check, or for what is being saved. */
const waits = computed(
  () =>
    editor.saving ||
    check.failed.value !== undefined ||
    !check.checked.value ||
    check.problems.value.length > 0,
)
/** Whether it is one of the user's, saved: one that can be deleted. */
const deletable = computed(() => editor.name !== undefined && !props.stock)
/** Why *Run on…* can't, if it can't: a run runs the recipe as saved (P4.09b). */
const unrunnable = computed(() => {
  if (editor.name === undefined) return t('runs.why.unsaved')
  if (editor.unsaved) return t('runs.why.changed')
  return undefined
})
/** Why the last save or deletion was refused, if it was. */
const refused = ref<string>()
const naming = ref(false)
const deleting = ref(false)

async function save(): Promise<void> {
  refused.value = undefined
  try {
    await editor.save()
  } catch (e) {
    refused.value = t('recipes.unsaved', { why: e instanceof Error ? e.message : String(e) })
  }
}

/** Saved as `name`, which is refused at the dialog's field if it is wrong, or taken. */
async function saveAs(name: string): Promise<void> {
  const fault = nameFault(name)
  if (fault !== undefined) throw new Error(t(`recipes.why.${fault}`))
  if (props.library.some((one) => one.name === name)) throw new Error(t('recipes.why.taken'))
  refused.value = undefined
  await editor.save(name)
}

async function erase(): Promise<void> {
  refused.value = undefined
  try {
    await editor.remove()
    await router.push({ name: 'workspace' })
  } catch (e) {
    refused.value = t('recipes.undeleted', { why: e instanceof Error ? e.message : String(e) })
  }
}

/** What may feed each step's inputs, by step and port: P4.09a's filter. */
const sources = computed(() => {
  const all = catalogue.value ?? []
  return new Map(
    props.recipe.nodes.map((step) => [
      step.id,
      new Map(
        (entryOf(all, step)?.inputs ?? []).map(({ name }) => [
          name,
          sourcesFor(props.recipe, all, step.id, name),
        ]),
      ),
    ]),
  )
})
const NO_SOURCES: ReadonlyMap<string, readonly Source[]> = new Map()
const outputs = computed(() => outputSources(props.recipe, catalogue.value ?? []))

/** The versions the catalogue has of `node`. */
const versionsOf = (node: string) =>
  (catalogue.value ?? []).filter(({ id }) => id === node).map(({ version }) => version)

/** Whether a step other than `mine`, or an input, has `id`. */
const taken = (mine: string) => (id: string) =>
  id !== mine && (id in props.recipe.inputs || props.recipe.nodes.some((one) => one.id === id))

const text = (event: Event) => (event.target as HTMLInputElement).value

/** The focus put back where it was, or on the heading if what had it is gone, or disabled. */
async function keepFocus(): Promise<void> {
  const had = document.activeElement as HTMLElement | null
  await nextTick()
  if (had?.isConnected === true && !had.matches(':disabled')) had.focus()
  else heading.value?.focus()
}

const focusStep = (id: string) =>
  steps.value?.querySelector<HTMLElement>(`[data-step="${CSS.escape(id)}"] input`)?.focus()

function rename(from: string, to: string): void {
  keys.renamed(from, to)
  editor.edit((r) => renamedStep(r, from, to))
}

function move(id: string, by: -1 | 1): void {
  editor.edit((r) => movedStep(r, id, by))
  void keepFocus()
}

async function remove(at: number): Promise<void> {
  const id = props.recipe.nodes[at]!.id
  editor.edit((r) => withoutStep(r, id))
  await nextTick()
  const next = props.recipe.nodes[Math.min(at, props.recipe.nodes.length - 1)]
  if (next) focusStep(next.id)
  else adding.value?.$el.focus()
}

async function openPalette(): Promise<void> {
  palette.value = true
  await nextTick()
  steps.value?.parentElement?.querySelector<HTMLElement>('.palette input')?.focus()
}

async function add(node: string): Promise<void> {
  const id = freeId(props.recipe, node)
  editor.edit((r) => withStep(r, node))
  palette.value = false
  await nextTick()
  focusStep(id)
}

async function closePalette(): Promise<void> {
  palette.value = false
  await nextTick()
  adding.value?.$el.focus()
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
  <section class="recipe-editor" aria-labelledby="recipe-heading" @keydown="shortcut">
    <header>
      <h2 id="recipe-heading" ref="heading" tabindex="-1">
        {{ recipe.name || t('recipes.untitled') }}
      </h2>
      <div class="history">
        <IconButton
          icon="undo"
          :label="t('recipes.undo')"
          :disabled="!editor.canUndo"
          @click="undo"
        />
        <IconButton
          icon="redo"
          :label="t('recipes.redo')"
          :disabled="!editor.canRedo"
          @click="redo"
        />
      </div>
    </header>
    <div class="saving">
      <Button
        :label="t('recipes.save')"
        kind="primary"
        :disabled="unsavable !== undefined"
        aria-describedby="recipe-unsavable"
        @click="save"
      />
      <Button :label="t('recipes.saveAs')" :disabled="waits" @click="naming = true" />
      <Button
        v-if="deletable"
        :label="t('recipes.delete')"
        kind="danger"
        :disabled="editor.saving"
        @click="deleting = true"
      />
      <Button
        icon="start"
        :label="t('runs.runOn')"
        :disabled="unrunnable !== undefined"
        aria-describedby="recipe-unrunnable"
        @click="editor.name !== undefined && emit('run', editor.name)"
      />
      <p id="recipe-unsavable" class="why" role="status">{{ unsavable }}</p>
      <p id="recipe-unrunnable" class="why">{{ unrunnable }}</p>
    </div>
    <p v-if="refused" class="refused" role="alert">{{ refused }}</p>
    <p v-if="stock" class="note">{{ t('recipes.stockNote') }}</p>
    <p class="keys">{{ t('recipes.keys') }}</p>
    <div class="about">
      <Field :label="t('recipes.name')">
        <TextField
          :model-value="recipe.name"
          @change="editor.edit((r) => named(r, text($event)))"
        />
      </Field>
      <Field :label="t('recipes.summary')">
        <TextField
          :model-value="recipe.summary ?? ''"
          @change="editor.edit((r) => summarised(r, text($event)))"
        />
      </Field>
    </div>
    <ProblemList class="recipe-problems" :problems="where.recipe" />
    <RecipeInputs :recipe="recipe" :problems="where.inputs" />
    <section class="steps" :aria-label="t('recipes.steps')">
      <h3>{{ t('recipes.steps') }}</h3>
      <p v-if="recipe.nodes.length === 0" class="none">{{ t('recipes.noSteps') }}</p>
      <ol v-else ref="steps">
        <RecipeStep
          v-for="(step, at) in recipe.nodes"
          :key="keys.of(step.id)"
          :step="step"
          :at="at"
          :count="recipe.nodes.length"
          :entry="entryOf(catalogue ?? [], step)"
          :unfed="marks.ports.get(step.id) ?? NONE"
          :sources="sources.get(step.id) ?? NO_SOURCES"
          :versions="versionsOf(step.node)"
          :taken="taken(step.id)"
          :problems="where.steps.get(step.id) ?? NO_PROBLEMS"
          @rename="rename(step.id, $event)"
          @move="move(step.id, $event)"
          @remove="remove(at)"
          @feed="(port, from) => editor.edit((r) => fed(r, step.id, port, from))"
          @version="(version) => editor.edit((r) => withVersion(r, step.id, version))"
          @params="(params) => editor.edit((r) => withParams(r, step.id, params))"
        />
      </ol>
      <NodePalette
        v-if="palette"
        :catalogue="catalogue ?? []"
        @choose="add"
        @close="closePalette"
      />
      <Button
        v-else
        ref="adding"
        class="add"
        icon="add"
        :label="t('recipes.addStep')"
        :disabled="catalogue === undefined"
        @click="openPalette"
      />
    </section>
    <RecipeOutputs
      :recipe="recipe"
      :unfed="marks.outputs"
      :sources="outputs"
      :problems="where.outputs"
    />
    <RecipeJson :recipe="recipe" />
    <NameDialog
      v-model:open="naming"
      data-field="save-as"
      :title="t('recipes.saveAsDialog.title')"
      :description="t('recipes.saveAsDialog.description')"
      :label="t('recipes.name')"
      :action="t('recipes.save')"
      :from="recipe.name"
      :give="saveAs"
    />
    <AlertDialog
      v-model:open="deleting"
      :title="t('recipes.deleteDialog.title', { name: editor.name })"
      :description="t('recipes.deleteDialog.description')"
      :confirm="t('recipes.delete')"
      danger
      @confirm="erase"
    />
  </section>
</template>

<style scoped>
.recipe-editor,
.steps,
ol {
  display: grid;
  gap: var(--space-3);
}

.recipe-editor {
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

ol {
  margin: 0;
  padding: 0;
  list-style: none;
}

.add {
  justify-self: start;
}
</style>
