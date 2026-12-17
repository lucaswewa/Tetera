// The unit tests' `Date.now()`, on the monotonic clock (R11). WSL's wall clock runs several per
// cent fast or slow, and is stepped to Windows' every 32 s: back, when it runs fast. Vue drops an
// event that comes no later, by `Date.now()`, than its handler was attached, so a test's click
// was lost whenever a step back fell between a mount and the click, in any test.

/** A clock that reads `wall()` once, then moves only as `monotonic()` does, in whole ms. */
export function steady(wall: () => number, monotonic: () => number): () => number {
  const origin = wall() - monotonic()
  return () => Math.floor(origin + monotonic())
}
