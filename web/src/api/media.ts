/**
 * The routes beside the Things' (P4.03a′, ADR-0039): a dataset's thumbnail and files, deep
 * zoom's DZI files and tiles, a volume's metadata, slices and bricks, and the log's files. The
 * server's document leaves them out, so they are typed here by hand, after the server's own
 * code (`tetera-api`'s `media`, `zoom` and `volume`), and `e2e/media.spec.ts` holds each to a
 * real server's answers.
 *
 * Each has its address, for an `<img>` or a link, and a call through the client, within its
 * limits, failing as an `ApiError`: a refusal's message is the server's text.
 */
import type { Api, Limits } from './client'
import { ApiError } from './errors'

/** How samples are shown, in 8 bits: at or below `black` 0, at or above `white` 255, and
 * between, `t^(1/gamma)`. Each left out is the samples' default: black 0, white their most
 * (255, 65,535, or 1 for floats), gamma 1. */
export interface Look {
  black?: number | undefined
  white?: number | undefined
  gamma?: number | undefined
}

/** The type of a volume's samples. */
export type SampleType = 'u8' | 'u16' | 'f32'

/** Along x, y and z. */
export type Triple = [number, number, number]

/** A volume's level: its size in voxels, and how many of the finest level's each spans. */
export interface VolumeLevel {
  size: Triple
  scale: Triple
}

/** A volume, as its metadata gives it. */
export interface VolumeMeta {
  id: string
  /** 1 or 3. */
  channels: number
  sample: SampleType
  /** A voxel's side at the finest level, µm, if it is known. */
  pixel_size_um: number | null
  /** A voxel's depth at the finest level, µm, if it is known. */
  z_step_um: number | null
  /** The finest first. */
  levels: VolumeLevel[]
}

/** A slice: across `axis`, at `at` in the level's voxels, of level `level`, 0 the finest by
 * default; its samples the volume's own with `raw`, otherwise 8 bits through the look. */
export interface Slice extends Look {
  axis: 'x' | 'y' | 'z'
  at: number
  level?: number | undefined
  raw?: boolean | undefined
}

/** A brick: a box of the finest level's voxels, its corner 0 and its sides to the volume's far
 * side by default, served at the finest level that holds it in `voxels` or fewer (256³ by
 * default, 512³ at most); raw, or through the look, as a slice's. */
export interface Brick extends Look {
  x?: number | undefined
  y?: number | undefined
  z?: number | undefined
  w?: number | undefined
  h?: number | undefined
  d?: number | undefined
  voxels?: number | undefined
  raw?: boolean | undefined
}

/** What comes before a slice's or a brick's voxels. */
export interface VoxelsHeader {
  sample: SampleType
  channels: number
  level: number
  /** The voxels' width, height and depth. */
  size: Triple
  /** Where they are in the level. */
  at: Triple
  /** The level's scale against the finest. */
  scale: Triple
  /** A voxel's width, height and depth at the level, µm; 0 where it isn't known. */
  voxelUm: Triple
}

/** A slice's or a brick's voxels, x first, then y, then z, a voxel's channels together. */
export interface Voxels {
  header: VoxelsHeader
  samples: Uint8Array | Uint16Array | Float32Array
}

/** A DZI file: the picture's size, and its tiles'. */
export interface Dzi {
  width: number
  height: number
  tileSize: number
  overlap: number
  /** The tiles' format, as their files' extension: `jpg`. */
  format: string
}

/** The header's length, bytes. */
export const HEADER = 64

/** The header's first four bytes, `TVOL`, read as one big-endian word. */
const MAGIC = 0x54_56_4f_4c

/** The header's version. */
const VERSION = 1

/** The samples' types, by their code in the header. */
const SAMPLES: readonly SampleType[] = ['u8', 'u16', 'f32']

/** A sample's bytes, by its type. */
const BYTES: Record<SampleType, number> = { u8: 1, u16: 2, f32: 4 }

/** One of a path's segments, as it is sent. */
const segment = encodeURIComponent

/** A query of the values given, in their order; none when none is. */
function query(values: Record<string, string | number | boolean | undefined>): string {
  const given = Object.entries(values).filter(([, value]) => value !== undefined)
  const pairs = given.map(([key, value]) => `${key}=${encodeURIComponent(String(value))}`)
  return pairs.length > 0 ? `?${pairs.join('&')}` : ''
}

