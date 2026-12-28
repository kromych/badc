// Also read by wasm/src/lib.rs. Assembly with preprocessing matches case.
const extensions = `
c c
modula2 mod def m2 mi
hare ha
c3 c3 c3i
zig zig
fortran f90 f95 f03 f08 f for f77 ftn
rust rs
asm s asm
asm_cpp S sx
`;

const sources = new Map();
const exact = new Map();
for (const row of extensions.trim().split("\n")) {
  const [lang, ...suffixes] = row.trim().split(/\s+/);
  const table = lang === "asm_cpp" ? exact : sources;
  for (const suffix of suffixes) table.set(suffix, lang);
}

export function sourceKind(filename) {
  if (typeof filename !== "string") return null;
  const dot = filename.lastIndexOf(".");
  if (dot < 0) return null;
  const ext = filename.slice(dot + 1);
  return exact.get(ext) ?? sources.get(ext.toLowerCase()) ?? null;
}
