<script setup lang="ts">
// The outlines found in a frame, over its picture (P4.10b, W7.6): drawn on a canvas once a frame as
// the view moves, so that thousands stay quick; labelled once they are large enough to read; the
// one chosen in the chosen colour. Far enough that the whole frame fits in `WHOLE` device pixels,
// all are drawn once on a canvas of their own, which is only moved as the view pans, and drawn
// larger or smaller as it zooms until the zoom settles; nearer, only those in the view are drawn,
// and they are few. Above them, how many there are in the view and in the frame, and to a mm². It
// takes no pointer: a click on the picture chooses.
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import {
  density,
  draw,
  seen,
  within,
  type Density,
  type Drawn,
  type Ink,
  type Point,
  type View,
} from './outlines'
import type { Chosen, Read } from './useOutlines'

const props = defineProps<{
  shown: readonly Read[]
  chosen?: Chosen
  view: View
  /** A pixel's side, µm, if it is known. */
  pixel?: number
  /** Why outlines couldn't be read. */
  unread?: string
  /** The look in use: the outlines are drawn again as it changes. */
  look?: string
}>()
const { t } = useI18n()

const canvas = useTemplateRef('canvas')
/** The canvas's size, CSS pixels. */
const size = ref<[number, number]>([0, 0])
/** How many outlines were drawn last. */
const drawn = ref(0)
let observer: ResizeObserver | undefined
let frame: number | undefined

/** The most device pixels of the frame drawn whole: some 32 MB. */
const WHOLE = 8 * 1024 * 1024
/** CSS pixels around the frame drawn whole, for the halos and the labels above. */
const MARGIN = 24
/** How long, ms, a zoom stays the same before the whole is drawn again at it. */
const SETTLE = 150

/** The frame's outlines drawn whole: on what, at what scale, and of what. */
interface Whole {
  readonly canvas: HTMLCanvasElement
  readonly scale: number
  readonly of: readonly unknown[]
}
let whole: Whole | undefined
/** The last scale drawn at, and since when. */
let zoomed = { scale: 0, since: 0 }
let settling: ReturnType<typeof setTimeout> | undefined

/** The colours and font of the page's tokens, read as they are drawn: the theme may change. */
function ink(element: HTMLCanvasElement) {
  const style = getComputedStyle(element)
  return {
    line: style.getPropertyValue('--overlay-line'),
    halo: style.getPropertyValue('--overlay-halo'),
    chosen: style.getPropertyValue('--accent-fill'),
    font: `${style.fontSize} ${style.fontFamily}`,
  }
}

/** `sets` drawn whole, a frame `across` by `down` CSS pixels and its margin, at `scale`. */
function drawWhole(sets: Drawn[], scale: number, [across, down]: Point, ratio: number, look: Ink) {
  const made = document.createElement('canvas')
  made.width = Math.round(across * ratio)
  made.height = Math.round(down * ratio)
  const pen = made.getContext('2d')!
  pen.setTransform(ratio, 0, 0, ratio, 0, 0)
  draw(pen, sets, { x: MARGIN, y: MARGIN, scale }, [across, down], look)
  return made
}

