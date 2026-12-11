<script setup lang="ts">
// The rail's tabs (P4.04a): one toolbar of links, so one Tab stop, moved along with the arrows,
// Home and End (WAI-ARIA APG's toolbar, OScope's ADR-0048), and opened with Enter or a click. The
// chosen tab is the page's, filled with the accent. The working tabs at the top, the instrument's
// own at the bottom.
import { computed, ref, watch } from 'vue'
import { RouterLink } from 'vue-router'
import Icon from '../../ui/Icon.vue'
import type { IconName } from '../../ui/icons'

/** A tab, as the rail shows it: its route's name, its icon over a short label. */
export interface RailItem {
  readonly name: string
  readonly label: string
  readonly icon: IconName
  readonly place: 'top' | 'bottom'
}

const props = defineProps<{
  items: readonly RailItem[]
  chosen: string | undefined
  label: string
}>()

/** The items with their place in the rail, by group. */
const groups = computed(() => {
  const placed = props.items.map((item, index) => ({ ...item, index }))
  return (['top', 'bottom'] as const).map((place) => ({
    place,
    items: placed.filter((item) => item.place === place),
  }))
})

const links: (HTMLElement | undefined)[] = []
/** The one item Tab reaches: the chosen tab, or the last focused. */
const stop = ref(0)

watch(
  () => props.chosen,
  (chosen) => {
    const index = props.items.findIndex((item) => item.name === chosen)
    if (index >= 0) stop.value = index
  },
  { immediate: true },
)

/** The item a key moves to, from `at`, in a rail of `count`; undefined for another key. */
function moved(key: string, at: number, count: number): number | undefined {
  if (key === 'ArrowDown' || key === 'ArrowRight') return (at + 1) % count
  if (key === 'ArrowUp' || key === 'ArrowLeft') return (at - 1 + count) % count
  if (key === 'Home') return 0
  if (key === 'End') return count - 1
  return undefined
}

function move(event: KeyboardEvent) {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
  const to = moved(event.key, stop.value, props.items.length)
  if (to === undefined) return
  event.preventDefault()
  // Its focus moves the stop.
  links[to]?.focus()
}
</script>

<template>
  <div
    class="rail-tabs"
    role="toolbar"
    aria-orientation="vertical"
    :aria-label="label"
    @keydown="move"
  >
    <div v-for="group in groups" :key="group.place" class="group" :class="group.place">
      <RouterLink
        v-for="item in group.items"
        :key="item.name"
        v-slot="{ href, navigate }"
        :to="{ name: item.name }"
        custom
      >
        <a
          :ref="(link) => (links[item.index] = (link as HTMLElement | null) ?? undefined)"
          class="item"
          :href="href"
          :tabindex="item.index === stop ? 0 : -1"
          :aria-current="item.name === chosen ? 'page' : undefined"
          @click="navigate"
          @focus="stop = item.index"
        >
          <Icon :name="item.icon" large />
          <span class="label">{{ item.label }}</span>
        </a>
      </RouterLink>
    </div>
  </div>
</template>

<style scoped>
.rail-tabs {
  display: flex;
  flex: 1 0 auto;
  flex-direction: column;
}

.group {
  display: grid;
  gap: var(--space-1);
}

.bottom {
  margin-block-start: auto;
  padding-block-start: var(--space-4);
}

.item {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  block-size: 64px;
  margin-inline: 6px;
  border-radius: var(--radius-raised);
  color: var(--text-muted);
  font-size: var(--font-size-small);
  text-decoration: none;
}

.item:hover {
  background: var(--surface-hover);
  color: var(--text);
}

.item[aria-current='page'] {
  background: var(--accent-fill);
  color: var(--accent-on-fill);
}

.item[aria-current='page']:hover {
  background: var(--accent-fill-hover);
}

.label {
  max-inline-size: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
