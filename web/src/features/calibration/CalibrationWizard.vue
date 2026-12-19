<script setup lang="ts">
// Calibration's wizard (P4.11b), for the objective fitted: the four steps the server gives, each a
// hardware job, its progress shown, cancelled, and retried if it fails (OScope's W8.2, W8.3);
// what each found, from the current set; and the objective's versions, one to choose. The place
// is the server's: the step whose job is queued or running, or else the first not done, so a
// reload, or another page, resumes it. A step chosen here, or run, is looked at until the place
// moves, unless its job goes on, or failed or was cancelled, so that its end is seen.
// `jobs.active` holds only the jobs queued and running, so a step's last end is read from
// `jobs.list`. The steps, the current set and the versions are read, not observed: all are read
// again as a calibration's job ends, and as the objective changes. On the simulator, the colour
// step puts the colour chart under the objective itself, and takes it off as the step's job
// ends, whichever page started it. Beside a camera that isn't the simulator's (P5.04a), the dark
// asks for the light off or the lens capped, and, with the stage virtual, the flat asks for its
// first place and then, the slide moved by hand, its second. The pixel's step takes a
// checkerboard's square, µm (P5.04b): given, the pixel is found on the board, which on the
// simulator is put under the objective for the step and taken off as its job ends; beside a
// camera the stage doesn't move, it must be given.
import { computed, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty, useThings } from '../../api/live'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import NumberField from '../../ui/NumberField.vue'
import { stamp } from '../../ui/time'
import CalibrationVersions from './CalibrationVersions.vue'
import {
  ACTIONS,
  foundOf,
  going,
  isPart,
  lastJobs,
  partOf,
  placeOf,
  said,
  stateOf,
  type CalibrationSet,
  type Found,
  type Job,
  type Part,
  type Step,
  type Target,
} from './wizard'

/** How many of the newest jobs are read for the steps' last ends. */
const LISTED = 50
/** How often the steps and the current set are read with nothing to say they changed, ms. */
const EVERY = 60_000

const { t } = useI18n()
const api = useApi()
const things = useThings()
const fitted = useProperty('objective', 'current')
const read = useProperty('calibration', 'steps', EVERY)
const current = useProperty('calibration', 'current', EVERY)
const active = useProperty('jobs', 'active')
const target = useProperty('simulation', 'target')

const objective = computed(() => fitted.state.value?.value as { name: string } | null | undefined)
const steps = computed(() =>
  (read.state.value?.value as Step[] | undefined)?.filter((step) => isPart(step.part)),
)
const set = computed(() => current.state.value?.value as CalibrationSet | null | undefined)
const simulated = computed(() => things.described?.['simulation'] !== undefined)
const devicesRead = useProperty('simulation', 'devices')
const devices = computed(
  () => devicesRead.state.value?.value as { camera?: string; stage?: string } | undefined,
)
/** Whether the camera is the simulator's: taken to be on the simulator until read otherwise. */
const virtualCamera = computed(
  () => simulated.value && (devices.value?.camera ?? 'virtual') === 'virtual',
)
/** Whether the light is set by hand (P5.04a): beside any camera but the simulator's. */
const lightByHand = computed(() => !virtualCamera.value)
/** Whether the slide is moved by hand for the flat's second place (P5.04a): the virtual
 * stage beside a camera that isn't the simulator's moves nothing the camera sees. */
const slideByHand = computed(() => !virtualCamera.value && devices.value?.stage === 'virtual')
/** The side of a checkerboard's square for the pixel's step, µm; NaN, none (P5.04b). */
const pitch = ref(Number.NaN)
/** Whether the pixel's step needs the checkerboard: the stage moves nothing the camera sees. */
const boardNeeded = computed(() => slideByHand.value)
const pitchGiven = computed(() => Number.isFinite(pitch.value) && pitch.value > 0)
/** The newest jobs, as last read, the ended among them. */
const listed = shallowRef<readonly Job[]>([])
const running = computed(() => (active.state.value?.value as Job[] | undefined) ?? [])
const last = computed(() => lastJobs([...listed.value, ...running.value]))
const place = computed(() => (steps.value ? placeOf(steps.value, last.value) : undefined))
/** A step chosen to look at, or run. */
const chosen = ref<Part>()
const shown = computed(() => chosen.value ?? place.value)
const busy = computed(
  () =>
    asking.value !== undefined ||
    (steps.value ?? []).some((step) => going(last.value[step.part as Part])),
)
/** The step whose run is being asked for. */
const asking = ref<Part>()
/** The job whose cancel was asked for. */
const cancelling = ref<string>()
/** Why the last run, cancel or unload asked for was refused. */
const refused = ref<string>()

// The place moving takes the view with it, from a step chosen that is done or yet to run.
watch(place, () => {
  const part = chosen.value
  const step = steps.value?.find((one) => one.part === part)
  if (part === undefined || step === undefined) return
  if (!['queued', 'running', 'failed', 'cancelled'].includes(stateOf(step, last.value[part])))
    chosen.value = undefined
})

let reads = 0
/** Reads the newest jobs; of reads that overlap, the last asked is kept, and one that fails
 * leaves them as they were. */
