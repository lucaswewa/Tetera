// The recipe open in the editor (P4.09a′): read from the server in running order; one already open
// kept with its history; the last asked for wins; one that can't be read says why; one begun from
// nothing; and edits undone and redone.
import { flushPromises } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { describe, expect, it } from 'vitest'
import { createApp, defineComponent } from 'vue'
import { API } from '../../api/client'
import { pipelineWorld } from '../../../test/pipeline'
import { BLANK, useEditor } from './editor'
import { named, withoutStep } from './recipe'

function editor(world = pipelineWorld()) {
  const pinia = createPinia()
  createApp(defineComponent({ render: () => null }))
    .provide(API, world.api)
    .use(pinia)
  return { world, editor: useEditor(pinia) }
}

const ids = (one: ReturnType<typeof useEditor>) => one.recipe?.nodes.map(({ id }) => id)

describe('the recipe open in the editor', () => {
  it('is read from the server, its steps in running order, and kept with its history', async () => {
    const { world, editor: open } = editor()
    expect(open.recipe).toBeUndefined()
    await open.open('crop and measure')
    expect([open.name, ids(open)]).toEqual(['crop and measure', ['crop', 'measure']])
    expect([open.canUndo, open.canRedo]).toEqual([false, false])
    open.edit((r) => withoutStep(r, 'measure'))
    expect([ids(open), open.canUndo]).toEqual([['crop'], true])
    // Asked for again, as its address is come back to: kept, edits and all, and not read again.
    await open.open('crop and measure')
    expect(ids(open)).toEqual(['crop'])
    expect(world.opened()).toEqual(['crop and measure'])
    open.undo()
    expect([ids(open), open.canUndo, open.canRedo]).toEqual([['crop', 'measure'], false, true])
    open.redo()
    expect(ids(open)).toEqual(['crop'])
    // Another opened in its place, from its start.
    await open.open('denoise')
    expect([open.name, ids(open), open.canUndo]).toEqual(['denoise', ['smooth', 'show'], false])
  })

  it('is the one last asked for, however its answers come', async () => {
    const { world, editor: open } = editor()
    const held = (name: string) => {
      let go = () => {}
      world.world.slow[name] = new Promise<void>((resolve) => (go = resolve))
      return () => go()
    }
    let go = held('denoise')
    const first = open.open('denoise')
    expect(open.reading).toBe('denoise')
    await open.open('live chain')
    go()
    await first
    expect([open.name, open.reading]).toEqual(['live chain', undefined])
    // The first answered first, while the second is still read: the second still being read.
    const goFirst = held('denoise')
    const goSecond = held('raw-to-colour')
    const one = open.open('denoise')
    const two = open.open('raw-to-colour')
    goFirst()
    await one
    expect([open.name, open.reading]).toEqual(['live chain', 'raw-to-colour'])
    goSecond()
    await two
    expect([open.name, open.reading]).toEqual(['raw-to-colour', undefined])
    // One refused after another was asked for: its refusal not said.
    world.world.refuses.denoise = 'internal: the disk is gone'
    go = held('denoise')
    const refused = open.open('denoise')
    await open.open('live chain')
    go()
    await refused
    expect([open.name, open.unread]).toEqual(['live chain', undefined])
  })

  it('says why one couldn’t be read, keeping the one open', async () => {
    const { world, editor: open } = editor()
    await open.open('denoise')
    world.world.refuses['raw-to-colour'] = 'internal: the disk is gone'
    await open.open('raw-to-colour')
    expect(open.unread).toContain('the disk is gone')
    expect([open.name, open.reading]).toEqual(['denoise', undefined])
    await open.open('nothing')
    expect(open.unread).toContain('no recipe `nothing`')
    // The next opened, the refusal is gone.
    await open.open('live chain')
    expect([open.name, open.unread]).toEqual(['live chain', undefined])
  })

  it('begins one from nothing, which a late answer doesn’t replace', async () => {
    const { world, editor: open } = editor()
    let go = () => {}
    world.world.slow.denoise = new Promise<void>((resolve) => (go = resolve))
    const late = open.open('denoise')
    open.begin()
    go()
    await late
    await flushPromises()
    expect([open.name, open.recipe, open.reading]).toEqual([undefined, BLANK, undefined])
    open.edit((r) => named(r, 'mine'))
    expect([open.recipe?.name, open.canUndo]).toEqual(['mine', true])
    // Nothing done to nothing open.
    const none = editor().editor
    none.edit((r) => named(r, 'x'))
    none.undo()
    none.redo()
    expect(none.recipe).toBeUndefined()
  })
})
