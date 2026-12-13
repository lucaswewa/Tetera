// A dataset's shapes as the server keeps them (P4.10a″), over a `workspace` Thing by hand: read as
// the dataset opens, into each of its frames; saved as each change ends, a frame's as one, one save
// at a time; read again as the server tells of a change, or is back, but not over a change still
// to be saved, nor with an answer older than a save; and a refusal shown, then tried again.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { describe, expect, it } from 'vitest'
import { defineComponent, ref } from 'vue'
import { workspaceWorld } from '../../../test/workspace'
import { useDrawing, type Drawing, type Frame } from './drawing'
import { useKept } from './kept'
import type { Place, Shape } from './shapes'

const SAVE = '/workspace/save_annotations'
const READ = '/workspace/annotations'
const box: Place = { shape: 'box', x: 10, y: 20, width: 30, height: 40 }
const point: Place = { shape: 'point', x: 5, y: 6 }
const shape = (at: Place, label: string): Shape => ({ at, label })

/** A page that does `setup`, over `world`. */
const Page = defineComponent({
  props: { setup: { type: Function, required: true } },
  setup(props) {
    props.setup()
    return () => null
  },
})
const mounted = (world: ReturnType<typeof workspaceWorld>, setup: () => void) =>
  mount(Page, { props: { setup }, global: { plugins: [createPinia()], provide: world.provide } })

/** The page's drawing and its shapes kept, over `world`, the socket open, at frame 0 of liver. */
async function kept(world = workspaceWorld()) {
  const where = ref<Frame | undefined>({ dataset: 'liver', frame: 0 })
  const dataset = ref('liver')
  let made!: { drawing: Drawing } & ReturnType<typeof useKept>
  const page = mounted(world, () => {
    const drawing = useDrawing({ of: () => where.value, name: (kind, n) => `${kind} ${n}` })
    made = { drawing, ...useKept(world.api, drawing, () => dataset.value) }
  })
  await flushPromises()
  world.fake.last('workspace').open()
  await flushPromises()
  const settled = async (act: () => void) => {
    act()
    await flushPromises()
  }
  return { ...world, ...made, where, dataset, page, settled }
}

