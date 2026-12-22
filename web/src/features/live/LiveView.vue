<script setup lang="ts">
// The camera's live view (P4.05a): the preview's frames drawn as they come, fitted, with WebGL2
// or the 2D canvas (P4.05a′), and its numbers. It asks for frames the size of the view in device
// pixels, and rests, its session closed on the server, while the page is hidden or the view has
// no area, as when the shell hides the tab while the server is lost (P4.04a). Leaving the tab
// stops it. Start and Stop start and stop the camera, as its `streaming` says (P4.05a′). The wheel
// zooms about the pointer, dragging pans, and on the focused view `+` and `−` zoom, `0` fits and
// `1` shows one to one; zoomed in, it asks for the region shown, and each frame is drawn where
// the region it shows is (P4.05b). Over it, the overlays switched from its toolbar: the crosshair,
// and an ROI, drawn with Shift held, whose statistics the server works out for the region the
// view tells it (P4.05b′); and those that read the server's statistics, followed while one is on:
// the histogram, saturation, and the profiles through a point, which a click picks (P4.05b″).
// For a camera that takes an ROI, *Crop to ROI* makes the view's ROI the camera's own, so it reads
// out only that region, and *Whole sensor* clears it; the view fits the new frame, and its ROI is
// placed afresh on it (P4.06a′). A scale bar over it, and among its numbers a frame pixel's size
// and the cursor's place, in µm, the calibration's for the objective fitted or nominal
// (P4.06c′). A double-click centres the point under it, through the calibration (P4.06c″).
// *Steady*, on unless this browser was told otherwise, has the server steady each frame against
// the microscope's vibration, and among the numbers is what it measured (P5.06c).
import { computed, effectScope, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { shallowRef, watch, type EffectScope } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useCalibration } from '../../api/calibration'
import { useApi } from '../../api/client'
import { useConnection } from '../../api/connection'
import { useProperty, useThings } from '../../api/live'
import { NO_NUMBERS, PreviewClient, usePreviews } from '../../api/preview/client'
import type { FrameHeader } from '../../api/preview/header'
import type { components } from '../../api/schema'
import { useStorage } from '../../host/storage'
import { useVisible } from '../../host/visibility'
import Button from '../../ui/Button.vue'
import { useNotices } from '../../ui/notices'
import LiveHistogram from './LiveHistogram.vue'
import LiveOverlays from './LiveOverlays.vue'
import LiveScale from './LiveScale.vue'
import { middle, pixelAt, saturatedBoxes, type LiveStatistics } from './readings'
import { renderer, type Renderer } from './renderer'
import { placed, same, spanned, within } from './roi'
import RoiStatistics from './RoiStatistics.vue'
import { places } from '../../ui/scale'
import { centring, framePixel, fromMiddle } from './scale'
import { sensorRegion, type Readout } from './sensor'
import { throttled } from './throttle'
import { fitted, oneToOne, panned, placing, resized, shown, STEP, toFrame, zoomed } from './view'
import { zoomedAtCentre, type Box, type Point, type View } from './view'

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
/** The same, for the overlays to follow. */
const viewed = shallowRef<View>()
/** The overlays switched on, in the toolbar's order. */
const overlays = reactive({
  crosshair: false,
  roi: false,
  histogram: false,
  saturation: false,
  profiles: false,
})
const OVERLAYS = Object.keys(overlays) as (keyof typeof overlays)[]
/** The ROI, in the frame's pixels; undefined while it is off, or until a frame says its size. */
const roi = shallowRef<Box>()
/** The profiles' point, a frame pixel, once one is picked; until then, the frame's middle. */
const point = shallowRef<Point>()
/** Device pixels a frame pixel, for the numbers. */
const zoom = ref<number>()
/** The whole frame's size, as its frames say it. */
const frameSize = ref<string>()
/** Where this browser keeps whether frames are steadied. */
const STEADY_KEY = 'tetera.live.steady'
const kept = useStorage()
/** Whether each frame is steadied against the microscope's vibration (P5.06c): on unless this
 * browser was told otherwise. */
const steady = ref(kept.read(STEADY_KEY) !== 'off')

/** Steadies frames, or stops, and keeps the choice for this browser. */
function steadying() {
  steady.value = !steady.value
  kept.keep(STEADY_KEY, steady.value ? 'on' : 'off')
  client.ask(state())
}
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
  if (look?.frame.width !== frame.width || look.frame.height !== frame.height) {
    // The frame the camera now reads out after a crop: the ROI is placed afresh on it.
    if (recropped) roi.value = undefined
    recropped = false
    show(fitted(frame, canvasSize()), { draw: false })
  }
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
  viewed.value = next
  hold()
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

