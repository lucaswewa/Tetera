<script setup lang="ts">
// The stage panel (P4.06b, ADR-0041): where the stage is and what it is doing, as its socket
// tells them; an alarm, in the stage's words, with Home to clear it; Move to, each coordinate
// held to its axis's travel as it is typed, and nothing sent while one typed is refused; and the
// speed of moves that name none, with its reset. A move the server refuses, the stage in a job's
// hands or busy, says why at the panel, in the server's words. The step pad steps and jogs it, by
// buttons and keys (P4.06b′, `StepPad.vue`). Halt is the stage's too, but the tab pins it
// (`HaltButton.vue`). While a hardware job holds the instrument, what would move the stage or
// change its speed waits, as the server refuses it; Halt never does (P4.06c). With a calibration
// for the objective fitted, the pad's ways are the image's (P4.06c″).
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useCalibration } from '../../api/calibration'
import { useApi } from '../../api/client'
import { useProperty, useThings } from '../../api/live'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import NumberField from '../../ui/NumberField.vue'
import StepPad from './StepPad.vue'
import { useNotices } from '../../ui/notices'
import {
  AXES,
  SPEEDS,
  places,
  travel,
  type Axis,
  type Capabilities,
  type Position,
  type Range,
  type State,
} from './stage'

/** How often the capabilities are read, ms: they don't change while the server runs. */
const CAPABILITIES_EVERY = 600_000

const props = withDefaults(
  defineProps<{
    /** Whether a hardware job holds the instrument: moves and the speed wait. */
    held?: boolean
  }>(),
  { held: false },
)

const { t } = useI18n()
const api = useApi()
const things = useThings()
const notices = useNotices()
const position = useProperty('stage', 'position')
const stateProperty = useProperty('stage', 'state')
const alarmProperty = useProperty('stage', 'alarm')
const speedProperty = useProperty('stage', 'speed')
const capabilities = useProperty('stage', 'capabilities', CAPABILITIES_EVERY)
const { geometry } = useCalibration()

const at = computed(() => position.state.value?.value as Position | undefined)
const state = computed(() => stateProperty.state.value?.value as State | undefined)
/** Why the stage is in alarm, while it is. */
const alarm = computed(() => {
  const why = alarmProperty.state.value?.value
  return typeof why === 'string' ? why : undefined
})
const speed = computed(() => speedProperty.state.value?.value as number | undefined)
const caps = computed(() => capabilities.state.value?.value as Capabilities | undefined)

/** Where Move to goes: where the stage was when first known, to its resolution's places, then as
 * typed. */
const target = ref<Position>()
watch(
  [at, caps],
  ([now, known]) => {
    if (target.value !== undefined || now === undefined || known === undefined) return
    const shown = places(known.resolution)
    const round = (value: number) => Number(value.toFixed(shown))
    target.value = { x: round(now.x), y: round(now.y), z: round(now.z) }
  },
  { immediate: true },
)

/** The axes whose coordinate, as typed, was refused, until it is settled. */
const unsettled = reactive(new Set<Axis>())

/** What was asked for here, until it ends. */
const asking = ref<'move' | 'home'>()
/** Why the server refused the last move, in its words. */
const refused = ref<string>()

async function moveTo(): Promise<void> {
  const to = target.value
  if (to === undefined) return
  asking.value = 'move'
  refused.value = undefined
  try {
    await act(api, '/stage/move_to', { x: to.x, y: to.y, z: to.z })
  } catch (e) {
    refused.value = e instanceof Error ? e.message : String(e)
  } finally {
    asking.value = undefined
  }
}

async function home(): Promise<void> {
  asking.value = 'home'
  try {
    await act(api, '/stage/home', null)
  } catch (e) {
    notices.refused(e)
  } finally {
    asking.value = undefined
  }
}

async function setSpeed(value: number): Promise<void> {
  await things.load()
  await things.thing('stage')?.write('speed', value)
}

/** The speed back to the server's default; its socket tells the new value. */
async function resetSpeed(): Promise<void> {
  try {
    await api.call((signal) => api.fetcher.POST('/stage/speed/reset', { signal }))
  } catch (e) {
    notices.refused(e)
  }
}

const speedRefusal = computed(() => things.thing('stage')?.properties.speed?.refusal)
const axisTravel = (axis: Axis): Range | undefined =>
  caps.value === undefined ? undefined : travel(caps.value, axis)
