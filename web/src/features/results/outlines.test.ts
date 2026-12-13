import { describe, expect, it } from 'vitest'
import {
  APART,
  density,
  draw,
  readOutlines,
  seen,
  under,
  within,
  type Ink,
  type Outline,
  type Pen,
} from './outlines'

/** A square's outline, `side` pixels, its top left corner at `x`, `y`. */
const square = (x: number, y: number, side = 10, label = ''): Outline =>
  readOutlines({
    width: 1_000,
    height: 1_000,
    shapes: [{ at: { shape: 'box', x, y, width: side, height: side }, label }],
  }).outlines[0]!

const INK: Ink = { line: 'white', halo: 'black', chosen: 'pink', font: '12px sans' }

/** A canvas's context by hand: each call, and each style as it is set, in order. */
function fakePen() {
  const calls: unknown[][] = []
  const record =
    (name: string) =>
    (...args: unknown[]) =>
      calls.push([name, ...args])
  const pen = {
    beginPath: record('beginPath'),
    moveTo: record('moveTo'),
    lineTo: record('lineTo'),
    closePath: record('closePath'),
    rect: record('rect'),
    stroke: record('stroke'),
    strokeText: record('strokeText'),
    fillText: record('fillText'),
    clearRect: record('clearRect'),
  } as unknown as Pen
  for (const name of ['lineWidth', 'strokeStyle', 'fillStyle', 'font', 'textBaseline']) {
    Object.defineProperty(pen, name, { set: (value: unknown) => calls.push([name, value]) })
  }
  const named = (name: string) => calls.filter(([one]) => one === name)
  return { pen, calls, named }
}

describe('the outlines read', () => {
  it('are each shape as its points, whether it closes, and its box', () => {
    const { width, height, outlines } = readOutlines({
      width: 640,
      height: 480,
      shapes: [
        { at: { shape: 'point', x: 3, y: 4 }, label: '1' },
        {
          at: {
            shape: 'line',
            points: [
              [1, 2],
              [5, 9],
            ],
          },
        },
        {
          at: {
            shape: 'polygon',
            points: [
              [0, 0],
              [8, 2],
              [3, 6],
            ],
          },
          label: '3',
        },
        { at: { shape: 'box', x: 10, y: 20, width: 5, height: 4 } },
      ],
    })
    expect([width, height]).toEqual([640, 480])
    expect(outlines).toEqual([
      {
        label: '1',
        points: [[3, 4]],
        closed: false,
        box: { left: 3, top: 4, right: 3, bottom: 4 },
      },
      {
        label: '',
        points: [
          [1, 2],
          [5, 9],
        ],
        closed: false,
        box: { left: 1, top: 2, right: 5, bottom: 9 },
      },
      {
        label: '3',
        points: [
          [0, 0],
          [8, 2],
          [3, 6],
        ],
        closed: true,
        box: { left: 0, top: 0, right: 8, bottom: 6 },
      },
      {
        label: '',
        points: [
          [10, 20],
          [15, 20],
          [15, 24],
          [10, 24],
        ],
        closed: true,
        box: { left: 10, top: 20, right: 15, bottom: 24 },
      },
    ])
  })

  it.each([
    ['nothing', null],
    ['no shapes', { width: 1, height: 1 }],
    ['no width', { height: 1, shapes: [] }],
    ['no height', { width: 1, shapes: [] }],
  ])('refuse a file of %s', (_, json) => {
    expect(() => readOutlines(json)).toThrow('not an annotations file')
  })

  it('refuse a shape of a kind they don’t know', () => {
    const json = { width: 1, height: 1, shapes: [{ at: { shape: 'ellipse', x: 0, y: 0 } }] }
    expect(() => readOutlines(json)).toThrow('a shape of an unknown kind: {"shape":"ellipse"')
  })
})

describe('the view', () => {
  it('is the part of the frame an element shows', () => {
    expect(seen({ x: -100, y: 50, scale: 0.5 }, 400, 300)).toEqual({
      left: 200,
      top: -100,
      right: 1_000,
      bottom: 500,
    })
  })

  it('holds the outlines that meet it, even at their edges', () => {
    const outlines = [square(0, 0), square(100, 100), square(200, 0), square(95, 30)]
    expect(within(outlines, { left: 10, top: 10, right: 100, bottom: 100 })).toEqual([0, 1, 3])
    expect(within(outlines, { left: 11, top: 0, right: 99, bottom: 20 })).toEqual([])
    expect(within(outlines, { left: 0, top: 111, right: 300, bottom: 120 })).toEqual([])
  })
})

