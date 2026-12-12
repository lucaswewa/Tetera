<script setup lang="ts">
// The autofocus panel (P4.07b′): the measure of sharpness and how far to search, then autofocus, a
// hardware job, which leaves the stage at the focus, or where it started if it finds none. The
// server tells both what runs, in `jobs.active`, and what was last found, in `autofocus.last`,
// whoever asked: this page, another, or a workflow. One that fails otherwise is a notice, as any
// job is.
import { computed, ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty } from '../../api/live'
import type { components } from '../../api/schema'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import { useKeptFocus } from '../../ui/focus'
import { useNotices } from '../../ui/notices'
import NumberField from '../../ui/NumberField.vue'
import Select from '../../ui/Select.vue'
import type { Autofocus } from './curve'
import FocusCurve from './FocusCurve.vue'
import { MEASURES, REACH, useFocusSettings } from './store'

type Job = components['schemas']['jobs_active_value'][number]
type Options = NonNullable<components['schemas']['autofocus_autofocus_input']['options']>

/** `held`: whether a hardware job holds the instrument, this one's too: the controls wait. */
const props = defineProps<{ held: boolean }>()
const { t } = useI18n()
const api = useApi()
const notices = useNotices()
const settings = useFocusSettings()
const active = useProperty('jobs', 'active')
const last = useProperty('autofocus', 'last')
const objective = useProperty('objective', 'current')

const result = computed(() => last.state.value?.value as Autofocus | null | undefined)
/** The autofocus that runs, or waits its turn. */
const job = computed(() =>
  (active.state.value?.value as Job[] | undefined)?.find((j) => j.name === 'autofocus'),
)

const unsettled = ref(false)
const asking = ref(false)
const cancelled = ref<string>()
/** Why the last one asked for was refused. */
const refused = ref<string>()
const waits = computed(() => props.held || asking.value || job.value !== undefined)

const measures = computed(() =>
  MEASURES.map((value) => ({ value, label: t(`autofocus.measures.${value}`) })),
)

/** The range in µm, once a search with the objective fitted has told its depth of field. */
const hint = computed(() => {
  const known = result.value
  const fitted = objective.state.value?.value as { name: string } | null | undefined
  if (!known || known.objective !== fitted?.name) return t('autofocus.rangeHint', { ...REACH })
  const reach = (settings.range * known.focus.depth_of_field).toFixed(1)
  return t('autofocus.rangeIs', { reach, objective: known.objective })
})

const found = computed(() => {
  const now = result.value
  if (!now) return undefined
  const { z, why_not: why, start } = now.focus
  if (typeof z !== 'number') return t('autofocus.none', { why, start: start.toFixed(1) })
  const moved = Math.abs(z - start).toFixed(1)
  const way = moved === '0.0' ? 'same' : z < start ? 'below' : 'above'
  const where = t(`autofocus.${way}`, { moved })
  return t('autofocus.found', { z: z.toFixed(1), where, objective: now.objective })
})

async function start(): Promise<void> {
  refused.value = undefined
  asking.value = true
  try {
    // The rest of the search's options are the server's defaults.
    const options = { range: settings.range } as Options
    await act(api, '/autofocus/autofocus', { measure: settings.measure, options })
  } catch (e) {
    refused.value = e instanceof Error ? e.message : String(e)
  } finally {
    asking.value = false
  }
}

async function cancel(id: string): Promise<void> {
  cancelled.value = id
  try {
    await act(api, '/jobs/cancel', { id })
  } catch (e) {
    cancelled.value = undefined
    notices.refused(e)
  }
}

const panel = useTemplateRef('panel')
useKeptFocus(panel, [waits, () => job.value?.id])
</script>

<template>
  <section
    ref="panel"
    class="autofocus"
    tabindex="-1"
    :aria-label="t('autofocus.title')"
    data-panel="autofocus"
  >
    <h2>{{ t('autofocus.title') }}</h2>
    <Field data-field="measure" :label="t('autofocus.measure')">
      <Select v-model="settings.measure" :options="measures" :disabled="waits" />
    </Field>
    <Field data-field="range" :label="t('autofocus.range')" :hint="hint">
      <NumberField
        v-model="settings.range"
        :min="REACH.min"
        :max="REACH.max"
        :disabled="waits"
        @refused="unsettled = true"
        @settled="unsettled = false"
      />
    </Field>
    <div class="buttons">
      <Button
        kind="primary"
        :label="t('autofocus.start')"
        :disabled="waits || unsettled"
        @click="start"
      />
      <Button
        v-if="job"
        :label="t(cancelled === job.id ? 'autofocus.cancelling' : 'autofocus.cancel')"
        @click="cancel(job.id)"
      />
    </div>
    <p v-if="refused !== undefined" class="refused" role="alert">{{ refused }}</p>
    <div v-if="job" class="running" data-running>
      <progress :value="job.progress" max="1" :aria-label="t('autofocus.progress')" />
      <p>{{ job.message || t('autofocus.waits') }}</p>
    </div>
    <p role="status" data-found>{{ job ? '' : found }}</p>
    <FocusCurve v-if="result" :result="result" :stale="job !== undefined" />
  </section>
</template>

<style scoped>
.autofocus {
  display: grid;
  gap: var(--space-3);
}

h2 {
  font-size: var(--font-size-title);
}

p {
  margin: 0;
}

.buttons {
  display: flex;
  gap: var(--space-3);
}

.refused {
  color: var(--danger);
}

.running {
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}

progress {
  inline-size: 100%;
  accent-color: var(--accent-fill);
}
</style>
