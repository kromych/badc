import { LANGUAGES } from "./highlight.js";
import { MAX_PROJECT_BYTES, MAX_PROJECT_FILES, MAX_SAVED_BYTES, MAX_SAVED_FILES } from "./limits.js";
import { isCompilableFilename, fileBytes, fitsSavedProject } from "./projects.js";
import { els } from "./app_elements.js";

export function createProjectContext(host) {
  function currentProject() {
    if (host.loadedFromShare && host.sharedPreviewProject) return host.sharedPreviewProject;
    const found = host.projectStore.projects.find((p) => p.id === host.projectStore.activeProjectId);
    return found || host.projectStore.projects[0];
  }

  function currentFile() {
    const proj = currentProject();
    const found = proj.files.find((f) => f.name === proj.activeFile);
    if (found) return found;
    proj.activeFile = proj.files[0].name;
    return proj.files[0];
  }

  // An example that stays a preview: too large to save, or to share by a link
  // that carries its source, or a program of downloaded data (`data`), which
  // neither would name.
  function isPreviewOnly(proj) {
    return Boolean(proj.data) || !fitsSavedProject(proj.files);
  }

  const SAVED_LIMITS = `${MAX_SAVED_BYTES / 1024} KiB in ${MAX_SAVED_FILES} files`;

  function maxProjectFiles(proj) {
    return isPreviewOnly(proj) ? MAX_PROJECT_FILES : MAX_SAVED_FILES;
  }

  function maxProjectBytes(proj) {
    return isPreviewOnly(proj) ? MAX_PROJECT_BYTES : MAX_SAVED_BYTES;
  }

  // The bytes the file `name` of `proj` may have. An edit does not take a
  // project that can be saved past the size of one.
  function maxFileBytes(proj, name) {
    const left = Math.max(0, maxProjectBytes(proj) - otherFilesBytes(proj, name));
    return Math.min(MAX_SAVED_BYTES, left);
  }

  function otherFilesBytes(proj, excludeName) {
    let total = 0;
    for (const f of proj.files) {
      if (f.name !== excludeName) total += fileBytes(f);
    }
    return total;
  }

  function isCompilableLang() {
    const proj = currentProject();
    if (proj.files.length > 1) {
      return proj.files.some((f) => isCompilableFilename(f.name));
    }
    return Object.hasOwn(LANGUAGES, host.activeLang);
  }

  function projectHasAsmUnits() {
    const proj = currentProject();
    if (proj.files.length > 1) {
      return proj.files.some(
        (f) => f.name.endsWith(".S") || f.name.endsWith(".sx") || /\.(?:s|asm)$/i.test(f.name)
      );
    }
    return host.activeLang === "asm";
  }

  function effectiveFlags() {
    const raw = els.flagsInput.value.trim();
    const proj = currentProject();
    if (proj.files.length > 1) return raw;
    const compilerPart = raw.split(/(?:^|\s)--(?:\s|$)/)[0];
    if (host.activeLang === "asm" && !/(?:^|\s)-x(?:\s|$)/.test(compilerPart)) {
      const file = currentFile();
      const xFlag = file.name.endsWith(".S") || file.name.endsWith(".sx") ? "-x assembler-with-cpp" : "-x assembler";
      return raw ? `${xFlag} ${raw}` : xFlag;
    }
    return raw;
  }

  function defaultEditorNotice() {
    const proj = currentProject();
    if (isPreviewOnly(proj)) {
      const why = proj.data ? "runs with downloaded data" : `past the ${SAVED_LIMITS} of a saved project`;
      return `${proj.files.length} file${proj.files.length === 1 ? "" : "s"} \u00b7 ${why}: edits are not saved`;
    }
    if (proj.files.length > 1) {
      const compCount = proj.files.filter((f) => isCompilableFilename(f.name)).length;
      return `${proj.files.length} files (${compCount} compilable) \u00b7 Ctrl/Cmd+Enter \u00b7 ${MAX_SAVED_BYTES / 1024} KiB total`;
    }
    if (host.activeLang === "asm") {
      return "Assembled by badc (-x assembler) \u00b7 Ctrl/Cmd+Enter";
    }
    if (host.activeLang !== "c") {
      return `${LANGUAGES[host.activeLang].label} frontend \u00b7 Ctrl/Cmd+Enter \u00b7 ${MAX_SAVED_BYTES / 1024} KiB max`;
    }
    return `Ctrl/Cmd+Enter to execute \u00b7 ${MAX_SAVED_BYTES / 1024} KiB max`;
  }

  return {
    currentProject,
    currentFile,
    isPreviewOnly,
    SAVED_LIMITS,
    maxProjectFiles,
    maxProjectBytes,
    maxFileBytes,
    isCompilableLang,
    projectHasAsmUnits,
    effectiveFlags,
    defaultEditorNotice,
  };
}
