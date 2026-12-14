<script setup lang="ts">
// An objective's calibration versions (P4.11b): the one in use, with its parts; and the others,
// the newest first, one to choose, which the preview and datasets take from their next frame.
// The versions are read, not observed: read again after a choice, as the wizard reads them after
// each step's job. A choice waits while a step runs.
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty, useThings } from '../../api/live'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import Select from '../../ui/Select.vue'
import { stamp } from '../../ui/time'
import { partsOf, said, versionsOf, type CalibrationSet } from './wizard'

/** The objective, its set in use, null for none; and whether a step runs. */
const props = defineProps<{ objective: string; current: CalibrationSet | null; busy: boolean }>()
const { t } = useI18n()
const api = useApi()
const things = useThings()
const read = useProperty('calibration', 'sets', 60_000)

const versions = computed(() =>
  versionsOf((read.state.value?.value as CalibrationSet[] | undefined) ?? [], props.objective),
)
/** The version picked, as its number's text. */
const picked = ref<string>()
const choosing = ref(false)
const refused = ref<string>()

watch(
  () => props.current?.version,
  (now) => {
    picked.value = now === undefined ? undefined : String(now)
  },
  { immediate: true },
)

/** The words for `set`'s parts. */
const parts = (set: CalibrationSet) => {
  const names = partsOf(set).map((part) => t(`calibration.part.${part}`))
  return names.length === 0 ? t('calibration.versions.nothing') : names.join(', ')
}
const options = computed(() =>
  versions.value.map((set) => ({
    value: String(set.version),
    label: t('calibration.versions.option', {
      version: set.version,
      time: stamp(new Date(set.created)),
      parts: parts(set),
    }),
  })),
)

async function choose(): Promise<void> {
  const version = Number(picked.value)
  choosing.value = true
  refused.value = undefined
  try {
    await act(api, '/calibration/choose', { objective: props.objective, version })
    const calibration = things.thing('calibration')
    await Promise.all([
      calibration?.read('current'),
      calibration?.read('steps'),
      calibration?.read('sets'),
    ])
  } catch (e) {
    refused.value = said(e)
  } finally {
    choosing.value = false
  }
}
</script>

<template>
  <section class="versions" aria-labelledby="calibration-versions" data-versions>
    <h3 id="calibration-versions">{{ t('calibration.versions.title') }}</h3>
    <p v-if="current" class="in-use" data-in-use>
      {{
        t('calibration.versions.current', {
          version: current.version,
          time: stamp(new Date(current.created)),
          parts: parts(current),
        })
      }}
    </p>
    <p v-else class="in-use">{{ t('calibration.versions.none') }}</p>
    <form v-if="versions.length > 1" class="choose" @submit.prevent="choose">
      <Field data-field="version" :label="t('calibration.versions.version')">
        <Select v-model="picked" :options="options" :disabled="busy || choosing" />
      </Field>
      <Button
        type="submit"
        :label="t('calibration.versions.use')"
        :disabled="busy || choosing || picked === undefined || picked === String(current?.version)"
      />
    </form>
    <p v-if="refused !== undefined" class="refused" role="alert">
      {{ t('calibration.refused', { why: refused }) }}
    </p>
  </section>
</template>

<style scoped>
.versions {
  display: grid;
  gap: var(--space-3);
}

h3 {
  font-size: var(--font-size-title);
}

p {
  margin: 0;
}

.in-use {
  color: var(--text-muted);
}

.choose {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: end;
}

.refused {
  color: var(--danger);
}
</style>
