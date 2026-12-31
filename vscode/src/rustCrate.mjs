// The files of a Rust crate: from its root, the modules in files of their
// own (Reference, items.mod.outlined) and what `include!`, `include_str!`
// and `include_bytes!` name. Conditional compilation is not evaluated: the
// files of every configuration count.
import path from "node:path";

const ROOTS = ["main.rs", "lib.rs"];
const INCLUDES = new Set(["include", "include_str", "include_bytes"]);

// In order: a line comment, the start of a block comment, the start of a raw
// string, a string, a character, a lifetime, a word, a number, any other mark.
const TOKEN = new RegExp(
  [
    String.raw`\/\/[^\n]*`,
    String.raw`\/\*`,
    String.raw`[bc]?r(#*)"`,
    String.raw`[bc]?"((?:[^"\\]|\\[^])*)"`,
    String.raw`b?'(?:[^'\\\n]|\\(?:u\{[^}]*\}|x..|.))'`,
    String.raw`'\w+`,
    String.raw`(?:r#)?([\p{ID_Start}_][\p{ID_Continue}]*)`,
    String.raw`[0-9]\w*`,
    String.raw`[^\s]`,
  ].join("|"),
  "gu"
);

function endOfBlockComment(text, from) {
  const mark = /\/\*|\*\//g;
  mark.lastIndex = from;
  for (let depth = 1; depth > 0; ) {
    const m = mark.exec(text);
    if (!m) return text.length;
    depth += m[0] === "/*" ? 1 : -1;
  }
  return mark.lastIndex;
}

// The words, strings and marks of `text`, as { word }, { string } and
// { mark }; a raw word (`r#type`) is `raw` too, as no keyword is.
export function rustTokens(text) {
  const out = [];
  TOKEN.lastIndex = 0;
  for (let m; (m = TOKEN.exec(text)); ) {
    if (m[0].startsWith("//")) continue;
    if (m[0] === "/*") {
      TOKEN.lastIndex = endOfBlockComment(text, TOKEN.lastIndex);
    } else if (m[1] !== undefined) {
      const end = text.indexOf(`"${m[1]}`, TOKEN.lastIndex);
      out.push({ string: text.slice(TOKEN.lastIndex, end < 0 ? text.length : end) });
      TOKEN.lastIndex = end < 0 ? text.length : end + 1 + m[1].length;
    } else if (m[2] !== undefined) {
      out.push({ string: m[2].replace(/\\([\\"'])/g, "$1") });
    } else if (m[3] !== undefined) {
      out.push({ word: m[3], raw: m[0].startsWith("r#") });
    } else if (m[0].length === 1) {
      out.push({ mark: m[0] });
    }
  }
  return out;
}

// Where the files that a place in a source names are: a `#[path]` starts from
// `own`, a module without one from `modules`.
const beside = (file) => ({ own: path.dirname(file), modules: path.dirname(file) });

// The files that the source `text` at `file` can mean, each with the places
// for the files that it names in turn, null for data; `dirs` are `file`'s.
function* namedFiles(file, text, dirs) {
  const tokens = rustTokens(text);
  const scopes = [dirs];
  let attributes = [];
  for (let i = 0; i < tokens.length; i++) {
    const { word, raw, mark } = tokens[i];
    const scope = scopes.at(-1);
    if (word === "path" && tokens[i + 1]?.mark === "=" && tokens[i + 2]?.string !== undefined) {
      attributes.push(tokens[i + 2].string);
    } else if (word === "mod" && !raw && tokens[i + 1]?.word) {
      const name = tokens[i + 1].word;
      const own = attributes.map((p) => path.resolve(scope.own, p));
      const base = path.join(scope.modules, name);
      if (tokens[i + 2]?.mark === "{") {
        const dir = own[0] ?? base;
        scopes.push({ own: dir, modules: dir });
      } else if (tokens[i + 2]?.mark === ";") {
        for (const f of own) yield { file: f, dirs: beside(f) };
        yield { file: `${base}.rs`, dirs: { own: path.dirname(base), modules: base } };
        yield { file: path.join(base, "mod.rs"), dirs: beside(path.join(base, "mod.rs")) };
      } else {
        continue;
      }
      attributes = [];
      i += 2;
    } else if (INCLUDES.has(word) && tokens[i + 1]?.mark === "!" && tokens[i + 3]?.string !== undefined) {
      const f = path.resolve(path.dirname(file), tokens[i + 3].string);
      yield { file: f, dirs: word === "include" ? beside(f) : null };
    } else if (mark === "{") {
      scopes.push(scope);
      attributes = [];
    } else if (mark === "}") {
      if (scopes.length > 1) scopes.pop();
      attributes = [];
    } else if (mark === ";") {
      attributes = [];
    }
  }
}

// The files of the crate at `root`, the root first: the sources that `read`
// finds, which gives a file's text or null, and the data that they include.
export function crateFiles(root, read) {
  const found = new Set();
  const queue = [{ file: root, dirs: beside(root) }];
  while (queue.length > 0) {
    const { file, dirs } = queue.shift();
    if (found.has(file)) continue;
    const text = dirs ? read(file) : "";
    if (text === null) continue;
    found.add(file);
    if (dirs) queue.push(...namedFiles(file, text, dirs));
  }
  return [...found];
}

// The root of the crate that `file` belongs to: itself if it has a root's
// name, else the nearest `main.rs` or `lib.rs`, in its directory or above,
// whose crate has it. A file that none has is a crate of its own.
export function crateRoot(file, read) {
  if (ROOTS.includes(path.basename(file))) return file;
  for (let dir = path.dirname(file); ; dir = path.dirname(dir)) {
    for (const name of ROOTS) {
      const root = path.join(dir, name);
      if (crateFiles(root, read).includes(file)) return root;
    }
    if (dir === path.dirname(dir)) return file;
  }
}

// The root of the one crate among the Rust `files` of a project that starts
// in another language, as the module chooses it: a root's name first.
export function crateBeside(files) {
  return files.find((f) => ROOTS.includes(path.basename(f))) ?? files[0] ?? null;
}

// `dir`, or the nearest one above it that holds all of `files`.
export function commonDirectory(dir, files) {
  const isOutside = (f) => path.relative(dir, f).startsWith("..") || path.isAbsolute(path.relative(dir, f));
  while (files.some(isOutside) && dir !== path.dirname(dir)) dir = path.dirname(dir);
  return dir;
}