describe('the outline under a point', () => {
  const ring = readOutlines({
    width: 100,
    height: 100,
    shapes: [
      {
        at: {
          shape: 'polygon',
          points: [
            [10, 10],
            [30, 10],
            [30, 30],
            [20, 20],
            [10, 30],
          ],
        },
      },
    ],
  }).outlines[0]!
  const line = readOutlines({
    width: 100,
    height: 100,
    shapes: [
      {
        at: {
          shape: 'line',
          points: [
            [50, 50],
            [70, 50],
            [70, 70],
          ],
        },
      },
    ],
  }).outlines[0]!
  const point = readOutlines({
    width: 100,
    height: 100,
    shapes: [{ at: { shape: 'point', x: 90, y: 90 } }],
  }).outlines[0]!

  it('is one that closes around it', () => {
    expect(under([ring], [15, 15], 0)).toBe(0)
    expect(under([ring], [25, 25], 0)).toBe(0)
    // Within its box, in its notch.
    expect(under([ring], [20, 28], 0)).toBeUndefined()
    expect(under([ring], [31, 15], 0)).toBeUndefined()
    // Near its edge, outside it: not of it, however near.
    expect(under([ring], [31, 15], 3)).toBeUndefined()
  })

  it('is one that doesn’t close, within `near` of it', () => {
    expect(under([line], [60, 53], 3)).toBe(0)
    expect(under([line], [73, 66], 3)).toBe(0)
    expect(under([line], [60, 53.5], 3)).toBeUndefined()
    expect(under([point], [92, 92], 3)).toBe(0)
    expect(under([point], [93, 93], 3)).toBeUndefined()
    // Beyond a line's end, as far as from its end.
    expect(under([line], [47.5, 50], 3)).toBe(0)
    expect(under([line], [46.5, 50], 3)).toBeUndefined()
    // Near where it would close if it did.
    expect(under([line], [58, 62], 3)).toBeUndefined()
  })

  it('is the last of several, which is drawn on top', () => {
    const both = [square(0, 0, 20), square(10, 10, 20), square(100, 100)]
    expect(under(both, [15, 15], 0)).toBe(1)
    expect(under(both, [5, 5], 0)).toBe(0)
    expect(under(both, [50, 50], 0)).toBeUndefined()
  })
})

describe('the density', () => {
  const frame = { width: 1_000, height: 500 }
  // Their middles at (5, 5), (500, 250) and (995, 495).
  const outlines = [square(0, 0), square(495, 245), square(990, 490)]

  it('counts the outlines whose middle is in the frame within the box', () => {
    const box = { left: -500, top: -500, right: 500, bottom: 250 }
    expect(density(outlines, box, frame, undefined)).toEqual({ count: 1 })
    expect(density(outlines, { ...box, right: 500.01, bottom: 250.01 }, frame, undefined)).toEqual({
      count: 2,
    })
    expect(
      density(outlines, { left: 5, top: 5, right: 995, bottom: 495 }, frame, undefined),
    ).toEqual({ count: 2 })
    // A middle on the box's bottom is below it.
    expect(
      density(outlines, { left: 0, top: 0, right: 1_000, bottom: 250 }, frame, undefined),
    ).toEqual({ count: 1 })
  })

  it('is to a mm² of the frame within the box', () => {
    // 1,000 × 500 pixels of 2 µm: 2 mm².
    const whole = { left: 0, top: 0, right: 1_000, bottom: 500 }
    expect(density(outlines, whole, frame, 2)).toEqual({ count: 3, perMm2: 1.5 })
    // Only the frame's half within the box: 1 mm².
    const half = { left: -2_000, top: -2_000, right: 500, bottom: 2_000 }
    expect(density(outlines, half, frame, 2)).toEqual({ count: 1, perMm2: 1 })
    const corner = { left: 900, top: 400, right: 3_000, bottom: 3_000 }
    expect(density(outlines, corner, frame, 2)).toEqual({ count: 1, perMm2: 25 })
  })

  it('is a count alone where the box holds none of the frame', () => {
    const outside = { left: 1_000, top: 0, right: 2_000, bottom: 500 }
    expect(density(outlines, outside, frame, 2)).toEqual({ count: 0 })
    const below = { left: 0, top: 500, right: 1_000, bottom: 900 }
    expect(density(outlines, below, frame, 2)).toEqual({ count: 0 })
  })
})

