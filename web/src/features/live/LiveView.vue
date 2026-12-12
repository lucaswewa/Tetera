<script setup lang="ts">
// The camera's live view (P4.05a): the preview's frames drawn as they come, fitted, with WebGL2
// or the 2D canvas (P4.05a′), and its numbers. It asks for frames the size of the view in device
// pixels, and rests, its session closed on the server, while the page is hidden or the view has
// no area, as when the shell hides the tab while the server is lost (P4.04a). Leaving the tab
// stops it. Start and Stop start and stop the camera, as its `streaming` says (P4.05a′). The wheel
// zooms about the pointer, dragging pans, and on the focused view `+` and `−` zoom, `0` fits and
// `1` shows one to one; zoomed in, it asks for the region shown, and each frame is drawn where
// the region it shows is (P4.05b).
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useConnection } from '../../api/connection'
import { useProperty, useThings } from '../../api/live'
import { NO_NUMBERS, PreviewClient, usePreviews } from '../../api/preview/client'
import type { FrameHeader } from '../../api/preview/header'
import { useVisible } from '../../host/visibility'
import Button from '../../ui/Button.vue'
import { useNotices } from '../../ui/notices'
import { renderer, type Renderer } from './renderer'
import { fitted, oneToOne, panned, placing, resized, shown, STEP, zoomed } from './view'
import { zoomedAtCentre, type Point, type View } from './view'

const { t } = useI18n()
const api = useApi()
const things = useThings()
const connection = useConnection()
const notices = useNotices()
const visible = useVisible()
const box = ref<HTMLDivElement>()
const canvas = ref<HTMLCanvasElement>()
const numbers = shallowRef(NO_NUMBERS)
/** Whether the view has an area to draw on. */
const sized = ref(true)
let drawer: Renderer | undefined
/** What draws: WebGL2, or the 2D canvas; unknown until mounted. */
const kind = ref<Renderer['kind']>()
let observer: ResizeObserver | undefined

const client = new PreviewClient({
  previews: usePreviews(),
  draw: (bitmap, header) => paint(bitmap, header),
  changed: (now) => (numbers.value = now),
})

/** How the frame is shown; undefined until a frame says its size. */
let look: View | undefined
/** Device pixels a frame pixel, for the numbers. */
const zoom = ref<number>()
/** The whole frame's size, as its frames say it. */
const frameSize = ref<string>()
/** The region asked for; undefined for the whole frame. Shallow: it is posted to the worker,
 * which can't take a reactive proxy. */
const region = shallowRef<{ x: number; y: number; width: number; height: number }>()

/** The canvas's size, device pixels. */
const canvasSize = () => ({ width: canvas.value!.width, height: canvas.value!.height })

/** Draws `bitmap` where the region its header says it shows is, the frame fitted afresh when its
 * size is new; fitted whole when the header doesn't say. */
function paint(bitmap: ImageBitmap, header: FrameHeader) {
  const says = header.shown
  if (says === undefined) {
    const whole = { x: 0, y: 0, width: bitmap.width, height: bitmap.height }
    const at = placing(fitted(bitmap, canvasSize()), bitmap, whole)
    drawer?.draw(bitmap, at && { ...at, smooth: true })
    return
  }
  const { frame } = says
  if (look?.frame.width !== frame.width || look.frame.height !== frame.height)
    show(fitted(frame, canvasSize()), { draw: false })
  drawer?.draw(bitmap, placing(look!, bitmap, says.region))
}

/** Draws the frame shown again: on a resize, on a zoom or pan, or once a lost context is made
 * again. */
function again() {
  const last = client.shown
  if (last !== undefined) paint(last.bitmap, last.header)
}

/** Shows the frame as `next` says; asks for what it shows if that changed, and `ask`; and draws
 * it again if `draw`. */
function show(next: View, { draw = true, ask = true } = {}) {
  look = next
  zoom.value = next.scale
  frameSize.value = `${next.frame.width}×${next.frame.height}`
  const asked = shown(next)
  const same = (a: typeof asked, b: typeof asked) => JSON.stringify(a) === JSON.stringify(b)
  if (!same(asked, region.value)) {
    region.value = asked
    if (ask) send()
  }
  if (draw) again()
}

/** What the server is asked for: the canvas's size, and the region shown when it isn't all. */
function state() {
  const { width, height } = canvasSize()
  return region.value === undefined ? { width, height } : { width, height, roi: region.value }
}

/** The most often the state goes to the server, ms: a zoom or a drag changes it every frame. */
const EVERY = 100
let sending: ReturnType<typeof setTimeout> | undefined
let unsent = false

/** Sends the state now, or once `EVERY` ms have passed since the last. */
function send() {
  if (sending !== undefined) {
    unsent = true
    return
  }
  client.ask(state())
  sending = setTimeout(() => {
    sending = undefined
    if (unsent) {
      unsent = false
      send()
    }
  }, EVERY)
}

