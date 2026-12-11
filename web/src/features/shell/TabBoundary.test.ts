import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { defineComponent, h, nextTick, ref } from 'vue'
import { createI18n } from 'vue-i18n'
import TabBoundary from './TabBoundary.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        shell: {
          failed: {
            broke: '{tab} broke: {message}',
            unloaded: "{tab} didn't load: {message}",
            again: 'Again',
          },
        },
      },
    },
  })

/** A tab that counts its mountings, and throws as it is drawn, when told, or at a click. */
function brittle() {
  const told = { drawing: false }
  let mounted = 0
  const tab = defineComponent({
    setup() {
      mounted += 1
      const typed = ref('')
      const click = () => {
        throw new Error('broken by a click')
      }
      return () => {
        if (told.drawing) throw new Error('broken as drawn')
        return [
          h('input', {
            value: typed.value,
            onInput: (e: Event) => (typed.value = (e.target as HTMLInputElement).value),
          }),
          h('button', { class: 'break', onClick: click }, 'break'),
        ]
      }
    },
  })
  return { tab, told, mounts: () => mounted }
}

function bounded(
  tab: ReturnType<typeof brittle>['tab'],
  unloaded?: { tab: string; message: string },
) {
  return mount(TabBoundary, {
    props: { tab: 'Scan', unloaded },
    slots: { default: () => h(tab) },
    global: { plugins: [strings()] },
    attachTo: document.body,
  })
}

describe("a tab's boundary", () => {
  it('stops a tab that throws, says so, and mounts it anew to load it again', async () => {
    const { tab, told, mounts } = brittle()
    told.drawing = true
    const boundary = bounded(tab)
    await nextTick()
    expect(boundary.find('[role="alert"]').text()).toContain('Scan broke: broken as drawn')
    expect(boundary.find('input').exists()).toBe(false)
    told.drawing = false
    await boundary.get('button').trigger('click')
    expect(boundary.find('[role="alert"]').exists()).toBe(false)
    expect(boundary.find('input').exists()).toBe(true)
    expect(mounts()).toBe(2)
    expect(boundary.emitted('again')).toBeUndefined()
  })

  it("catches what the tab's handlers throw, too", async () => {
    const { tab } = brittle()
    const boundary = bounded(tab)
    await boundary.get('.break').trigger('click')
    expect(boundary.find('[role="alert"]').text()).toContain('Scan broke: broken by a click')
  })

  it("says that a tab's page didn't load, keeping the tab shown before, and asks for it again", async () => {
    const { tab, mounts } = brittle()
    const boundary = bounded(tab)
    await boundary.get('input').setValue('typed')
    await boundary.setProps({ unloaded: { tab: 'Gallery', message: 'Failed to fetch' } })
    expect(boundary.find('[role="alert"]').text()).toContain("Gallery didn't load: Failed to fetch")
    const kept = boundary.get('input')
    expect(kept.isVisible()).toBe(false)
    await boundary.get('[role="alert"] button').trigger('click')
    expect(boundary.emitted('again')).toHaveLength(1)
    await boundary.setProps({ unloaded: undefined })
    expect(boundary.find('[role="alert"]').exists()).toBe(false)
    expect(boundary.get('input').isVisible()).toBe(true)
    expect((boundary.get('input').element as HTMLInputElement).value).toBe('typed')
    expect(mounts()).toBe(1)
  })
})
