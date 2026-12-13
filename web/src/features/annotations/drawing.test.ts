// A frame's shapes as they are drawn (P4.10a′): each tool's presses and releases, a polygon closed
// by its first point or ended, and points that make no shape; each shape made labelled and chosen;
// one chosen, moved, relabelled and removed; the shape being drawn as it would be at the cursor;
// and each frame's shapes kept apart while the page is open.
import { describe, expect, it } from 'vitest'
import { effectScope, nextTick, ref } from 'vue'
import { useDrawing, type Frame } from './drawing'
import type { Place } from './shapes'

/** A drawing of the frame `of` names, its scope stopped at the test's end. */
function drawing(of = ref<Frame | undefined>({ dataset: 'liver', frame: 0 })) {
  const scope = effectScope()
  const made = scope.run(() =>
    useDrawing({ of: () => of.value, name: (kind, n) => `${kind} ${n}` }),
  )!
  return { ...made, of, stop: () => scope.stop() }
}

const NEAR = 2

describe('drawing', () => {
  it('makes a point of a press, labelled and chosen', () => {
    const d = drawing()
    d.use('point')
    d.press([3, 4], NEAR)
    expect(d.shapes.value).toEqual([{ at: { shape: 'point', x: 3, y: 4 }, label: 'point 1' }])
    expect(d.chosen.value).toBe(0)
    expect(d.draft.value).toEqual([])
  })

  it('makes a line or a box of a drag', () => {
    const d = drawing()
    d.use('box')
    d.press([10, 20], NEAR)
    expect(d.draft.value).toEqual([[10, 20]])
    d.release([40, 60], NEAR)
    expect(d.shapes.value[0]!.at).toEqual({ shape: 'box', x: 10, y: 20, width: 30, height: 40 })
    d.use('line')
    d.press([0, 0], NEAR)
    d.release([5, 0], NEAR)
    expect(d.shapes.value[1]).toEqual({
      at: {
        shape: 'line',
        points: [
          [0, 0],
          [5, 0],
        ],
      },
      label: 'line 2',
    })
    expect(d.chosen.value).toBe(1)
  })

  it('takes a release no farther than near as a press, and waits for the next', () => {
    const d = drawing()
    d.use('line')
    d.press([0, 0], NEAR)
    d.release([NEAR, 0], NEAR)
    expect(d.draft.value).toEqual([[0, 0]])
    d.press([9, 9], NEAR)
    expect(d.shapes.value.map(({ at }) => at)).toEqual([
      {
        shape: 'line',
        points: [
          [0, 0],
          [9, 9],
        ],
      },
    ])
    // Its release adds nothing more.
    d.release([20, 20], NEAR)
    expect(d.shapes.value).toHaveLength(1)
    expect(d.draft.value).toEqual([])
  })

  it('makes no line of a press on the point it began at', () => {
    const d = drawing()
    d.use('line')
    d.press([0, 0], 0)
    d.press([0, 0], 0)
    expect(d.draft.value).toEqual([[0, 0]])
    expect(d.shapes.value).toEqual([])
  })

  it('lets go of points that make no box', () => {
    const d = drawing()
    d.use('box')
    d.press([0, 0], NEAR)
    d.press([0, 30], NEAR)
    expect(d.shapes.value).toEqual([])
    expect(d.draft.value).toEqual([])
  })

  it('closes a polygon by a press on its first point', () => {
    const d = drawing()
    d.use('polygon')
    for (const point of [
      [0, 0],
      [10, 0],
      [0, 10],
    ] as const)
      d.press(point, NEAR)
    expect(d.draft.value).toHaveLength(3)
    d.press([1, 1], NEAR)
    expect(d.shapes.value[0]!.at).toEqual({
      shape: 'polygon',
      points: [
        [0, 0],
        [10, 0],
        [0, 10],
      ],
    })
    expect(d.draft.value).toEqual([])
  })

  it('closes a polygon by a press just near enough to its first', () => {
    const d = drawing()
    d.use('polygon')
    for (const point of [
      [0, 0],
      [10, 0],
      [0, 10],
      [NEAR, 0],
    ] as const)
      d.press(point, NEAR)
    expect(d.shapes.value).toHaveLength(1)
  })

  it('keeps a polygon’s first point through a drag', () => {
    const d = drawing()
    d.use('polygon')
    d.press([0, 0], NEAR)
    d.release([50, 50], NEAR)
    expect(d.draft.value).toEqual([[0, 0]])
  })

  it('adds a point near the first while a polygon has fewer than three', () => {
    const d = drawing()
    d.use('polygon')
    d.press([0, 0], NEAR)
    d.press([10, 0], NEAR)
    d.press([1, 1], NEAR)
    expect(d.draft.value).toEqual([
      [0, 0],
      [10, 0],
      [1, 1],
    ])
  })

  it('adds nothing for a press on the last point, as a double click’s second', () => {
    const d = drawing()
    d.use('polygon')
    d.press([0, 0], NEAR)
    d.press([10, 0], NEAR)
    d.press([11, 1], NEAR)
    expect(d.draft.value).toHaveLength(2)
  })

  it('ends a polygon when it makes one, and keeps its points when it doesn’t', () => {
    const d = drawing()
    d.use('polygon')
    d.press([0, 0], NEAR)
    d.press([10, 0], NEAR)
    d.close()
    expect(d.draft.value).toHaveLength(2)
    expect(d.shapes.value).toEqual([])
    d.press([0, 10], NEAR)
    d.close()
    expect(d.shapes.value[0]!.label).toBe('polygon 1')
    expect(d.draft.value).toEqual([])
  })

  it('closes only a polygon', () => {
    const d = drawing()
    d.use('line')
    d.press([0, 0], NEAR)
    d.close()
    expect(d.draft.value).toEqual([[0, 0]])
  })

  it('lets go of the shape begun when asked, or when the tool changes', () => {
    const d = drawing()
    d.use('polygon')
    d.press([0, 0], NEAR)
    d.abandon()
    expect(d.draft.value).toEqual([])
    d.press([0, 0], NEAR)
    d.use('box')
    return nextTick().then(() => expect(d.draft.value).toEqual([]))
  })

  it('draws nothing while choosing', () => {
    const d = drawing()
    d.press([0, 0], NEAR)
    d.release([9, 9], NEAR)
    expect(d.draft.value).toEqual([])
    expect(d.shapes.value).toEqual([])
  })

  it('shows the shape being drawn as it would be with a point at the cursor', () => {
    const d = drawing()
    d.use('box')
    d.aim([5, 5])
    expect(d.preview.value).toBeUndefined()
    d.press([0, 0], NEAR)
    expect(d.preview.value).toEqual({ shape: 'box', x: 0, y: 0, width: 5, height: 5 })
    d.aim(undefined)
    expect(d.preview.value).toBeUndefined()
    d.aim([0, 9])
    expect(d.preview.value).toBeUndefined()
  })

  it('has nothing to show of a point before its press', () => {
    const d = drawing()
    d.use('point')
    d.aim([5, 5])
    expect(d.preview.value).toBeUndefined()
  })

  it('numbers each frame’s shapes from one more than those drawn on it', () => {
    const d = drawing()
    d.use('point')
    d.press([1, 1], NEAR)
    d.press([2, 2], NEAR)
    d.remove(0)
    d.press([3, 3], NEAR)
    expect(d.shapes.value.map(({ label }) => label)).toEqual(['point 2', 'point 3'])
  })
})

