<script setup lang="ts">
// The objective panel (P4.06c, ADR-0041): the objectives the catalogue lists, each with its
// magnification and numerical aperture, and which is fitted, as the user says: objectives are
// swapped by hand. What it shows is the objective's `current`, which its socket tells whoever
// changes it, here, on another page, or in a workflow. Choosing one writes `fitted`; *None
// fitted* invokes `remove`, as teta-wot takes a property's body of `null` for none. A refusal,
// a hardware job's among them, shows at the field, in the server's words.
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty, useThings } from '../../api/live'
import Field from '../../ui/Field.vue'
import Select from '../../ui/Select.vue'
import { NONE, objectiveChoices, type Objective } from './optics'

const props = withDefaults(
  defineProps<{
    /** Whether a hardware job holds the instrument: the control waits. */
    held?: boolean
  }>(),
  { held: false },
)

/** How often the catalogue is read, ms: it doesn't change while the server runs. */
const CATALOGUE_EVERY = 600_000

const { t } = useI18n()
const api = useApi()
const things = useThings()
const catalogue = useProperty('objective', 'catalogue', CATALOGUE_EVERY)
const current = useProperty('objective', 'current')

const listed = computed(() => catalogue.state.value?.value as Objective[] | undefined)
/** The objective fitted, null for none; undefined until it is known. */
const fitted = computed(() => {
  const state = current.state.value
  return state?.known === true ? (state.value as Objective | null) : undefined
})

const options = computed(() =>
  objectiveChoices(listed.value ?? []).map(({ value, objective }) => ({
    value,
    label:
      objective === undefined
        ? t('objective.none')
        : t('objective.option', {
            name: objective.name,
            magnification: objective.magnification,
            na: objective.numerical_aperture,
          }),
  })),
)

/** What the objective fitted is, or that the camera sees nothing without one. */
const about = computed(() => {
  const now = fitted.value
  if (now === undefined) return undefined
  if (now === null) return t('objective.aboutNone')
  return t('objective.about', { model: now.model, distance: now.working_distance_mm })
})

/** Why `remove` was refused, the last time it was. */
const removeRefused = ref<string>()
const refusal = computed(
  () => removeRefused.value ?? things.thing('objective')?.properties.fitted?.refusal,
)

/** Says which is fitted: by its name, or none. */
async function choose(value: string): Promise<void> {
  removeRefused.value = undefined
  await things.load()
  const objective = things.thing('objective')
  if (value !== NONE) {
    await objective?.write('fitted', value)
    return
  }
  try {
    await act(api, '/objective/remove', null)
  } catch (e) {
    removeRefused.value = e instanceof Error ? e.message : String(e)
  }
}
</script>

<template>
  <section class="objective" :aria-label="t('objective.title')" data-panel="objective">
    <h2>{{ t('objective.title') }}</h2>
    <p v-if="listed === undefined || fitted === undefined" class="waiting">
      {{ t('objective.waiting') }}
    </p>
    <template v-else>
      <Field
        data-field="fitted"
        :label="t('objective.fitted')"
        :hint="t('objective.hint')"
        :error="refusal"
      >
        <Select
          :model-value="fitted?.name ?? NONE"
          :options="options"
          :disabled="props.held"
          @update:model-value="choose"
        />
      </Field>
      <p class="about" data-about>{{ about }}</p>
    </template>
  </section>
</template>

<style scoped>
.objective {
  display: grid;
  gap: var(--space-3);
}

h2 {
  font-size: var(--font-size-title);
}

.waiting,
.about {
  color: var(--text-muted);
}

.about {
  margin: 0;
  font-size: var(--font-size-small);
}
</style>
