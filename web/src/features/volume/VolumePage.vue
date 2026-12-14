<script setup lang="ts">
// A volume in 3D (P4.10c, ADR-0042), at `#/gallery/<dataset>/3d/<volume>`: read as one brick at
// the level that fits the view, kept by the page within its budget, and ray-cast by VTK.js, loaded
// in its own chunk the first time. Seen through a colour map chosen from presets and an opacity
// ramp, its ends first where half its voxels are clear and the top hundredth dense; turned and
// zoomed by the pointer, the arrows and the pane's buttons; read again at another level as the
// stage's size calls for one; what was read, at which level, and what the page keeps, in the pane.
// Or looked through (P4.10c′): its three slices, through a point a click or the pane's sliders
// move; and clipped by a box, each of its six sides moved on its own. Without WebGL2, the slices
// alone, and why.
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  reactive,
  ref,
  shallowRef,
  useTemplateRef,
  watch,
} from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { volumeMeta, type Triple } from '../../api/media'
import { useReading } from '../../api/reading'
import { bytes } from '../../ui/bytes'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import PaneLayout from '../../ui/PaneLayout.vue'
import Select from '../../ui/Select.vue'
import Slider from '../../ui/Slider.vue'
import ToggleGroup from '../../ui/ToggleGroup.vue'
import { levelFor } from './level'
import { kept, readVolume, type Read } from './read'
import { firstRamp, PRESETS, SEEN, type Seen } from './presets'
import type { Rgb, Scene } from './render'
import {
  AXES,
  hasWebgl2,
  indexOf,
  layoutOf,
  middleOf,
  moved,
  planeOf,
  sliceLevelFor,
  type Axis,
  type Size,
} from './slices'
import SlicesView from './SlicesView.vue'

/** `scheme`: the theme's, light or dark, as the app has it; the volume is drawn on its background. */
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

const views = useTemplateRef('views')
const stage = useTemplateRef('stage')
const scene = shallowRef<Scene>()
const read = shallowRef<Read>()
const failed = ref<string>()
const used = ref(kept.used)
const seen = reactive<{ -readonly [K in keyof Seen]: Seen[K] }>({ ...SEEN })
const colour = computed(() => about.value?.meta.channels === 3)

/** Whether the volume can be drawn in 3D here; if not, its slices are shown alone. */
const webgl = hasWebgl2()
const shown = ref<'volume' | 'slices'>(webgl ? 'volume' : 'slices')
const choices = computed(() =>
  (['volume', 'slices'] as const).map((value) => ({ value, label: t(`volume.views.${value}`) })),
)

/** The point the slices cross at, in the finest level's voxels: the middle, to begin with. */
const point = ref<Triple>()
/** The room the stage has, CSS pixels. */
const room = ref<Size>({ width: 0, height: 0 })
/** The space between the slices, CSS pixels. */
const GAP = 8
/** The volume's sides, µm: its voxels' where they are known, else 1. */
const extent = computed(() => {
  const meta = about.value?.meta
  if (meta === undefined) return undefined
  const um = [meta.pixel_size_um, meta.pixel_size_um, meta.z_step_um].map((s) =>
    s !== null && s > 0 ? s : 1,
  )
  return meta.levels[0]!.size.map((n, k) => n * um[k]!) as Triple
})
const layout = computed(() =>
  extent.value === undefined ? undefined : layoutOf(extent.value, room.value, GAP),
)
/** The slices' level, the finest that fits the view from above. */
const sliceLevel = computed(() => {
  const [meta, views] = [about.value?.meta, layout.value?.views]
  if (meta === undefined || views === undefined) return 0
  return sliceLevelFor(meta.levels, Math.max(views.z.width, views.z.height) * devicePixelRatio)
})
const sliceAt = computed(() => about.value?.meta.levels[sliceLevel.value])
/** Moves the point to plane `plane` across `axis`, at the slices' level. */
function across(axis: Axis, plane: number) {
  // Its sliders are shown only once there is a point, at a level.
  point.value = moved(point.value!, sliceAt.value!, { [axis]: plane })
}

