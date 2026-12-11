// Manages Node `worker_threads` hosting the playground's `worker.js` and
// precompiled `badc_playground.wasm` for both run/compile/asm/ssa/build
// requests and dedicated per-session interactive debuggers.
import { readFile } from "node:fs/promises";
import { Worker } from "node:worker_threads";
import { runtimeFilePath, runtimeFileUrl } from "./runtimePaths.mjs";

const DEFAULT_LIMITS = Object.freeze({
  maxSourceBytes: 4 * 1024 * 1024,
  maxProjectFiles: 256,
});

const WORKER_BOOTSTRAP = `
import { parentPort, workerData } from "node:worker_threads";
globalThis.self = globalThis;
self.location = { href: workerData.url };
self.postMessage = (msg, transfer) => parentPort.postMessage(msg, transfer);
parentPort.on("message", (data) => self.onmessage({ data }));
await import(workerData.url);
parentPort.postMessage({ type: "loaded" });
`;

const WORKER_BOOTSTRAP_URL = new URL(
  `data:text/javascript,${encodeURIComponent(WORKER_BOOTSTRAP)}`
);

async function spawnPlaygroundWorker({ workerUrl, compiledModule, limits }) {
  const thread = new Worker(WORKER_BOOTSTRAP_URL, {
    workerData: { url: workerUrl },
  });

  return await new Promise((resolve, reject) => {
    let settled = false;
    const fail = (err) => {
      if (settled) return;
      settled = true;
      thread.terminate().catch(() => {});
      reject(err instanceof Error ? err : new Error(String(err)));
    };
    const onMessage = (msg) => {
      if (msg?.type === "loaded") {
        thread.postMessage({ type: "init", module: compiledModule, limits });
      } else if (msg?.type === "ready") {
        settled = true;
        thread.off("message", onMessage);
        thread.off("error", fail);
        thread.off("exit", onEarlyExit);
        resolve({ thread, version: msg.version || "badc" });
      } else if (msg?.type === "error") {
        fail(new Error(msg.message || "WASM worker initialization failed"));
      }
    };
    const onEarlyExit = (code) => fail(new Error(`WASM worker exited during init (code ${code})`));
    thread.on("message", onMessage);
    thread.on("error", fail);
    thread.on("exit", onEarlyExit);
  });
}

export class DebugWorkerClient {
  constructor(thread, version) {
    this.thread = thread;
    this.version = version;
    this.sessionId = 1;
    this.disposed = false;
    this.replySeq = 1;
    this.pendingReplies = new Map();
    this.eventListeners = new Set();
    this.streamListeners = new Set();

    this.thread.on("message", (msg) => this.#handleMessage(msg));
    this.thread.on("error", (err) => this.#failAll(err));
    this.thread.on("exit", () => {
      if (!this.disposed) this.#failAll(new Error("debug worker terminated unexpectedly"));
    });
  }

  onEvent(cb) {
    this.eventListeners.add(cb);
    return () => this.eventListeners.delete(cb);
  }

  onStream(cb) {
    this.streamListeners.add(cb);
    return () => this.streamListeners.delete(cb);
  }

  #failAll(err) {
    for (const { reject } of this.pendingReplies.values()) {
      reject(err);
    }
    this.pendingReplies.clear();
  }

  #handleMessage(msg) {
    if (!msg) return;
    if (msg.type === "debug_stream") {
      for (const cb of this.streamListeners) cb(msg.fd, msg.text);
      return;
    }
    if (msg.type === "debug_reply") {
      const seq = msg.meta?.seq;
      if (seq !== undefined && this.pendingReplies.has(seq)) {
        const { resolve } = this.pendingReplies.get(seq);
        this.pendingReplies.delete(seq);
        resolve(msg.data);
      }
      return;
    }
    if (msg.type === "debug_event") {
      for (const cb of this.eventListeners) cb(msg.data);
    }
  }

  start({ target = "linux-x64", flags = "", files }) {
    return new Promise((resolve, reject) => {
      if (this.disposed) return reject(new Error("debug worker disposed"));
      const off = this.onEvent((data) => {
        off();
        resolve(data);
      });
      this.thread.postMessage({
        type: "debug_start",
        sessionId: this.sessionId,
        target,
        flags,
        files,
      });
    });
  }

  sendAction(op, extra = {}) {
    if (this.disposed) return;
    this.thread.postMessage({
      type: "debug_cmd",
      sessionId: this.sessionId,
      op,
      ...extra,
    });
  }

  request(op, extra = {}) {
    return new Promise((resolve, reject) => {
      if (this.disposed) return reject(new Error("debug worker disposed"));
      const seq = this.replySeq++;
      this.pendingReplies.set(seq, { resolve, reject });
      this.thread.postMessage({
        type: "debug_cmd",
        sessionId: this.sessionId,
        op,
        meta: { seq },
        ...extra,
      });
    });
  }

  async dispose() {
    if (this.disposed) return;
    this.disposed = true;
    this.#failAll(new Error("debug session stopped"));
    await this.thread.terminate().catch(() => {});
  }
}

export class BadcWasmClient {
  constructor({ extensionRoot, limits = DEFAULT_LIMITS } = {}) {
    this.extensionRoot = extensionRoot;
    this.limits = { ...DEFAULT_LIMITS, ...limits };
    this.compiledModule = null;
    this.compilePromise = null;
    this.worker = null;
    this.workerReady = null;
    this.version = "badc";
    this.nextReqId = 1;
    this.activeReq = null;
    this.queue = [];
    this.disposed = false;
  }