async function readJobs(): Promise<void> {
  const mine = (reads += 1)
  try {
    const jobs = await act(api, '/jobs/list', { limit: LISTED })
    if (mine === reads) listed.value = jobs
  } catch {
    // Kept as they were, until the next.
  }
}

/** Reads again what a calibration's job changes, or another objective. */
async function again(): Promise<void> {
  await things.load().catch(() => undefined)
  const calibration = things.thing('calibration')
  await Promise.all([
    readJobs(),
    calibration?.read('steps'),
    calibration?.read('current'),
    calibration?.read('sets'),
  ])
}

void readJobs()

watch(
  () => objective.value?.name ?? null,
  (now, before) => {
    if (now !== before) void again()
  },
)

// A calibration's job that leaves the active ones has ended: what it made is read, and the colour
// chart it was measured on is taken off.
watch(
  () => running.value.filter((job) => partOf(job) !== undefined),
  (now, before) => {
    const ended = before.filter((job) => !now.some((one) => one.id === job.id))
    if (ended.length === 0) return
    void again()
    const kind = (target.state.value?.value as Target | null | undefined)?.kind
    const chart = kind === 'colour_chart' && ended.some((job) => partOf(job) === 'colour')
    const board = kind === 'checkerboard' && ended.some((job) => partOf(job) === 'pixel_size')
    if (chart || board) void unload()
  },
)

async function unload(): Promise<void> {
  try {
    await act(api, '/simulation/unload', null)
  } catch (e) {
    refused.value = said(e)
  }
}

async function run(part: Part): Promise<void> {
  chosen.value = part
  asking.value = part
  refused.value = undefined
  let loaded = false
  try {
    if (part === 'colour' && virtualCamera.value) {
      await act(api, '/simulation/load_target', { kind: 'colour_chart' })
      loaded = true
    }
    const board = part === 'pixel_size' && pitchGiven.value
    if (board && virtualCamera.value) {
      await act(api, '/simulation/load_target', { kind: 'checkerboard' })
      loaded = true
    }
    await act(api, ACTIONS[part], board ? { pitch_um: pitch.value } : {})
    await readJobs()
  } catch (e) {
    refused.value = said(e)
    if (loaded) await unload()
  } finally {
    asking.value = undefined
  }
}

async function cancel(id: string): Promise<void> {
  cancelling.value = id
  refused.value = undefined
  try {
    await act(api, '/jobs/cancel', { id })
  } catch (e) {
    cancelling.value = undefined
    refused.value = said(e)
  }
}

/** The words for what `found` holds. */
function foundWords(found: Found): string {
  const when = { version: found.version, time: stamp(new Date(found.at)) }
  if (found.part === 'dark') return t('calibration.found.dark', { ...when, darks: found.darks })
  if (found.part === 'flat') return t('calibration.found.flat', when)
  if (found.part === 'pixel_size') {
    const pixel = found.pixel.toFixed(4)
    const board = found.checkerboard
    if (board?.nominal !== undefined && board.ratio !== undefined) {
      const nominal = board.nominal.toFixed(4)
      const ratio = board.ratio.toFixed(4)
      return t('calibration.found.pixelOnBoard', {
        ...when,
        pixel,
        nominal,
        ratio,
        pitch: board.pitch,
      })
    }
    return t('calibration.found.pixel_size', { ...when, pixel, angle: found.angle.toFixed(2) })
  }
  const [red, green, blue] = found.gains.map((gain) => gain.toFixed(3))
  const error = found.error.toFixed(1)
  return t('calibration.found.colour', { ...when, red, green, blue, error })
}

const shownStep = computed(() => steps.value?.find((step) => step.part === shown.value))
const shownJob = computed(() => (shown.value ? last.value[shown.value] : undefined))
const shownState = computed(() =>
  shownStep.value ? stateOf(shownStep.value, shownJob.value) : undefined,
)
const shownFound = computed(() => (shown.value ? foundOf(set.value, shown.value) : undefined))
/** Whether the flat's first place is taken, and its second is next (P5.04a). */
const secondPlace = computed(() => shown.value === 'flat' && shownStep.value?.second_place === true)
const firstWords = computed(() => {
  if (shown.value === 'colour' && virtualCamera.value) return t('calibration.first.colourSimulated')
  if (shown.value === 'dark' && lightByHand.value) return t('calibration.first.darkByHand')
  if (secondPlace.value) return t('calibration.first.flatSecond')
  if (shown.value === 'flat' && slideByHand.value) return t('calibration.first.flatByHand')
  if (shown.value === 'pixel_size' && boardNeeded.value) return t('calibration.first.pixelOnBoard')
  if (shown.value === 'pixel_size' && virtualCamera.value)
    return t('calibration.first.pixelSimulated')
  return t(`calibration.first.${shown.value ?? 'dark'}`)
})
const runLabel = computed(() => {
  if (shownState.value === 'failed' || shownState.value === 'cancelled')
    return t('calibration.retry')
  if (secondPlace.value) return t('calibration.second')
  return t(shownStep.value?.done ? 'calibration.again' : 'calibration.run')
})
</script>

