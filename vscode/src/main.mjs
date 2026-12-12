// Activation: the state the features share -- the module client, the
// page's modules, and the target and optimization the status bar chooses
// -- and each feature's registration.
import * as build from "./build.mjs";
import * as debug from "./debug.mjs";
import * as diagnostics from "./diagnostics.mjs";
import { isSupportedDocument } from "./languages.mjs";
import * as playground from "./playground.mjs";
import * as runner from "./runner.mjs";
import { loadSiteModules } from "./runtime.mjs";
import * as semanticTokens from "./semanticTokens.mjs";
import { readSettings } from "./settings.mjs";
import * as views from "./views.mjs";
import { BadcWasmClient } from "./wasmClient.mjs";

const FEATURES = [runner, diagnostics, semanticTokens, views, debug, build, playground];

function registerStatusBar(ctx) {
  const { vscode, session, site } = ctx;
  const target = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 102);
  target.command = "badc.selectTarget";
  const opt = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 101);
  opt.command = "badc.toggleOptimize";
  const update = (editor = vscode.window.activeTextEditor) => {
    const meta = site.starters.TARGET_META[session.target];
    target.text = `$(chip) ${session.target}`;
    target.tooltip = meta ? `badc target: ${meta.label}` : `badc target: ${session.target}`;
    opt.text = session.optimize ? "$(zap) -O" : "$(circle-outline) -O0";
    opt.tooltip = session.optimize ? "badc: optimizing (-O)" : "badc: not optimizing (-O0)";
    for (const item of [target, opt]) {
      if (editor && isSupportedDocument(editor.document)) item.show();
      else item.hide();
    }
  };
  const set = (changes) => {
    Object.assign(session, changes);
    update();
    ctx.sessionChanged.fire(session);
  };
  ctx.setSession = set;
  ctx.command("badc.selectTarget", async () => {
    const items = Object.entries(site.starters.TARGET_META).map(([id, m]) => ({ label: id, description: m.label, id }));
    const pick = await vscode.window.showQuickPick(items, { title: "badc: Target", placeHolder: session.target });
    if (pick) set({ target: pick.id });
    return session.target;
  });
  ctx.command("badc.toggleOptimize", () => {
    set({ optimize: !session.optimize });
    return session.optimize;
  });
  ctx.subscribe(
    target,
    opt,
    vscode.window.onDidChangeActiveTextEditor(update),
    vscode.workspace.onDidChangeConfiguration((e) => {
      const s = readSettings(vscode);
      if (e.affectsConfiguration("badc.target")) set({ target: s.target });
      if (e.affectsConfiguration("badc.optimize")) set({ optimize: s.optimize });
    })
  );
  update();
}

export async function activate(context, vscode) {
  const settings = readSettings(vscode);
  const client = new BadcWasmClient({ extensionRoot: context.extensionPath });
  context.subscriptions.push({ dispose: () => client.dispose() });
  const ctx = {
    vscode,
    context,
    client,
    site: await loadSiteModules(context.extensionPath),
    session: { target: settings.target, optimize: settings.optimize },
    sessionChanged: new vscode.EventEmitter(),
    subscribe: (...items) => context.subscriptions.push(...items),
    command: (id, fn) => context.subscriptions.push(vscode.commands.registerCommand(id, fn)),
  };
  ctx.subscribe(ctx.sessionChanged);
  registerStatusBar(ctx);
  const api = { ctx };
  for (const feature of FEATURES) Object.assign(api, feature.register(ctx));
  return api;
}

// VS Code disposes the subscriptions, the client's included.
export function deactivate() {}
