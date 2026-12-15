<script setup lang="ts">
// A list that draws only the rows in view (P4.11c, OScope's W4.2): `count` rows of one height,
// `rem` each, in a box that scrolls, each row the `row` slot's for its index; a few above and
// below the view drawn too, so a scroll doesn't show a gap. While `follow` is set, a row added
// scrolls the list to its end; scrolled away from the end, the list says so with
// `update:follow`, and back at it, the same.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

const props = withDefaults(
  defineProps<{
    /** The rows. */
    count: number
    /** Each row's height, rem. */
    rem?: number
    /** Whether the list keeps to its end as rows are added. */
    follow?: boolean
    /** The list's name, for assistive technology. */
    label: string
  }>(),
  { rem: 1.75, follow: false },
)
const emit = defineEmits<{ 'update:follow': [following: boolean] }>()

/** The rows drawn beyond the view, above and below. */
const OVER = 8

const box = ref<HTMLElement>()
/** Where the box is scrolled to, and how tall it is, px. */
const top = ref(0)
const tall = ref(0)
/** A row's height, px: `rem` of the page's own font size. */
const height = ref(props.rem * 16)

/** The rows drawn: the first, and those up to the last. */
const drawn = computed(() => {
  const first = Math.max(0, Math.floor(top.value / height.value) - OVER)
  const last = Math.min(props.count, Math.ceil((top.value + tall.value) / height.value) + OVER)
  return Array.from({ length: Math.max(0, last - first) }, (_, i) => first + i)
})

/** Whether the box is scrolled to its end, within half a row. */
const atEnd = (element: HTMLElement) =>
  element.scrollTop + element.clientHeight >= element.scrollHeight - height.value / 2

function measure(): void {
  const element = box.value
  if (element === undefined) return
  top.value = element.scrollTop
  tall.value = element.clientHeight
}

/** Scrolls to the end. */
function toEnd(): void {
  const element = box.value
  if (element === undefined) return
  element.scrollTop = element.scrollHeight
  measure()
}

function scrolled(): void {
  const element = box.value
  if (element === undefined) return
  measure()
  const end = atEnd(element)
  if (end !== props.follow) emit('update:follow', end)
}

let resized: ResizeObserver | undefined
onMounted(() => {
  const size = Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
  if (Number.isFinite(size) && size > 0) height.value = props.rem * size
  measure()
  if (props.follow) toEnd()
  if (typeof ResizeObserver !== 'undefined' && box.value !== undefined) {
    resized = new ResizeObserver(() => (props.follow ? toEnd() : measure()))
    resized.observe(box.value)
  }
})
onBeforeUnmount(() => resized?.disconnect())

// Rows added, or following asked again: to the end once they are drawn.
watch(
  () => [props.count, props.follow] as const,
  async () => {
    if (!props.follow) return
    await nextTick()
    toEnd()
  },
)

defineExpose({ toEnd })
</script>

<template>
  <div ref="box" class="virtual" @scroll.passive="scrolled">
    <div
      class="rows"
      role="list"
      :aria-label="label"
      :style="{ blockSize: `${count * rem}rem` }"
      :data-count="count"
    >
      <div
        v-for="index in drawn"
        :key="index"
        class="row"
        role="listitem"
        :aria-setsize="count"
        :aria-posinset="index + 1"
        :style="{ insetBlockStart: `${index * rem}rem`, blockSize: `${rem}rem` }"
        :data-index="index"
      >
        <slot name="row" :index="index" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.virtual {
  overflow-y: auto;
  overscroll-behavior: contain;
  min-block-size: 0;
}

.rows {
  position: relative;
}

.row {
  position: absolute;
  inset-inline: 0;
  display: flex;
  align-items: stretch;
  overflow: hidden;
}
</style>
