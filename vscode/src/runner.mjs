// "Run Now" runner with an ANSI Pseudoterminal (live streaming + Ctrl+C stop)
// and CodeLens (`Run` / `Debug`) over C, Modula-2, Hare, and C3 entry points.
import path from "node:path";
import {
  collectDirtyBuffers,
  composeFlags,
  getDocumentBadcLang,
  isSupportedDocument,
  prependCompilerFlags,
  readSettings,
  resolvePathList,
  workspaceRootForUri,
} from "./config.mjs";
import { collectProject, findEntryPoints } from "./projectCollector.mjs";

const ANSI = {
  reset: "\x1b[0m",
  bold: "\x1b[1m",
  dim: "\x1b[2m",
  red: "\x1b[31m",
  green: "\x1b[32m",
  yellow: "\x1b[33m",
  cyan: "\x1b[36m",
};

function toCrlf(text) {
  return String(text ?? "").replace(/\r?\n/g, "\r\n");
}

export class BadcRunTerminal {
  constructor(vscode, onInterrupt) {
    this.vscode = vscode;
    this.onInterrupt = onInterrupt;
    this.writeEmitter = new vscode.EventEmitter();
    this.onDidWrite = this.writeEmitter.event;
    this.terminal = null;
    this.opened = false;
    this.buffer = "";
  }

  open() {
    this.opened = true;
    if (this.buffer) {
      this.writeEmitter.fire(this.buffer);
      this.buffer = "";
    }
  }

  close() {
    this.opened = false;
    this.terminal = null;
  }

  handleInput(data) {
    if (data === "\x03" && this.onInterrupt) {
      this.writeLine(`${ANSI.yellow}^C Stopping...${ANSI.reset}`);
      this.onInterrupt();
    }
  }

  ensureVisible() {
    if (!this.terminal) {
      this.terminal = this.vscode.window.createTerminal({
        name: "badc Run",
        pty: this,
      });
    }
    this.terminal.show(true);
  }

  writeRaw(text) {
    const out = toCrlf(text);
    if (this.opened) {
      this.writeEmitter.fire(out);
    } else {
      this.buffer += out;
    }
  }

  writeLine(text = "") {
    this.writeRaw(`${text}\n`);
  }

  dispose() {
    if (this.terminal) {
      this.terminal.dispose();
      this.terminal = null;
    }
    this.writeEmitter.dispose();
  }
}

export class BadcRunner {
  constructor({ vscode, wasmClient, diagnosticsManager, getSessionState }) {
    this.vscode = vscode;
    this.wasmClient = wasmClient;
    this.diagnosticsManager = diagnosticsManager;
    this.getSessionState = getSessionState;
    this.running = false;
    this.terminal = new BadcRunTerminal(vscode, () => {
      this.stop("Interrupted by user (Ctrl+C)");
    });
  }

  async resolveDocument(uriOrEditor) {
    if (uriOrEditor && typeof uriOrEditor.getText === "function") return uriOrEditor;
    if (uriOrEditor?.document) return uriOrEditor.document;
    if (uriOrEditor?.fsPath) {
      return await this.vscode.workspace.openTextDocument(uriOrEditor);
    }
    return this.vscode.window.activeTextEditor?.document || null;
  }

