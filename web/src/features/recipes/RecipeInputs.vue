<script setup lang="ts">
// The open recipe's inputs (P4.09a′), each with its name and type: added, renamed, retyped and
// removed, each an edit of the recipe. What used one removed is left unfed, and marked at its step.
import { computed, nextTick, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import IconButton from '../../ui/IconButton.vue'
import { useEditor } from './editor'
import { stableKeys } from './keys'
import PartName from './PartName.vue'
import PortTypeChooser from './PortTypeChooser.vue'
import ProblemList from './ProblemList.vue'
import { freeId, renamedInput, withInput, withoutInput, type PortType, type Recipe } from './recipe'

const props = defineProps<{
  recipe: Recipe
  /** The check's problems, by input. */
  problems: ReadonlyMap<string, readonly string[]>
}>()
const { t } = useI18n()
const editor = useEditor()
const list = useTemplateRef('list')
const keys = stableKeys()

const inputs = computed(() => Object.entries(props.recipe.inputs))
/** Whether an input or a step other than `mine` has `name`. */
const taken = (mine: string) => (name: string) =>
  name !== mine && (name in props.recipe.inputs || props.recipe.nodes.some(({ id }) => id === name))

async function add(): Promise<void> {
  const name = freeId(props.recipe, 'input')
  editor.edit((r) => withInput(r, name, { kind: 'image', channels: 3, sample: 'u16' }))
  await nextTick()
  list.value?.querySelector<HTMLInputElement>(`[data-input="${name}"] input`)?.focus()
}

const retyped = (name: string, type: PortType) => editor.edit((r) => withInput(r, name, type))

function rename(from: string, to: string): void {
  keys.renamed(from, to)
  editor.edit((r) => renamedInput(r, from, to))
}
</script>

<template>
  <section class="recipe-inputs" :aria-label="t('recipes.inputs')">
    <h3>{{ t('recipes.inputs') }}</h3>
    <p v-if="inputs.length === 0" class="none">{{ t('recipes.noInputs') }}</p>
    <ul v-else ref="list">
      <li v-for="[name, type] in inputs" :key="keys.of(name)" :data-input="name">
        <PartName
          :name="name"
          :label="t('recipes.inputName')"
          :taken="taken(name)"
          @rename="rename(name, $event)"
        />
        <PortTypeChooser
          :name="name"
          :model-value="type"
          @update:model-value="retyped(name, $event)"
        />
        <IconButton
          icon="remove"
          :label="t('recipes.removeInput', { name })"
          @click="editor.edit((r) => withoutInput(r, name))"
        />
        <ProblemList class="full" :problems="problems.get(name) ?? []" />
      </li>
    </ul>
    <Button class="add" icon="add" :label="t('recipes.addInput')" @click="add" />
  </section>
</template>

<style scoped>
.recipe-inputs,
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
  gap: var(--space-2);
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

.add {
  justify-self: start;
}
</style>
