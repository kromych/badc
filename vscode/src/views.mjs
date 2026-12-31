// Assembly (-S), SSA and preprocessed (-E) views beside a source, kept
// current as the project changes; the cursor's line in a source and in an
// assembly or SSA view highlights the lines the other holds for it.
import path from "node:path";
import { isSupportedDocument, languageOf, supports } from "./languages.mjs";
import { documentFor } from "./runner.mjs";
import { prepareRequest } from "./settings.mjs";

export const VIEW_SCHEME = "badc-view";
const MODES = {
  asm: { ext: "s", language: () => "badc-asm", text: (m) => m.asm, map: (m) => m.asm_line_map },
  ssa: { ext: "ssa", language: () => "badc-ssa", text: (m) => m.ssa, map: (m) => m.ssa_line_map },
  pp: { ext: "i", language: (doc) => languageOf(doc).id, text: (m) => m.pp, map: () => null },
};
const REQUEST_TIMEOUT_MS = 15000;
const EDIT_DELAY_MS = 350;

// The rows [outLine (0-based), fileIndex, srcLine (1-based)] of an
// asm_line_map or ssa_line_map as lookups from `file:line` and back.
export function indexLineMap(lineMap) {
  const toOut = new Map();
  const toSrc = new Map();
  for (const [out, fileIndex, line] of lineMap?.rows || []) {
    const file = lineMap.files[fileIndex];
    if (!file || line <= 0) continue;
    const key = `${file}:${line}`;
    toOut.set(key, [...(toOut.get(key) || []), out]);
    if (!toSrc.has(out)) toSrc.set(out, { file, line });
  }
  return { toOut, toSrc };
}

// The view's text for a reply: the output, or the reasons there is none.
function viewText(mode, meta) {
  if (meta.ok) return MODES[mode].text(meta) || "";
  const lines = (meta.diagnostics || []).map((d) => d.rendered || d.text);
  return `${(lines.length ? lines : [meta.error]).join("\n")}\n`;
}

class Views {
  constructor(ctx) {
    this.ctx = ctx;
    this.vscode = ctx.vscode;
    this.views = new Map();
    this.timers = new Map();
    this.changed = new ctx.vscode.EventEmitter();
    this.onDidChange = this.changed.event;
    this.nextId = 1;
    this.highlight = ctx.vscode.window.createTextEditorDecorationType({
      isWholeLine: true,
      backgroundColor: new ctx.vscode.ThemeColor("editor.rangeHighlightBackground"),
      overviewRulerColor: new ctx.vscode.ThemeColor("editorOverviewRuler.findMatchForeground"),
      overviewRulerLane: ctx.vscode.OverviewRulerLane.Center,
    });
  }

  provideTextDocumentContent(uri) {
    return this.views.get(uri.toString())?.text ?? "";
  }

