// A depth map's surface on the page (P4.10c″) against a stand-in for VTK.js that records each
// call: its mesh as a poly data's points, triangles and heights; coloured through a colour map
// over where its heights mostly lie; exaggerated towards the camera by the actor's scale, about
// their middle; the camera as the volume's, then tilted, fitted to the map's sides and to those
// heights, and widened on a tall stage; shown again without moving the camera; seen another way,
// turned, zoomed, reset; its background; and let go.
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { colours } from './presets'
import { AMBIENT, openRelief, TILT } from './relief'
import { meshOf } from './surface'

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
  const points = recorder('points')
  const polys = recorder('polys')
  const pointData = recorder('pointData')
  const property = recorder('property')
  const factory = (name: string, returns: Record<string, unknown> = {}) => ({
    default: {
      newInstance: (options?: object) => {
        calls.push([`${name}.new`, ...(options === undefined ? [] : [options])])
        return recorder(name, returns)
      },
    },
  })
  return { calls, camera, renderer, drawn, points, polys, pointData, property, factory }
})
vi.mock('@kitware/vtk.js/Rendering/Profiles/Geometry', () => ({}))
vi.mock('@kitware/vtk.js/Common/Core/DataArray', () => vtk.factory('array'))
vi.mock('@kitware/vtk.js/Common/DataModel/PolyData', () =>
  vtk.factory('surface', {
    getPoints: vtk.points,
    getPolys: vtk.polys,
    getPointData: vtk.pointData,
  }),
)
vi.mock('@kitware/vtk.js/Rendering/Core/Actor', () =>
  vtk.factory('actor', { getProperty: vtk.property }),
)
vi.mock('@kitware/vtk.js/Rendering/Core/ColorTransferFunction', () => vtk.factory('colours'))
vi.mock('@kitware/vtk.js/Rendering/Core/Mapper', () => vtk.factory('mapper'))
vi.mock('@kitware/vtk.js/Rendering/Misc/GenericRenderWindow', () =>
  vtk.factory('view', { getRenderer: vtk.renderer, getRenderWindow: vtk.drawn }),
)

/** The calls since the last look, and none kept. */
const taken = () => vtk.calls.splice(0)

/** The calls of those named `names`, in order. */
const of = (calls: [string, ...unknown[]][], ...names: string[]) =>
  calls.filter(([name]) => names.some((n) => name.startsWith(`${n}.`)))

/** A map of 3 × 2, a pixel 0.5 µm, a gap at its middle top. */
const MESH = meshOf([10, NaN, 12, 13, 14, 15], [3, 2], [0.5, 0.5])

beforeEach(() => {
  vtk.calls.length = 0
})

