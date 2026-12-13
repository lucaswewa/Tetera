<script setup lang="ts">
// The datasets as cards (P4.08a′), each a link to its dataset's address. The grid is one stop for
// Tab, at the card last in the focus; the arrows, Home and End move along it, and Enter opens, as
// a link does. A card that goes from under the focus, deleted elsewhere, leaves it to the one that
// takes its place.
import { computed, nextTick, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { bytes } from '../../ui/bytes'
import { stamp } from '../../ui/time'
import { moved, type Dataset } from './datasets'
import DatasetThumbnail from './DatasetThumbnail.vue'
import { useGallery } from './store'

const props = defineProps<{
  datasets: readonly Dataset[]
  /** A dataset's kind, as it is said. */
  kind: (dataset: Dataset) => string
}>()

/** A card's dataset, to be deleted: its Delete key pressed. */
const emit = defineEmits<{ remove: [dataset: Dataset] }>()

const { t } = useI18n()
const gallery = useGallery()
const list = useTemplateRef('list')

const stop = computed(
  () => (props.datasets.find(({ id }) => id === gallery.at) ?? props.datasets[0])?.id,
)
const cards = () => [...(list.value?.querySelectorAll<HTMLElement>('a') ?? [])]
const focused = () => cards().findIndex((card) => card === document.activeElement)

function move(event: KeyboardEvent): void {
  if (event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return
  const all = cards()
  const at = focused()
  if (at < 0) return
  if (event.key === 'Delete') {
    event.preventDefault()
    emit('remove', props.datasets[at]!)
    return
  }
  // The first that isn't in the first one's row begins the next.
  const wrapped = all.findIndex((card) => card.offsetTop !== all[0]!.offsetTop)
  const to = moved(event.key, at, all.length, wrapped < 0 ? all.length : wrapped)
  if (to === undefined) return
  event.preventDefault()
  all[to]!.focus()
}

watch(
  () => props.datasets,
  async () => {
    const at = focused()
    if (at < 0) return
    await nextTick()
    if (focused() >= 0) return
    const all = cards()
    const next = all[Math.min(at, all.length - 1)] ?? list.value
    next?.focus()
  },
)
</script>

<template>
  <ul ref="list" class="cards" tabindex="-1" :aria-label="t('datasets.label')" @keydown="move">
    <li v-for="one in datasets" :key="one.id">
      <a
        class="card"
        :href="`#/gallery/${one.id}`"
        :tabindex="one.id === stop ? 0 : -1"
        :data-dataset="one.id"
        @focus="gallery.at = one.id"
      >
        <DatasetThumbnail :dataset="one.id" />
        <strong>{{ one.name }}</strong>
        <span>{{ kind(one) }}, {{ t('datasets.frames', one.frames) }}, {{ bytes(one.bytes) }}</span>
        <time :datetime="one.created">{{ stamp(new Date(one.created)) }}</time>
      </a>
    </li>
  </ul>
</template>

<style scoped src="./cards.css"></style>
<style scoped>
.card {
  color: var(--text);
  text-decoration: none;
}

.card:hover {
  border-color: var(--line-field);
}

strong {
  overflow-wrap: anywhere;
}

span,
time {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}
</style>
