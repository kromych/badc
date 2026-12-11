// Cross-platform native binary builder supporting both:
//   - Bundled zero-toolchain WASM backend (with virtual `-I` and `-l`)
//   - Local native `badc` CLI backend (full `-I` include paths, `-L` library
//     paths, `-l` libraries, and host filesystem linking)
// Plus Mach-O CMS / PE Authenticode code signing (`sign.js`) and `badc` tasks.
import { spawn } from "node:child_process";
import { chmodSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import {
  collectDirtyBuffers,
  composeFlags,
  getDocumentBadcLang,
  isSupportedDocument,
  normalizeLibraryNames,
  prependCompilerFlags,
  readSettings,
  resolvePathList,
  workspaceRootForUri,
} from "./config.mjs";
import { collectProject, isCompilablePath } from "./projectCollector.mjs";

const BINARY_KIND_LABELS = {
  exe: "Executable",
  shared: "Shared Library (.so / .dylib / .dll)",
  obj: "Relocatable Object (.o)",
  freestanding: "Freestanding ELF (no libc)",
  "macos-bundle": "macOS Loadable Bundle (.bundle)",
  "win-gui": "Windows GUI Executable",
  "win-driver": "Windows Kernel Driver (.sys)",
  "win-native": "Windows NT Native Executable",
  "efi-app": "UEFI Application (.efi)",
  "efi-boot": "UEFI Boot Service Driver (.efi)",
  "efi-runtime": "UEFI Runtime Driver (.efi)",
  "efi-rom": "UEFI Option ROM (.rom)",
};

const CLI_BINARY_KIND_ARGS = {
  exe: [],
  shared: ["--shared"],
  obj: ["-c"],
  freestanding: ["--freestanding"],
  "macos-bundle": ["-bundle"],
  "win-gui": ["--subsystem=windows"],
  "win-driver": ["--subsystem=driver"],
  "win-native": ["--subsystem=native"],
  "efi-app": ["--subsystem=efi_application"],
  "efi-boot": ["--subsystem=efi_boot_service_driver"],
  "efi-runtime": ["--subsystem=efi_runtime_driver"],
  "efi-rom": ["--subsystem=efi_rom"],
};

const DIAG_LINE_RE =
  /^([^:\n]+):(\d+):\s+(error|warning|note):\s+(.*?)(?:\s+\[(B\d{4})\])?(?:\s+\[([^\]]+)\])?\s*$/;

async function sha256Hex(bytes) {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return Array.from(digest, (b) => b.toString(16).padStart(2, "0")).join("");
}

function isExecutableBinary(target, binaryKind) {
  if (target.startsWith("windows-")) return false;
  return binaryKind === "exe" || binaryKind === "freestanding";
}

export function defaultBinaryFilename(target, binaryKind) {
  const isWin = target.startsWith("windows-");
  const isMac = target.startsWith("macos-");
  switch (binaryKind) {
    case "obj":
      return `out-${target}.o`;
    case "shared":
      return isWin ? `out-${target}.dll` : isMac ? `libout-${target}.dylib` : `libout-${target}.so`;
    case "macos-bundle":
      return `out-${target}.bundle`;
    case "freestanding":
      return `out-${target}-freestanding.elf`;
    case "win-gui":
      return `out-${target}-gui.exe`;
    case "win-driver":
      return `out-${target}.sys`;
    case "win-native":
      return `out-${target}-native.exe`;
    case "efi-app":
      return `out-${target}.efi`;
    case "efi-boot":
      return `out-${target}-boot.efi`;
    case "efi-runtime":
      return `out-${target}-runtime.efi`;
    case "efi-rom":
      return `out-${target}.rom`;
    default:
      return isWin ? `out-${target}.exe` : `out-${target}`;
  }
}

