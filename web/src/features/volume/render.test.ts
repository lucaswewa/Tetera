// VTK.js's wrapper (P4.10c) against a stand-in for VTK.js that records each call: a volume drawn
// as an image of its voxels, spaced as they are, through the ramp and the colour map over its
// range, the whole in view the first time only; a colour volume with its darkness as a fourth,
// its colours its own; seen another way; turned, zoomed and reset; clipped to a box (P4.10c′);
// its background; and let go.
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { encoded, headerOf, META } from '../../../test/volume'
import { readVoxels, type Voxels } from '../../api/media'
import { DENSE, type Seen } from './presets'
import { openScene, samplesOf, spacingOf, stepOf, unitOf } from './render'

/** VTK.js by hand: each object's calls, by its name, in order. */
const vtk = vi.hoisted(() => {
  const calls: [string, ...unknown[]][] = []
  /** An object named `name` that records every call, answering with `returns`' values. */
  const recorder = (name: string, returns: Record<string, unknown> = {}): object =>
    new Proxy(
      {},
      {
        get: (_, method) => {
          if (typeof method !== 'string') return undefined
          return (...args: unknown[]) => {
            calls.push([`${name}.${method}`, ...args])
            return returns[method]
          }
        },
      },
    )
  const camera = recorder('camera')
  const renderer = recorder('renderer', { getActiveCamera: camera })
  const drawn = recorder('window')
  const property = recorder('property')
  const pointData = recorder('pointData')
  const factory = (name: string, returns: Record<string, unknown> = {}) => ({
    default: {
      newInstance: (options?: object) => {
        calls.push([`${name}.new`, ...(options === undefined ? [] : [options])])
        return recorder(name, returns)
      },
    },
  })
  return { calls, camera, renderer, drawn, property, pointData, factory }
})
vi.mock('@kitware/vtk.js/Rendering/Profiles/Volume', () => ({}))
vi.mock('@kitware/vtk.js/Common/Core/DataArray', () => vtk.factory('array'))
vi.mock('@kitware/vtk.js/Common/DataModel/ImageData', () =>
  vtk.factory('image', { getPointData: vtk.pointData, getBounds: [0, 30, 0, 22, 0, 28] }),
)
vi.mock('@kitware/vtk.js/Common/DataModel/Plane', () => vtk.factory('plane'))
vi.mock('@kitware/vtk.js/Common/DataModel/PiecewiseFunction', () => vtk.factory('opacity'))
vi.mock('@kitware/vtk.js/Rendering/Core/ColorTransferFunction', () => vtk.factory('colours'))
vi.mock('@kitware/vtk.js/Rendering/Core/Volume', () =>
  vtk.factory('volume', { getProperty: vtk.property }),
)
vi.mock('@kitware/vtk.js/Rendering/Core/VolumeMapper', () => vtk.factory('mapper'))
vi.mock('@kitware/vtk.js/Rendering/Misc/GenericRenderWindow', () =>
  vtk.factory('view', { getRenderer: vtk.renderer, getRenderWindow: vtk.drawn }),
)

/** The calls since the last look, and none kept. */
function taken() {
  const all = vtk.calls.splice(0)
  return all
}

/** The calls of those named `names`, in order. */
const of = (calls: [string, ...unknown[]][], ...names: string[]) =>
  calls.filter(([name]) => names.some((n) => name.startsWith(`${n}.`)))

/** The stock volume's coarsest level, its samples from 100 to 100 + its voxels. */
function grey(): Voxels {
  const header = headerOf(META, 2)
  const samples = Uint16Array.from({ length: 16 * 12 * 8 }, (_, k) => 100 + k)
  return readVoxels(encoded(header, samples))
}

const SEEN: Seen = { preset: 'grey', clear: 0, dense: 1 }

beforeEach(() => {
  vtk.calls.length = 0
})

