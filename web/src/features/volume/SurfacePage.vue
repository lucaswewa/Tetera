<script setup lang="ts">
// A depth map as a surface (P4.10c″, ADR-0042), at `#/gallery/<dataset>/surface/<map>`: read
// whole, as its own samples, through the volume routes, which read an image of one channel as a
// volume of one plane; kept by the page as volumes are. Its mesh is built by the page, its gaps
// left out, and drawn by VTK.js, loaded in the volume's chunk the first time; its heights
// exaggerated, at first so that the range where they mostly lie, their hundredth to their
// ninety-ninth, is a quarter of the map's narrower side; coloured by a preset over that range.
// The map is shown below it as an image, through the same colours, its gaps clear; and beside the
// map, its profile along a line drawn on it (P4.10c‴), across its middle to begin with, drawn by
// the pointer and moved by the arrows. Without WebGL2, the image and the profile alone, and why,
// and VTK.js not loaded.
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { volumeMeta, type Voxels } from '../../api/media'
import { useReading } from '../../api/reading'
import Field from '../../ui/Field.vue'
import PaneLayout from '../../ui/PaneLayout.vue'
import Select from '../../ui/Select.vue'
import Slider from '../../ui/Slider.vue'
import CameraControls from './CameraControls.vue'
import { steer } from './keys'
import ProfileChart from './ProfileChart.vue'
import { middleOf, movedBy, pixelAt, profileOf, type Line, type Pixel } from './profile'
import { PRESETS, rangeOf, type Preset } from './presets'
import { readVolume } from './read'
import type { Relief } from './relief'
import { spacingOf, type Rgb } from './render'
import { hasWebgl2 } from './slices'
import {
  exaggerationFor,
  gapsOf,
  mapPixelsOf,
  meshOf,
  MOST_EXAGGERATION,
  spreadOf,
  type Mesh,
  type Sides,
} from './surface'

/** `scheme`: the theme's, light or dark, as the app has it; the surface is drawn on its background. */
const props = defineProps<{ dataset: string; what: string; scheme?: string | undefined }>()
const { t } = useI18n()
const api = useApi()

const { value: about, unread } = useReading(
  () => `${props.dataset} ${props.what}`,
  async (signal) => {
    const [got, artifacts, meta] = await Promise.all([
      act(api, '/datasets/get', { id: props.dataset }, { signal }),
      act(api, '/datasets/artifacts', { id: props.dataset }, { signal }),
      volumeMeta(api, props.what, { signal }),
    ])
    const named = artifacts.find(({ info }) => info.id === props.what)?.info.name
    return { dataset: got.info.name, name: named ?? props.what, meta }
  },
  { bears: ({ dataset }) => dataset === props.dataset },
)

/** The map as read: its heights, its sides, a pixel's, µm, its heights' range, where they mostly
 * lie, which the colours span, and its gaps. */
interface Map {
  readonly id: string
  readonly heights: Voxels['samples']
  readonly sides: Sides
  readonly spacing: Sides
  readonly range: [number, number]
  readonly spread: [number, number]
  readonly gaps: number
}

const stage = useTemplateRef('stage')
const image = useTemplateRef('image')
const relief = shallowRef<Relief>()
const map = shallowRef<Map>()
const mesh = shallowRef<Mesh>()
const failed = ref<string>()
const preset = ref<Preset>('coolWarm')
const exaggeration = ref(1)
/** The line on the map whose profile is charted, and the sample chosen along it. */
const line = shallowRef<Line>()
const chosen = ref<number>()

/** Whether the surface can be drawn here; if not, the map's image is shown alone. */
const webgl = hasWebgl2()

