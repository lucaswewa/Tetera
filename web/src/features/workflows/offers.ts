/**
 * What the extensions offer the Scan tab (P4.07c′): each workflow in the catalogue, and each panel
 * made for the tab, as one thing to fill in and press. Pure: what the server gave, read.
 */
import type { components } from '../../api/schema'
import { read, type Field, type Json, type Schema } from '../../ui/schema/schema'

export type Workflow = components['schemas']['workflows_catalogue_value'][number]
export type Panel = components['schemas']['extensions_panels_value'][number]

/** A button of an offer's: what it asks the server for. */
export interface Press {
  readonly id: string
  /** What is on it: *Run* if it has nothing of its own. */
  readonly label: string | undefined
  /** Whether it runs on a dataset, which is asked for. */
  readonly onDataset: boolean
  readonly path: '/workflows/run' | '/extensions/act'
  readonly body: (values: Json, dataset: string) => Record<string, unknown>
}

export interface Offer {
  /** Its own among all that is offered, and from one start of the server to the next. */
  readonly key: string
  readonly name: string
  readonly summary: string
  readonly extension: { readonly id: string; readonly version: string }
  readonly form: Field
  readonly presses: readonly Press[]
  /** The name its jobs have, if they can be told by it: a panel's are named for what it runs. */
  readonly job: string | undefined
}

const formOf = (schema: unknown) =>
  read(typeof schema === 'object' && schema !== null ? (schema as Schema) : {})

const workflow = ({ id, summary, parameters, extension }: Workflow): Offer => ({
  key: `workflow ${id}`,
  name: id,
  summary,
  extension,
  form: formOf(parameters),
  presses: [
    {
      id: 'run',
      label: undefined,
      onDataset: false,
      path: '/workflows/run',
      body: (parameters) => ({ workflow: id, parameters }),
    },
  ],
  job: `workflow ${id}`,
})

const panel = ({ id, title, summary, extension, form, actions }: Panel): Offer => ({
  key: `panel ${extension.id} ${id}`,
  name: title,
  summary,
  extension,
  form: formOf(form),
  presses: actions.map((action) => {
    const onDataset = typeof action.node === 'string'
    return {
      id: action.id,
      label: action.label,
      onDataset,
      path: '/extensions/act',
      body: (values, dataset) => ({
        extension: extension.id,
        panel: id,
        action: action.id,
        values,
        // A workflow takes none, and is refused with one.
        ...(onDataset ? { dataset } : {}),
      }),
    }
  }),
  job: undefined,
})

/** All that is offered: the panels made for this tab, then the workflows by name. */
export const offersOf = (workflows: readonly Workflow[], panels: readonly Panel[]): Offer[] => [
  ...panels.filter((one) => one.tab === 'scan').map(panel),
  ...workflows.map(workflow).sort((a, b) => a.name.localeCompare(b.name)),
]
