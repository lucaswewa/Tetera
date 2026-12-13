<script setup lang="ts">
// A step of the open recipe (P4.09a′): its place, its id, renamed, and its node; each of its node's
// inputs with what feeds it, or why nothing can, marked; its parameters as they are. Moved up and
// down by its buttons, or by Alt and an arrow anywhere in it, and removed.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import Icon from '../../ui/Icon.vue'
import IconButton from '../../ui/IconButton.vue'
import PartName from './PartName.vue'
import type { Entry } from './ports'
import type { Step, Unfed } from './recipe'

const props = defineProps<{
  step: Step
  /** Its place in the list, from 0, of `count`. */
  at: number
  count: number
  /** Its node's entry in the catalogue, if it has one. */
  entry: Entry | undefined
  /** Why each of its inputs is unfed, by its name, if it is. */
  unfed: ReadonlyMap<string, Unfed>
  /** Whether another step, or an input, has `id`. */
  taken: (id: string) => boolean
}>()
const emit = defineEmits<{ rename: [id: string]; move: [by: -1 | 1]; remove: [] }>()
const { t } = useI18n()

/** Its node's inputs, or those the recipe feeds for a node the catalogue hasn't. */
const ports = computed(() =>
  (props.entry?.inputs.map(({ name }) => name) ?? Object.keys(props.step.inputs)).map((name) => ({
    name,
    source: props.step.inputs[name],
    why: props.unfed.get(name),
  })),
)
const params = computed(() => JSON.stringify(props.step.params))
</script>

<template>
  <li
    class="step"
    :data-step="step.id"
    :aria-label="t('recipes.stepOf', { n: at + 1, id: step.id })"
    @keydown.alt.up.prevent="emit('move', -1)"
    @keydown.alt.down.prevent="emit('move', 1)"
  >
    <div class="head">
      <span class="at" aria-hidden="true">{{ at + 1 }}</span>
      <PartName
        :name="step.id"
        :label="t('recipes.id')"
        :taken="taken"
        @rename="emit('rename', $event)"
      />
      <p class="node">
        <code>{{ step.node }}</code>
        <span v-if="entry" class="summary">{{ entry.summary }}</span>
        <span v-else class="wrong"><Icon name="warning" /> {{ t('recipes.notANode') }}</span>
      </p>
      <div class="moves">
        <IconButton
          icon="up"
          :label="t('recipes.moveUp', { id: step.id })"
          :disabled="at === 0"
          @click="emit('move', -1)"
        />
        <IconButton
          icon="down"
          :label="t('recipes.moveDown', { id: step.id })"
          :disabled="at === count - 1"
          @click="emit('move', 1)"
        />
        <IconButton
          icon="remove"
          :label="t('recipes.removeStep', { id: step.id })"
          @click="emit('remove')"
        />
      </div>
    </div>
    <dl v-if="ports.length > 0" class="ports">
      <template v-for="port in ports" :key="port.name">
        <dt>
          <code>{{ port.name }}</code>
        </dt>
        <dd :data-port="port.name" :data-unfed="port.why">
          <template v-if="port.why">
            <Icon name="warning" />
            {{ t(`recipes.unfed.${port.why}`, { source: port.source }) }}
          </template>
          <template v-else>{{ t('recipes.from', { source: port.source }) }}</template>
        </dd>
      </template>
    </dl>
    <p v-if="params !== '{}'" class="params">
      <span>{{ t('recipes.parameters') }}</span> <code>{{ params }}</code>
    </p>
  </li>
</template>

<style scoped>
.step {
  display: grid;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--line-hairline);
  border-radius: var(--radius-control);
  background: var(--surface-raised);
}

.step:focus-within {
  border-color: var(--accent-text);
}

.head {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: var(--space-2) var(--space-3);
}

.at {
  align-self: center;
  min-inline-size: 2ch;
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}

.node {
  display: grid;
  flex: 1 1 12rem;
  gap: var(--space-1);
  margin: 0;
}

.summary {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.moves {
  display: flex;
  gap: var(--space-1);
}

.ports {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: var(--space-1) var(--space-3);
  margin: 0;
}

dd {
  margin: 0;
  overflow-wrap: anywhere;
}

[data-unfed],
.wrong {
  color: var(--warning);
}

.params {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--font-size-small);
  overflow-wrap: anywhere;
}
</style>