const presets = computed(() =>
  PRESETS.map((value) => ({ value, label: t(`volume.presets.${value}`) })),
)
/** A length, µm, to six figures at most, without a binary fraction's tail. */
const um = (value: number) => String(Number(value.toPrecision(6)))
const facts = computed(() => {
  const [meta, read] = [about.value?.meta, map.value]
  if (meta === undefined) return []
  const [w, h] = meta.levels[0]!.size
  const all: [string, string][] = [['size', t('surface.pixels', { w, h })]]
  const side = meta.pixel_size_um
  all.push([
    'pixel',
    side !== null && side > 0 ? t('surface.um', { um: um(side) }) : t('volume.unknown'),
  ])
  if (read !== undefined) {
    const [lo, hi] = read.range
    all.push(['heights', t('surface.heights', { lo: um(lo), hi: um(hi) })])
    const share = (100 * read.gaps) / (read.sides[0] * read.sides[1])
    all.push(['gaps', t('surface.gapsOf', { n: read.gaps, percent: share.toPrecision(2) })])
  }
  if (mesh.value !== undefined) {
    const { stride, squares } = mesh.value
    all.push(['mesh', t('surface.meshOf', { stride, squares })])
  }
  return all
})

/** The stage's background, as the theme has it: what is drawn behind the surface. */
function backdrop(element: HTMLElement): Rgb {
  const [r = 0, g = 0, b = 0] = (getComputedStyle(element).backgroundColor.match(/[\d.]+/g) ?? [])
    .slice(0, 3)
    .map(Number)
  return [r / 255, g / 255, b / 255]
}

let stop: AbortController | undefined
let observer: ResizeObserver | undefined

/** Reads the map whole, as its own samples; then paints its image, and draws its surface. */
async function draw(): Promise<void> {
  const meta = about.value?.meta
  if (meta === undefined) return
  stop?.abort()
  const mine = new AbortController()
  stop = mine
  try {
    // One level, as an image has: the whole of it; and VTK.js, where there is WebGL2 to draw with.
    const [{ voxels }, wrapper] = await Promise.all([
      readVolume(api, meta, Infinity, mine.signal),
      webgl ? import('./relief') : undefined,
    ])
    // Given up, as the page was left or another map asked for.
    if (mine.signal.aborted) return
    const { size, voxelUm } = voxels.header
    const [sx, sy] = spacingOf(voxelUm)
    const read: Map = {
      id: meta.id,
      heights: voxels.samples,
      sides: [size[0], size[1]],
      spacing: [sx, sy],
      range: rangeOf(voxels.samples),
      spread: spreadOf(voxels.samples),
      gaps: gapsOf(voxels.samples),
    }
    exaggeration.value = exaggerationFor(read.spread, [size[0] * sx, size[1] * sy])
    map.value = read
    line.value = middleOf(read.sides)
    chosen.value = undefined
    failed.value = undefined
    paint()
    if (wrapper === undefined) return
    // The stage is there wherever there is WebGL2.
    const element = stage.value!
    const built = meshOf(read.heights, read.sides, read.spacing)
    const opened = relief.value ?? wrapper.openRelief(element, backdrop(element))
    relief.value = opened
    mesh.value = built
    opened.exaggerate(exaggeration.value)
    opened.show(built, read.spread, preset.value)
  } catch (e) {
    if (mine.signal.aborted) return
    failed.value = e instanceof Error ? e.message : String(e)
  }
}

/** Whether a pixel's size is known, so that the profile's distances are µm. */
const known = computed(() => {
  const side = about.value?.meta.pixel_size_um
  return side !== null && side !== undefined && side > 0
})
const profile = computed(() => {
  const [read, drawn] = [map.value, line.value]
  if (read === undefined || drawn === undefined) return undefined
  return profileOf(read.heights, read.sides, read.spacing, drawn)
})
/** The sample chosen, to be marked on the map. */
const marked = computed(() =>
  chosen.value === undefined ? undefined : profile.value?.samples[chosen.value],
)
/** The line, said. */
const lineSaid = computed(() => {
  const drawn = line.value
  if (drawn === undefined) return t('surface.image', { name: about.value?.name ?? '' })
  const [[x0, y0], [x1, y1]] = [drawn.from, drawn.to]
  return t('surface.profile.line', { x0, y0, x1, y1 })
})

