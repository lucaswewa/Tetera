<script setup lang="ts">
// An alert dialog (ADR-0038): a question to answer before going on, on reka-ui's, open as
// `v-model:open`, what it is about listed in its slot, if there is more to say. It opens on the
// answer that changes nothing, *Cancel*; Escape is *Cancel* too, and a press beside it does
// nothing. Its confirming button is last, primary or, for what deletes or shuts down, dangerous;
// it tells `confirm`, unless `disabled`, as for a question whose time is up. The focus goes back
// to what had it, as a dialog's does.
import {
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogOverlay,
  AlertDialogPortal,
  AlertDialogRoot,
  AlertDialogTitle,
} from 'reka-ui'
import { useI18n } from 'vue-i18n'
import Button from './Button.vue'
import { useOpener } from './opener'

withDefaults(
  defineProps<{
    title: string
    description: string
    confirm: string
    cancel?: string
    danger?: boolean
    disabled?: boolean
  }>(),
  { cancel: undefined, danger: false, disabled: false },
)
const emit = defineEmits<{ confirm: [] }>()
const open = defineModel<boolean>('open', { required: true })
const opener = useOpener(open)
const { t } = useI18n()
</script>

<template>
  <AlertDialogRoot v-model:open="open">
    <AlertDialogPortal>
      <AlertDialogOverlay class="ui-scrim" />
      <AlertDialogContent class="ui-dialog" @close-auto-focus="opener.giveBack">
        <AlertDialogTitle class="ui-dialog-title">{{ title }}</AlertDialogTitle>
        <AlertDialogDescription class="ui-dialog-about">{{ description }}</AlertDialogDescription>
        <slot />
        <div class="ui-dialog-buttons">
          <AlertDialogCancel as-child>
            <Button :label="cancel ?? t('overlays.cancel')" />
          </AlertDialogCancel>
          <AlertDialogAction as-child>
            <Button
              :label="confirm"
              :kind="danger ? 'danger' : 'primary'"
              :disabled="disabled"
              @click="emit('confirm')"
            />
          </AlertDialogAction>
        </div>
      </AlertDialogContent>
    </AlertDialogPortal>
  </AlertDialogRoot>
</template>
