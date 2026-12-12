<script setup lang="ts">
// A list's items (P4.07c), each with its place in its name, moved up or down, or removed; and one
// added at the end. The keyboard's focus goes with what was pressed: to the item added, with the
// one moved, and to the next as one is removed.
import { nextTick, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../Button.vue'
import IconButton from '../IconButton.vue'
import { initial, type Field, type Value } from './schema'
import SchemaField from './SchemaField.vue'

const props = defineProps<{ label: string; item: Field; path: string }>()
const items = defineModel<Value[]>({ required: true })
const { t } = useI18n()

/** A key of each item's own, so what is typed in it, or refused, goes with it as it moves. */
let next = 0
const keys = ref(items.value.map(() => next++))
watch(
  () => items.value.length,
  (length) => {
    if (length !== keys.value.length) keys.value = items.value.map(() => next++)
  },
  { flush: 'sync' },
)

const area = useTemplateRef('area')
/** Takes the focus to the first of `selectors` that can have it, in item `i`, or to *Add*. */
async function focus(i: number, ...selectors: string[]): Promise<void> {
  await nextTick()
  const item = area.value?.querySelector(`:scope > [data-item='${i}']`)
  const found = selectors.map((s) => item?.querySelector<HTMLElement>(s)).find((e) => e)
  ;(found ?? area.value?.querySelector<HTMLElement>(':scope > .add'))?.focus()
}

function change(now: Value[], keyed: number[]): void {
  keys.value = keyed
  items.value = now
}

function add(): void {
  change([...items.value, initial(props.item)], [...keys.value, next++])
  void focus(items.value.length, 'input, textarea, [role="combobox"], [role="switch"], button')
}

function remove(i: number): void {
  const but = <T,>(all: readonly T[]) => all.filter((_, n) => n !== i)
  const last = items.value.length - 1
  change(but(items.value), but(keys.value))
  void focus(Math.min(i, last - 1), '[data-do="remove"]')
}

function move(i: number, to: number): void {
  const swapped = <T,>(all: readonly T[]) =>
    all.map((one, n) => (n === i ? all[to]! : n === to ? all[i]! : one))
  change(swapped(items.value), swapped(keys.value))
  const [way, back] = to < i ? ['up', 'down'] : ['down', 'up']
  void focus(to, `[data-do="${way}"]:not(:disabled)`, `[data-do="${back}"]`)
}

const named = (i: number) => t('controls.schema.item', { label: props.label, n: i + 1 })
</script>

<template>
  <div ref="area" class="list">
    <div v-for="(one, i) in items" :key="keys[i]" class="item" :data-item="i">
      <SchemaField
        :field="item"
        :label="named(i)"
        :path="`${path}.${i}`"
        :model-value="one"
        @update:model-value="
          (now: Value) => (items = items.map((other, n) => (n === i ? now : other)))
        "
      />
      <div class="do">
        <IconButton
          icon="up"
          data-do="up"
          :label="t('controls.schema.up', { item: named(i) })"
          :disabled="i === 0"
          @click="move(i, i - 1)"
        />
        <IconButton
          icon="down"
          data-do="down"
          :label="t('controls.schema.down', { item: named(i) })"
          :disabled="i === items.length - 1"
          @click="move(i, i + 1)"
        />
        <IconButton
          icon="close"
          data-do="remove"
          :label="t('controls.schema.remove', { item: named(i) })"
          @click="remove(i)"
        />
      </div>
    </div>
    <Button class="add" :label="t('controls.schema.add')" @click="add" />
  </div>
</template>

<style scoped>
.list {
  display: grid;
  justify-items: start;
  gap: var(--space-3);
}

.item {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: start;
  inline-size: 100%;
  gap: var(--space-2);
}

.do {
  display: flex;
}
</style>