/** The ROI, while it is on: placed once a frame says its size, and held inside the frame. */
function hold() {
  if (look === undefined) return
  const now = point.value
  if (now !== undefined) {
    const held = pixelAt(now, look.frame)
    if (held.x !== now.x || held.y !== now.y) point.value = held
  }
  if (!overlays.roi) return
  const held = roi.value === undefined ? placed(look) : within(roi.value, look.frame)
  if (!same(held, roi.value)) roi.value = held
}

/** Switches an overlay on or off; the ROI, on, is placed in the middle of what is shown, and the
 * profiles run through the frame's middle until a point is picked. */
function toggle(overlay: keyof typeof overlays) {
  overlays[overlay] = !overlays[overlay]
  if (overlay === 'profiles') point.value = undefined
  if (overlay !== 'roi') return
  // Afresh, and none while it is off: a drawing under way ends with it.
  drawing = undefined
  roi.value = undefined
  hold()
}

/** The server's statistics, while an overlay that reads them is on: followed in a scope of their
 * own, which ends as the last of them is switched off. */
const statistics = shallowRef<LiveStatistics>()
let following: EffectScope | undefined
watch(
  () => overlays.histogram || overlays.saturation || overlays.profiles,
  (reading) => {
    following?.stop()
    following = undefined
    statistics.value = undefined
    if (!reading) return
    following = effectScope()
    following.run(() => {
      const followed = useProperty('preview', 'statistics')
      watch(
        () => followed.state.value?.value as LiveStatistics | null | undefined,
        (now) => (statistics.value = now ?? undefined),
        { immediate: true },
      )
    })
  },
)

/** The saturated cells, while saturation is on: none until the statistics come. */
const saturated = computed(() => {
  if (!overlays.saturation || viewed.value === undefined) return undefined
  const now = statistics.value
  return now === undefined ? [] : saturatedBoxes(now.mask, now.saturated, viewed.value.frame)
})
/** The profiles, while they are on: their point, and the statistics. */
const profiles = computed(() => {
  if (!overlays.profiles || viewed.value === undefined) return undefined
  return { point: point.value ?? middle(viewed.value.frame), statistics: statistics.value }
})

/** What the server is asked for: the canvas's size, whether to steady, and the region shown
 * when it isn't all. */
function state() {
  const { width, height } = canvasSize()
  const asked = { width, height, steady: steady.value }
  return region.value === undefined ? asked : { ...asked, roi: region.value }
}

/** The most often the state, or the ROI, goes to the server, ms: a zoom, a drag or a move
 * changes it every frame. */
const EVERY = 100

/** Sends the state now, or once `EVERY` ms have passed since the last. */
const send = throttled(() => client.ask(state()), EVERY)

/** The writes of the statistics' region, one after another, so the last made is the last taken. */
let telling = Promise.resolve()

/** What the server is told to work out the statistics over, whole: the ROI while it is on, and
 * the profiles' point once one is picked; the server's own, the whole frame and its middle, for
 * those that aren't. A point is picked only while the profiles are on, and forgotten as they are
 * switched. It is told as the profiles are switched on too: the server's row and column may be a
 * point another page left. */
function statisticsRegion() {
  return {
    roi: overlays.roi ? (roi.value ?? null) : null,
    row: point.value?.y ?? null,
    column: point.value?.x ?? null,
  }
}

/** Tells the server the statistics' region. A refusal is a notice. */
async function tellRegion() {
  const value = statisticsRegion()
  await things.load()
  const preview = things.thing('preview')
  if (preview === undefined) return
  if (!(await preview.write('statistics_region', value))) {
    const why = preview.properties.statistics_region?.refusal ?? ''
    notices.raise(
      'warning',
      t(value.roi === null ? 'live.refusedPoint' : 'live.refusedRegion', { why }),
    )
  }
}
const tellingRegion = throttled(() => {
  telling = telling.then(tellRegion).catch((e: unknown) => void notices.refused(e))
}, EVERY)
watch([() => overlays.roi, roi, () => overlays.profiles, point], () => tellingRegion())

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
/** Where a drag with Shift began drawing the ROI, the frame's pixels. */
let drawing: Point | undefined
/** Where a press that may be a click began, device pixels. */
let pressed: Point | undefined
/** The furthest a click moves, device pixels; further, it is a drag. */
const CLICK = 4

/** A press pans, or with Shift held and the ROI on, draws the ROI afresh; one that doesn't move,
 * with the profiles on, picks their point. */
