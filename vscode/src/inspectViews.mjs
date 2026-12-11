// Live side-by-side Assembly (-S), SSA IR, and Preprocessed (-E) views with
// bidirectional source <-> output line highlighting powered by playground's
// `asm_line_map` and `ssa_line_map`.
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
import { collectProject } from "./projectCollector.mjs";

export const INSPECT_SCHEMES = Object.freeze({
  asm: "badc-asm",
  ssa: "badc-ssa",
  pp: "badc-pp",
});

/**
 * Build fast bidirectional line indices from `asm_line_map` / `ssa_line_map`:
 * `{ files: string[], rows: [outLine0Based, fileIdx, srcLine1Based][] }`.
 */
export function buildLineMapIndex(lineMap) {
  const srcToOut = new Map();
  const outToSrc = new Map();
  if (!lineMap || !Array.isArray(lineMap.files) || !Array.isArray(lineMap.rows)) {
    return { srcToOut, outToSrc };
  }
  for (const row of lineMap.rows) {
    if (!Array.isArray(row) || row.length < 3) continue;
    const [outLine, fileIdx, srcLine] = row;
    const file = lineMap.files[fileIdx];
    if (!file || srcLine <= 0) continue;
    const key = `${file}:${srcLine}`;
    if (!srcToOut.has(key)) srcToOut.set(key, []);
    srcToOut.get(key).push(outLine);
    if (!outToSrc.has(outLine)) outToSrc.set(outLine, { file, line: srcLine });
  }
  return { srcToOut, outToSrc };
}

export function lookupOutputLines(index, file, srcLine1Based) {
  if (!index || !file || !srcLine1Based) return [];
  const exact = index.srcToOut.get(`${file}:${srcLine1Based}`);
  if (exact && exact.length > 0) return exact;
  const base = path.basename(file);
  for (const [key, lines] of index.srcToOut.entries()) {
    const colon = key.lastIndexOf(":");
    if (colon < 0) continue;
    if (Number(key.slice(colon + 1)) !== srcLine1Based) continue;
    const f = key.slice(0, colon);
    if (f === base || path.basename(f) === base) return lines;
  }
  return [];
}

export class BadcInspectManager {
  constructor({ vscode, wasmClient, diagnosticsManager, getSessionState }) {
    this.vscode = vscode;
    this.wasmClient = wasmClient;
    this.diagnosticsManager = diagnosticsManager;
    this.getSessionState = getSessionState;

    this.onDidChangeEmitter = new vscode.EventEmitter();
    this.onDidChange = this.onDidChangeEmitter.event;

    // viewUriString -> { mode, sourceUri, content, lineIndex, project }
    this.views = new Map();
    this.refreshTimers = new Map();

    this.highlightDecoration = vscode.window.createTextEditorDecorationType({
      isWholeLine: true,
      backgroundColor: new vscode.ThemeColor("editor.rangeHighlightBackground"),
      overviewRulerColor: new vscode.ThemeColor("editorOverviewRuler.findMatchForeground"),
      overviewRulerLane: vscode.OverviewRulerLane?.Center ?? 2,
    });
  }

  viewUriFor(mode, sourceUri) {
    const scheme = INSPECT_SCHEMES[mode];
    const base = sourceUri.scheme === "file" ? path.basename(sourceUri.fsPath) : "untitled";
    const ext = mode === "asm" ? ".s" : mode === "ssa" ? ".ssa" : ".i";
    const encoded = encodeURIComponent(sourceUri.toString());
    return this.vscode.Uri.parse(`${scheme}:/${base}${ext}?src=${encoded}`);
  }