/** The box the volume is clipped to: each side from 0 to 1 along its axis. */
const box = reactive<{ from: Triple; to: Triple }>({ from: [0, 0, 0], to: [1, 1, 1] })
/** The box's sides, as the pane lists them. */
const SIDES = AXES.flatMap((axis) =>
  (['from', 'to'] as const).map((side) => ({ axis, side, k: indexOf(axis) })),
)

const presets = computed(() =>
  PRESETS.map((preset) => ({ value: preset, label: t(`volume.presets.${preset}`) })),
)
const facts = computed(() => {
  const meta = about.value?.meta
  if (meta === undefined) return []
  const [w, h, d] = meta.levels[0]!.size
  const all: [string, string][] = [['size', t('volume.voxels', { w, h, d })]]
  if (read.value !== undefined) {
    const { level, voxels } = read.value
    const [lw, lh, ld] = voxels.header.size
    all.push(['drawn', t('volume.level', { n: level, w: lw, h: lh, d: ld })])
    const [x, y, z] = voxels.header.voxelUm
    all.push([
      'voxel',
      [x, y, z].every((um) => um > 0)
        ? t('volume.um', { x: x.toPrecision(3), y: y.toPrecision(3), z: z.toPrecision(3) })
        : t('volume.unknown'),
    ])
  }
  if (shown.value === 'slices' && sliceAt.value !== undefined) {
    const [sw, sh, sd] = sliceAt.value.size
    all.push(['sliced', t('volume.level', { n: sliceLevel.value, w: sw, h: sh, d: sd })])
  }
  all.push(['kept', t('volume.keptOf', { used: bytes(used.value), budget: bytes(kept.budget) })])
  return all
})

/** The stage's background, as the theme has it: what is drawn behind the volume. */
function backdrop(element: HTMLElement): Rgb {
  const [r = 0, g = 0, b = 0] = (getComputedStyle(element).backgroundColor.match(/[\d.]+/g) ?? [])
    .slice(0, 3)
    .map(Number)
  return [r / 255, g / 255, b / 255]
}

/** The stage's longer side, device pixels. */
function pixelsOf(element: HTMLElement): number {
  const box = element.getBoundingClientRect()
  return Math.max(box.width, box.height) * devicePixelRatio
}

/** The scene fitted to the stage as it changes size, and the volume read again if another level
 * fits it now than the one last asked for, or tried again if it couldn't be drawn. */
function resized(): void {
  measure()
  // Hidden behind the slices, the stage has no size to fit: it is fitted as it is shown again.
  if (shown.value === 'volume') scene.value?.resize()
  const [meta, element] = [about.value?.meta, views.value]
  if (meta === undefined || element === null) return
  if (failed.value !== undefined || levelFor(meta.levels, pixelsOf(element)) !== asked) {
    void draw()
  }
}

/** The room the stage has now. */
function measure(): void {
  if (views.value === null) return
  const { width, height } = views.value.getBoundingClientRect()
  room.value = { width, height }
}

/** The level last asked for, read or being read. */
let asked: number | undefined
let stop: AbortController | undefined
let observer: ResizeObserver | undefined

