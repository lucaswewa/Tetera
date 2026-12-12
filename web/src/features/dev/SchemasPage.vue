<script setup lang="ts">
// The gallery's forms from schemas (P4.07c): one with every kind of field, and each schema of the
// repository's extensions as recorded, drawn as a form, with the value it makes beside it. What a
// server might refuse it with is typed, to see where it goes. *Check* is beside the form, not under
// it: there, it would move from under a press as what the last field lacked is said no more.
import { computed, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import { initial, read, type Schema, type Value } from '../../ui/schema/schema'
import SchemaForm from '../../ui/schema/SchemaForm.vue'
import Select from '../../ui/Select.vue'
import TextField from '../../ui/TextField.vue'
import schemas from './schemas.json'

const { t } = useI18n()
const all: Record<string, Schema> = schemas
const options = Object.keys(all).map((name) => ({ value: name, label: name }))
const name = ref(options[0]!.value)
const field = computed(() => read(all[name.value]!))
const value = shallowRef<Value>(initial(field.value))
const refusal = ref('')
const ready = ref(false)

watch(field, (now) => {
  value.value = initial(now)
  refusal.value = ''
})
watch(value, () => (ready.value = false))

const form = useTemplateRef('form')
</script>

<template>
  <main class="schemas">
    <h1>{{ t('schemasPage.title') }}</h1>
    <p>{{ t('schemasPage.intro') }}</p>
    <p>
      <a href="#/dev/gallery">{{ t('schemasPage.back') }}</a>
    </p>
    <div class="beside">
      <div class="form">
        <Field data-field="schema" :label="t('schemasPage.schema')">
          <Select v-model="name" :options="options" />
        </Field>
        <SchemaForm
          :key="name"
          ref="form"
          v-model="value"
          :field="field"
          :label="name"
          :refused="refusal || undefined"
        />
      </div>
      <section>
        <Button
          class="check"
          kind="primary"
          :label="t('schemasPage.check')"
          @click="ready = form?.check() ?? false"
        />
        <p role="status">{{ ready ? t('schemasPage.ready') : '' }}</p>
        <Field :label="t('schemasPage.refusal')" :hint="t('schemasPage.refusalHint')">
          <TextField v-model="refusal" />
        </Field>
        <h2>{{ t('schemasPage.value') }}</h2>
        <pre tabindex="0" :aria-label="t('schemasPage.value')">{{
          JSON.stringify(value, null, 2)
        }}</pre>
      </section>
    </div>
  </main>
</template>

<style scoped>
.schemas,
.form {
  display: grid;
  align-content: start;
  gap: var(--space-3);
}

.schemas {
  padding: var(--space-6);
}

.beside {
  display: grid;
  grid-template-columns: 22rem minmax(0, 1fr);
  gap: var(--space-6);
}

.check {
  justify-self: start;
}

pre {
  overflow: auto;
  max-block-size: 40rem;
}
</style>