  async run(uriOrEditor, { trackPointers = false, trace = false, extraFlags = "" } = {}) {
    const doc = await this.resolveDocument(uriOrEditor);
    if (!doc || !isSupportedDocument(doc)) {
      this.vscode.window.showWarningMessage(
        "Open a C, Modula-2, Hare, C3, or Assembly file to run with badc."
      );
      return null;
    }

    const lang = getDocumentBadcLang(doc);
    if (lang === "asm") {
      const pick = await this.vscode.window.showInformationMessage(
        "Assembly sources (.s/.S/.asm) cannot run in the SSA interpreter. Build a native object/binary instead?",
        "Build Native Binary",
        "Show Assembly"
      );
      if (pick === "Build Native Binary") {
        await this.vscode.commands.executeCommand("badc.buildBinary");
      } else if (pick === "Show Assembly") {
        await this.vscode.commands.executeCommand("badc.showAsm");
      }
      return null;
    }

    if (this.running) {
      await this.stop("Restarting run");
    }

    const settings = readSettings(this.vscode);
    const session = this.getSessionState();
    const target = session.target || settings.target;
    const optimize = session.optimize !== undefined ? session.optimize : settings.optimize;
    const wsRoot = workspaceRootForUri(this.vscode, doc.uri);
    const baseDir = doc.uri.scheme === "file" ? path.dirname(doc.uri.fsPath) : wsRoot;
    const includePaths = resolvePathList(settings.includePaths, { workspaceRoot: wsRoot, baseDir });

    const project = collectProject({
      activeFilePath: doc.uri.scheme === "file" ? doc.uri.fsPath : null,
      activeContent: doc.getText(),
      activeLanguage: lang,
      workspaceRoot: wsRoot,
      scope: settings.projectScope,
      includePaths,
      dirtyBuffers: collectDirtyBuffers(this.vscode),
      maxFiles: settings.maxProjectFiles,
      maxBytes: settings.maxSourceKiB * 1024,
    });

    const prefix = [];
    if (trackPointers) prefix.push("--track-pointers");
    if (trace) prefix.push("--trace");
    if (extraFlags) prefix.push(extraFlags.trim());
    const composed = composeFlags(settings.flags, optimize);
    const flags = prependCompilerFlags([...prefix, composed].filter(Boolean).join(" "), {
      virtualIncludeDirs: project.virtualIncludeDirs,
    });

    this.terminal.ensureVisible();
    const label = doc.uri.scheme === "file" ? path.basename(doc.uri.fsPath) : project.activeFile;
    this.terminal.writeLine(
      `${ANSI.cyan}${ANSI.bold}> badc --interp --target=${target} ${flags.trim()} ${label}${ANSI.reset}`
    );

    this.running = true;
    await this.vscode.commands.executeCommand("setContext", "badc.isRunning", true);
    let lastStreamEndedWithNewline = true;

    try {
      const res = await this.wasmClient.run({
        mode: "run",
        target,
        flags,
        binaryKind: "exe",
        files: project.files,
        activeFile: project.activeFile,
        timeoutMs: settings.runTimeoutSeconds * 1000,
        onStream: (fd, text) => {
          if (!text) return;
          lastStreamEndedWithNewline = text.endsWith("\n");
          if (fd === 2) {
            this.terminal.writeRaw(`${ANSI.red}${text}${ANSI.reset}`);
          } else {
            this.terminal.writeRaw(text);
          }
        },
      });

      if (this.diagnosticsManager) {
        this.diagnosticsManager.applyDiagnostics(project, res.meta.diagnostics || [], doc.uri);
      }

      if (!lastStreamEndedWithNewline) this.terminal.writeLine();

      for (const d of res.meta.diagnostics || []) {
        const color = d.severity === "error" ? ANSI.red : ANSI.yellow;
        this.terminal.writeLine(`${color}${d.rendered || d.text}${ANSI.reset}`);
      }

      if (!res.meta.ok) {
        if (res.meta.error && !(res.meta.diagnostics || []).some((d) => d.rendered === res.meta.error)) {
          this.terminal.writeLine(`${ANSI.red}${res.meta.error}${ANSI.reset}`);
        }
        this.terminal.writeLine(
          `${ANSI.red}${ANSI.bold}[failed]${ANSI.reset} ${ANSI.dim}(compile ${res.meta.compile_ms.toFixed(1)} ms)${ANSI.reset}\n`
        );
      } else {
        const code = res.meta.exit_code ?? 0;
        const badgeColor = code === 0 ? ANSI.green : ANSI.yellow;
        this.terminal.writeLine(
          `${badgeColor}${ANSI.bold}[exit ${code}]${ANSI.reset} ` +
            `${ANSI.dim}(compile ${res.meta.compile_ms.toFixed(1)} ms, run ${res.meta.run_ms.toFixed(1)} ms)${ANSI.reset}\n`
        );
      }
      return res;
    } catch (err) {
      if (!lastStreamEndedWithNewline) this.terminal.writeLine();
      const color = err?.cancelled ? ANSI.yellow : ANSI.red;
      this.terminal.writeLine(`${color}[stopped] ${err instanceof Error ? err.message : String(err)}${ANSI.reset}\n`);
      return null;
    } finally {
      this.running = false;
      await this.vscode.commands.executeCommand("setContext", "badc.isRunning", false);
    }
  }

  async stop(reason = "Stopped by user") {
    await this.wasmClient.cancelActive(reason);
  }

  dispose() {
    this.terminal.dispose();
  }
}

export class BadcCodeLensProvider {
  constructor(vscode) {
    this.vscode = vscode;
    this.onDidChangeEmitter = new vscode.EventEmitter();
    this.onDidChangeCodeLenses = this.onDidChangeEmitter.event;
  }

  refresh() {
    this.onDidChangeEmitter.fire();
  }

  provideCodeLenses(document) {
    const settings = readSettings(this.vscode);
    if (!settings.codeLensEnable || !isSupportedDocument(document)) return [];
    const lang = getDocumentBadcLang(document);
    if (lang === "asm") return [];

    const entries = findEntryPoints(document.getText(), lang);
    const lenses = [];
    for (const entry of entries) {
      const range = new this.vscode.Range(entry.line, 0, entry.line, 0);
      lenses.push(
        new this.vscode.CodeLens(range, {
          title: "$(play) Run",
          tooltip: `Run ${entry.label} in badc SSA interpreter`,
          command: "badc.runFile",
          arguments: [document.uri],
        }),
        new this.vscode.CodeLens(range, {
          title: "$(debug-alt) Debug",
          tooltip: `Debug ${entry.label} with badc SSA debugger`,
          command: "badc.debugFile",
          arguments: [document.uri],
        })
      );
    }
    return lenses;
  }

  dispose() {
    this.onDidChangeEmitter.dispose();
  }
}
