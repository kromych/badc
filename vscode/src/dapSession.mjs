// Debug Adapter Protocol (DAP) session backed by playground's `worker.js` and
// `badc_playground.wasm` (`VmDebugger`). Independent of the VS Code API so it
// can run both inline inside VS Code (`DebugAdapterInlineImplementation`) and
// over stdio (`dapServer.mjs`) or directly in Node tests.
import { existsSync } from "node:fs";
import path from "node:path";
import { prependCompilerFlags, resolvePathList } from "./config.mjs";
import { collectProject } from "./projectCollector.mjs";

const THREAD_ID = 1;

function quoteArg(arg) {
  const s = String(arg);
  if (s === "" || /[\s"'\\]/.test(s)) {
    return `"${s.replace(/(["\\])/g, "\\$1")}"`;
  }
  return s;
}

function buildDebugFlags(args) {
  const parts = [];
  if (args.trackPointers) parts.push("--track-pointers");
  if (args.trace) parts.push("--trace");
  if (typeof args.flags === "string" && args.flags.trim()) {
    parts.push(args.flags.trim());
  }
  if (Array.isArray(args.args) && args.args.length > 0) {
    parts.push("--");
    for (const a of args.args) parts.push(quoteArg(a));
  }
  return parts.join(" ");
}

function parseEvalPath(expr) {
  let s = String(expr || "").trim();
  let addrOf = false;
  let derefCount = 0;

  // Strip redundant outer parentheses around the entire expression.
  while (s.startsWith("(") && s.endsWith(")")) {
    let depth = 0;
    let wrapsWhole = true;
    for (let i = 0; i < s.length - 1; i++) {
      if (s[i] === "(") depth++;
      else if (s[i] === ")") {
        depth--;
        if (depth === 0) {
          wrapsWhole = false;
          break;
        }
      }
    }
    if (!wrapsWhole) break;
    s = s.slice(1, -1).trim();
  }

  if (s.startsWith("&")) {
    addrOf = true;
    s = s.slice(1).trim();
  }
  while (s.startsWith("*")) {
    derefCount++;
    s = s.slice(1).trim();
  }

  // Handle `(*p)[idx]` or `(*p).field` or `(*p)->field`.
  const parenDeref = /^\(\s*(\*+)\s*([A-Za-z_][A-Za-z0-9_]*)\s*\)(.*)$/.exec(s);
  const steps = [];
  let root = "";
  let rest = "";
  if (parenDeref) {
    root = parenDeref[2];
    for (let k = 0; k < parenDeref[1].length; k++) steps.push({ kind: "deref" });
    rest = parenDeref[3];
  } else {
    // Allow C3 `mod::var` as a root identifier.
    const rootMatch = /^([A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)?)(.*)$/.exec(s);
    if (!rootMatch) return null;
    root = rootMatch[1];
    rest = rootMatch[2];
  }

  let i = 0;
  while (i < rest.length) {
    while (i < rest.length && /\s/.test(rest[i])) i++;
    if (i >= rest.length) break;
    if (rest.startsWith("->", i)) {
      i += 2;
      while (i < rest.length && /\s/.test(rest[i])) i++;
      const m = /^([A-Za-z_][A-Za-z0-9_]*)/.exec(rest.slice(i));
      if (!m) return null;
      steps.push({ kind: "field", name: m[1], viaArrow: true });
      i += m[0].length;
    } else if (rest[i] === ".") {
      i++;
      while (i < rest.length && /\s/.test(rest[i])) i++;
      const m = /^([A-Za-z_][A-Za-z0-9_]*)/.exec(rest.slice(i));
      if (!m) return null;
      steps.push({ kind: "field", name: m[1], viaArrow: false });
      i += m[0].length;
    } else if (rest[i] === "[") {
      const close = rest.indexOf("]", i + 1);
      if (close < 0) return null;
      const idxStr = rest.slice(i + 1, close).trim();
      if (!/^\d+$/.test(idxStr)) return null;
      steps.push({ kind: "index", index: idxStr });
      i = close + 1;
    } else {
      return null;
    }
  }

  for (let k = 0; k < derefCount; k++) steps.push({ kind: "deref" });
  return { root, steps, addrOf };
}

function summarizeChildren(children) {
  if (!children || children.length === 0) return "{}";
  const parts = children.slice(0, 6).map((c) => `${c.name}=${c.value}`);
  if (children.length > 6) parts.push("...");
  return `{ ${parts.join(", ")} }`;
}

export class BadcDapSession {
  constructor({
    wasmClient,
    sendMessage,
    getDirtyBuffers = null,
    defaultTarget = "linux-x64",
    defaultFlags = "",
    defaultIncludePaths = [],
  }) {
    this.wasmClient = wasmClient;
    this.sendMessage = sendMessage;
    this.getDirtyBuffers = getDirtyBuffers;
    this.defaultTarget = defaultTarget;
    this.defaultFlags = defaultFlags;
    this.defaultIncludePaths = defaultIncludePaths;

    this.seq = 1;
    this.debugWorker = null;
    this.launchArgs = null;
    this.project = null;
    this.begun = false;
    this.terminated = false;
    this.lastStop = null;
    this.breakableLines = {};
    this.breakpointsByFile = new Map();
    this.frameIdToIndex = new Map();
    this.frameVarCache = new Map();
    this.varHandles = new Map();
    this.nextVarRef = 1000;
  }

  #send(msg) {
    this.sendMessage({ seq: this.seq++, ...msg });
  }

  #respond(request, body = undefined) {
    const resp = {
      type: "response",
      request_seq: request.seq,
      command: request.command,
      success: true,
    };
    if (body !== undefined) resp.body = body;
    this.#send(resp);
  }

  #fail(request, message) {
    this.#send({
      type: "response",
      request_seq: request.seq,
      command: request.command,
      success: false,
      message: String(message || "Debug request failed"),
    });
  }

  #event(event, body = undefined) {
    const msg = { type: "event", event };
    if (body !== undefined) msg.body = body;
    this.#send(msg);
  }

  #output(category, text) {
    if (!text) return;
    this.#event("output", { category, output: text });
  }

  #resetStopState() {
    this.frameIdToIndex.clear();
    this.frameVarCache.clear();
    this.varHandles.clear();
    this.nextVarRef = 1000;
  }

  #allocHandle(handle) {
    const id = this.nextVarRef++;
    this.varHandles.set(id, handle);
    return id;
  }

  #toDapVariable(v) {
    let variablesReference = 0;
    if (Array.isArray(v.children) && v.children.length > 0) {
      variablesReference = this.#allocHandle({ kind: "list", items: v.children });
    } else if (v.expand) {
      variablesReference = this.#allocHandle({ kind: "expand", expand: v.expand, cached: null });
    }
    const out = {
      name: String(v.name ?? ""),
      value: String(v.value ?? ""),
      variablesReference,
    };
    if (v.type_name) out.type = v.type_name;
    if (typeof v.addr === "number") out.memoryReference = `0x${v.addr.toString(16)}`;
    return out;
  }

  #sourceToVirtual(source) {
    if (!source) return "";
    if (source.path && this.project) {
      const resolved = path.resolve(source.path);
      if (this.project.fsToVirtual.has(resolved)) {
        return this.project.fsToVirtual.get(resolved);
      }
      const rel = path.relative(this.project.baseDir, resolved).split(path.sep).join("/");
      if (rel && !rel.startsWith("..") && !path.isAbsolute(rel)) {
        return rel;
      }
    }
    if (source.name) return source.name;
    if (source.path) return path.basename(source.path);
    return "";
  }

  #virtualToFs(vpath) {
    if (!vpath || !this.project) return null;
    if (this.project.virtualToFs.has(vpath)) {
      return this.project.virtualToFs.get(vpath);
    }
    const cand = path.resolve(this.project.baseDir, vpath);
    return existsSync(cand) ? cand : null;
  }

  #allBreakpointsList() {
    const out = [];
    for (const [file, lines] of this.breakpointsByFile.entries()) {
      for (const line of lines) out.push({ file, line });
    }
    return out;
  }

  #terminateSession(exitCode = null) {
    if (this.terminated) return;
    this.terminated = true;
    if (exitCode !== null && exitCode !== undefined) {
      this.#event("exited", { exitCode: Number(exitCode) });
    }
    this.#event("terminated");
  }

  #handleWorkerEvent(data) {
    if (!data || this.terminated) return;
    if (!data.ok) {
      this.#output("stderr", `${data.error || "debug session error"}\n`);
      this.#terminateSession(1);
      return;
    }

    if (data.status === "yielded") {
      return;
    }

    if (data.status === "exited") {
      this.#resetStopState();
      this.lastStop = data;
      this.#terminateSession(data.exit_code ?? 0);
      return;
    }

    if (data.status === "stopped") {
      this.#resetStopState();
      this.lastStop = null;
      this.#terminateSession(null);
      return;
    }

    if (data.status === "paused" || data.status === "faulted") {
      this.#resetStopState();
      this.lastStop = data;
      if (data.variables) {
        this.frameVarCache.set(0, data.variables);
      }
      if (data.status === "faulted") {
        const where = data.location ? `${data.location.file}:${data.location.line}: ` : "";
        this.#output("stderr", `Runtime fault: ${where}${data.error}\n`);
        this.#event("stopped", {
          reason: "exception",
          description: "Runtime fault",
          text: data.error || "Runtime fault",
          threadId: THREAD_ID,
          allThreadsStopped: true,
        });
      } else {
        const reasonMap = {
          entry: "entry",
          breakpoint: "breakpoint",
          step: "step",
          pause: "pause",
        };
        this.#event("stopped", {
          reason: reasonMap[data.reason] || "pause",
          threadId: THREAD_ID,
          allThreadsStopped: true,
        });
      }
    }
  }

  async handleMessage(message) {
    if (!message || message.type !== "request") return;
    try {
      await this.#dispatch(message);
    } catch (err) {
      this.#fail(message, err instanceof Error ? err.message : String(err));
    }
  }

  async #dispatch(req) {
    const args = req.arguments || {};
    switch (req.command) {
      case "initialize":
        this.#respond(req, {
          supportsConfigurationDoneRequest: true,
          supportsEvaluateForHovers: true,
          supportsBreakpointLocationsRequest: true,
          supportsTerminateRequest: true,
          supportsExceptionInfoRequest: true,
          supportsSingleThreadExecutionRequests: true,
          supportsFunctionBreakpoints: false,
          supportsConditionalBreakpoints: false,
          supportsStepBack: false,
        });
        return;

      case "launch":
        await this.#onLaunch(req, args);
        return;

      case "setBreakpoints":
        await this.#onSetBreakpoints(req, args);
        return;

      case "breakpointLocations":
        this.#onBreakpointLocations(req, args);
        return;

      case "setExceptionBreakpoints":
        this.#respond(req, { breakpoints: [] });
        return;

      case "configurationDone":
        this.#respond(req);
        if (this.debugWorker && !this.begun) {
          this.begun = true;
          const startAction = this.launchArgs?.stopOnEntry ? "pause" : "continue";
          this.debugWorker.sendAction("begin", {
            startAction,
            breakpoints: this.#allBreakpointsList(),
          });
        }
        return;

      case "threads":
        this.#respond(req, {
          threads: [{ id: THREAD_ID, name: "badc SSA VM" }],
        });
        return;

      case "stackTrace":
        this.#onStackTrace(req, args);
        return;

      case "scopes":
        await this.#onScopes(req, args);
        return;

      case "variables":
        await this.#onVariables(req, args);
        return;

      case "evaluate":
        await this.#onEvaluate(req, args);
        return;

      case "exceptionInfo":
        this.#respond(req, {
          exceptionId: "badc-runtime-fault",
          description: this.lastStop?.error || "Runtime fault",
          breakMode: "always",
        });
        return;

      case "continue":
        this.#respond(req, { allThreadsContinued: true });
        this.#resumeWith("continue");
        return;

      case "next":
        this.#respond(req);
        this.#resumeWith("step_over");
        return;

      case "stepIn":
        this.#respond(req);
        this.#resumeWith("step_into");
        return;

      case "stepOut":
        this.#respond(req);
        this.#resumeWith("step_out");
        return;

      case "pause":
        this.#respond(req);
        if (this.debugWorker) this.debugWorker.sendAction("pause");
        return;

      case "terminate":
      case "disconnect":
        this.#respond(req);
        await this.dispose();
        return;

      default:
        this.#fail(req, `Unsupported DAP command: ${req.command}`);
    }
  }

  #resumeWith(op) {
    if (!this.debugWorker || this.terminated) return;
    if (this.lastStop?.status === "faulted") {
      this.#terminateSession(1);
      return;
    }
    this.#resetStopState();
    this.debugWorker.sendAction(op);
  }

  async #onLaunch(req, args) {
    this.launchArgs = args;
    const dirtyBuffers = this.getDirtyBuffers ? this.getDirtyBuffers() : null;

    if (Array.isArray(args.inlineFiles) && args.inlineFiles.length > 0) {
      const virtualToFs = new Map();
      const fsToVirtual = new Map();
      for (const f of args.inlineFiles) {
        if (f.fsPath) {
          const abs = path.resolve(f.fsPath);
          virtualToFs.set(f.name, abs);
          fsToVirtual.set(abs, f.name);
        }
      }
      this.project = {
        baseDir: args.cwd || process.cwd(),
        activeFile: args.inlineFiles[0].name,
        files: args.inlineFiles.map((f) => ({ name: f.name, content: f.content })),
        virtualToFs,
        fsToVirtual,
      };
    } else {
      const rawIncludes = Array.isArray(args.includePaths) ? args.includePaths : this.defaultIncludePaths;
      const baseDir = args.program ? path.dirname(path.resolve(args.program)) : args.cwd || process.cwd();
      const includePaths = resolvePathList(rawIncludes, { workspaceRoot: args.cwd || null, baseDir });
      this.project = collectProject({
        activeFilePath: args.program || null,
        workspaceRoot: args.cwd || null,
        scope: args.projectScope || "directory",
        explicitFiles: Array.isArray(args.files) && args.files.length > 0 ? args.files : null,
        includePaths,
        dirtyBuffers,
      });
    }

    const target = args.target || this.defaultTarget;
    const flags = prependCompilerFlags(
      buildDebugFlags({
        flags: args.flags !== undefined ? args.flags : this.defaultFlags,
        trackPointers: Boolean(args.trackPointers),
        trace: Boolean(args.trace),
        args: args.args,
      }),
      { virtualIncludeDirs: this.project.virtualIncludeDirs || [] }
    );

    this.debugWorker = await this.wasmClient.createDebugWorker();
    this.debugWorker.onStream((fd, text) => {
      this.#output(fd === 2 ? "stderr" : "stdout", text);
    });

    const ready = await this.debugWorker.start({
      target,
      flags,
      files: this.project.files,
    });

    for (const d of ready.diagnostics || []) {
      const cat = d.severity === "error" ? "stderr" : "console";
      this.#output(cat, `${d.rendered || d.text}\n`);
    }

    if (!ready.ok) {
      await this.debugWorker.dispose();
      this.debugWorker = null;
      this.#fail(req, ready.error || "Compilation failed");
      this.#terminateSession(1);
      return;
    }

    // Fetch breakable lines before signaling `initialized`.
    const bl = await this.debugWorker.request("breakable_lines").catch(() => null);
    if (bl?.ok && bl.lines) {
      this.breakableLines = bl.lines;
    }

    this.debugWorker.onEvent((data) => this.#handleWorkerEvent(data));
    this.#respond(req);
    this.#event("initialized");
  }

  async #onSetBreakpoints(req, args) {
    const vfile = this.#sourceToVirtual(args.source);
    const requested = Array.isArray(args.breakpoints)
      ? args.breakpoints.map((b) => Number(b.line) || 0)
      : Array.isArray(args.lines)
        ? args.lines.map((l) => Number(l) || 0)
        : [];

    if (requested.length === 0) {
      this.breakpointsByFile.delete(vfile);
    } else {
      this.breakpointsByFile.set(vfile, requested);
    }

    if (!this.debugWorker) {
      this.#respond(req, {
        breakpoints: requested.map((line) => ({ verified: false, line, source: args.source })),
      });
      return;
    }

    const reply = await this.debugWorker.request("set_breakpoints", {
      breakpoints: this.#allBreakpointsList(),
    });
    if (!reply?.ok) {
      this.#respond(req, {
        breakpoints: requested.map((line) => ({ verified: false, line, source: args.source })),
      });
      return;
    }

    // Match resolved breakpoints back to the requested lines for `vfile` in order.
    const byKey = new Map();
    for (const bp of reply.breakpoints || []) {
      if (bp.file === vfile) {
        byKey.set(bp.requested_line, bp);
      }
    }
    const breakpoints = requested.map((line) => {
      const res = byKey.get(line);
      if (!res) return { verified: false, line, source: args.source };
      return {
        verified: Boolean(res.verified),
        line: res.resolved_line ?? res.requested_line,
        source: args.source,
      };
    });
    this.#respond(req, { breakpoints });
  }

  #onBreakpointLocations(req, args) {
    const vfile = this.#sourceToVirtual(args.source);
    const start = Number(args.line) || 1;
    const end = Number(args.endLine) || start;
    const allLines = this.breakableLines[vfile] || [];
    const matched = allLines.filter((ln) => ln >= start && ln <= end).map((line) => ({ line }));
    this.#respond(req, { breakpoints: matched });
  }

  #onStackTrace(req, args) {
    const frames = this.lastStop?.frames || [];
    const startFrame = Number(args.startFrame) || 0;
    const levels = Number(args.levels) || frames.length;
    const slice = frames.slice(startFrame, startFrame + levels);

    const dapFrames = slice.map((f) => {
      const dapId = f.index + 1;
      this.frameIdToIndex.set(dapId, f.index);
      const fsPath = this.#virtualToFs(f.file);
      const source = f.file
        ? {
            name: path.basename(f.file),
            ...(fsPath ? { path: fsPath } : {}),
            presentationHint: f.is_user ? "normal" : "deemphasize",
          }
        : undefined;
      return {
        id: dapId,
        name: f.function || "<anonymous>",
        source,
        line: f.line || 0,
        column: 1,
        presentationHint: f.is_user ? "normal" : "subtle",
      };
    });

    this.#respond(req, {
      stackFrames: dapFrames,
      totalFrames: frames.length,
    });
  }

  async #getFrameVariables(frameId) {
    const frameIndex = this.frameIdToIndex.has(frameId) ? this.frameIdToIndex.get(frameId) : 0;
    if (this.frameVarCache.has(frameIndex)) {
      return this.frameVarCache.get(frameIndex);
    }
    if (!this.debugWorker) return { params: [], locals: [], globals: [] };
    const reply = await this.debugWorker.request("frame_vars", { frameIndex });
    const vars = reply?.ok && reply.variables ? reply.variables : { params: [], locals: [], globals: [] };
    this.frameVarCache.set(frameIndex, vars);
    return vars;
  }

  async #onScopes(req, args) {
    const vars = await this.#getFrameVariables(args.frameId);
    const scopes = [];
    const pushScope = (name, hint, items) => {
      if (!items || items.length === 0) return;
      scopes.push({
        name,
        presentationHint: hint,
        variablesReference: this.#allocHandle({ kind: "list", items }),
        namedVariables: items.length,
        expensive: false,
      });
    };
    pushScope("Parameters", "arguments", vars.params);
    pushScope("Locals", "locals", vars.locals);
    pushScope("Globals", "globals", vars.globals);
    this.#respond(req, { scopes });
  }

  async #onVariables(req, args) {
    const handle = this.varHandles.get(args.variablesReference);
    if (!handle) {
      this.#respond(req, { variables: [] });
      return;
    }
    let items = [];
    if (handle.kind === "list") {
      items = handle.items;
    } else if (handle.kind === "expand") {
      if (handle.cached) {
        items = handle.cached;
      } else if (this.debugWorker) {
        const reply = await this.debugWorker.request("expand", { expand: handle.expand });
        items = reply?.ok && Array.isArray(reply.children) ? reply.children : [];
        handle.cached = items;
      }
    }
    this.#respond(req, {
      variables: items.map((v) => this.#toDapVariable(v)),
    });
  }

  async #resolveChildren(node) {
    if (Array.isArray(node.children) && node.children.length > 0) {
      return node.children;
    }
    if (node.expand && this.debugWorker) {
      const reply = await this.debugWorker.request("expand", { expand: node.expand });
      if (reply?.ok && Array.isArray(reply.children)) {
        return reply.children;
      }
    }
    return [];
  }

  async #onEvaluate(req, args) {
    const expr = String(args.expression || "").trim();
    if (!expr) {
      this.#fail(req, "Empty expression");
      return;
    }
    const parsed = parseEvalPath(expr);
    if (!parsed) {
      this.#fail(req, `Cannot evaluate \`${expr}\` (supports variables, .field, ->field, [index], *ptr, &var)`);
      return;
    }

    const fv = await this.#getFrameVariables(args.frameId);
    let node =
      (fv.params || []).find((v) => v.name === parsed.root) ||
      (fv.locals || []).find((v) => v.name === parsed.root) ||
      (fv.globals || []).find((v) => v.name === parsed.root);

    // Support Modula-2 (`Module.var`) or C3 (`mod::var`) globals by full or suffix match.
    let stepOffset = 0;
    if (!node && parsed.steps.length > 0 && parsed.steps[0].kind === "field" && !parsed.steps[0].viaArrow) {
      const dotted = `${parsed.root}.${parsed.steps[0].name}`;
      const found = (fv.globals || []).find((v) => v.name === dotted);
      if (found) {
        node = found;
        stepOffset = 1;
      }
    }
    if (!node) {
      node = (fv.globals || []).find(
        (v) => v.name.endsWith(`::${parsed.root}`) || v.name.endsWith(`.${parsed.root}`)
      );
    }
    if (!node) {
      this.#fail(req, `Identifier \`${parsed.root}\` not found in current frame`);
      return;
    }

    for (let i = stepOffset; i < parsed.steps.length; i++) {
      const step = parsed.steps[i];
      const kids = await this.#resolveChildren(node);
      if (step.kind === "field") {
        const next = kids.find((c) => c.name === step.name);
        if (!next) {
          this.#fail(req, `Field \`${step.name}\` not found`);
          return;
        }
        node = next;
      } else if (step.kind === "index") {
        const key = `[${step.index}]`;
        const next = kids.find((c) => c.name === key);
        if (!next) {
          this.#fail(req, `Element ${key} not available`);
          return;
        }
        node = next;
      } else if (step.kind === "deref") {
        if (kids.length === 0) {
          this.#fail(req, `Cannot dereference \`${node.name}\``);
          return;
        }
        if (kids.length === 1 && (kids[0].name.startsWith("*") || kids[0].name === "[0]")) {
          node = kids[0];
        } else {
          node = {
            name: `*${node.name}`,
            type_name: node.type_name ? node.type_name.replace(/\s*\*$/, "") : "",
            value: summarizeChildren(kids),
            addr: node.addr,
            children: kids,
            expand: null,
          };
        }
      }
    }

    if (parsed.addrOf) {
      if (typeof node.addr !== "number") {
        this.#fail(req, `Address of \`${expr}\` is unavailable`);
        return;
      }
      this.#respond(req, {
        result: `0x${node.addr.toString(16)}`,
        type: node.type_name ? `${node.type_name} *` : "void *",
        variablesReference: 0,
      });
      return;
    }

    const dapVar = this.#toDapVariable(node);
    this.#respond(req, {
      result: dapVar.value,
      type: dapVar.type,
      variablesReference: dapVar.variablesReference,
      memoryReference: dapVar.memoryReference,
    });
  }

  async dispose() {
    this.terminated = true;
    this.#resetStopState();
    if (this.debugWorker) {
      const w = this.debugWorker;
      this.debugWorker = null;
      w.sendAction("stop");
      await w.dispose();
    }
  }
}