/** A look's part of a query. */
const looked = ({ black, white, gamma }: Look) => ({ black, white, gamma })

/** Dataset `dataset`'s thumbnail's address: a JPEG. */
export const thumbnailPath = (dataset: string) =>
  `/api/v1/datasets/${segment(dataset)}/thumbnail.jpg`

/** Report `report`'s page (P4.10d): the report made whole, or an extension's Markdown made into
 * a page, served under a policy that runs nothing and fetches nothing. */
export const reportPath = (report: string) => `/api/v1/reports/${segment(report)}`

/** The address of dataset `dataset`'s file `path`, as its files list it, `/`-separated. */
export const filePath = (dataset: string, path: string) =>
  `/api/v1/datasets/${segment(dataset)}/files/${path.split('/').map(segment).join('/')}`

/** A picture deep zoom serves: an artifact's pyramid or image, by its id; an image artifact's
 * labels, each in a colour of its own; or a dataset's frame, from 0. */
export type Picture = string | { labels: string } | { dataset: string; frame: number }

/** Where picture `picture` is served, and its tiles' format. */
function served(picture: Picture): { at: string; format: string } {
  if (typeof picture === 'string') {
    return { at: `/api/v1/zoom/${segment(picture)}/image`, format: 'jpg' }
  }
  return 'labels' in picture
    ? { at: `/api/v1/zoom/${segment(picture.labels)}/labels`, format: 'png' }
    : {
        at: `/api/v1/datasets/${segment(picture.dataset)}/frames/${picture.frame}/image`,
        format: 'jpg',
      }
}

/** Picture `picture`'s DZI file's address. */
export const dziPath = (picture: Picture, look: Look = {}) =>
  `${served(picture).at}.dzi${query(looked(look))}`

/** The address of picture `picture`'s tile `[col, row]` of Deep Zoom's level `level`. */
export function tilePath(
  picture: Picture,
  level: number,
  [col, row]: [number, number],
  look: Look = {},
): string {
  const { at, format } = served(picture)
  return `${at}_files/${level}/${col}_${row}.${format}${query(looked(look))}`
}

/** Volume `volume`'s metadata's address. */
export const metaPath = (volume: string) => `/api/v1/volume/${segment(volume)}/meta`

/** The address of volume `volume`'s slice `slice`. */
export const slicePath = (volume: string, { axis, at, level, raw, ...look }: Slice) =>
  `/api/v1/volume/${segment(volume)}/slice${query({ axis, at, level, raw, ...looked(look) })}`

/** The address of volume `volume`'s brick `brick`. */
export const brickPath = (volume: string, { x, y, z, w, h, d, voxels, raw, ...look }: Brick = {}) =>
  `/api/v1/volume/${segment(volume)}/brick${query({ x, y, z, w, h, d, voxels, raw, ...looked(look) })}`

/** The address of the log's file `name`: `tetera.log`, or a rotated one, `tetera.log.1`. */
export const logFilePath = (name: string) => `/api/v1/logs/files/${segment(name)}`

/** A refusal of an answer that isn't what it says it is. */
const notA = (what: string, why: string) => new ApiError('server', `not ${what}: ${why}`)

/** A DZI file's size and tiles, from its XML: refused unless it has them all. */
export function readDzi(xml: string): Dzi {
  const attribute = (name: string) => new RegExp(`\\b${name}="([^"]*)"`).exec(xml)?.[1]
  const number = (name: string) => {
    const text = attribute(name)
    if (text === undefined || !/^\d+$/.test(text)) throw notA('a DZI file', `no ${name}`)
    return Number(text)
  }
  if (!/<Image\b/.test(xml)) throw notA('a DZI file', 'no Image')
  const format = attribute('Format')
  if (format === undefined || format === '') throw notA('a DZI file', 'no Format')
  return {
    width: number('Width'),
    height: number('Height'),
    tileSize: number('TileSize'),
    overlap: number('Overlap'),
    format,
  }
}

/** A volume's header, from the first 64 of `bytes`, little-endian: refused unless they begin
 * with `TVOL` and version 1, and name a type of samples. */