export function splitShellArgs(input) {
  const out = [];
  let cur = "";
  let inWord = false;
  let quote = null;
  const s = String(input || "");
  for (let i = 0; i < s.length; i++) {
    const ch = s[i];
    if (quote === "'") {
      if (ch === "'") quote = null;
      else cur += ch;
    } else if (quote === '"') {
      if (ch === '"') {
        quote = null;
      } else if (ch === "\\" && i + 1 < s.length && /["\\$`]/.test(s[i + 1])) {
        cur += s[++i];
      } else {
        cur += ch;
      }
    } else if (/\s/.test(ch)) {
      if (inWord) {
        out.push(cur);
        cur = "";
        inWord = false;
      }
    } else if (ch === "'" || ch === '"') {
      quote = ch;
      inWord = true;
    } else if (ch === "\\" && i + 1 < s.length) {
      inWord = true;
      cur += s[++i];
    } else {
      inWord = true;
      cur += ch;
    }
  }
  if (inWord) out.push(cur);
  return out;
}

export function buildNativeCliArgs({
  target = "linux-x64",
  binaryKind = "exe",
  flags = "",
  includePaths = [],
  libraryPaths = [],
  libraries = [],
  inputFiles = [],
  outputPath = null,
}) {
  const argv = [`--target=${target}`, ...(CLI_BINARY_KIND_ARGS[binaryKind] || [])];
  for (const inc of includePaths) {
    if (inc) argv.push("-I", inc);
  }
  for (const libDir of libraryPaths) {
    if (libDir) argv.push("-L", libDir);
  }
  for (const flag of splitShellArgs(flags)) {
    if (flag === "--") break;
    argv.push(flag);
  }
  for (const file of inputFiles) {
    argv.push(file);
  }
  for (const lib of normalizeLibraryNames(libraries)) {
    argv.push(`-l${lib}`);
  }
  if (outputPath) {
    argv.push("-o", outputPath);
  }
  return argv;
}

export function parseCliDiagnostics(stderrText, baseDir = "") {
  const diags = [];
  for (const rawLine of String(stderrText || "").split(/\r?\n/)) {
    const m = DIAG_LINE_RE.exec(rawLine);
    if (!m) continue;
    const rawFile = m[1].trim();
    const rel =
      baseDir && path.isAbsolute(rawFile)
        ? path.relative(baseDir, rawFile).split(path.sep).join("/")
        : rawFile;
    diags.push({
      file: rel.startsWith("..") ? rawFile : rel,
      line: Number(m[2]) || 1,
      severity: m[3],
      text: m[4].trim(),
      code: m[5] || "",
      name: (m[6] || "").replace(/^-W/, ""),
      rendered: rawLine,
    });
  }
  return diags;
}

export function runNativeCliBuild({
  cliPath = "badc",
  target = "linux-x64",
  binaryKind = "exe",
  flags = "",
  includePaths = [],
  libraryPaths = [],
  libraries = [],
  inputFiles = [],
  outputPath,
  cwd = process.cwd(),
  onOutput = null,
}) {
  const argv = buildNativeCliArgs({
    target,
    binaryKind,
    flags,
    includePaths,
    libraryPaths,
    libraries,
    inputFiles,
    outputPath,
  });

  return new Promise((resolve) => {
    let stdout = "";
    let stderr = "";
    let child;
    try {
      child = spawn(cliPath, argv, { cwd, stdio: ["ignore", "pipe", "pipe"] });
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      resolve({
        ok: false,
        exitCode: 1,
        stdout: "",
        stderr: msg,
        error: `Failed to start \`${cliPath}\`: ${msg}`,
        diagnostics: [],
        argv,
        bytes: null,
      });
      return;
    }

    child.stdout.on("data", (chunk) => {
      const text = chunk.toString("utf8");
      stdout += text;
      if (onOutput) onOutput(1, text);
    });
    child.stderr.on("data", (chunk) => {
      const text = chunk.toString("utf8");
      stderr += text;
      if (onOutput) onOutput(2, text);
    });
    child.on("error", (err) => {
      const msg =
        err.code === "ENOENT"
          ? `Native compiler \`${cliPath}\` was not found on PATH. Set \`badc.native.cliPath\` or switch to the bundled WASM backend.`
          : err.message;
      resolve({
        ok: false,
        exitCode: 1,
        stdout,
        stderr: stderr || msg,
        error: msg,
        diagnostics: parseCliDiagnostics(stderr, cwd),
        argv,
        bytes: null,
      });
    });
    child.on("close", (code) => {
      const diagnostics = parseCliDiagnostics(stderr, cwd);
      const ok = code === 0 && outputPath && existsSync(outputPath);
      const bytes = ok ? new Uint8Array(readFileSync(outputPath)) : null;
      resolve({
        ok,
        exitCode: code ?? 1,
        stdout,
        stderr,
        error: ok ? "" : stderr.trim() || `\`${cliPath}\` exited with code ${code}`,
        diagnostics,
        argv,
        bytes,
      });
    });
  });
}

function toStoredPath(absPath, workspaceRoot) {
  if (workspaceRoot) {
    const rel = path.relative(workspaceRoot, absPath);
    if (rel === "") return "${workspaceFolder}";
    if (rel && !rel.startsWith("..") && !path.isAbsolute(rel)) {
      return `\${workspaceFolder}/${rel.split(path.sep).join("/")}`;
    }
  }
  return absPath;
}

export class BadcBuilder {
  constructor({ vscode, wasmClient, runtimeModules, diagnosticsManager, getSessionState }) {
    this.vscode = vscode;
    this.wasmClient = wasmClient;
    this.runtime = runtimeModules;
    this.diagnosticsManager = diagnosticsManager;
    this.getSessionState = getSessionState;
  }

  async #updateArraySetting(settingKey, nextValues) {
    const cfg = this.vscode.workspace.getConfiguration("badc");
    const hasWs = Boolean(this.vscode.workspace.workspaceFolders?.length);
    const target = hasWs
      ? this.vscode.ConfigurationTarget?.Workspace ?? 2
      : this.vscode.ConfigurationTarget?.Global ?? 1;
    await cfg.update(settingKey, nextValues, target);
  }

  async #configurePathSetting({ settingKey, title, flagLabel }) {
    const wsRoot = workspaceRootForUri(this.vscode, this.vscode.window.activeTextEditor?.document?.uri);
    for (;;) {
      const cfg = this.vscode.workspace.getConfiguration("badc");
      const current = [...(cfg.get(settingKey, []) || [])];
      const items = [
        { id: "__add_folder__", label: `$(folder-opened) Add ${flagLabel} Folder...`, description: "Pick a directory on disk" },
        { id: "__add_manual__", label: `$(edit) Add ${flagLabel} Path Manually...`, description: "Supports ${workspaceFolder}" },
        ...current.map((p, idx) => ({
          id: `__remove_${idx}__`,
          index: idx,
          label: `$(trash) ${p}`,
          description: "Click to remove",
        })),
        { id: "__done__", label: "$(check) Done", description: `${current.length} path(s) configured` },
      ];
      const pick = await this.vscode.window.showQuickPick(items, {
        title,
        placeHolder: current.length
          ? `${current.length} ${flagLabel} path(s) active -- select to add or remove`
          : `No ${flagLabel} paths configured yet`,
      });
      if (!pick || pick.id === "__done__") return current;

      if (pick.id === "__add_folder__") {
        const picked = await this.vscode.window.showOpenDialog({
          title: `Select ${flagLabel} Directory`,
          canSelectFiles: false,
          canSelectFolders: true,
          canSelectMany: true,
          defaultUri: wsRoot ? this.vscode.Uri.file(wsRoot) : undefined,
        });
        if (picked && picked.length > 0) {
          for (const uri of picked) {
            const entry = toStoredPath(uri.fsPath, wsRoot);
            if (!current.includes(entry)) current.push(entry);
          }
          await this.#updateArraySetting(settingKey, current);
        }
      } else if (pick.id === "__add_manual__") {
        const entered = await this.vscode.window.showInputBox({
          title: `Add ${flagLabel} Path`,
          prompt: "Enter an absolute path or a path relative to ${workspaceFolder}",
          placeHolder: "${workspaceFolder}/include",
        });
        if (entered && entered.trim()) {
          const clean = entered.trim();
          if (!current.includes(clean)) {
            current.push(clean);
            await this.#updateArraySetting(settingKey, current);
          }
        }
      } else if (pick.index !== undefined) {
        current.splice(pick.index, 1);
        await this.#updateArraySetting(settingKey, current);
      }
    }
  }

  configureIncludePaths() {
    return this.#configurePathSetting({
      settingKey: "native.includePaths",
      title: "badc: Configure Include Paths (-I)",
      flagLabel: "-I Include",
    });
  }

  configureLibraryPaths() {
    return this.#configurePathSetting({
      settingKey: "native.libraryPaths",
      title: "badc: Configure Library Paths (-L)",
      flagLabel: "-L Library",
    });
  }

  async configureLibraries() {
    for (;;) {
      const cfg = this.vscode.workspace.getConfiguration("badc");
      const current = [...(cfg.get("native.libraries", []) || [])];
      const items = [
        { id: "__add__", label: "$(add) Add Library (-l)...", description: "e.g. m, pthread, sqlite3, user32" },
        ...current.map((lib, idx) => ({
          id: `__remove_${idx}__`,
          index: idx,
          label: `$(trash) -l${lib}`,
          description: "Click to remove",
        })),
        { id: "__done__", label: "$(check) Done", description: `${current.length} library(ies) configured` },
      ];
      const pick = await this.vscode.window.showQuickPick(items, {
        title: "badc: Configure Linked Libraries (-l)",
      });
      if (!pick || pick.id === "__done__") return current;
      if (pick.id === "__add__") {
        const entered = await this.vscode.window.showInputBox({
          title: "Add Library Name (-l)",
          prompt: "Library name without leading `-l` (e.g. m, pthread, z, user32)",
          placeHolder: "m",
        });
        const clean = String(entered || "").trim().replace(/^-l/, "");
        if (clean && !current.includes(clean)) {
          current.push(clean);
          await this.#updateArraySetting("native.libraries", current);
        }
      } else if (pick.index !== undefined) {
        current.splice(pick.index, 1);
        await this.#updateArraySetting("native.libraries", current);
      }
    }
  }

  async #pickBackendAndPaths(settings) {
    for (;;) {
      const fresh = readSettings(this.vscode);
      const incCount = fresh.includePaths.length;
      const libDirCount = fresh.libraryPaths.length;
      const libCount = fresh.libraries.length;
      const autoPrefersCli = fresh.nativeBackend === "cli" || (fresh.nativeBackend === "auto" && libDirCount > 0);
      const pathSummary = `-I (${incCount}), -L (${libDirCount}), -l (${libCount})`;

      const wasmOption = {
        id: "wasm",
        label: "$(globe) Build with Bundled WASM",
        description: `Zero-toolchain | -I (${incCount} virtual), -l (${libCount})`,
      };
      const cliOption = {
        id: "cli",
        label: `$(terminal) Build with Native CLI (${fresh.cliPath})`,
        description: `Host filesystem & libs | ${pathSummary}`,
      };
      const items = autoPrefersCli ? [cliOption, wasmOption] : [wasmOption, cliOption];
      items.push(
        { id: "cfg_inc", label: "$(folder-opened) Configure Include Paths (-I)...", description: `${incCount} configured` },
        { id: "cfg_lib_dir", label: "$(library) Configure Library Paths (-L)...", description: `${libDirCount} configured` },
        { id: "cfg_libs", label: "$(plug) Configure Libraries (-l)...", description: `${libCount} configured` }
      );

      const pick = await this.vscode.window.showQuickPick(items, {
        title: "badc: Select Build Backend or Configure -I / -L / -l",
        placeHolder: autoPrefersCli
          ? `Recommended: Native CLI (${pathSummary})`
          : `Recommended: Bundled WASM (${pathSummary})`,
      });
      if (!pick) return null;
      if (pick.id === "cfg_inc") {
        await this.configureIncludePaths();
        continue;
      }
      if (pick.id === "cfg_lib_dir") {
        await this.configureLibraryPaths();
        continue;
      }
      if (pick.id === "cfg_libs") {
        await this.configureLibraries();
        continue;
      }
      return { backend: pick.id, settings: readSettings(this.vscode) };
    }
  }

  async #maybeSignBytes(bytes, target, binaryKind, filename) {
    const { signingKindFor, generateSelfSignedIdentity, importPemIdentity, signBinary } = this.runtime.sign;
    const signKind = signingKindFor(target, binaryKind);
    if (!signKind) return { bytes, signNote: "" };

    const signChoice = await this.vscode.window.showQuickPick(
      [
        {
          id: "none",
          label: "No extra signature",
          description: signKind === "macho" ? "Keep built-in ad-hoc Mach-O signature" : "Unsigned PE binary",
        },
        {
          id: "self",
          label: "Sign with ephemeral self-signed X.509 certificate",
          description: signKind === "macho" ? "Mach-O CMS (RSA-2048)" : "PE Authenticode SHA-256 (RSA-2048)",
        },
        {
          id: "pem",
          label: "Sign with existing PEM certificate + private key...",
          description: "RSA or ECDSA P-256 / P-384",
        },
      ],
      { title: "badc: Code Signing" }
    );
    if (!signChoice) return null;

    if (signChoice.id === "self") {
      const cn = await this.vscode.window.showInputBox({
        title: "Self-Signed Certificate Common Name",
        value: "badc Local Code Signing",
      });
      if (cn === undefined) return null;
      const identity = await generateSelfSignedIdentity(cn);
      const signed = await signBinary(bytes, target, binaryKind, identity, filename);
      return { bytes: signed.bytes, signNote: ` | signed: ${signed.summary}` };
    }

    if (signChoice.id === "pem") {
      const certPick = await this.vscode.window.showOpenDialog({
        title: "Select Certificate PEM File",
        canSelectMany: false,
        filters: { "PEM Certificates": ["pem", "crt", "cer"] },
      });
      if (!certPick || certPick.length === 0) return null;
      const keyPick = await this.vscode.window.showOpenDialog({
        title: "Select Private Key PEM File",
        canSelectMany: false,
        filters: { "PEM Keys": ["pem", "key"] },
      });
      if (!keyPick || keyPick.length === 0) return null;
      const certPem = readFileSync(certPick[0].fsPath, "utf8");
      const keyPem = readFileSync(keyPick[0].fsPath, "utf8");
      const identity = await importPemIdentity(certPem, keyPem);
      const signed = await signBinary(bytes, target, binaryKind, identity, filename);
      return { bytes: signed.bytes, signNote: ` | signed: ${signed.summary}` };
    }

    return { bytes, signNote: "" };
  }

  async buildInteractive(uriOrEditor) {
    const doc = uriOrEditor?.document || this.vscode.window.activeTextEditor?.document;
    if (!doc || !isSupportedDocument(doc)) {
      this.vscode.window.showWarningMessage("Open a C, Modula-2, Hare, C3, or Assembly file to build.");
      return null;
    }

    const { TARGET_META, BINARY_KINDS, isKindCompatible } = this.runtime.starters;
    const initialSettings = readSettings(this.vscode);
    const session = this.getSessionState();
    const currentTarget = session.target || initialSettings.target;

    const targetItems = Object.entries(TARGET_META).map(([id, meta]) => ({
      label: id,
      description: `${meta.label} (${meta.execFmt})`,
      picked: id === currentTarget,
      id,
    }));
    const pickedTarget = await this.vscode.window.showQuickPick(targetItems, {
      title: "badc: Select Target Platform",
      placeHolder: `Current: ${currentTarget}`,
    });
    if (!pickedTarget) return null;
    const target = pickedTarget.id;

    const kindItems = Object.keys(BINARY_KINDS)
      .filter((k) => isKindCompatible(k, target))
      .map((id) => ({
        label: id,
        description: BINARY_KIND_LABELS[id] || id,
        id,
      }));
    const pickedKind = await this.vscode.window.showQuickPick(kindItems, {
      title: `badc: Select Binary Kind for ${target}`,
    });
    if (!pickedKind) return null;
    const binaryKind = pickedKind.id;

    const backendChoice = await this.#pickBackendAndPaths(initialSettings);
    if (!backendChoice) return null;
    const { backend, settings } = backendChoice;

    const optimize = session.optimize !== undefined ? session.optimize : settings.optimize;
    const baseFlags = composeFlags(settings.flags, optimize);
    const lang = getDocumentBadcLang(doc);
    const wsRoot = workspaceRootForUri(this.vscode, doc.uri);
    const baseDir = doc.uri.scheme === "file" ? path.dirname(doc.uri.fsPath) : wsRoot || process.cwd();
    const includePaths = resolvePathList(settings.includePaths, { workspaceRoot: wsRoot, baseDir });
    const libraryPaths = resolvePathList(settings.libraryPaths, { workspaceRoot: wsRoot, baseDir });
    const libraries = normalizeLibraryNames(settings.libraries);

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

    if (backend === "cli") {
      const inputFiles = [];
      for (const f of project.files) {
        const fsPath = project.virtualToFs.get(f.name);
        if (fsPath && isCompilablePath(fsPath)) inputFiles.push(fsPath);
      }
      if (inputFiles.length === 0) {
        this.vscode.window.showErrorMessage("Save the file to disk before building with the native badc CLI.");
        return null;
      }

      const defaultName = defaultBinaryFilename(target, binaryKind);
      const saveUri = await this.vscode.window.showSaveDialog({
        title: `Save Native CLI Output (${target} ${binaryKind})`,
        defaultUri: this.vscode.Uri.file(path.join(project.baseDir, defaultName)),
      });
      if (!saveUri) return null;

      const cliRes = await runNativeCliBuild({
        cliPath: settings.cliPath,
        target,
        binaryKind,
        flags: baseFlags,
        includePaths,
        libraryPaths,
        libraries,
        inputFiles,
        outputPath: saveUri.fsPath,
        cwd: project.baseDir,
      });

      if (this.diagnosticsManager) {
        this.diagnosticsManager.applyDiagnostics(project, cliRes.diagnostics, doc.uri);
      }
      if (!cliRes.ok || !cliRes.bytes) {
        this.vscode.window.showErrorMessage(`badc native CLI build failed: ${cliRes.error}`);
        return null;
      }

      const signed = await this.#maybeSignBytes(
        cliRes.bytes,
        target,
        binaryKind,
        path.basename(saveUri.fsPath)
      );
      if (!signed) return null;
      if (signed.signNote) {
        writeFileSync(saveUri.fsPath, signed.bytes);
      }
      if (isExecutableBinary(target, binaryKind)) {
        try {
          chmodSync(saveUri.fsPath, 0o755);
        } catch {
          // Ignore.
        }
      }
      const digest = await sha256Hex(signed.bytes);
      this.vscode.window.showInformationMessage(
        `Built ${path.basename(saveUri.fsPath)} via ${settings.cliPath} (${signed.bytes.length} B${signed.signNote}) SHA-256: ${digest.slice(0, 16)}...`
      );
      return {
        backend: "cli",
        path: saveUri.fsPath,
        bytes: signed.bytes,
        sha256: digest,
        argv: cliRes.argv,
        signNote: signed.signNote,
      };
    }

    // Bundled WASM backend
    const wasmFlags = prependCompilerFlags(baseFlags, {
      virtualIncludeDirs: project.virtualIncludeDirs,
      libraries,
    });
    const res = await this.wasmClient.run({
      mode: "build",
      target,
      flags: wasmFlags,
      binaryKind,
      files: project.files,
      activeFile: project.activeFile,
      timeoutMs: 30000,
    });

    if (this.diagnosticsManager) {
      this.diagnosticsManager.applyDiagnostics(project, res.meta.diagnostics || [], doc.uri);
    }

    if (!res.meta.ok || !res.binary) {
      this.vscode.window.showErrorMessage(`badc build failed: ${res.meta.error || "no output produced"}`);
      return null;
    }

    const signed = await this.#maybeSignBytes(res.binary, target, binaryKind, res.meta.binary_name);
    if (!signed) return null;

    const defaultName = res.meta.binary_name || defaultBinaryFilename(target, binaryKind);
    const saveUri = await this.vscode.window.showSaveDialog({
      title: `Save ${res.meta.binary_format || binaryKind}`,
      defaultUri: this.vscode.Uri.file(path.join(project.baseDir, defaultName)),
    });
    if (!saveUri) return null;

    writeFileSync(saveUri.fsPath, signed.bytes);
    if (isExecutableBinary(target, binaryKind)) {
      try {
        chmodSync(saveUri.fsPath, 0o755);
      } catch {
        // Ignore on filesystems that do not support POSIX chmod.
      }
    }

    const digest = await sha256Hex(signed.bytes);
    this.vscode.window.showInformationMessage(
      `Built ${path.basename(saveUri.fsPath)} (${signed.bytes.length} B, ${res.meta.binary_format}${signed.signNote}) SHA-256: ${digest.slice(0, 16)}...`
    );
    return {
      backend: "wasm",
      path: saveUri.fsPath,
      bytes: signed.bytes,
      sha256: digest,
      meta: res.meta,
      signNote: signed.signNote,
    };
  }
}

