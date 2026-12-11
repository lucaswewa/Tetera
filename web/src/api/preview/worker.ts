// The preview's worker (P4.05a, ADR-0040): `stream.ts` in a worker's scope, with the browser's
// WebSocket, its JPEG decoder and its clock. The page starts it through `client.ts`.
/// <reference lib="webworker" />
import { PreviewStream, type ToWorker } from './stream'

declare const self: DedicatedWorkerGlobalScope

const stream = new PreviewStream({
  open: (url) => new WebSocket(url),
  decode: (jpeg) =>
    createImageBitmap(new Blob([jpeg as Uint8Array<ArrayBuffer>], { type: 'image/jpeg' })),
  post: (message, transfer = []) => self.postMessage(message, transfer),
  now: () => performance.now(),
  later: (run, ms) => {
    const timer = setTimeout(run, ms)
    return () => clearTimeout(timer)
  },
})

self.onmessage = (event: MessageEvent<ToWorker>) => stream.receive(event.data)
