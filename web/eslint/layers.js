// The app's layers (ADR-0035): which folder of `src/` may import which, and which packages
// only one layer may use. An ESLint plugin of the app's own, with one rule, `tetera/layers`.

import path from 'node:path'

/**
 * What each layer may import from the app, by layer. `features` means the importing
 * feature's own folder only: one feature never imports another.
 * @type {Record<string, string[]>}
 */
export const MAY_IMPORT = {
  ui: ['ui'],
  api: ['api'],
  host: ['host'],
  features: ['ui', 'api', 'host', 'features'],
  app: ['ui', 'api', 'host', 'features', 'app'],
  // `src/main.ts`, which starts the app.
  root: ['ui', 'api', 'host', 'features', 'app', 'root'],
}

/**
 * Packages only one layer may import, by package.
 * @type {Record<string, string>}
 */
export const ONLY_IN = {
  'reka-ui': 'ui',
}

/**
 * Packages only one file may import, by package: the file, from `src/`, that wraps it.
 * @type {Record<string, string>}
 */
export const ONLY_FILE = {
  openseadragon: 'features/viewer/deepZoom.ts',
}

/**
 * Packages only one folder may import, by package: the folder, from `src/`, that wraps it (P4.10c).
 * @type {Record<string, string>}
 */
export const ONLY_FOLDER = {
  '@kitware/vtk.js': 'features/volume',
}

/**
 * The layer a file of `src/` is in, and for a feature its name; undefined outside `src/`.
 * @param {string} file an absolute path
 * @param {string} src the absolute path of `src/`
 * @returns {{ layer: string, feature?: string } | undefined}
 */
export function layerOf(file, src) {
  const rel = path.relative(src, file)
  if (rel.startsWith('..') || path.isAbsolute(rel)) return undefined
  const parts = rel.split(path.sep)
  if (parts.length === 1) return { layer: 'root' }
  const [layer, feature] = parts
  if (layer === undefined || !(layer in MAY_IMPORT)) return undefined
  return layer === 'features' && parts.length > 2 ? { layer, feature } : { layer }
}

/**
 * Why `from` may not import `spec`, or undefined if it may.
 * @param {string} from the importing file, absolute
 * @param {string} spec what it imports, as written
 * @param {string} src the absolute path of `src/`
 * @returns {string | undefined}
 */
export function refusal(from, spec, src) {
  const here = layerOf(from, src)
  if (here === undefined) return undefined
  let target
  if (spec.startsWith('.')) target = path.resolve(path.dirname(from), spec)
  else if (spec.startsWith('@/')) target = path.join(src, spec.slice(2))
  else {
    const name = spec.startsWith('@') ? spec.split('/').slice(0, 2).join('/') : spec.split('/')[0]
    const only = name === undefined ? undefined : ONLY_IN[name]
    if (only !== undefined && only !== here.layer) return `only \`${only}/\` may import \`${name}\``
    const file = name === undefined ? undefined : ONLY_FILE[name]
    const relative = path.relative(src, from).split(path.sep).join('/')
    if (file !== undefined && relative !== file) return `only \`${file}\` may import \`${name}\``
    const folder = name === undefined ? undefined : ONLY_FOLDER[name]
    return folder !== undefined && !relative.startsWith(`${folder}/`)
      ? `only \`${folder}/\` may import \`${name}\``
      : undefined
  }
  const there = layerOf(target, src)
  if (there === undefined) return undefined
  if (!(MAY_IMPORT[here.layer] ?? []).includes(there.layer)) {
    return `\`${here.layer}/\` may not import from \`${there.layer}/\``
  }
  if (here.layer === 'features' && there.layer === 'features' && here.feature !== there.feature) {
    return `a feature may not import another: \`${here.feature}\` imports \`${there.feature}\``
  }
  return undefined
}

/** @type {import('eslint').Rule.RuleModule} */
const rule = {
  meta: {
    type: 'problem',
    docs: { description: "The app's layers: which folder of `src/` may import which" },
    schema: [{ type: 'object', properties: { src: { type: 'string' } }, required: ['src'] }],
  },
  create(context) {
    const { src } = context.options[0]
    /** @param {import('estree').Node & { source?: unknown }} node */
    const check = (node) => {
      const source = /** @type {{ type?: string, value?: unknown } | null | undefined} */ (
        node.source
      )
      if (source?.type !== 'Literal' || typeof source.value !== 'string') return
      const why = refusal(context.filename, source.value, src)
      if (why !== undefined) context.report({ node, message: `Layers (ADR-0035): ${why}.` })
    }
    return {
      ImportDeclaration: check,
      ExportNamedDeclaration: check,
      ExportAllDeclaration: check,
      ImportExpression: check,
    }
  },
}

export default { rules: { layers: rule } }
