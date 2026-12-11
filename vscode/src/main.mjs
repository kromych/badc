// Main VS Code extension entrypoint (ESM). Wires highlighters, Run Now,
// interactive DAP debugger, diagnostics + `--explain`, live Assembly/SSA/-E
// split views, cross-platform native builds + signing, tasks, and playground interop.
import { BadcBuilder, BadcTaskProvider } from "./builder.mjs";
import {
  DOCUMENT_SELECTOR,
  SEMANTIC_LANGUAGE_SELECTOR,
  collectDirtyBuffers,
  composeFlags,
  getDocumentBadcLang,
  isSupportedDocument,
  readSettings,
  workspaceRootForUri,
} from "./config.mjs";
import { BadcDapSession } from "./dapSession.mjs";
import {
  BadcDiagnosticsManager,
  BadcExplainCodeActionProvider,
  BadcExplainContentProvider,
  EXPLAIN_SCHEME,
} from "./diagnostics.mjs";
import { BadcInspectManager, INSPECT_SCHEMES } from "./inspectViews.mjs";
import { BadcPlaygroundInterop } from "./playgroundInterop.mjs";
import { BadcCodeLensProvider, BadcRunner } from "./runner.mjs";
import { loadRuntimeModules } from "./runtimePaths.mjs";
import { createSemanticTokensProvider } from "./semanticTokens.mjs";
import { BadcTrainer } from "./trainer.mjs";
import { BadcWasmClient } from "./wasmClient.mjs";

let activeWasmClient = null;

