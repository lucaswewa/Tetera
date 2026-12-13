<script setup lang="ts">
// What is recorded of each of a dataset's frames (P4.08a″), fifty at a time, as a long scan has
// thousands: its name, when it was taken after the first, where the stage was, its settings, and
// what a recipe gave of it. The page before is kept until the next is had. One table is one
// dataset's: another has its own, from its first page.
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import Button from '../../ui/Button.vue'
import { figures, PAGE, since, type Frame } from './details'
import { useReading } from '../../api/reading'

const props = defineProps<{ dataset: string; frames: number }>()
const { t } = useI18n()
const api = useApi()

const from = ref(0)
const page = useReading(
  () => props.dataset,
  (signal) =>
    act(
      api,
      '/datasets/frames',
      { id: props.dataset, from: from.value, count: PAGE },
      { signal },
    ) as Promise<Frame[]>,
  // Frames don't change once they are written.
  { also: [from], bears: () => false },
)
/** When the first frame was taken, in the camera's clock, from the first page. */
const first = ref<number>()
watch(page.value, (all) => {
  if (all?.[0]?.index === 0) first.value = all[0].meta.exposure_start
})

const rows = computed(() => page.value.value ?? [])
const start = computed(() => rows.value[0]?.index ?? 0)
const has = (some: (frame: Frame) => unknown) =>
  rows.value.some((frame) => ![undefined, null].includes(some(frame) as null))
const named = computed(() => has((frame) => frame.name))
const placed = computed(() => has((frame) => frame.meta.position))
const valued = computed(() => has((frame) => frame.values))
const taken = (frame: Frame) =>
  first.value === undefined ? '' : since(first.value, frame.meta.exposure_start)
</script>

<template>
  <section class="frames" :aria-label="t('dataset.frames')">
    <h3>{{ t('dataset.frames') }}</h3>
    <p v-if="page.unread.value" class="unread" role="alert">
      {{ t('dataset.framesUnread', { why: page.unread.value }) }}
    </p>
    <div v-if="frames > PAGE" class="pager">
      <Button
        :label="t('dataset.before', PAGE)"
        :disabled="from === 0"
        @click="from = Math.max(0, from - PAGE)"
      />
      <Button
        :label="t('dataset.after', PAGE)"
        :disabled="from + PAGE >= frames"
        @click="from += PAGE"
      />
      <p role="status">
        {{
          rows.length > 0
            ? t('dataset.page', { from: start + 1, to: start + rows.length, of: frames })
            : ''
        }}
      </p>
    </div>
    <div
      v-if="rows.length > 0"
      class="scrolls"
      tabindex="0"
      role="group"
      :aria-label="t('dataset.frames')"
    >
      <table>
        <thead>
          <tr>
            <th class="number">{{ t('dataset.number') }}</th>
            <th v-if="named">{{ t('dataset.name') }}</th>
            <th class="number">{{ t('dataset.taken') }}</th>
            <template v-if="placed">
              <th v-for="axis in ['x', 'y', 'z']" :key="axis" class="number">
                {{ t('dataset.axis', { axis }) }}
              </th>
            </template>
            <th class="number">{{ t('dataset.exposure') }}</th>
            <th class="number">{{ t('dataset.gain') }}</th>
            <th v-if="valued">{{ t('dataset.values') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="frame in rows" :key="frame.index">
            <td class="number">
              <a :href="`#/gallery/${dataset}/view/${frame.index + 1}`">{{ frame.index + 1 }}</a>
            </td>
            <td v-if="named">{{ frame.name }}</td>
            <td class="number">{{ taken(frame) }}</td>
            <template v-if="placed">
              <td v-for="axis in ['x', 'y', 'z'] as const" :key="axis" class="number">
                {{ frame.meta.position?.[axis].toFixed(2) }}
              </td>
            </template>
            <td class="number">{{ figures(frame.meta.exposure) }}</td>
            <td class="number">{{ figures(frame.meta.gain) }}</td>
            <td v-if="valued">{{ frame.values ? JSON.stringify(frame.values) : '' }}</td>
          </tr>
        </tbody>
      </table>
    </div>
  </section>
</template>

<style scoped src="./table.css"></style>
<style scoped>
.frames {
  display: grid;
  gap: var(--space-2);
  min-inline-size: 0;
}

.pager {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
}

.unread {
  color: var(--danger);
}
</style>
