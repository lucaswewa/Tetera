<script setup lang="ts">
// The measurements' table (P4.10a″), under the picture: the frame's shapes as kept, measured by the
// server as each change ends, a row a shape. A table of the frame's may be chosen whose points
// are counted in each. The rows measured last stay shown while the next are measured, and go
// with their frame. Exported as CSV from its own rows. Always as tall, its rows scrolled, so that
// the picture above it isn't moved as shapes come and go.
import { computed, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useReading } from '../../api/reading'
import Field from '../../ui/Field.vue'
import { places } from '../../ui/scale'
import Select from '../../ui/Select.vue'
import type { Drawing, Frame } from './drawing'
import type { Cell } from './csv'
import { channelsOf, nameOf, tableCsv, tableOf, type Column, type Measured } from './measurements'
import type { Shape } from './shapes'

const props = defineProps<{
  drawing: Drawing
  /** A pixel's side, µm, if it is known. */
  pixel: number | undefined
  /** The frame's tables, whose points may be counted. */
  tables: readonly { readonly id: string; readonly name: string }[]
}>()
const { t } = useI18n()
const api = useApi()

/** No table counted: an option's value can't be empty. */
const NONE = '-'
const counted = ref(NONE)
watch(
  () => props.tables,
  (now) => {
    if (!now.some(({ id }) => id === counted.value)) counted.value = NONE
  },
)
const options = computed(() => [
  { value: NONE, label: t('annotations.table.nothing') },
  ...props.tables.map(({ id, name }) => ({ value: id, label: name })),
])
const table = computed(() => (counted.value === NONE ? undefined : counted.value))

interface Answer {
  readonly where: Frame
  readonly shapes: readonly Shape[]
  readonly counting: boolean
  readonly measured: readonly Measured[]
}
const kept = computed(() => {
  const shown = props.drawing.shown.value
  return shown === undefined || shown.kept.shapes.length === 0 ? undefined : shown
})
const reading = useReading(
  () => (kept.value === undefined ? undefined : `${kept.value.kept.copy}/${table.value ?? ''}`),
  async (signal): Promise<Answer> => {
    const { where, kept: now } = kept.value!
    const counting = table.value !== undefined
    const shapes = [...now.shapes]
    const input = { ...where, shapes, table: table.value ?? null }
    const measured = await act(api, '/workspace/measure', input, { signal })
    return { where: { ...where }, shapes, counting, measured }
  },
  { bears: () => false },
)
const last = shallowRef<Answer>()
watch(reading.value, (now) => {
  if (now !== undefined) last.value = now
})
const answer = computed(() => {
  const now = reading.value.value ?? last.value
  const where = kept.value?.where
  const same = now?.where.dataset === where?.dataset && now?.where.frame === where?.frame
  return now !== undefined && same ? now : undefined
})
const measuring = computed(() => kept.value !== undefined && reading.value.value === undefined)
const rows = computed(() => {
  const now = answer.value
  if (now === undefined) return undefined
  const { shapes, measured, counting } = now
  return tableOf(shapes, measured, { um: props.pixel !== undefined, counting })
})

function heading(column: Column): string {
  const channels = rows.value === undefined ? 0 : channelsOf(rows.value)
  const unit = props.pixel === undefined ? 'px' : 'um'
  switch (column.of) {
    case 'length':
      return t('annotations.table.length', { unit: t(`annotations.table.${unit}`) })
    case 'area':
      return t('annotations.table.area', { unit: t(`annotations.table.${unit}2`) })
    case 'mean':
    case 'std':
      return channels > 1
        ? t(`annotations.table.${column.of}Of`, { n: column.channel })
        : t(`annotations.table.${column.of}`)
    default:
      return t(`annotations.table.${column.of}`)
  }
}
function shown(cell: Cell, column: Column): string {
  if (cell === null || cell === undefined) return ''
  const pixel = props.pixel ?? 1
  switch (column.of) {
    case 'kind':
      return t(`annotations.kinds.${cell}`)
    case 'length':
      return Number(cell).toFixed(places(pixel))
    case 'area':
      return Number(cell).toFixed(places(pixel * pixel))
    case 'mean':
    case 'std':
      return String(Number(Number(cell).toPrecision(4)))
    default:
      return String(cell)
  }
}
const csv = computed(() =>
  rows.value === undefined
    ? undefined
    : `data:text/csv;charset=utf-8,${encodeURIComponent(tableCsv(rows.value))}`,
)
const file = computed(() =>
  t('annotations.table.file', { n: (answer.value?.where.frame ?? 0) + 1 }),
)
</script>

<template>
  <section class="measurements" aria-labelledby="measurements-title">
    <div class="head">
      <h2 id="measurements-title">{{ t('annotations.table.title') }}</h2>
      <Field v-if="kept && tables.length > 0" :label="t('annotations.table.counting')">
        <Select v-model="counted" :options="options" />
      </Field>
      <a v-if="kept && csv" :href="csv" :download="file" data-csv>{{
        t('annotations.table.csv')
      }}</a>
      <span v-if="measuring && !reading.unread.value" class="measuring" role="status">
        {{ t('annotations.table.measuring') }}
      </span>
    </div>
    <p v-if="!kept" class="none">{{ t('annotations.table.none') }}</p>
    <p v-else-if="reading.unread.value" class="refused" role="alert">
      {{ t('annotations.table.unread', { why: reading.unread.value }) }}
    </p>
    <div
      v-if="kept && rows"
      class="scroll"
      tabindex="0"
      role="region"
      :aria-label="t('annotations.table.rows')"
    >
      <table>
        <thead>
          <tr>
            <th
              v-for="(column, c) in rows.columns"
              :key="c"
              scope="col"
              :class="{ text: c <= 1 }"
              :data-column="nameOf(column, rows, channelsOf(rows))"
            >
              {{ heading(column) }}
            </th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(row, r) in rows.rows" :key="r" :data-row="r">
            <template v-for="(cell, c) in row" :key="c">
              <th v-if="c === 0" scope="row">{{ shown(cell, rows.columns[c]!) }}</th>
              <td v-else :class="{ text: c === 1 }">{{ shown(cell, rows.columns[c]!) }}</td>
            </template>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>

<style scoped>
.measurements {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  block-size: 11rem;
}

.head {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: var(--space-2) var(--space-4);
}

h2 {
  margin: 0;
  font-size: var(--font-size-body);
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

.text,
tbody th {
  text-align: start;
}

tbody th {
  font-weight: var(--weight-regular);
}

p {
  margin: 0;
}

.measuring,
.none {
  color: var(--text-muted);
}

.refused {
  color: var(--danger);
}
</style>