function paint() {
  frame = undefined
  const element = canvas.value
  const pen = element?.getContext('2d')
  if (!element || !pen) return
  const [width, height] = size.value
  const ratio = devicePixelRatio
  element.width = Math.round(width * ratio)
  element.height = Math.round(height * ratio)
  pen.setTransform(ratio, 0, 0, ratio, 0, 0)
  const { view, shown, chosen } = props
  if (shown.length === 0) {
    whole = undefined
    drawn.value = 0
    return
  }
  const box = seen(view, width, height)
  drawn.value = shown.reduce((n, { outlines }) => n + within(outlines.outlines, box).length, 0)
  const look = ink(element)
  const sets = shown.map(({ outlines }): Drawn => ({ outlines: outlines.outlines }))
  const across = Math.max(0, ...shown.map(({ outlines }) => outlines.width)) * view.scale
  const down = Math.max(0, ...shown.map(({ outlines }) => outlines.height)) * view.scale
  const sides: Point = [across + 2 * MARGIN, down + 2 * MARGIN]
  if (sides[0] * sides[1] * ratio * ratio > WHOLE) {
    whole = undefined
    const marked = shown.map(({ artifact }, k) => ({
      ...sets[k]!,
      chosen: chosen?.artifact === artifact ? chosen.index : undefined,
    }))
    draw(pen, marked, view, size.value, look)
    return
  }
  const of = [shown, JSON.stringify(look), ratio]
  const same = whole?.of.every((one, k) => one === of[k]) === true
  if (zoomed.scale !== view.scale) zoomed = { scale: view.scale, since: performance.now() }
  if (!same || whole!.scale !== view.scale) {
    if (same && performance.now() - zoomed.since < SETTLE) {
      // Still zooming: the last whole, larger or smaller, until the zoom settles.
      clearTimeout(settling)
      settling = setTimeout(again, SETTLE)
    } else {
      whole = { canvas: drawWhole(sets, view.scale, sides, ratio, look), scale: view.scale, of }
    }
  }
  const by = view.scale / whole!.scale
  const [w, h] = [whole!.canvas.width / ratio, whole!.canvas.height / ratio]
  pen.drawImage(whole!.canvas, view.x - MARGIN * by, view.y - MARGIN * by, w * by, h * by)
  // The one chosen, over the whole, drawn as it changes without drawing the whole again.
  const set = shown.findIndex(({ artifact }) => artifact === chosen?.artifact)
  if (set >= 0) {
    const one = sets[set]!.outlines[chosen!.index]!
    draw(pen, [{ outlines: [one], chosen: 0 }], view, size.value, look)
  }
}
/** Draws once, at the next frame, however often it is asked before. */
function again() {
  frame ??= requestAnimationFrame(paint)
}

onMounted(() => {
  const { width, height } = canvas.value!.getBoundingClientRect()
  size.value = [width, height]
  observer = new ResizeObserver(([entry]) => {
    if (entry === undefined) return
    size.value = [entry.contentRect.width, entry.contentRect.height]
  })
  observer.observe(canvas.value!)
  again()
})
onBeforeUnmount(() => {
  observer?.disconnect()
  if (frame !== undefined) cancelAnimationFrame(frame)
  clearTimeout(settling)
  whole = undefined
})
watch(() => [props.shown, props.chosen, props.view, props.look, size.value], again)

/** A count, and to a mm² if it is known, in words. */
const counted = ({ count, perMm2 }: Density, where: 'view' | 'frame') =>
  perMm2 === undefined
    ? t(`outlines.${where}`, { count: count.toLocaleString() })
    : t(`outlines.${where}Mm2`, {
        count: count.toLocaleString(),
        density: Math.round(perMm2).toLocaleString(),
      })
const densities = computed(() =>
  props.shown.map(({ artifact, name, outlines }) => {
    const { width, height } = outlines
    const all = outlines.outlines
    const inView = density(all, seen(props.view, ...size.value), outlines, props.pixel)
    const inFrame = density(
      all,
      { left: 0, top: 0, right: width, bottom: height },
      outlines,
      props.pixel,
    )
    return {
      artifact,
      text: t('outlines.density', {
        name,
        view: counted(inView, 'view'),
        frame: counted(inFrame, 'frame'),
      }),
    }
  }),
)
</script>

<template>
  <canvas
    ref="canvas"
    class="outlines"
    aria-hidden="true"
    :data-drawn="drawn"
    :data-sets="shown.length"
    :data-chosen="chosen ? `${chosen.artifact}/${chosen.index}` : undefined"
    :data-view="`${view.x} ${view.y} ${view.scale}`"
  />
  <div v-if="densities.length > 0 || unread" class="counts">
    <p v-for="one in densities" :key="one.artifact" :data-density="one.artifact">
      {{ one.text }}
    </p>
    <p v-if="unread" class="unread" role="alert">{{ t('outlines.unread', { why: unread }) }}</p>
  </div>
</template>

<style scoped>
.outlines {
  position: absolute;
  inset: 0;
  inline-size: 100%;
  block-size: 100%;
  pointer-events: none;
  font-size: var(--font-size-small);
}

.counts {
  position: absolute;
  inset-block-start: var(--space-2);
  inset-inline-start: var(--space-2);
  display: grid;
  gap: var(--space-1);
  max-inline-size: calc(100% - 14rem);
  pointer-events: none;
}

.counts p {
  margin: 0;
  padding: var(--space-1) var(--space-2);
  background: var(--overlay-halo);
  color: var(--overlay-line);
  font-size: var(--font-size-small);
}
</style>