/** Reads the volume at the level that fits the stage, and draws it, the scene opened first. */
async function draw(): Promise<void> {
  const meta = about.value?.meta
  const [element, room] = [stage.value, views.value]
  // Without WebGL2 there is no stage, and nothing to draw.
  if (meta === undefined || element === null || room === null) return
  stop?.abort()
  const mine = new AbortController()
  stop = mine
  const pixels = pixelsOf(room)
  asked = levelFor(meta.levels, pixels)
  try {
    const [got, opened] = await Promise.all([
      readVolume(api, meta, pixels, mine.signal),
      scene.value ??
        import('./render').then(({ openScene }) => openScene(element, backdrop(element))),
    ])
    // Given up, as the page was left or the stage asked for another level meanwhile.
    if (mine.signal.aborted) {
      if (scene.value === undefined) opened.close()
      return
    }
    // Its first ramp from its own voxels; one read again at another level keeps the ramp as set.
    if (scene.value === undefined) {
      const { clear, dense } = firstRamp(got.voxels.samples, got.voxels.header.channels)
      Object.assign(seen, { clear, dense })
    }
    scene.value = opened
    read.value = got
    used.value = kept.used
    opened.show(got.voxels, seen)
    told = JSON.stringify(seen)
    failed.value = undefined
  } catch (e) {
    if (mine.signal.aborted) return
    failed.value = e instanceof Error ? e.message : String(e)
  }
}

watch(
  () => about.value?.meta,
  (meta, before) => {
    if (meta === undefined || meta.id === before?.id) return
    point.value = middleOf(meta.levels[0]!)
    void draw()
  },
)
watch(box, () => scene.value?.clip({ from: [...box.from], to: [...box.to] }))
// Shown again, the scene fits the stage it was hidden from.
// After the flush: `v-show` gives the stage its place back in a hook run after this watch's.
watch(shown, async (now) => {
  await nextTick()
  if (now === 'volume') scene.value?.resize()
})
/** How the volume was last seen, as told to the scene: not told again. */
let told = ''
watch(seen, () => {
  const now = JSON.stringify(seen)
  if (scene.value === undefined || now === told) return
  told = now
  scene.value.see(seen)
})
watch(
  () => props.scheme,
  () => {
    if (stage.value !== null) scene.value?.background(backdrop(stage.value))
  },
  { flush: 'post' },
)

onMounted(() => {
  if (views.value === null) return
  observer = new ResizeObserver(resized)
  observer.observe(views.value)
  measure()
  void draw()
})
onBeforeUnmount(() => {
  stop?.abort()
  observer?.disconnect()
  scene.value?.close()
})

/** The stage's keys: the arrows turn, Shift for more; plus and minus zoom; 0 shows it from in front. */
function key(event: KeyboardEvent) {
  const s = scene.value
  if (s === undefined || event.ctrlKey || event.metaKey || event.altKey) return
  const step = event.shiftKey ? 45 : 10
  const turns: Record<string, [number, number]> = {
    ArrowLeft: [-step, 0],
    ArrowRight: [step, 0],
    ArrowUp: [0, step],
    ArrowDown: [0, -step],
  }
  const turn = turns[event.key]
  if (turn !== undefined) s.turn(...turn)
  else if (event.key === '+' || event.key === '=') s.zoom(1.25)
  else if (event.key === '-') s.zoom(0.8)
  else if (event.key === '0') s.reset()
  else return
  event.preventDefault()
}
</script>