/** The canvas's device pixel under the pointer. */
function under(event: MouseEvent): Point {
  const view = canvas.value!
  const box = view.getBoundingClientRect()
  return {
    x: ((event.clientX - box.left) * view.width) / box.width,
    y: ((event.clientY - box.top) * view.height) / box.height,
  }
}

/** The wheel zooms about the pointer, 1.25 a notch, four notches at most at once. */
function wheel(event: WheelEvent) {
  if (look === undefined) return
  event.preventDefault()
  const per = event.deltaMode === 1 ? 3 : event.deltaMode === 2 ? 1 : 100
  const notches = Math.max(-4, Math.min(4, event.deltaY / per))
  if (notches !== 0) show(zoomed(look, STEP ** -notches, under(event)))
}

/** Where a drag last was, device pixels; undefined when none is under way. */
const dragging = ref<Point>()

function press(event: PointerEvent) {
  if (look === undefined || event.button !== 0 || !event.isPrimary) return
  ;(event.currentTarget as Element).setPointerCapture?.(event.pointerId)
  dragging.value = under(event)
}

function drag(event: PointerEvent) {
  const from = dragging.value
  if (from === undefined || look === undefined) return
  const to = under(event)
  dragging.value = to
  show(panned(look, to.x - from.x, to.y - from.y))
}

function release() {
  dragging.value = undefined
}

/** On the focused view: `+` and `−` zoom about the middle, `0` fits, and `1` shows one to one.
 * The arrows are the stage's (P4.06). */
function key(event: KeyboardEvent) {
  if (look === undefined || event.altKey || event.ctrlKey || event.metaKey) return
  const now = look
  const next = {
    '+': () => zoomedAtCentre(now, STEP),
    '=': () => zoomedAtCentre(now, STEP),
    '-': () => zoomedAtCentre(now, 1 / STEP),
    '0': () => fitted(now.frame, now.canvas),
    '1': () => oneToOne(now),
  }[event.key]
  if (next === undefined) return
  event.preventDefault()
  event.stopPropagation()
  show(next())
}

const camera = useProperty('camera', 'streaming')
/** Whether the camera streams; undefined while the app doesn't know, as when the server is lost. */
const streaming = computed(() => {
  const state = camera.state.value
  if (connection.state.value === 'lost' || state?.known !== true || state.stale) return undefined
  return state.value === true
})
/** The action asked for here, until it ends. */
const asking = ref<'start' | 'stop'>()

/** The button's label: what it does, or what it is doing. */
const startStop = computed(() => {
  if (asking.value !== undefined)
    return t(asking.value === 'start' ? 'live.starting' : 'live.stopping')
  return t(streaming.value === true ? 'live.stop' : 'live.start')
})

/** Starts or stops the camera, then reads whether it streams; a refusal is a notice, in its
 * words. */
async function run(asked: 'start' | 'stop') {
  asking.value = asked
  try {
    await (asked === 'start'
      ? act(api, '/camera/start_streaming', null)
      : act(api, '/camera/stop_streaming', null))
    await things.thing('camera')?.read('streaming')
  } catch (e) {
    notices.refused(e)
  } finally {
    asking.value = undefined
  }
}

/** The server takes a viewport of 16 to 8,192 pixels each way. */
const viewport = (pixels: number) => Math.min(8_192, Math.max(16, Math.round(pixels)))

/** Sizes the canvas to `width` × `height` device pixels, asks for frames that size, and draws
 * the frame shown again; or, with no area, keeps the canvas and rests. */
function resize(width: number, height: number) {
  const view = canvas.value
  if (view === undefined) return
  sized.value = width > 0 && height > 0
  if (!sized.value) return
  const [w, h] = [viewport(width), viewport(height)]
  if (view.width === w && view.height === h) return
  view.width = w
  view.height = h
  // At once: a new size is rare, and the frames must be asked for at it.
  if (look !== undefined) show(resized(look, { width: w, height: h }), { draw: false, ask: false })
  client.ask(state())
  again()
}

const wanted = computed(() => visible.value && sized.value)
watch(wanted, (now) => (now ? client.resume() : client.rest()))

onMounted(() => {
  const view = canvas.value!
  drawer = renderer(view, again)
  kind.value = drawer.kind
  const { width, height } = box.value!.getBoundingClientRect()
  sized.value = width > 0 && height > 0
  view.width = viewport(width * devicePixelRatio)
  view.height = viewport(height * devicePixelRatio)
  client.start({ width: view.width, height: view.height }, !wanted.value)
  observer = new ResizeObserver(([entry]) => {
    if (entry === undefined) return
    const pixels = entry.devicePixelContentBoxSize?.[0]
    if (pixels !== undefined) resize(pixels.inlineSize, pixels.blockSize)
    else
      resize(
        entry.contentRect.width * devicePixelRatio,
        entry.contentRect.height * devicePixelRatio,
      )
  })
  try {
    observer.observe(box.value!, { box: 'device-pixel-content-box' })
  } catch {
    observer.observe(box.value!)
  }
})

