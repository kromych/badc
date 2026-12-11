// CommonJS entrypoint loaded by VS Code's Extension Host; delegates to main.mjs.
const path = require("node:path");
const { pathToFileURL } = require("node:url");

let loadedModule = null;

async function activate(context) {
  const url = pathToFileURL(path.join(__dirname, "main.mjs")).href;
  loadedModule = await import(url);
  return await loadedModule.activate(context);
}

async function deactivate() {
  if (loadedModule && typeof loadedModule.deactivate === "function") {
    await loadedModule.deactivate();
  }
}

module.exports = { activate, deactivate };