  async #ensureCompiledModule() {
    if (this.compiledModule) return this.compiledModule;
    if (!this.compilePromise) {
      const wasmPath = runtimeFilePath("badc_playground.wasm", this.extensionRoot);
      this.compilePromise = readFile(wasmPath).then((bytes) => WebAssembly.compile(bytes));
    }
    this.compiledModule = await this.compilePromise;
    return this.compiledModule;
  }

  async #ensureRunWorker() {
    if (this.disposed) throw new Error("BadcWasmClient is disposed");
    if (this.worker) return this.worker;
    if (!this.workerReady) {
      const compiledModule = await this.#ensureCompiledModule();
      const workerUrl = runtimeFileUrl("worker.js", this.extensionRoot);
      this.workerReady = spawnPlaygroundWorker({
        workerUrl,
        compiledModule,
        limits: this.limits,
      }).then(({ thread, version }) => {
        this.version = version;
        this.worker = thread;
        thread.on("message", (msg) => this.#onRunWorkerMessage(msg));
        thread.on("error", (err) => this.#onRunWorkerCrash(err));
        thread.on("exit", () => {
          if (this.worker === thread) {
            this.worker = null;
            this.workerReady = null;
          }
        });
        return thread;
      });
    }
    return this.workerReady;
  }

  async init() {
    await this.#ensureRunWorker();
    return { version: this.version };
  }

  #onRunWorkerMessage(msg) {
    const req = this.activeReq;
    if (!req || !msg) return;
    if (msg.type === "stream" && msg.id === req.id) {
      if (msg.fd === 2) req.stderr += msg.text;
      else req.stdout += msg.text;
      if (req.onStream) req.onStream(msg.fd, msg.text);
      return;
    }
    if (msg.type === "result" && msg.id === req.id) {
      this.#finishActive(() => {
        req.resolve({
          meta: msg.meta,
          binary: msg.binary ? new Uint8Array(msg.binary) : null,
          stdout: req.stdout,
          stderr: req.stderr,
        });
      });
      return;
    }
    if (msg.type === "error" && msg.id === req.id) {
      this.#finishActive(() => {
        req.reject(new Error(msg.message || "WASM execution failed"));
      });
    }
  }

  #onRunWorkerCrash(err) {
    const req = this.activeReq;
    this.worker = null;
    this.workerReady = null;
    if (req) {
      this.#finishActive(() => req.reject(err instanceof Error ? err : new Error(String(err))));
    }
  }

  #finishActive(cb) {
    const req = this.activeReq;
    if (req?.timer) clearTimeout(req.timer);
    this.activeReq = null;
    cb();
    this.#pumpQueue();
  }

  #pumpQueue() {
    if (this.activeReq || this.queue.length === 0 || this.disposed) return;
    const next = this.queue.shift();
    this.activeReq = next;
    this.#startActive(next);
  }

  async #startActive(req) {
    let thread;
    try {
      thread = await this.#ensureRunWorker();
    } catch (err) {
      if (this.activeReq === req) {
        this.#finishActive(() => req.reject(err));
      }
      return;
    }
    if (this.activeReq !== req) return;
    if (req.timeoutMs > 0) {
      req.timer = setTimeout(() => {
        this.cancelActive(`Execution timed out after ${(req.timeoutMs / 1000).toFixed(1)}s`);
      }, req.timeoutMs);
    }
    thread.postMessage({
      type: "run",
      id: req.id,
      mode: req.mode,
      target: req.target,
      flags: req.flags,
      source: req.source,
      binaryKind: req.binaryKind,
      files: req.files,
      activeFile: req.activeFile,
    });
  }

  run({
    mode = "run",
    target = "linux-x64",
    flags = "",
    source = "",
    binaryKind = "exe",
    files = null,
    activeFile = null,
    timeoutMs = 15000,
    onStream = null,
  }) {
    if (this.disposed) return Promise.reject(new Error("BadcWasmClient is disposed"));
    return new Promise((resolve, reject) => {
      const id = this.nextReqId++;
      this.queue.push({
        id,
        mode,
        target,
        flags,
        source,
        binaryKind,
        files,
        activeFile,
        timeoutMs,
        onStream,
        stdout: "",
        stderr: "",
        timer: null,
        resolve,
        reject,
      });
      this.#pumpQueue();
    });
  }

  /**
   * Immediately terminate the running worker (aborting infinite loops) and
   * reject the active request with a cancellation error.
   */
  async cancelActive(reason = "Stopped by user") {
    const req = this.activeReq;
    const thread = this.worker;
    if (req?.timer) clearTimeout(req.timer);
    this.activeReq = null;
    this.worker = null;
    this.workerReady = null;
    if (thread) {
      await thread.terminate().catch(() => {});
    }
    if (req) {
      const err = new Error(reason);
      err.cancelled = true;
      req.reject(err);
    }
    this.#pumpQueue();
  }

  /**
   * Spawn an isolated debug worker reusing the precompiled WebAssembly.Module.
   */
  async createDebugWorker() {
    if (this.disposed) throw new Error("BadcWasmClient is disposed");
    const compiledModule = await this.#ensureCompiledModule();
    const workerUrl = runtimeFileUrl("worker.js", this.extensionRoot);
    const { thread, version } = await spawnPlaygroundWorker({
      workerUrl,
      compiledModule,
      limits: this.limits,
    });
    this.version = version;
    return new DebugWorkerClient(thread, version);
  }

  async dispose() {
    this.disposed = true;
    const err = new Error("BadcWasmClient disposed");
    if (this.activeReq) {
      if (this.activeReq.timer) clearTimeout(this.activeReq.timer);
      this.activeReq.reject(err);
      this.activeReq = null;
    }
    while (this.queue.length > 0) {
      this.queue.shift().reject(err);
    }
    if (this.worker) {
      const w = this.worker;
      this.worker = null;
      this.workerReady = null;
      await w.terminate().catch(() => {});
    }
  }
}