function press(event: PointerEvent) {
  if (look === undefined || event.button !== 0 || !event.isPrimary) return
  ;(event.currentTarget as Element).setPointerCapture?.(event.pointerId)
  pressed = undefined
  if (event.shiftKey && overlays.roi) drawing = toFrame(look, under(event))
  else {
    dragging.value = under(event)
    pressed = dragging.value
  }
}

/** The frame pixel under the pointer; undefined while it is off the frame. */
const cursor = ref<Point>()

function hover(event: PointerEvent) {
  if (look === undefined) return
  const at = toFrame(look, under(event))
  const { width, height } = look.frame
  const on = at.x >= 0 && at.y >= 0 && at.x < width && at.y < height
  cursor.value = on ? pixelAt(at, look.frame) : undefined
}

function drag(event: PointerEvent) {
  hover(event)
  if (look === undefined) return
  if (drawing !== undefined) {
    roi.value = spanned(drawing, toFrame(look, under(event)), look.frame)
    return
  }
  const from = dragging.value
  if (from === undefined) return
  const to = under(event)
  dragging.value = to
  show(panned(look, to.x - from.x, to.y - from.y))
}

function release(event: PointerEvent) {
  const from = pressed
  dragging.value = undefined
  drawing = undefined
  pressed = undefined
  if (from === undefined || look === undefined || !overlays.profiles) return
  if (event.type !== 'pointerup') return
  const at = under(event)
  if (Math.hypot(at.x - from.x, at.y - from.y) > CLICK) return
  point.value = pixelAt(toFrame(look, at), look.frame)
}

/** A double-click centres the point under it (P4.06c″): the stage moves by its offset through the
 * calibration's `camera_to_stage`. Without a calibration, a notice says one is needed; a move
 * refused, as while a job holds the stage, is a notice in the server's words. */