  async openView(mode, editorOrUri) {
    let sourceUri = null;
    if (editorOrUri?.fsPath || editorOrUri?.scheme) {
      sourceUri = editorOrUri;
    } else if (editorOrUri?.document?.uri) {
      sourceUri = editorOrUri.document.uri;
    } else {
      sourceUri = this.vscode.window.activeTextEditor?.document?.uri || null;
    }

    if (!sourceUri) {
      this.vscode.window.showWarningMessage("Open a C, Modula-2, Hare, C3, or Assembly file first.");
      return null;
    }

    const doc = await this.vscode.workspace.openTextDocument(sourceUri);
    if (!isSupportedDocument(doc)) {
      this.vscode.window.showWarningMessage("Active document is not a supported badc source file.");
      return null;
    }

    const viewUri = this.viewUriFor(mode, sourceUri);
    this.views.set(viewUri.toString(), {
      mode,
      sourceUri,
      content: `; Compiling ${path.basename(sourceUri.fsPath || "source")}...\n`,
      lineIndex: buildLineMapIndex(null),
      project: null,
    });

    await this.refreshView(viewUri);
    const outDoc = await this.vscode.workspace.openTextDocument(viewUri);
    const targetLang = mode === "asm" ? "badc-asm" : mode === "ssa" ? "badc-ssa" : "c";
    if (typeof this.vscode.languages.setTextDocumentLanguage === "function" && outDoc.languageId !== targetLang) {
      await this.vscode.languages.setTextDocumentLanguage(outDoc, targetLang).catch(() => {});
    }
    const editor = await this.vscode.window.showTextDocument(outDoc, {
      viewColumn: this.vscode.ViewColumn.Beside,
      preserveFocus: true,
      preview: false,
    });
    this.syncHighlightsForActiveEditor(this.vscode.window.activeTextEditor);
    return editor;
  }

  async refreshView(viewUri) {
    const entry = this.views.get(viewUri.toString());
    if (!entry) return;

    let doc;
    try {
      doc = await this.vscode.workspace.openTextDocument(entry.sourceUri);
    } catch {
      return;
    }

    const settings = readSettings(this.vscode);
    const session = this.getSessionState();
    const target = session.target || settings.target;
    const optimize = session.optimize !== undefined ? session.optimize : settings.optimize;
    const lang = getDocumentBadcLang(doc);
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
    const flags = prependCompilerFlags(composeFlags(settings.flags, optimize), {
      virtualIncludeDirs: project.virtualIncludeDirs,
    });

    try {
      const res = await this.wasmClient.run({
        mode: entry.mode,
        target,
        flags,
        binaryKind: "obj",
        files: project.files,
        activeFile: project.activeFile,
        timeoutMs: 15000,
      });

      if (this.diagnosticsManager) {
        this.diagnosticsManager.applyDiagnostics(project, res.meta.diagnostics || [], doc.uri);
      }

      const header = `; badc ${entry.mode} | target=${res.meta.target || target} | flags=${flags} | ${res.meta.compile_ms.toFixed(1)} ms\n`;
      if (!res.meta.ok) {
        const errLines = (res.meta.diagnostics || []).map((d) => `; ${d.rendered || d.text}`);
        if (errLines.length === 0 && res.meta.error) errLines.push(`; ${res.meta.error}`);
        entry.content = `${header};\n${errLines.join("\n")}\n`;
        entry.lineIndex = buildLineMapIndex(null);
      } else if (entry.mode === "asm") {
        // Offset lineMap rows by 1 for the header line we prepend.
        entry.content = `${header}${res.meta.asm || "; (empty listing)\n"}`;
        entry.lineIndex = buildLineMapIndex(shiftLineMap(res.meta.asm_line_map, 1));
      } else if (entry.mode === "ssa") {
        entry.content = `${header}${res.meta.ssa || "; (empty SSA dump)\n"}`;
        entry.lineIndex = buildLineMapIndex(shiftLineMap(res.meta.ssa_line_map, 1));
      } else {
        entry.content = `/* badc -E | target=${res.meta.target || target} | flags=${flags} */\n${res.meta.pp || ""}`;
        entry.lineIndex = buildLineMapIndex(null);
      }
      entry.project = project;
    } catch (err) {
      entry.content = `; Error: ${err instanceof Error ? err.message : String(err)}\n`;
      entry.lineIndex = buildLineMapIndex(null);
    }

    this.onDidChangeEmitter.fire(viewUri);
    this.syncHighlightsForActiveEditor(this.vscode.window.activeTextEditor);
  }

  scheduleRefreshForSource(sourceUri, delayMs = 350) {
    const srcStr = sourceUri?.toString();
    for (const [viewKey, entry] of this.views.entries()) {
      const matches = !srcStr || entry.sourceUri.toString() === srcStr ||
        (entry.project && sourceUri.scheme === "file" && entry.project.fsToVirtual.has(path.resolve(sourceUri.fsPath)));
      if (!matches) continue;
      if (this.refreshTimers.has(viewKey)) clearTimeout(this.refreshTimers.get(viewKey));
      this.refreshTimers.set(
        viewKey,
        setTimeout(() => {
          this.refreshTimers.delete(viewKey);
          this.refreshView(this.vscode.Uri.parse(viewKey));
        }, delayMs)
      );
    }
  }

