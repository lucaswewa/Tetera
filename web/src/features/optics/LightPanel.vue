<script setup lang="ts">
// The light panel (P4.06c, ADR-0041): the light on or off, its intensity in per cent, and its
// colour temperature within the channel's range, when it has one. What it shows is the light's
// `state`, which its socket tells whoever changes it, here, on another page, or in a job, as
// calibration's dark does. Each field writes its own property, so a refusal, a hardware job's
// among them, shows at that field, in the server's words. A light that doesn't dim has no
// intensity to set; one whose colour temperature is its own, until set, shows the field empty.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useProperty, useThings } from '../../api/live'
import Field from '../../ui/Field.vue'
import NumberField from '../../ui/NumberField.vue'
import Switch from '../../ui/Switch.vue'
import { channelOf, percent, type LightCapabilities, type LightState } from './optics'

const props = withDefaults(
  defineProps<{
    /** Whether a hardware job holds the instrument: the controls wait. */
    held?: boolean
  }>(),
  { held: false },
)

/** How often the capabilities are read, ms: they don't change while the server runs. */
const CAPABILITIES_EVERY = 600_000

const { t } = useI18n()
const things = useThings()
const capabilities = useProperty('illumination', 'capabilities', CAPABILITIES_EVERY)
const told = useProperty('illumination', 'state')

const channel = computed(() => {
  const caps = capabilities.state.value?.value as LightCapabilities | undefined
  return caps === undefined ? undefined : channelOf(caps)
})
const state = computed(
  () => (told.state.value?.value as LightState | null | undefined) ?? undefined,
)
const kelvin = computed(() => channel.value?.colour_temperature_k ?? undefined)

/** Why the light refused the last write to `property`, if it did. */
const refusal = (property: string) => things.thing('illumination')?.properties[property]?.refusal

/** Writes `value` to the light's `property`; a refusal shows at its field. */
async function set(property: string, value: unknown): Promise<void> {
  await things.load()
  await things.thing('illumination')?.write(property, value)
}
</script>

<template>
  <section class="light" :aria-label="t('light.title')" data-panel="light">
    <h2>{{ t('light.title') }}</h2>
    <p v-if="channel === undefined || state === undefined" class="waiting">
      {{ t('light.waiting') }}
    </p>
    <div v-else class="fields">
      <Field data-field="on" :label="t('light.on')" :error="refusal('on')">
        <Switch
          :model-value="state.on"
          :disabled="props.held"
          @update:model-value="(v: boolean) => set('on', v)"
        />
      </Field>
      <Field
        v-if="channel.dimmable"
        data-field="intensity"
        :label="t('light.intensity')"
        :hint="t('light.range', { min: 0, max: 100 })"
        :error="refusal('intensity')"
      >
        <NumberField
          :model-value="percent(state.intensity)"
          :min="0"
          :max="100"
          :step="1"
          :disabled="props.held"
          @update:model-value="(v: number) => set('intensity', v / 100)"
        />
      </Field>
      <Field
        v-if="kelvin"
        data-field="colour_temperature"
        :label="t('light.temperature')"
        :hint="t('light.range', { min: kelvin.min, max: kelvin.max })"
        :error="refusal('colour_temperature')"
      >
        <NumberField
          :model-value="state.colour_temperature_k ?? Number.NaN"
          :min="kelvin.min"
          :max="kelvin.max"
          :step="100"
          :placeholder="t('light.own')"
          :disabled="props.held"
          @update:model-value="(v: number) => set('colour_temperature', v)"
        />
      </Field>
    </div>
  </section>
</template>

<style scoped>
.light {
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
</style>