/** Where the pointer began the line it draws, while it draws one. */
let begun: Pixel | undefined
/** The map's pixel under `event`'s pointer. */
function pixelOf(event: PointerEvent): Pixel | undefined {
  const read = map.value
  if (read === undefined) return undefined
  const box = (event.currentTarget as HTMLElement).getBoundingClientRect()
  return pixelAt(event.clientX - box.left, event.clientY - box.top, box, read.sides)
}
/** A line begun where the map is pressed. */
function press(event: PointerEvent): void {
  const at = pixelOf(event)
  if (at === undefined) return
  ;(event.currentTarget as HTMLElement).setPointerCapture?.(event.pointerId)
  begun = at
  line.value = { from: at, to: at }
  chosen.value = undefined
}
/** The line drawn on to the pointer. */
function drag(event: PointerEvent): void {
  if (begun === undefined) return
  const at = pixelOf(event)
  if (at === undefined) return
  line.value = { from: begun, to: at }
}
function release(): void {
  begun = undefined
}
/** The line moved by the arrows: a pixel, or ten with Shift. */
function nudge(event: KeyboardEvent): void {
  const [read, drawn] = [map.value, line.value]
  const step = event.shiftKey ? 10 : 1
  const by = (
    {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, -step],
      ArrowDown: [0, step],
    } as Record<string, [number, number]>
  )[event.key]
  if (read === undefined || drawn === undefined || by === undefined) return
  event.preventDefault()
  line.value = movedBy(drawn, by[0], by[1], read.sides)
}

/** Paints the map's image through the preset's colours. */
function paint(): void {
  const [read, canvas] = [map.value, image.value]
  const pen = canvas?.getContext('2d') ?? undefined
  if (read === undefined || canvas === null || pen === undefined) return
  const [w, h] = read.sides
  canvas.width = w
  canvas.height = h
  const picture = pen.createImageData(w, h)
  picture.data.set(mapPixelsOf(read.heights, read.sides, read.spread, preset.value))
  pen.putImageData(picture, 0, 0)
}

watch(
  () => about.value?.meta,
  (meta, before) => {
    if (meta === undefined || meta.id === before?.id) return
    void draw()
  },
)
watch(preset, (now) => {
  paint()
  relief.value?.see(now)
})
watch(exaggeration, (now) => relief.value?.exaggerate(now))
watch(
  () => props.scheme,
  () => {
    if (stage.value !== null) relief.value?.background(backdrop(stage.value))
  },
  { flush: 'post' },
)

onMounted(() => {
  if (stage.value !== null) {
    observer = new ResizeObserver(() => relief.value?.resize())
    observer.observe(stage.value)
  }
  void draw()
})
onBeforeUnmount(() => {
  stop?.abort()
  observer?.disconnect()
  relief.value?.close()
})
</script>

