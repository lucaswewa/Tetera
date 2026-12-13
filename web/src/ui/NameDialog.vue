<script setup lang="ts">
// A name asked for in a dialog (P4.08a′, from P4.07a″'s new project): typed, and given by its
// button or Enter, once, however often that is pressed. `give` does what the name is for, and the
// dialog closes as it is done; a name refused is refused at the field, in the words `give` throws,
// until another is typed. What is set on the dialog, as `data-field`, is on its field.
import { ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from './Button.vue'
import Dialog from './Dialog.vue'
import Field from './Field.vue'
import TextField from './TextField.vue'

defineOptions({ inheritAttrs: false })
const props = defineProps<{
  title: string
  description: string
  label: string
  /** What the button does. */
  action: string
  /** The name it has now, if it has one, to change. */
  from?: string | undefined
  give: (name: string) => Promise<void>
}>()
const open = defineModel<boolean>('open', { required: true })

const { t } = useI18n()
const name = ref('')
const giving = ref(false)
const refused = ref<string>()

watch(open, (now) => {
  if (!now) return
  name.value = props.from ?? ''
  refused.value = undefined
})

async function done(): Promise<void> {
  if (giving.value) return
  giving.value = true
  try {
    await props.give(name.value)
    open.value = false
  } catch (e) {
    refused.value = e instanceof Error ? e.message : String(e)
  } finally {
    giving.value = false
  }
}
</script>

<template>
  <Dialog v-model:open="open" :title :description>
    <Field v-bind="$attrs" :label :error="refused">
      <TextField v-model="name" @update:model-value="refused = undefined" @keydown.enter="done" />
    </Field>
    <template #buttons>
      <Button :label="t('overlays.cancel')" @click="open = false" />
      <Button kind="primary" :label="action" :disabled="giving" @click="done" />
    </template>
  </Dialog>
</template>
