<script setup lang="ts">
// The open recipe's outputs (P4.09a′), each with what feeds it, or why nothing can, marked:
// renamed and removed. Chosen and added in P4.09a″.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import Icon from '../../ui/Icon.vue'
import IconButton from '../../ui/IconButton.vue'
import { useEditor } from './editor'
import { stableKeys } from './keys'
import PartName from './PartName.vue'
import { renamedOutput, withoutOutput, type Recipe, type Unfed } from './recipe'

const props = defineProps<{
  recipe: Recipe
  /** Why each output is unfed, by its name, if it is. */
  unfed: ReadonlyMap<string, Unfed>
}>()
const { t } = useI18n()
const editor = useEditor()
const keys = stableKeys()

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
</script>

<template>
  <section class="recipe-outputs" :aria-label="t('recipes.outputs')">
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
        <p class="source" :data-unfed="output.why">
          <template v-if="output.why">
            <Icon name="warning" />
            {{ t(`recipes.unfed.${output.why}`, { source: output.source }) }}
          </template>
          <template v-else>{{ t('recipes.from', { source: output.source }) }}</template>
        </p>
        <IconButton
          icon="remove"
          :label="t('recipes.removeOutput', { name: output.name })"
          @click="editor.edit((r) => withoutOutput(r, output.name))"
        />
      </li>
    </ul>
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

h3 {
  margin: 0;
  font-size: var(--font-size-body);
}

.none,
.source {
  margin: 0;
}

.none {
  color: var(--text-muted);
}

.source {
  flex: 1 1 12rem;
  align-self: center;
  overflow-wrap: anywhere;
}

[data-unfed] {
  color: var(--warning);
}
</style>
