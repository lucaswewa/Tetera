// A depth map's surface on the page (P4.10c″, ADR-0042): its mesh, built by `surface.ts`, drawn by
// VTK.js on WebGL2 in the volume's chunk, coloured by its heights through a preset's colours over
// where they mostly lie. Its heights are exaggerated by the actor's scale, about their middle, so
// the mesh isn't built again and the surface stays where it is; and drawn towards the camera,
// which looks along z as the volume's does, x to the right and y down, so that the map isn't
// mirrored. The view is fitted to the map's sides and to where its heights mostly lie, so a few
// far out don't make the rest small. Turned and zoomed as the volume is, and tilted a little to
// begin with, so its relief is seen.
import '@kitware/vtk.js/Rendering/Profiles/Geometry'
import vtkDataArray from '@kitware/vtk.js/Common/Core/DataArray'
import vtkPolyData from '@kitware/vtk.js/Common/DataModel/PolyData'
import vtkActor from '@kitware/vtk.js/Rendering/Core/Actor'
import vtkColorTransferFunction from '@kitware/vtk.js/Rendering/Core/ColorTransferFunction'
import vtkMapper from '@kitware/vtk.js/Rendering/Core/Mapper'
import vtkGenericRenderWindow from '@kitware/vtk.js/Rendering/Misc/GenericRenderWindow'
import { colours, type Preset } from './presets'
import type { Rgb } from './render'
import type { Mesh } from './surface'

/** How far the camera is tilted from straight above, to begin with, degrees. */
export const TILT = 35

/** The share of a surface's light that comes from all round, not from the camera. */
export const AMBIENT = 0.3

/** A surface drawn in a container of the page. */
export interface Relief {
  /** Draws `mesh`, coloured over `range`, where its heights mostly lie, by `preset`: in view the
   * first time. */
  show(mesh: Mesh, range: readonly [number, number], preset: Preset): void
  /** Colours it by `preset`. */
  see(preset: Preset): void
  /** Exaggerates its heights `factor` times. */
  exaggerate(factor: number): void
  /** Turns the camera about it: across, then up, in degrees. */
  turn(across: number, up: number): void
  /** Brings the camera nearer, by `factor`, or farther, under 1. */
  zoom(factor: number): void
  /** Shows the whole surface again, tilted a little from above. */
  reset(): void
  /** Draws behind it in `rgb`. */
  background(rgb: Rgb): void
  /** Fits the drawing to its container, after it changed size. */
  resize(): void
  /** Lets go of the drawing and its WebGL context. */
  close(): void
}

/** A surface in `container`, drawn on `background`. */
export function openRelief(container: HTMLElement, background: Rgb): Relief {
  const view = vtkGenericRenderWindow.newInstance({
    background: [...background],
    listenWindowResize: false,
  })
  view.setContainer(container)
  view.resize()
  const renderer = view.getRenderer()
  const drawn = view.getRenderWindow()
  const colourMap = vtkColorTransferFunction.newInstance()
  const mapper = vtkMapper.newInstance({
    interpolateScalarsBeforeMapping: true,
    useLookupTableScalarRange: true,
  })
  mapper.setLookupTable(colourMap)
  const actor = vtkActor.newInstance()
  actor.setMapper(mapper)
  // Lit by the camera's light, and by some all round: a face steep to the camera, as a gap's edge
  // is, keeps its colour.
  actor.getProperty().setAmbient(AMBIENT)
  actor.getProperty().setDiffuse(1 - AMBIENT)
  let range: readonly [number, number] = [0, 1]
  /** The map's far corner, µm: its near one is at 0. */
  let corner: readonly [number, number] = [0, 0]
  let shown = false
  /** The heights' exaggeration: drawn towards the camera, which is at the map's lower side. */
  let factor = 1

  const see = (preset: Preset) => {
    colourMap.removeAllPoints()
    for (const [value, r, g, b] of colours(preset, range)) colourMap.addRGBPoint(value, r, g, b)
    drawn.render()
  }
  /** What the view is fitted to: the map's sides, and its heights where they mostly lie, as they
   * are drawn, exaggerated about their middle. */
  const fitted = (): [number, number, number, number, number, number] => {
    const [middle, half] = [(range[0] + range[1]) / 2, ((range[1] - range[0]) / 2) * factor]
    return [0, corner[0], 0, corner[1], middle - half, middle + half]
  }
  const reset = () => {
    const camera = renderer.getActiveCamera()
    // As the volume's camera: x to the right and y down; then tilted, the map's lower edge nearer.
    camera.setPosition(0, 0, -1)
    camera.setFocalPoint(0, 0, 0)
    camera.setViewUp(0, -1, 0)
    renderer.resetCamera(fitted())
    camera.elevation(-TILT)
    camera.orthogonalizeViewUp()
    renderer.resetCamera(fitted())
    // VTK.js fits the box to the view's height alone: a stage narrower than it is tall would cut
    // its sides off, so the view is widened by as much.
    const { clientWidth: width, clientHeight: height } = container
    if (width > 0 && width < height) camera.zoom(width / height)
    // Nothing of it, nor of the heights far out, cut by the camera's nearest and farthest.
    renderer.resetCameraClippingRange()
    drawn.render()
  }

  return {
    show(mesh, next, preset) {
      const surface = vtkPolyData.newInstance()
      surface.getPoints().setData(mesh.points, 3)
      surface.getPolys().setData(mesh.polys)
      const values = vtkDataArray.newInstance({ name: 'heights', values: mesh.values })
      surface.getPointData().setScalars(values)
      mapper.setInputData(surface)
      range = next
      const last = mesh.points.length - 3
      corner = [mesh.points[last]!, mesh.points[last + 1]!]
      actor.setOrigin(0, 0, (range[0] + range[1]) / 2)
      actor.setScale(1, 1, -factor)
      see(preset)
      if (!shown) {
        renderer.addActor(actor)
        shown = true
      }
      // Each map in view from its own heights: a depth map's near 1,000 µm, its confidence's from
      // 0 to 1, would be out of the other's view.
      reset()
    },
    see,
    exaggerate(next) {
      factor = next
      actor.setScale(1, 1, -factor)
      renderer.resetCameraClippingRange()
      drawn.render()
    },
    turn(across, up) {
      const camera = renderer.getActiveCamera()
      camera.azimuth(across)
      camera.elevation(up)
      camera.orthogonalizeViewUp()
      renderer.resetCameraClippingRange()
      drawn.render()
    },
    zoom(next) {
      renderer.getActiveCamera().zoom(next)
      renderer.resetCameraClippingRange()
      drawn.render()
    },
    reset,
    background(rgb) {
      renderer.setBackground(rgb[0], rgb[1], rgb[2])
      drawn.render()
    },
    resize() {
      view.resize()
    },
    close() {
      actor.delete()
      mapper.delete()
      colourMap.delete()
      view.delete()
    },
  }
}
