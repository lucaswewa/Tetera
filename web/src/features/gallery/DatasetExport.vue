<script setup lang="ts">
// A dataset exported (P4.08c′), in the formats others read: OME-TIFF, every frame; TIFF or PNG, a
// frame, its samples as measured; or a pyramid of its as Deep Zoom's files, through a look. The
// server's `datasets.export` job, followed as the active jobs change; once done, its file to
// download, which the dataset's files list too.
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { ApiError } from '../../api/errors'
import { useProperty } from '../../api/live'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import NumberField from '../../ui/NumberField.vue'
import Select from '../../ui/Select.vue'
import type { Artifact } from './details'
import type { Job } from './imports'

/** The formats, in the order offered. */
export type Format = 'ome_tiff' | 'tiff' | 'png' | 'dzi'

const props = defineProps<{ dataset: string; frames: number; artifacts: readonly Artifact[] }>()
const { t } = useI18n()
const api = useApi()

const pyramids = computed(() => props.artifacts.filter(({ info }) => info.kind === 'pyramid'))
const formats = computed(() =>
  (['ome_tiff', 'tiff', 'png', 'dzi'] as const)
    .filter((one) => one !== 'dzi' || pyramids.value.length > 0)
    .filter((one) => one === 'dzi' || props.frames > 0)
    .map((value) => ({ value, label: t(`export.formats.${value}`) })),
)
const format = ref<Format>(props.frames > 0 ? 'ome_tiff' : 'dzi')
const choice = computed({
  get: () => format.value as string,
  set: (value) => (format.value = value as Format),
})
/** The frame, counted from 1 as the page counts them. */
const frame = ref(1)
const pyramid = ref('')
watch(
  pyramids,
  (now) => {
    if (!now.some(({ info }) => info.id === pyramid.value)) pyramid.value = now[0]?.info.id ?? ''
  },
  { immediate: true },
)
const pyramidOptions = computed(() =>
  pyramids.value.map(({ info }) => ({ value: info.id, label: info.name })),
)
/** The look: none of each is the server's own. */
const black = ref(Number.NaN)
const white = ref(Number.NaN)
const gamma = ref(Number.NaN)

const ofFrame = computed(() => format.value === 'tiff' || format.value === 'png')

/** What `datasets.export` is asked. */
const asked = computed(() => {
  const body: Record<string, unknown> = { id: props.dataset, format: format.value }
  if (ofFrame.value) body.frame = frame.value - 1
  if (format.value === 'dzi') {
    body.artifact = pyramid.value
    const look = Object.fromEntries(
      Object.entries({ black: black.value, white: white.value, gamma: gamma.value }).filter(
        ([, v]) => !Number.isNaN(v),
      ),
    )
    if (Object.keys(look).length > 0) body.look = look
  }
  return body
})

const job = ref<Job>()
const asking = ref(false)
const refused = ref<string>()
const cancelling = ref(false)
const on = computed(() => job.value?.state === 'queued' || job.value?.state === 'running')
// A refusal is of what was chosen then.
watch(asked, () => (refused.value = undefined))

/** The file made, and where to download it. */
const made = computed(() => {
  if (job.value?.state !== 'succeeded') return undefined
  const result = job.value.result as { download?: string; file?: { path?: string } } | null
  if (typeof result?.download !== 'string') return undefined
  const path = result.file?.path ?? result.download
  return { download: result.download, name: path.slice(path.lastIndexOf('/') + 1) }
})

async function start(): Promise<void> {
  if (asking.value || on.value) return
  asking.value = true
  refused.value = undefined
  try {
    job.value = (await act(api, '/datasets/export', asked.value as never)) as Job
    cancelling.value = false
    await settle()
  } catch (e) {
    refused.value = e instanceof Error ? e.message : String(e)
  } finally {
    asking.value = false
  }
}

