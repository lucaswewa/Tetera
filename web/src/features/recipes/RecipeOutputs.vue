<script setup lang="ts">
// The open recipe's outputs (P4.09a′), each with what feeds it, or why nothing can, marked:
// renamed and removed; each chosen from the steps' outputs, and one added from the last of them
// (P4.09a″).
import { computed, nextTick, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import IconButton from '../../ui/IconButton.vue'
import { useEditor } from './editor'
import { stableKeys } from './keys'
import PartName from './PartName.vue'
import ProblemList from './ProblemList.vue'
import type { Source } from './ports'
import { renamedOutput, withOutput, withoutOutput, type Recipe, type Unfed } from './recipe'
import SourceChooser from './SourceChooser.vue'

const props = defineProps<{
  recipe: Recipe
  /** Why each output is unfed, by its name, if it is. */
  unfed: ReadonlyMap<string, Unfed>
  /** What may feed an output: the steps' outputs whose types are known. */
  sources: readonly Source[]
  /** The check's problems, by output. */
  problems: ReadonlyMap<string, readonly string[]>
}>()
const { t } = useI18n()
const editor = useEditor()
const keys = stableKeys()
const section = useTemplateRef('section')

const outputs = computed(() =>
  Object.entries(props.recipe.outputs).map(([name, source]) => ({
    name,
    source,
    why: props.unfed.get(name),
  })),
)
const taken = (mine: string) => (name: string) => name !== mine && name in props.recipe.outputs

function rename(from: string, to: string): void {
  keys.renamed(from, to)
  editor.edit((r) => renamedOutput(r, from, to))
}

/** An output from the last step's output that may be one, its name free, the focus in it. */
async function add(): Promise<void> {
  // The button waits for a source.
  const from = props.sources.at(-1)!
  let name = 'output'
  for (let n = 2; name in props.recipe.outputs; n++) name = `output_${n}`
  editor.edit((r) => withOutput(r, name, from.reference))
  await nextTick()
  section.value
    ?.querySelector<HTMLInputElement>(`[data-output="${CSS.escape(name)}"] input`)
    ?.focus()
}
</script>

<template>
  <section ref="section" class="recipe-outputs" :aria-label="t('recipes.outputs')">
    <h3>{{ t('recipes.outputs') }}</h3>
    <p v-if="outputs.length === 0" class="none">{{ t('recipes.noOutputs') }}</p>
    <ul v-else>
      <li v-for="output in outputs" :key="keys.of(output.name)" :data-output="output.name">
        <PartName
          :name="output.name"
          :label="t('recipes.outputName')"
          :taken="taken(output.name)"
          @rename="rename(output.name, $event)"
        />
        <SourceChooser
          class="from"
          :label="t('recipes.outputFrom', { name: output.name })"
          :reference="output.source"
          :sources="sources"
          :why="output.why"
          @feed="(now) => editor.edit((r) => withOutput(r, output.name, now!))"
        />
        <IconButton
          icon="remove"
          :label="t('recipes.removeOutput', { name: output.name })"
          @click="editor.edit((r) => withoutOutput(r, output.name))"
        />
        <ProblemList class="full" :problems="problems.get(output.name) ?? []" />
      </li>
    </ul>
    <Button
      class="add"
      icon="add"
      :label="t('recipes.addOutput')"
      :disabled="sources.length === 0"
      @click="add"
    />
  </section>
</template>

<style scoped>
.recipe-outputs,
ul {
  display: grid;
  gap: var(--space-2);
}

ul {
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: var(--space-2) var(--space-3);
}

.full {
  flex-basis: 100%;
}

h3 {
  margin: 0;
  font-size: var(--font-size-body);
}

.none {
  margin: 0;
  color: var(--text-muted);
}

.from {
  flex: 0 1 18rem;
}

.add {
  justify-self: start;
}
</style>
