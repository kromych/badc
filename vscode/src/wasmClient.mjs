// The playground's worker.js in Node worker threads: one thread serves
// requests in order; a request's timeout or a stop ends the thread, and
// the next request starts another from the compiled module, which the
// clients share.
import { readFile } from "node:fs/promises";
import { pathToFileURL } from "node:url";
import { importRuntime, sitePath } from "./runtime.mjs";
import { HOST_LIMITS } from "./settings.mjs";

const compiled = new Map();

export function compiledModule(extRoot) {
  const file = sitePath("badc_playground.wasm", extRoot);
  if (!compiled.has(file)) {
    const pending = readFile(file).then((b) => WebAssembly.compile(b));
    compiled.set(file, pending.catch((err) => (compiled.delete(file), Promise.reject(err))));
  }
  return compiled.get(file);
}

// A worker thread that has loaded the module: resolves to { thread, version }.
export async function spawnWorker(extRoot, module) {
  const { startSiteWorker } = await importRuntime("worker_thread.mjs", extRoot);
  const thread = startSiteWorker(pathToFileURL(sitePath("worker.js", extRoot)).href);
  return await new Promise((resolve, reject) => {
    const fail = (err) => {
      thread.terminate().catch(() => {});
      reject(err instanceof Error ? err : new Error(String(err)));
    };
    const onExit = (code) => fail(new Error(`the worker exited during its start (code ${code})`));
    const onMessage = (msg) => {
      if (msg?.type === "loaded") {
        thread.postMessage({ type: "init", module, limits: HOST_LIMITS });
      } else if (msg?.type === "ready") {
        thread.off("message", onMessage).off("error", fail).off("exit", onExit);
        resolve({ thread, version: msg.version });
      } else if (msg?.type === "error") {
        fail(new Error(msg.message || "the worker failed to load the module"));
      }
    };
    thread.on("message", onMessage).on("error", fail).on("exit", onExit);
  });
}

export class BadcWasmClient {
  constructor({ extensionRoot }) {
    this.extensionRoot = extensionRoot;
    this.worker = null;
    this.workerPromise = null;
    this.version = null;
    this.nextId = 1;
    this.active = null;
    this.queue = [];
    this.disposed = false;
    // Advanced by a cancel and a dispose: a thread started before is ended.
    this.generation = 0;
  }

  #runWorker() {
    if (this.disposed) return Promise.reject(new Error("the badc client is disposed"));
    if (!this.workerPromise) {
      const start = this.#startWorker(this.generation).catch((err) => {
        if (this.workerPromise === start) this.workerPromise = null;
        throw err;
      });
      this.workerPromise = start;
    }
    return this.workerPromise;
  }

  async #startWorker(generation) {
    const { thread, version } = await spawnWorker(this.extensionRoot, await compiledModule(this.extensionRoot));
    if (generation !== this.generation) {
      await thread.terminate().catch(() => {});
      throw new Error(this.disposed ? "the badc client is disposed" : "stopped");
    }
    this.version = version;
    this.worker = thread;
    thread.on("message", (msg) => this.#onMessage(msg));
    thread.on("error", (err) => this.#onCrash(thread, err));
    thread.on("exit", (code) => this.#onCrash(thread, new Error(`the worker exited (code ${code})`)));
    return thread;
  }

  #onMessage(msg) {
    const req = this.active;
    if (!req || msg?.id !== req.id) return;
    if (msg.type === "stream") {
      req.onStream?.(msg.fd, msg.text);
    } else if (msg.type === "result") {
      this.#finish(() => req.resolve({ meta: msg.meta, binary: msg.binary ? new Uint8Array(msg.binary) : null }));
    } else if (msg.type === "error") {
      this.#finish(() => req.reject(new Error(msg.message || "the request failed")));
    }
  }

  #onCrash(thread, err) {
    if (this.worker !== thread) return;
    this.worker = null;
    this.workerPromise = null;
    const req = this.active;
    if (req) this.#finish(() => req.reject(err));
  }

  #finish(settle) {
    clearTimeout(this.active?.timer);
    this.active = null;
    settle();
    this.#pump();
  }

  async #pump() {
    if (this.active || this.queue.length === 0 || this.disposed) return;
    const req = this.queue.shift();
    this.active = req;
    let thread;
    try {
      thread = await this.#runWorker();
    } catch (err) {
      if (this.active === req) this.#finish(() => req.reject(err));
      return;
    }
    if (this.active !== req) return;
    if (req.timeoutMs > 0) {
      req.timer = setTimeout(() => this.cancelActive(`stopped after ${req.timeoutMs / 1000} s`), req.timeoutMs);
    }
    const { id, mode, target, flags, binaryKind, files, activeFile } = req;
    thread.postMessage({ type: "run", id, mode, target, flags, source: "", binaryKind, files, activeFile });
  }

  // One request (`mode`: run, check, asm, ssa, pp or build), resolving to
  // { meta, binary }; `onStream(fd, text)` receives a run's output.
  run({ mode = "run", target = "linux-x64", flags = "", binaryKind = "exe", files, activeFile, timeoutMs = 20000, onStream = null }) {
    if (this.disposed) return Promise.reject(new Error("the badc client is disposed"));
    return new Promise((resolve, reject) => {
      const req = { id: this.nextId++, mode, target, flags, binaryKind, files, activeFile, timeoutMs, onStream };
      this.queue.push(Object.assign(req, { resolve, reject, timer: null }));
      this.#pump();
    });
  }

  // End the active request's thread, which stops a program that does not
  // return, and reject the request with `reason`.
  async cancelActive(reason = "stopped") {
    const req = this.active;
    const thread = this.worker;
    clearTimeout(req?.timer);
    this.active = null;
    this.worker = null;
    this.workerPromise = null;
    this.generation++;
    await thread?.terminate().catch(() => {});
    if (req) req.reject(Object.assign(new Error(reason), { cancelled: true }));
    this.#pump();
  }

  async dispose() {
    this.disposed = true;
    this.generation++;
    const err = new Error("the badc client is disposed");
    for (const req of [this.active, ...this.queue].filter(Boolean)) {
      clearTimeout(req.timer);
      req.reject(err);
    }
    this.active = null;
    this.queue = [];
    await this.worker?.terminate().catch(() => {});
    this.worker = null;
  }
}
