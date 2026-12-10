<script setup lang="ts">
// The gallery's page of what floats (ADR-0038): a dialog with a field in it, an alert dialog that
// deletes, and a button to raise a notice of each level, the last few seen in the page's corner.
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import AlertDialog from '../../ui/AlertDialog.vue'
import Button from '../../ui/Button.vue'
import Dialog from '../../ui/Dialog.vue'
import Field from '../../ui/Field.vue'
import TextField from '../../ui/TextField.vue'
import { LEVELS, useNotices } from '../../ui/notices'

const { t } = useI18n()
const notices = useNotices()

const name = ref('slide-4')
const draft = ref('')
const renaming = ref(false)
function startRenaming() {
  draft.value = name.value
  renaming.value = true
}
function rename() {
  name.value = draft.value
  renaming.value = false
}

const deleting = ref(false)
const deleted = ref(0)
</script>

<template>
  <main class="overlays">
    <h1>{{ t('overlaysPage.title') }}</h1>
    <p class="intro">{{ t('overlaysPage.intro') }}</p>
    <p>
      <a href="#/dev/gallery">{{ t('overlaysPage.back') }}</a>
    </p>

    <section>
      <h2>{{ t('overlaysPage.dialogs') }}</h2>
      <div class="row">
        <Button data-control="rename" :label="t('overlaysPage.rename')" @click="startRenaming" />
        <Button
          data-control="delete"
          kind="danger"
          :label="t('overlaysPage.remove')"
          @click="deleting = true"
        />
      </div>
      <output data-control="named" class="value">{{ t('overlaysPage.named', { name }) }}</output>
      <output data-control="deleted" class="value">
        {{ t('overlaysPage.removed', { count: deleted }) }}
      </output>
    </section>

    <section>
      <h2>{{ t('overlaysPage.notices') }}</h2>
      <div class="row">
        <Button
          v-for="level in LEVELS"
          :key="level"
          :data-control="`raise-${level}`"
          :label="t(`overlaysPage.raise.${level}`)"
          @click="notices.raise(level, t(`overlaysPage.said.${level}`))"
        />
      </div>
    </section>

    <Dialog
      v-model:open="renaming"
      :title="t('overlaysPage.renameTitle')"
      :description="t('overlaysPage.renameAbout')"
    >
      <Field :label="t('overlaysPage.name')" :hint="t('overlaysPage.nameHint')">
        <TextField v-model="draft" data-control="name" />
      </Field>
      <template #buttons>
        <Button :label="t('overlays.cancel')" @click="renaming = false" />
        <Button kind="primary" :label="t('overlaysPage.renameDo')" @click="rename" />
      </template>
    </Dialog>

    <AlertDialog
      v-model:open="deleting"
      :title="t('overlaysPage.removeTitle', { name })"
      :description="t('overlaysPage.removeAbout')"
      :confirm="t('overlaysPage.removeDo')"
      danger
      @confirm="deleted += 1"
    />
  </main>
</template>

<style scoped>
.overlays {
  display: grid;
  gap: var(--space-6);
  max-width: 72rem;
  margin: 0 auto;
  padding: var(--space-6);
}

section {
  display: grid;
  gap: var(--space-3);
  justify-items: start;
}

.intro,
.value {
  color: var(--text-muted);
}

.value {
  font-size: var(--font-size-small);
}

.row {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
}
</style>