describe('the shapes', () => {
  const box: Place = { shape: 'box', x: 1, y: 2, width: 3, height: 4 }

  it('are chosen by number, or none', () => {
    const d = drawing()
    d.add(box)
    d.add(box)
    d.choose(0)
    expect(d.chosen.value).toBe(0)
    d.choose(2)
    expect(d.chosen.value).toBeUndefined()
    d.choose(-1)
    expect(d.chosen.value).toBeUndefined()
    d.choose(1)
    d.choose(undefined)
    expect(d.chosen.value).toBeUndefined()
  })

  it('are moved, relabelled and removed', () => {
    const d = drawing()
    d.add(box)
    d.add(box)
    d.put(1, { ...box, x: 9 })
    d.relabel(0, 'a nucleus')
    expect(d.shapes.value).toEqual([
      { at: box, label: 'a nucleus' },
      { at: { ...box, x: 9 }, label: 'box 2' },
    ])
    d.remove(0)
    expect(d.shapes.value).toEqual([{ at: { ...box, x: 9 }, label: 'box 2' }])
    expect(d.chosen.value).toBeUndefined()
  })

  it('leave alone a number that isn’t one of them', () => {
    const d = drawing()
    d.add(box)
    d.put(3, { ...box, x: 9 })
    d.relabel(3, 'x')
    d.remove(3)
    d.remove(-1)
    expect(d.shapes.value).toEqual([{ at: box, label: 'box 1' }])
    expect(d.chosen.value).toBe(0)
  })

  it('are each frame’s, kept while the page is open', async () => {
    const d = drawing()
    d.add(box)
    d.of.value = { dataset: 'kidney', frame: 0 }
    await nextTick()
    expect(d.shapes.value).toEqual([])
    d.of.value = { dataset: 'liver', frame: 0 }
    await nextTick()
    expect(d.shapes.value).toEqual([{ at: box, label: 'box 1' }])
    d.of.value = { dataset: 'liver', frame: 1 }
    await nextTick()
    expect(d.shapes.value).toEqual([])
    expect(d.chosen.value).toBeUndefined()
    d.add({ ...box, x: 5 })
    d.of.value = { dataset: 'liver', frame: 0 }
    await nextTick()
    expect(d.shapes.value).toEqual([{ at: box, label: 'box 1' }])
    expect(d.chosen.value).toBeUndefined()
  })

  it('are none, and none are added, where no frame is shown', async () => {
    const d = drawing(ref(undefined))
    d.add(box)
    d.use('point')
    d.press([1, 1], NEAR)
    expect(d.shapes.value).toEqual([])
    expect(d.chosen.value).toBeUndefined()
    d.relabel(0, 'x')
    d.put(0, box)
    d.remove(0)
    expect(d.shapes.value).toEqual([])
  })

  it('keep a frame’s shapes, copied, as each change ends, with its count of changes', () => {
    const d = drawing()
    const where = { dataset: 'liver', frame: 0 }
    expect(d.shown.value).toEqual({
      where,
      kept: { shapes: [], edits: 0, copy: expect.any(Number) },
    })
    d.add(box)
    const first = d.shown.value!.kept
    expect(first).toMatchObject({ shapes: [{ at: box, label: 'box 1' }], edits: 1 })
    d.put(0, { ...box, x: 1 })
    d.relabel(0, 'a nucleus')
    expect(d.editsOf(where)).toBe(3)
    // A change still going on isn't kept, and what was kept isn't changed by it.
    expect(d.shown.value!.kept).toBe(first)
    expect(first.shapes).toEqual([{ at: box, label: 'box 1' }])
    d.settle()
    const second = d.shown.value!.kept
    expect(second).toMatchObject({
      shapes: [{ at: { ...box, x: 1 }, label: 'a nucleus' }],
      edits: 3,
    })
    expect(second.copy).toBeGreaterThan(first.copy)
    d.settle()
    expect(d.shown.value!.kept).toBe(second)
    d.remove(0)
    expect(d.shown.value!.kept).toMatchObject({ shapes: [], edits: 4 })
    expect(d.kept.value).toEqual([{ where, kept: d.shown.value!.kept }])
  })

  it('count no change to a shape that isn’t there', () => {
    const d = drawing()
    d.put(0, box)
    d.relabel(0, 'x')
    d.remove(0)
    expect(d.editsOf({ dataset: 'liver', frame: 0 })).toBe(0)
    expect(d.editsOf({ dataset: 'liver', frame: 9 })).toBe(0)
  })

  it('load the server’s shapes as kept, not as a change, numbering after them', () => {
    const d = drawing()
    const where = { dataset: 'liver', frame: 0 }
    const served = [
      { at: box, label: 'a' },
      { at: { ...box, x: 2 }, label: 'b' },
    ]
    d.choose(undefined)
    d.load(where, served)
    expect(d.shapes.value).toEqual(served)
    expect(d.shown.value!.kept).toMatchObject({ shapes: served, edits: 0 })
    expect(d.editsOf(where)).toBe(0)
    // Copied: a change to the page's doesn't reach what was given.
    d.put(0, { ...box, x: 9 })
    expect(served[0]!.at).toBe(box)
    d.add(box)
    expect(d.shapes.value[2]!.label).toBe('box 3')
    d.choose(2)
    d.load(where, served)
    expect(d.chosen.value).toBeUndefined()
    // Numbered after the most drawn, more than were loaded.
    d.add(box)
    expect(d.shapes.value[2]!.label).toBe('box 4')
    d.load(where, served)
    // Kept as loaded: an end with no change since keeps no other copy.
    const loaded = d.shown.value!.kept
    d.settle()
    expect(d.shown.value!.kept).toBe(loaded)
    d.choose(1)
    d.load(where, served)
    expect(d.chosen.value).toBe(1)
  })

  it('load another frame’s shapes without showing them', () => {
    const d = drawing()
    d.add(box)
    d.load({ dataset: 'liver', frame: 4 }, [])
    expect(d.shapes.value).toEqual([{ at: box, label: 'box 1' }])
    expect(d.chosen.value).toBe(0)
    expect(d.kept.value.map(({ where }) => where.frame)).toEqual([0, 4])
  })

  it('let go of the shape begun as the frame changes', async () => {
    const d = drawing()
    d.use('polygon')
    d.press([0, 0], NEAR)
    d.of.value = { dataset: 'liver', frame: 1 }
    await nextTick()
    expect(d.draft.value).toEqual([])
    d.stop()
  })
})
