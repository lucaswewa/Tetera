// A time of day as the app shows it (P4.04b): hours, minutes and seconds, on 24 hours, in the
// computer's time zone, the same whatever the locale (Q50).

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
