// The template open in the page (P4.10d‴): read from the server and kept with its history; the last
// asked for wins; one that can't be read says why; one begun from nothing; saved, saved as another,
// refused and deleted; changes to lose known, and the browser asked before they are.
import { flushPromises } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { createApp, defineComponent } from 'vue'
import { API } from '../../api/client'
import { reportsWorld } from '../../../test/reports'
import { useTemplateEditor } from './editor'
import { BLANK, named, titled, withBlock, withoutBlock } from './template'

const made: ReturnType<typeof useTemplateEditor>[] = []
afterEach(() => made.splice(0).forEach((one) => one.$dispose()))

function editor(world = reportsWorld()) {
  const pinia = createPinia()
  createApp(defineComponent({ render: () => null }))
    .provide(API, world.api)
    .use(pinia)
  const one = useTemplateEditor(pinia)
  made.push(one)
  return { world, editor: one }
}

const DATASET = "A dataset's summary"
const RECOGNITION = "Recognition's summary"
const kinds = (one: ReturnType<typeof useTemplateEditor>) =>
  one.template?.blocks.map(({ kind }) => kind)

describe('the template open in the page', () => {
  it('is read from the server, and kept with its history', async () => {
    const { world, editor: open } = editor()
    expect(open.template).toBeUndefined()
    await open.open(DATASET)
    expect([open.name, kinds(open)]).toEqual([DATASET, ['text', 'frame', 'measurements']])
    expect([open.canUndo, open.canRedo, open.unsaved]).toEqual([false, false, false])
    open.edit((one) => withoutBlock(one, 2))
    expect([kinds(open), open.canUndo, open.unsaved]).toEqual([['text', 'frame'], true, true])
    // Asked for again, as its address is come back to: kept, edits and all, and not read again.
    await open.open(DATASET)
    expect(kinds(open)).toEqual(['text', 'frame'])
    expect(world.opened()).toEqual([DATASET])
    open.undo()
    expect([kinds(open), open.canUndo, open.canRedo]).toEqual([
      ['text', 'frame', 'measurements'],
      false,
      true,
    ])
    expect(open.unsaved).toBe(false)
    open.redo()
    expect(kinds(open)).toEqual(['text', 'frame'])
    // Another opened in its place, from its start.
    await open.open(RECOGNITION)
    expect([open.name, open.template?.blocks.length, open.canUndo]).toEqual([RECOGNITION, 5, false])
  })

  it('is the one last asked for, however its answers come', async () => {
    const { world, editor: open } = editor()
    let go = () => {}
    world.world.slow[DATASET] = new Promise<void>((resolve) => (go = resolve))
    const first = open.open(DATASET)
    expect(open.reading).toBe(DATASET)
    await open.open(RECOGNITION)
    go()
    await first
    expect([open.name, open.reading]).toEqual([RECOGNITION, undefined])
    // One refused after another was asked for: its refusal not said.
    world.world.refuses.Gone = 'internal: the disk is gone'
    world.world.slow.Gone = new Promise<void>((resolve) => (go = resolve))
    const refused = open.open('Gone')
    await open.open(DATASET)
    go()
    await refused
    expect([open.name, open.unread]).toEqual([DATASET, undefined])
  })

  it('says why one couldn’t be read, keeping the one open', async () => {
    const { editor: open } = editor()
    await open.open(DATASET)
    await open.open('Nothing')
    expect(open.unread).toContain('no template named "Nothing"')
    expect([open.name, open.reading]).toEqual([DATASET, undefined])
    await open.open(RECOGNITION)
    expect([open.name, open.unread]).toEqual([RECOGNITION, undefined])
  })

  it('begins one from nothing, which a late answer doesn’t replace', async () => {
    const { world, editor: open } = editor()
    let go = () => {}
    world.world.slow[DATASET] = new Promise<void>((resolve) => (go = resolve))
    const late = open.open(DATASET)
    open.begin()
    go()
    await late
    await flushPromises()
    expect([open.name, open.template, open.reading, open.unsaved]).toEqual([
      undefined,
      BLANK,
      undefined,
      false,
    ])
    open.edit((one) => named(one, 'Mine'))
    expect([open.template?.name, open.canUndo, open.unsaved]).toEqual(['Mine', true, true])
    // Nothing done to nothing open.
    const none = editor().editor
    none.edit((one) => named(one, 'x'))
    none.undo()
    none.redo()
    await none.save()
    await none.remove()
    expect([none.template, none.unsaved]).toEqual([undefined, false])
  })

  it('is saved, saved as another, refused, and deleted', async () => {
    const { world, editor: open } = editor()
    await open.open(RECOGNITION)
    open.edit((one) => titled(one, 'Found in {name}'))
    // One of Tetera's own: refused, in the server's words, and the changes kept.
    await expect(open.save()).rejects.toThrow("is Tetera's own")
    expect([open.saving, open.unsaved, open.name]).toEqual([false, true, RECOGNITION])
    // As another: saved, the name an edit to undo, and the open one now that.
    await open.save('Mine')
    expect([open.name, open.template?.name, open.unsaved]).toEqual(['Mine', 'Mine', false])
    expect(open.moved).toEqual({ from: RECOGNITION })
    expect(world.saved().map(({ name, title }) => [name, title])).toEqual([
      [RECOGNITION, 'Found in {name}'],
      ['Mine', 'Found in {name}'],
    ])
    expect(world.world.templates.at(-1)!.listed).toMatchObject({ name: 'Mine', stock: false })
    // Changed, and saved under its name, which isn't a move.
    open.moved = undefined
    open.edit((one) => withBlock(one, 'heading'))
    let go = () => {}
    world.world.saveAfter = new Promise<void>((resolve) => (go = resolve))
    const saving = open.save()
    expect(open.saving).toBe(true)
    // One save at a time: a second while the first is sent sends nothing.
    await open.save()
    go()
    await saving
    expect([open.saving, open.unsaved, open.moved, world.saved().length]).toEqual([
      false,
      false,
      undefined,
      3,
    ])
    expect(world.world.templates.at(-1)!.template.blocks.at(-1)).toEqual({
      kind: 'heading',
      text: '',
      level: 2,
    })
    // Deleted: refused, then gone, and closed.
    world.world.refusesSaving = 'internal: the disk is gone'
    await expect(open.remove()).rejects.toThrow('the disk is gone')
    expect([open.name, open.saving]).toEqual(['Mine', false])
    world.world.refusesSaving = undefined
    await open.remove()
    expect([open.name, open.template, open.unsaved]).toEqual([undefined, undefined, false])
    expect(world.world.templates.map(({ listed }) => listed.name)).toEqual([DATASET, RECOGNITION])
  })

  it('closes one deleted while another is read, whose late answer opens nothing', async () => {
    const { world, editor: open } = editor()
    await open.open(RECOGNITION)
    await open.save('Mine')
    let go = () => {}
    world.world.slow[DATASET] = new Promise<void>((resolve) => (go = resolve))
    const late = open.open(DATASET)
    await open.remove()
    go()
    await late
    await flushPromises()
    expect([open.name, open.template, open.reading]).toEqual([undefined, undefined, undefined])
    expect(world.world.templates.map(({ listed }) => listed.name)).toEqual([DATASET, RECOGNITION])
  })

  it('asks the browser before a reload loses its changes', async () => {
    const { editor: open } = editor()
    const unload = () => {
      const event = new Event('beforeunload', { cancelable: true })
      window.dispatchEvent(event)
      return event.defaultPrevented
    }
    await open.open(DATASET)
    expect(unload()).toBe(false)
    open.edit((one) => titled(one, 'Changed'))
    expect(unload()).toBe(true)
    open.undo()
    expect(unload()).toBe(false)
    // Gone with its page: it asks no more.
    open.edit((one) => titled(one, 'Changed'))
    open.$dispose()
    expect(unload()).toBe(false)
  })
})
