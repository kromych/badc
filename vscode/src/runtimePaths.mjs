// Resolves playground runtime assets staged in `vscode/runtime/` (for packaged
// VSIX installs) with fallback to `../../playground/site/` during repo dev.
import { existsSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const SRC_DIR = path.dirname(fileURLToPath(import.meta.url));
const EXT_ROOT = path.resolve(SRC_DIR, "..");

export function resolveRuntimeDir(extensionRoot = EXT_ROOT) {
  const staged = path.join(extensionRoot, "runtime");
  if (existsSync(path.join(staged, "badc_playground.wasm"))) {
    return staged;
  }
  const repoSite = path.resolve(extensionRoot, "..", "playground", "site");
  if (existsSync(path.join(repoSite, "worker.js"))) {
    return repoSite;
  }
  return staged;
}

export function runtimeFilePath(filename, extensionRoot = EXT_ROOT) {
  return path.join(resolveRuntimeDir(extensionRoot), filename);
}

export function runtimeFileUrl(filename, extensionRoot = EXT_ROOT) {
  return pathToFileURL(runtimeFilePath(filename, extensionRoot)).href;
}

let cachedModules = null;
let cachedDir = null;

export async function loadRuntimeModules(extensionRoot = EXT_ROOT) {
  const dir = resolveRuntimeDir(extensionRoot);
  if (cachedModules && cachedDir === dir) return cachedModules;
  const imp = (name) => import(pathToFileURL(path.join(dir, name)).href);
  const [highlight, starters, projects, share, sign, transfer] = await Promise.all([
    imp("highlight.js"),
    imp("starters.js"),
    imp("projects.js"),
    imp("share.js"),
    imp("sign.js"),
    imp("transfer.js"),
  ]);
  cachedDir = dir;
  cachedModules = { dir, highlight, starters, projects, share, sign, transfer };
  return cachedModules;
}
