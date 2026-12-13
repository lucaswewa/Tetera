<script setup lang="ts">
// A part's name in the editor (P4.09a′): an input's, a step's id or an output's. What is typed is
// given once it is done with, by Enter or by leaving the field, and only as a name the server
// takes: not empty, without a dot, and not another's. Until then the field says why; Escape puts
// the name back.
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import Field from '../../ui/Field.vue'
import TextField from '../../ui/TextField.vue'

const props = defineProps<{
  name: string
  label: string
  /** Whether another part has `name`. */
  taken: (name: string) => boolean
}>()
const emit = defineEmits<{ rename: [name: string] }>()
const { t } = useI18n()

// The field doesn't follow the name: a name given here is the field's already, and one given
// otherwise, by an undo, comes with a new key, and so a new field. Its own name given again is a
// rename to itself, which changes nothing.
const text = ref(props.name)
const wrong = ref<string>()

function done(): void {
  const now = text.value
  if (now === '' || now.includes('.')) {
    wrong.value = t('recipes.noName')
  } else if (props.taken(now)) {
    wrong.value = t('recipes.taken')
  } else {
    wrong.value = undefined
    emit('rename', now)
  }
}

function back(): void {
  text.value = props.name
  wrong.value = undefined
}
</script>

<template>
  <Field class="part-name" :label="label" :error="wrong">
    <TextField v-model="text" @change="done" @keydown.esc.stop="back" />
  </Field>
</template>
