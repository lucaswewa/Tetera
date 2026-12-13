<script setup lang="ts">
// A run's values (P4.09b′): a row a frame, a column each scalar and each name of each table the
// recipe gave, read once as it opens, as a result's frames don't change. Sorted by any column, by
// its heading's button, ascending first, again descending; a hundred rows shown, and a hundred more
// at a time.
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useApi } from '../../api/client'
import { useReading } from '../../api/reading'
import Button from '../../ui/Button.vue'
import Icon from '../../ui/Icon.vue'
import { figures, framesOf, SHOWN, sorted, tableOf, type Direction } from './table'

const props = defineProps<{ dataset: string; frames: number }>()
const { t } = useI18n()
const api = useApi()

const { value: read, unread } = useReading(
  () => props.dataset,
  (signal) => framesOf(api, props.dataset, props.frames, signal),
  { bears: () => false },
)
const table = computed(() => (read.value === undefined ? undefined : tableOf(read.value)))
const named = computed(() => table.value?.rows.some(({ name }) => name !== null) ?? false)

/** The column sorted by, none for the frames' order, and which way. */
const by = ref<string>()
const direction = ref<Direction>('ascending')
function sortBy(key: string | undefined): void {
  if (by.value === key)
    direction.value = direction.value === 'ascending' ? 'descending' : 'ascending'
  else [by.value, direction.value] = [key, 'ascending']
}
const sortOf = (key: string | undefined) => (by.value === key ? direction.value : 'none')

const shown = ref(SHOWN)
const rows = computed(() =>
  table.value === undefined ? [] : sorted(table.value.rows, by.value, direction.value),
)
</script>

<template>
  <div class="values" data-values>
    <p v-if="unread !== undefined" class="refused" role="alert">
      {{ t('results.values.unread', { why: unread }) }}
    </p>
    <p v-else-if="table === undefined" role="status">{{ t('results.values.reading') }}</p>
    <p v-else-if="table.columns.length === 0" class="none">{{ t('results.values.none') }}</p>
    <template v-else>
      <div class="scroll">
        <table>
          <thead>
            <tr>
              <th scope="col" :aria-sort="sortOf(undefined)">
                <button type="button" @click="sortBy(undefined)">
                  {{ t('results.values.frame') }}
                  <Icon v-if="by === undefined" :name="direction === 'ascending' ? 'up' : 'down'" />
                </button>
              </th>
              <th v-if="named" scope="col">{{ t('results.values.name') }}</th>
              <th
                v-for="column in table.columns"
                :key="column.key"
                scope="col"
                :aria-sort="sortOf(column.key)"
                :data-column="column.key"
              >
                <button type="button" @click="sortBy(column.key)">
                  {{ column.key }}
                  <Icon
                    v-if="by === column.key"
                    :name="direction === 'ascending' ? 'up' : 'down'"
                  />
                </button>
              </th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in rows.slice(0, shown)" :key="row.index" :data-frame="row.index">
              <th scope="row">{{ row.index + 1 }}</th>
              <td v-if="named">{{ row.name ?? '' }}</td>
              <td v-for="column in table.columns" :key="column.key">
                {{ row.cells.has(column.key) ? figures(row.cells.get(column.key)!) : '' }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <p class="counted">
        {{
          t(
            'results.values.shown',
            { shown: Math.min(shown, rows.length), n: rows.length },
            rows.length,
          )
        }}
        <Button
          v-if="shown < rows.length"
          :label="t('results.values.more', { n: Math.min(SHOWN, rows.length - shown) })"
          @click="shown += SHOWN"
        />
      </p>
    </template>
  </div>
</template>

<style scoped>
.values {
  display: grid;
  gap: var(--space-2);
}

.scroll {
  max-inline-size: 100%;
  overflow-x: auto;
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
  vertical-align: bottom;
}

th button {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 0;
  border: none;
  background: none;
  color: var(--text);
  font: inherit;
  font-weight: var(--weight-semibold);
  cursor: pointer;
}

tbody th {
  color: var(--text-muted);
  font-weight: var(--weight-regular);
}

p {
  margin: 0;
}

.counted {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
  color: var(--text-muted);
}

.none {
  color: var(--text-muted);
}

.refused {
  color: var(--danger);
}
</style>
