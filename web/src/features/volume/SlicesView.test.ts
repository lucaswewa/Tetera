// A volume's three slices (P4.10c′) over a server by hand, a canvas's 2D context by hand: each
// read through the slice route at the point and the level, and drawn a pixel a voxel, the view
// along x turned; a crosshair on each at the point; a click moving the point along the two axes
// its slice shows, the other two read again; only the slice whose plane moved read again; another
// preset drawn without reading; another level, or another volume, read; a read given up for a
// newer one, or as the view is left, and not said if it fails as it is; one that fails, said
// until one comes.
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { galleryWorld } from '../../../test/gallery'
import { encoded, META } from '../../../test/volume'
import type { Triple, VoxelsHeader } from '../../api/media'
import { layoutOf } from './slices'
import SlicesView from './SlicesView.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        volume: {
          slice: {
            z: 'The slice across z, {n} of {of}: x across it, y down',
            x: 'The slice across x, {n} of {of}: z across it, y down',
            y: 'The slice across y, {n} of {of}: x across it, z down',
            at: '{axis} {n} of {of}',
            failed: "A slice couldn't be read: {why}",
          },
        },
      },
    },
  })

/** Each canvas's drawing: its size, and each pixel's red, row by row, as last put. */
let drawn: Map<HTMLCanvasElement, { width: number; height: number; data: Uint8ClampedArray }>

/** A server with the stock volume's slices, 8 bits: each voxel's x + 2y + 3z of its level,
 * modulo 256; held until let go if `holding`, given up as the browser's fetch is if it `heeds`,
 * and refused with `refusal` while there is one. */
function world({ holding = false, heeds = false, refusal = '' } = {}) {
  const made = galleryWorld('liver')
  const asked: Request[] = []
  const held: (() => void)[] = []
  const now = { refusal }
  made.world.media = async (request) => {
    asked.push(request)
    if (holding) {
      await new Promise<void>((go, stop) => {
        held.push(go)
        if (heeds) request.signal.addEventListener('abort', () => stop(new Error('given up')))
      })
    }
    if (now.refusal !== '') return new Response(now.refusal, { status: 400 })
    const url = new URL(request.url)
    const [axis, at, level] = ['axis', 'at', 'level'].map((k) => url.searchParams.get(k)!) as [
      string,
      string,
      string,
    ]
    const k = ['x', 'y', 'z'].indexOf(axis)
    const { size, scale } = META.levels[Number(level)]!
    const box = size.map((n, j) => (j === k ? 1 : n)) as Triple
    const corner = [0, 1, 2].map((j) => (j === k ? Number(at) : 0)) as Triple
    const samples = new Uint8Array(box[0] * box[1] * box[2])
    let i = 0
    for (let z = 0; z < box[2]; z++) {
      for (let y = 0; y < box[1]; y++) {
        for (let x = 0; x < box[0]; x++) {
          samples[i++] = (x + corner[0] + 2 * (y + corner[1]) + 3 * (z + corner[2])) % 256
        }
      }
    }
    const header: VoxelsHeader = {
      sample: 'u8',
      channels: 1,
      level: Number(level),
      size: box,
      at: corner,
      scale,
      voxelUm: [0.5 * scale[0], 0.5 * scale[1], 2 * scale[2]],
    }
    return new Response(encoded(header, samples))
  }
  return { ...made, asked, held, now }
}

/** The slices of the stock volume at `level`, through `point`, laid out in 160 × 120 as if
 * 16 µm deep, so that each view's sides differ. */
async function view({ made = world(), level = 2, point = [32, 24, 8] as Triple } = {}) {
  const layout = layoutOf([32, 24, 16], { width: 160, height: 120 }, 8)
  const shown = mount(SlicesView, {
    props: {
      meta: META,
      level,
      preset: 'grey' as const,
      layout,
      gap: 8,
      point,
      'onUpdate:point': (moved: Triple) => shown.setProps({ point: moved }),
    },
    global: { plugins: [strings()], provide: made.provide },
  })
  await flushPromises()
  const slice = (axis: string) => shown.get(`[data-axis="${axis}"]`)
  const canvas = (axis: string) => drawn.get(slice(axis).get('canvas').element as HTMLCanvasElement)
  /** The red of each pixel of the slice across `axis`, row by row. */
  const reds = (axis: string) => {
    const { width, height, data } = canvas(axis)!
    return Array.from({ length: height }, (_, v) =>
      Array.from({ length: width }, (_, u) => data[(v * width + u) * 4]!),
    )
  }
  const asked = () =>
    made.asked.map((r) => {
      const { searchParams } = new URL(r.url)
      return `${searchParams.get('axis')} ${searchParams.get('at')} ${searchParams.get('level')}`
    })
  return { ...made, made, shown, slice, canvas, reds, asked }
}

