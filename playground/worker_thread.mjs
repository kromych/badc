// site/worker.js in a Node worker thread: `self` is the thread's global, its
// messages go to the parent port, and the parent's arrive as `onmessage`.
// The thread posts `{ type: "loaded" }` once the module is imported.
import { Worker } from "node:worker_threads";

const BOOTSTRAP = `
import { parentPort, workerData } from "node:worker_threads";
globalThis.self = globalThis;
self.location = { href: workerData.url };
self.postMessage = (msg, transfer) => parentPort.postMessage(msg, transfer);
parentPort.on("message", (data) => self.onmessage({ data }));
await import(workerData.url);
parentPort.postMessage({ type: "loaded" });
`;

export function startSiteWorker(workerUrl = new URL("./site/worker.js", import.meta.url).href) {
  return new Worker(new URL(`data:text/javascript,${encodeURIComponent(BOOTSTRAP)}`), {
    workerData: { url: workerUrl },
  });
}
