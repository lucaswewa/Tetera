// The dialogs: what they say, where the focus goes, and how they close. A press beside one, and
// Tab kept inside, need a browser: the overlays' spec has them.
import { flushPromises, mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { defineComponent, h, nextTick, ref } from 'vue'
import { createI18n } from 'vue-i18n'
import AlertDialog from './AlertDialog.vue'
import Button from './Button.vue'
import Dialog from './Dialog.vue'

const keys = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: { en: {} },
    missingWarn: false,
    fallbackWarn: false,
  })

/** A page with a button that opens `dialog`, and what the dialog told. */
function page(dialog: (open: { value: boolean }, told: string[]) => ReturnType<typeof h>) {
  const open = ref(false)
  const told: string[] = []
  const host = mount(
    defineComponent({
      setup: () => () => [
        h('button', { id: 'opener', onClick: () => (open.value = true) }, 'Open'),
        dialog(open, told),
      ],
    }),
    { global: { plugins: [keys()] }, attachTo: document.body },
  )
  const opener = host.get('#opener').element as HTMLElement
  return {
    open,
    told,
    async press() {
      opener.focus()
      opener.click()
      await flushPromises()
    },
    opener,
    dialog: () => document.querySelector<HTMLElement>('[role="dialog"], [role="alertdialog"]'),
  }
}

const escape = (target: Element | null) =>
  target?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))

describe('a dialog', () => {
  const rename = () =>
    page((open) =>
      h(
        Dialog,
        {
          open: open.value,
          'onUpdate:open': (now: boolean) => (open.value = now),
          title: 'Rename',
          description: 'Its new name',
        },
        {
          default: () => h('input', { id: 'name' }),
          buttons: () => [
            h(Button, { label: 'Cancel' }),
            h(Button, { label: 'Rename', kind: 'primary' }),
          ],
        },
      ),
    )

  it('is named by its title and described, its buttons at its foot, the focus inside', async () => {
    const it = rename()
    expect(it.dialog()).toBeNull()
    await it.press()
    const dialog = it.dialog()
    const named = (attribute: string) =>
      document.getElementById(dialog?.getAttribute(attribute) ?? '')?.textContent
    expect(named('aria-labelledby')).toBe('Rename')
    expect(named('aria-describedby')).toBe('Its new name')
    expect(
      [...(dialog?.querySelectorAll('.ui-dialog-buttons button') ?? [])].map((b) =>
        b.textContent?.trim(),
      ),
    ).toEqual(['Cancel', 'Rename'])
    expect(document.activeElement?.id).toBe('name')
    expect(document.querySelector('.ui-scrim')).not.toBeNull()
  })

  it('closes on Escape, the focus given back to what opened it', async () => {
    const it = rename()
    await it.press()
    escape(document.activeElement)
    await flushPromises()
    await nextTick()
    expect(it.open.value).toBe(false)
    expect(it.dialog()).toBeNull()
    expect(document.activeElement).toBe(it.opener)
  })

  it('gives the focus back when the page closes it too', async () => {
    const it = rename()
    await it.press()
    it.open.value = false
    await flushPromises()
    expect(document.activeElement).toBe(it.opener)
  })
})

describe('an alert dialog', () => {
  const remove = (danger: boolean, disabled?: boolean) =>
    page((open, told) =>
      h(AlertDialog, {
        open: open.value,
        'onUpdate:open': (now: boolean) => (open.value = now),
        title: 'Delete it?',
        description: 'It cannot be undone.',
        confirm: 'Delete',
        danger,
        disabled,
        onConfirm: () => told.push('confirm'),
      }),
    )
  const buttons = (it: ReturnType<typeof remove>) => [
    ...(it.dialog()?.querySelectorAll<HTMLButtonElement>('.ui-dialog-buttons button') ?? []),
  ]

  it('opens on the answer that changes nothing, the confirming button last', async () => {
    const it = remove(true)
    await it.press()
    expect(it.dialog()?.getAttribute('role')).toBe('alertdialog')
    expect(buttons(it).map((b) => b.textContent?.trim())).toEqual(['overlays.cancel', 'Delete'])
    expect(buttons(it).map((b) => b.className)).toEqual(['button outlined', 'button danger'])
    expect(document.activeElement).toBe(buttons(it)[0])
  })

  it('is confirmed by its last button, and closes, the focus back', async () => {
    const it = remove(false)
    await it.press()
    expect(buttons(it)[1]?.className).toBe('button primary')
    buttons(it)[1]?.click()
    await flushPromises()
    expect(it.told).toEqual(['confirm'])
    expect(it.open.value).toBe(false)
    expect(document.activeElement).toBe(it.opener)
  })

  it('takes Escape, and Cancel, as no', async () => {
    const it = remove(true)
    await it.press()
    escape(document.activeElement)
    await flushPromises()
    expect(it.open.value).toBe(false)
    await it.press()
    buttons(it)[0]?.click()
    await flushPromises()
    expect(it.open.value).toBe(false)
    expect(it.told).toEqual([])
    expect(document.activeElement).toBe(it.opener)
  })

  it("can't be confirmed while disabled, and stays open", async () => {
    const it = remove(true, true)
    await it.press()
    expect(buttons(it)[1]?.disabled).toBe(true)
    buttons(it)[1]?.click()
    await flushPromises()
    expect(it.told).toEqual([])
    expect(it.open.value).toBe(true)
    expect(buttons(it)[0]?.disabled).toBe(false)
  })
})