async function centre(event: MouseEvent) {
  if (look === undefined) return
  const at = toFrame(look, under(event))
  const { width, height } = look.frame
  if (at.x < 0 || at.y < 0 || at.x >= width || at.y >= height) return
  const caps = capabilities.state.value?.value as Capabilities | undefined
  const now = config.value
  const matrix = geometry.value?.camera_to_stage
  if (matrix === undefined) {
    notices.raise('warning', t('live.uncalibrated'))
    return
  }
  if (caps === undefined || now === undefined) return
  const move = centring(at, look.frame, { ...now, modes: caps.modes }, matrix)
  if (move === undefined) return
  try {
    await act(api, '/stage/move_by', { dx: move.x, dy: move.y, dz: 0 })
  } catch (e) {
    notices.refused(e)
  }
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

/** How often the camera's capabilities are read, ms: they don't change while the server runs. */
const CAPABILITIES_EVERY = 600_000
const capabilities = useProperty('camera', 'capabilities', CAPABILITIES_EVERY)
const configured = useProperty('camera', 'configured')
type Capabilities = components['schemas']['camera_capabilities_value']
type Config = components['schemas']['camera_config_value']

/** The camera's configuration as it last took it; undefined until it is known. */
const config = computed(
  () => (configured.state.value?.value as Config | null | undefined) ?? undefined,
)
/** How the camera reads its sensor out now; undefined for one that takes no ROI, and until its
 * capabilities and configuration are known. */
const readout = computed<Readout | undefined>(() => {
  const caps = capabilities.state.value?.value as Capabilities | undefined
  const now = config.value
  const step = caps?.roi_step ?? undefined
  const mode = caps?.modes.find((m) => m.id === now?.mode)
  if (now === undefined || step === undefined || mode === undefined) return undefined
  return { sensor: mode, roi: now.roi ?? null, binning: now.binning, step }
})

/** The objective fitted, and its calibration's geometry. */
const { objective, geometry } = useCalibration()
/** A frame pixel's size at the sample; undefined while it can't be known. */
const pixel = computed(() => {
  const caps = capabilities.state.value?.value as Capabilities | undefined
  const now = config.value
  if (caps === undefined || now === undefined) return undefined
  return framePixel({
    modes: caps.modes,
    mode: now.mode,
    binning: now.binning,
    magnification: objective.value?.magnification,
    calibrated: geometry.value?.pixel_um,
  })
})
/** A crop asked for here, until the camera answers. */
const cropping = ref(false)
/** Whether the next frame of a new size is the camera's after a crop made here. */
let recropped = false

/** Makes the view's ROI the camera's own, or, for `whole`, has it read out its whole sensor. The
 * whole sensor is written with the configuration, its ROI cleared: teta-wot takes a property's
 * body of `null` for none. A refusal is a notice, in the camera's words. */
async function crop(to: 'roi' | 'whole') {
  const now = readout.value
  const [property, value] =
    to === 'whole'
      ? ['config', config.value && { ...config.value, roi: null }]
      : ['roi', roi.value && now && sensorRegion(roi.value, now)]
  if (value === undefined) return
  cropping.value = true
  try {
    await things.load()
    const camera = things.thing('camera')
    if (camera === undefined) return
    if (await camera.write(property, value)) recropped = true
    else {
      const why = camera.properties[property]?.refusal ?? ''
      notices.raise('warning', t('live.refusedCrop', { why }))
    }
  } catch (e) {
    notices.refused(e)
  } finally {
    cropping.value = false
  }
}

/** The server takes a viewport of 16 to 8,192 pixels each way. */
const viewport = (pixels: number) => Math.min(8_192, Math.max(16, Math.round(pixels)))

/** CSS pixels a device pixel of the canvas: less than one on a dense screen, and less again
 * once the canvas is held to the most the server takes. */
const perDevice = ref(1 / devicePixelRatio)

/** Sizes the canvas to `width` × `height` device pixels, asks for frames that size, and draws
 * the frame shown again; or, with no area, keeps the canvas and rests. */
function resize(width: number, height: number) {
  const view = canvas.value
  if (view === undefined) return
  sized.value = width > 0 && height > 0
  if (!sized.value) return
  const [w, h] = [viewport(width), viewport(height)]
  perDevice.value = width / devicePixelRatio / w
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
  if (width > 0) perDevice.value = width / view.width
  client.start(state(), !wanted.value)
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
  send.cancel()
  tellingRegion.cancel()
  following?.stop()
  // The view's ROI and point go with it.
  const told = statisticsRegion()
  if (told.roi !== null || told.row !== null)
    void things.thing('preview')?.write('statistics_region', { roi: null, row: null, column: null })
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
/** What the steadier measured, as the last frame drawn says. */
const steadyText = computed(() => {
  const now = numbers.value.last?.steady
  if (now === undefined) return t('live.none')
  if (now.state === 'off' || now.state === 'learning' || now.state === 'passed')
    return t(`live.steadied.${now.state}`)
  return t(`live.steadied.${now.state}`, {
    x: now.amplitude.x.toFixed(1),
    y: now.amplitude.y.toFixed(1),
    hz: now.frequency === undefined ? t('live.none') : now.frequency.toFixed(1),
  })
})
/** The longest of `texts`. */
const longest = (...texts: string[]) =>
  texts.reduce((widest, text) => (text.length > widest.length ? text : widest))
/** The widest text of each reading that changes while the view runs, the width it keeps: were
 * the bar to wrap again, the frame above it would be resized under the cursor, asked for at
 * another size, and steadied afresh. Its digits are alike in width. */
const widest = computed(() => {
  const n = '88.8'
  const none = t('live.none')
  return {
    rate: longest(none, t('live.rateValue', { rate: n })),
    ms: longest(none, t('live.ms', { ms: 888 })),
    cursor: longest(
      none,
      t('live.cursorPixels', { x: 8888, y: 8888 }),
      t('live.cursorValue', { x: 8888, y: 8888, dx: '-8888.88', dy: '-8888.88' }),
    ),
    steady: longest(
      none,
      ...(['off', 'learning', 'passed'] as const).map((state) => t(`live.steadied.${state}`)),
      ...(['steady', 'straight'] as const).map((state) =>
        t(`live.steadied.${state}`, { x: n, y: n, hz: n }),
      ),
    ),
  }
})
const pixelText = computed(() => {
  const now = pixel.value
  if (now === undefined) return t('live.none')
  const size = Number(now.x.toPrecision(3)).toLocaleString()
  return t(now.nominal ? 'live.pixelNominal' : 'live.pixelCalibrated', { size })
})
const cursorText = computed(() => {
  const at = cursor.value
  const now = viewed.value
  if (at === undefined || now === undefined) return t('live.none')
  const size = pixel.value
  if (size === undefined) return t('live.cursorPixels', { x: at.x, y: at.y })
  const um = fromMiddle(at, now.frame, size)
  const n = places(Math.min(size.x, size.y))
  return t('live.cursorValue', { x: at.x, y: at.y, dx: um.x.toFixed(n), dy: um.y.toFixed(n) })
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
    :data-roi="roi === undefined ? undefined : JSON.stringify(roi)"
    :data-point="profiles === undefined ? undefined : `${profiles.point.x},${profiles.point.y}`"
    :data-centre="viewed === undefined ? undefined : `${viewed.centre.x},${viewed.centre.y}`"
    :data-pixel="pixel?.x"
    :data-nominal="pixel?.nominal"
    :data-cursor="cursor === undefined ? undefined : `${cursor.x},${cursor.y}`"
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
      @pointerleave="cursor = undefined"
      @dblclick="centre"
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
      <LiveOverlays
        v-if="viewed !== undefined"
        :view="viewed"
        :crosshair="overlays.crosshair"
        :roi="overlays.roi ? roi : undefined"
        :saturated="saturated"
        :profiles="profiles"
        @roi="(next) => (roi = next)"
        @point="(next) => (point = next)"
      />
      <LiveScale
        v-if="viewed !== undefined && pixel !== undefined"
        :view="viewed"
        :pixel="pixel"
        :per-device="perDevice"
      />
      <LiveHistogram v-if="overlays.histogram" :statistics="statistics" />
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
      <div class="overlays" role="group" :aria-label="t('live.overlays')">
        <Button
          v-for="overlay in OVERLAYS"
          :key="overlay"
          :icon="overlay"
          :label="t(`live.${overlay}`)"
          :aria-pressed="overlays[overlay]"
          :data-overlay-switch="overlay"
          @click="toggle(overlay)"
        />
      </div>
      <Button
        class="steadying"
        icon="steady"
        :label="t('live.steady')"
        :aria-pressed="steady"
        data-steady-switch
        @click="steadying"
      />
      <div v-if="readout !== undefined" class="sensor" role="group" :aria-label="t('live.sensor')">
        <Button
          icon="crop"
          :label="t('live.cropToRoi')"
          :disabled="roi === undefined || cropping"
          data-crop="roi"
          @click="crop('roi')"
        />
        <Button
          icon="whole-sensor"
          :label="t('live.wholeSensor')"
          :disabled="readout.roi === null || cropping"
          data-crop="whole"
          @click="crop('whole')"
        />
      </div>
      <dl class="numbers">
        <div>
          <dt>{{ t('live.rate') }}</dt>
          <dd class="kept" :data-widest="widest.rate">
            {{ t('live.rateValue', { rate: numbers.rate.toFixed(1) }) }}
          </dd>
        </div>
        <div>
          <dt>{{ t('live.server') }}</dt>
          <dd class="kept" :data-widest="widest.ms">{{ ms(numbers.server) }}</dd>
        </div>
        <div>
          <dt>{{ t('live.page') }}</dt>
          <dd class="kept" :data-widest="widest.ms">{{ ms(numbers.page) }}</dd>
        </div>
        <div>
          <dt>{{ t('live.zoom') }}</dt>
          <dd>{{ zoomed100 }}</dd>
        </div>
        <div>
          <dt>{{ t('live.size') }}</dt>
          <dd>{{ size }}</dd>
        </div>
        <div data-reading="pixel">
          <dt>{{ t('live.pixel') }}</dt>
          <dd>{{ pixelText }}</dd>
        </div>
        <div data-reading="cursor">
          <dt>{{ t('live.cursor') }}</dt>
          <dd class="kept" :data-widest="widest.cursor">{{ cursorText }}</dd>
        </div>
        <div data-reading="steady" :data-steady="numbers.last?.steady?.state">
          <dt>{{ t('live.steadiedLabel') }}</dt>
          <dd class="kept" :data-widest="widest.steady">{{ steadyText }}</dd>
        </div>
      </dl>
    </div>
    <RoiStatistics v-if="overlays.roi && roi !== undefined" :roi="roi" />
  </section>
</template>

<style scoped>
.live {
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto auto;
  gap: var(--space-3);
  block-size: 100%;
}
.frame {
  position: relative;
  min-block-size: 240px;
  /* Clipped, not a scroller: focus on an overlay's handle off the canvas scrolls nothing. */
  overflow: clip;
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
.overlays,
.sensor {
  display: flex;
  gap: var(--space-2);
}
.overlays .button[aria-pressed='true'],
.steadying[aria-pressed='true'] {
  background: var(--accent-tint);
  box-shadow: inset 0 0 0 var(--hairline) var(--accent-text);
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
/* As wide as its widest text, under its own: a change of value doesn't wrap the bar again. */
.kept {
  display: inline-grid;
}
.kept::after {
  content: attr(data-widest);
  visibility: hidden;
  block-size: 0;
  overflow: hidden;
}
</style>