  #uriFor(mode, doc) {
    const src = doc.uri.toString();
    for (const v of this.views.values()) if (v.mode === mode && v.source.toString() === src) return v.uri;
    const base = doc.uri.scheme === "file" ? path.basename(doc.uri.fsPath) : languageOf(doc).filename;
    return this.vscode.Uri.parse(`${VIEW_SCHEME}:/${base}.${MODES[mode].ext}?${this.nextId++}`);
  }

  async open(mode, arg) {
    const { vscode } = this;
    const doc = await documentFor(vscode, arg);
    if (!isSupportedDocument(doc) || !supports(doc, mode)) {
      const what = { asm: "assembly", ssa: "SSA", pp: "preprocessed output" }[mode];
      vscode.window.showWarningMessage(`badc: no ${what} view for this file.`);
      return null;
    }
    const uri = this.#uriFor(mode, doc);
    const key = uri.toString();
    if (!this.views.has(key)) this.views.set(key, { mode, uri, source: doc.uri, text: "", index: indexLineMap(null), project: null });
    await this.refresh(key);
    let view = await vscode.workspace.openTextDocument(uri);
    const language = MODES[mode].language(doc);
    if (view.languageId !== language) view = await vscode.languages.setTextDocumentLanguage(view, language);
    const editor = await vscode.window.showTextDocument(view, { viewColumn: vscode.ViewColumn.Beside, preserveFocus: true, preview: false });
    this.sync(vscode.window.activeTextEditor);
    return editor;
  }

  // The source's document; a file that was closed is opened again.
  async #source(v) {
    const doc = this.vscode.workspace.textDocuments.find((d) => d.uri.toString() === v.source.toString());
    return doc || (v.source.scheme === "file" ? await this.vscode.workspace.openTextDocument(v.source) : null);
  }

  async refresh(key) {
    const v = this.views.get(key);
    const doc = v && (await this.#source(v));
    if (!doc) return;
    const req = prepareRequest(this.vscode, doc, this.ctx.session);
    const { files, activeFile } = req.project;
    try {
      const { meta } = await this.ctx.client.run({ mode: v.mode, target: req.target, flags: req.flags, files, activeFile, timeoutMs: REQUEST_TIMEOUT_MS });
      Object.assign(v, { text: viewText(v.mode, meta), index: indexLineMap(meta.ok ? MODES[v.mode].map(meta) : null), project: req.project });
    } catch (err) {
      Object.assign(v, { text: `${err?.message || err}\n`, index: indexLineMap(null) });
    }
    this.changed.fire(v.uri);
    this.sync(this.vscode.window.activeTextEditor);
  }

  // Refresh the views of `uri`'s projects, or every view, after `delayMs`.
  schedule(uri = null, delayMs = 0) {
    for (const [key, v] of this.views) {
      if (uri && !this.#covers(v, uri)) continue;
      clearTimeout(this.timers.get(key));
      const run = () => {
        this.timers.delete(key);
        this.refresh(key);
      };
      this.timers.set(key, setTimeout(run, delayMs));
    }
  }

  #covers(view, uri) {
    return view.source.toString() === uri.toString() || Boolean(uri.scheme === "file" && view.project?.fsToVirtual.has(uri.fsPath));
  }

  // The project path of `doc` in the view's project.
  #fileIn(view, doc) {
    const file = doc.uri.scheme === "file" ? view.project?.fsToVirtual.get(doc.uri.fsPath) : undefined;
    return file ?? (doc.uri.toString() === view.source.toString() ? view.project?.activeFile : undefined);
  }

  // Highlight, for the cursor's line in `editor`, the lines the visible
  // views hold for it, or in a view the source line it came from.
  sync(editor) {
    if (!editor) return;
    const own = this.views.get(editor.document.uri.toString());
    const cursor = editor.selection.active.line;
    for (const other of this.vscode.window.visibleTextEditors) {
      if (other === editor) continue;
      const lines = own ? this.#sourceLines(own, cursor, other.document) : this.#viewLines(other.document, editor.document, cursor);
      if (lines) this.#mark(other, lines);
    }
  }

  // In `doc`, a file of the view's project, the line the view's line `out`
  // comes from; null when `doc` is not in the project.
  #sourceLines(view, out, doc) {
    const file = this.#fileIn(view, doc);
    if (file === undefined) return null;
    const at = view.index.toSrc.get(out);
    return at?.file === file ? [at.line - 1] : [];
  }

  // In the view `doc` shows, the lines `src`'s `line` produced; null when
  // `doc` is not a view.
  #viewLines(doc, src, line) {
    const view = this.views.get(doc.uri.toString());
    return view ? view.index.toOut.get(`${this.#fileIn(view, src)}:${line + 1}`) || [] : null;
  }

  #mark(editor, lines) {
    const { Range, TextEditorRevealType } = this.vscode;
    const ranges = lines.filter((l) => l < editor.document.lineCount).map((l) => new Range(l, 0, l, 0));
    editor.setDecorations(this.highlight, ranges);
    if (ranges.length) editor.revealRange(ranges[0], TextEditorRevealType.InCenterIfOutsideViewport);
  }

  close(doc) {
    const key = doc.uri.toString();
    clearTimeout(this.timers.get(key));
    this.timers.delete(key);
    this.views.delete(key);
  }

  dispose() {
    for (const t of this.timers.values()) clearTimeout(t);
    this.highlight.dispose();
    this.changed.dispose();
  }
}

export function register(ctx) {
  const { vscode } = ctx;
  const views = new Views(ctx);
  ctx.subscribe(
    views,
    vscode.workspace.registerTextDocumentContentProvider(VIEW_SCHEME, views),
    vscode.workspace.onDidChangeTextDocument((e) => e.document.uri.scheme !== VIEW_SCHEME && views.schedule(e.document.uri, EDIT_DELAY_MS)),
    vscode.workspace.onDidSaveTextDocument((doc) => views.schedule(doc.uri)),
    vscode.workspace.onDidCloseTextDocument((doc) => views.close(doc)),
    vscode.window.onDidChangeTextEditorSelection((e) => views.sync(e.textEditor)),
    ctx.sessionChanged.event(() => views.schedule())
  );
  ctx.command("badc.showAsm", (arg) => views.open("asm", arg));
  ctx.command("badc.showSsa", (arg) => views.open("ssa", arg));
  ctx.command("badc.showPreprocessed", (arg) => views.open("pp", arg));
  return { views };
}
