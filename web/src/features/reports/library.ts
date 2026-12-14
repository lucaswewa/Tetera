// The templates as the server has them (P4.10d‴), read every few seconds while the page is shown,
// as the recipes are (P4.09a′): one saved elsewhere comes into the list. And a block's form, read
// from the `reports` Thing's own schema of a block, as an extension's parameters are (P4.07c).
import { computed } from 'vue'
import { useProperty, useThings } from '../../api/live'
import type { components } from '../../api/schema'
import type { ThingDescription } from '../../api/things'
import { read, type Field, type Schema } from '../../ui/schema/schema'

/** A template as the library lists it. */
export type Listed = components['schemas']['reports_templates_value'][number]

/** A block's form: one of a few, told apart by its kind. */
export type BlockField = Field & { kind: 'variants' }

/** How often the templates are read, ms. */
export const EVERY = 5_000

/** The server's templates, Tetera's own first; undefined until read. */
export function useTemplates() {
  const { state } = useProperty('reports', 'templates', EVERY)
  return computed(() => state.value?.value as Listed[] | undefined)
}

/** What `value` holds at `path`, through objects. */
function at(value: unknown, path: readonly string[]): unknown {
  return path.reduce<unknown>(
    (now, key) =>
      typeof now === 'object' && now !== null ? (now as Record<string, unknown>)[key] : undefined,
    value,
  )
}

/** A block's form, from the schema of `save_template`'s input in the `reports` Thing's
 * description: none if it hasn't one, or it isn't one of a few. */
export function blockField(reports: ThingDescription | undefined): BlockField | undefined {
  const PATH = ['input', 'properties', 'template', 'properties', 'blocks', 'items']
  const schema = at(reports?.actions?.save_template, PATH)
  if (typeof schema !== 'object' || schema === null) return undefined
  const field = read(schema as Schema)
  return field.kind === 'variants' ? field : undefined
}

/** A block's form, once the Things' descriptions are read. */
export function useBlockField() {
  const things = useThings()
  void things.load().catch(() => undefined)
  return computed(() => blockField(things.described?.reports))
}