describe('the drawing', () => {
  const view = { x: 0, y: 0, scale: 1 }

  it('clears the canvas, and draws each outline in the view as a path of its own', () => {
    const { pen, calls, named } = fakePen()
    const shown = draw(pen, [{ outlines: [square(10, 10), square(500, 10)] }], view, [100, 50], INK)
    expect(shown).toBe(1)
    expect(calls[0]).toEqual(['clearRect', 0, 0, 100, 50])
    expect(named('beginPath')).toHaveLength(1)
    expect(named('moveTo')).toEqual([['moveTo', 10, 10]])
    expect(named('lineTo')).toEqual([
      ['lineTo', 20, 10],
      ['lineTo', 20, 20],
      ['lineTo', 10, 20],
    ])
    expect(named('closePath')).toHaveLength(1)
  })

  it('draws a light line on a dark halo', () => {
    const { pen, calls } = fakePen()
    draw(pen, [{ outlines: [square(10, 10)] }], view, [100, 50], INK)
    const at = calls.findIndex(([name]) => name === 'closePath')
    expect(calls.slice(at + 1, at + 7)).toEqual([
      ['lineWidth', 3],
      ['strokeStyle', 'black'],
      ['stroke'],
      ['lineWidth', 1],
      ['strokeStyle', 'white'],
      ['stroke'],
    ])
  })

  it('places the outlines where the view has the frame', () => {
    const { pen, named } = fakePen()
    draw(pen, [{ outlines: [square(10, 10)] }], { x: -5, y: 7, scale: 2 }, [100, 50], INK)
    expect([...named('moveTo'), ...named('lineTo')]).toEqual([
      ['moveTo', 15, 27],
      ['lineTo', 35, 27],
      ['lineTo', 35, 47],
      ['lineTo', 15, 47],
    ])
  })

  it('passes over points nearer the last drawn than a screen shows', () => {
    const { pen, named } = fakePen()
    const outlines = readOutlines({
      width: 100,
      height: 100,
      shapes: [
        {
          at: {
            shape: 'line',
            points: [
              [0, 0],
              [1.9, 0],
              [2, 0],
              [2, 1.9],
              [3.9, 3.9],
              [4, 4],
            ],
          },
        },
      ],
    }).outlines
    draw(pen, [{ outlines }], view, [100, 100], INK)
    expect(APART).toBe(2)
    expect(named('lineTo')).toEqual([
      ['lineTo', 2, 0],
      ['lineTo', 3.9, 3.9],
      ['lineTo', 4, 4],
    ])
    expect(named('closePath')).toEqual([])
  })

  it('draws one too small to see as a dot', () => {
    const { pen, named } = fakePen()
    const shown = [{ outlines: [square(10, 10, 5), square(30, 30, 5)] }]
    draw(pen, shown, { x: 0, y: 0, scale: 0.5 }, [100, 100], INK)
    expect(named('rect')).toEqual([
      ['rect', 5.25, 5.25, 2, 2],
      ['rect', 15.25, 15.25, 2, 2],
    ])
    expect(named('moveTo')).toEqual([])
    const wide = {
      outlines: [
        readOutlines({
          width: 99,
          height: 99,
          shapes: [{ at: { shape: 'box', x: 0, y: 0, width: 6, height: 1 } }],
        }).outlines[0]!,
      ],
    }
    const tall = {
      outlines: [
        readOutlines({
          width: 99,
          height: 99,
          shapes: [{ at: { shape: 'box', x: 0, y: 0, width: 1, height: 6 } }],
        }).outlines[0]!,
      ],
    }
    const other = fakePen()
    draw(other.pen, [wide, tall], { x: 0, y: 0, scale: 0.5 }, [100, 100], INK)
    expect(other.named('rect')).toEqual([])
    expect(other.named('moveTo')).toHaveLength(2)
  })

  it('labels those wide enough to read, above their box', () => {
    const { pen, calls, named } = fakePen()
    const outlines = [square(10, 40, 24, 'seven'), square(50, 40, 23, 'eight'), square(80, 40, 30)]
    draw(pen, [{ outlines }], view, [200, 100], INK)
    expect(named('strokeText')).toEqual([['strokeText', 'seven', 10, 38]])
    expect(named('fillText')).toEqual([['fillText', 'seven', 10, 38]])
    const at = calls.findIndex(([name]) => name === 'strokeText')
    expect(calls.slice(at - 2, at + 3)).toEqual([
      ['lineWidth', 3],
      ['strokeStyle', 'black'],
      ['strokeText', 'seven', 10, 38],
      ['fillStyle', 'white'],
      ['fillText', 'seven', 10, 38],
    ])
    expect(calls).toContainEqual(['font', '12px sans'])
    expect(calls).toContainEqual(['textBaseline', 'bottom'])
  })

  it('draws the one chosen of each set again, last, in the chosen colour', () => {
    const { pen, calls } = fakePen()
    const sets = [
      { outlines: [square(10, 10), square(30, 10)], chosen: 1 },
      { outlines: [square(50, 10)] },
    ]
    expect(draw(pen, sets, view, [100, 50], INK)).toBe(3)
    const last = calls.slice(calls.findLastIndex(([name]) => name === 'beginPath'))
    expect(last).toEqual([
      ['beginPath'],
      ['moveTo', 30, 10],
      ['lineTo', 40, 10],
      ['lineTo', 40, 20],
      ['lineTo', 30, 20],
      ['closePath'],
      ['lineWidth', 4.5],
      ['strokeStyle', 'black'],
      ['stroke'],
      ['lineWidth', 2.5],
      ['strokeStyle', 'pink'],
      ['stroke'],
    ])
  })

  it('doesn’t draw the one chosen outside the view', () => {
    const { pen, calls } = fakePen()
    draw(pen, [{ outlines: [square(10, 10), square(300, 10)], chosen: 1 }], view, [100, 50], INK)
    expect(calls).not.toContainEqual(['strokeStyle', 'pink'])
  })
})
