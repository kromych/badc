// Interoperability with `badc.dev/playground/`:
// - Scaffold any playground example in C, Modula-2, Hare, C3, or Assembly
// - Copy shareable `https://badc.dev/playground/#v1z=...` URLs (via share.js)
// - Export and import `.badc.json` / `.zip` projects (via transfer.js)
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import {
  collectDirtyBuffers,
  composeFlags,
  getDocumentBadcLang,
  isSupportedDocument,
  readSettings,
  workspaceRootForUri,
} from "./config.mjs";
import { collectProject } from "./projectCollector.mjs";

const PLAYGROUND_URL = "https://badc.dev/playground/";

export class BadcPlaygroundInterop {
  constructor({ vscode, runtimeModules, getSessionState }) {
    this.vscode = vscode;
    this.runtime = runtimeModules;
    this.getSessionState = getSessionState;
  }

  async newFromExample() {
    const { EXAMPLES, exampleLanguages, exampleVariant } = this.runtime.starters;
    const { LANGUAGES } = this.runtime.highlight;

    const exPick = await this.vscode.window.showQuickPick(
      EXAMPLES.map((ex) => ({
        label: ex.name,
        description: exampleLanguages(ex)
          .map((l) => LANGUAGES[l]?.label || l)
          .join(", "),
        detail: `${ex.mode}${ex.target ? ` (${ex.target})` : ""}${ex.flags ? ` | ${ex.flags}` : ""}`,
        ex,
      })),
      { title: "badc: New from Playground Example" }
    );
    if (!exPick) return null;

    const langs = exampleLanguages(exPick.ex);
    let lang = langs[0];
    if (langs.length > 1) {
      const langPick = await this.vscode.window.showQuickPick(
        langs.map((l) => ({ label: LANGUAGES[l]?.label || l, id: l })),
        { title: `Select Language for "${exPick.ex.name}"` }
      );
      if (!langPick) return null;
      lang = langPick.id;
    }

    const session = this.getSessionState();
    const target = exPick.ex.target || session.target || readSettings(this.vscode).target;
    const variant = exampleVariant(exPick.ex, lang, target);
    if (!variant || !variant.files?.length) return null;

    const wsRoot = workspaceRootForUri(this.vscode, null);
    if (!wsRoot && variant.files.length === 1) {
      const doc = await this.vscode.workspace.openTextDocument({
        content: variant.files[0].content,
        language: lang === "c" ? "c" : `badc-${lang}`,
      });
      await this.vscode.window.showTextDocument(doc);
      return { files: variant.files };
    }

    const folderPick = await this.vscode.window.showOpenDialog({
      title: `Choose Destination Folder for "${exPick.ex.name}"`,
      canSelectFiles: false,
      canSelectFolders: true,
      canSelectMany: false,
      defaultUri: wsRoot ? this.vscode.Uri.file(wsRoot) : undefined,
    });
    if (!folderPick || folderPick.length === 0) return null;

    const destDir = path.join(folderPick[0].fsPath, `${exPick.ex.id}-${lang}`);
    mkdirSync(destDir, { recursive: true });

    const written = [];
    for (const f of variant.files) {
      const full = path.join(destDir, f.name);
      mkdirSync(path.dirname(full), { recursive: true });
      writeFileSync(full, f.content, "utf8");
      written.push(full);
    }

    if (written.length > 0) {
      const doc = await this.vscode.workspace.openTextDocument(this.vscode.Uri.file(written[0]));
      await this.vscode.window.showTextDocument(doc);
    }
    this.vscode.window.showInformationMessage(
      `Created ${written.length} file(s) in ${destDir}`
    );
    return { destDir, files: written };
  }

  async copyShareLink(editorOrUri) {
    const doc = editorOrUri?.document || this.vscode.window.activeTextEditor?.document;
    if (!doc || !isSupportedDocument(doc)) {
      this.vscode.window.showWarningMessage("Open a supported badc file to create a playground share link.");
      return null;
    }

    const settings = readSettings(this.vscode);
    const session = this.getSessionState();
    const target = session.target || settings.target;
    const optimize = session.optimize !== undefined ? session.optimize : settings.optimize;
    const flags = composeFlags(settings.flags, optimize);
    const lang = getDocumentBadcLang(doc);

    const project = collectProject({
      activeFilePath: doc.uri.scheme === "file" ? doc.uri.fsPath : null,
      activeContent: doc.getText(),
      activeLanguage: lang,
      workspaceRoot: workspaceRootForUri(this.vscode, doc.uri),
      scope: settings.projectScope,
      dirtyBuffers: collectDirtyBuffers(this.vscode),
      maxFiles: 32,
      maxBytes: 32 * 1024,
    });

    try {
      const hash = await this.runtime.share.encodeShareHash({
        files: project.files,
        activeFile: project.activeFile,
        target,
        mode: lang === "asm" ? "asm" : "run",
        binaryKind: "exe",
        flags,
        lang,
      });
      const url = `${PLAYGROUND_URL}${hash}`;
      await this.vscode.env.clipboard.writeText(url);
      const action = await this.vscode.window.showInformationMessage(
        `Copied badc playground share link (${url.length} chars).`,
        "Open in Browser"
      );
      if (action === "Open in Browser") {
        await this.vscode.env.openExternal(this.vscode.Uri.parse(url));
      }
      return url;
    } catch (err) {
      this.vscode.window.showErrorMessage(
        `Could not encode playground share link: ${err instanceof Error ? err.message : String(err)}`
      );
      return null;
    }
  }