export async function activate(context, vscodeOverride = null) {
  const vscode = vscodeOverride || (await import("vscode"));
  const extensionRoot = context.extensionPath;
  const runtime = await loadRuntimeModules(extensionRoot);
  const initialSettings = readSettings(vscode);

  const wasmClient = new BadcWasmClient({
    extensionRoot,
    limits: {
      maxSourceBytes: initialSettings.maxSourceKiB * 1024,
      maxProjectFiles: initialSettings.maxProjectFiles,
    },
  });
  activeWasmClient = wasmClient;

  // Session-local overrides controlled via status bar (defaults to user settings).
  const sessionState = {
    target: initialSettings.target,
    optimize: initialSettings.optimize,
  };
  const getSessionState = () => sessionState;

  // 1. Diagnostics + `--explain` quick fixes
  const diagnostics = new BadcDiagnosticsManager({
    vscode,
    wasmClient,
    getSessionState,
  });
  const explainProvider = new BadcExplainContentProvider(vscode, wasmClient);
  const codeActionProvider = new BadcExplainCodeActionProvider(vscode);

  // 2. Live Assembly / SSA / Preprocessed split views
  const inspectManager = new BadcInspectManager({
    vscode,
    wasmClient,
    diagnosticsManager: diagnostics,
    getSessionState,
  });

  // 3. Runner ("Run Now") + CodeLens
  const runner = new BadcRunner({
    vscode,
    wasmClient,
    diagnosticsManager: diagnostics,
    getSessionState,
  });
  const codeLensProvider = new BadcCodeLensProvider(vscode);

  // 4. Native binary builder + signer + TaskProvider
  const builder = new BadcBuilder({
    vscode,
    wasmClient,
    runtimeModules: runtime,
    diagnosticsManager: diagnostics,
    getSessionState,
  });
  const taskProvider = new BadcTaskProvider({
    vscode,
    wasmClient,
    getSessionState,
  });

  // 5. Playground interop (Examples, Share Links, .badc.json import/export)
  const interop = new BadcPlaygroundInterop({
    vscode,
    runtimeModules: runtime,
    getSessionState,
  });

  // 5b. Interactive after-install trainer & walkthrough driver
  const trainer = new BadcTrainer({
    vscode,
    context,
    diagnosticsManager: diagnostics,
    inspectManager,
  });

  // 6. Semantic highlighter driven by playground/site/highlight.js `tokenizeCode`
  if (initialSettings.semanticHighlighting) {
    const selector = initialSettings.semanticHighlightingIncludeC
      ? DOCUMENT_SELECTOR
      : SEMANTIC_LANGUAGE_SELECTOR;
    const { legend, provider } = createSemanticTokensProvider(
      vscode,
      runtime.highlight.tokenizeCode,
      (doc) => getDocumentBadcLang(doc)
    );
    context.subscriptions.push(
      vscode.languages.registerDocumentSemanticTokensProvider(selector, provider, legend)
    );
  }

  // 7. Inline Debug Adapter (DAP) + zero-config F5 DebugConfigurationProvider
  const debugConfigProvider = {
    resolveDebugConfiguration(folder, config) {
      const editor = vscode.window.activeTextEditor;
      const settings = readSettings(vscode);
      const out = { ...config };
      if (!out.type && !out.request && !out.name) {
        if (!editor || !isSupportedDocument(editor.document)) {
          vscode.window.showWarningMessage("Open a C, Modula-2, Hare, or C3 file to debug with badc.");
          return undefined;
        }
        out.type = "badc";
        out.name = "Debug with badc";
        out.request = "launch";
      }
      if (!out.program && editor?.document.uri.scheme === "file") {
        out.program = editor.document.uri.fsPath;
      }
      if (!out.program && editor?.document.uri.scheme === "untitled") {
        const lang = getDocumentBadcLang(editor.document);
        const defName = runtime.highlight.LANGUAGES[lang]?.filename || "main.c";
        out.inlineFiles = [{ name: defName, content: editor.document.getText() }];
      }
      if (!out.cwd) {
        out.cwd = folder?.uri?.fsPath || workspaceRootForUri(vscode, editor?.document.uri) || undefined;
      }
      if (!out.target) out.target = sessionState.target || settings.target;
      if (out.flags === undefined) {
        out.flags = composeFlags(settings.flags, sessionState.optimize);
      }
      if (!out.projectScope) out.projectScope = settings.projectScope;
      if (!out.includePaths && settings.includePaths.length > 0) {
        out.includePaths = settings.includePaths;
      }
      return out;
    },
  };

  const debugAdapterFactory = {
    createDebugAdapterDescriptor() {
      const sendEmitter = new vscode.EventEmitter();
      const currentSettings = readSettings(vscode);
      const session = new BadcDapSession({
        wasmClient,
        sendMessage: (msg) => sendEmitter.fire(msg),
        getDirtyBuffers: () => collectDirtyBuffers(vscode),
        defaultTarget: sessionState.target,
        defaultFlags: composeFlags(currentSettings.flags, sessionState.optimize),
        defaultIncludePaths: currentSettings.includePaths,
      });
      const adapter = {
        onDidSendMessage: sendEmitter.event,
        handleMessage: (msg) => {
          session.handleMessage(msg);
        },
        dispose: () => {
          session.dispose().catch(() => {});
          sendEmitter.dispose();
        },
      };
      return new vscode.DebugAdapterInlineImplementation(adapter);
    },
  };

  // 8. Status bar items (Target, -O/-O0, Run)
  const targetStatus = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 102);
  targetStatus.command = "badc.selectTarget";
  const optStatus = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 101);
  optStatus.command = "badc.toggleOptimize";
  const runStatus = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 100);
  runStatus.command = "badc.runFile";
  runStatus.text = "$(play) Run";
  runStatus.tooltip = "Run current file/project in badc SSA interpreter";

  const updateStatusBar = (editor = vscode.window.activeTextEditor) => {
    const visible = Boolean(editor && isSupportedDocument(editor.document));
    const meta = runtime.starters.TARGET_META[sessionState.target];
    targetStatus.text = `$(chip) badc: ${sessionState.target}`;
    targetStatus.tooltip = meta
      ? `Target: ${meta.label} (${meta.execFmt}) -- click to change`
      : `Target: ${sessionState.target}`;
    optStatus.text = sessionState.optimize ? "$(zap) -O" : "$(circle-outline) -O0";
    optStatus.tooltip = sessionState.optimize
      ? "Optimization enabled (-O) -- click to switch to -O0"
      : "Optimization disabled (-O0) -- click to switch to -O";
    if (visible) {
      targetStatus.show();
      optStatus.show();
      runStatus.show();
    } else {
      targetStatus.hide();
      optStatus.hide();
      runStatus.hide();
    }
  };
  updateStatusBar();

  // Helper to start a debug session for a document URI or active editor.
  const startDebugFor = async (uriOrEditor, { trackPointers = false } = {}) => {
    const doc = await runner.resolveDocument(uriOrEditor);
    if (!doc || !isSupportedDocument(doc)) {
      vscode.window.showWarningMessage("Open a C, Modula-2, Hare, or C3 file to debug.");
      return false;
    }
    const lang = getDocumentBadcLang(doc);
    if (lang === "asm") {
      vscode.window.showWarningMessage("Assembly sources (.s/.S/.asm) cannot run in the SSA debugger.");
      return false;
    }
    const settings = readSettings(vscode);
    const folder = vscode.workspace.getWorkspaceFolder?.(doc.uri);
    const cfg = {
      type: "badc",
      name: trackPointers ? "badc Debug (--track-pointers)" : "badc Debug",
      request: "launch",
      target: sessionState.target || settings.target,
      flags: composeFlags(settings.flags, sessionState.optimize),
      trackPointers,
      stopOnEntry: false,
      projectScope: settings.projectScope,
      ...(doc.uri.scheme === "file"
        ? { program: doc.uri.fsPath }
        : {
            inlineFiles: [
              { name: runtime.highlight.LANGUAGES[lang]?.filename || "main.c", content: doc.getText() },
            ],
          }),
    };
    return await vscode.debug.startDebugging(folder, cfg);
  };

  // Register providers
  context.subscriptions.push(
    diagnostics,
    explainProvider,
    inspectManager,
    runner,
    codeLensProvider,
    targetStatus,
    optStatus,
    runStatus,
    vscode.workspace.registerTextDocumentContentProvider(EXPLAIN_SCHEME, explainProvider),
    vscode.workspace.registerTextDocumentContentProvider(INSPECT_SCHEMES.asm, inspectManager),
    vscode.workspace.registerTextDocumentContentProvider(INSPECT_SCHEMES.ssa, inspectManager),
    vscode.workspace.registerTextDocumentContentProvider(INSPECT_SCHEMES.pp, inspectManager),
    vscode.languages.registerCodeLensProvider(DOCUMENT_SELECTOR, codeLensProvider),
    vscode.languages.registerCodeActionsProvider(DOCUMENT_SELECTOR, codeActionProvider),
    vscode.debug.registerDebugConfigurationProvider("badc", debugConfigProvider),
    vscode.debug.registerDebugAdapterDescriptorFactory("badc", debugAdapterFactory),
    vscode.tasks.registerTaskProvider("badc", taskProvider)
  );

  // Register commands
  const reg = (id, fn) => context.subscriptions.push(vscode.commands.registerCommand(id, fn));

  reg("badc.runFile", async (uriOrEditor) => {
    const res = await runner.run(uriOrEditor);
    if (res?.meta?.ok) trainer.markCompleted("run").catch(() => {});
    return res;
  });
  reg("badc.runWithTrackPointers", async (uriOrEditor) => {
    const res = await runner.run(uriOrEditor, { trackPointers: true });
    if (res) trainer.markCompleted("run").catch(() => {});
    return res;
  });
  reg("badc.stopRun", () => runner.stop("Stopped by user"));
  reg("badc.debugFile", async (uriOrEditor) => {
    const ok = await startDebugFor(uriOrEditor, { trackPointers: false });
    if (ok) trainer.markCompleted("debug").catch(() => {});
    return ok;
  });
  reg("badc.debugWithTrackPointers", async (uriOrEditor) => {
    const ok = await startDebugFor(uriOrEditor, { trackPointers: true });
    if (ok) trainer.markCompleted("debug").catch(() => {});
    return ok;
  });
  reg("badc.showAsm", async (uriOrEditor) => {
    const ed = await inspectManager.openView("asm", uriOrEditor);
    if (ed) trainer.markCompleted("inspect").catch(() => {});
    return ed;
  });
  reg("badc.showSsa", async (uriOrEditor) => {
    const ed = await inspectManager.openView("ssa", uriOrEditor);
    if (ed) trainer.markCompleted("inspect").catch(() => {});
    return ed;
  });
  reg("badc.showPreprocessed", (uriOrEditor) => inspectManager.openView("pp", uriOrEditor));
  reg("badc.buildBinary", async (uriOrEditor) => {
    const res = await builder.buildInteractive(uriOrEditor);
    if (res) trainer.markCompleted("build").catch(() => {});
    return res;
  });
  reg("badc.configureIncludePaths", async () => {
    const res = await builder.configureIncludePaths();
    trainer.markCompleted("build").catch(() => {});
    const activeDoc = vscode.window.activeTextEditor?.document;
    if (activeDoc && isSupportedDocument(activeDoc)) diagnostics.scheduleCheck(activeDoc, 0);
    inspectManager.refreshAll();
    return res;
  });
  reg("badc.configureLibraryPaths", () => builder.configureLibraryPaths());
  reg("badc.configureLibraries", () => builder.configureLibraries());
  reg("badc.openTrainer", () => trainer.openMenu());
  reg("badc.trainerStartLesson", (lessonId, opts) => {
    const id = Array.isArray(lessonId) ? lessonId[0] : lessonId;
    return trainer.startLesson(id || "run", opts || {});
  });
  reg("badc.openWalkthrough", () => trainer.openWalkthrough());
  reg("badc.explainDiagnostic", async (selectorArg) => {
    let sel = typeof selectorArg === "string" ? selectorArg : "";
    if (!sel) {
      sel =
        (await vscode.window.showInputBox({
          title: "badc: Explain Diagnostic",
          prompt: "Enter a diagnostic code (e.g. B2001) or name (e.g. unused-variable)",
          placeHolder: "B2001",
        })) || "";
    }
    if (!sel.trim()) return "";
    const out = await explainProvider.explain(sel.trim());
    if (out) trainer.markCompleted("diagnostics").catch(() => {});
    return out;
  });
  reg("badc.selectTarget", async () => {
    const items = Object.entries(runtime.starters.TARGET_META).map(([id, meta]) => ({
      label: id,
      description: `${meta.label} (${meta.execFmt})`,
      id,
    }));
    const pick = await vscode.window.showQuickPick(items, {
      title: "badc: Select Target Platform",
      placeHolder: `Current: ${sessionState.target}`,
    });
    if (!pick) return null;
    sessionState.target = pick.id;
    updateStatusBar();
    inspectManager.refreshAll();
    const activeDoc = vscode.window.activeTextEditor?.document;
    if (activeDoc && isSupportedDocument(activeDoc)) diagnostics.scheduleCheck(activeDoc, 0);
    return sessionState.target;
  });
  reg("badc.toggleOptimize", () => {
    sessionState.optimize = !sessionState.optimize;
    updateStatusBar();
    inspectManager.refreshAll();
    const activeDoc = vscode.window.activeTextEditor?.document;
    if (activeDoc && isSupportedDocument(activeDoc)) diagnostics.scheduleCheck(activeDoc, 0);
    return sessionState.optimize;
  });
  reg("badc.newFromExample", () => interop.newFromExample());
  reg("badc.copyShareLink", (uriOrEditor) => interop.copyShareLink(uriOrEditor));
  reg("badc.exportPlaygroundProject", (uriOrEditor) => interop.exportProjectJson(uriOrEditor));
  reg("badc.importPlaygroundProject", () => interop.importProject());

  // Event listeners
  context.subscriptions.push(
    vscode.window.onDidChangeActiveTextEditor((editor) => {
      updateStatusBar(editor);
      if (editor?.document && isSupportedDocument(editor.document)) {
        const mode = readSettings(vscode).diagnosticsMode;
        if (mode !== "off") diagnostics.scheduleCheck(editor.document, 150);
      }
    }),
    vscode.window.onDidChangeTextEditorSelection((event) => {
      inspectManager.syncHighlightsForActiveEditor(event.textEditor);
    }),
    vscode.workspace.onDidSaveTextDocument((doc) => {
      if (!isSupportedDocument(doc)) return;
      const mode = readSettings(vscode).diagnosticsMode;
      if (mode === "onSave" || mode === "onType") diagnostics.scheduleCheck(doc, 0);
      inspectManager.scheduleRefreshForSource(doc.uri, 50);
    }),
    vscode.workspace.onDidChangeTextDocument((event) => {
      const doc = event.document;
      if (!isSupportedDocument(doc)) return;
      if (readSettings(vscode).diagnosticsMode === "onType") {
        diagnostics.scheduleCheck(doc, 400);
      }
      inspectManager.scheduleRefreshForSource(doc.uri, 350);
    }),
    vscode.workspace.onDidCloseTextDocument((doc) => {
      inspectManager.handleClosedDocument(doc);
      if (isSupportedDocument(doc)) diagnostics.clearUri(doc.uri);
    }),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (!event.affectsConfiguration("badc")) return;
      const next = readSettings(vscode);
      sessionState.target = next.target;
      sessionState.optimize = next.optimize;
      updateStatusBar();
      codeLensProvider.refresh();
      if (next.diagnosticsMode === "off") diagnostics.clearAll();
      inspectManager.refreshAll();
    })
  );

  // Trigger initial check for already-open active file.
  const openEditor = vscode.window.activeTextEditor;
  if (openEditor?.document && isSupportedDocument(openEditor.document)) {
    if (readSettings(vscode).diagnosticsMode !== "off") {
      diagnostics.scheduleCheck(openEditor.document, 200);
    }
  }

  // Non-blocking first-install welcome prompt (shown at most once per version).
  const extVersion = context.extension?.packageJSON?.version || "0.5.2";
  if (!vscodeOverride) {
    trainer.maybeShowWelcome(extVersion).catch(() => {});
  }

  return {
    wasmClient,
    runner,
    diagnostics,
    inspectManager,
    builder,
    interop,
    trainer,
    codeLensProvider,
    debugConfigProvider,
    debugAdapterFactory,
    taskProvider,
    sessionState,
  };
}

export async function deactivate() {
  if (activeWasmClient) {
    const client = activeWasmClient;
    activeWasmClient = null;
    await client.dispose();
  }
}
