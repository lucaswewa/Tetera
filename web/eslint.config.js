// ESLint's rules for the app (ADR-0035): TypeScript's and Vue's recommended rules, and the
// layers' own. Prettier owns the layout, so its clashing rules are off.

import js from '@eslint/js'
import prettier from 'eslint-config-prettier'
import vue from 'eslint-plugin-vue'
import { defineConfig, globalIgnores } from 'eslint/config'
import tseslint from 'typescript-eslint'
import layers from './eslint/layers.js'

const src = new URL('./src', import.meta.url).pathname

// What only `api/` may use: the network.
const network = ['fetch', 'WebSocket', 'EventSource', 'XMLHttpRequest']
// What only `host/` may use: the browser's platform.
const platform = ['localStorage', 'sessionStorage']
const holders = ['window', 'globalThis', 'self']

// Why, after ESLint's own words: "Unexpected use of 'fetch'.", or "'window.fetch' is restricted".
const NETWORK = 'Only `api/` uses the network (ADR-0035).'
const PLATFORM = "Only `host/` uses the browser's platform (ADR-0035)."

/**
 * @param {string[]} names
 * @param {string} message
 */
const globalsOnlyIn = (names, message) => names.map((name) => ({ name, message }))

/**
 * @param {string[]} names
 * @param {string} message
 */
const propertiesOnlyIn = (names, message) =>
  names.flatMap((property) => holders.map((object) => ({ object, property, message })))

/** @type {'error'} */
const ERROR = 'error'

const absoluteUrl = '/^(https?|wss?):\\/\\//'

/**
 * The restrictions for `files`: the network, the platform, or both, refused. Each rule is
 * given once a file, as ESLint's flat configuration replaces a rule's options, not merges them.
 * @param {string[]} files
 * @param {string[]} ignores
 * @param {{ network: boolean, platform: boolean }} refuse
 * @returns {import('eslint').Linter.Config}
 */
const restrict = (files, ignores, refuse) => ({
  files,
  ignores,
  rules: {
    'no-restricted-globals': [
      ERROR,
      ...(refuse.network ? globalsOnlyIn(network, NETWORK) : []),
      ...(refuse.platform ? globalsOnlyIn(platform, PLATFORM) : []),
    ],
    'no-restricted-properties': [
      ERROR,
      ...(refuse.network ? propertiesOnlyIn(network, NETWORK) : []),
      ...(refuse.platform
        ? [
            ...propertiesOnlyIn([...platform, 'open'], PLATFORM),
            { object: 'document', property: 'title', message: PLATFORM },
          ]
        : []),
    ],
    'no-restricted-syntax': [
      ERROR,
      ...(refuse.network
        ? [
            {
              selector: `Literal[value=${absoluteUrl}]`,
              message: 'Only `api/` may hold an absolute URL (ADR-0035).',
            },
            {
              selector: `TemplateElement[value.raw=${absoluteUrl}]`,
              message: 'Only `api/` may hold an absolute URL (ADR-0035).',
            },
          ]
        : []),
    ],
  },
})

export default defineConfig([
  // The API's types are made from the server's document (P4.03a), not written.
  globalIgnores(['dist/', 'coverage/', 'src/api/schema.d.ts', 'src/api/version.ts']),
  js.configs.recommended,
  tseslint.configs.recommended,
  vue.configs['flat/recommended'],
  {
    files: ['**/*.vue'],
    languageOptions: { parserOptions: { parser: tseslint.parser } },
  },
  {
    files: ['**/*.{js,ts,vue}'],
    languageOptions: {
      ecmaVersion: 2023,
      sourceType: 'module',
      globals: { window: 'readonly', document: 'readonly', console: 'readonly', URL: 'readonly' },
    },
    rules: {
      eqeqeq: 'error',
      'no-console': 'error',
      // TypeScript knows what's defined; ESLint's own check doesn't know the DOM's types.
      'no-undef': 'off',
    },
  },
  {
    // A component in `ui/` is named for what it is: `Icon`, `Button` (ADR-0037).
    files: ['src/ui/**/*.vue'],
    rules: { 'vue/multi-word-component-names': 'off' },
  },
  {
    files: ['src/**/*.{ts,vue}'],
    plugins: { tetera: layers },
    rules: { 'tetera/layers': ['error', { src }] },
  },
  restrict(['src/**/*.{ts,vue}'], ['src/api/**', 'src/host/**'], {
    network: true,
    platform: true,
  }),
  restrict(['src/api/**/*.{ts,vue}'], [], { network: false, platform: true }),
  restrict(['src/host/**/*.{ts,vue}'], [], { network: true, platform: false }),
  prettier,
])
