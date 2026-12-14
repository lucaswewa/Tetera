<script setup lang="ts">
// A volume in 3D (P4.10c, ADR-0042), at `#/gallery/<dataset>/3d/<volume>`: read as one brick at
// the level that fits the view, kept by the page within its budget, and ray-cast by VTK.js, loaded
// in its own chunk the first time. Seen through a colour map chosen from presets and an opacity
// ramp, its ends first where half its voxels are clear and the top hundredth dense; turned and
// zoomed by the pointer, the arrows and the pane's buttons; read again at another level as the
// stage's size calls for one; what was read, at which level, and what the page keeps, in the pane.
import {
  computed,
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
import { volumeMeta } from '../../api/media'
import { useReading } from '../../api/reading'
import { bytes } from '../../ui/bytes'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import PaneLayout from '../../ui/PaneLayout.vue'
import Select from '../../ui/Select.vue'
import Slider from '../../ui/Slider.vue'
import { levelFor } from './level'
import { kept, readVolume, type Read } from './read'
import { firstRamp, PRESETS, SEEN, type Seen } from './presets'
import type { Rgb, Scene } from './render'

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

const stage = useTemplateRef('stage')
const scene = shallowRef<Scene>()
const read = shallowRef<Read>()
const failed = ref<string>()
const used = ref(kept.used)
const seen = reactive<{ -readonly [K in keyof Seen]: Seen[K] }>({ ...SEEN })
const colour = computed(() => read.value?.voxels.header.channels === 3)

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
  scene.value?.resize()
  const [meta, element] = [about.value?.meta, stage.value]
  if (meta === undefined || element === null) return
  if (failed.value !== undefined || levelFor(meta.levels, pixelsOf(element)) !== asked) {
    void draw()
  }
}

/** The level last asked for, read or being read. */
let asked: number | undefined
let stop: AbortController | undefined
let observer: ResizeObserver | undefined

/** Reads the volume at the level that fits the stage, and draws it, the scene opened first. */
async function draw(): Promise<void> {
  const meta = about.value?.meta
  const element = stage.value
  if (meta === undefined || element === null) return
  stop?.abort()
  const mine = new AbortController()
  stop = mine
  const pixels = pixelsOf(element)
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
    if (meta !== undefined && meta.id !== before?.id) void draw()
  },
)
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
  if (stage.value === null) return
  observer = new ResizeObserver(resized)
  observer.observe(stage.value)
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
      <dl v-if="facts.length > 0" class="facts">
        <template v-for="[name, value] in facts" :key="name">
          <dt>{{ t(`volume.facts.${name}`) }}</dt>
          <dd :data-fact="name">{{ value }}</dd>
        </template>
      </dl>
      <section v-if="read" class="seen" :aria-label="t('volume.seen')">
        <h2>{{ t('volume.seen') }}</h2>
        <p v-if="colour" class="about">{{ t('volume.ownColours') }}</p>
        <Field v-else :label="t('volume.preset')">
          <Select v-model="seen.preset" :options="presets" />
        </Field>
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
      </section>
      <template v-if="scene">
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
    <div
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
  </PaneLayout>
</template>

<style scoped>
.stage {
  position: relative;
  block-size: 100%;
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