/** Reads how the job stands; not read, it is read again as the active jobs are next told. */
async function settle(): Promise<void> {
  const id = job.value?.id
  if (id === undefined) return
  const now = await act(api, '/jobs/get', { id }).catch((e: unknown) =>
    e instanceof ApiError && e.reason === 'not_found' ? null : undefined,
  )
  if (now !== undefined && job.value?.id === id) job.value = now ?? undefined
}

const active = useProperty('jobs', 'active')
watch(
  () => active.state.value?.value as Job[] | undefined,
  (jobs) => {
    if (!jobs || !on.value) return
    const now = jobs.find(({ id }) => id === job.value?.id)
    if (now) job.value = now
    else void settle()
  },
)

async function cancel(): Promise<void> {
  const id = job.value?.id
  if (id === undefined || cancelling.value) return
  cancelling.value = true
  try {
    await act(api, '/jobs/cancel', { id })
  } catch (e) {
    cancelling.value = false
    refused.value = e instanceof Error ? e.message : String(e)
  }
}

const percent = (part: number) => Math.round(part * 100)
</script>

<template>
  <section v-if="formats.length > 0" class="part export" data-export>
    <h3>{{ t('export.title') }}</h3>
    <form class="choices" @submit.prevent="start">
      <Field data-field="format" :label="t('export.format')">
        <Select v-model="choice" :options="formats" />
      </Field>
      <Field v-if="ofFrame" data-field="frame" :label="t('export.frame')">
        <NumberField v-model="frame" :min="1" :max="frames" whole />
      </Field>
      <template v-if="format === 'dzi'">
        <Field data-field="pyramid" :label="t('export.pyramid')">
          <Select v-model="pyramid" :options="pyramidOptions" />
        </Field>
        <Field data-field="black" :label="t('export.black')" :hint="t('export.fromServer')">
          <NumberField v-model="black" optional :step="1" />
        </Field>
        <Field data-field="white" :label="t('export.white')" :hint="t('export.fromServer')">
          <NumberField v-model="white" optional :step="1" />
        </Field>
        <Field data-field="gamma" :label="t('export.gamma')" :hint="t('export.fromServer')">
          <NumberField v-model="gamma" optional :min="0.01" :step="0.1" />
        </Field>
      </template>
      <div class="go">
        <Button type="submit" kind="primary" :label="t('export.start')" :disabled="asking || on" />
        <Button
          v-if="on"
          kind="outlined"
          :label="cancelling ? t('export.cancelling') : t('export.cancel')"
          :disabled="cancelling"
          @click="cancel"
        />
      </div>
    </form>
    <p v-if="refused" class="why" role="alert">{{ refused }}</p>
    <div v-if="job" class="job" :data-state="job.state" role="status">
      <p v-if="on" class="progress">
        <progress :value="job.progress" max="1" :aria-label="t('export.progress')" />
        <span>{{ t('export.percent', { percent: percent(job.progress) }) }}</span>
      </p>
      <p v-if="on && job.message" class="muted">{{ job.message }}</p>
      <p v-if="made">
        <a :href="made.download" :download="made.name" data-download>{{
          t('export.download', { name: made.name })
        }}</a>
      </p>
      <p v-else-if="job.state === 'failed'" class="why">
        {{ t('export.failed', { why: job.error ?? '' }) }}
      </p>
      <p v-else-if="job.state === 'cancelled'" class="muted">{{ t('export.cancelled') }}</p>
    </div>
  </section>
</template>

<style scoped src="./parts.css"></style>
<style scoped>
.choices {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: var(--space-3);
}

.go {
  display: flex;
  gap: var(--space-2);
}

.job {
  display: grid;
  gap: var(--space-1);
}

.progress {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  max-inline-size: 30rem;
  font-size: var(--font-size-small);
}

progress {
  flex: 1;
  accent-color: var(--accent-fill);
}

.muted {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.why {
  color: var(--danger);
  overflow-wrap: anywhere;
}
</style>