beforeEach(() => {
  drawn = new Map()
  // Each slice 160 × 120, 10 from the left and 20 from the top.
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue(
    new DOMRect(10, 20, 160, 120),
  )
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (
    this: HTMLCanvasElement,
    kind: string,
  ) {
    if (kind !== '2d') return null
    const put = (canvas: HTMLCanvasElement) => (image: ImageData) => {
      expect([canvas.width, canvas.height]).toEqual([image.width, image.height])
      drawn.set(canvas, { width: image.width, height: image.height, data: image.data.slice() })
    }
    return {
      createImageData: (width: number, height: number) => ({
        width,
        height,
        data: new Uint8ClampedArray(width * height * 4),
      }),
      putImageData: put(this),
    } as unknown as CanvasRenderingContext2D
  } as unknown as typeof HTMLCanvasElement.prototype.getContext)
})
afterEach(() => {
  vi.restoreAllMocks()
})

describe('a volume’s slices', () => {
  it('reads each through the route at the point and the level, and draws it a pixel a voxel', async () => {
    const { slice, canvas, reds, asked } = await view()
    // The point's planes at level 2, whose voxels are 4 × 4 × 2 of the finest's.
    expect(asked().sort()).toEqual(['x 8 2', 'y 6 2', 'z 4 2'])
    expect(['z', 'x', 'y'].map((axis) => slice(axis).attributes('data-plane'))).toEqual([
      '4',
      '8',
      '6',
    ])
    // From above, x across and y down, at z 4: x + 2y + 12.
    expect(reds('z')[0]!.slice(0, 3)).toEqual([12, 13, 14])
    expect(reds('z')[1]!.slice(0, 3)).toEqual([14, 15, 16])
    expect(canvas('z')).toMatchObject({ width: 16, height: 12 })
    expect([...canvas('z')!.data.slice(4, 8)]).toEqual([13, 13, 13, 255])
    // Along x, at 8, turned: z across and y down: 8 + 2y + 3z.
    expect(canvas('x')).toMatchObject({ width: 8, height: 12 })
    expect(reds('x')[0]!.slice(0, 3)).toEqual([8, 11, 14])
    expect(reds('x')[1]!.slice(0, 3)).toEqual([10, 13, 16])
    // Along y, at 6: x across and z down: x + 12 + 3z.
    expect(canvas('y')).toMatchObject({ width: 16, height: 8 })
    expect(reds('y')[1]!.slice(0, 2)).toEqual([15, 16])
  })

  it('names each slice, and says where it is', async () => {
    const { slice } = await view()
    expect(slice('z').get('canvas').attributes()).toMatchObject({
      role: 'img',
      'aria-label': 'The slice across z, 5 of 8: x across it, y down',
    })
    expect(slice('x').get('canvas').attributes('aria-label')).toBe(
      'The slice across x, 9 of 16: z across it, y down',
    )
    expect(['z', 'x', 'y'].map((axis) => slice(axis).get('figcaption').text())).toEqual([
      'z 5 of 8',
      'x 9 of 16',
      'y 7 of 12',
    ])
  })

  it('crosses each at the point', async () => {
    const { slice } = await view()
    const lines = (axis: string) => [
      slice(axis).get('.line.down').attributes('style'),
      slice(axis).get('.line.across').attributes('style'),
    ]
    // x at 8.5 of 16, y at 6.5 of 12, z at 4.5 of 8.
    expect(lines('z')).toEqual(['left: 53.125%;', `top: ${(6.5 / 12) * 100}%;`])
    expect(lines('x')).toEqual(['left: 56.25%;', `top: ${(6.5 / 12) * 100}%;`])
    expect(lines('y')).toEqual(['left: 53.125%;', 'top: 56.25%;'])
  })

  it('lays the three out as the layout says', async () => {
    const { shown } = await view()
    const { views } = layoutOf([32, 24, 16], { width: 160, height: 120 }, 8)
    expect(shown.get('.slices').attributes('style')).toBe(
      `grid-template-columns: ${views.z.width}px ${views.x.width}px; ` +
        `grid-template-rows: ${views.z.height}px ${views.y.height}px; gap: 8px;`,
    )
  })

  it('moves the point where one is clicked, along the two axes it shows', async () => {
    const { shown, slice, asked, made } = await view()
    made.asked.length = 0
    // From above, at 46 × 95 into its 160 × 120: x 4.6 of 16, y 9.5 of 12.
    await slice('z')
      .get('canvas')
      .trigger('click', { clientX: 10 + 46, clientY: 20 + 95 })
    await flushPromises()
    expect(shown.props('point')).toEqual([18, 38, 8])
    // The two it crosses are read again; it is not.
    expect(asked().sort()).toEqual(['x 4 2', 'y 9 2'])
    // Along x, at 145 × 35: z 7.25 of 8 and y 3.5 of 12; x kept.
    made.asked.length = 0
    await slice('x')
      .get('canvas')
      .trigger('click', { clientX: 10 + 145, clientY: 20 + 35 })
    await flushPromises()
    expect(shown.props('point')).toEqual([18, 14, 15])
    expect(asked().sort()).toEqual(['y 3 2', 'z 7 2'])
    // Along y, at its far right and its top: x 15.9 of 16, z 0 of 8.
    await slice('y')
      .get('canvas')
      .trigger('click', { clientX: 10 + 159, clientY: 20 })
    expect(shown.props('point')).toEqual([62, 14, 1])
  })

  it('moves nothing for a click on a slice with no size', async () => {
    const { shown, slice } = await view()
    vi.mocked(HTMLElement.prototype.getBoundingClientRect).mockReturnValue(new DOMRect(0, 0, 0, 0))
    await slice('z').get('canvas').trigger('click', { clientX: 4, clientY: 4 })
    expect(shown.props('point')).toEqual([32, 24, 8])
  })

  it('draws again through another preset, reading nothing', async () => {
    const { shown, reds, asked } = await view()
    const before = asked().length
    await shown.setProps({ preset: 'hot' })
    await flushPromises()
    expect(asked()).toHaveLength(before)
    // Hot's red at 12 of 255: 12 / 102 of the way to its 0.9.
    expect(reds('z')[0]![0]).toBe(Math.round((12 / 102) * 0.9 * 255))
  })

  it('reads only the slice whose plane moved, and draws it', async () => {
    const { shown, slice, reds, asked, made } = await view()
    made.asked.length = 0
    await shown.setProps({ point: [32, 24, 2] })
    await flushPromises()
    expect(asked()).toEqual(['z 1 2'])
    expect(slice('z').attributes('data-plane')).toBe('1')
    // At z 1: x + 2y + 3.
    expect(reds('z')[0]!.slice(0, 2)).toEqual([3, 4])
  })

  it('reads all three again at another level, though their planes are the same', async () => {
    const { shown, asked, made } = await view({ point: [0, 0, 0] })
    expect(asked().sort()).toEqual(['x 0 2', 'y 0 2', 'z 0 2'])
    made.asked.length = 0
    await shown.setProps({ level: 1 })
    await flushPromises()
    expect(asked().sort()).toEqual(['x 0 1', 'y 0 1', 'z 0 1'])
  })

  it('reads all three again for another volume', async () => {
    const { shown, made } = await view()
    made.asked.length = 0
    await shown.setProps({ meta: { ...META, id: 'another' } })
    await flushPromises()
    expect(made.asked.map((r) => new URL(r.url).pathname)).toEqual(
      ['x', 'y', 'z'].map(() => '/api/v1/volume/another/slice'),
    )
  })

  it('gives up a read when the same slice is asked for again, and draws only the last', async () => {
    const made = world({ holding: true })
    const { shown, slice, reds } = await view({ made })
    made.held.splice(0).forEach((go) => go())
    await flushPromises()
    await shown.setProps({ point: [4, 24, 8] })
    await shown.setProps({ point: [8, 24, 8] })
    await flushPromises()
    const x = made.asked.filter((r) => new URL(r.url).searchParams.get('axis') === 'x')
    // The first, come already; the second, given up for the third.
    expect(
      x.map((r) => [new URL(r.url).searchParams.get('at'), r.signal.aborted]).slice(1),
    ).toEqual([
      ['1', true],
      ['2', false],
    ])
    // The newer comes first, and the one given up after it: only the newer is drawn.
    made.held.at(-1)!()
    await flushPromises()
    made.held.forEach((go) => go())
    await flushPromises()
    expect(slice('x').attributes('data-plane')).toBe('2')
    // x 2: 2 + 2y + 3z.
    expect(reds('x')[0]![0]).toBe(2)
  })

  it('says why a slice could not be read, and stops saying so once one is', async () => {
    const made = world({ refusal: 'a slice at 99 along x' })
    const { shown } = await view({ made })
    expect(shown.get('[role="alert"]').text()).toBe(
      "A slice couldn't be read: a slice at 99 along x",
    )
    made.now.refusal = ''
    await shown.setProps({ point: [4, 24, 8] })
    await flushPromises()
    expect(shown.find('[role="alert"]').exists()).toBe(false)
  })

  it('says nothing of a read given up that fails as it is given up', async () => {
    const made = world({ holding: true, heeds: true })
    const { shown } = await view({ made })
    await shown.setProps({ point: [4, 24, 8] })
    await flushPromises()
    expect(made.asked.filter((r) => r.signal.aborted)).toHaveLength(1)
    expect(shown.find('[role="alert"]').exists()).toBe(false)
  })

  it('left, gives up its reads', async () => {
    const made = world({ holding: true })
    const { shown } = await view({ made })
    shown.unmount()
    expect(made.asked.map((r) => r.signal.aborted)).toEqual([true, true, true])
  })
})
