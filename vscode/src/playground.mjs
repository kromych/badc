// The playground at badc.dev: a project from one of its examples, a link
// that opens the active project there, and its project files exported and
// imported. A project the page cannot hold is refused, not trimmed.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { isSupportedDocument, supports } from "./languages.mjs";
import { documentFor } from "./runner.mjs";
import { prepareRequest, readSettings, workspaceRootForUri } from "./settings.mjs";

export const PLAYGROUND_URL = "https://badc.dev/playground/";

const kib = (n) => `${Math.ceil(n / 1024)} KiB`;

/**
 * Why the page cannot hold `project`: more files or bytes than it takes,
 * a name its sanitizeFilename refuses, names that differ only in case,
 * or files past the extension's own caps. Empty when it fits.
 */
export function pageProblems(site, project) {
  const { sanitizeFilename, utf8ByteLength } = site.projects;
  const { MAX_PROJECT_FILES, MAX_SAVED_BYTES } = site.limits;
  const problems = [];
  if (project.files.length > MAX_PROJECT_FILES) problems.push(`${project.files.length} files, past the page's ${MAX_PROJECT_FILES}`);
  const bytes = project.files.reduce((n, f) => n + utf8ByteLength(f.content), 0);
  if (bytes > MAX_SAVED_BYTES) problems.push(`${kib(bytes)}, past the page's ${kib(MAX_SAVED_BYTES)}`);
  const refused = project.files.filter((f) => sanitizeFilename(f.name) !== f.name).map((f) => f.name);
  if (refused.length) problems.push(`names the page refuses (letters, digits and ._+- only): ${refused.join(", ")}`);
  const lower = new Map();
  for (const f of project.files) lower.set(f.name.toLowerCase(), [...(lower.get(f.name.toLowerCase()) || []), f.name]);
  const clashes = [...lower.values()].filter((names) => names.length > 1).flat();
  if (clashes.length) problems.push(`names that differ only in case: ${clashes.join(", ")}`);
  if (project.skipped.length) problems.push(`files past the extension's caps: ${project.skipped.join(", ")}`);
  return problems;
}

// The page's state for `doc`'s project, or null after saying why there is
// none.
function pageState(ctx, doc) {
  const { vscode } = ctx;
  if (!isSupportedDocument(doc)) {
    vscode.window.showWarningMessage("badc: open a source file to take its project to the playground.");
    return null;
  }
  const req = prepareRequest(vscode, doc, ctx.session);
  const problems = pageProblems(ctx.site, req.project);
  if (problems.length) {
    vscode.window.showErrorMessage(`badc: the project does not fit the playground: ${problems.join("; ")}.`);
    return null;
  }
  const { files, activeFile, baseDir } = req.project;
  const mode = supports(doc, "run") ? "run" : "asm";
  const name = path.basename(baseDir) || "badc-project";
  return { files, activeFile, target: req.target, mode, binaryKind: "exe", flags: req.flags, lang: req.language.lang, name, projectName: name, baseDir };
}

async function copyShareLink(ctx, arg) {
  const { vscode, site } = ctx;
  const state = pageState(ctx, await documentFor(vscode, arg));
  if (!state) return null;
  const url = `${PLAYGROUND_URL}${await site.share.encodeShareHash(state)}`;
  await vscode.env.clipboard.writeText(url);
  const open = await vscode.window.showInformationMessage(`badc: copied a playground link to ${state.files.length} files (${url.length} characters).`, "Open");
  if (open === "Open") await vscode.env.openExternal(vscode.Uri.parse(url));
  return url;
}

async function exportProject(ctx, arg) {
  const { vscode, site } = ctx;
  const state = pageState(ctx, await documentFor(vscode, arg));
  if (!state) return null;
  const file = path.join(state.baseDir, `${site.transfer.slugifyFilename(state.name)}.badc.json`);
  const uri = await vscode.window.showSaveDialog({ title: "badc: Export Playground Project", defaultUri: vscode.Uri.file(file), filters: { "Playground project": ["json"] } });
  if (!uri) return null;
  writeFileSync(uri.fsPath, site.transfer.serializeProjectJson(state));
  vscode.window.showInformationMessage(`badc: exported ${state.files.length} files to ${path.basename(uri.fsPath)}.`);
  return uri.fsPath;
}

// Write `files` under `dir` unless one of them is there already.
function writeFiles(dir, files) {
  const paths = files.map((f) => path.join(dir, ...f.name.split("/")));
  const taken = paths.find((p) => existsSync(p));
  if (taken) throw new Error(`${taken} exists; choose another folder`);
  files.forEach((f, i) => {
    mkdirSync(path.dirname(paths[i]), { recursive: true });
    writeFileSync(paths[i], f.content);
  });
  return paths;
}

async function pickFolder(vscode, title, near) {
  const picked = await vscode.window.showOpenDialog({ title, canSelectFiles: false, canSelectFolders: true, canSelectMany: false, defaultUri: near ? vscode.Uri.file(near) : undefined });
  return picked?.[0]?.fsPath || null;
}

async function openFile(vscode, file) {
  await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(vscode.Uri.file(file)));
}

async function pickExample(ctx) {
  const { vscode, site } = ctx;
  const { EXAMPLES, exampleLanguages } = site.starters;
  const label = (l) => site.highlight.LANGUAGES[l]?.label || l;
  // The programs that read downloaded data run in the page alone.
  const items = EXAMPLES.filter((ex) => !ex.data).map((ex) => ({
    label: ex.name,
    description: exampleLanguages(ex).map(label).join(", "),
    detail: [ex.group?.join(" / "), ex.target, ex.mode === "build" ? `builds ${ex.binaryKind}` : ex.mode].filter(Boolean).join(" -- "),
    ex,
  }));
  const ex = (await vscode.window.showQuickPick(items, { title: "badc: New Project from Playground Example", matchOnDescription: true, matchOnDetail: true }))?.ex;
  const langs = ex ? exampleLanguages(ex) : [];
  if (langs.length < 2) return ex ? { ex, lang: langs[0] } : null;
  const lang = (await vscode.window.showQuickPick(langs.map((l) => ({ label: label(l), lang: l })), { title: `badc: ${ex.name} in` }))?.lang;
  return lang ? { ex, lang } : null;
}

