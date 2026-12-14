// A volume in 3D on the page (P4.10c, ADR-0042): VTK.js, wrapped, in a chunk of its own that the
// page loads when it first opens a volume. Only `features/volume/` imports VTK.js
// (`eslint/layers.js`). The volume is ray-cast on WebGL2 through a colour map and an opacity ramp
// over its samples' range; a volume in colour keeps its own colours, its ramp over each voxel's
// darkness. The ramp's opacity holds over a tenth of the volume's thinnest side. Its camera is
// turned and zoomed by the pointer, or by `turn` and `zoom`, and `reset` shows the whole again.
// A box clips it (P4.10c′): a plane for each side moved in, kept as the volume is read again.
import '@kitware/vtk.js/Rendering/Profiles/Volume'
import vtkDataArray from '@kitware/vtk.js/Common/Core/DataArray'
import vtkImageData from '@kitware/vtk.js/Common/DataModel/ImageData'
import vtkPlane from '@kitware/vtk.js/Common/DataModel/Plane'
import vtkPiecewiseFunction from '@kitware/vtk.js/Common/DataModel/PiecewiseFunction'
import vtkColorTransferFunction from '@kitware/vtk.js/Rendering/Core/ColorTransferFunction'
import vtkVolume from '@kitware/vtk.js/Rendering/Core/Volume'
import vtkVolumeMapper from '@kitware/vtk.js/Rendering/Core/VolumeMapper'
import vtkGenericRenderWindow from '@kitware/vtk.js/Rendering/Misc/GenericRenderWindow'
import type { Triple, Voxels } from '../../api/media'
import { colours, rangeOf, ramp, withDarkness, type Seen } from './presets'
import { planesOf, WHOLE, type Box } from './slices'

/** A colour: red, green and blue, from 0 to 1. */
export type Rgb = readonly [number, number, number]

/** A volume drawn in a container of the page. */
export interface Scene {
  /** Draws `voxels`, seen as `seen`: the whole of it in view the first time. */
  show(voxels: Voxels, seen: Seen): void
  /** Sees the volume as `seen`. */
  see(seen: Seen): void
  /** Turns the camera about the volume: across, then up, in degrees. */
  turn(across: number, up: number): void
  /** Brings the camera nearer, by `factor`, or farther, under 1. */
  zoom(factor: number): void
  /** Shows the whole volume again, from in front. */
  reset(): void
  /** Clips the volume to `box`, and keeps it clipped as it is shown again. */
  clip(box: Box): void
  /** Draws behind the volume in `rgb`. */
  background(rgb: Rgb): void
  /** Fits the drawing to its container, after it changed size. */
  resize(): void
  /** Lets go of the drawing and its WebGL context. */
  close(): void
}

/** A voxel's side, µm, along each axis, as the header gives it: 1 where it isn't known. */
export const spacingOf = (voxelUm: Triple): Triple =>
  voxelUm.map((um) => (um > 0 ? um : 1)) as Triple

/** How far through the volume the ramp's opacity holds, µm: a tenth of its thinnest side, so that
 * a thin volume isn't dense throughout, nor a thick one clear. */
export const unitOf = (size: Triple, spacing: Triple): number =>
  Math.min(...size.map((n, k) => n * spacing[k]!)) / 10

/** The samples along a ray, µm apart: half the finest voxel's side, so that none is passed over. */
export const stepOf = (spacing: Triple): number => Math.min(...spacing) / 2

/** The most samples a ray takes through the volume: its diagonal, `step` apart. VTK.js takes that
 * many whatever its maximum, and warns at each frame drawn when they are more than it: so its
 * maximum is this, and never less than its own 1,000. */
export const samplesOf = (size: Triple, spacing: Triple, step: number): number =>
  Math.max(1000, Math.ceil(Math.hypot(...size.map((n, k) => n * spacing[k]!)) / step))