  refreshAll() {
    this.scheduleRefreshForSource(null, 0);
  }

  provideTextDocumentContent(uri) {
    return this.views.get(uri.toString())?.content || "";
  }

  syncHighlightsForActiveEditor(editor) {
    if (!editor) return;
    const visible = this.vscode.window.visibleTextEditors || [];
    const doc = editor.document;
    const uriStr = doc.uri.toString();

    // Case 1: cursor is inside an inspect view (badc-asm / badc-ssa) -> highlight source line.
    if (this.views.has(uriStr)) {
      const entry = this.views.get(uriStr);
      const outLine = editor.selection.active.line;
      const mapped = entry.lineIndex.outToSrc.get(outLine);
      for (const other of visible) {
        if (other === editor) continue;
        if (mapped && this.#editorMatchesVirtualFile(other, entry, mapped.file)) {
          const ln = Math.max(0, Math.min(other.document.lineCount - 1, mapped.line - 1));
          const range = new this.vscode.Range(ln, 0, ln, 0);
          other.setDecorations(this.highlightDecoration, [range]);
          if (typeof other.revealRange === "function") {
            other.revealRange(range, this.vscode.TextEditorRevealType?.InCenterIfOutsideViewport);
          }
        } else if (other.document.uri.toString() === entry.sourceUri.toString()) {
          other.setDecorations(this.highlightDecoration, []);
        }
      }
      return;
    }

    // Case 2: cursor is inside a source editor -> highlight generated asm/ssa lines.
    const srcLine1 = editor.selection.active.line + 1;
    for (const other of visible) {
      const entry = this.views.get(other.document.uri.toString());
      if (!entry) continue;
      const vfile = this.#virtualFileForEditor(editor, entry);
      if (!vfile) {
        other.setDecorations(this.highlightDecoration, []);
        continue;
      }
      const outLines = lookupOutputLines(entry.lineIndex, vfile, srcLine1);
      const ranges = outLines
        .filter((ln) => ln >= 0 && ln < other.document.lineCount)
        .map((ln) => new this.vscode.Range(ln, 0, ln, 0));
      other.setDecorations(this.highlightDecoration, ranges);
      if (ranges.length > 0 && typeof other.revealRange === "function") {
        other.revealRange(ranges[0], this.vscode.TextEditorRevealType?.InCenterIfOutsideViewport);
      }
    }
  }

  #virtualFileForEditor(editor, entry) {
    if (!entry.project) return null;
    if (editor.document.uri.scheme === "file") {
      const abs = path.resolve(editor.document.uri.fsPath);
      if (entry.project.fsToVirtual.has(abs)) return entry.project.fsToVirtual.get(abs);
    }
    if (editor.document.uri.toString() === entry.sourceUri.toString()) {
      return entry.project.activeFile;
    }
    return null;
  }

  #editorMatchesVirtualFile(editor, entry, vfile) {
    const mapped = this.#virtualFileForEditor(editor, entry);
    if (!mapped) return false;
    return mapped === vfile || path.basename(mapped) === path.basename(vfile);
  }

  handleClosedDocument(doc) {
    const key = doc?.uri?.toString();
    if (key && this.views.has(key)) {
      this.views.delete(key);
      if (this.refreshTimers.has(key)) {
        clearTimeout(this.refreshTimers.get(key));
        this.refreshTimers.delete(key);
      }
    }
  }

  dispose() {
    for (const t of this.refreshTimers.values()) clearTimeout(t);
    this.refreshTimers.clear();
    this.highlightDecoration.dispose();
    this.onDidChangeEmitter.dispose();
  }
}

function shiftLineMap(lineMap, delta) {
  if (!lineMap || !Array.isArray(lineMap.rows)) return lineMap;
  return {
    files: lineMap.files,
    rows: lineMap.rows.map(([outLine, fileIdx, srcLine]) => [outLine + delta, fileIdx, srcLine]),
  };
}
