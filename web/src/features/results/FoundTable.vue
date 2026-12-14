<script setup lang="ts">
// The table of the run that found a frame's outlines (P4.10b′, W7.6), under its picture: read from
// its file, its columns' units from its artifact; sorted by a column's heading, ascending first,
// again descending; a hundred rows a page. A row's first cell shows its outline on the picture;
// the outline chosen marks its row, and the page that holds it is shown.
import { computed, nextTick, ref, useId, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useApi } from '../../api/client'
import Button from '../../ui/Button.vue'
import Icon from '../../ui/Icon.vue'
import {
  columnsOf,
  keyOf,
  order,
  PAGE,
  readTable,
  shownAs,
  type Direction,
  type Table,
} from './table'
import { useFile } from './useFile'

const props = defineProps<{
  /** The table: its artifact's id and name, what it says of its columns, and its file. */
  table: { artifact: string; name: string; about: unknown; dataset: string; path: string }
  /** The label of the outline chosen, which a row's key is. */
  chosen?: string
}>()
const emit = defineEmits<{
  /** The row keyed `key` was pressed: its outline is to be shown. */
  show: [key: string]
}>()
const { t } = useI18n()
const title = useId()

const file = useFile(useApi(), () => props.table)
const read = computed((): { table: Table } | { why: string } | undefined => {
  const text = file.text.value
  if (text === undefined) return undefined
  try {
    return { table: readTable(text, columnsOf(props.table.about)) }
  } catch (e) {
    return { why: e instanceof Error ? e.message : String(e) }
  }
})
const found = computed(() => (read.value && 'table' in read.value ? read.value.table : undefined))
const unread = computed(
  () => file.unread.value ?? (read.value && 'why' in read.value ? read.value.why : undefined),
)

const by = ref<number>()
const direction = ref<Direction>('ascending')
/** Sorts by `column`, ascending, or the other way if it is sorted by it: from the first page, or
 * the chosen row's. */
function sortBy(column: number) {
  if (by.value === column)
    direction.value = direction.value === 'ascending' ? 'descending' : 'ascending'
  else [by.value, direction.value] = [column, 'ascending']
  page.value = 0
}
const sortOf = (column: number) => (by.value === column ? direction.value : 'none')

const sorted = computed(() =>
  found.value === undefined ? [] : order(found.value.rows, by.value, direction.value),
)
const page = ref(0)
const pages = computed(() => Math.ceil(sorted.value.length / PAGE))
const rows = computed(() => sorted.value.slice(page.value * PAGE, (page.value + 1) * PAGE))
const at = computed(() => ({
  from: (page.value * PAGE + 1).toLocaleString(),
  to: Math.min((page.value + 1) * PAGE, sorted.value.length).toLocaleString(),
  n: sorted.value.length.toLocaleString(),
}))

const scroll = useTemplateRef('scroll')
// The outline chosen, its row's page shown and the row scrolled to: as it is chosen, and as the
// rows are read or sorted. Not at once: the rows are read after the table is first drawn.
watch([() => props.chosen, sorted], async ([chosen]) => {
  if (chosen === undefined || found.value === undefined) return
  const rowsRead = found.value.rows
  const place = sorted.value.findIndex((k) => keyOf(rowsRead[k]!) === chosen)
  if (place < 0) return
  page.value = Math.floor(place / PAGE)
  await nextTick()
  scroll.value?.querySelector('tr[aria-current="true"]')?.scrollIntoView?.({ block: 'nearest' })
})

const yes = computed(() => t('outlines.table.yes'))
const no = computed(() => t('outlines.table.no'))
</script>

<template>
  <!-- Its rows are the region its heading names, not the whole: one landmark of that name. The
  heading is for those who hear it: the switch over it shows its name. -->
  <section class="found">
    <h2 :id="title" class="visually-hidden">{{ props.table.name }}</h2>
    <div v-if="found && found.rows.length > PAGE" class="head">
      <span class="rows" data-rows>{{ t('outlines.table.rows', at) }}</span>
      <Button :label="t('outlines.table.before')" :disabled="page === 0" @click="page -= 1" />
      <Button :label="t('outlines.table.after')" :disabled="page >= pages - 1" @click="page += 1" />
    </div>
    <p v-if="unread" class="refused" role="alert">
      {{ t('outlines.table.unread', { why: unread }) }}
    </p>
    <p v-else-if="!found" class="none" role="status">{{ t('outlines.table.reading') }}</p>
    <p v-else-if="found.rows.length === 0" class="none">{{ t('outlines.table.none') }}</p>
    <div v-else ref="scroll" class="scroll" tabindex="0" role="region" :aria-labelledby="title">
      <table>
        <thead>
          <tr>
            <th
              v-for="(column, c) in found.columns"
              :key="column.name"
              scope="col"
              :class="{ text: c === 0 || column.type === 'text' }"
              :aria-sort="sortOf(c)"
            >
              <button type="button" @click="sortBy(c)">
                {{
                  column.unit
                    ? t('outlines.table.unit', { name: column.name, unit: column.unit })
                    : column.name
                }}
                <Icon v-if="by === c" :name="direction === 'ascending' ? 'up' : 'down'" />
              </button>
            </th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="k in rows"
            :key="k"
            :data-key="keyOf(found.rows[k]!)"
            :aria-current="
              keyOf(found.rows[k]!) === chosen && chosen !== undefined ? 'true' : undefined
            "
          >
            <template v-for="(cell, c) in found.rows[k]" :key="c">
              <th v-if="c === 0" scope="row">
                <button
                  v-if="keyOf(found.rows[k]!) !== undefined"
                  type="button"
                  class="key"
                  :aria-label="t('outlines.table.show', { key: keyOf(found.rows[k]!) })"
                  @click="emit('show', keyOf(found.rows[k]!)!)"
                >
                  {{ shownAs(cell, found.columns[c]!.type, yes, no) }}
                </button>
              </th>
              <td v-else :class="{ text: found.columns[c]!.type === 'text' }">
                {{ shownAs(cell, found.columns[c]!.type, yes, no) }}
              </td>
            </template>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>

<style scoped>
.found {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  block-size: 100%;
}

.head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2) var(--space-4);
}

.rows {
  color: var(--text-muted);
  font-size: var(--font-size-small);
  font-variant-numeric: tabular-nums;
}

.scroll {
  flex: 1;
  min-block-size: 0;
  overflow: auto;
}

table {
  border-collapse: collapse;
  font-size: var(--font-size-small);
  font-variant-numeric: tabular-nums;
}

th,
td {
  padding: var(--space-1) var(--space-2);
  border-block-end: 1px solid var(--line-hairline);
  text-align: end;
  white-space: nowrap;
}

thead th {
  position: sticky;
  inset-block-start: 0;
  background: var(--surface-page);
  vertical-align: bottom;
}

thead button,
.key {
  padding: 0;
  border: 0;
  background: none;
  color: inherit;
  font: inherit;
  cursor: pointer;
}

thead button {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  font-weight: var(--weight-semibold);
}

.key {
  color: var(--accent-text);
  text-decoration: underline;
}

.text,
tbody th {
  text-align: start;
}

tbody th {
  font-weight: var(--weight-regular);
}

tr[aria-current='true'] {
  background: var(--accent-tint);
}

p {
  margin: 0;
}

.none {
  color: var(--text-muted);
}

.refused {
  color: var(--danger);
}
</style>