describe('the shapes as the server keeps them', () => {
  it('are read as the dataset opens, into each of its frames', async () => {
    const world = workspaceWorld()
    world.world.kept.liver = { 0: [shape(box, 'a nucleus')], 2: [shape(point, 'p')] }
    const k = await kept(world)
    expect(k.drawing.shapes.value).toEqual([shape(box, 'a nucleus')])
    k.where.value = { dataset: 'liver', frame: 2 }
    await flushPromises()
    expect(k.drawing.shapes.value).toEqual([shape(point, 'p')])
    expect(k.inputs(READ)).toEqual([{ dataset: 'liver' }])
    expect(k.standing.value).toBeUndefined()
    // A shape drawn after them is numbered after them.
    k.drawing.add(box)
    expect(k.drawing.shapes.value[1]!.label).toBe('box 2')
  })

  it('save a frame’s shapes as one as a shape is drawn, and say they are saved', async () => {
    const k = await kept()
    k.world.holding.add(SAVE)
    k.drawing.add(box)
    await flushPromises()
    expect(k.standing.value).toEqual({ state: 'saving' })
    expect(k.inputs(SAVE)).toEqual([{ dataset: 'liver', frame: 0, shapes: [shape(box, 'box 1')] }])
    k.release(SAVE)
    await flushPromises()
    expect(k.standing.value).toEqual({ state: 'saved' })
    expect(k.world.kept.liver![0]).toEqual([shape(box, 'box 1')])
  })

  it('save one at a time, then the shapes as the last change left them', async () => {
    const k = await kept()
    k.world.holding.add(SAVE)
    k.drawing.add(box)
    await flushPromises()
    k.drawing.add(point)
    k.drawing.remove(0)
    await flushPromises()
    expect(k.inputs(SAVE)).toHaveLength(1)
    k.release(SAVE)
    await flushPromises()
    expect(k.inputs(SAVE)).toHaveLength(2)
    expect(k.inputs(SAVE)[1]!.shapes).toEqual([shape(point, 'point 2')])
    k.release(SAVE)
    await flushPromises()
    expect(k.inputs(SAVE)).toHaveLength(2)
    expect(k.world.kept.liver![0]).toEqual([shape(point, 'point 2')])
  })

  it('save each frame changed, in turn', async () => {
    const k = await kept()
    k.world.holding.add(SAVE)
    k.drawing.add(box)
    await flushPromises()
    k.where.value = { dataset: 'liver', frame: 3 }
    await flushPromises()
    k.drawing.add(point)
    k.release(SAVE)
    await flushPromises()
    expect(k.inputs(SAVE).map(({ frame }) => frame)).toEqual([0, 3])
  })

  it('save a move or a label only once it ends, and nothing that didn’t change', async () => {
    const k = await kept()
    await k.settled(() => k.drawing.add(box))
    await k.settled(() => k.drawing.put(0, { ...box, x: 11 }))
    await k.settled(() => k.drawing.relabel(0, 'a nucleus'))
    expect(k.inputs(SAVE)).toHaveLength(1)
    await k.settled(() => k.drawing.settle())
    expect(k.inputs(SAVE)).toHaveLength(2)
    expect(k.inputs(SAVE)[1]!.shapes).toEqual([shape({ ...box, x: 11 }, 'a nucleus')])
    await k.settled(() => k.drawing.settle())
    await k.settled(() => k.drawing.choose(0))
    expect(k.inputs(SAVE)).toHaveLength(2)
  })

  it('save none when the last is removed, which deletes the frame’s', async () => {
    const world = workspaceWorld()
    world.world.kept.liver = { 0: [shape(box, 'a')] }
    const k = await kept(world)
    await k.settled(() => k.drawing.remove(0))
    expect(k.inputs(SAVE)).toEqual([{ dataset: 'liver', frame: 0, shapes: [] }])
    expect(k.world.kept.liver).toEqual({})
  })

  it('are read again as the server tells of one of the dataset’s frames, and not of another’s', async () => {
    const k = await kept()
    k.world.kept.liver = { 0: [shape(point, 'from elsewhere')] }
    k.tell('kidney', 0)
    await flushPromises()
    expect(k.inputs(READ)).toHaveLength(1)
    expect(k.drawing.shapes.value).toEqual([])
    k.tell('liver', 0)
    await flushPromises()
    expect(k.inputs(READ)).toHaveLength(2)
    expect(k.drawing.shapes.value).toEqual([shape(point, 'from elsewhere')])
  })

  it('keep the one chosen while there is a shape for it', async () => {
    const world = workspaceWorld()
    world.world.kept.liver = { 0: [shape(box, 'a'), shape(point, 'b')] }
    const k = await kept(world)
    k.drawing.choose(1)
    k.world.kept.liver = { 0: [shape(box, 'a'), shape({ ...point, x: 7 }, 'b')] }
    k.tell('liver', 0)
    await flushPromises()
    expect(k.drawing.chosen.value).toBe(1)
    k.world.kept.liver = { 0: [shape(box, 'a')] }
    k.tell('liver', 0)
    await flushPromises()
    expect(k.drawing.chosen.value).toBeUndefined()
  })

  it('give a frame the server no longer has none', async () => {
    const world = workspaceWorld()
    world.world.kept.liver = { 0: [shape(box, 'a')] }
    const k = await kept(world)
    k.world.kept.liver = {}
    k.tell('liver', 0)
    await flushPromises()
    expect(k.drawing.shapes.value).toEqual([])
    expect(k.inputs(SAVE)).toEqual([])
  })

  it('aren’t read over a change still to be saved, nor over a move going on', async () => {
    const k = await kept()
    k.world.holding.add(SAVE)
    k.drawing.add(box)
    await flushPromises()
    k.world.kept.liver = { 0: [shape(point, 'from elsewhere')] }
    k.tell('liver', 0)
    await flushPromises()
    expect(k.drawing.shapes.value).toEqual([shape(box, 'box 1')])
    k.release(SAVE)
    await flushPromises()
    // The save's own telling reads them back as saved.
    expect(k.inputs(READ)).toHaveLength(3)
    expect(k.drawing.shapes.value).toEqual([shape(box, 'box 1')])
  })

  it('aren’t read over a move that hasn’t ended', async () => {
    const world = workspaceWorld()
    world.world.kept.liver = { 0: [shape(box, 'a')] }
    const k = await kept(world)
    k.drawing.put(0, { ...box, x: 50 })
    k.world.kept.liver = { 0: [shape(point, 'from elsewhere')] }
    k.tell('liver', 0)
    await flushPromises()
    expect(k.drawing.shapes.value).toEqual([shape({ ...box, x: 50 }, 'a')])
    k.drawing.settle()
    await flushPromises()
    expect(k.inputs(SAVE)).toHaveLength(1)
  })

  it('aren’t loaded from an answer asked before a save of their frame ended', async () => {
    const world = workspaceWorld()
    world.world.kept.liver = { 0: [shape(point, 'old')] }
    const k = await kept(world)
    k.world.holding.add(READ)
    k.tell('liver', 0)
    await flushPromises()
    k.drawing.add(box)
    await flushPromises()
    expect(k.world.kept.liver![0]).toEqual([shape(point, 'old'), shape(box, 'box 2')])
    k.world.kept.liver = { 0: [shape(point, 'old')] }
    // The read asked before the save answers as the server was then.
    k.release(READ)
    await flushPromises()
    expect(k.drawing.shapes.value).toEqual([shape(point, 'old'), shape(box, 'box 2')])
    // The one asked again after the save's telling is loaded.
    k.release(READ)
    await flushPromises()
    expect(k.drawing.shapes.value).toEqual([shape(point, 'old')])
  })

  it('are read one at a time, and once more if told meanwhile', async () => {
    const k = await kept()
    k.world.holding.add(READ)
    k.tell('liver', 0)
    k.tell('liver', 1)
    k.tell('liver', 2)
    await flushPromises()
    expect(k.held.filter(({ path }) => path === READ)).toHaveLength(1)
    k.release(READ)
    await flushPromises()
    expect(k.held.filter(({ path }) => path === READ)).toHaveLength(1)
    k.release(READ)
    await flushPromises()
    expect(k.inputs(READ)).toHaveLength(3)
  })

  it('are read for the dataset opened, the last one’s read given up', async () => {
    const world = workspaceWorld()
    world.world.kept.kidney = { 0: [shape(point, 'k')] }
    const k = await kept(world)
    k.where.value = { dataset: 'liver', frame: 5 }
    await flushPromises()
    k.world.holding.add(READ)
    k.tell('liver', 5)
    await flushPromises()
    k.dataset.value = 'kidney'
    k.where.value = { dataset: 'kidney', frame: 0 }
    await flushPromises()
    expect(k.asked.at(-2)!.signal.aborted).toBe(true)
    k.world.holding.clear()
    k.release(READ)
    k.release(READ)
    await flushPromises()
    expect(k.inputs(READ)).toEqual([
      { dataset: 'liver' },
      { dataset: 'liver' },
      { dataset: 'kidney' },
    ])
    expect(k.drawing.shapes.value).toEqual([shape(point, 'k')])
    // Only its own frames, and the other's not made its.
    const frames = k.drawing.kept.value.map(({ where }) => `${where.dataset}/${where.frame}`)
    expect(frames).toEqual(['liver/0', 'liver/5', 'kidney/0'])
  })

  it('show a refused save, and try it again after the next change ends', async () => {
    const k = await kept()
    k.world.refuses[SAVE] = 'invalid_argument: shape 0: a label of more than 64 characters'
    await k.settled(() => k.drawing.add(box))
    expect(k.standing.value).toEqual({
      state: 'refused',
      why: 'invalid_argument: shape 0: a label of more than 64 characters',
    })
    await k.settled(() => k.drawing.settle())
    expect(k.inputs(SAVE)).toHaveLength(1)
    delete k.world.refuses[SAVE]
    await k.settled(() => k.drawing.relabel(0, 'short'))
    await k.settled(() => k.drawing.settle())
    expect(k.inputs(SAVE)).toHaveLength(2)
    expect(k.standing.value).toEqual({ state: 'saved' })
  })

  it('are read again, and a refused save tried again, as the server is back', async () => {
    const k = await kept()
    k.world.refuses[SAVE] = 'unavailable: the server went'
    await k.settled(() => k.drawing.add(box))
    k.state.value = 'lost'
    await flushPromises()
    delete k.world.refuses[SAVE]
    k.state.value = 'online'
    await flushPromises()
    expect(k.inputs(READ)).toHaveLength(3)
    expect(k.inputs(SAVE)).toHaveLength(2)
    expect(k.world.kept.liver![0]).toEqual([shape(box, 'box 1')])
    expect(k.standing.value).toEqual({ state: 'saved' })
  })

  it('say why they can’t be read, until they can', async () => {
    const world = workspaceWorld()
    world.world.refuses[READ] = 'internal: the store is gone'
    const k = await kept(world)
    expect(k.unread.value).toContain('the store is gone')
    delete k.world.refuses[READ]
    k.tell('liver', 0)
    await flushPromises()
    expect(k.unread.value).toBeUndefined()
  })

  it('stop reading as the page goes, an answer that comes late let go', async () => {
    const k = await kept()
    k.world.kept.liver = { 0: [shape(point, 'late')] }
    k.world.holding.add(READ)
    k.tell('liver', 0)
    await flushPromises()
    k.page.unmount()
    expect(k.asked.at(-1)!.signal.aborted).toBe(true)
    k.release(READ)
    await flushPromises()
    expect(k.drawing.shapes.value).toEqual([])
    expect(k.unread.value).toBeUndefined()
    // Nor told any more.
    k.tell('liver', 0)
    await flushPromises()
    expect(k.inputs(READ)).toHaveLength(2)
  })

  it('let go of a refusal that comes late', async () => {
    const k = await kept()
    k.world.refuses[READ] = 'internal: late'
    k.world.holding.add(READ)
    k.tell('liver', 0)
    await flushPromises()
    k.page.unmount()
    k.release(READ)
    await flushPromises()
    expect(k.unread.value).toBeUndefined()
  })

  it('follow nothing if the page goes before the Things are read', async () => {
    const world = workspaceWorld()
    const page = mounted(world, () => {
      const drawing = useDrawing({
        of: () => ({ dataset: 'liver', frame: 0 }),
        name: (kind, n) => `${kind} ${n}`,
      })
      useKept(world.api, drawing, () => 'liver')
    })
    page.unmount()
    await flushPromises()
    expect(world.fake.opened.filter(({ url }) => url.endsWith('/workspace/ws'))).toEqual([])
  })
})