/** A scene in `container`, drawn on `background`. */
export function openScene(container: HTMLElement, background: Rgb): Scene {
  const view = vtkGenericRenderWindow.newInstance({
    background: [...background],
    listenWindowResize: false,
  })
  view.setContainer(container)
  view.resize()
  const renderer = view.getRenderer()
  const drawn = view.getRenderWindow()
  const mapper = vtkVolumeMapper.newInstance()
  const volume = vtkVolume.newInstance()
  volume.setMapper(mapper)
  const colourMap = vtkColorTransferFunction.newInstance()
  const opacity = vtkPiecewiseFunction.newInstance()
  const property = volume.getProperty()
  property.setRGBTransferFunction(0, colourMap)
  property.setScalarOpacity(0, opacity)
  property.setInterpolationTypeToLinear()
  /** The samples' range, what the colour map and the ramp span; and whether in colour. */
  let range: [number, number] = [0, 1]
  let colour = false
  let shown = false
  let box: Box = WHOLE
  let image: ReturnType<typeof vtkImageData.newInstance> | undefined

  /** The box's planes, across the volume as it is now. */
  const cut = () => {
    mapper.removeAllClippingPlanes()
    if (image === undefined) return
    for (const { origin, normal } of planesOf(box, image.getBounds())) {
      mapper.addClippingPlane(vtkPlane.newInstance({ origin: [...origin], normal: [...normal] }))
    }
  }

  const see = (seen: Seen) => {
    opacity.removeAllPoints()
    for (const [value, alpha] of ramp(seen, range)) opacity.addPoint(value, alpha)
    colourMap.removeAllPoints()
    // A colour volume's own colours are scaled by the map's range: grey over 0 to 255 keeps them.
    for (const [value, r, g, b] of colours(colour ? 'grey' : seen.preset, range)) {
      colourMap.addRGBPoint(value, r, g, b)
    }
    drawn.render()
  }
  const reset = () => {
    const camera = renderer.getActiveCamera()
    // Along z from the first plane's side: x to the right and y down, as the viewer shows a frame.
    // From the other side, y down puts x to the left, the frame mirrored, as P4.10c had it.
    camera.setPosition(0, 0, -1)
    camera.setFocalPoint(0, 0, 0)
    camera.setViewUp(0, -1, 0)
    renderer.resetCamera()
    drawn.render()
  }

  return {
    show(voxels, seen) {
      const { size, voxelUm, channels } = voxels.header
      const spacing = spacingOf(voxelUm)
      colour = channels === 3
      const values = colour ? withDarkness(voxels.samples as Uint8Array) : voxels.samples
      const scalars = vtkDataArray.newInstance({
        name: 'voxels',
        numberOfComponents: colour ? 4 : 1,
        values,
      })
      image = vtkImageData.newInstance()
      image.setDimensions(size[0], size[1], size[2])
      image.setSpacing([...spacing])
      image.getPointData().setScalars(scalars)
      range = colour ? [0, 255] : rangeOf(voxels.samples)
      // A colour volume's four are one colour, not four volumes.
      property.setIndependentComponents(!colour)
      property.setScalarOpacityUnitDistance(0, unitOf(size, spacing))
      const step = stepOf(spacing)
      mapper.setSampleDistance(step)
      mapper.setMaximumSamplesPerRay(samplesOf(size, spacing, step))
      mapper.setInputData(image)
      cut()
      if (!shown) {
        renderer.addVolume(volume)
        shown = true
        reset()
      }
      see(seen)
    },
    see,
    turn(across, up) {
      const camera = renderer.getActiveCamera()
      camera.azimuth(across)
      camera.elevation(up)
      camera.orthogonalizeViewUp()
      renderer.resetCameraClippingRange()
      drawn.render()
    },
    zoom(factor) {
      renderer.getActiveCamera().zoom(factor)
      renderer.resetCameraClippingRange()
      drawn.render()
    },
    reset,
    clip(next) {
      box = next
      cut()
      drawn.render()
    },
    background(rgb) {
      renderer.setBackground(rgb[0], rgb[1], rgb[2])
      drawn.render()
    },
    resize() {
      view.resize()
    },
    close() {
      volume.delete()
      mapper.delete()
      colourMap.delete()
      opacity.delete()
      view.delete()
    },
  }
}
