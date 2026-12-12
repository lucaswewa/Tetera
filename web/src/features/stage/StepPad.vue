<script setup lang="ts">
// The step pad and the stage's keys (P4.06b′, ADR-0041): a button for each way along x, y and
// z, and the step for x and y and for z. A press steps, by `move_by`; held, it jogs, at the
// stage's speed held to the axis's fastest, asked for again while held and stopped on release
// (`press.ts`). The arrows and Page Up and Page Down do the same while the tab is open, outside a
// field and the like (`keys.ts`); on Escape, which halts (`HaltButton.vue`), a press is dropped.
// One press at a time: another, while one is held, is let be. A press that is lost, the page hidden or left or the window's focus gone, stops its
// jog and makes no step; the server stops a jog not asked for again, should even that be lost.
import { onBeforeUnmount, onMounted, reactive, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import Field from '../../ui/Field.vue'
import IconButton from '../../ui/IconButton.vue'
import ToggleGroup from '../../ui/ToggleGroup.vue'
import type { IconName } from '../../ui/icons'
import { useNotices } from '../../ui/notices'
import { stageKey, type Way } from './keys'
import { JOG_HOLD_MS, Press } from './press'
import { STEPS, jogSpeed, stepsOf, type Capabilities } from './stage'

const props = defineProps<{
  caps: Capabilities
  /** The stage's speed, µm/s, at which a held press jogs. */
  speed: number
  /** Whether a press is let be: the stage in alarm, or busy with what the panel asked. */
  disabled: boolean
}>()

const { t } = useI18n()
const api = useApi()
const notices = useNotices()

/** A button of the pad: its way, its icon, and where it sits in the pad's grid, each with an
 * empty cell above it, where its tooltip shows. */
interface Pad {
  name: string
  way: Way
  icon: IconName
  area: string
}
const PADS: readonly Pad[] = [
  { name: 'y+', way: { axis: 'y', sign: 1 }, icon: 'up', area: 'up' },
  { name: 'x-', way: { axis: 'x', sign: -1 }, icon: 'left', area: 'left' },
  { name: 'x+', way: { axis: 'x', sign: 1 }, icon: 'right', area: 'right' },
  { name: 'y-', way: { axis: 'y', sign: -1 }, icon: 'down', area: 'down' },
  { name: 'z+', way: { axis: 'z', sign: 1 }, icon: 'z-up', area: 'z-up' },
  { name: 'z-', way: { axis: 'z', sign: -1 }, icon: 'z-down', area: 'z-down' },
]

/** The step chosen for x and y and for z, µm, as the toggles' values. */
const step = reactive({ xy: String(STEPS.xy.first), z: String(STEPS.z.first) })
const choices = (of: keyof typeof STEPS) =>
  STEPS[of].choices.map((value) => ({ value: String(value), label: value.toLocaleString() }))

/** Why the server refused the last step or jog, in its words. */
const refused = ref<string>()
const why = (e: unknown) => (e instanceof Error ? e.message : String(e))

/** The press under way, and what started it: a pointer or a key. */
let current: { by: string; press: Press } | undefined
/** The jog asked for and not yet answered: a renewal waits for it, and its stop too. */
let jogging: Promise<void> | undefined

async function stepBy(way: Way): Promise<void> {
  const by = way.sign * Number(step[stepsOf(way.axis)])
  const delta = { dx: 0, dy: 0, dz: 0 }
  delta[`d${way.axis}`] = by
  try {
    await act(api, '/stage/move_by', delta)
  } catch (e) {
    refused.value = why(e)
  }
}

function jog(way: Way, speed: number): void {
  if (jogging !== undefined) return
  jogging = act(api, '/stage/jog', { axis: way.axis, speed, hold_ms: JOG_HOLD_MS })
    .then(
      () => undefined,
      (e: unknown) => {
        refused.value = why(e)
      },
    )
    .finally(() => {
      jogging = undefined
    })
}

async function stopJog(): Promise<void> {
  await jogging
  try {
    await act(api, '/stage/stop_jog', null)
  } catch (e) {
    notices.refused(e)
  }
}

/** A press begun by `by` along `way`, unless one is under way or the pad is let be. */
function begin(way: Way, by: string): void {
  if (current !== undefined || props.disabled) return
  refused.value = undefined
  const speed = way.sign * jogSpeed(props.caps, way.axis, props.speed)
  current = {
    by,
    press: new Press({
      step: () => void stepBy(way),
      jog: () => jog(way, speed),
      stop: () => void stopJog(),
    }),
  }
}

/** The press begun by `by`, let go. */
function end(by: string): void {
  if (current?.by !== by) return
  const ended = current.press
  current = undefined
  ended.release()
}

/** The press under way, lost. */
function lose(): void {
  const lost = current?.press
  current = undefined
  lost?.cancel()
}

function pointerDown(way: Way, event: PointerEvent): void {
  if (event.button !== 0) return
  begin(way, `pointer ${event.pointerId}`)
}
const pointerUp = (event: PointerEvent) => end(`pointer ${event.pointerId}`)
/** A button pressed by its keys, Enter or Space, which `click` tells with no pointer's: a step. A
 * disabled button tells none. */
function clicked(way: Way, event: MouseEvent): void {
  if (event.detail !== 0 || current !== undefined) return
  refused.value = undefined
  void stepBy(way)
}

function keyDown(event: KeyboardEvent): void {
  const asked = stageKey(event)
  if (asked === undefined) return
  // Halt takes Escape; the press is only dropped here.
  if (asked === 'halt') return lose()
  event.preventDefault()
  // A key held after its press was lost, by Escape or the focus gone, begins none until pressed
  // again.
  if (!event.repeat) begin(asked, `key ${event.key}`)
}
const keyUp = (event: KeyboardEvent) => end(`key ${event.key}`)
const hidden = () => {
  if (document.visibilityState === 'hidden') lose()
}

watch(
  () => props.disabled,
  (now) => {
    if (now) lose()
  },
)

onMounted(() => {
  window.addEventListener('keydown', keyDown)
  window.addEventListener('keyup', keyUp)
  window.addEventListener('pointerup', pointerUp)
  window.addEventListener('pointercancel', lose)
  window.addEventListener('blur', lose)
  window.addEventListener('pagehide', lose)
  document.addEventListener('visibilitychange', hidden)
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', keyDown)
  window.removeEventListener('keyup', keyUp)
  window.removeEventListener('pointerup', pointerUp)
  window.removeEventListener('pointercancel', lose)
  window.removeEventListener('blur', lose)
  window.removeEventListener('pagehide', lose)
  document.removeEventListener('visibilitychange', hidden)
  lose()
})

const hintId = useId()
</script>

<template>
  <fieldset class="pad" data-pad :aria-describedby="hintId">
    <legend>{{ t('stage.pad.title') }}</legend>
    <p :id="hintId" class="hint">{{ t('stage.pad.hint') }}</p>
    <div class="buttons">
      <IconButton
        v-for="pad in PADS"
        :key="pad.name"
        :icon="pad.icon"
        :label="t(`stage.pad.ways.${pad.name}`)"
        kind="outlined"
        :disabled="disabled"
        :data-way="pad.name"
        :style="{ gridArea: pad.area }"
        @pointerdown="pointerDown(pad.way, $event)"
        @click="clicked(pad.way, $event)"
      />
    </div>
    <div class="steps">
      <Field
        v-for="of in ['xy', 'z'] as const"
        :key="of"
        :data-steps="of"
        :label="t('stage.pad.steps', { axes: t(`stage.pad.${of}`) })"
      >
        <ToggleGroup v-model="step[of]" :options="choices(of)" />
      </Field>
    </div>
    <p v-if="refused !== undefined" class="refused" role="alert">
      {{ t('stage.pad.refused', { why: refused }) }}
    </p>
  </fieldset>
</template>

<style scoped>
.pad {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  border: 0;
}

.pad legend {
  margin-bottom: var(--space-1);
  padding: 0;
  font-weight: var(--weight-semibold);
}

.hint {
  color: var(--text-muted);
}

.buttons {
  display: grid;
  grid-template-areas:
    '. up . . z-up'
    'left . right . .'
    '. down . . z-down';
  /* z's column set apart from the cross, wide enough that a tooltip over either side clears the other. */
  grid-template-columns: repeat(3, var(--control)) var(--space-6) var(--control);
  gap: var(--space-1);
  justify-self: start;
}

.steps {
  display: grid;
  justify-items: start;
  gap: var(--space-2);
}

.refused {
  color: var(--danger);
}
</style>
