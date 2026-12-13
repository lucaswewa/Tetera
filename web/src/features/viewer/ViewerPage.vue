<script setup lang="ts">
// A dataset's frames in deep zoom (P4.08b′, ADR-0042), at `#/gallery/<dataset>/view/<what>`: the
// frame numbered `what`, from 1. A stack's or a series' frames are gone through by the slider and
// by Page Up and Page Down, the frames either side read ahead. The cursor says where it is in µm,
// and a scale bar how far that is, once a pixel's size is known.
import { computed, ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import type { Picture } from '../../api/media'
import { useReading } from '../../api/reading'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import PaneLayout from '../../ui/PaneLayout.vue'
import { barLength, places } from '../../ui/scale'
import ScaleBar from '../../ui/ScaleBar.vue'
import Slider from '../../ui/Slider.vue'
import type { Layer, View } from './deepZoom'
import DeepZoom from './DeepZoom.vue'

const props = defineProps<{ dataset: string; what: string }>()
const { t } = useI18n()
const api = useApi()
const router = useRouter()

const { value: all, unread } = useReading(
  () => props.dataset,
  (signal) => act(api, '/datasets/get', { id: props.dataset }, { signal }),
  { bears: ({ dataset }) => dataset === props.dataset },
)

/** The frame shown, from 0, if `what` is a frame's number. */
const frame = computed(() => (/^[1-9]\d*$/.test(props.what) ? Number(props.what) - 1 : undefined))
const frames = computed(() => all.value?.info.frames ?? 0)
/** Why there is nothing to show, once the dataset is read. */
const missing = computed(() => {
  if (all.value === undefined) return undefined
  return frame.value !== undefined && frame.value < frames.value
    ? undefined
    : t('viewer.noFrame', { n: props.what })
})

/** One frame's record, for its name and where it was taken. */
const record = useReading(
  () => (frame.value === undefined ? undefined : `${props.dataset}/${frame.value}`),
  async (signal) => {
    const [one] = await act(
      api,
      '/datasets/frames',
      { id: props.dataset, from: frame.value!, count: 1 },
      { signal },
    )
    return one
  },
  { bears: () => false },
)

const go = (n: number) =>
  router.replace({ name: 'viewer', params: { dataset: props.dataset, what: String(n + 1) } })
const step = (by: number) => {
  if (frame.value === undefined) return
  const to = Math.min(frames.value - 1, Math.max(0, frame.value + by))
  if (to !== frame.value) void go(to)
}

const base = computed((): Layer | undefined => {
  if (all.value === undefined || missing.value !== undefined || frame.value === undefined) {
    return undefined
  }
  const picture: Picture = { dataset: props.dataset, frame: frame.value }
  return { key: JSON.stringify(picture), picture, opacity: 1 }
})
/** Nothing lies over a frame yet (P4.08b″). */
const layers: readonly Layer[] = []
const next = computed((): Picture[] => {
  const n = frame.value
  if (n === undefined) return []
  return [n + 1, n - 1]
    .filter((k) => k >= 0 && k < frames.value)
    .map((k) => ({ dataset: props.dataset, frame: k }))
})

/** A pixel's side, µm, if it is known. */
const pixel = computed(() => {
  const size = all.value?.metadata.spec.pixel_size_um
  return size !== undefined && size !== null && size > 0 ? size : undefined
})
const cursor = ref<{ x: number; y: number }>()
const where = computed(() => {
  if (cursor.value === undefined) return ''
  const { x, y } = cursor.value
  if (pixel.value === undefined) {
    return t('viewer.pixels', { x: Math.floor(x), y: Math.floor(y) })
  }
  const n = places(pixel.value)
  return t('viewer.um', { x: (x * pixel.value).toFixed(n), y: (y * pixel.value).toFixed(n) })
})
const bar = (view: View) => {
  if (pixel.value === undefined) return undefined
  const length = barLength(pixel.value / view.scale)
  if (length === undefined) return undefined
  const text =
    length >= 1_000
      ? t('viewer.mm', { length: (length / 1_000).toLocaleString() })
      : t('viewer.length', { length: length.toLocaleString() })
  return {
    length,
    width: (length / pixel.value) * view.scale,
    text,
    label: t('viewer.scale', { length: text }),
  }
}

const failed = ref<string>()
const zoom = useTemplateRef('zoom')

const title = computed(() =>
  frame.value === undefined ? '' : t('viewer.frame', { n: frame.value + 1, of: frames.value }),
)
const facts = computed(() => {
  const one = record.value.value
  if (one === undefined || frame.value === undefined) return []
  const z = one.meta.position?.z
  return [
    ['name', one.name ?? ''],
    ['z', z === undefined ? '' : t('viewer.length', { length: z.toFixed(2) })],
  ].filter(([, value]) => value !== '')
})
</script>

<template>
  <PaneLayout>
    <template #pane>
      <p>
        <a :href="`#/gallery/${dataset}`">{{
          all ? t('viewer.back', { name: all.info.name }) : t('viewer.backToIt')
        }}</a>
      </p>
      <h1>{{ all?.info.name ?? t('viewer.opening') }}</h1>
      <p v-if="unread" class="unread" role="alert">{{ t('viewer.unread', { why: unread }) }}</p>
      <p v-if="missing" class="unread" role="alert">{{ missing }}</p>
      <template v-if="base">
        <h2>{{ title }}</h2>
        <div v-if="frame !== undefined && frames > 1" class="frames">
          <Field :label="t('viewer.frames')">
            <Slider
              :model-value="frame + 1"
              :min="1"
              :max="frames"
              :text="t('viewer.frame', { n: frame + 1, of: frames })"
              @update:model-value="go($event - 1)"
            />
          </Field>
          <div class="steps">
            <Button :label="t('viewer.before')" :disabled="frame === 0" @click="step(-1)" />
            <Button :label="t('viewer.after')" :disabled="frame === frames - 1" @click="step(1)" />
          </div>
        </div>
        <dl v-if="facts.length > 0" class="facts">
          <template v-for="[name, value] in facts" :key="name">
            <dt>{{ t(`viewer.facts.${name}`) }}</dt>
            <dd :data-fact="name">{{ value }}</dd>
          </template>
        </dl>
        <div class="zoom">
          <Button :label="t('viewer.nearer')" @click="zoom?.nearer()" />
          <Button :label="t('viewer.farther')" @click="zoom?.farther()" />
          <Button :label="t('viewer.whole')" @click="zoom?.whole()" />
        </div>
        <p class="keys">{{ t('viewer.keys') }}</p>
      </template>
    </template>
    <div v-if="base" class="stage">
      <DeepZoom
        :key="dataset"
        ref="zoom"
        class="picture"
        :label="t('viewer.label', { what: title })"
        :base="base"
        :layers="layers"
        :next="next"
        :data-shown="base.key"
        @cursor="cursor = $event"
        @failed="failed = $event"
        @keydown.page-up.prevent="step(-1)"
        @keydown.page-down.prevent="step(1)"
      >
        <template #default="{ view }">
          <ScaleBar v-if="bar(view)" v-bind="bar(view)!" />
        </template>
      </DeepZoom>
      <p class="status">
        <span v-if="failed" class="unread" role="alert">{{
          t('viewer.failed', { why: failed })
        }}</span>
        <span class="where" data-cursor>{{ where }}</span>
      </p>
    </div>
  </PaneLayout>
</template>

<style scoped>
.stage {
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto;
  gap: var(--space-3);
  block-size: 100%;
}

.frames {
  display: grid;
  gap: var(--space-2);
}

.steps,
.zoom {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.keys {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.facts {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  gap: var(--space-1) var(--space-4);
  margin: 0;
}

dd {
  margin: 0;
  font-variant-numeric: tabular-nums;
}

.status {
  display: flex;
  justify-content: space-between;
  gap: var(--space-4);
  min-block-size: 1lh;
  margin: 0;
  font-variant-numeric: tabular-nums;
}

.unread {
  color: var(--danger);
}
</style>