describe('a scene', () => {
  it('opens in its container, on its background, its volume through a ramp and a colour map', () => {
    const container = document.createElement('div')
    openScene(container, [0.1, 0.2, 0.3])
    const calls = taken()
    expect(calls[0]).toEqual([
      'view.new',
      { background: [0.1, 0.2, 0.3], listenWindowResize: false },
    ])
    expect(of(calls, 'view')).toEqual([
      ['view.new', { background: [0.1, 0.2, 0.3], listenWindowResize: false }],
      ['view.setContainer', container],
      ['view.resize'],
      ['view.getRenderer'],
      ['view.getRenderWindow'],
    ])
    expect(of(calls, 'volume')).toEqual([
      ['volume.new'],
      ['volume.setMapper', expect.anything()],
      ['volume.getProperty'],
    ])
    expect(of(calls, 'property').map(([name]) => name)).toEqual([
      'property.setRGBTransferFunction',
      'property.setScalarOpacity',
      'property.setInterpolationTypeToLinear',
    ])
    // Nothing drawn until a volume is shown.
    expect(of(calls, 'renderer', 'window')).toEqual([])
  })

  it('draws a volume as an image of its voxels, spaced in µm, the whole in view', () => {
    const scene = openScene(document.createElement('div'), [0, 0, 0])
    taken()
    const voxels = grey()
    scene.show(voxels, SEEN)
    const calls = taken()
    expect(of(calls, 'array')).toEqual([
      ['array.new', { name: 'voxels', numberOfComponents: 1, values: voxels.samples }],
    ])
    expect(of(calls, 'image')).toEqual([
      ['image.new'],
      ['image.setDimensions', 16, 12, 8],
      ['image.setSpacing', [2, 2, 4]],
      ['image.getPointData'],
      // Across which the box's planes lie: the whole, so none.
      ['image.getBounds'],
    ])
    expect(of(calls, 'pointData')).toEqual([['pointData.setScalars', expect.anything()]])
    expect(of(calls, 'property')).toEqual([
      ['property.setIndependentComponents', true],
      ['property.setScalarOpacityUnitDistance', 0, 2.4],
    ])
    expect(of(calls, 'mapper')).toEqual([
      ['mapper.setSampleDistance', 1],
      ['mapper.setMaximumSamplesPerRay', 1000],
      ['mapper.setInputData', expect.anything()],
      ['mapper.removeAllClippingPlanes'],
    ])
    expect(of(calls, 'plane')).toEqual([])
    // Added, the camera before it and the whole in view, then drawn.
    expect(of(calls, 'renderer', 'camera').map(([name, ...args]) => [name, ...args])).toEqual([
      ['renderer.addVolume', expect.anything()],
      ['renderer.getActiveCamera'],
      ['camera.setPosition', 0, 0, -1],
      ['camera.setFocalPoint', 0, 0, 0],
      ['camera.setViewUp', 0, -1, 0],
      ['renderer.resetCamera'],
    ])
    // The ramp and the colours over its range, 100 to 1,635.
    expect(of(calls, 'opacity')).toEqual([
      ['opacity.removeAllPoints'],
      ['opacity.addPoint', 100, 0],
      ['opacity.addPoint', 100 + 1535, DENSE],
    ])
    expect(of(calls, 'colours')).toEqual([
      ['colours.removeAllPoints'],
      ['colours.addRGBPoint', 100, 0, 0, 0],
      ['colours.addRGBPoint', 1635, 1, 1, 1],
    ])
    expect(of(calls, 'window').length).toBeGreaterThan(0)
    expect(calls.at(-1)).toEqual(['window.render'])
  })

  it('keeps the view of a volume shown again, at another level', () => {
    const scene = openScene(document.createElement('div'), [0, 0, 0])
    scene.show(grey(), SEEN)
    taken()
    const finer = readVoxels(encoded(headerOf(META, 1), new Uint16Array(32 * 24 * 16)))
    scene.show(finer, SEEN)
    const calls = taken()
    expect(of(calls, 'image').slice(1, 3)).toEqual([
      ['image.setDimensions', 32, 24, 16],
      ['image.setSpacing', [1, 1, 2]],
    ])
    expect(of(calls, 'renderer', 'camera')).toEqual([])
    // All of it zero: a range of one value, still a ramp.
    expect(of(calls, 'opacity')).toEqual([
      ['opacity.removeAllPoints'],
      ['opacity.addPoint', 0, 0],
      ['opacity.addPoint', 1, DENSE],
    ])
  })

  it('draws a colour volume in its own colours, its ramp over its darkness', () => {
    const scene = openScene(document.createElement('div'), [0, 0, 0])
    taken()
    const header = {
      ...headerOf(META, 2),
      sample: 'u8' as const,
      channels: 3,
      voxelUm: [0, 0, 0] as [number, number, number],
    }
    const rgb = new Uint8Array(16 * 12 * 8 * 3).fill(255)
    scene.show(readVoxels(encoded(header, rgb)), { preset: 'hot', clear: 0.2, dense: 0.6 })
    const calls = taken()
    const [, made] = of(calls, 'array')[0] as [
      string,
      { numberOfComponents: number; values: Uint8Array },
    ]
    expect(made.numberOfComponents).toBe(4)
    expect([...made.values.slice(0, 8)]).toEqual([255, 255, 255, 0, 255, 255, 255, 0])
    // A voxel's side unknown: 1 each way.
    expect(of(calls, 'image')[2]).toEqual(['image.setSpacing', [1, 1, 1]])
    expect(of(calls, 'property')[0]).toEqual(['property.setIndependentComponents', false])
    expect(of(calls, 'opacity')).toEqual([
      ['opacity.removeAllPoints'],
      ['opacity.addPoint', 0.2 * 255, 0],
      ['opacity.addPoint', 0.6 * 255, DENSE],
    ])
    // Its own colours, kept by grey over the samples' 0 to 255, whatever the preset.
    expect(of(calls, 'colours')).toEqual([
      ['colours.removeAllPoints'],
      ['colours.addRGBPoint', 0, 0, 0, 0],
      ['colours.addRGBPoint', 255, 1, 1, 1],
    ])
    expect(of(calls, 'property')[1]).toEqual(['property.setScalarOpacityUnitDistance', 0, 0.8])
  })

  it('is seen another way, and drawn again', () => {
    const scene = openScene(document.createElement('div'), [0, 0, 0])
    scene.show(grey(), SEEN)
    taken()
    scene.see({ preset: 'coolWarm', clear: 1, dense: 0 })
    const calls = taken()
    expect(of(calls, 'opacity')).toEqual([
      ['opacity.removeAllPoints'],
      ['opacity.addPoint', 100, DENSE],
      ['opacity.addPoint', 1635, 0],
    ])
    expect(of(calls, 'colours').map(([name, at]) => [name, at])).toEqual([
      ['colours.removeAllPoints', undefined],
      ['colours.addRGBPoint', 100],
      ['colours.addRGBPoint', 100 + 1535 / 2],
      ['colours.addRGBPoint', 1635],
    ])
    expect(calls.at(-1)).toEqual(['window.render'])
  })

  it('is turned, zoomed and shown from in front again, drawn each time', () => {
    const scene = openScene(document.createElement('div'), [0, 0, 0])
    scene.show(grey(), SEEN)
    taken()
    scene.turn(10, -45)
    expect(taken()).toEqual([
      ['renderer.getActiveCamera'],
      ['camera.azimuth', 10],
      ['camera.elevation', -45],
      ['camera.orthogonalizeViewUp'],
      ['renderer.resetCameraClippingRange'],
      ['window.render'],
    ])
    scene.zoom(1.25)
    expect(taken()).toEqual([
      ['renderer.getActiveCamera'],
      ['camera.zoom', 1.25],
      ['renderer.resetCameraClippingRange'],
      ['window.render'],
    ])
    scene.reset()
    expect(taken()).toEqual([
      ['renderer.getActiveCamera'],
      ['camera.setPosition', 0, 0, -1],
      ['camera.setFocalPoint', 0, 0, 0],
      ['camera.setViewUp', 0, -1, 0],
      ['renderer.resetCamera'],
      ['window.render'],
    ])
  })

  it('is clipped to a box, a plane for each side moved in, and stays clipped as shown again', () => {
    const scene = openScene(document.createElement('div'), [0, 0, 0])
    taken()
    // Clipped before there is a volume: nothing to cut yet.
    scene.clip({ from: [0.5, 0, 0], to: [1, 1, 1] })
    expect(of(taken(), 'mapper', 'plane')).toEqual([['mapper.removeAllClippingPlanes']])
    scene.show(grey(), SEEN)
    const shown = taken()
    expect(of(shown, 'plane')).toEqual([['plane.new', { origin: [15, 0, 0], normal: [1, 0, 0] }]])
    expect(of(shown, 'mapper').slice(-3)).toEqual([
      ['mapper.setInputData', expect.anything()],
      ['mapper.removeAllClippingPlanes'],
      ['mapper.addClippingPlane', expect.anything()],
    ])
    // Moved again: the old planes go, the new ones come, and it is drawn.
    scene.clip({ from: [0, 0.5, 0], to: [1, 1, 0.25] })
    const clipped = taken()
    expect(of(clipped, 'plane')).toEqual([
      ['plane.new', { origin: [0, 11, 0], normal: [0, 1, 0] }],
      ['plane.new', { origin: [0, 0, 7], normal: [0, 0, -1] }],
    ])
    expect(of(clipped, 'mapper').map(([name]) => name)).toEqual([
      'mapper.removeAllClippingPlanes',
      'mapper.addClippingPlane',
      'mapper.addClippingPlane',
    ])
    expect(of(clipped, 'window')).toEqual([['window.render']])
  })

  it('changes its background, fits its container, and lets go of everything', () => {
    const scene = openScene(document.createElement('div'), [0, 0, 0])
    taken()
    scene.background([1, 0.5, 0])
    expect(taken()).toEqual([['renderer.setBackground', 1, 0.5, 0], ['window.render']])
    scene.resize()
    expect(taken()).toEqual([['view.resize']])
    scene.close()
    expect(taken().map(([name]) => name)).toEqual([
      'volume.delete',
      'mapper.delete',
      'colours.delete',
      'opacity.delete',
      'view.delete',
    ])
  })
})