export function readHeader(bytes: ArrayBuffer): VoxelsHeader {
  if (bytes.byteLength < HEADER) throw notA("a volume's header", 'fewer than 64 bytes')
  const view = new DataView(bytes)
  if (view.getUint32(0) !== MAGIC) throw notA("a volume's header", "it doesn't begin with TVOL")
  const version = view.getUint16(4, true)
  if (version !== VERSION) {
    throw notA("a volume's header", `version ${version}, not ${VERSION}`)
  }
  const code = view.getUint8(6)
  const sample = SAMPLES[code]
  if (sample === undefined) throw notA("a volume's header", `samples of code ${code}`)
  const words = (from: number): Triple =>
    [0, 1, 2].map((k) => view.getUint32(from + 4 * k, true)) as Triple
  const floats = (from: number): Triple =>
    [0, 1, 2].map((k) => view.getFloat32(from + 4 * k, true)) as Triple
  return {
    sample,
    channels: view.getUint8(7),
    level: view.getUint32(8, true),
    size: words(12),
    at: words(24),
    scale: words(36),
    voxelUm: floats(48),
  }
}

/**
 * A slice's or a brick's header and voxels, from its answer: refused unless the voxels are as
 * many as the header says. The samples are a view of the answer's own bytes, read in the
 * computer's order: little-endian, as on every computer a browser runs on.
 */
export function readVoxels(bytes: ArrayBuffer): Voxels {
  const header = readHeader(bytes)
  const [w, h, d] = header.size
  const count = w * h * d * header.channels
  const expected = HEADER + count * BYTES[header.sample]
  if (bytes.byteLength !== expected) {
    throw notA('voxels', `${bytes.byteLength} bytes, where the header says ${expected}`)
  }
  const samples =
    header.sample === 'u8'
      ? new Uint8Array(bytes, HEADER, count)
      : header.sample === 'u16'
        ? new Uint16Array(bytes, HEADER, count)
        : new Float32Array(bytes, HEADER, count)
  return { header, samples }
}

const blob = (response: Response) => response.blob()
const voxels = async (response: Response) => readVoxels(await response.arrayBuffer())

/** Dataset `dataset`'s thumbnail, a JPEG: refused for one that isn't there, or is being
 * written (409). */
export const thumbnail = (api: Api, dataset: string, limits?: Limits) =>
  api.get(thumbnailPath(dataset), blob, limits)

/** Dataset `dataset`'s file `path`, as its files list it, or one in an OME-Zarr folder they
 * list: refused for any other, or a folder. */
export const datasetFile = (api: Api, dataset: string, path: string, limits?: Limits) =>
  api.get(filePath(dataset, path), blob, limits)

/** Picture `picture`'s DZI file: refused for what isn't a finished one, or a look that
 * isn't one (400). */
export const dzi = (api: Api, picture: Picture, look?: Look, limits?: Limits) =>
  api.get(dziPath(picture, look), async (response) => readDzi(await response.text()), limits)

/** Picture `picture`'s tile `[col, row]` of Deep Zoom's level `level`, a JPEG, or labels' a PNG:
 * refused past the picture's edge. */
export const tile = (
  api: Api,
  picture: Picture,
  level: number,
  at: [number, number],
  look?: Look,
  limits?: Limits,
) => api.get(tilePath(picture, level, at, look), blob, limits)

/** Volume `volume`'s metadata: refused for what isn't a finished volume. */
export const volumeMeta = (api: Api, volume: string, limits?: Limits) =>
  api.get(metaPath(volume), (response) => response.json() as Promise<VolumeMeta>, limits)

/** Volume `volume`'s slice `slice`: refused (400) for one that isn't in the volume. */
export const slice = (api: Api, volume: string, asked: Slice, limits?: Limits) =>
  api.get(slicePath(volume, asked), voxels, limits)

/** Volume `volume`'s brick `brick`, cut at the volume's edge: refused (400) for one that isn't
 * in it. */
export const brick = (api: Api, volume: string, asked?: Brick, limits?: Limits) =>
  api.get(brickPath(volume, asked), voxels, limits)

/** The log's file `name`, JSON lines, as text: refused for a name the log hasn't. */
export const logFile = (api: Api, name: string, limits?: Limits) =>
  api.get(logFilePath(name), (response) => response.text(), limits)
