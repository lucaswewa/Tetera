// Recipes as the units edit them (P4.09a): the stock nodes' ports, as the server's catalogue gave
// them at P4.09a (`cargo run -p tetera-pipeline --example recipe -- --catalogue`), and four of
// their parameters' schemas as it gave them (P4.09a″, `parameters.json`): the crop's, required
// integers; JPEG's, an optional integer; demosaicking's, a choice; and the statistics', none. The
// rest take any parameters. And Tetera's own recipes, read from the files the server ships.
import type { Catalogue, Entry } from '../src/features/recipes/ports'
import type { PortType, Recipe } from '../src/features/recipes/recipe'
import PARAMETERS from './parameters.json'

type Port = [name: string, type: PortType, follows?: string]

const RAW: PortType = { kind: 'raw' }
const image = (channels?: number, sample?: 'u8' | 'u16' | 'f32'): PortType => ({
  kind: 'image',
  ...(channels === undefined ? {} : { channels }),
  ...(sample === undefined ? {} : { sample }),
})

/** Node `id`'s entry, version 1 unless said, taking `inputs` and giving `outputs`. */
export function entry(id: string, inputs: Port[], outputs: Port[], version = 1): Entry {
  const port = ([name, type, follows]: Port) => ({
    name,
    type,
    summary: name,
    ...(follows === undefined ? {} : { follows }),
  })
  return {
    id,
    version,
    summary: id,
    inputs: inputs.map(port),
    outputs: outputs.map(port),
    parameters: (PARAMETERS as Record<string, object>)[id] ?? {},
    backends: { cpu: true, cuda: false },
    fusable: false,
    stateful: false,
  }
}

export const STOCK_CATALOGUE: Catalogue = [
  entry(
    'tetera.bayer_split',
    [['raw', RAW]],
    ['red', 'green_on_red', 'green_on_blue', 'blue'].map((n): Port => [n, image(1, 'u16')]),
  ),
  entry(
    'tetera.bilateral',
    [['image', image(undefined, 'u16')]],
    [['image', image(undefined, 'u16'), 'image']],
  ),
  entry('tetera.bin', [['raw', RAW]], [['raw', RAW]]),
  entry('tetera.colour', [['image', image(3, 'u16')]], [['image', image(3, 'u8')]]),
  entry('tetera.crop', [['image', image()]], [['image', image(), 'image']]),
  entry(
    'tetera.dark',
    [
      ['raw', RAW],
      ['dark', RAW],
    ],
    [['raw', RAW]],
  ),
  entry('tetera.demosaic', [['raw', RAW]], [['image', image(3, 'u16')]]),
  entry(
    'tetera.display',
    [['image', image(undefined, 'u16')]],
    [['image', image(undefined, 'u8'), 'image']],
  ),
  entry(
    'tetera.flat',
    [
      ['raw', RAW],
      ['flat', RAW],
    ],
    [['raw', RAW]],
  ),
  entry(
    'tetera.jpeg',
    [['image', image(undefined, 'u8')]],
    [['jpeg', { kind: 'encoded', format: 'jpeg' }]],
  ),
  entry(
    'tetera.resize',
    [['image', image(undefined, 'u16')]],
    [['image', image(undefined, 'u16'), 'image']],
  ),
  entry('tetera.richardson_lucy', [['image', image(1)]], [['image', image(1, 'f32')]]),
  entry('tetera.statistics', [['image', image()]], [['table', { kind: 'table' }]]),
  entry('tetera.superpixel', [['raw', RAW]], [['image', image(3, 'u16')]]),
  entry('tetera.temporal_mean', [['raw', RAW]], [['raw', RAW]]),
]

/** Tetera's own recipes, by their files' names, as the server gives them: each step's
 * parameters and inputs there, if empty. */
export const STOCK_RECIPES: Record<string, Recipe> = Object.fromEntries(
  Object.entries(
    import.meta.glob<Recipe>('../../crates/tetera-pipeline/recipes/*.json', {
      eager: true,
      import: 'default',
    }),
  )
    .filter(([path]) => !path.endsWith('/broken.json'))
    .map(([path, recipe]) => [
      path.slice(path.lastIndexOf('/') + 1, -'.json'.length),
      {
        ...recipe,
        nodes: recipe.nodes.map((step) => Object.assign({ params: {}, inputs: {} }, step)),
      },
    ]),
)

/** A recipe from its parts, its summary and inputs empty unless given. */
export const recipeOf = (given: Partial<Recipe> & Pick<Recipe, 'nodes' | 'outputs'>): Recipe => ({
  name: 'r',
  inputs: {},
  ...given,
})
