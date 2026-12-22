// The icons the app uses (ADR-0037): Material Symbols, outlined, at weight 300, each imported
// from its package as its file's text, under the app's own name for it. Nothing is fetched at
// run time; a name not here fails the type check where `Icon` is given it.
import add from '@material-symbols/svg-300/outlined/add.svg?raw'
import analytics from '@material-symbols/svg-300/outlined/analytics.svg?raw'
import arrowBack from '@material-symbols/svg-300/outlined/arrow_back.svg?raw'
import arrowDownward from '@material-symbols/svg-300/outlined/arrow_downward.svg?raw'
import arrowForward from '@material-symbols/svg-300/outlined/arrow_forward.svg?raw'
import arrowUpward from '@material-symbols/svg-300/outlined/arrow_upward.svg?raw'
import barChart from '@material-symbols/svg-300/outlined/bar_chart.svg?raw'
import biotech from '@material-symbols/svg-300/outlined/biotech.svg?raw'
import brightnessAlert from '@material-symbols/svg-300/outlined/brightness_alert.svg?raw'
import check from '@material-symbols/svg-300/outlined/check.svg?raw'
import checkCircle from '@material-symbols/svg-300/outlined/check_circle.svg?raw'
import close from '@material-symbols/svg-300/outlined/close.svg?raw'
import cancel from '@material-symbols/svg-300/outlined/cancel.svg?raw'
import cloudOff from '@material-symbols/svg-300/outlined/cloud_off.svg?raw'
import contrast from '@material-symbols/svg-300/outlined/contrast.svg?raw'
import crop from '@material-symbols/svg-300/outlined/crop.svg?raw'
import cropFree from '@material-symbols/svg-300/outlined/crop_free.svg?raw'
import darkMode from '@material-symbols/svg-300/outlined/dark_mode.svg?raw'
import deleteIcon from '@material-symbols/svg-300/outlined/delete.svg?raw'
import error from '@material-symbols/svg-300/outlined/error.svg?raw'
import frontHand from '@material-symbols/svg-300/outlined/front_hand.svg?raw'
import fullscreen from '@material-symbols/svg-300/outlined/fullscreen.svg?raw'
import centreFocus from '@material-symbols/svg-300/outlined/filter_center_focus.svg?raw'
import gridOn from '@material-symbols/svg-300/outlined/grid_on.svg?raw'
import help from '@material-symbols/svg-300/outlined/help.svg?raw'
import home from '@material-symbols/svg-300/outlined/home.svg?raw'
import doubleDown from '@material-symbols/svg-300/outlined/keyboard_double_arrow_down.svg?raw'
import doubleUp from '@material-symbols/svg-300/outlined/keyboard_double_arrow_up.svg?raw'
import info from '@material-symbols/svg-300/outlined/info.svg?raw'
import arrowDown from '@material-symbols/svg-300/outlined/keyboard_arrow_down.svg?raw'
import lightMode from '@material-symbols/svg-300/outlined/light_mode.svg?raw'
import nearMe from '@material-symbols/svg-300/outlined/near_me.svg?raw'
import palette from '@material-symbols/svg-300/outlined/palette.svg?raw'
import photoLibrary from '@material-symbols/svg-300/outlined/photo_library.svg?raw'
import playArrow from '@material-symbols/svg-300/outlined/play_arrow.svg?raw'
import power from '@material-symbols/svg-300/outlined/power_settings_new.svg?raw'
import print from '@material-symbols/svg-300/outlined/print.svg?raw'
import receiptLong from '@material-symbols/svg-300/outlined/receipt_long.svg?raw'
import redo from '@material-symbols/svg-300/outlined/redo.svg?raw'
import restart from '@material-symbols/svg-300/outlined/restart_alt.svg?raw'
import settings from '@material-symbols/svg-300/outlined/settings.svg?raw'
import showChart from '@material-symbols/svg-300/outlined/show_chart.svg?raw'
import stop from '@material-symbols/svg-300/outlined/stop.svg?raw'
import undo from '@material-symbols/svg-300/outlined/undo.svg?raw'
import videoStable from '@material-symbols/svg-300/outlined/video_stable.svg?raw'
import warning from '@material-symbols/svg-300/outlined/warning.svg?raw'

/** An icon as drawn: its view box and its paths. */
export interface Drawing {
  readonly viewBox: string
  readonly paths: readonly string[]
}

/**
 * A file of the package read: one `<svg>` with a `viewBox`, holding only `<path d="…"/>`s.
 * Anything else is refused, so nothing in a file is drawn wrong or left out unnoticed.
 */
export function readSvg(text: string): Drawing {
  const svg = /^\s*<svg\b([^>]*)>([\s\S]*)<\/svg>\s*$/.exec(text)
  const viewBox = /\bviewBox="([-\d.\s]+)"/.exec(svg?.[1] ?? '')?.[1]
  if (svg === null || viewBox === undefined) throw new Error('an icon is one <svg> with a viewBox')
  const paths: string[] = []
  const rest = (svg[2] ?? '').replace(/<path d="([^"]+)"\s*\/>/g, (_, d: string) => {
    paths.push(d)
    return ''
  })
  if (rest.trim() !== '' || paths.length === 0) {
    throw new Error(`an icon holds only paths, not \`${rest.trim().slice(0, 40)}\``)
  }
  return { viewBox, paths }
}

const FILES = {
  'theme-light': lightMode,
  'theme-dark': darkMode,
  'theme-system': contrast,
  accent: palette,
  check,
  close,
  'chevron-down': arrowDown,
  info,
  success: checkCircle,
  warning,
  failure: error,
  // The rail's tabs (P4.04a), and the page without a server.
  control: biotech,
  scan: gridOn,
  gallery: photoLibrary,
  workspace: analytics,
  settings,
  logging: receiptLong,
  about: info,
  power,
  'no-server': cloudOff,
  // The Status Indicator's level when it isn't known (P4.04b).
  unknown: help,
  // A job cancelled (P4.04b′).
  cancelled: cancel,
  // The camera started and stopped (P4.05a′).
  start: playArrow,
  stop,
  // The live view's overlays (P4.05b′).
  crosshair: centreFocus,
  roi: cropFree,
  // And those that read the live statistics (P4.05b″).
  histogram: barChart,
  saturation: brightnessAlert,
  profiles: showChart,
  // The camera's ROI made its own, and cleared (P4.06a′).
  crop,
  'whole-sensor': fullscreen,
  // The stage halted, homed, moved, and its speed reset (P4.06b).
  halt: frontHand,
  home,
  'move-to': nearMe,
  reset: restart,
  // The stage stepped and jogged, along x and y, and along z (P4.06b′).
  left: arrowBack,
  right: arrowForward,
  up: arrowUpward,
  down: arrowDownward,
  'z-up': doubleUp,
  'z-down': doubleDown,
  // A recipe's parts added and removed, and its edits undone and redone (P4.09a′).
  add,
  remove: deleteIcon,
  undo,
  redo,
  // A report printed (P4.10d⁗).
  print,
  // The live view steadied (P5.06c).
  steady: videoStable,
} as const

/** The app's names for its icons. */
export type IconName = keyof typeof FILES

/** Every icon, by the app's name. */
export const ICONS = Object.fromEntries(
  Object.entries(FILES).map(([name, text]) => [name, readSvg(text)]),
) as Readonly<Record<IconName, Drawing>>

/** The names, in the registry's order. */
export const ICON_NAMES = Object.keys(FILES) as IconName[]
