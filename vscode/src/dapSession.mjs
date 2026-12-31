// A Debug Adapter Protocol session over the playground's debugger: one
// thread, the program compiled and run in a worker of its own. It does not
// use the VS Code API, so the inline adapter and the stdio server share it.
import path from "node:path";
import { collectProject } from "./project.mjs";
import { HOST_LIMITS, quoteFlag, resolvePathList } from "./settings.mjs";
import { DebugWorker } from "./wasmClient.mjs";

const THREAD_ID = 1;
const RESUME = { continue: "continue", next: "step_over", stepIn: "step_into", stepOut: "step_out" };
const STOP_REASONS = new Set(["entry", "breakpoint", "step", "pause"]);
const SCOPES = [["Parameters", "arguments", "params"], ["Locals", "locals", "locals"], ["Globals", "globals", "globals"]];

// The project and flags of a launch request; `buffer`, an unsaved
// document's {uri, languageId, text}, stands in for `program`.
export function launchProject(args, buffers = new Map()) {
  const cwd = path.resolve(args.cwd || (args.program ? path.dirname(args.program) : "."));
  const program = args.program ? path.resolve(cwd, args.program) : null;
  const project = collectProject({
    activeFilePath: program,
    activeContent: args.buffer?.text ?? null,
    languageId: args.buffer?.languageId || "c",
    workspaceRoot: cwd,
    scope: args.projectScope || "directory",
    explicitFiles: args.files?.length ? args.files : null,
    includePaths: resolvePathList(args.includePaths || [], { workspaceRoot: cwd, baseDir: program ? path.dirname(program) : cwd }),
    dirtyBuffers: buffers,
    maxFiles: HOST_LIMITS.maxProjectFiles,
    maxBytes: HOST_LIMITS.maxSourceBytes,
  });
  const words = [
    args.trackPointers ? "--track-pointers" : "",
    ...project.includeDirs.flatMap((d) => ["-I", quoteFlag(d)]),
    args.flags ?? "",
    ...(args.args?.length ? ["--", ...args.args.map(quoteFlag)] : []),
  ];
  return { project, flags: words.filter(Boolean).join(" ") };
}

// `expr` as a name, its steps (`.f`, `->f`, `[n]`, a leading `*` applied
// last), and whether a leading `&` takes its address; null otherwise.
export function parseExpression(expr) {
  const m = /^(&?)\s*(\**)\s*([A-Za-z_]\w*(?:::[A-Za-z_]\w*)*)((?:\s*(?:\.|->)\s*[A-Za-z_]\w*|\s*\[\s*\d+\s*\])*)$/.exec(
    String(expr ?? "").trim()
  );
  if (!m) return null;
  const steps = [...m[4].matchAll(/(?:\.|->)\s*([A-Za-z_]\w*)|\[\s*(\d+)\s*\]/g)].map((s) =>
    s[2] !== undefined ? `[${s[2]}]` : s[1]
  );
  return { addressOf: m[1] === "&", root: m[3], steps: [...steps, ...Array(m[2].length).fill("*")] };
}

export class DapSession {
  constructor({ extRoot, send, buffers = () => new Map() }) {
    Object.assign(this, { extRoot, sendMessage: send, buffers });
    this.seq = 1;
    this.queue = Promise.resolve();
    this.worker = null;
    this.ended = false;
    this.paths = new Map();
    this.files = new Map();
    this.breakpoints = new Map();
    this.breakable = {};
    this.#resetStop(null);
  }

  // Requests are handled one at a time, in order.
  handle(req) {
    if (req?.type !== "request") return this.queue;
    this.queue = this.queue.then(() => this.#dispatch(req));
    return this.queue;
  }

  async #dispatch(req) {
    const fn = this[`on_${req.command}`];
    try {
      if (!fn) throw new Error(`badc does not answer \`${req.command}\``);
      this.#send({ type: "response", request_seq: req.seq, command: req.command, success: true, body: (await fn.call(this, req.arguments || {})) ?? {} });
    } catch (err) {
      this.#send({ type: "response", request_seq: req.seq, command: req.command, success: false, message: err?.message || String(err) });
    }
  }

