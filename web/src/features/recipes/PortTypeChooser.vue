<script setup lang="ts">
// An input's type (P4.09a′): its kind; an image's channels and samples, as a recipe's input
// leaves nothing open; an encoded value's format.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import Field from '../../ui/Field.vue'
import Select from '../../ui/Select.vue'
import type { PortType } from './recipe'

defineProps<{ name: string }>()
const type = defineModel<PortType>({ required: true })
const { t } = useI18n()

const KINDS = ['raw', 'image', 'encoded', 'scalar', 'table'] as const
const kinds = KINDS.map((value) => ({ value, label: t(`recipes.kinds.${value}`) }))
const channels = ['1', '3'].map((value) => ({
  value,
  label: t(`recipes.channelsOf.${value}`),
}))
const samples = ['u8', 'u16', 'f32'].map((value) => ({
  value,
  label: t(`recipes.samples.${value}`),
}))

/** A kind's type as it starts: an image of three 16-bit channels, as a frame made colour is. */
function startOf(kind: string): PortType {
  if (kind === 'image') return { kind: 'image', channels: 3, sample: 'u16' }
  if (kind === 'encoded') return { kind: 'encoded', format: 'jpeg' }
  return { kind } as PortType
}

const kind = computed({
  get: () => type.value.kind,
  set: (now) => (type.value = startOf(now)),
})
const image = computed(() => (type.value.kind === 'image' ? type.value : undefined))
const channel = computed({
  get: () => String(image.value?.channels ?? ''),
  set: (now) => image.value && (type.value = { ...image.value, channels: Number(now) }),
})
const sample = computed({
  get: () => image.value?.sample ?? '',
  set: (now) =>
    image.value && (type.value = { ...image.value, sample: now as 'u8' | 'u16' | 'f32' }),
})
</script>

<template>
  <div class="port-type" role="group" :aria-label="t('recipes.type') + ', ' + name">
    <Field :label="t('recipes.type')">
      <Select v-model="kind" :options="kinds" />
    </Field>
    <template v-if="image">
      <Field :label="t('recipes.channels')">
        <Select v-model="channel" :options="channels" />
      </Field>
      <Field :label="t('recipes.sample')">
        <Select v-model="sample" :options="samples" />
      </Field>
    </template>
    <Field v-else-if="type.kind === 'encoded'" :label="t('recipes.format')">
      <Select
        :model-value="type.format"
        :options="[{ value: 'jpeg', label: t('recipes.formats.jpeg') }]"
        readonly
      />
    </Field>
  </div>
</template>

<style scoped>
.port-type {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