const rangeText = (r: Range | undefined) =>
  r === undefined ? undefined : t('stage.travel', { min: r.min, max: r.max })
</script>

<template>
  <section class="stage" :aria-label="t('stage.title')" data-panel="stage">
    <h2>{{ t('stage.title') }}</h2>
    <p v-if="at === undefined || caps === undefined" class="waiting">{{ t('stage.waiting') }}</p>
    <template v-else>
      <dl class="position" :aria-label="t('stage.position')">
        <div v-for="axis in AXES" :key="axis" :data-axis="axis">
          <dt>{{ axis }}</dt>
          <dd>{{ at[axis].toFixed(places(caps.resolution)) }}</dd>
        </div>
        <div data-state>
          <dt>{{ t('stage.state') }}</dt>
          <dd>{{ state === undefined ? '' : t(`stage.states.${state}`) }}</dd>
        </div>
      </dl>
      <div v-if="alarm !== undefined" class="alarm" role="alert" data-alarm>
        <p>{{ t('stage.alarm', { why: alarm }) }}</p>
        <Button
          :label="asking === 'home' ? t('stage.homing') : t('stage.home')"
          icon="home"
          :disabled="asking !== undefined || props.held"
          @click="home"
        />
      </div>
      <StepPad
        v-if="speed !== undefined"
        :caps="caps"
        :speed="speed"
        :disabled="asking !== undefined || alarm !== undefined || props.held"
        :matrix="geometry?.camera_to_stage"
      />
      <fieldset v-if="target" class="target" data-move-to>
        <legend>{{ t('stage.moveTo') }}</legend>
        <div class="coordinates">
          <Field
            v-for="axis in AXES"
            :key="axis"
            :data-field="`target.${axis}`"
            :label="t('stage.axis', { axis })"
            :hint="rangeText(axisTravel(axis))"
          >
            <NumberField
              v-model="target[axis]"
              :min="axisTravel(axis)?.min"
              :max="axisTravel(axis)?.max"
              @refused="unsettled.add(axis)"
              @settled="unsettled.delete(axis)"
            />
          </Field>
        </div>
        <Button
          :label="asking === 'move' ? t('stage.moving') : t('stage.move')"
          kind="primary"
          icon="move-to"
          :disabled="
            asking !== undefined || alarm !== undefined || unsettled.size > 0 || props.held
          "
          @click="moveTo"
        />
        <p v-if="refused !== undefined" class="refused" role="alert">
          {{ t('stage.refused', { why: refused }) }}
        </p>
      </fieldset>
      <div v-if="speed !== undefined" class="speed">
        <Field
          data-field="speed"
          :label="t('stage.speed')"
          :hint="t('stage.speedHint', { ...SPEEDS })"
          :error="speedRefusal"
        >
          <NumberField
            :model-value="speed"
            :min="SPEEDS.min"
            :max="SPEEDS.max"
            :step="100"
            :disabled="props.held"
            @update:model-value="setSpeed"
          />
        </Field>
        <Button
          :label="t('stage.reset')"
          icon="reset"
          kind="bare"
          :disabled="props.held"
          @click="resetSpeed"
        />
      </div>
    </template>
  </section>
</template>

<style scoped>
.stage {
  display: grid;
  gap: var(--space-3);
}

h2 {
  font-size: var(--font-size-title);
}

.waiting {
  color: var(--text-muted);
}

.position {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr)) minmax(0, 1.4fr);
  gap: var(--space-2);
  margin: 0;
}

.position dt {
  color: var(--text-muted);
}

.position dd {
  margin: 0;
  font-variant-numeric: tabular-nums;
}

.alarm {
  display: grid;
  justify-items: start;
  gap: var(--space-2);
  padding: var(--space-3);
  border: var(--hairline) solid var(--warning);
  border-radius: var(--radius-raised);
}

.target {
  display: grid;
  justify-items: start;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  border: 0;
}

.target legend {
  margin-bottom: var(--space-1);
  padding: 0;
  font-weight: var(--weight-semibold);
}

.coordinates {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--space-2);
  justify-self: stretch;
}

.refused {
  color: var(--danger);
}

.speed {
  display: grid;
  justify-items: start;
  gap: var(--space-1);
}

.speed > :first-child {
  justify-self: stretch;
}
</style>