onBeforeUnmount(() => {
  clearTimeout(sending)
  observer?.disconnect()
  void client.stop()
  drawer?.dispose()
})

/** What the view says over the frame: why it stopped, or that frames are late or not coming. */
const said = computed(() => {
  const now = numbers.value
  if (now.refused !== undefined) return t('live.refused', { why: now.refused })
  if (streaming.value === false) return t('live.stopped')
  if (!now.stale) return ''
  return now.drawn === 0 ? t('live.waiting') : t('live.stale')
})
const ms = (value: number | undefined) =>
  value === undefined ? t('live.none') : t('live.ms', { ms: Math.round(value) })
const zoomed100 = computed(() =>
  zoom.value === undefined
    ? t('live.none')
    : t('live.zoomValue', { percent: Math.round(zoom.value * 100) }),
)
const size = computed(() => {
  const last = numbers.value.last
  if (last === undefined) return t('live.none')
  const { width, height, quality } = last
  return t(last.lowered ? 'live.lowered' : 'live.sizeValue', { width, height, quality })
})
</script>

<template>
  <section
    class="live"
    :data-drawn="numbers.drawn"
    :data-replaced="numbers.replaced"
    :data-stale="numbers.stale"
    :data-sequence="numbers.last?.sequence"
    :data-renderer="kind"
    :data-zoom="zoom"
    :data-frame="frameSize"
    :data-region="region === undefined ? 'whole' : JSON.stringify(region)"
  >
    <div
      ref="box"
      class="frame"
      :class="{ zoomed: zoom !== undefined && region !== undefined, dragging }"
      @wheel="wheel"
      @pointerdown="press"
      @pointermove="drag"
      @pointerup="release"
      @pointercancel="release"
    >
      <canvas
        ref="canvas"
        role="img"
        tabindex="0"
        :aria-label="t('live.label')"
        aria-describedby="live-keys"
        @keydown="key"
      />
      <span id="live-keys" class="visually-hidden">{{ t('live.keys') }}</span>
      <p v-if="said !== ''" class="said" :role="numbers.refused === undefined ? 'status' : 'alert'">
        {{ said }}
      </p>
    </div>
    <div class="bar">
      <Button
        :kind="streaming === true ? 'outlined' : 'primary'"
        :icon="streaming === true ? 'stop' : 'start'"
        :label="startStop"
        :disabled="streaming === undefined || asking !== undefined"
        @click="run(streaming === true ? 'stop' : 'start')"
      />
      <dl class="numbers">
        <div>
          <dt>{{ t('live.rate') }}</dt>
          <dd>{{ t('live.rateValue', { rate: numbers.rate.toFixed(1) }) }}</dd>
        </div>
        <div>
          <dt>{{ t('live.server') }}</dt>
          <dd>{{ ms(numbers.server) }}</dd>
        </div>
        <div>
          <dt>{{ t('live.page') }}</dt>
          <dd>{{ ms(numbers.page) }}</dd>
        </div>
        <div>
          <dt>{{ t('live.zoom') }}</dt>
          <dd>{{ zoomed100 }}</dd>
        </div>
        <div>
          <dt>{{ t('live.size') }}</dt>
          <dd>{{ size }}</dd>
        </div>
      </dl>
    </div>
  </section>
</template>

<style scoped>
.live {
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto;
  gap: var(--space-3);
  block-size: 100%;
}
.frame {
  position: relative;
  min-block-size: 240px;
  overflow: hidden;
  border-radius: var(--radius-raised);
  background: var(--surface-rail);
}
canvas {
  position: absolute;
  inset: 0;
  inline-size: 100%;
  block-size: 100%;
  touch-action: none;
}
/* Inside the canvas: the frame's box clips what is outside it. */
canvas:focus-visible {
  outline-offset: calc(-2 * var(--focus-width));
}
.zoomed {
  cursor: grab;
}
.zoomed.dragging {
  cursor: grabbing;
}
.said {
  position: absolute;
  inset-inline: var(--space-4);
  inset-block-start: var(--space-4);
  margin: 0;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-raised);
  background: var(--surface-raised);
  color: var(--text);
}
.bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-3) var(--space-6);
}
.numbers {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-6);
  margin: 0;
  font-size: var(--font-size-small);
}
.numbers div {
  display: flex;
  gap: var(--space-2);
}
dt {
  color: var(--text-muted);
}
dd {
  margin: 0;
  font-variant-numeric: tabular-nums;
}
</style>
