<script setup lang="ts">
// The tools' panel (P4.10a′): the tool; what its keys are; the shape being drawn, measured as it
// is; and the frame's shapes, each with its label, kind and measures, pressed to choose it. The
// one chosen is labelled and removed here. Measures are in µm from the frame's pixel, or in its
// pixels while that isn't known. Whether the shapes are saved, or why not (P4.10a″); a label is
// as long as the server keeps, and its change ends as it is left.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import { places } from '../../ui/scale'
import TextField from '../../ui/TextField.vue'
import ToggleGroup from '../../ui/ToggleGroup.vue'
import type { Drawing } from './drawing'
import type { Standing } from './kept'
import { measures, type Place } from './shapes'
import { TOOLS, type Tool } from './tools'

const props = defineProps<{
  drawing: Drawing
  /** A pixel's side, µm, if it is known. */
  pixel: number | undefined
  /** How the shapes stand with the server, once one has been saved or refused. */
  standing?: Standing | undefined
  /** Why the shapes kept can't be read, if they can't. */
  unread?: string | undefined
}>()
/** The longest label the server keeps. */
const LONGEST = 64
const { t } = useI18n()

const tools = computed(() =>
  TOOLS.map((value) => ({ value, label: t(`annotations.tools.${value}`) })),
)
const tool = computed({
  get: () => props.drawing.tool.value,
  set: (next: string) => props.drawing.use(next as Tool),
})
const chosen = computed(() => {
  const k = props.drawing.chosen.value
  return k === undefined ? undefined : props.drawing.shapes.value[k]
})

/** `place`'s measures, in words: in µm, or in the frame's pixels while a pixel's size isn't known. */
function measured(place: Place): string {
  const pixel = props.pixel ?? 1
  const unit = props.pixel === undefined ? 'px' : 'um'
  const { lengthUm, areaUm2 } = measures(place, pixel)
  const long = (value: number) => t(`annotations.${unit}`, { value: value.toFixed(places(pixel)) })
  const square = (value: number) =>
    t(`annotations.${unit}2`, { value: value.toFixed(places(pixel * pixel)) })
  switch (place.shape) {
    case 'point':
      return t('annotations.at', { x: long(place.x * pixel), y: long(place.y * pixel) })
    case 'line':
      return long(lengthUm!)
    default:
      return t('annotations.closed', { area: square(areaUm2!), perimeter: long(lengthUm!) })
  }
}
</script>

<template>
  <section class="panel" :aria-label="t('annotations.title')">
    <h2>{{ t('annotations.title') }}</h2>
    <Field :label="t('annotations.tool')">
      <ToggleGroup v-model="tool" :options="tools" />
    </Field>
    <p class="keys">
      {{ t(tool === 'select' ? 'annotations.keys.select' : 'annotations.keys.draw') }}
    </p>
    <p v-if="unread" class="refused" role="alert">{{ t('annotations.unread', { why: unread }) }}</p>
    <p v-if="standing?.state === 'refused'" class="refused" role="alert" data-kept="refused">
      {{ t('annotations.refused', { why: standing.why }) }}
    </p>
    <p v-else-if="standing" class="kept" role="status" :data-kept="standing.state">
      {{ t(`annotations.${standing.state}`) }}
    </p>
    <p v-if="drawing.preview.value" class="drawing" data-drawing>
      {{ t('annotations.drawing', { measures: measured(drawing.preview.value) }) }}
    </p>
    <ul v-if="drawing.shapes.value.length > 0">
      <li
        v-for="(shape, k) in drawing.shapes.value"
        :key="k"
        :data-shape="k"
        :class="{ chosen: k === drawing.chosen.value }"
      >
        <Button
          class="pick"
          kind="bare"
          :label="shape.label || t(`annotations.kinds.${shape.at.shape}`)"
          :aria-pressed="k === drawing.chosen.value"
          @click="drawing.choose(k)"
        />
        <span class="about">{{ t(`annotations.kinds.${shape.at.shape}`) }}</span>
        <span class="measures" data-measures>{{ measured(shape.at) }}</span>
      </li>
    </ul>
    <p v-else class="none">{{ t('annotations.none') }}</p>
    <div v-if="chosen" class="chosen-one">
      <Field :label="t('annotations.label')">
        <TextField
          :model-value="chosen.label ?? ''"
          :maxlength="LONGEST"
          @update:model-value="drawing.relabel(drawing.chosen.value!, $event)"
          @change="drawing.settle()"
        />
      </Field>
      <Button
        kind="danger"
        :label="
          t('annotations.remove', {
            label: chosen.label || t(`annotations.kinds.${chosen.at.shape}`),
          })
        "
        @click="drawing.remove(drawing.chosen.value!)"
      />
    </div>
  </section>
</template>

<style scoped>
.panel,
.chosen-one {
  display: grid;
  gap: var(--space-2);
}

ul {
  display: grid;
  gap: var(--space-1);
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 0 var(--space-2);
  align-items: baseline;
  padding-inline-start: var(--space-2);
  border-inline-start: var(--focus-width) solid var(--line-clear);
}

li.chosen {
  border-inline-start-color: var(--accent-text);
}

.pick {
  justify-self: start;
}

.measures {
  grid-column: 1 / -1;
  font-variant-numeric: tabular-nums;
}

.about,
.keys,
.none {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.drawing {
  margin: 0;
  font-variant-numeric: tabular-nums;
}

.keys,
.none,
.kept,
.refused {
  margin: 0;
}

.kept {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.refused {
  color: var(--danger);
}
</style>
