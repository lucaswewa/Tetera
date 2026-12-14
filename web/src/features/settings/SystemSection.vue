<script setup lang="ts">
// The System section (P4.11a): where Tetera keeps its files, the data and the scratch folders,
// each taken at the next start; and the log filter, in force at once. Each field shows what is
// kept, empty for the configuration's, and says what is in force now. *Apply*, or Enter, keeps
// what is typed, empty for the configuration's; *Reset* goes back to the configuration's. A
// refusal shows at its field, in the server's words. What is typed follows what is kept as the
// settings change, here or elsewhere.
import { reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import TextField from '../../ui/TextField.vue'
import {
  given,
  keptRoot,
  rootWaits,
  runningRoot,
  said,
  type Root,
  type SettingsView,
} from './settings'

const props = defineProps<{ view: SettingsView }>()

/** A field of the section: a root, or the log filter. */
type Name = Root | 'filter'

const { t } = useI18n()
const api = useApi()

/** What the field holds now, by its name. */
const typed = reactive<Record<Name, string>>({ data: '', scratch: '', filter: '' })
/** Why the server refused the field's last change, if it did. */
const refused = reactive<Record<Name, string | undefined>>({
  data: undefined,
  scratch: undefined,
  filter: undefined,
})
/** The field whose change is on its way, if one is. */
const busy = ref<Name>()

/** What field `name`'s setting is kept as: `null` for the configuration's. */
const kept = (name: Name): string | null =>
  name === 'filter' ? (props.view.settings.log.filter ?? null) : keptRoot(props.view, name)

for (const name of ['data', 'scratch', 'filter'] as const) {
  watch(
    () => kept(name),
    (now) => {
      typed[name] = now ?? ''
    },
    { immediate: true },
  )
}

/** Keeps `value` as field `name`'s setting: `null` for the configuration's. */
async function change(name: Name, value: string | null): Promise<void> {
  busy.value = name
  refused[name] = undefined
  try {
    if (name === 'filter') await act(api, '/settings/set_log_filter', { filter: value })
    else
      await act(api, '/settings/set_roots', name === 'data' ? { data: value } : { scratch: value })
  } catch (error) {
    refused[name] = said(error)
  } finally {
    busy.value = undefined
  }
}

/** Whether field `name` holds something other than what is kept. */
const edited = (name: Name) => given(typed[name]) !== kept(name)

/** What root `root`'s field says: the folder in use now, and whether a change waits. */
function rootHint(root: Root): string {
  const now = t('settings.system.inUse', { path: runningRoot(props.view, root) })
  return rootWaits(props.view, root) ? `${now} ${t('settings.system.nextStart')}` : now
}
</script>

<template>
  <section class="system" aria-labelledby="settings-system" data-section="system">
    <h2 id="settings-system">{{ t('settings.section.system') }}</h2>
    <p class="about">{{ t('settings.system.about') }}</p>
    <form
      v-for="root in ['data', 'scratch'] as const"
      :key="root"
      class="setting"
      :data-field="root"
      @submit.prevent="change(root, given(typed[root]))"
    >
      <Field :label="t(`settings.system.${root}`)" :hint="rootHint(root)" :error="refused[root]">
        <TextField v-model="typed[root]" :placeholder="t('settings.system.configured')" />
      </Field>
      <div class="buttons">
        <Button
          :label="t('settings.apply')"
          type="submit"
          :disabled="busy !== undefined || !edited(root)"
        />
        <Button
          :label="t('settings.reset')"
          icon="reset"
          :disabled="busy !== undefined || kept(root) === null"
          @click="change(root, null)"
        />
      </div>
    </form>
    <form
      class="setting"
      data-field="filter"
      @submit.prevent="change('filter', given(typed.filter))"
    >
      <Field
        :label="t('settings.system.filter')"
        :hint="
          t('settings.system.filterHint', {
            now: view.log_filter,
            configured: view.log_filter_configured,
          })
        "
        :error="refused.filter"
      >
        <TextField v-model="typed.filter" :placeholder="view.log_filter_configured" />
      </Field>
      <div class="buttons">
        <Button
          :label="t('settings.apply')"
          type="submit"
          :disabled="busy !== undefined || !edited('filter')"
        />
        <Button
          :label="t('settings.reset')"
          icon="reset"
          :disabled="busy !== undefined || kept('filter') === null"
          @click="change('filter', null)"
        />
      </div>
    </form>
  </section>
</template>

<style scoped>
.system {
  display: grid;
  gap: var(--space-4);
  max-inline-size: 48rem;
}

h2 {
  font-size: var(--font-size-title);
}

.about {
  margin: 0;
  color: var(--text-muted);
}

.setting {
  display: grid;
  gap: var(--space-2);
}

.buttons {
  display: flex;
  gap: var(--space-2);
}
</style>
