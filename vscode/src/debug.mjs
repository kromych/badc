// Debug: the `badc` debugger type, served in the extension's process by the
// DAP session; F5 needs no launch.json, and a lens above each entry point
// starts it.
import { DapSession } from "./dapSession.mjs";
import { isSupportedDocument, languageOf, supports } from "./languages.mjs";
import { documentFor } from "./runner.mjs";
import { collectDirtyBuffers, composeFlags, readSettings, workspaceRootForUri } from "./settings.mjs";

// The launch configuration for `doc`, the settings and the session filling
// what `config` leaves out.
export function launchConfig(vscode, session, doc, config = {}) {
  const settings = readSettings(vscode);
  const out = { type: "badc", request: "launch", name: "badc: Debug", ...config };
  if (!out.program && !out.buffer && doc) {
    if (doc.uri.scheme === "file") out.program = doc.uri.fsPath;
    else out.buffer = { uri: doc.uri.toString(), languageId: languageOf(doc).id, text: doc.getText() };
  }
  out.cwd ??= workspaceRootForUri(vscode, doc?.uri) ?? undefined;
  out.target ??= session.target;
  out.flags ??= composeFlags(settings.flags, session.optimize);
  out.projectScope ??= settings.projectScope;
  out.includePaths ??= settings.includePaths;
  return out;
}

function debuggable(vscode, doc) {
  if (isSupportedDocument(doc) && supports(doc, "debug")) return true;
  vscode.window.showWarningMessage("badc: open a C, C3, Fortran, Hare, Modula-2, Rust, or Zig file to debug it; assembly does not run in the interpreter.");
  return false;
}

export function register(ctx) {
  const { vscode } = ctx;
  const extRoot = ctx.context.extensionPath;
  const configs = {
    // A launch.json entry comes as written; F5 without one comes empty.
    resolveDebugConfiguration(folder, config) {
      const doc = vscode.window.activeTextEditor?.document;
      if (!config.program && !config.buffer && !debuggable(vscode, doc)) return undefined;
      return launchConfig(vscode, ctx.session, doc, config);
    },
  };
  const adapters = {
    createDebugAdapterDescriptor() {
      const out = new vscode.EventEmitter();
      const session = new DapSession({ extRoot, send: (msg) => out.fire(msg), buffers: () => collectDirtyBuffers(vscode) });
      const adapter = { onDidSendMessage: out.event, handleMessage: (msg) => session.handle(msg), dispose: () => (session.dispose(), out.dispose()) };
      return new vscode.DebugAdapterInlineImplementation(adapter);
    },
  };
  const start = async (arg, trackPointers) => {
    const doc = await documentFor(vscode, arg);
    if (!debuggable(vscode, doc)) return false;
    const name = trackPointers ? "badc: Debug with Pointer Tracking" : "badc: Debug";
    const config = launchConfig(vscode, ctx.session, doc, { name, trackPointers });
    return vscode.debug.startDebugging(vscode.workspace.getWorkspaceFolder?.(doc.uri), config);
  };
  ctx.codeLens.add("$(debug-alt) Debug", "Debug", "badc.debugFile", "debug");
  ctx.subscribe(
    vscode.debug.registerDebugConfigurationProvider("badc", configs),
    vscode.debug.registerDebugAdapterDescriptorFactory("badc", adapters)
  );
  ctx.command("badc.debugFile", (arg) => start(arg, false));
  ctx.command("badc.debugWithTrackPointers", (arg) => start(arg, true));
  return { debugConfigs: configs, debugAdapters: adapters };
}