const HOW = { run: () => "Run runs it", build: (v) => `Build Binary builds it as ${v.binaryKind}`, asm: () => "Show Assembly shows its code" };

// The words of the example's flags that badc.flags lacks, -O aside: the
// status bar's toggle stands for it.
function missingFlags(vscode, flags) {
  const have = new Set(readSettings(vscode).flags.split(/\s+/));
  return String(flags || "").split(/\s+/).filter((w) => w && !/^-O\w*$/.test(w) && !have.has(w));
}

async function newFromExample(ctx) {
  const { vscode, site } = ctx;
  const picked = await pickExample(ctx);
  const root = workspaceRootForUri(vscode, vscode.window.activeTextEditor?.document.uri);
  const folder = picked && (await pickFolder(vscode, "badc: Folder for the Example", root));
  if (!folder) return null;
  const { ex, lang } = picked;
  const target = ex.target || ctx.session.target;
  const variant = await site.starters.loadExampleVariant(ex, lang, target);
  const dir = path.join(folder, `${ex.id}-${lang}`);
  const paths = writeFiles(dir, variant.files);
  if (target !== ctx.session.target) ctx.setSession({ target });
  await openFile(vscode, paths[0]);
  const how = `${HOW[variant.mode]?.(variant) ?? `the page opens it in mode ${variant.mode}`} for ${target}`;
  const extra = missingFlags(vscode, variant.flags);
  const note = extra.length ? `; the page passes ${extra.join(" ")}, which badc.flags lacks` : "";
  const action = await vscode.window.showInformationMessage(`badc: wrote ${paths.length} files to ${dir}. ${how}${note}.`, ...(extra.length ? ["Add to badc.flags"] : []));
  if (action) await addFlags(vscode, extra);
  return { dir, files: paths };
}

async function addFlags(vscode, words) {
  const flags = [readSettings(vscode).flags, ...words].filter(Boolean).join(" ");
  await vscode.workspace.getConfiguration("badc").update("flags", flags, vscode.ConfigurationTarget.Workspace);
}

// The names of a project JSON's files the page's importer left out of
// `project`: it skips a refused or case-duplicate name without a word.
function leftOut(site, bytes, project) {
  let raw;
  try {
    raw = JSON.parse(Buffer.from(bytes).toString("utf8"));
  } catch {
    return [];
  }
  const kept = new Set(project.files.map((f) => f.name));
  const files = Array.isArray(raw?.files) ? raw.files : [];
  return files.map((f) => String(f?.name)).filter((n) => !kept.delete(site.projects.sanitizeFilename(n)));
}

async function importProject(ctx) {
  const { vscode, site } = ctx;
  const filters = { "Playground project": ["json", "zip"] };
  const src = (await vscode.window.showOpenDialog({ title: "badc: Import Playground Project", canSelectMany: false, filters }))?.[0]?.fsPath;
  if (!src) return null;
  const bytes = readFileSync(src);
  const file = { name: path.basename(src), size: bytes.length, arrayBuffer: async () => bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.length) };
  const parsed = await site.transfer.importProjectFile(file, site.limits.MAX_SAVED_BYTES);
  if (!parsed.ok) {
    vscode.window.showErrorMessage(`badc: ${path.basename(src)} is not a playground project: ${parsed.error}.`);
    return null;
  }
  const project = await pickProject(vscode, parsed);
  const folder = project && (await pickFolder(vscode, `badc: Folder for ${project.name}`, path.dirname(src)));
  if (!folder) return null;
  const dir = path.join(folder, site.transfer.slugifyFilename(project.name));
  const paths = writeFiles(dir, project.files);
  await openFile(vscode, paths[Math.max(0, project.files.findIndex((f) => f.name === project.activeFile))]);
  const lost = leftOut(site, bytes, project);
  const notes = [`the page ran it for ${project.target} with \`${project.flags}\``];
  if (lost.length) notes.push(`the page's importer left out ${lost.join(", ")}`);
  if (parsed.skipped) notes.push(`${parsed.skipped} invalid projects in the backup were not offered`);
  vscode.window.showInformationMessage(`badc: wrote ${paths.length} files to ${dir}; ${notes.join("; ")}.`);
  return { dir, files: paths, project };
}

async function pickProject(vscode, parsed) {
  if (parsed.projects.length === 1) return parsed.projects[0];
  const items = parsed.projects.map((p) => ({ label: p.name, description: `${p.files.length} files, ${p.target}`, project: p }));
  return (await vscode.window.showQuickPick(items, { title: "badc: Project to Import" }))?.project ?? null;
}

const guarded = (vscode, fn) => async (...args) => {
  try {
    return await fn(...args);
  } catch (err) {
    vscode.window.showErrorMessage(`badc: ${err.message}.`);
    return null;
  }
};

export function register(ctx) {
  const { vscode } = ctx;
  ctx.command("badc.newFromExample", guarded(vscode, () => newFromExample(ctx)));
  ctx.command("badc.copyShareLink", guarded(vscode, (arg) => copyShareLink(ctx, arg)));
  ctx.command("badc.exportProject", guarded(vscode, (arg) => exportProject(ctx, arg)));
  ctx.command("badc.importProject", guarded(vscode, () => importProject(ctx)));
  return {};
}
