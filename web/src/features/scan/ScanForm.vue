<script setup lang="ts">
// The scan's form (P4.07a): an area, a z range, or planes around where the stage is, each with
// its own fields, every place typed or taken from where the stage is (*Here*) and held to its
// travel; the settle, and the exposure, the live view's unless it is given its own; whether its
// tiles are straightened against the vibration (P5.06d); and where its dataset goes (P4.07a″).
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useProperty } from '../../api/live'
import type { components } from '../../api/schema'
import {
  CAPABILITIES_EVERY,
  rounded,
  travel,
  type Capabilities,
  type Position,
} from '../../api/stage'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import Switch from '../../ui/Switch.vue'
import ToggleGroup from '../../ui/ToggleGroup.vue'
import FormNumber from './FormNumber.vue'
import ScanProject from './ScanProject.vue'
import {
  AUTOFOCUS,
  KINDS,
  LEAST_STEP,
  LONGEST_SETTLE,
  MOST_POSITIONS,
  type Autofocus,
  type Kind,
} from './form'
import { useScan } from './store'

type Camera = components['schemas']['camera_capabilities_value']
type Configured = components['schemas']['camera_configured_value']

const props = defineProps<{
  at: Position
  caps: Capabilities
  /** Whether a scan runs (P4.07b): the form waits. */
  held: boolean
}>()

const { t } = useI18n()
const { form } = useScan()
const camera = useProperty('camera', 'capabilities', CAPABILITIES_EVERY)
const live = useProperty('camera', 'configured')

const exposures = computed(
  () => (camera.state.value?.value as Camera | undefined)?.exposure_ms ?? undefined,
)
const liveExposure = computed(
  () => (live.state.value?.value as Configured | null | undefined)?.exposure,
)
const x = computed(() => travel(props.caps, 'x'))
const y = computed(() => travel(props.caps, 'y'))
const z = computed(() => travel(props.caps, 'z'))
const steps = computed(() => {
  const all = z.value
  return { min: LEAST_STEP, max: all === undefined ? Infinity : all.max - all.min }
})
const counts = { min: 1, max: MOST_POSITIONS }
/** An area's corners, by the number the form's places end in. */
const CORNERS = [0, 1] as const

const kinds = computed(() => KINDS.map((value) => ({ value, label: t(`scan.patterns.${value}`) })))
const autofocus = computed(() =>
  AUTOFOCUS.map((value) => ({ value, label: t(`scan.autofocusAt.${value}`) })),
)
const whose = computed(() =>
  (['live', 'own'] as const).map((value) => ({ value, label: t(`scan.exposures.${value}`) })),
)

/** How often *Here* was pressed: the places' fields are made again, so one refused as typed shows
 * the place taken, though it is the one it held. */
const taken = ref(0)
/** Takes where the stage is as a corner, or an end. */
function here(put: (at: Position) => void): void {
  put(rounded(props.at, props.caps))
  taken.value += 1
}

/** The scan's own exposure starts from the live view's. */
function choose(exposure: string): void {
  if (exposure === 'own' && liveExposure.value !== undefined) form.exposureMs = liveExposure.value
  form.exposure = exposure === 'own' ? 'own' : 'live'
}
</script>

<template>
  <fieldset class="form" :disabled="held" :aria-label="t('scan.form')">
    <Field data-field="pattern" :label="t('scan.pattern')">
      <ToggleGroup
        :model-value="form.kind"
        :options="kinds"
        @update:model-value="(v: string) => (form.kind = v as Kind)"
      />
    </Field>
    <template v-if="form.kind === 'snake'">
      <fieldset v-for="n in CORNERS" :key="n" class="places" :data-corner="n">
        <legend>{{ t(`scan.corners[${n}]`) }}</legend>
        <FormNumber
          v-for="axis in ['x', 'y'] as const"
          :key="`${axis}.${taken}`"
          v-model="form.area[`${axis}${n}`]"
          :name="`area.${axis}${n}`"
          :label="t('scan.axis', { axis })"
          :range="axis === 'x' ? x : y"
        />
        <Button
          :label="t('scan.here')"
          @click="here((at) => Object.assign(form.area, { [`x${n}`]: at.x, [`y${n}`]: at.y }))"
        />
      </fieldset>
      <FormNumber
        v-model="form.overlap"
        name="overlap"
        :label="t('scan.overlap')"
        :range="{ min: 0, max: 50 }"
      />
      <Field data-field="autofocus" :label="t('scan.autofocus')">
        <ToggleGroup
          :model-value="form.autofocus"
          :options="autofocus"
          @update:model-value="(v: string) => (form.autofocus = v as Autofocus)"
        />
      </Field>
      <FormNumber
        v-if="form.autofocus === 'every'"
        v-model="form.every"
        name="every"
        :label="t('scan.every')"
        :range="counts"
        whole
      />
    </template>
    <template v-else-if="form.kind === 'z_range'">
      <div
        v-for="end in ['from', 'to'] as const"
        :key="end"
        class="places one"
        role="group"
        :aria-label="t(`scan.${end}`)"
        :data-end="end"
      >
        <FormNumber
          :key="`${end}.${taken}`"
          v-model="form.range[end]"
          :name="`range.${end}`"
          :label="t(`scan.${end}`)"
          :range="z"
        />
        <Button :label="t('scan.here')" @click="here((at) => (form.range[end] = at.z))" />
      </div>
      <FormNumber
        v-model="form.range.step"
        name="range.step"
        :label="t('scan.step')"
        :range="steps"
        :step="0.5"
      />
    </template>
    <template v-else>
      <FormNumber
        v-model="form.around.planes"
        name="around.planes"
        :label="t('scan.planes')"
        :range="counts"
        whole
      />
      <FormNumber
        v-model="form.around.step"
        name="around.step"
        :label="t('scan.step')"
        :range="steps"
        :step="0.5"
      />
    </template>
    <FormNumber
      v-model="form.settle"
      name="settle"
      :label="t('scan.settle')"
      :range="{ min: 0, max: LONGEST_SETTLE }"
      :step="10"
    />
    <Field
      data-field="exposure"
      :label="t('scan.exposure')"
      :hint="
        form.exposure === 'live' && liveExposure !== undefined
          ? t('scan.liveNow', { ms: liveExposure })
          : undefined
      "
    >
      <ToggleGroup :model-value="form.exposure" :options="whose" @update:model-value="choose" />
    </Field>
    <FormNumber
      v-if="form.exposure === 'own'"
      v-model="form.exposureMs"
      name="exposureMs"
      :label="t('scan.exposureMs')"
      :range="exposures"
    />
    <Field data-field="straighten" :label="t('scan.straighten')" :hint="t('scan.straightenHint')">
      <Switch v-model="form.straighten" />
    </Field>
    <ScanProject />
  </fieldset>
</template>

<style scoped>
.form {
  display: grid;
  gap: var(--space-3);
  min-inline-size: 0;
  margin: 0;
  padding: 0;
  border: 0;
}

/* A place's fields, and *Here* level with their boxes, whatever is under them. */
.places {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr)) auto;
  align-items: start;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  border: 0;
}

.places.one {
  grid-template-columns: minmax(0, 1fr) auto;
}

.places legend {
  margin-bottom: var(--space-1);
  padding: 0;
  font-weight: var(--weight-semibold);
}

.places > :deep(.button) {
  margin-block-start: calc(1lh + var(--space-1));
}
</style>
