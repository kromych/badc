// Build: a binary of the active file's project, from the playground's
// module or from a badc executable, optionally signed; the Build command
// and the `badc` task type share build().
import { spawn } from "node:child_process";
import { chmodSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { isSupportedDocument, isUnitPath, languageIdForPath, supports } from "./languages.mjs";
import { documentFor } from "./runner.mjs";
import { composeFlags, expandPath, prepareRequest, quoteFlag, readSettings, resolvePathList, workspaceRootForUri } from "./settings.mjs";

const BUILD_TIMEOUT_MS = 120000;
const COMMON_NAME = "badc local code signing";

// Each binary kind of the page: its label, the badc options that build it,
// and its file name from the program's stem for the target's family.
const exe = (s, family) => (family === "windows" ? `${s}.exe` : s);
export const KINDS = {
  exe: { label: "Executable", args: [], name: exe },
  shared: { label: "Shared library", args: ["--shared"], name: (s, f) => ({ windows: `${s}.dll`, macos: `lib${s}.dylib` })[f] ?? `lib${s}.so` },
  obj: { label: "Relocatable object", args: ["-c"], name: (s) => `${s}.o` },
  "win-gui": { label: "Windows GUI executable", args: ["--subsystem=windows"], name: exe },
  "win-driver": { label: "Windows kernel driver", args: ["--subsystem=driver"], name: (s) => `${s}.sys` },
  "win-native": { label: "Windows native executable", args: ["--subsystem=native"], name: exe },
  "efi-app": { label: "UEFI application", args: ["--subsystem=efi_application"], name: (s) => `${s}.efi` },
  "efi-boot": { label: "UEFI boot service driver", args: ["--subsystem=efi_boot_service_driver"], name: (s) => `${s}.efi` },
  "efi-runtime": { label: "UEFI runtime driver", args: ["--subsystem=efi_runtime_driver"], name: (s) => `${s}.efi` },
  "efi-rom": { label: "UEFI option ROM", args: ["--subsystem=efi_rom"], name: (s) => `${s}.rom` },
  freestanding: { label: "Freestanding executable", args: ["--freestanding"], name: (s) => s },
  "macos-bundle": { label: "macOS loadable bundle", args: ["-bundle"], name: (s) => `${s}.bundle` },
};

// `file:line[:column]: severity: text [Bxxxx] [name]`, the code and the
// name optional; the package's `$badc` problem matcher has the same.
export const DIAGNOSTIC = /^(.+?):(\d+)(?::(\d+))?: (error|warning|note): (.*?)(?: \[(B\d{4})\])?(?: \[(?:-W)?([\w-]+)\])?$/;

export function parseCliDiagnostics(text) {
  return String(text ?? "").split(/\r?\n/).flatMap((rendered) => {
    const m = DIAGNOSTIC.exec(rendered);
    if (!m) return [];
    const [, file, line, column, severity, message, code = "", name = ""] = m;
    return [{ file, line: Number(line), column: column ? Number(column) : undefined, severity, text: message, code, name, rendered }];
  });
}

// `text` split into words as a shell splits it: quotes group, a backslash
// escapes the next character.
export function splitWords(text) {
  const words = String(text ?? "").match(/(?:[^\s"'\\]|\\.|"(?:[^"\\]|\\.)*"|'[^']*')+/g) || [];
  return words.map((w) => w.replace(/\\(.)|"((?:[^"\\]|\\.)*)"|'([^']*)'/g, (_, esc, dq, sq) => esc ?? sq ?? dq.replace(/\\(.)/g, "$1")));
}

// The release ships `badc` with the C front end and `badx` with all.
export function cliExecutable(setting, inputs, workspaceRoot) {
  if (!setting) return inputs.every((p) => ["c", "badc-asm"].includes(languageIdForPath(p))) ? "badc" : "badx";
  return /[\\/]|^~|\$\{/.test(setting) ? expandPath(setting, { workspaceRoot }) : setting;
}

export function cliArgs({ target, kind, includePaths, libraryPaths, flags, inputs, libraries, output }) {
  const words = splitWords(flags);
  const end = words.indexOf("--");
  return [
    `--target=${target}`,
    ...KINDS[kind].args,
    ...includePaths.flatMap((d) => ["-I", d]),
    ...libraryPaths.flatMap((d) => ["-L", d]),
    ...(end < 0 ? words : words.slice(0, end)),
    ...inputs,
    ...libraries.map((l) => `-l${l}`),
    "-o",
    output,
  ];
}

function runCli(cli, argv, cwd, onOutput) {
  return new Promise((resolve) => {
    let stderr = "";
    const child = spawn(cli, argv, { cwd, stdio: ["ignore", "pipe", "pipe"] });
    const timer = setTimeout(() => child.kill(), BUILD_TIMEOUT_MS);
    child.stdout.on("data", (b) => onOutput(b.toString("utf8")));
    child.stderr.on("data", (b) => {
      stderr += b.toString("utf8");
      onOutput(b.toString("utf8"));
    });
    child.on("error", (err) => {
      clearTimeout(timer);
      resolve({ code: null, stderr, error: err.code === "ENOENT" ? `\`${cli}\` is not on PATH; badc.cli.path names the badc executable` : err.message });
    });
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      const last = stderr.split(/\r?\n/).filter((l) => /error:/.test(l)).at(-1);
      resolve({ code, stderr, error: last || `\`${cli}\` ${signal ? `ended on ${signal}` : `exited with ${code}`}` });
    });
  });
}

async function saveProjectDocuments(vscode, project) {
  const dirty = vscode.workspace.textDocuments.filter((d) => d.isDirty && d.uri.scheme === "file" && project.fsToVirtual.has(d.uri.fsPath));
  await Promise.all(dirty.map((d) => d.save()));
}

async function buildWithCli(ctx, req, opts) {
  const { project } = req;
  if (!project.virtualToFs.has(project.activeFile)) throw new Error("the CLI reads files from disk: save the file first");
  await saveProjectDocuments(ctx.vscode, project);
  const isInput = (p) => isUnitPath(p) && (languageIdForPath(p) !== "rust" || p === project.crateRoot);
  const inputs = [...project.virtualToFs.values()].filter(isInput);
  const cli = cliExecutable(req.settings.cliPath, inputs, opts.workspaceRoot);
  const argv = cliArgs({ ...opts, target: req.target, includePaths: req.includePaths, flags: composeFlags(opts.flags ?? req.settings.flags, ctx.session.optimize), inputs });
  opts.onOutput(`> ${[cli, ...argv].map(quoteFlag).join(" ")}\n`);
  const res = await runCli(cli, argv, project.baseDir, opts.onOutput);
  const diagnostics = parseCliDiagnostics(res.stderr).map((d) => ({ ...d, file: project.fsToVirtual.get(path.resolve(project.baseDir, d.file)) ?? d.file }));
  if (res.code !== 0) return { ok: false, error: res.error, diagnostics };
  return { ok: true, bytes: readFileSync(opts.output), diagnostics };
}

async function buildWithModule(ctx, req, opts) {
  if (opts.libraryPaths.length) throw new Error("library directories (-L) need the CLI backend: the module reads no host directory");
  const flags = [req.flags, ...opts.libraries.map((l) => quoteFlag(`-l${l}`))].filter(Boolean).join(" ");
  const { files, activeFile } = req.project;
  const { meta, binary } = await ctx.client.run({ mode: "build", target: req.target, flags, binaryKind: opts.kind, files, activeFile, timeoutMs: BUILD_TIMEOUT_MS });
  const diagnostics = meta.diagnostics || [];
  for (const d of diagnostics) {
    const abs = req.project.virtualToFs.get(d.file);
    opts.onOutput(`${abs && d.rendered.startsWith(`${d.file}:`) ? abs + d.rendered.slice(d.file.length) : d.rendered}\n`);
  }
  if (!meta.ok || !binary) return { ok: false, error: meta.error || "the module produced no image", diagnostics };
  return { ok: true, bytes: binary, format: meta.binary_format, diagnostics };
}

async function signImage(site, bytes, target, kind, sign, name) {
  if (!sign || sign.mode === "none") return { bytes, summary: "" };
  if (!site.sign.signingKindFor(target, kind)) throw new Error(`${target} ${kind} images are not signed: signing covers Mach-O and PE images`);
  const identity =
    sign.mode === "pem"
      ? await site.sign.importPemIdentity(readFileSync(sign.certificate, "utf8"), readFileSync(sign.privateKey, "utf8"))
      : await site.sign.generateSelfSignedIdentity(sign.commonName || COMMON_NAME);
  return site.sign.signBinary(bytes, target, kind, identity, name);
}

export function defaultOutput(ctx, doc, target, kind) {
  const isFile = doc.uri.scheme === "file";
  const dir = isFile ? path.dirname(doc.uri.fsPath) : workspaceRootForUri(ctx.vscode, doc.uri) || process.cwd();
  const stem = isFile ? path.parse(doc.uri.fsPath).name : "main";
  return path.join(dir, KINDS[kind].name(stem, ctx.site.starters.TARGET_META[target]?.family));
}

/**
 * Build `doc`'s project as `opts.kind` into `opts.output`; `target`,
 * `backend`, `flags`, `libraries`, `libraryPaths` and `sign` ({mode:
 * "none" | "selfSigned" | "pem", certificate, privateKey, commonName})
 * default to the session and the settings. `onOutput` receives the
 * compiler's output.
 */
export async function build(ctx, doc, opts) {
  const settings = readSettings(ctx.vscode);
  const target = opts.target || ctx.session.target;
  if (!ctx.site.starters.isKindCompatible(opts.kind, target)) throw new Error(`no ${opts.kind} binary for ${target}`);
  const req = prepareRequest(ctx.vscode, doc, { ...ctx.session, target }, { flags: opts.flags });
  const workspaceRoot = workspaceRootForUri(ctx.vscode, doc.uri);
  const full = {
    onOutput: () => {},
    ...opts,
    workspaceRoot,
    libraries: (opts.libraries ?? settings.libraries).map((l) => String(l).trim().replace(/^-l/, "")).filter(Boolean),
    libraryPaths: resolvePathList(opts.libraryPaths ?? settings.libraryPaths, { workspaceRoot, baseDir: req.project.baseDir }),
  };
  const cli = (opts.backend || settings.buildBackend) === "cli";
  const out = cli ? await buildWithCli(ctx, req, full) : await buildWithModule(ctx, req, full);
  if (!out.ok) return { ...out, project: req.project };
  const signed = await signImage(ctx.site, out.bytes, target, opts.kind, opts.sign, path.basename(opts.output));
  writeFileSync(opts.output, signed.bytes);
  if (["exe", "freestanding"].includes(opts.kind) && !target.startsWith("windows-")) chmodSync(opts.output, 0o755);
  const format = out.format || `${KINDS[opts.kind].label} (${target})`;
  return { ok: true, file: opts.output, size: signed.bytes.length, format, signature: signed.summary, diagnostics: out.diagnostics, project: req.project };
}

async function pickFile(vscode, title, extensions) {
  const picked = await vscode.window.showOpenDialog({ title, canSelectMany: false, filters: { PEM: extensions } });
  return picked?.[0]?.fsPath || null;
}

async function pickSigning(ctx, kind) {
  const { vscode, session, site } = ctx;
  const format = site.sign.signingKindFor(session.target, kind);
  if (!format) return { mode: "none" };
  const items = [
    { label: "No certificate", description: format === "macho" ? "the ad-hoc signature" : "unsigned", mode: "none" },
    { label: "Self-signed certificate", description: format === "macho" ? "Mach-O CMS, RSA-2048" : "Authenticode SHA-256, RSA-2048", mode: "selfSigned" },
    { label: "Certificate and private key (PEM)...", description: "RSA, or ECDSA P-256 or P-384", mode: "pem" },
  ];
  const pick = await vscode.window.showQuickPick(items, { title: "badc: Signature" });
  if (pick?.mode !== "pem") return pick ? { mode: pick.mode } : null;
  const certificate = await pickFile(vscode, "badc: Certificate (PEM)", ["pem", "crt", "cer"]);
  const privateKey = certificate && (await pickFile(vscode, "badc: Private key (PEM)", ["pem", "key"]));
  return privateKey ? { mode: "pem", certificate, privateKey } : null;
}

async function buildCommand(ctx, arg) {
  const { vscode, session, site } = ctx;
  const doc = await documentFor(vscode, arg);
  if (!isSupportedDocument(doc) || !supports(doc, "build")) {
    vscode.window.showWarningMessage("badc: open a source file to build it.");
    return null;
  }
  const kinds = Object.keys(KINDS).filter((k) => site.starters.isKindCompatible(k, session.target));
  const items = kinds.map((kind) => ({ label: KINDS[kind].label, description: kind, kind }));
  const kind = (await vscode.window.showQuickPick(items, { title: `badc: Build for ${session.target}` }))?.kind;
  const sign = kind && (await pickSigning(ctx, kind));
  const uri = sign && (await vscode.window.showSaveDialog({ title: `badc: ${KINDS[kind].label}`, defaultUri: vscode.Uri.file(defaultOutput(ctx, doc, session.target, kind)) }));
  if (!uri) return null;
  try {
    const result = await build(ctx, doc, { kind, sign, output: uri.fsPath });
    ctx.diagnostics?.apply(result.project, result.diagnostics, doc.uri);
    if (!result.ok) vscode.window.showErrorMessage(`badc: the build failed: ${result.error}`);
    else vscode.window.showInformationMessage(`badc: built ${summary(result)}.`);
    return result;
  } catch (err) {
    vscode.window.showErrorMessage(`badc: the build failed: ${err.message}`);
    return null;
  }
}

const summary = (r) => `${path.basename(r.file)}: ${r.format}, ${r.size} bytes${r.signature ? `, signed: ${r.signature}` : ""}`;

// The `badc` task type: one task per binary kind of the session's target,
// and any a tasks.json defines; a task's terminal shows the compiler's
// output, which the `$badc` problem matcher reads.
export class BuildTasks {
  constructor(ctx) {
    this.ctx = ctx;
  }

  provideTasks() {
    const { session, site } = this.ctx;
    const kinds = Object.keys(KINDS).filter((k) => site.starters.isKindCompatible(k, session.target));
    return kinds.map((binaryKind) => this.task({ type: "badc", binaryKind, target: session.target }));
  }

  resolveTask(task) {
    return task?.definition?.type === "badc" ? this.task(task.definition, task.name) : undefined;
  }

  task(def, name) {
    const { vscode } = this.ctx;
    const label = name || `${KINDS[def.binaryKind]?.label ?? def.binaryKind} for ${def.target || "the session's target"}`;
    const execution = new vscode.CustomExecution(async (resolved) => this.terminal(resolved || def));
    const task = new vscode.Task(def, vscode.TaskScope.Workspace, label, "badc", execution, "$badc");
    task.group = vscode.TaskGroup.Build;
    return task;
  }

  terminal(def) {
    const { vscode } = this.ctx;
    const write = new vscode.EventEmitter();
    const done = new vscode.EventEmitter();
    const out = (text) => write.fire(String(text).replace(/\r?\n/g, "\r\n"));
    return {
      onDidWrite: write.event,
      onDidClose: done.event,
      open: () => this.run(def, out).then((code) => done.fire(code)),
      close: () => {},
    };
  }

  async run(def, out) {
    const { vscode } = this.ctx;
    try {
      const workspaceRoot = workspaceRootForUri(vscode, vscode.window.activeTextEditor?.document.uri);
      const at = (p) => (p ? expandPath(p, { workspaceRoot }) : undefined);
      const doc = def.program ? await vscode.workspace.openTextDocument(vscode.Uri.file(at(def.program))) : vscode.window.activeTextEditor?.document;
      if (!isSupportedDocument(doc) || !supports(doc, "build")) throw new Error("no program: open a source file or set the task's `program`");
      const target = def.target || this.ctx.session.target;
      const sign = { mode: def.sign || "none", certificate: at(def.certificate), privateKey: at(def.privateKey), commonName: def.commonName };
      const output = at(def.output) || defaultOutput(this.ctx, doc, target, def.binaryKind);
      const opts = { kind: def.binaryKind, target, backend: def.backend, flags: def.flags, libraries: def.libraries, libraryPaths: def.libraryPaths, sign, output, onOutput: out };
      const result = await build(this.ctx, doc, opts);
      out(result.ok ? `wrote ${summary(result)}\n` : `badc: the build failed: ${result.error}\n`);
      return result.ok ? 0 : 1;
    } catch (err) {
      out(`badc: the build failed: ${err.message}\n`);
      return 1;
    }
  }
}

export function register(ctx) {
  const buildTasks = new BuildTasks(ctx);
  ctx.subscribe(ctx.vscode.tasks.registerTaskProvider("badc", buildTasks));
  ctx.command("badc.buildBinary", (arg) => buildCommand(ctx, arg));
  return { buildTasks };
}