export class BadcTaskProvider {
  constructor({ vscode, wasmClient, getSessionState }) {
    this.vscode = vscode;
    this.wasmClient = wasmClient;
    this.getSessionState = getSessionState;
  }

  provideTasks() {
    const settings = readSettings(this.vscode);
    const session = this.getSessionState();
    const target = session.target || settings.target;
    const defs = [
      { type: "badc", action: "run", label: "Run current file (SSA interpreter)" },
      { type: "badc", action: "build", target, binaryKind: "exe", label: `Build executable (${target})` },
      { type: "badc", action: "build", target, binaryKind: "obj", label: `Build relocatable object (${target})` },
      {
        type: "badc",
        action: "build",
        backend: "cli",
        target,
        binaryKind: "exe",
        label: `Build executable via native CLI (${target})`,
      },
    ];
    return defs.map((def) => this.#makeTask(def));
  }

  resolveTask(task) {
    if (task?.definition?.type !== "badc") return undefined;
    return this.#makeTask(task.definition, task.name);
  }

  #makeTask(definition, nameOverride) {
    const action = definition.action || "build";
    const label = nameOverride || definition.label || `badc: ${action}`;
    const exec = new this.vscode.CustomExecution(async () => this.#createTaskPty(definition));
    const task = new this.vscode.Task(
      definition,
      this.vscode.TaskScope.Workspace,
      label,
      "badc",
      exec,
      "$badc"
    );
    if (action === "build") {
      task.group = this.vscode.TaskGroup.Build;
    }
    return task;
  }

  #createTaskPty(def) {
    const writeEmitter = new this.vscode.EventEmitter();
    const closeEmitter = new this.vscode.EventEmitter();
    const writeLine = (s) => writeEmitter.fire(`${String(s).replace(/\r?\n/g, "\r\n")}\r\n`);

    return {
      onDidWrite: writeEmitter.event,
      onDidClose: closeEmitter.event,
      open: async () => {
        try {
          const settings = readSettings(this.vscode);
          const session = this.getSessionState();
          const target = def.target || session.target || settings.target;
          const binaryKind = def.binaryKind || "exe";
          const optimize = session.optimize !== undefined ? session.optimize : settings.optimize;
          const baseFlags = def.flags !== undefined ? def.flags : composeFlags(settings.flags, optimize);
          const editor = this.vscode.window.activeTextEditor;
          const activePath = def.program || (editor?.document.uri.scheme === "file" ? editor.document.uri.fsPath : null);
          const wsRoot = workspaceRootForUri(this.vscode, editor?.document.uri);
          const baseDir = activePath ? path.dirname(path.resolve(activePath)) : wsRoot || process.cwd();

          const includePaths = resolvePathList(
            [...settings.includePaths, ...(Array.isArray(def.includePaths) ? def.includePaths : [])],
            { workspaceRoot: wsRoot, baseDir }
          );
          const libraryPaths = resolvePathList(
            [...settings.libraryPaths, ...(Array.isArray(def.libraryPaths) ? def.libraryPaths : [])],
            { workspaceRoot: wsRoot, baseDir }
          );
          const libraries = normalizeLibraryNames([
            ...settings.libraries,
            ...(Array.isArray(def.libraries) ? def.libraries : []),
          ]);

          const project = collectProject({
            activeFilePath: activePath,
            activeContent: !def.program && editor ? editor.document.getText() : null,
            activeLanguage: editor ? getDocumentBadcLang(editor.document) : "c",
            workspaceRoot: wsRoot,
            scope: def.projectScope || settings.projectScope,
            includePaths,
            dirtyBuffers: collectDirtyBuffers(this.vscode),
            maxFiles: settings.maxProjectFiles,
            maxBytes: settings.maxSourceKiB * 1024,
          });

          const mode = def.action === "run" ? "run" : "build";
          const requestedBackend = def.backend || settings.nativeBackend || "auto";
          const useCli =
            mode === "build" &&
            (requestedBackend === "cli" || (requestedBackend === "auto" && libraryPaths.length > 0));

          if (useCli) {
            const cliPath = def.cliPath || settings.cliPath || "badc";
            const inputFiles = [];
            for (const f of project.files) {
              const fsPath = project.virtualToFs.get(f.name);
              if (fsPath && isCompilablePath(fsPath)) inputFiles.push(fsPath);
            }
            const outPath = def.output
              ? path.resolve(project.baseDir, def.output)
              : path.join(project.baseDir, defaultBinaryFilename(target, binaryKind));
            writeLine(`> ${cliPath} --target=${target} (${includePaths.length} -I, ${libraryPaths.length} -L, ${libraries.length} -l)`);
            const cliRes = await runNativeCliBuild({
              cliPath,
              target,
              binaryKind,
              flags: baseFlags,
              includePaths,
              libraryPaths,
              libraries,
              inputFiles,
              outputPath: outPath,
              cwd: project.baseDir,
              onOutput: (_fd, text) => writeEmitter.fire(text.replace(/\r?\n/g, "\r\n")),
            });
            if (!cliRes.ok) {
              if (cliRes.error && !cliRes.stderr.includes(cliRes.error)) writeLine(cliRes.error);
              closeEmitter.fire(cliRes.exitCode || 1);
              return;
            }
            writeLine(`Wrote ${outPath} (${cliRes.bytes.length} bytes via ${cliPath})`);
            closeEmitter.fire(0);
            return;
          }

          const flags = prependCompilerFlags(baseFlags, {
            virtualIncludeDirs: project.virtualIncludeDirs,
            libraries: mode === "build" ? libraries : [],
          });
          writeLine(`> badc task (${mode}) target=${target} kind=${binaryKind} flags=${flags}`);
          const res = await this.wasmClient.run({
            mode,
            target,
            flags,
            binaryKind,
            files: project.files,
            activeFile: project.activeFile,
            timeoutMs: settings.runTimeoutSeconds * 1000,
            onStream: (_fd, text) => writeEmitter.fire(text.replace(/\r?\n/g, "\r\n")),
          });
          for (const d of res.meta.diagnostics || []) {
            writeLine(d.rendered || d.text);
          }
          if (!res.meta.ok) {
            if (res.meta.error) writeLine(res.meta.error);
            closeEmitter.fire(1);
            return;
          }
          if (mode === "build" && res.binary) {
            const outPath = def.output
              ? path.resolve(project.baseDir, def.output)
              : path.join(project.baseDir, res.meta.binary_name || defaultBinaryFilename(target, binaryKind));
            writeFileSync(outPath, res.binary);
            if (isExecutableBinary(target, binaryKind)) {
              try {
                chmodSync(outPath, 0o755);
              } catch {
                // Ignore.
              }
            }
            writeLine(`Wrote ${outPath} (${res.binary.length} bytes, ${res.meta.binary_format})`);
          }
          closeEmitter.fire(mode === "run" ? Number(res.meta.exit_code ?? 0) : 0);
        } catch (err) {
          writeLine(err instanceof Error ? err.message : String(err));
          closeEmitter.fire(1);
        }
      },
      close: () => {
        writeEmitter.dispose();
        closeEmitter.dispose();
      },
    };
  }
}
