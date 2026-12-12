// A time of day as the app shows it (P4.04b): hours, minutes and seconds, on 24 hours, in the
// computer's time zone, the same whatever the locale (Q50); and how long something takes, in the
// SI's symbols, the same in every language (P4.07a).

const CLOCK = new Intl.DateTimeFormat('en-GB', {
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  hourCycle: 'h23',
})

/** `time`, a `Date.now()` or an ISO 8601 text, as `09:05:07`; an unreadable one as itself. */
export function clockTime(time: number | string): string {
  const date = new Date(time)
  return Number.isNaN(date.getTime()) ? String(time) : CLOCK.format(date)
}

/** `date` as a name that sorts by time: `2026-12-12 18:05:07`, in the computer's time zone. */
export function stamp(date: Date): string {
  const two = (part: number) => String(part).padStart(2, '0')
  const day = [date.getFullYear(), two(date.getMonth() + 1), two(date.getDate())].join('-')
  return `${day} ${clockTime(date.getTime())}`
}

/** `seconds` as a reader takes it in: whole seconds under an hour, `12 s` or `3 min 20 s`, and
 * minutes from there, `2 h 5 min`; a part of none left out, and never under 1 s. */
export function duration(seconds: number): string {
  const whole = Math.max(1, Math.round(seconds))
  const parts = (big: number, unit: string, small: number, rest: string) =>
    [big > 0 ? `${String(big)} ${unit}` : '', small > 0 ? `${String(small)} ${rest}` : '']
      .filter((part) => part !== '')
      .join(' ')
  if (whole < 3_600) return parts(Math.floor(whole / 60), 'min', whole % 60, 's')
  const minutes = Math.round(whole / 60)
  return parts(Math.floor(minutes / 60), 'h', minutes % 60, 'min')
}
