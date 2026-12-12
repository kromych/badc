// Diagnostics: check requests -- each unit through its front end, nothing
// emitted or run -- on save or as the text changes, their findings in the
// Problems panel; an "Explain" quick fix opens a diagnostic's catalog entry.
import { DOCUMENT_SELECTOR, isSupportedDocument, supports } from "./languages.mjs";
import { prepareRequest, readSettings } from "./settings.mjs";

export const EXPLAIN_SCHEME = "badc-explain";
const REQUEST_TIMEOUT_MS = 10000;
const TYPING_DELAY_MS = 400;
const SELECTOR = /^[A-Za-z0-9_-]+$/;

function severity(vscode, word) {
  const S = vscode.DiagnosticSeverity;
  return { error: S.Error, warning: S.Warning, note: S.Information }[word] ?? S.Warning;
}

// The text of `line` in the open document at `uri`, from `column` or its
// first character that is not a blank; the whole line when it is not open.
function lineRange(vscode, uri, line, column) {
  const doc = vscode.workspace.textDocuments.find((d) => d.uri.toString() === uri.toString());
  if (!doc || line >= doc.lineCount) return new vscode.Range(line, Math.max(0, (column || 1) - 1), line + 1, 0);
  const text = doc.lineAt(line).text;
  const start = column > 0 ? Math.min(column - 1, text.length) : text.length - text.trimStart().length;
  return new vscode.Range(line, start, line, text.length);
}

export class Diagnostics {
  constructor(ctx) {
    this.ctx = ctx;
    this.vscode = ctx.vscode;
    this.collection = ctx.vscode.languages.createDiagnosticCollection("badc");
    this.timers = new Map();
    this.serials = new Map();
  }

  get enabled() {
    return readSettings(this.vscode).diagnosticsMode !== "off";
  }

  schedule(doc, delayMs = 0) {
    if (!doc || !this.enabled || !isSupportedDocument(doc) || !supports(doc, "check")) return;
    const key = doc.uri.toString();
    clearTimeout(this.timers.get(key));
    const run = () => {
      this.timers.delete(key);
      this.check(doc);
    };
    this.timers.set(key, setTimeout(run, delayMs));
  }

  // The diagnostics of `doc`'s project, also set in the Problems panel
  // unless a later check of `doc` started meanwhile; null if the request
  // failed.
  async check(doc) {
    const key = doc.uri.toString();
    const serial = (this.serials.get(key) || 0) + 1;
    this.serials.set(key, serial);
    const req = prepareRequest(this.vscode, doc, this.ctx.session);
    const { files, activeFile } = req.project;
    try {
      const { meta } = await this.ctx.client.run({ mode: "check", target: req.target, flags: req.flags, files, activeFile, timeoutMs: REQUEST_TIMEOUT_MS });
      if (this.serials.get(key) === serial) this.apply(req.project, meta.diagnostics, doc.uri);
      return meta.diagnostics || [];
    } catch {
      return null;
    }
  }

  // Replace the diagnostics of the project's files and of `activeUri`, the
  // file an unsaved buffer's diagnostics belong to. A diagnostic in a file
  // outside the project goes to `activeUri`'s first line, naming its file.
  apply(project, diags, activeUri) {
    if (!this.enabled) return;
    const buckets = new Map([[activeUri.toString(), { uri: activeUri, list: [] }]]);
    const bucket = (uri) => {
      if (!buckets.has(uri.toString())) buckets.set(uri.toString(), { uri, list: [] });
      return buckets.get(uri.toString()).list;
    };
    for (const fsPath of project.virtualToFs.values()) bucket(this.vscode.Uri.file(fsPath));
    for (const d of diags || []) {
      const fsPath = project.virtualToFs.get(d.file);
      const known = Boolean(fsPath) || !d.file || d.file === project.activeFile;
      const uri = fsPath ? this.vscode.Uri.file(fsPath) : activeUri;
      bucket(uri).push(this.#diagnostic(d, uri, known));
    }
    for (const { uri, list } of buckets.values()) this.collection.set(uri, list);
  }

  #diagnostic(d, uri, known) {
    const { vscode } = this;
    const line = known ? Math.max(0, (Number(d.line) || 1) - 1) : 0;
    const text = known ? d.text || d.rendered : `${d.file}:${d.line}: ${d.text}`;
    const diag = new vscode.Diagnostic(lineRange(vscode, uri, line, known ? d.column : 0), text, severity(vscode, d.severity));
    diag.source = "badc";
    if (d.code || d.name) diag.code = d.code || d.name;
    return diag;
  }

