<script setup lang="ts">
// Two runs of a dataset compared (P4.09b′; OScope's W7.4): any two chosen, the newest and the one
// before it at first. What differs between what they ran, each by its path: a step's node, the
// version that ran, each parameter to its leaves, what feeds each input, the recipe's inputs and
// outputs, and how it ran. Then their values side by side at a frame chosen, those that differ
// marked.
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useApi } from '../../api/client'
import { useReading } from '../../api/reading'
import Field from '../../ui/Field.vue'
import NumberField from '../../ui/NumberField.vue'
import Select from '../../ui/Select.vue'
import { stamp } from '../../ui/time'
import { differences } from './compare'
import type { Ran } from './runs'
import { figures, framesOf, tableOf } from './table'

const props = defineProps<{ runs: readonly Ran[] }>()
const { t } = useI18n()
const api = useApi()

const a = ref('')
const b = ref('')
// The newest and the one before it, until one chosen is gone.
watch(
  () => props.runs.map(({ key }) => key),
  (keys) => {
    if (!keys.includes(b.value)) b.value = keys[0] ?? ''
    if (!keys.includes(a.value) || a.value === b.value)
      a.value = keys.find((key) => key !== b.value) ?? ''
  },
  { immediate: true },
)
const options = computed(() =>
  props.runs.map(({ key, provenance, created }) => ({
    value: key,
    label: t('results.compare.run', {
      recipe: provenance.recipe.name,
      time: stamp(new Date(created)),
    }),
  })),
)
const runOf = (key: string) => props.runs.find((one) => one.key === key)
const both = computed(() => {
  const [x, y] = [runOf(a.value), runOf(b.value)]
  return x && y && x !== y ? ([x, y] as const) : undefined
})
const differ = computed(() =>
  both.value ? differences(both.value[0].provenance, both.value[1].provenance) : [],
)

/** A run's values are in each of its results: its first with frames. */
const valued = (ran: Ran) => ran.outputs.find(({ dataset }) => dataset.frames > 0)?.dataset
const { value: values, unread } = useReading(
  () => (both.value ? both.value.map((ran) => valued(ran)?.id ?? '').join(' ') : undefined),
  (signal) =>
    Promise.all(
      both.value!.map(async (ran) => {
        const one = valued(ran)
        return tableOf(one ? await framesOf(api, one.id, one.frames, signal) : [])
      }),
    ),
  { bears: () => false },
)
// The frame chosen, kept as the runs change, within the frames of those read.
const frame = ref(1)
const frames = computed(
  () => values.value && Math.max(1, ...values.value.map(({ rows }) => rows.length)),
)
watch(frames, (n) => n !== undefined && (frame.value = Math.min(frame.value, n)))
const side = computed(() => {
  if (values.value === undefined) return undefined
  const at = values.value.map(({ rows }) => rows.find(({ index }) => index === frame.value - 1))
  const keys = [...new Set(values.value.flatMap(({ columns }) => columns.map(({ key }) => key)))]
  return keys.map((key) => {
    const [x, y] = at.map((row) => row?.cells.get(key))
    return { key, a: x, b: y, differs: x !== y }
  })
})
const shown = (value: number | undefined) => (value === undefined ? '—' : figures(value))
</script>

<template>
  <section class="compared" data-compared aria-labelledby="compared-title">
    <h2 id="compared-title">{{ t('results.compare.title') }}</h2>
    <div class="chosen">
      <Field :label="t('results.compare.a')">
        <Select v-model="a" :options="options" />
      </Field>
      <Field :label="t('results.compare.b')">
        <Select v-model="b" :options="options" />
      </Field>
    </div>
    <p v-if="both === undefined" class="none">{{ t('results.compare.same') }}</p>
    <template v-else>
      <p v-if="differ.length === 0" class="none" data-differences="none">
        {{ t('results.compare.alike') }}
      </p>
      <table v-else data-differences>
        <caption>
          {{
            t('results.compare.differ', { n: differ.length }, differ.length)
          }}
        </caption>
        <thead>
          <tr>
            <th scope="col">{{ t('results.compare.what') }}</th>
            <th scope="col">{{ t('results.compare.a') }}</th>
            <th scope="col">{{ t('results.compare.b') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="one in differ" :key="one.path.join('.')" :data-path="one.path.join('.')">
            <th scope="row">
              <code>{{ one.path.join('.') }}</code>
            </th>
            <td>
              <code>{{ one.a ?? '—' }}</code>
            </td>
            <td>
              <code>{{ one.b ?? '—' }}</code>
            </td>
          </tr>
        </tbody>
      </table>

      <h3>{{ t('results.compare.values') }}</h3>
      <p v-if="unread !== undefined" class="refused" role="alert">
        {{ t('results.values.unread', { why: unread }) }}
      </p>
      <p v-else-if="side === undefined" role="status">{{ t('results.values.reading') }}</p>
      <p v-else-if="side.length === 0" class="none">{{ t('results.values.none') }}</p>
      <template v-else>
        <Field class="frame" :label="t('results.compare.frame', { n: frames })">
          <NumberField v-model="frame" :min="1" :max="frames" whole />
        </Field>
        <table data-side>
          <thead>
            <tr>
              <th scope="col">{{ t('results.compare.value') }}</th>
              <th scope="col">{{ t('results.compare.a') }}</th>
              <th scope="col">{{ t('results.compare.b') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="one in side"
              :key="one.key"
              :data-value="one.key"
              :data-differs="one.differs || undefined"
            >
              <th scope="row">
                {{ one.key }}
                <span v-if="one.differs" class="mark">{{ t('results.compare.differs') }}</span>
              </th>
              <td>{{ shown(one.a) }}</td>
              <td>{{ shown(one.b) }}</td>
            </tr>
          </tbody>
        </table>
      </template>
    </template>
  </section>
</template>

<style scoped>
.compared {
  display: grid;
  gap: var(--space-3);
  padding-block-start: var(--space-4);
  border-block-start: 1px solid var(--line-hairline);
}

h2,
h3,
p {
  margin: 0;
}

h2 {
  font-size: var(--font-size-heading);
}

h3 {
  font-size: var(--font-size-body);
}

.chosen {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-4);
}

table {
  border-collapse: collapse;
  font-size: var(--font-size-small);
  font-variant-numeric: tabular-nums;
  justify-self: start;
}

caption {
  padding-block-end: var(--space-1);
  color: var(--text-muted);
  text-align: start;
}

th,
td {
  padding: var(--space-1) var(--space-2);
  border-block-end: 1px solid var(--line-hairline);
  text-align: start;
  overflow-wrap: anywhere;
}

[data-side] td {
  text-align: end;
}

[data-differs] th,
[data-differs] td {
  font-weight: var(--weight-semibold);
}

.mark {
  color: var(--text-muted);
  font-weight: var(--weight-regular);
}

.frame {
  max-inline-size: 12rem;
}

.none {
  color: var(--text-muted);
}

.refused {
  color: var(--danger);
}
</style>
