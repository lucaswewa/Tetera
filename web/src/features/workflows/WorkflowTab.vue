<script setup lang="ts">
// Something an extension offers, in the Scan tab (P4.07c′): its form, drawn from its schema, in the
// pane; and beside it, so pressing it is never moved by the form, what it is, its buttons, and its
// run: how far it has got, then what it made, or why it failed. What is lacking is said before
// anything is sent, and what the server refuses is shown by the form.
import { computed, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useProperty } from '../../api/live'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import { useKeptFocus } from '../../ui/focus'
import { useNotices } from '../../ui/notices'
import PaneLayout from '../../ui/PaneLayout.vue'
import SchemaForm from '../../ui/schema/SchemaForm.vue'
import TextField from '../../ui/TextField.vue'
import type { Offer, Press } from './offers'
import { isOn, useWorkflows, type Job } from './store'
import WorkflowRun from './WorkflowRun.vue'

const props = defineProps<{ offer: Offer }>()
const { t } = useI18n()
const workflows = useWorkflows()
const notices = useNotices()
const active = useProperty('jobs', 'active')
const mine = computed(() => workflows.of(props.offer))
const on = computed(() => isOn(mine.value.job))

watch(
  () => active.state.value?.value as Job[] | undefined,
  (now) => now && void workflows.follow(props.offer, now),
  { immediate: true },
)
// A refusal is of what was typed then.
watch([() => mine.value.value, () => mine.value.dataset], () => (mine.value.refused = undefined))

const onDataset = computed(() => props.offer.presses.some((press) => press.onDataset))
/** Whether a button that runs on a dataset was pressed without one. */
const lacking = ref(false)
const missing = computed(() =>
  lacking.value && mine.value.dataset.trim() === '' ? t('controls.schema.needed') : undefined,
)

const form = useTemplateRef('form')
const dataset = useTemplateRef('dataset')
async function start(press: Press): Promise<void> {
  lacking.value = press.onDataset
  if (missing.value !== undefined) {
    dataset.value?.querySelector('input')?.focus()
    return
  }
  if (form.value?.check()) await workflows.start(props.offer, press)
}

async function cancel(): Promise<void> {
  try {
    await workflows.cancel(props.offer)
  } catch (e) {
    notices.refused(e)
  }
}

const view = useTemplateRef('view')
useKeptFocus(view, [on, () => mine.value.asking])
</script>

<template>
  <PaneLayout>
    <template #pane>
      <h1>{{ t('tabs.scan.title') }}</h1>
      <slot name="what" />
      <div v-if="onDataset" ref="dataset">
        <Field
          data-field="on-dataset"
          :label="t('workflows.dataset')"
          :hint="t('workflows.datasetHint')"
          :error="missing"
        >
          <TextField v-model="mine.dataset" />
        </Field>
      </div>
      <SchemaForm
        ref="form"
        v-model="mine.value"
        :field="offer.form"
        :label="offer.name"
        :refused="mine.refused"
      />
    </template>
    <div ref="view" class="offer" tabindex="-1" :data-offer="offer.key">
      <h2>{{ offer.name }}</h2>
      <p>{{ offer.summary }}</p>
      <p class="from">{{ t('workflows.from', { ...offer.extension }) }}</p>
      <div class="buttons">
        <Button
          v-for="press in offer.presses"
          :key="press.id"
          :kind="press === offer.presses[0] ? 'primary' : 'outlined'"
          :label="press.label ?? t('workflows.run')"
          :disabled="on || mine.asking"
          @click="start(press)"
        />
        <Button
          v-if="on"
          :label="t(mine.cancelling ? 'workflows.cancelling' : 'workflows.cancel')"
          @click="cancel"
        />
      </div>
      <WorkflowRun :job="mine.job" />
    </div>
  </PaneLayout>
</template>

<style scoped>
.offer {
  display: grid;
  justify-items: start;
  gap: var(--space-3);
}

h2 {
  font-size: var(--font-size-title);
}

p {
  margin: 0;
}

.from {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
}
</style>
