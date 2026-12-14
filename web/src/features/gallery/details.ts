// What a dataset's details say, in plain values (P4.08a″): a number and a time in its frames' clock
// as figures, and a JSON value as a reader takes it in. No Vue in it.
import type { components } from '../../api/schema'

type Schemas = components['schemas']
export type Details = Schemas['datasets_get_output']
export type Frame = Schemas['datasets_frames_output'][number]
export type Artifact = Schemas['datasets_artifacts_output'][number]
export type Result = Schemas['pipeline_results_output'][number]
export type Provenance = Result['provenance']

/** Whether artifact `info` is a map of one number a pixel, as a depth map is (P4.10c″): an image of
 * one channel of 32-bit floats, seen as a surface. */
export function isMap(info: Artifact['info']): boolean {
  const { channels, sample } = (info.about ?? {}) as { channels?: number; sample?: string }
  return info.kind === 'image' && channels === 1 && sample === 'f32'
}

/** How many frames a page shows. */
export const PAGE = 50

/** `value` to at most seven figures, as a position in µm or a size needs: without the binary
 * fraction's tail. */
export const figures = (value: number) => String(Number(value.toPrecision(7)))

/** Seconds from the frame that began at `first` to that at `at`, both ns. */
export const since = (first: number, at: number) => ((at - first) / 1e9).toFixed(3)

/** A JSON value as it is shown: a group of named ones, or text. */
export type Shown = { group: [name: string, value: Shown][] } | { text: string }

/** `value` as it is shown: an object's parts by name, those with nothing in them left out; a list
 * of plain values on one line, and any other as its JSON. */
export function shown(value: unknown): Shown {
  if (typeof value === 'number') return { text: figures(value) }
  if (typeof value === 'string') return { text: value }
  if (Array.isArray(value)) {
    const plain = value.every((one) => typeof one !== 'object' || one === null)
    return {
      text: plain
        ? value.map((one) => (typeof one === 'number' ? figures(one) : String(one))).join(', ')
        : JSON.stringify(value),
    }
  }
  if (typeof value !== 'object' || value === null) return { text: String(value) }
  const group = Object.entries(value)
    .filter(([, part]) => part !== null && part !== undefined)
    .map(([name, part]): [string, Shown] => [name.replaceAll('_', ' '), shown(part)])
    .filter(([, part]) => !('group' in part) || part.group.length > 0)
  return { group }
}
