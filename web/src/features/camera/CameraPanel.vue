<script setup lang="ts">
// The camera panel (P4.06a, ADR-0041): the camera's mode, bit depth, binning, exposure, gain,
// trigger and white balance, each set while it streams. What it shows is the camera's
// `configured`, which its socket tells whoever changes it, here, on another page, or in a job;
// nothing is read each second. Each field writes its own property, so a refusal shows at that
// field, in the camera's words; the trigger, which has none of its own, writes the configuration
// with it changed. The choices and ranges are the camera's capabilities (`fields.ts`). While a
// hardware job holds the instrument, the fields wait, as the server refuses them (P4.06c).
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useProperty, useThings } from '../../api/live'
import Field from '../../ui/Field.vue'
import NumberField from '../../ui/NumberField.vue'
import Select from '../../ui/Select.vue'
import {
  binningValue,
  binnings,
  depths,
  exposures,
  figures,
  gains,
  modes,
  readBinning,
  stepFor,
  triggers,
  type Capabilities,
  type Config,
  type Range,
} from './fields'

const props = withDefaults(
  defineProps<{
    /** Whether a hardware job holds the instrument: the fields wait. */
    held?: boolean
  }>(),
  { held: false },
)

/** How often the capabilities are read, ms: they don't change while the server runs. */
const CAPABILITIES_EVERY = 600_000

/** A white balance's gains. */
interface Balance {
  red: number
  green: number
  blue: number
}

const { t } = useI18n()
const things = useThings()
const configured = useProperty('camera', 'configured')
const capabilities = useProperty('camera', 'capabilities', CAPABILITIES_EVERY)
const balance = useProperty('camera', 'white_balance')

const config = computed(
  () => (configured.state.value?.value as Config | null | undefined) ?? undefined,
)
const caps = computed(() => capabilities.state.value?.value as Capabilities | undefined)
const gainsShown = computed(() => balance.state.value?.value as Balance | undefined)
const ready = computed(() => config.value !== undefined && caps.value !== undefined)

const modeOptions = computed(() =>
  caps.value === undefined || config.value === undefined
    ? []
    : modes(caps.value, config.value.bit_depth).map((m) => ({
        value: m.value,
        label: t('camera.modeOption', { ...m.parts, fps: Math.round(m.parts.fps) }),
      })),
)
const depthOptions = computed(() =>
  caps.value === undefined || config.value === undefined
    ? []
    : depths(caps.value, config.value.mode).map((d) => ({
        value: d.value,
        label: t('camera.depthOption', d.parts),
      })),
)
const binningOptions = computed(() =>
  caps.value === undefined
    ? []
    : binnings(caps.value).map((b) => ({
        value: b.value,
        label:
          b.parts.x === 1 && b.parts.y === 1
            ? t('camera.noBinning')
            : t('camera.binningOption', b.parts),
      })),
)
const triggerOptions = computed(() =>
  caps.value === undefined
    ? []
    : triggers(caps.value).map((o) => ({
        value: o.value,
        label: t(`camera.triggers.${o.parts.trigger}`),
      })),
)

/** Why the camera refused the last write to `property`, if it did. */
const refusal = (property: string) => things.thing('camera')?.properties[property]?.refusal

/** Writes `value` to the camera's `property`; a refusal shows at its field. */
async function set(property: string, value: unknown): Promise<void> {
  await things.load()
  await things.thing('camera')?.write(property, value)
}

function setTrigger(value: string): void {
  if (config.value === undefined) return
  void set('config', { ...config.value, trigger: value })
}

function setBinning(value: string): void {
  const binning = readBinning(value)
  if (binning !== undefined) void set('binning', binning)
}

function setBalance(channel: keyof Balance, value: number): void {
  const now = gainsShown.value
  if (now !== undefined) void set('white_balance', { ...now, [channel]: value })
}

const CHANNELS = ['red', 'green', 'blue'] as const

/** A gain as shown: to three places, as the server's balance has many more. */
const shownGain = (gain: number) => Math.round(gain * 1000) / 1000

/** A range, as its hint says it. */
const rangeText = (r: Range) => t('camera.range', { min: figures(r.min), max: figures(r.max) })
</script>

<template>
  <section class="camera" :aria-label="t('camera.title')" data-panel="camera">
    <h2>{{ t('camera.title') }}</h2>
    <p v-if="!ready" class="waiting">{{ t('camera.waiting') }}</p>
    <div v-if="ready && config && caps" class="fields">
      <Field data-field="mode" :label="t('camera.mode')" :error="refusal('mode')">
        <Select
          :disabled="props.held"
          :model-value="String(config.mode)"
          :options="modeOptions"
          @update:model-value="(v: string) => set('mode', Number(v))"
        />
      </Field>
      <Field data-field="bit_depth" :label="t('camera.depth')" :error="refusal('bit_depth')">
        <Select
          :disabled="props.held"
          :model-value="String(config.bit_depth)"
          :options="depthOptions"
          @update:model-value="(v: string) => set('bit_depth', Number(v))"
        />
      </Field>
      <Field
        v-if="binningOptions.length > 1"
        data-field="binning"
        :label="t('camera.binning')"
        :error="refusal('binning')"
      >
        <Select
          :disabled="props.held"
          :model-value="binningValue(config.binning)"
          :options="binningOptions"
          @update:model-value="setBinning"
        />
      </Field>
      <Field
        data-field="exposure"
        :label="t('camera.exposure')"
        :hint="rangeText(exposures(caps))"
        :error="refusal('exposure')"
      >
        <NumberField
          :disabled="props.held"
          :model-value="config.exposure"
          :min="exposures(caps).min"
          :max="exposures(caps).max"
          :step="stepFor(config.exposure)"
          @update:model-value="(v: number) => set('exposure', v)"
        />
      </Field>
      <Field
        data-field="gain"
        :label="t('camera.gain')"
        :hint="rangeText(gains(caps))"
        :error="refusal('gain')"
      >
        <NumberField
          :disabled="props.held"
          :model-value="config.gain"
          :min="gains(caps).min"
          :max="gains(caps).max"
          :step="0.1"
          @update:model-value="(v: number) => set('gain', v)"
        />
      </Field>
      <Field data-field="trigger" :label="t('camera.trigger')" :error="refusal('config')">
        <Select
          :disabled="props.held"
          :model-value="config.trigger"
          :options="triggerOptions"
          @update:model-value="setTrigger"
        />
      </Field>
      <fieldset v-if="gainsShown" class="balance">
        <legend>{{ t('camera.whiteBalance') }}</legend>
        <Field
          v-for="channel in CHANNELS"
          :key="channel"
          :data-field="`white_balance.${channel}`"
          :label="t(`camera.channels.${channel}`)"
          :error="channel === 'red' ? refusal('white_balance') : undefined"
        >
          <NumberField
            :disabled="props.held"
            :model-value="shownGain(gainsShown[channel])"
            :min="0.01"
            :step="0.01"
            @update:model-value="(v: number) => setBalance(channel, v)"
          />
        </Field>
      </fieldset>
    </div>
  </section>
</template>

<style scoped>
.camera {
  display: grid;
  gap: var(--space-3);
}

h2 {
  font-size: var(--font-size-title);
}

.waiting {
  color: var(--text-muted);
}

.fields {
  display: grid;
  gap: var(--space-3);
}

.balance {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  border: 0;
}

.balance legend {
  margin-bottom: var(--space-1);
  padding: 0;
  font-weight: var(--weight-semibold);
}
</style>