<template>
  <div class="wizard" data-calibration>
    <p v-if="objective === null" class="none">{{ t('calibration.none') }}</p>
    <p v-else-if="read.state.value?.unread" class="unread" role="alert">
      {{ t('calibration.unread', { why: read.state.value.unread }) }}
    </p>
    <p v-else-if="steps === undefined || objective === undefined" class="waiting" role="status">
      {{ t('calibration.reading') }}
    </p>
    <template v-else>
      <p class="objective">{{ t('calibration.objective', { name: objective.name }) }}</p>
      <ol class="steps" :aria-label="t('calibration.steps')">
        <li
          v-for="(step, index) in steps"
          :key="step.part"
          :data-step="step.part"
          :data-state="stateOf(step, last[step.part as Part])"
          :aria-current="step.part === place ? 'step' : undefined"
        >
          <button
            type="button"
            :aria-pressed="step.part === shown"
            @click="chosen = step.part as Part"
          >
            <span class="number">{{ index + 1 }}</span>
            <span class="name">{{ t(`calibration.part.${step.part}`) }}</span>
            <span class="state">
              {{ t(`calibration.state.${stateOf(step, last[step.part as Part])}`) }}
            </span>
          </button>
        </li>
      </ol>
      <section
        v-if="shown && shownStep"
        class="step"
        aria-labelledby="calibration-step"
        :data-shown="shown"
      >
        <h3 id="calibration-step">{{ t(`calibration.part.${shown}`) }}</h3>
        <p class="first">{{ firstWords }}</p>
        <Field
          v-if="shown === 'pixel_size'"
          data-field="pitch"
          :label="t('calibration.pitch')"
          :hint="t(boardNeeded ? 'calibration.pitchNeeded' : 'calibration.pitchOptional')"
        >
          <NumberField v-model="pitch" :min="0.01" :step="1" optional :disabled="busy" />
        </Field>
        <p v-if="shownFound" class="found" data-found>{{ foundWords(shownFound) }}</p>
        <div v-if="going(shownJob)" class="running" data-running>
          <progress
            :value="shownJob!.progress"
            max="1"
            :aria-label="t('calibration.progress', { part: t(`calibration.part.${shown}`) })"
          />
          <p>{{ shownJob!.message || t('calibration.waits') }}</p>
        </div>
        <p v-else-if="shownState === 'failed'" class="failed" role="alert">
          {{ t('calibration.failed', { why: shownJob?.error ?? '' }) }}
        </p>
        <p v-else-if="shownState === 'cancelled'" class="cancelled">
          {{ t('calibration.cancelled') }}
        </p>
        <div class="buttons">
          <Button
            v-if="going(shownJob)"
            :label="
              t(cancelling === shownJob!.id ? 'calibration.cancelling' : 'calibration.cancel')
            "
            :disabled="cancelling === shownJob!.id"
            @click="cancel(shownJob!.id)"
          />
          <Button
            v-else
            kind="primary"
            :label="asking === shown ? t('calibration.starting') : runLabel"
            :disabled="busy || (shown === 'pixel_size' && boardNeeded && !pitchGiven)"
            @click="run(shown)"
          />
        </div>
        <p v-if="refused !== undefined" class="refused" role="alert">
          {{ t('calibration.refused', { why: refused }) }}
        </p>
      </section>
      <p v-if="place === undefined" class="done" role="status">
        {{ t('calibration.allDone') }}
      </p>
      <CalibrationVersions :objective="objective.name" :current="set ?? null" :busy="busy" />
    </template>
  </div>
</template>

<style scoped>
.wizard {
  display: grid;
  gap: var(--space-4);
}

p {
  margin: 0;
}

.objective,
.first,
.waiting,
.none,
.done {
  color: var(--text-muted);
}

.steps {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(9rem, 1fr));
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

.steps button {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 0 var(--space-2);
  inline-size: 100%;
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--line-hairline);
  border-radius: var(--radius-raised);
  background: none;
  color: var(--text);
  font: inherit;
  text-align: start;
  cursor: pointer;
}

.steps button:hover {
  background: var(--surface-hover);
}

.steps button[aria-pressed='true'] {
  border-color: var(--accent-fill);
  background: var(--surface-open);
}

.steps [aria-current='step'] .number {
  background: var(--accent-fill);
  color: var(--accent-on-fill);
}

.number {
  display: grid;
  grid-row: span 2;
  place-items: center;
  inline-size: 1.75rem;
  block-size: 1.75rem;
  border-radius: 50%;
  background: var(--surface-open);
  font-variant-numeric: tabular-nums;
}

.name {
  font-weight: var(--weight-semibold);
}

.state {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.step {
  display: grid;
  gap: var(--space-3);
  padding: var(--space-4);
  border: 1px solid var(--line-hairline);
  border-radius: var(--radius-raised);
}

.step h3 {
  font-size: var(--font-size-title);
}

.buttons {
  display: flex;
  gap: var(--space-3);
}

.running {
  display: grid;
  gap: var(--space-1);
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}

progress {
  inline-size: 100%;
  accent-color: var(--accent-fill);
}

.failed,
.refused,
.unread {
  color: var(--danger);
}
</style>