describe('how far the opacity holds', () => {
  it('is a tenth of the volume’s thinnest side, µm', () => {
    expect(unitOf([912, 608, 21], [0.24, 0.24, 2])).toBeCloseTo(4.2)
    expect(unitOf([100, 100, 100], [1, 1, 1])).toBe(10)
  })
})

describe('the samples along a ray', () => {
  it('are half the finest voxel’s side apart', () => {
    expect(stepOf([0.96, 0.96, 2])).toBe(0.48)
    expect(stepOf([2, 1, 4])).toBe(0.5)
  })

  it('are as many as the diagonal takes, and never fewer than VTK.js’s own 1,000', () => {
    // The manual run's volume at level 3: its diagonal, 790 µm, 0.48 µm apart, as VTK.js counted it.
    expect(samplesOf([684, 456, 21], [0.96, 0.96, 2], 0.48)).toBe(1647)
    expect(samplesOf([16, 12, 8], [2, 2, 4], 1)).toBe(1000)
  })
})

describe('a voxel’s spacing', () => {
  it('is its µm, or 1 where that is not known', () => {
    expect(spacingOf([0.5, 0.5, 2])).toEqual([0.5, 0.5, 2])
    expect(spacingOf([0, 0, 0])).toEqual([1, 1, 1])
    expect(spacingOf([0.25, 0.25, 0])).toEqual([0.25, 0.25, 1])
  })
})
