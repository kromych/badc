// Run: the active file's project runs in the playground's interpreter, its
// output in the "badc Run" terminal; CodeLens offers it above each entry
// point. Runs have a worker of their own, so a stop ends the program and
// other requests do not wait for it.
import path from "node:path";
import { DOCUMENT_SELECTOR, findEntryPoints, isSupportedDocument, languageOf, supports } from "./languages.mjs";
import { prepareRequest, readSettings } from "./settings.mjs";
import { BadcWasmClient } from "./wasmClient.mjs";

const ANSI = { reset: "\x1b[0m", bold: "\x1b[1m", dim: "\x1b[2m", red: "\x1b[31m", green: "\x1b[32m", yellow: "\x1b[33m", cyan: "\x1b[36m" };

// The document a command argument names: a document, an editor, a URI, or
// the active editor's.
export async function documentFor(vscode, arg) {
  if (typeof arg?.getText === "function") return arg;
  if (arg?.document) return arg.document;
  if (arg?.scheme) return await vscode.workspace.openTextDocument(arg);
  return vscode.window.activeTextEditor?.document || null;
}

// The terminal a run writes to; Ctrl+C in it stops the run.
export class RunTerminal {
  constructor(vscode, onInterrupt) {
    this.vscode = vscode;
    this.onInterrupt = onInterrupt;
    this.writeEmitter = new vscode.EventEmitter();
    this.onDidWrite = this.writeEmitter.event;
    this.terminal = null;
    this.opened = false;
    this.pending = "";
  }

  open() {
    this.opened = true;
    if (this.pending) this.writeEmitter.fire(this.pending);
    this.pending = "";
  }

  close() {
    this.opened = false;
    this.terminal = null;
  }

  handleInput(data) {
    if (data === "\x03") this.onInterrupt();
  }

  show() {
    this.terminal ??= this.vscode.window.createTerminal({ name: "badc Run", pty: this });
    this.terminal.show(true);
  }

  write(text) {
    const out = String(text ?? "").replace(/\r?\n/g, "\r\n");
    if (this.opened) this.writeEmitter.fire(out);
    else this.pending += out;
  }

  line(text = "") {
    this.write(`${text}\n`);
  }

  dispose() {
    this.terminal?.dispose();
    this.writeEmitter.dispose();
  }
}

export class BadcRunner {
  constructor(ctx) {
    this.ctx = ctx;
    this.vscode = ctx.vscode;
    this.running = false;
    this.client = new BadcWasmClient({ extensionRoot: ctx.context.extensionPath });
    this.terminal = new RunTerminal(ctx.vscode, () => this.stop("interrupted"));
  }

