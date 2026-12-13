// What the viewer can show of a dataset (P4.08b″): one of its frames, with what came of that frame
// to lie over it, pictures and outlines (P4.10b); or an artifact that is a picture, by itself. No
// Vue in it.
import type { Picture } from '../../api/media'
import type { components } from '../../api/schema'

type Schemas = components['schemas']
export type Artifact = Schemas['datasets_artifacts_output'][number]
/** A result of a dataset, with what was made in making it. */
export type Result = Schemas['pipeline_results_output'][number] & { artifacts: Artifact[] }

/** What of an image artifact the viewer needs: the server says all of it, typed as anything. */
interface About {
  channels?: number
  sample?: string
  pixel_size_um?: number | null
}

/** A picture to lie over a frame. */
export interface Pictured {
  /** What it is of every frame, so that it stays chosen from one frame to the next. */
  readonly id: string
  readonly name: string
  readonly kind: 'result' | 'labels' | 'image'
  readonly picture: Picture
}

/** Shapes a node found in a frame, to lie over it as outlines (P4.10b): an annotations artifact,
 * read from its file. */
export interface Outlined {
  /** What it is of every frame, as a picture's. */
  readonly id: string
  readonly name: string
  readonly kind: 'outlines'
  /** The artifact's own id. */
  readonly artifact: string
  /** The dataset it is kept with, and its file's path there. */
  readonly dataset: string
  readonly path: string
}

/** What can lie over a frame. */
export type Offered = Pictured | Outlined

/** What made the shapes drawn on a frame by hand, which the workspace keeps (P4.10a″): they are
 * drawn by the shapes' own tools, so not offered. */
const USER = 'user'

/** Whether `artifact` can be looked at: an image or a pyramid. */
export const isPicture = ({ info }: Artifact) => info.kind === 'image' || info.kind === 'pyramid'

/** Whether `artifact` is an image of one whole number a pixel, as labels and masks are, each of
 * which is shown in a colour of its own: as a grey picture, nuclei 1 to 300 would be black. */
export function isLabels({ info }: Artifact): boolean {
  const { channels, sample } = info.about as About
  return info.kind === 'image' && channels === 1 && sample !== 'f32'
}

/** How `artifact` is shown. */
export const pictureOf = (artifact: Artifact): Picture =>
  isLabels(artifact) ? { labels: artifact.info.id } : artifact.info.id

/** A pixel's side in `artifact`, µm, if it is known. */
export const pixelOf = ({ info }: Artifact) => (info.about as About).pixel_size_um ?? undefined

/** The tables made of frame `frame`, from 0, by the dataset's own recipe or by a result's (P4.10a″). */
export function tablesOf(frame: number, own: readonly Artifact[], results: readonly Result[]) {
  return [...own, ...results.flatMap(({ artifacts }) => artifacts)]
    .filter(({ info }) => info.frame === frame && info.kind === 'table')
    .map(({ info }) => ({ id: info.id, name: info.name }))
}

/** What lies over frame `frame`, from 0: the same frame of each of its results, then each picture
 * made of it, by the dataset's own recipe or by a result's, then the outlines found in it. */
export function over(frame: number, own: readonly Artifact[], results: readonly Result[]) {
  const frames = results
    .filter(({ dataset }) => frame < dataset.frames)
    .map(({ dataset }): Offered => {
      const { id, name } = dataset
      return { id, name, kind: 'result', picture: { dataset: id, frame } }
    })
  const of = [...own, ...results.flatMap(({ artifacts }) => artifacts)].filter(
    ({ info }) => info.frame === frame,
  )
  const made = of.filter(isPicture).map((one): Offered => {
    const { dataset, maker, name } = one.info
    return {
      id: `${dataset}/${maker.id}/${name}`,
      name,
      kind: isLabels(one) ? 'labels' : 'image',
      picture: pictureOf(one),
    }
  })
  const outlined = of
    .filter(({ info }) => info.kind === 'annotations' && info.maker.id !== USER)
    .flatMap(({ info }): Offered[] => {
      const file = info.files.find(({ kind }) => kind === 'annotations')
      if (file === undefined) return []
      const { id, dataset, maker, name } = info
      const key = `${dataset}/${maker.id}/${name}`
      return [{ id: key, name, kind: 'outlines', artifact: id, dataset, path: file.path }]
    })
  return [...frames, ...made, ...outlined]
}
