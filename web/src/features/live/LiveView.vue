<script setup lang="ts">
// The camera's live view (P4.05a): the preview's frames drawn as they come, fitted, with WebGL2
// or the 2D canvas (P4.05a′), and its numbers. It asks for frames the size of the view in device
// pixels, and rests, its session closed on the server, while the page is hidden or the view has
// no area, as when the shell hides the tab while the server is lost (P4.04a). Leaving the tab
// stops it. Start and Stop start and stop the camera, as its `streaming` says (P4.05a′).
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useConnection } from '../../api/connection'
import { useProperty, useThings } from '../../api/live'
import { NO_NUMBERS, PreviewClient, usePreviews } from '../../api/preview/client'
import { useVisible } from '../../host/visibility'
import Button from '../../ui/Button.vue'
import { useNotices } from '../../ui/notices'
import { renderer, type Renderer } from './renderer'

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
  draw: (bitmap) => drawer?.draw(bitmap),
  changed: (now) => (numbers.value = now),
})

/** Draws the frame shown again: on a resize, or once a lost context is made again. */
function again() {
  const last = client.shown
  if (last !== undefined) drawer?.draw(last.bitmap)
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
  client.ask({ width: w, height: h })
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
  >
    <div ref="box" class="frame">
      <canvas ref="canvas" role="img" :aria-label="t('live.label')" />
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