  recheckVisible() {
    for (const ed of this.vscode.window.visibleTextEditors || []) this.schedule(ed.document);
  }

  dispose() {
    for (const t of this.timers.values()) clearTimeout(t);
    this.timers.clear();
    this.collection.dispose();
  }
}

// The quick fix that explains a badc diagnostic by its code.
export class ExplainActions {
  constructor(vscode) {
    this.vscode = vscode;
  }

  provideCodeActions(doc, range, context) {
    const { CodeAction, CodeActionKind } = this.vscode;
    const seen = new Set();
    return (context?.diagnostics || []).flatMap((diag) => {
      const code = diag.source === "badc" ? String(diag.code?.value ?? diag.code ?? "") : "";
      if (!code || seen.has(code)) return [];
      seen.add(code);
      const action = new CodeAction(`Explain ${code}`, CodeActionKind.QuickFix);
      action.diagnostics = [diag];
      action.command = { command: "badc.explainDiagnostic", title: action.title, arguments: [code] };
      return [action];
    });
  }
}

// `badc-explain:<selector>` documents: the catalog entry `--explain` prints.
class ExplainContent {
  constructor(client) {
    this.client = client;
  }

  async provideTextDocumentContent(uri) {
    const sel = uri.path;
    if (!SELECTOR.test(sel)) return `badc: error: \`${sel}\` is not a diagnostic code or name\n`;
    const { meta } = await this.client.run({ mode: "run", flags: `--explain ${sel}`, files: [], timeoutMs: REQUEST_TIMEOUT_MS });
    return meta.stdout || `${meta.error}\n`;
  }
}

async function explain(vscode, arg) {
  const sel = typeof arg === "string" ? arg : await vscode.window.showInputBox({
    title: "badc: Explain Diagnostic",
    prompt: "A diagnostic's code or name, such as B2001 or unused-variable",
  });
  if (!sel?.trim()) return null;
  const doc = await vscode.workspace.openTextDocument(vscode.Uri.parse(`${EXPLAIN_SCHEME}:${sel.trim()}`));
  await vscode.window.showTextDocument(doc, { viewColumn: vscode.ViewColumn.Beside, preserveFocus: true, preview: true });
  return doc.getText();
}

export function register(ctx) {
  const { vscode } = ctx;
  const diagnostics = new Diagnostics(ctx);
  ctx.diagnostics = diagnostics;
  ctx.subscribe(
    diagnostics,
    vscode.workspace.registerTextDocumentContentProvider(EXPLAIN_SCHEME, new ExplainContent(ctx.client)),
    vscode.languages.registerCodeActionsProvider(DOCUMENT_SELECTOR, new ExplainActions(vscode), {
      providedCodeActionKinds: [vscode.CodeActionKind.QuickFix],
    }),
    vscode.workspace.onDidSaveTextDocument((doc) => diagnostics.schedule(doc)),
    vscode.workspace.onDidChangeTextDocument((e) => {
      if (readSettings(vscode).diagnosticsMode === "onType") diagnostics.schedule(e.document, TYPING_DELAY_MS);
    }),
    vscode.workspace.onDidCloseTextDocument((doc) => diagnostics.collection.delete(doc.uri)),
    vscode.window.onDidChangeActiveTextEditor((ed) => diagnostics.schedule(ed?.document)),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (!e.affectsConfiguration("badc.diagnostics")) return;
      if (diagnostics.enabled) diagnostics.recheckVisible();
      else diagnostics.collection.clear();
    }),
    ctx.sessionChanged.event(() => diagnostics.recheckVisible())
  );
  ctx.command("badc.explainDiagnostic", (arg) => explain(vscode, arg));
  diagnostics.schedule(vscode.window.activeTextEditor?.document);
  return { diagnostics };
}
