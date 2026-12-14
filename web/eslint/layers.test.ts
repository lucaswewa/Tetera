// @vitest-environment node
// The layers' rules, broken on purpose (ADR-0035): code each layer may not hold, linted as if it
// were in the app, by the app's own ESLint configuration.
import { ESLint } from 'eslint'
import path from 'node:path'
import { describe, expect, it } from 'vitest'
import { layerOf, refusal } from './layers.js'

const web = path.resolve(import.meta.dirname, '..')
const src = path.join(web, 'src')
const eslint = new ESLint({ cwd: web })

/** The messages ESLint gives `code` as the file `file`, of `src/`. */
async function lint(file: string, code: string): Promise<string[]> {
  const [result] = await eslint.lintText(code, { filePath: path.join(src, file) })
  return (result?.messages ?? []).map((m) => `${m.ruleId}: ${m.message}`)
}

describe('the layers, as ESLint sees them', () => {
  it('refuses the network outside api/', async () => {
    const said = await lint('features/x/load.ts', "export const load = () => fetch('/x')\n")
    expect(said).toEqual([
      "no-restricted-globals: Unexpected use of 'fetch'. Only `api/` uses the network (ADR-0035).",
    ])
    expect(await lint('api/load.ts', "export const load = () => fetch('/x')\n")).toEqual([])
  })

  it('refuses a socket, by any name, outside api/', async () => {
    const code =
      'export const a = new WebSocket(location.href)\nexport const b = window.WebSocket\n'
    expect(await lint('ui/a.ts', code)).toHaveLength(2)
  })

  it('refuses an absolute URL outside api/', async () => {
    expect(await lint('app/a.ts', "export const u = 'http://localhost:8310/'\n")).toEqual([
      'no-restricted-syntax: Only `api/` may hold an absolute URL (ADR-0035).',
    ])
    expect(await lint('app/a.ts', 'export const u = `ws://${location.host}/`\n')).toHaveLength(1)
    expect(await lint('api/a.ts', "export const u = 'http://localhost:8310/'\n")).toEqual([])
  })

  it("refuses the browser's platform outside host/", async () => {
    const code =
      "export const a = localStorage.getItem('x')\ndocument.title = 'x'\nwindow.open('/')\n"
    expect(await lint('features/x/a.ts', code)).toHaveLength(3)
    expect(await lint('host/a.ts', code)).toEqual([])
  })

  it('refuses an import of api/ from ui/', async () => {
    expect(await lint('ui/Button.ts', "import { x } from '../api/client'\nexport { x }\n")).toEqual(
      ['tetera/layers: Layers (ADR-0035): `ui/` may not import from `api/`.'],
    )
  })

  it('refuses reka-ui outside ui/', async () => {
    expect(await lint('features/x/a.ts', "export { Dialog } from 'reka-ui'\n")).toEqual([
      'tetera/layers: Layers (ADR-0035): only `ui/` may import `reka-ui`.',
    ])
  })

  it('refuses OpenSeadragon outside the file that wraps it', async () => {
    const code = "import OpenSeadragon from 'openseadragon'\nexport const o = OpenSeadragon\n"
    expect(await lint('features/viewer/Other.vue.ts', code)).toEqual([
      'tetera/layers: Layers (ADR-0035): only `features/viewer/deepZoom.ts` may import `openseadragon`.',
    ])
    expect(await lint('features/viewer/deepZoom.ts', code)).toEqual([])
  })

  it('refuses VTK.js outside the folder that wraps it', async () => {
    const code =
      "import vtkVolume from '@kitware/vtk.js/Rendering/Core/Volume'\nexport const v = vtkVolume\n"
    const refused = [
      'tetera/layers: Layers (ADR-0035): only `features/volume/` may import `@kitware/vtk.js`.',
    ]
    expect(await lint('features/viewer/a.ts', code)).toEqual(refused)
    expect(await lint('features/volumes/a.ts', code)).toEqual(refused)
    expect(await lint('features/volume/render.ts', code)).toEqual([])
    expect(await lint('features/volume/surface/mesh.ts', code)).toEqual([])
  })
})

describe('which layer may import which', () => {
  const from = (file: string, spec: string) => refusal(path.join(src, file), spec, src)

  it('lets a feature use ui/, api/, host/ and itself, not app/ nor another feature', () => {
    expect(from('features/a/A.vue', '../../ui/Button.vue')).toBeUndefined()
    expect(from('features/a/A.vue', '@/api/client')).toBeUndefined()
    expect(from('features/a/A.vue', './store')).toBeUndefined()
    expect(from('features/a/A.vue', '../../app/router')).toMatch(/may not import from `app\/`/)
    expect(from('features/a/A.vue', '@/features/b/B.vue')).toMatch(/`a` imports `b`/)
  })

  it('lets app/ and main.ts use everything', () => {
    expect(from('app/router.ts', '../features/a/A.vue')).toBeUndefined()
    expect(from('main.ts', './app/create')).toBeUndefined()
  })

  it('keeps ui/, api/ and host/ to themselves', () => {
    expect(from('api/a.ts', '../host/storage')).toMatch(/`api\/` may not import from `host\/`/)
    expect(from('host/a.ts', '@/ui/Button.vue')).toMatch(/`host\/` may not import from `ui\/`/)
    expect(from('ui/a.ts', '@/features/a/A.vue')).toMatch(/`ui\/` may not import/)
  })

  it('leaves packages alone, but for those one layer owns', () => {
    expect(from('features/a/A.vue', 'vue')).toBeUndefined()
    expect(from('ui/a.ts', 'reka-ui')).toBeUndefined()
    expect(from('app/a.ts', 'reka-ui/dist/x')).toMatch(/only `ui\/`/)
  })

  it('knows which layer a file is in', () => {
    expect(layerOf(path.join(src, 'main.ts'), src)).toEqual({ layer: 'root' })
    expect(layerOf(path.join(src, 'features/a/b/C.vue'), src)).toEqual({
      layer: 'features',
      feature: 'a',
    })
    expect(layerOf(path.join(web, 'vite.config.ts'), src)).toBeUndefined()
    expect(layerOf(path.join(src, 'other/a.ts'), src)).toBeUndefined()
  })
})