<template>
  <PaneLayout>
    <template #pane>
      <p>
        <a :href="`#/gallery/${dataset}`">{{
          about ? t('volume.back', { name: about.dataset }) : t('volume.backToIt')
        }}</a>
      </p>
      <h1>{{ about?.name ?? t('volume.opening') }}</h1>
      <p v-if="unread" class="unread" role="alert">{{ t('volume.unread', { why: unread }) }}</p>
      <p v-if="failed" class="unread" role="alert">{{ t('volume.failed', { why: failed }) }}</p>
      <Field v-if="webgl" :label="t('volume.shown')">
        <ToggleGroup v-model="shown" :options="choices" />
      </Field>
      <p v-else class="about" role="note">{{ t('volume.noWebgl') }}</p>
      <dl v-if="facts.length > 0" class="facts">
        <template v-for="[name, value] in facts" :key="name">
          <dt>{{ t(`volume.facts.${name}`) }}</dt>
          <dd :data-fact="name">{{ value }}</dd>
        </template>
      </dl>
      <section
        v-if="about && (shown === 'volume' || !colour)"
        class="seen"
        :aria-label="t('volume.seen')"
      >
        <h2>{{ t('volume.seen') }}</h2>
        <p v-if="colour" class="about">{{ t('volume.ownColours') }}</p>
        <Field v-else :label="t('volume.preset')">
          <Select v-model="seen.preset" :options="presets" />
        </Field>
        <template v-if="shown === 'volume' && read">
          <Field :label="t('volume.clear')">
            <Slider
              v-model="seen.clear"
              :min="0"
              :max="1"
              :step="0.01"
              :text="t('volume.percent', { percent: Math.round(seen.clear * 100) })"
            />
          </Field>
          <Field :label="t('volume.dense')">
            <Slider
              v-model="seen.dense"
              :min="0"
              :max="1"
              :step="0.01"
              :text="t('volume.percent', { percent: Math.round(seen.dense * 100) })"
            />
          </Field>
        </template>
      </section>
      <section
        v-if="shown === 'slices' && point && sliceAt"
        class="seen"
        :aria-label="t('volume.crossing')"
      >
        <h2>{{ t('volume.crossing') }}</h2>
        <Field v-for="(axis, k) in AXES" :key="axis" :label="t('volume.across', { axis })">
          <Slider
            :model-value="planeOf(point, sliceAt, axis)"
            :min="0"
            :max="sliceAt.size[k]! - 1"
            :step="1"
            :text="
              t('volume.planeOf', { n: planeOf(point, sliceAt, axis) + 1, of: sliceAt.size[k] })
            "
            @update:model-value="(plane: number) => across(axis, plane)"
          />
        </Field>
        <p class="about">{{ t('volume.slice.clicks') }}</p>
      </section>
      <template v-if="shown === 'volume' && scene">
        <section class="seen" :aria-label="t('volume.box')">
          <h2>{{ t('volume.box') }}</h2>
          <Field
            v-for="{ axis, side, k } in SIDES"
            :key="`${axis} ${side}`"
            :label="t(`volume.${side}`, { axis })"
          >
            <Slider
              v-model="box[side][k]"
              :min="0"
              :max="1"
              :step="0.01"
              :text="t('volume.percent', { percent: Math.round(box[side][k] * 100) })"
            />
          </Field>
        </section>
        <div class="turns" role="group" :aria-label="t('volume.turn')">
          <Button :label="t('volume.left')" @click="scene.turn(-10, 0)" />
          <Button :label="t('volume.right')" @click="scene.turn(10, 0)" />
          <Button :label="t('volume.up')" @click="scene.turn(0, 10)" />
          <Button :label="t('volume.down')" @click="scene.turn(0, -10)" />
        </div>
        <div class="turns">
          <Button :label="t('volume.nearer')" @click="scene.zoom(1.25)" />
          <Button :label="t('volume.farther')" @click="scene.zoom(0.8)" />
          <Button :label="t('volume.reset')" @click="scene.reset()" />
        </div>
        <p class="about">{{ t('volume.keys') }}</p>
      </template>
    </template>
    <div ref="views" class="views">
      <div
        v-if="webgl"
        v-show="shown === 'volume'"
        ref="stage"
        class="stage"
        tabindex="0"
        role="img"
        :aria-label="t('volume.label', { name: about?.name ?? '' })"
        :aria-busy="read === undefined && !failed"
        @keydown="key"
      >
        <p v-if="read === undefined && !failed && !unread" class="reading">
          {{ t('volume.reading') }}
        </p>
      </div>
      <SlicesView
        v-if="shown === 'slices' && about && point && layout"
        v-model:point="point"
        :meta="about.meta"
        :level="sliceLevel"
        :preset="seen.preset"
        :layout="layout"
        :gap="GAP"
      />
    </div>
  </PaneLayout>
</template>

<style scoped>
.views {
  block-size: 100%;
  min-block-size: 0;
  overflow: hidden;
  background: var(--surface-rail);
}

.stage {
  position: relative;
  block-size: 100%;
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

.turns {
  display: flex;
  flex-wrap: wrap;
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
