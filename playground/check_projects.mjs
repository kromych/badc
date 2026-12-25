// Project records, backups and share links based on a bundled example.
//   node playground/check_projects.mjs
import assert from "node:assert/strict";
import { exampleBase } from "./site/example_edits.js";
import { MAX_PROJECT_BYTES, MAX_SAVED_BYTES } from "./site/limits.js";
import {
  PROJECTS_STORAGE_KEY, loadProjectStore, makeDefaultProject, saveProjectStore,
} from "./site/projects.js";
import { decodeShareHash, encodeShareHash } from "./site/share.js";
import { EXAMPLES, exampleVariant } from "./site/starters.js";
import { parseProjectJson, serializeBackupJson, serializeProjectJson } from "./site/transfer.js";

const original = Array.from({ length: 40 }, (_, i) => ({
  name: `part${i}.zig`, content: `// ${i} ${"x".repeat(8000)}`,
}));
const example = {
  id: "archive", name: "Archive", variants: { zig: { files: original } },
  data: [{ path: "/data/file", url: "data/file", sha256: "0".repeat(64) }],
};
const saved = new Map();
const previous = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
Object.defineProperty(globalThis, "localStorage", {
  configurable: true,
  value: { getItem: (k) => saved.get(k), setItem: (k, v) => saved.set(k, v) },
});
EXAMPLES.push(example);
try {
  const target = "linux-x64";
  const ordinary = makeDefaultProject();
  const project = makeDefaultProject({ files: original, name: example.name, flags: "-O0", target: "windows-x64" });
  project.base = exampleBase(example, exampleVariant(example, "zig", target), target);
  project.data = example.data;
  project.files[0].content = "// edited";
  project.files[1].name = "renamed.zig";
  project.files.splice(2, 1);
  project.files.push({ name: "new.h", content: "// added" });
  project.activeFile = "new.h";
  const store = { projects: [project, ordinary], activeProjectId: project.id };
  assert.ok(saveProjectStore(store).ok);
  const text = saved.get(PROJECTS_STORAGE_KEY);
  assert.ok(text.length < 30000 && !text.includes("data/file"), "original source and data URLs stay out");
  const record = JSON.parse(text).projects[0];
  assert.equal(record.example.entries[2], 3);
  const opened = await loadProjectStore();
  assert.deepEqual(opened.projects[0], project);
  assert.deepEqual(opened.projects[1], ordinary);
  assert.equal(opened.activeProjectId, project.id);
  assert.equal(opened.unopened.length, 0);
  const hash = await encodeShareHash({ ...project, projectName: project.name });
  const { state } = await decodeShareHash(hash);
  assert.deepEqual(state.files, project.files);
  assert.deepEqual(state.data, example.data);
  assert.deepEqual(state.base, project.base);
  assert.equal(state.exampleId, undefined, "only a bundled link can auto-run");
  assert.equal(state.target, project.target);
  assert.equal(state.flags, project.flags);
  assert.equal(state.activeFile, project.activeFile);
  for (const json of [serializeBackupJson(store.projects), serializeProjectJson(project)]) {
    const copy = (await parseProjectJson(json)).projects[0];
    assert.deepEqual(copy.files, project.files);
    assert.deepEqual(copy.base, project.base);
    assert.deepEqual(copy.data, project.data);
    assert.notEqual(copy.id, project.id);
  }
  const invalid = async (entries) => {
    const raw = { example: { ...record.example, entries } };
    const badLink = "#v1u=" + Buffer.from(JSON.stringify(raw)).toString("base64url");
    assert.equal((await decodeShareHash(badLink)).ok, false);
  };
  const fragment = { name: "part0.zig", content: "x", keep: [1, 2] };
  await invalid([fragment, fragment]);
  await invalid([{ ...fragment, name: "unknown.zig" }]);
  for (const keep of [[-1, 1], [1.5, 0], [2, 2, 2], [1, original[0].content.length]]) {
    await invalid([{ ...fragment, keep }]);
  }
  await invalid([original.length]);
  await invalid([0, 0]);
  await invalid([0, { name: "../a", content: "bad path" }]);
  await invalid([0, { name: "part0.zig", content: "" }]);
  await assert.rejects(encodeShareHash({
    ...project, files: [{ name: "big", content: "x".repeat(MAX_SAVED_BYTES + 1) }],
  }), /edits exceed/);
  const tooBig = { example: { ...record.example, entries: [{ name: "big", content: "x".repeat(MAX_PROJECT_BYTES + 1) }] } };
  assert.equal((await parseProjectJson(JSON.stringify(tooBig))).ok, false);

  const repeat = "a".repeat(MAX_SAVED_BYTES);
  const large = [{ name: "main.c", content: `// ${repeat}\u{1f600}${repeat}` }];
  example.variants.c = { files: large };
  const base = exampleBase(example, exampleVariant(example, "c", target), target);
  const textBefore = large[0].content;
  for (const content of [textBefore + "x", textBefore.slice(1), textBefore.replace("\u{1f600}", "\u{1f601}")]) {
    const files = [{ name: "main.c", content }];
    const share = await encodeShareHash({ base, files });
    assert.ok(share.length < 1000);
    assert.deepEqual((await decodeShareHash(share)).state.files, files);
    assert.equal(JSON.parse(serializeProjectJson({ base, files })).example.entries[0].content, content);
  }

  original[4].content += "changed";
  assert.match((await decodeShareHash(hash)).reason, /different version/);
  const stale = await loadProjectStore();
  assert.equal(stale.projects.length, 1);
  assert.match(stale.unopened[0].problem, /different version/);
  assert.ok(saveProjectStore(stale).ok);
  assert.deepEqual(JSON.parse(saved.get(PROJECTS_STORAGE_KEY)).unopened, [record]);
  EXAMPLES.pop();
  assert.match((await decodeShareHash(hash)).reason, /no longer available/);
} finally {
  if (EXAMPLES.at(-1) === example) EXAMPLES.pop();
  if (previous) Object.defineProperty(globalThis, "localStorage", previous);
  else delete globalThis.localStorage;
}
console.log("project edits, backup, share limits and changed examples: ok");
