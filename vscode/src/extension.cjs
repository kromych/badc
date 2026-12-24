// The entry VS Code loads: it hands the `vscode` module, which only
// `require` resolves, to the ES modules.
const path = require("node:path");
const { pathToFileURL } = require("node:url");

let main = null;

async function activate(context) {
  main = await import(pathToFileURL(path.join(__dirname, "main.mjs")).href);
  return main.activate(context, require("vscode"));
}

async function deactivate() {
  await main?.deactivate();
}

module.exports = { activate, deactivate };