<template>
  <PaneLayout>
    <template #pane>
      <p>
        <a :href="`#/gallery/${dataset}`">{{
          about ? t('volume.back', { name: about.dataset }) : t('volume.backToIt')
        }}</a>
      </p>
      <h1>{{ about?.name ?? t('surface.opening') }}</h1>
      <p v-if="unread" class="unread" role="alert">{{ t('surface.unread', { why: unread }) }}</p>
      <p v-if="failed" class="unread" role="alert">{{ t('volume.failed', { why: failed }) }}</p>
      <p v-if="!webgl" class="about" role="note">{{ t('surface.noWebgl') }}</p>
      <dl v-if="facts.length > 0" class="facts">
        <template v-for="[name, value] in facts" :key="name">
          <dt>{{ t(`surface.facts.${name}`) }}</dt>
          <dd :data-fact="name">{{ value }}</dd>
        </template>
      </dl>
      <section v-if="map" class="seen" :aria-label="t('volume.seen')">
        <h2>{{ t('volume.seen') }}</h2>
        <Field :label="t('volume.preset')">
          <Select v-model="preset" :options="presets" />
        </Field>
        <Field v-if="relief" :label="t('surface.exaggeration')">
          <Slider
            v-model="exaggeration"
            :min="1"
            :max="MOST_EXAGGERATION"
            :step="1"
            :text="t('surface.times', { n: exaggeration })"
          />
        </Field>
      </section>
      <CameraControls
        v-if="relief"
        :view="relief"
        :reset="t('surface.reset')"
        :keys="t('surface.keys')"
      />
    </template>
    <div class="views" :class="{ flat: !webgl }">
      <div
        v-if="webgl"
        ref="stage"
        class="stage"
        tabindex="0"
        role="img"
        :aria-label="t('surface.label', { name: about?.name ?? '' })"
        :aria-busy="mesh === undefined && !failed"
        @keydown="steer(relief, $event)"
      >
        <p v-if="mesh === undefined && !failed && !unread" class="reading">
          {{ t('surface.reading') }}
        </p>
      </div>
      <div class="below">
        <figure class="map">
          <div
            class="drawn"
            tabindex="0"
            role="group"
            :aria-label="lineSaid"
            @pointerdown="press"
            @pointermove="drag"
            @pointerup="release"
            @pointercancel="release"
            @keydown="nudge"
          >
            <canvas
              ref="image"
              role="img"
              :aria-label="t('surface.image', { name: about?.name ?? '' })"
              :data-drawn="map?.id"
            />
            <svg
              v-if="map && line"
              class="line"
              :viewBox="`0 0 ${map.sides[0]} ${map.sides[1]}`"
              preserveAspectRatio="xMinYMin meet"
              aria-hidden="true"
              :data-line="`${line.from} ${line.to}`"
            >
              <g v-for="kind in ['halo', 'stroke']" :key="kind" :class="kind">
                <line
                  :x1="line.from[0] + 0.5"
                  :y1="line.from[1] + 0.5"
                  :x2="line.to[0] + 0.5"
                  :y2="line.to[1] + 0.5"
                />
                <line
                  v-if="marked"
                  class="marked"
                  :x1="marked.x + 0.5"
                  :y1="marked.y + 0.5"
                  :x2="marked.x + 0.5"
                  :y2="marked.y + 0.5"
                />
              </g>
            </svg>
          </div>
          <figcaption>{{ t('surface.imageOf') }} {{ t('surface.profile.keys') }}</figcaption>
        </figure>
        <ProfileChart v-if="profile" v-model:chosen="chosen" :profile="profile" :known="known" />
      </div>
    </div>
  </PaneLayout>
</template>

<style scoped>
/* The surface above, wide as 3D wants; the map's image in a strip below it. */
.views {
  display: grid;
  grid-template-rows: minmax(0, 3fr) minmax(0, 2fr);
  block-size: 100%;
  min-block-size: 0;
  overflow: hidden;
  background: var(--surface-rail);
}

.views.flat {
  grid-template-rows: minmax(0, 1fr);
}

.stage {
  position: relative;
  min-block-size: 0;
  overflow: hidden;
  background: var(--surface-rail);
}

.stage:focus-visible {
  outline-offset: calc(-2 * var(--focus-width));
}

.reading {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  margin: 0;
  color: var(--text-muted);
}

/* The map, and its profile beside it. */
.below {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: var(--space-4);
  min-block-size: 0;
  padding: var(--space-4);
  overflow: hidden;
  border-block-start: 1px solid var(--line-hairline);
}

.flat .below {
  border-block-start: none;
}

.map {
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto;
  gap: var(--space-2);
  min-block-size: 0;
  margin: 0;
}

/* The map as large as its place holds it, from its top left, its pixels as they are; the line
   over it, drawn alike. */
.drawn {
  position: relative;
  min-block-size: 0;
  cursor: crosshair;
  touch-action: none;
}

.drawn > * {
  position: absolute;
  inset: 0;
  inline-size: 100%;
  block-size: 100%;
}

.drawn canvas {
  object-fit: contain;
  object-position: left top;
  image-rendering: pixelated;
}

.line {
  overflow: visible;
  pointer-events: none;
}

.line line {
  stroke-linecap: round;
  vector-effect: non-scaling-stroke;
}

.halo {
  stroke: var(--overlay-halo);
  stroke-width: 4;
}

.stroke {
  stroke: var(--overlay-line);
  stroke-width: 2;
}

.halo .marked {
  stroke-width: 11;
}

.stroke .marked {
  stroke-width: 7;
}

figcaption {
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

.seen {
  display: grid;
  gap: var(--space-2);
}

.about {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.unread {
  color: var(--danger);
}
</style>
