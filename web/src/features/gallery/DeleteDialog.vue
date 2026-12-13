<script setup lang="ts">
// The question before a deletion (P4.08a″, Q90): asked once it is known what goes, each named, a
// dataset with its results or a project with its datasets, and saying that it can't be undone. What
// the server refuses is a notice, in its words.
import { ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import AlertDialog from '../../ui/AlertDialog.vue'
import { useNotices } from '../../ui/notices'

type Kind = 'dataset' | 'project'
/** What a deletion is asked of: a dataset or a project, as the server lists either. */
interface Going {
  readonly id: string
  readonly name: string
}

const emit = defineEmits<{ deleted: [id: string] }>()
const { t } = useI18n()
const api = useApi()
const notices = useNotices()
const open = ref(false)
const going = shallowRef<Going & { kind: Kind; parts: readonly string[] }>()

/** What goes with it, by name. */
const partsOf = async (kind: Kind, { id, name }: Going) =>
  kind === 'dataset'
    ? (await act(api, '/pipeline/results', { dataset: id })).map(({ dataset }) => dataset.name)
    : (await act(api, '/datasets/list', { project: name })).map((one) => one.name)

async function ask(kind: Kind, what: Going): Promise<void> {
  try {
    const parts = await partsOf(kind, what)
    going.value = { kind, id: what.id, name: what.name, parts }
    open.value = true
  } catch (e) {
    notices.refused(e)
  }
}

async function go(): Promise<void> {
  const { kind, id } = going.value!
  try {
    await act(api, kind === 'dataset' ? '/datasets/delete' : '/datasets/delete_project', { id })
    emit('deleted', id)
  } catch (e) {
    notices.refused(e)
  }
}

defineExpose({ ask })
</script>

<template>
  <AlertDialog
    v-if="going"
    v-model:open="open"
    danger
    :title="t('dataset.delete.title', { name: going.name })"
    :description="t(`dataset.delete.${going.kind}`, going.parts.length)"
    :confirm="t('dataset.delete.do')"
    @confirm="go"
  >
    <ul v-if="going.parts.length > 0" class="ui-going">
      <li v-for="(name, i) in going.parts" :key="i">{{ name }}</li>
    </ul>
  </AlertDialog>
</template>
