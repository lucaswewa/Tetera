<script setup lang="ts">
// A dataset's frames in deep zoom (P4.08b′ and P4.08b″, ADR-0042), at
// `#/gallery/<dataset>/view/<what>`: the frame numbered `what`, from 1, with what came of it chosen
// to lie over it, each as strongly as asked; or the artifact whose id `what` is, by itself. A
// stack's or a series' frames are gone through by the slider and by Page Up and Page Down, the
// frames either side read ahead. The cursor says where it is in µm, and a scale bar how far that
// is, once a pixel's size is known. A frame may have more over it, and more in the pane, as the
// page that holds this one gives: its slots `over` and `tools`, with the picture's keys (P4.10a′);
// and more under it, `below`, with the tables made of it (P4.10a″). The outlines found in a frame
// are offered over it as its pictures are, and those chosen go to that page to draw, with where
// the picture is clicked (P4.10b), and the table and report of the run that found them; that page
// may centre the frame on an outline (P4.10b′).
import { computed, reactive, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import type { Picture } from '../../api/media'
import { useReading } from '../../api/reading'
import Button from '../../ui/Button.vue'
import Checkbox from '../../ui/Checkbox.vue'
import Field from '../../ui/Field.vue'
import PaneLayout from '../../ui/PaneLayout.vue'
import { barLength, places } from '../../ui/scale'
import ScaleBar from '../../ui/ScaleBar.vue'
import Slider from '../../ui/Slider.vue'
import type { Box, Layer, View } from './deepZoom'
import DeepZoom from './DeepZoom.vue'
import {
  isPicture,
  over,
  pictureOf,
  pixelOf,
  tablesOf,
  type Outlined,
  type Pictured,
  type Result,
} from './layers'

const props = defineProps<{ dataset: string; what: string }>()
const emit = defineEmits<{
  /** A key on the picture, before it acts on it: taken by preventing its default. */
  key: [event: KeyboardEvent]
  /** The outlines chosen to lie over the frame, as they change. */
  outlines: [chosen: Outlined[]]
  /** The picture was clicked, not dragged, at this pixel of it, drawn `scale` CSS pixels to one. */
  picked: [at: { x: number; y: number }, scale: number]
}>()
const { t } = useI18n()
const api = useApi()
const router = useRouter()

const { value: all, unread } = useReading(
  () => props.dataset,
  async (signal) => {
    const id = props.dataset
    const [got, artifacts, results] = await Promise.all([
      act(api, '/datasets/get', { id }, { signal }),
      act(api, '/datasets/artifacts', { id }, { signal }),
      act(api, '/pipeline/results', { dataset: id }, { signal }),
    ])
    const made = await Promise.all(
      results.map(({ dataset }) => act(api, '/datasets/artifacts', { id: dataset.id }, { signal })),
    )
    return {
      ...got,
      artifacts,
      results: results.map((one, k): Result => ({ ...one, artifacts: made[k]! })),
    }
  },
  { bears: ({ dataset, source }) => dataset === props.dataset || source === props.dataset },
)

/** The frame shown, from 0, if `what` is a frame's number. */
const frame = computed(() => (/^[1-9]\d*$/.test(props.what) ? Number(props.what) - 1 : undefined))
const artifact = computed(() => all.value?.artifacts.find(({ info }) => info.id === props.what))
const frames = computed(() => all.value?.info.frames ?? 0)
/** Why there is nothing to show, once the dataset is read. */
const missing = computed(() => {
  if (all.value === undefined) return undefined
  if (frame.value !== undefined) {
    return frame.value < frames.value ? undefined : t('viewer.noFrame', { n: props.what })
  }
  return artifact.value !== undefined && isPicture(artifact.value)
    ? undefined
    : t('viewer.noPicture')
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

/** What can lie over the frame, and of each, whether it does and how strongly. */
const offered = computed(() =>
  all.value === undefined || frame.value === undefined
    ? []
    : over(frame.value, all.value.artifacts, all.value.results),
)
/** The tables made of the frame. */
const tables = computed(() =>
  all.value === undefined || frame.value === undefined
    ? []
    : tablesOf(frame.value, all.value.artifacts, all.value.results),
)
const chosen = reactive<Record<string, boolean>>({})
const strength = reactive<Record<string, number>>({})
const STRENGTH = 0.6

const base = computed((): Layer | undefined => {
  if (missing.value !== undefined || all.value === undefined) return undefined
  const picture: Picture =
    frame.value !== undefined
      ? { dataset: props.dataset, frame: frame.value }
      : pictureOf(artifact.value!)
  return { key: JSON.stringify(picture), picture, opacity: 1 }
})
const layers = computed(() =>
  offered.value
    .filter((one): one is Pictured => one.kind !== 'outlines' && chosen[one.id] === true)
    .map(({ id, picture }) => ({
      key: JSON.stringify(picture),
      picture,
      opacity: strength[id] ?? STRENGTH,
    })),
)
/** The outlines chosen: told as they change, the same ones not told again. */
const outlines = computed(() =>
  offered.value.filter(
    (one): one is Outlined => one.kind === 'outlines' && chosen[one.id] === true,
  ),
)
watch(
  () => outlines.value.map(({ artifact }) => artifact).join(' '),
  () => emit('outlines', outlines.value),
  { immediate: true },
)
const next = computed((): Picture[] => {
  const n = frame.value
  if (n === undefined) return []
  return [n + 1, n - 1]
    .filter((k) => k >= 0 && k < frames.value)
    .map((k) => ({ dataset: props.dataset, frame: k }))
})

/** A pixel's side, µm, if it is known. */
const pixel = computed(() => {
  const size =
    artifact.value !== undefined ? pixelOf(artifact.value) : all.value?.metadata.spec.pixel_size_um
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
// The page that holds it centres the frame on what it shows of it: an outline (P4.10b′).
defineExpose({ look: (box: Box) => zoom.value?.look(box) })

const title = computed(() => {
  if (frame.value !== undefined) {
    return t('viewer.frame', { n: frame.value + 1, of: frames.value })
  }
  if (artifact.value === undefined) return ''
  const { name, frame: of } = artifact.value.info
  return of === null || of === undefined ? name : t('viewer.ofFrame', { name, n: of + 1 })
})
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
        <section v-if="offered.length > 0" class="layers" :aria-label="t('viewer.layers')">
          <h2>{{ t('viewer.layers') }}</h2>
          <ul>
            <li v-for="one in offered" :key="one.id" :data-layer="one.name">
              <label class="layer">
                <Checkbox v-model="chosen[one.id]" />
                {{ one.name }}
                <span class="about">{{ t(`viewer.kinds.${one.kind}`) }}</span>
              </label>
              <Slider
                v-if="chosen[one.id] && one.kind !== 'outlines'"
                :model-value="strength[one.id] ?? STRENGTH"
                :min="0"
                :max="1"
                :step="0.05"
                :label="t('viewer.strength', { name: one.name })"
                :text="
                  t('viewer.percent', { percent: Math.round((strength[one.id] ?? STRENGTH) * 100) })
                "
                @update:model-value="strength[one.id] = $event"
              />
            </li>
          </ul>
        </section>
        <slot v-if="frame !== undefined" name="tools" :pixel="pixel" />
        <div class="zoom">
          <Button :label="t('viewer.nearer')" @click="zoom?.nearer()" />
          <Button :label="t('viewer.farther')" @click="zoom?.farther()" />
          <Button :label="t('viewer.whole')" @click="zoom?.whole()" />
        </div>
        <p class="keys">
          {{ t('viewer.keys') }}
          <template v-if="frame !== undefined && frames > 1">{{ t('viewer.framesKeys') }}</template>
        </p>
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
        @key="emit('key', $event)"
        @picked="(at, scale) => emit('picked', at, scale)"
        @keydown.page-up.prevent="step(-1)"
        @keydown.page-down.prevent="step(1)"
      >
        <template #default="{ view, size, zoomAt }">
          <slot
            v-if="frame !== undefined"
            name="over"
            :view="view"
            :size="size"
            :zoom-at="zoomAt"
            :pixel="pixel"
          />
          <!-- Over what lies over the picture, so as to be read; it takes no pointer. -->
          <ScaleBar v-if="bar(view)" v-bind="bar(view)!" />
        </template>
      </DeepZoom>
      <slot v-if="frame !== undefined" name="below" :pixel="pixel" :tables="tables" />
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
  grid-template-rows: minmax(0, 1fr) auto auto;
  gap: var(--space-3);
  block-size: 100%;
}

.frames,
.layers ul {
  display: grid;
  gap: var(--space-2);
}

.steps,
.zoom {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.layers {
  display: grid;
  gap: var(--space-2);
}

.layers ul {
  margin: 0;
  padding: 0;
  list-style: none;
}

.layer {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.about,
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