  async run(arg, { trackPointers = false } = {}) {
    const { vscode } = this;
    const doc = await documentFor(vscode, arg);
    if (!isSupportedDocument(doc)) {
      vscode.window.showWarningMessage("badc: open a C, C3, Fortran, Hare, Modula-2, Rust, or Zig file to run it.");
      return null;
    }
    if (!supports(doc, "run")) {
      vscode.window.showWarningMessage("badc: assembly does not run in the interpreter; build it instead.");
      return null;
    }
    if (this.running) await this.stop("restarted");

    const req = prepareRequest(vscode, doc, this.ctx.session, { prefix: trackPointers ? ["--track-pointers"] : [] });
    const t = this.terminal;
    t.show();
    const name = doc.uri.scheme === "file" ? path.basename(doc.uri.fsPath) : req.project.activeFile;
    t.line(`${ANSI.cyan}${ANSI.bold}> badc --interp --target=${req.target} ${req.flags} ${name}${ANSI.reset}`);
    for (const f of req.project.skipped) t.line(`${ANSI.yellow}not sent (past the project caps): ${f}${ANSI.reset}`);

    this.running = true;
    await vscode.commands.executeCommand("setContext", "badc.isRunning", true);
    let atLineStart = true;
    try {
      const { meta } = await this.client.run({
        mode: "run",
        target: req.target,
        flags: req.flags,
        files: req.project.files,
        activeFile: req.project.activeFile,
        timeoutMs: req.settings.runTimeoutSeconds * 1000,
        onStream: (fd, text) => {
          atLineStart = text.endsWith("\n");
          t.write(fd === 2 ? `${ANSI.red}${text}${ANSI.reset}` : text);
        },
      });
      this.ctx.diagnostics?.apply(req.project, meta.diagnostics, doc.uri);
      if (!atLineStart) t.line();
      for (const d of meta.diagnostics || []) {
        t.line(`${d.severity === "error" ? ANSI.red : ANSI.yellow}${d.rendered || d.text}${ANSI.reset}`);
      }
      const times = `compile ${meta.compile_ms.toFixed(1)} ms${meta.ok ? `, run ${meta.run_ms.toFixed(1)} ms` : ""}`;
      if (!meta.ok) {
        if (meta.error && !(meta.diagnostics || []).some((d) => d.rendered === meta.error)) {
          t.line(`${ANSI.red}${meta.error}${ANSI.reset}`);
        }
        t.line(`${ANSI.red}${ANSI.bold}[failed]${ANSI.reset} ${ANSI.dim}(${times})${ANSI.reset}\n`);
      } else {
        const code = meta.exit_code ?? 0;
        t.line(`${code === 0 ? ANSI.green : ANSI.yellow}${ANSI.bold}[exit ${code}]${ANSI.reset} ${ANSI.dim}(${times})${ANSI.reset}\n`);
      }
      return meta;
    } catch (err) {
      if (!atLineStart) t.line();
      t.line(`${err?.cancelled ? ANSI.yellow : ANSI.red}[stopped] ${err?.message || err}${ANSI.reset}\n`);
      return null;
    } finally {
      this.running = false;
      await vscode.commands.executeCommand("setContext", "badc.isRunning", false);
    }
  }

  stop(reason = "stopped") {
    return this.client.cancelActive(reason);
  }

  dispose() {
    this.terminal.dispose();
    return this.client.dispose();
  }
}

// Lenses above each entry point; features add theirs with `lenses`.
export class EntryCodeLens {
  constructor(vscode) {
    this.vscode = vscode;
    this.changed = new vscode.EventEmitter();
    this.onDidChangeCodeLenses = this.changed.event;
    this.lenses = [];
  }

  add(title, tooltip, command, mode) {
    this.lenses.push({ title, tooltip, command, mode });
  }

  provideCodeLenses(doc) {
    const lang = languageOf(doc);
    if (!readSettings(this.vscode).codeLens || !lang) return [];
    return findEntryPoints(doc.getText(), lang.id).flatMap(({ line, label }) =>
      this.lenses
        .filter((l) => supports(doc, l.mode))
        .map((l) => {
          const range = new this.vscode.Range(line, 0, line, 0);
          return new this.vscode.CodeLens(range, { title: l.title, tooltip: `${l.tooltip} ${label}`, command: l.command, arguments: [doc.uri] });
        })
    );
  }

  dispose() {
    this.changed.dispose();
  }
}

export function register(ctx) {
  const { vscode } = ctx;
  const runner = new BadcRunner(ctx);
  ctx.codeLens = new EntryCodeLens(vscode);
  ctx.codeLens.add("$(play) Run", "Run", "badc.runFile", "run");
  ctx.subscribe(
    runner,
    ctx.codeLens,
    vscode.languages.registerCodeLensProvider(DOCUMENT_SELECTOR, ctx.codeLens),
    vscode.workspace.onDidChangeConfiguration((e) => e.affectsConfiguration("badc.codeLens") && ctx.codeLens.changed.fire())
  );
  ctx.command("badc.runFile", (arg) => runner.run(arg));
  ctx.command("badc.runWithTrackPointers", (arg) => runner.run(arg, { trackPointers: true }));
  ctx.command("badc.stopRun", () => runner.stop("stopped"));
  return { runner };
}
