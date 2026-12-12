// The part of the VS Code API the extension uses, recording what it is
// given: commands, terminals, diagnostics, messages, documents.
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { languageIdForPath } from "../src/languages.mjs";

class EventEmitter {
  constructor() {
    this.listeners = new Set();
    this.event = (fn) => {
      this.listeners.add(fn);
      return { dispose: () => this.listeners.delete(fn) };
    };
  }
  fire(v) {
    for (const fn of [...this.listeners]) fn(v);
  }
  dispose() {
    this.listeners.clear();
  }
}

class Uri {
  constructor(scheme, fsPath, raw, query = "") {
    Object.assign(this, { scheme, fsPath, path: fsPath, query, raw });
  }
  toString() {
    return this.raw;
  }
  static file(p) {
    return new Uri("file", path.resolve(p), `file://${path.resolve(p)}`);
  }
  static parse(s) {
    const [rest, query = ""] = s.slice(s.indexOf(":") + 1).split("?");
    return new Uri(s.slice(0, s.indexOf(":")), rest, s, query);
  }
}

const record = (name) =>
  class {
    constructor(...args) {
      this.args = args;
      Object.assign(this, { [name]: args[0] });
    }
  };

export function createMockVscode(workspaceDir, settings = {}) {
  const commands = new Map();
  const providers = new Map();
  const collections = [];
  const terminals = [];
  const messages = [];
  const docs = new Map();
  const visibleEditors = [];
  const quickPicks = [];
  const inputBoxes = [];
  const saveDialogs = [];
  const openDialogs = [];
  const answers = [];
  const contexts = new Map();
  const values = { ...settings };
  const emitters = Object.fromEntries(
    ["save", "change", "close", "config", "activeEditor", "selection"].map((k) => [k, new EventEmitter()])
  );
  let activeTextEditor = null;

  function makeDoc(uri, text, languageId) {
    const doc = { uri, fileName: uri.fsPath, languageId, isDirty: false, getText: () => doc.text, lineAt: (i) => ({ text: doc.lines[i] ?? "" }) };
    doc.save = async () => (writeFileSync(uri.fsPath, doc.text), (doc.isDirty = false), true);
    doc.setText = (t) => Object.assign(doc, { text: t, lines: t.split(/\r?\n/), lineCount: t.split(/\r?\n/).length });
    return doc.setText(text);
  }

  function makeEditor(doc) {
    const decorations = new Map();
    return {
      document: doc,
      selection: { active: { line: 0, character: 0 } },
      decorations,
      setDecorations: (type, ranges) => decorations.set(type, ranges),
      revealRange() {},
    };
  }

  class Range {
    constructor(sl, sc, el, ec) {
      this.start = { line: sl, character: sc };
      this.end = { line: el, character: ec };
    }
  }

  const vscode = {
    EventEmitter,
    Uri,
    Range,
    Diagnostic: class {
      constructor(range, message, severity) {
        Object.assign(this, { range, message, severity });
      }
    },
    CodeLens: class {
      constructor(range, command) {
        Object.assign(this, { range, command });
      }
    },
    CodeAction: class {
      constructor(title, kind) {
        Object.assign(this, { title, kind });
      }
    },
    SemanticTokensLegend: class {
      constructor(tokenTypes, tokenModifiers) {
        Object.assign(this, { tokenTypes, tokenModifiers });
      }
    },
    SemanticTokens: record("data"),
    ThemeColor: record("id"),
    DebugAdapterInlineImplementation: record("implementation"),
    CustomExecution: record("callback"),
    Task: class {
      constructor(definition, scope, name, source, execution, problemMatchers) {
        Object.assign(this, { definition, scope, name, source, execution, problemMatchers });
      }
    },
    CodeActionKind: { QuickFix: "quickfix" },
    ConfigurationTarget: { Global: 1, Workspace: 2 },
    DiagnosticSeverity: { Error: 0, Warning: 1, Information: 2, Hint: 3 },
    TaskScope: { Workspace: 2 },
    TaskGroup: { Build: "build" },
    StatusBarAlignment: { Left: 1, Right: 2 },
    ViewColumn: { Beside: -2 },
    TextEditorRevealType: { InCenterIfOutsideViewport: 2 },
    OverviewRulerLane: { Center: 2 },
    env: {
      clipboard: { text: "", async writeText(t) { this.text = t; } },
      async openExternal() {},
    },
    commands: {
      registerCommand(id, fn) {
        commands.set(id, fn);
        return { dispose: () => commands.delete(id) };
      },
      async executeCommand(id, ...args) {
        if (id === "setContext") return contexts.set(args[0], args[1]);
        return commands.get(id)?.(...args);
      },
    },
    languages: {
      createDiagnosticCollection(name) {
        const entries = new Map();
        const col = {
          name,
          entries,
          set: (uri, list) => entries.set(uri.toString(), list),
          delete: (uri) => entries.delete(uri.toString()),
          clear: () => entries.clear(),
          dispose: () => entries.clear(),
        };
        collections.push(col);
        return col;
      },
      registerDocumentSemanticTokensProvider: (selector, provider, legend) => {
        const entry = { selector, provider, legend };
        providers.set("semanticTokens", entry);
        return { dispose: () => providers.get("semanticTokens") === entry && providers.delete("semanticTokens") };
      },
      registerCodeLensProvider: (selector, provider) => {
        providers.set("codeLens", provider);
        return { dispose() {} };
      },
      registerCodeActionsProvider: (selector, provider) => {
        providers.set("codeActions", provider);
        return { dispose() {} };
      },
      async setTextDocumentLanguage(doc, id) {
        doc.languageId = id;
        return doc;
      },
    },
    debug: {
      registerDebugConfigurationProvider: (type, provider) => {
        providers.set("debugConfig", provider);
        return { dispose() {} };
      },
      registerDebugAdapterDescriptorFactory: (type, factory) => {
        providers.set("debugAdapter", factory);
        return { dispose() {} };
      },
      async startDebugging(folder, config) {
        providers.set("lastDebugConfig", config);
        return true;
      },
    },
    tasks: {
      registerTaskProvider: (type, provider) => {
        providers.set("tasks", provider);
        return { dispose() {} };
      },
    },
    workspace: {
      workspaceFolders: [{ uri: Uri.file(workspaceDir) }],
      get textDocuments() {
        return [...docs.values()];
      },
      getConfiguration: () => ({
        get: (k, def) => (Object.hasOwn(values, k) ? values[k] : def),
        async update(k, v) {
          values[k] = v;
          emitters.config.fire({ affectsConfiguration: (s) => `badc.${k}`.startsWith(s) });
        },
      }),
      getWorkspaceFolder: () => ({ uri: Uri.file(workspaceDir) }),
      registerTextDocumentContentProvider(scheme, provider) {
        providers.set(scheme, provider);
        const sub = provider.onDidChange?.(async (uri) => docs.get(uri.toString())?.setText(await provider.provideTextDocumentContent(uri)));
        return { dispose: () => (providers.delete(scheme), sub?.dispose()) };
      },
      async openTextDocument(arg) {
        if (arg?.scheme && arg.scheme !== "file") {
          const text = await providers.get(arg.scheme).provideTextDocumentContent(arg);
          if (docs.has(arg.toString())) return docs.get(arg.toString()).setText(text);
          const doc = makeDoc(arg, text, "plaintext");
          docs.set(arg.toString(), doc);
          return doc;
        }
        if (arg?.scheme === "file") {
          const doc = makeDoc(arg, readFileSync(arg.fsPath, "utf8"), languageIdForPath(arg.fsPath) || "plaintext");
          docs.set(arg.toString(), doc);
          return doc;
        }
        const uri = Uri.parse(`untitled:Untitled-${docs.size + 1}`);
        const doc = makeDoc(uri, arg?.content || "", arg?.language || "c");
        docs.set(uri.toString(), doc);
        return doc;
      },
      onDidSaveTextDocument: emitters.save.event,
      onDidChangeTextDocument: emitters.change.event,
      onDidCloseTextDocument: emitters.close.event,
      onDidChangeConfiguration: emitters.config.event,
    },
    window: {
      get activeTextEditor() {
        return activeTextEditor;
      },
      get visibleTextEditors() {
        return visibleEditors;
      },
      createStatusBarItem: () => ({ text: "", show() { this.visible = true; }, hide() { this.visible = false; }, dispose() {} }),
      createTerminal(opts) {
        const term = { name: opts.name, output: "", show() {}, dispose() {} };
        opts.pty.onDidWrite((chunk) => (term.output += chunk));
        opts.pty.open();
        terminals.push(term);
        return term;
      },
      createTextEditorDecorationType: (opts) => ({ opts, dispose() {} }),
      async showTextDocument(doc) {
        const ed = makeEditor(doc);
        const i = visibleEditors.findIndex((e) => e.document.uri.toString() === doc.uri.toString());
        if (i >= 0) visibleEditors[i] = ed;
        else visibleEditors.push(ed);
        return ed;
      },
      showQuickPick: async (items) => (quickPicks.shift() || ((xs) => xs[0]))(await items),
      showInputBox: async () => inputBoxes.shift(),
      showOpenDialog: async () => openDialogs.shift() || null,
      showSaveDialog: async () => saveDialogs.shift() || null,
      showInformationMessage: (m) => (messages.push(`INFO:${m}`), Promise.resolve(answers.shift())),
      showWarningMessage: (m) => (messages.push(`WARN:${m}`), Promise.resolve(answers.shift())),
      showErrorMessage: (m) => (messages.push(`ERR:${m}`), Promise.resolve(answers.shift())),
      onDidChangeActiveTextEditor: emitters.activeEditor.event,
      onDidChangeTextEditorSelection: emitters.selection.event,
    },
  };

  // Open `file` in an editor and make it the active one.
  async function openEditor(file) {
    const doc = await vscode.workspace.openTextDocument(Uri.file(file));
    activeTextEditor = await vscode.window.showTextDocument(doc);
    emitters.activeEditor.fire(activeTextEditor);
    return activeTextEditor;
  }

  const context = { extensionPath: path.resolve(path.dirname(fileURLToPath(import.meta.url)), ".."), subscriptions: [] };
  return {
    vscode, context, commands, providers, collections, terminals, messages, docs, visibleEditors, contexts,
    quickPicks, inputBoxes, saveDialogs, openDialogs, answers, emitters, values, makeDoc, makeEditor, openEditor,
    setActiveEditor: (ed) => (activeTextEditor = ed),
  };
}
