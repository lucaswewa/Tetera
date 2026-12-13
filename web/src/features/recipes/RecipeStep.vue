<script setup lang="ts">
// A step of the open recipe (P4.09a′): its place, its id, renamed, and its node; each of its node's
// inputs with what feeds it, or why nothing can, marked, chosen from what may (P4.09a″); its
// version; and its parameters, by a form. Moved up and down by its buttons, or by Alt and an arrow
// anywhere in it, and removed.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import Field from '../../ui/Field.vue'
import Icon from '../../ui/Icon.vue'
import IconButton from '../../ui/IconButton.vue'
import Select, { type Option } from '../../ui/Select.vue'
import PartName from './PartName.vue'
import type { StepProblems } from './check'
import type { Entry, Source } from './ports'
import type { Step, Unfed } from './recipe'
import ProblemList from './ProblemList.vue'
import SourceChooser from './SourceChooser.vue'
import StepParameters from './StepParameters.vue'

const props = defineProps<{
  step: Step
  /** Its place in the list, from 0, of `count`. */
  at: number
  count: number
  /** Its node's entry in the catalogue, if it has one. */
  entry: Entry | undefined
  /** Why each of its inputs is unfed, by its name, if it is. */
  unfed: ReadonlyMap<string, Unfed>
  /** What may feed each of its inputs, by its name. */
  sources: ReadonlyMap<string, readonly Source[]>
  /** The versions of its node the catalogue has. */
  versions: readonly number[]
  /** Whether another step, or an input, has `id`. */
  taken: (id: string) => boolean
  /** The check's problems with it. */
  problems: StepProblems
}>()
const emit = defineEmits<{
  rename: [id: string]
  move: [by: -1 | 1]
  remove: []
  feed: [port: string, reference: string | undefined]
  version: [version: number | undefined]
  params: [params: unknown]
}>()
const { t } = useI18n()

/** The latest, as a choice: no version is a word. */
const LATEST = 'latest'
const versionOptions = computed<Option[]>(() => {
  const all = [...props.versions].sort((a, b) => a - b)
  const now = props.step.version
  const missing =
    now !== undefined && now !== null && !all.includes(now)
      ? [{ value: String(now), label: t('recipes.versionMissing', { version: now }) }]
      : []
  return [
    { value: LATEST, label: t('recipes.latest', { version: all.at(-1) ?? '' }) },
    ...missing,
    ...all.map((one) => ({ value: String(one), label: String(one) })),
  ]
})
const version = computed({
  get: () =>
    props.step.version === undefined || props.step.version === null
      ? LATEST
      : String(props.step.version),
  set: (now: string) => emit('version', now === LATEST ? undefined : Number(now)),
})

/** Its node's inputs, or those the recipe feeds for a node the catalogue hasn't. */
const ports = computed(() =>
  (props.entry?.inputs.map(({ name }) => name) ?? Object.keys(props.step.inputs)).map((name) => ({
    name,
    source: props.step.inputs[name],
    why: props.unfed.get(name),
  })),
)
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
      <Field v-if="versions.length > 0" class="version" :label="t('recipes.version')">
        <Select v-model="version" :options="versionOptions" />
      </Field>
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
        <dd :data-port="port.name">
          <SourceChooser
            :label="t('recipes.feedOf', { port: port.name, id: step.id })"
            :reference="port.source"
            :sources="sources.get(port.name) ?? []"
            :why="port.why"
            optional
            @feed="emit('feed', port.name, $event)"
          />
          <ProblemList :problems="problems.ports.get(port.name) ?? []" />
        </dd>
      </template>
    </dl>
    <ProblemList :problems="problems.own" />
    <StepParameters
      :id="step.id"
      :params="step.params"
      :entry="entry"
      :problems="problems.parameters"
      @set="emit('params', $event)"
    />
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

dt {
  align-self: center;
}

dd {
  min-inline-size: 0;
  max-inline-size: 24rem;
  margin: 0;
}

.wrong {
  color: var(--warning);
}

.version {
  inline-size: 9rem;
}
</style>
