// The playground's files the extension runs: the repository's playground/
// when the extension runs from the repository, else vscode/runtime/, which
// build.py stages for a package.
import { existsSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const EXT_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

// The directory holding worker_thread.mjs and site/.
export function runtimeRoot(extRoot = EXT_ROOT) {
  const repo = path.resolve(extRoot, "..", "playground");
  return existsSync(path.join(repo, "site", "badc_playground.wasm")) ? repo : path.join(extRoot, "runtime");
}

export const sitePath = (name, extRoot = EXT_ROOT) => path.join(runtimeRoot(extRoot), "site", name);

export function importRuntime(rel, extRoot = EXT_ROOT) {
  return import(pathToFileURL(path.join(runtimeRoot(extRoot), rel)).href);
}

export async function loadSiteModules(extRoot = EXT_ROOT) {
  const names = ["highlight", "limits", "starters", "projects", "share", "sign", "transfer"];
  const mods = await Promise.all(names.map((n) => importRuntime(`site/${n}.js`, extRoot)));
  return Object.fromEntries(names.map((n, i) => [n, mods[i]]));
}