  async exportProjectJson(editorOrUri) {
    const doc = editorOrUri?.document || this.vscode.window.activeTextEditor?.document;
    if (!doc || !isSupportedDocument(doc)) {
      this.vscode.window.showWarningMessage("Open a supported badc file to export a playground project.");
      return null;
    }

    const settings = readSettings(this.vscode);
    const session = this.getSessionState();
    const target = session.target || settings.target;
    const optimize = session.optimize !== undefined ? session.optimize : settings.optimize;
    const flags = composeFlags(settings.flags, optimize);
    const lang = getDocumentBadcLang(doc);

    const project = collectProject({
      activeFilePath: doc.uri.scheme === "file" ? doc.uri.fsPath : null,
      activeContent: doc.getText(),
      activeLanguage: lang,
      workspaceRoot: workspaceRootForUri(this.vscode, doc.uri),
      scope: settings.projectScope,
      dirtyBuffers: collectDirtyBuffers(this.vscode),
      maxFiles: 32,
      maxBytes: 32 * 1024,
    });

    const projectName = path.basename(project.baseDir) || "badc-project";
    const jsonText = this.runtime.transfer.serializeProjectJson({
      name: projectName,
      target,
      binaryKind: "exe",
      mode: lang === "asm" ? "asm" : "run",
      flags,
      lang,
      activeFile: project.activeFile,
      files: project.files,
    });

    const slug = this.runtime.transfer.slugifyFilename(projectName);
    const saveUri = await this.vscode.window.showSaveDialog({
      title: "Export badc Playground Project",
      defaultUri: this.vscode.Uri.file(path.join(project.baseDir, `${slug}.badc.json`)),
      filters: { "badc Playground Project": ["json"] },
    });
    if (!saveUri) return null;

    writeFileSync(saveUri.fsPath, jsonText, "utf8");
    this.vscode.window.showInformationMessage(`Exported ${path.basename(saveUri.fsPath)}`);
    return saveUri.fsPath;
  }

  async importProject() {
    const pick = await this.vscode.window.showOpenDialog({
      title: "Import badc Playground Project (.badc.json or .zip)",
      canSelectMany: false,
      filters: { "badc Playground Project": ["json", "zip"] },
    });
    if (!pick || pick.length === 0) return null;

    const srcPath = pick[0].fsPath;
    const bytes = readFileSync(srcPath);
    const fileLike = {
      name: path.basename(srcPath),
      size: bytes.length,
      arrayBuffer: async () => bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength),
    };
    const settings = readSettings(this.vscode);
    const parsed = await this.runtime.transfer.importProjectFile(fileLike, settings.maxSourceKiB * 1024);
    if (!parsed.ok || !parsed.projects?.length) {
      this.vscode.window.showErrorMessage(`Import failed: ${parsed.error || "invalid file"}`);
      return null;
    }

    const proj = parsed.projects[0];
    const destPick = await this.vscode.window.showOpenDialog({
      title: `Extract "${proj.name}" Into Folder`,
      canSelectFiles: false,
      canSelectFolders: true,
      canSelectMany: false,
      defaultUri: this.vscode.Uri.file(path.dirname(srcPath)),
    });
    if (!destPick || destPick.length === 0) return null;

    const slug = this.runtime.transfer.slugifyFilename(proj.name);
    const destDir = path.join(destPick[0].fsPath, slug);
    mkdirSync(destDir, { recursive: true });
    let activeFull = null;
    for (const f of proj.files) {
      const full = path.join(destDir, f.name);
      mkdirSync(path.dirname(full), { recursive: true });
      writeFileSync(full, f.content, "utf8");
      if (f.name === proj.activeFile) activeFull = full;
    }

    const lead = activeFull || path.join(destDir, proj.files[0].name);
    const doc = await this.vscode.workspace.openTextDocument(this.vscode.Uri.file(lead));
    await this.vscode.window.showTextDocument(doc);
    this.vscode.window.showInformationMessage(
      `Imported "${proj.name}" (${proj.files.length} file(s)) to ${destDir}`
    );
    return { destDir, project: proj };
  }
}
