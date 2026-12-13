// Where a scan goes (P4.07a″): a project chosen among the server's, or made in the dialog, which
// is then chosen; a name refused in the server's words, at its field, until another is typed; and
// the dataset's name, kept with the form.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { h } from 'vue'
import { createI18n } from 'vue-i18n'
import { scanWorld } from '../../../test/scan'
import Button from '../../ui/Button.vue'
import Dialog from '../../ui/Dialog.vue'
import Select from '../../ui/Select.vue'
import TextField from '../../ui/TextField.vue'
import ScanProject from './ScanProject.vue'
import { useScan } from './store'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        scan: { noProjects: 'none', chooseProject: 'choose' },
        newProject: { open: 'New', make: 'Make' },
        overlays: { cancel: 'Cancel' },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

const created = '2026-12-12T18:00:00Z'
const project = (name: string) => ({ id: name, name, created, datasets: 0 })

async function fields(...names: string[]) {
  const world = scanWorld()
  world.world.projects = names.map(project)
  let scan!: ReturnType<typeof useScan>
  const shown = mount(
    {
      setup() {
        scan = useScan()
        return () => h(ScanProject)
      },
    },
    {
      global: { plugins: [strings(), createPinia()], provide: world.provide },
      attachTo: document.body,
    },
  )
  await flushPromises()
  const select = () => shown.getComponent(Select)
  const dialog = () => shown.getComponent(Dialog)
  const press = async (label: string) => {
    await shown
      .findAllComponents(Button)
      .find((b) => b.props('label') === label)!
      .trigger('click')
    await flushPromises()
  }
  /** The name typed in the dialog, which is drawn outside the fields. */
  const typed = () => dialog().getComponent(TextField)
  /** Why the name is refused, as the field says it. */
  const error = () => document.querySelector('[data-field="newProject"] .error')?.textContent
  /** Lets an action's answer be looked for. */
  const answered = () => vi.advanceTimersByTimeAsync(1_000)
  const posts = () => world.asked.filter((a) => a === 'POST /datasets/create_project').length
  return { ...world, scan, shown, select, dialog, press, typed, error, answered, posts }
}

describe('where a scan goes', () => {
  it("is one of the server's projects, none until one is chosen", async () => {
    const { select, scan } = await fields('liver', 'skin')
    expect(select().props()).toMatchObject({
      modelValue: '',
      disabled: false,
      placeholder: 'choose',
      options: [
        { value: 'liver', label: 'liver' },
        { value: 'skin', label: 'skin' },
      ],
    })
    select().vm.$emit('update:modelValue', 'skin')
    await flushPromises()
    expect(scan.form.project).toBe('skin')
    expect(select().props('modelValue')).toBe('skin')
  })

  it('has nothing to choose before the first, and takes up one made elsewhere', async () => {
    const { select, world } = await fields()
    expect(select().props()).toMatchObject({ disabled: true, placeholder: 'none' })
    world.projects = [project('brain')]
    await vi.advanceTimersByTimeAsync(10_000)
    expect(select().props()).toMatchObject({ disabled: false, placeholder: 'choose' })
  })

  it('is chosen no more once it is renamed or deleted elsewhere', async () => {
    const { scan, select, world } = await fields('liver', 'skin')
    scan.form.project = 'liver'
    await vi.advanceTimersByTimeAsync(10_000)
    expect(scan.form.project).toBe('liver')
    world.projects = [project('kidney'), project('skin')]
    await vi.advanceTimersByTimeAsync(10_000)
    expect(scan.form.project).toBe('')
    expect(select().props('modelValue')).toBe('')
  })

  it('is one made in the dialog, by its button or Enter, and then chosen', async () => {
    const { press, dialog, typed, answered, scan, select } = await fields('liver')
    await press('New')
    expect(dialog().props('open')).toBe(true)
    await typed().setValue('skin')
    await press('Make')
    await answered()
    expect(dialog().props('open')).toBe(false)
    expect(scan.form.project).toBe('skin')
    expect(select().props('options')).toHaveLength(2)
    await press('New')
    expect(typed().props('modelValue')).toBe('')
    await typed().setValue('brain')
    await typed().trigger('keydown', { key: 'Enter' })
    await answered()
    expect(scan.form.project).toBe('brain')
  })

  it('refuses a name in the server’s words, the dialog open, until another is typed', async () => {
    const { press, dialog, typed, error, answered, scan, world } = await fields('liver')
    scan.form.project = 'liver'
    world.unmade = 'a project named "liver" exists'
    await press('New')
    await typed().setValue('liver')
    await press('Make')
    await answered()
    expect(dialog().props('open')).toBe(true)
    expect(error()).toContain('a project named "liver" exists')
    expect(scan.form.project).toBe('liver')
    await typed().setValue('liver 2')
    expect(error()).toBeUndefined()
    // Refused again, left, and opened anew: without what was refused.
    await press('Make')
    await answered()
    expect(error()).toBeDefined()
    await press('Cancel')
    expect(dialog().props('open')).toBe(false)
    await press('New')
    expect(error()).toBeUndefined()
  })

  it('is made once, though Enter is pressed twice', async () => {
    const { press, typed, answered, posts } = await fields()
    await press('New')
    await typed().setValue('skin')
    void typed().trigger('keydown', { key: 'Enter' })
    void typed().trigger('keydown', { key: 'Enter' })
    await answered()
    expect(posts()).toBe(1)
  })

  it('keeps the dataset’s name with the form', async () => {
    const { shown, scan } = await fields()
    await shown.get('[data-field="name"]').getComponent(TextField).setValue('Slide 4')
    expect(scan.form.name).toBe('Slide 4')
  })
})