  #send(msg) {
    this.sendMessage({ seq: this.seq++, ...msg });
  }

  #event(event, body = {}) {
    this.#send({ type: "event", event, body });
  }

  #output(category, output) {
    if (output) this.#event("output", { category, output });
  }

  #resetStop(stop) {
    this.stop = stop;
    this.frameVars = new Map(stop?.variables ? [[stop.frames?.[0]?.index ?? 0, stop.variables]] : []);
    this.handles = new Map();
  }

  on_initialize() {
    return {
      supportsConfigurationDoneRequest: true,
      supportsEvaluateForHovers: true,
      supportsBreakpointLocationsRequest: true,
      supportsTerminateRequest: true,
      supportsExceptionInfoRequest: true,
    };
  }

  async on_launch(args) {
    const { project, flags } = launchProject(args, this.buffers());
    this.paths = new Map(project.virtualToFs);
    if (args.buffer?.uri && !this.paths.has(project.activeFile)) this.paths.set(project.activeFile, args.buffer.uri);
    this.files = new Map([...this.paths].map(([file, p]) => [p, file]));
    this.startAction = args.stopOnEntry ? "pause" : "continue";
    for (const f of project.skipped) this.#output("console", `not sent (past the project caps): ${f}\n`);
    const worker = await DebugWorker.start(this.extRoot);
    // The client may have gone while the worker started.
    if (this.ended) {
      await worker.dispose();
      throw new Error("the session ended");
    }
    this.worker = worker;
    this.worker.onStream = (fd, text) => this.#output(fd === 2 ? "stderr" : "stdout", text);
    const { files, activeFile } = project;
    const ready = await this.worker.compile({ target: args.target || "linux-x64", flags, files, activeFile });
    for (const d of ready.diagnostics || []) this.#output(d.severity === "error" ? "stderr" : "console", `${d.rendered || d.text}\n`);
    if (!ready.ok) {
      this.#finish(null);
      throw new Error(ready.error || "the program did not compile");
    }
    this.breakable = (await this.worker.request("breakable_lines")).lines || {};
    this.worker.onEvent = (data) => this.#onEvent(data);
    this.#event("initialized");
  }

  // The program's file `source` names: a path or a URI the project maps.
  #fileOf(source) {
    const p = source?.path;
    return p ? this.files.get(p) ?? this.files.get(path.resolve(p)) : undefined;
  }

  #allBreakpoints() {
    return [...this.breakpoints].flatMap(([file, lines]) => lines.map((line) => ({ file, line })));
  }

  async on_setBreakpoints({ source, breakpoints = [] }) {
    const file = this.#fileOf(source);
    const lines = breakpoints.map((b) => b.line);
    if (!file || !this.worker) {
      return { breakpoints: lines.map((line) => ({ verified: false, line, message: "not a file of the debugged program" })) };
    }
    this.breakpoints.set(file, lines);
    const reply = await this.worker.request("set_breakpoints", { breakpoints: this.#allBreakpoints() });
    const resolved = new Map((reply.breakpoints || []).filter((b) => b.file === file).map((b) => [b.requested_line, b]));
    return {
      breakpoints: lines.map((line) => {
        const r = resolved.get(line);
        return r?.verified ? { verified: true, line: r.resolved_line } : { verified: false, line, message: "no code on or after this line" };
      }),
    };
  }

  on_breakpointLocations({ source, line, endLine }) {
    const lines = this.breakable[this.#fileOf(source)] || [];
    return { breakpoints: lines.filter((l) => l >= line && l <= (endLine ?? line)).map((l) => ({ line: l })) };
  }

  on_setExceptionBreakpoints() {
    return {};
  }

  on_configurationDone() {
    this.worker?.send("begin", { startAction: this.startAction, breakpoints: this.#allBreakpoints() });
  }

  on_threads() {
    return { threads: [{ id: THREAD_ID, name: "main" }] };
  }

  #onEvent(data) {
    if (this.ended) return;
    if (!data.ok) {
      this.#output("stderr", `${data.error}\n`);
      this.#finish(null);
    } else if (data.status === "exited") {
      this.#finish(data.exit_code ?? 0);
    } else if (data.status === "stopped") {
      this.#finish(null);
    } else if (data.status === "paused" || data.status === "faulted") {
      this.#stopped(data);
    }
  }

  #stopped(data) {
    this.#resetStop(data);
    if (data.status === "faulted") {
      const where = data.location ? `${data.location.file}:${data.location.line}: ` : "";
      this.#output("stderr", `${where}${data.error}\n`);
      this.#event("stopped", { reason: "exception", description: "fault", text: data.error, threadId: THREAD_ID, allThreadsStopped: true });
    } else {
      const reason = STOP_REASONS.has(data.reason) ? data.reason : "pause";
      this.#event("stopped", { reason, threadId: THREAD_ID, allThreadsStopped: true });
    }
  }

  #finish(exitCode) {
    if (this.ended) return;
    this.ended = true;
    if (exitCode !== null) this.#event("exited", { exitCode });
    this.#event("terminated");
    this.worker?.dispose();
  }

  #resume(op) {
    if (this.ended) return;
    // A faulted program cannot go on.
    if (this.stop?.status === "faulted") return this.#finish(null);
    this.#resetStop(null);
    this.worker.send(op);
  }

  on_continue() {
    this.#resume(RESUME.continue);
    return { allThreadsContinued: true };
  }

  on_next() {
    this.#resume(RESUME.next);
  }

  on_stepIn() {
    this.#resume(RESUME.stepIn);
  }

  on_stepOut() {
    this.#resume(RESUME.stepOut);
  }

  on_pause() {
    if (!this.stop) this.worker?.send("pause");
  }

  on_exceptionInfo() {
    return { exceptionId: "fault", description: this.stop?.error || "", breakMode: "always" };
  }

  on_stackTrace({ startFrame = 0, levels = 0 }) {
    const frames = this.stop?.frames || [];
    const shown = frames.slice(startFrame, levels > 0 ? startFrame + levels : undefined);
    const stackFrames = shown.map((f) => ({
      id: f.index + 1,
      name: f.function || "?",
      source: this.#source(f.file),
      line: f.line || 0,
      column: 1,
      presentationHint: f.is_user ? "normal" : "subtle",
    }));
    return { stackFrames, totalFrames: frames.length };
  }

  #source(file) {
    if (!file) return undefined;
    const p = this.paths.get(file);
    return p ? { name: path.basename(file), path: p } : { name: file, presentationHint: "deemphasize" };
  }

  async #frameVariables(frameId) {
    const index = Math.max(0, (Number(frameId) || 1) - 1);
    if (!this.frameVars.has(index)) {
      const reply = this.worker ? await this.worker.request("frame_vars", { frameIndex: index }) : null;
      this.frameVars.set(index, reply?.ok ? reply.variables : {});
    }
    return this.frameVars.get(index);
  }

  // A handle for a node whose children the client asks for later.
  #handle(node) {
    const id = this.handles.size + 1;
    this.handles.set(id, node);
    return id;
  }

  #variable(v) {
    const expandable = v.children?.length > 0 || Boolean(v.expand);
    return { name: String(v.name), value: String(v.value ?? ""), type: v.type_name || undefined, variablesReference: expandable ? this.#handle(v) : 0 };
  }

  async #children(node) {
    if (node.children?.length || !node.expand || !this.worker) return node.children || [];
    const reply = await this.worker.request("expand", { expand: node.expand });
    node.children = reply.ok ? reply.children || [] : [];
    return node.children;
  }

  async on_scopes({ frameId }) {
    const vars = await this.#frameVariables(frameId);
    const scopes = SCOPES.filter(([, , key]) => vars[key]?.length).map(([name, presentationHint, key]) => ({
      name,
      presentationHint,
      variablesReference: this.#handle({ children: vars[key] }),
      expensive: false,
    }));
    return { scopes };
  }

  async on_variables({ variablesReference }) {
    const node = this.handles.get(variablesReference);
    return { variables: node ? (await this.#children(node)).map((v) => this.#variable(v)) : [] };
  }

  // The variable `name` names in the frame: a parameter, a local, or a
  // global by its name or its module-qualified name (`M.x`, `m::x`).
  #lookup(vars, root, steps) {
    const all = [...(vars.params || []), ...(vars.locals || []), ...(vars.globals || [])];
    const exact = all.find((v) => v.name === root);
    if (exact) return [exact, steps];
    const dotted = steps.length && /^\w/.test(steps[0]) ? (vars.globals || []).find((v) => v.name === `${root}.${steps[0]}`) : null;
    if (dotted) return [dotted, steps.slice(1)];
    const g = (vars.globals || []).find((v) => v.name.endsWith(`::${root}`) || v.name.endsWith(`.${root}`));
    return [g, steps];
  }

  async #step(node, step) {
    const kids = await this.#children(node);
    if (step !== "*") return kids.find((k) => k.name === step) || null;
    if (kids.length === 1 && (kids[0].name.startsWith("*") || kids[0].name === "[0]")) return kids[0];
    return kids.length ? { name: `*${node.name}`, value: `{${kids.map((k) => `${k.name}=${k.value}`).join(", ")}}`, children: kids } : null;
  }

  async on_evaluate({ expression, frameId }) {
    const parsed = parseExpression(expression);
    if (!parsed) throw new Error("only a name, its members and elements, and * and & evaluate");
    const vars = await this.#frameVariables(frameId);
    let [node, steps] = this.#lookup(vars, parsed.root, parsed.steps);
    if (!node) throw new Error(`no \`${parsed.root}\` in this frame`);
    for (const step of steps) {
      const next = await this.#step(node, step);
      if (!next) throw new Error(step === "*" ? `\`${node.name}\` does not point to a value` : `\`${node.name}\` has no \`${step}\``);
      node = next;
    }
    if (!parsed.addressOf) {
      const v = this.#variable(node);
      return { result: v.value, type: v.type, variablesReference: v.variablesReference };
    }
    if (typeof node.addr !== "number") throw new Error(`\`${expression}\` has no address`);
    return { result: `0x${node.addr.toString(16)}`, type: node.type_name ? `${node.type_name} *` : undefined, variablesReference: 0 };
  }

  async on_terminate() {
    await this.dispose();
  }

  async on_disconnect() {
    await this.dispose();
  }

  async dispose() {
    if (this.worker && !this.ended) this.worker.send("stop");
    this.#finish(null);
  }
}