describe('a surface', () => {
  it('opens in its container, on its background, its mapper coloured by a colour map', () => {
    const container = document.createElement('div')
    openRelief(container, [0.1, 0.2, 0.3])
    const calls = taken()
    expect(of(calls, 'view')).toEqual([
      ['view.new', { background: [0.1, 0.2, 0.3], listenWindowResize: false }],
      ['view.setContainer', container],
      ['view.resize'],
      ['view.getRenderer'],
      ['view.getRenderWindow'],
    ])
    // The colours are over the colour map's own range, which is the heights'.
    expect(of(calls, 'mapper')).toEqual([
      ['mapper.new', { interpolateScalarsBeforeMapping: true, useLookupTableScalarRange: true }],
      ['mapper.setLookupTable', expect.anything()],
    ])
    expect(of(calls, 'actor')).toEqual([
      ['actor.new'],
      ['actor.setMapper', expect.anything()],
      ['actor.getProperty'],
      ['actor.getProperty'],
    ])
    // Lit some all round, so a steep face keeps its colour.
    expect(of(calls, 'property')).toEqual([
      ['property.setAmbient', AMBIENT],
      ['property.setDiffuse', 1 - AMBIENT],
    ])
    // Nothing drawn until a surface is shown.
    expect(of(calls, 'renderer', 'window')).toEqual([])
  })

  it('draws a mesh, its heights exaggerated towards the camera, the whole in view and tilted', () => {
    const relief = openRelief(document.createElement('div'), [0, 0, 0])
    taken()
    relief.show(MESH, [10, 15], 'grey')
    const calls = taken()
    expect(of(calls, 'points', 'polys')).toEqual([
      ['points.setData', MESH.points, 3],
      ['polys.setData', MESH.polys],
    ])
    expect(of(calls, 'array')).toEqual([['array.new', { name: 'heights', values: MESH.values }]])
    expect(of(calls, 'pointData')).toEqual([['pointData.setScalars', expect.anything()]])
    expect(of(calls, 'mapper')).toEqual([['mapper.setInputData', expect.anything()]])
    // Higher is nearer the camera, which looks along z; exaggerated about the heights' middle.
    expect(of(calls, 'actor')).toEqual([
      ['actor.setOrigin', 0, 0, 12.5],
      ['actor.setScale', 1, 1, -1],
    ])
    expect(of(calls, 'colours')).toEqual([
      ['colours.removeAllPoints'],
      ['colours.addRGBPoint', 10, 0, 0, 0],
      ['colours.addRGBPoint', 15, 1, 1, 1],
    ])
    expect(of(calls, 'renderer', 'camera')).toEqual([
      ['renderer.addActor', expect.anything()],
      ['renderer.getActiveCamera'],
      ['camera.setPosition', 0, 0, -1],
      ['camera.setFocalPoint', 0, 0, 0],
      ['camera.setViewUp', 0, -1, 0],
      // Fitted to its sides, 1 by 0.5 µm, and to its heights where they mostly lie.
      ['renderer.resetCamera', [0, 1, 0, 0.5, 10, 15]],
      // Its lower edge brought nearer: the map isn't turned upside down.
      ['camera.elevation', -TILT],
      ['camera.orthogonalizeViewUp'],
      ['renderer.resetCamera', [0, 1, 0, 0.5, 10, 15]],
      // Nothing cut by the camera's nearest and farthest, the heights far out too.
      ['renderer.resetCameraClippingRange'],
    ])
    expect(calls.at(-1)).toEqual(['window.render'])
  })

  it('is shown whole on a stage narrower than it is tall', () => {
    const container = document.createElement('div')
    const sides = (width: number, height: number) => {
      Object.defineProperty(container, 'clientWidth', { value: width, configurable: true })
      Object.defineProperty(container, 'clientHeight', { value: height, configurable: true })
    }
    sides(300, 600)
    const relief = openRelief(container, [0, 0, 0])
    relief.show(MESH, [10, 15], 'grey')
    // VTK.js fits it to the view's height: the view is widened by the stage's aspect.
    expect(of(taken(), 'camera').at(-1)).toEqual(['camera.zoom', 0.5])
    sides(600, 300)
    relief.reset()
    expect(of(taken(), 'camera').at(-1)).toEqual(['camera.orthogonalizeViewUp'])
    // A stage not yet laid out isn't zoomed to nothing.
    sides(0, 300)
    relief.reset()
    expect(of(taken(), 'camera').at(-1)).toEqual(['camera.orthogonalizeViewUp'])
  })

  it('is fitted to its heights where they mostly lie, as exaggerated', () => {
    const relief = openRelief(document.createElement('div'), [0, 0, 0])
    relief.exaggerate(4)
    relief.show(MESH, [10, 15], 'grey')
    taken()
    relief.reset()
    // 2.5 µm either side of 12.5, 4 times.
    expect(of(taken(), 'renderer').filter(([name]) => name === 'renderer.resetCamera')).toEqual([
      ['renderer.resetCamera', [0, 1, 0, 0.5, 2.5, 22.5]],
      ['renderer.resetCamera', [0, 1, 0, 0.5, 2.5, 22.5]],
    ])
  })

  it('fits the view again to another map shown, its heights as they are, as exaggerated', () => {
    const relief = openRelief(document.createElement('div'), [0, 0, 0])
    relief.show(MESH, [10, 15], 'grey')
    relief.exaggerate(20)
    taken()
    relief.show(MESH, [0, 4], 'hot')
    const calls = taken()
    // Its own heights, 2 µm either side of 2, 20 times; the actor not added twice.
    expect(of(calls, 'renderer').filter(([name]) => name !== 'renderer.getActiveCamera')).toEqual([
      ['renderer.resetCamera', [0, 1, 0, 0.5, -38, 42]],
      ['renderer.resetCamera', [0, 1, 0, 0.5, -38, 42]],
      ['renderer.resetCameraClippingRange'],
    ])
    expect(of(calls, 'actor')).toEqual([
      ['actor.setOrigin', 0, 0, 2],
      ['actor.setScale', 1, 1, -20],
    ])
    expect(of(calls, 'colours')).toEqual([
      ['colours.removeAllPoints'],
      ...colours('hot', [0, 4]).map((stop) => ['colours.addRGBPoint', ...stop]),
    ])
  })

  it('is exaggerated by the actor’s scale, its clipping range fitted, the mesh kept', () => {
    const relief = openRelief(document.createElement('div'), [0, 0, 0])
    relief.show(MESH, [10, 15], 'grey')
    taken()
    relief.exaggerate(7)
    expect(taken()).toEqual([
      ['actor.setScale', 1, 1, -7],
      ['renderer.resetCameraClippingRange'],
      ['window.render'],
    ])
  })

  it('is seen another way over the same range', () => {
    const relief = openRelief(document.createElement('div'), [0, 0, 0])
    relief.show(MESH, [10, 15], 'grey')
    taken()
    relief.see('coolWarm')
    expect(taken()).toEqual([
      ['colours.removeAllPoints'],
      ...colours('coolWarm', [10, 15]).map((stop) => ['colours.addRGBPoint', ...stop]),
      ['window.render'],
    ])
  })

  it('is turned, zoomed, reset, put on another background, fitted and let go', () => {
    const relief = openRelief(document.createElement('div'), [0, 0, 0])
    relief.show(MESH, [10, 15], 'grey')
    taken()
    relief.turn(10, -45)
    expect(taken()).toEqual([
      ['renderer.getActiveCamera'],
      ['camera.azimuth', 10],
      ['camera.elevation', -45],
      ['camera.orthogonalizeViewUp'],
      ['renderer.resetCameraClippingRange'],
      ['window.render'],
    ])
    relief.zoom(1.25)
    expect(taken()).toEqual([
      ['renderer.getActiveCamera'],
      ['camera.zoom', 1.25],
      ['renderer.resetCameraClippingRange'],
      ['window.render'],
    ])
    relief.reset()
    expect(of(taken(), 'camera').map(([name]) => name)).toEqual([
      'camera.setPosition',
      'camera.setFocalPoint',
      'camera.setViewUp',
      'camera.elevation',
      'camera.orthogonalizeViewUp',
    ])
    relief.background([1, 0.5, 0])
    expect(taken()).toEqual([['renderer.setBackground', 1, 0.5, 0], ['window.render']])
    relief.resize()
    expect(taken()).toEqual([['view.resize']])
    relief.close()
    expect(taken().map(([name]) => name)).toEqual([
      'actor.delete',
      'mapper.delete',
      'colours.delete',
      'view.delete',
    ])
  })
})
