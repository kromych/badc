// Editing a badc command line held as a string: shell-style words, the
// flags an edit adds or removes, and the target, binary kind and output
// mode the flags select.
function splitShellWords(input) {
  const s = String(input || "");
  const out = [];
  let cur = "";
  let inWord = false;
  let quote = null;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (quote === "'") {
      if (c === "'") quote = null;
      else cur += c;
    } else if (quote === '"') {
      if (c === '"') quote = null;
      else if (c === "\\" && i + 1 < s.length && ['"', "\\", "$", "`"].includes(s[i + 1])) {
        cur += s[++i];
      } else cur += c;
    } else if (/\s/.test(c)) {
      if (inWord) {
        out.push(cur);
        cur = "";
        inWord = false;
      }
    } else if (c === "'" || c === '"') {
      quote = c;
      inWord = true;
    } else if (c === "\\" && i + 1 < s.length) {
      inWord = true;
      cur += s[++i];
    } else {
      inWord = true;
      cur += c;
    }
  }
  if (inWord) out.push(cur);
  return out;
}

function joinShellWords(tokens) {
  return tokens
    .map((t) => {
      const s = String(t);
      if (s === "") return '""';
      if (/[\s"'\\]/.test(s)) return `"${s.replace(/([\\"])/g, "\\$1")}"`;
      return s;
    })
    .join(" ");
}

const TWO_TOKEN_FLAGS = new Set(["-D", "-U", "-l", "-x", "-e", "--target", "--subsystem", "--entry", "--explain"]);

const CONFLICT_GROUPS = [
  ["-O", "-O0", "-O1", "-O2", "-O3", "-Os", "-Oz"],
  ["-pie", "-no-pie", "-nopie"],
  ["-fwrapv", "-fno-wrapv", "-fno-strict-overflow", "-fstrict-overflow"],
  ["-fsigned-char", "-funsigned-char"],
  ["-fshort-wchar", "-fno-short-wchar"],
  ["-fms-extensions", "-fno-ms-extensions"],
  ["-fomit-frame-pointer", "-fno-omit-frame-pointer"],
  ["-fjump-tables", "-fno-jump-tables"],
  ["-funroll-loops", "-fno-unroll-loops"],
  ["-ftree-vectorize", "-fvectorize", "-fno-tree-vectorize", "-fno-vectorize"],
  ["-fstack-protector", "-fstack-protector-strong", "-fstack-protector-all", "-fno-stack-protector"],
  ["-mstrict-align", "-mno-strict-align"],
  ["--m2-checks", "--m2-no-checks"],
  ["--c3-checks", "--c3-no-checks"],
];

function flagPrefixKey(tok) {
  for (const p of ["-std=", "--target=", "--subsystem=", "--entry=", "--m2-dialect=", "--zig-mode=", "--inline-cap=", "-mcmodel=", "-ffp-contract=", "-ftrivial-auto-var-init=", "-march=", "-mcpu="]) {
    if (tok.startsWith(p)) return p;
  }
  return null;
}

function splitHeadAndProgArgs(flagsStr) {
  const toks = splitShellWords(flagsStr);
  const idx = toks.indexOf("--");
  if (idx < 0) return { head: toks, progArgs: [] };
  return { head: toks.slice(0, idx), progArgs: toks.slice(idx + 1) };
}

function removeOneFlag(head, targetFlag) {
  const rmToks = splitShellWords(targetFlag);
  if (!rmToks.length) return head;
  const out = [];
  for (let i = 0; i < head.length; i++) {
    const tok = head[i];
    if (rmToks.length === 2 && tok === rmToks[0] && head[i + 1] === rmToks[1]) {
      i++;
      continue;
    }
    if (rmToks.length === 1) {
      const want = rmToks[0];
      if (tok === want) {
        if (TWO_TOKEN_FLAGS.has(tok) && i + 1 < head.length) i++;
        continue;
      }
      if (want.endsWith("=") && tok.startsWith(want)) {
        continue;
      }
      if (TWO_TOKEN_FLAGS.has(want) && tok.startsWith(want + "=")) {
        continue;
      }
    }
    out.push(tok);
  }
  return out;
}

export function applyCliEdit(currentFlags, { set, add, remove, program_args } = {}) {
  let { head, progArgs } = splitHeadAndProgArgs(typeof set === "string" ? set : currentFlags);

  if (Array.isArray(remove)) {
    for (const r of remove) {
      if (typeof r === "string" && r.trim()) head = removeOneFlag(head, r.trim());
    }
  }

  if (Array.isArray(add)) {
    for (const item of add) {
      if (typeof item !== "string" || !item.trim()) continue;
      const piece = splitShellWords(item.trim());
      if (!piece.length) continue;
      const first = piece[0];
      // An added flag replaces the flags of its group.
      for (const grp of CONFLICT_GROUPS) {
        if (grp.includes(first)) {
          head = head.filter((t) => !grp.includes(t));
        }
      }
      const pref = flagPrefixKey(first);
      if (pref) {
        const bare = pref.slice(0, -1);
        head = removeOneFlag(head, pref);
        if (TWO_TOKEN_FLAGS.has(bare)) head = removeOneFlag(head, bare);
      } else if (piece.length === 2 && TWO_TOKEN_FLAGS.has(first)) {
        head = removeOneFlag(head, first);
        head = removeOneFlag(head, first + "=");
      } else if (piece.length === 1 && !first.startsWith("-D") && !first.startsWith("-U") && !first.startsWith("-l")) {
        head = head.filter((t) => t !== first);
      }
      head.push(...piece);
    }
  }

  if (Array.isArray(program_args)) {
    progArgs = program_args.map((a) => String(a));
  }

  const all = progArgs.length ? [...head, "--", ...progArgs] : head;
  return {
    flags: joinShellWords(all),
    head,
    program_args: progArgs,
  };
}

export function extractCliConfigOverrides(flagsStr) {
  const { head } = splitHeadAndProgArgs(flagsStr);
  let target = null;
  let binaryKind = null;
  let mode = null;

  const parseSub = (raw) => {
    const k = String(raw || "").trim().toLowerCase().replace(/-/g, "_");
    const map = {
      console: "exe",
      cui: "exe",
      windows: "win-gui",
      gui: "win-gui",
      native: "win-native",
      nt: "win-native",
      driver: "win-driver",
      efi_application: "efi-app",
      efi_app: "efi-app",
      efi_boot_service_driver: "efi-boot",
      efi_boot: "efi-boot",
      efi_runtime_driver: "efi-runtime",
      efi_runtime: "efi-runtime",
      efi_rom: "efi-rom",
    };
    return map[k] || null;
  };

  for (let i = 0; i < head.length; i++) {
    const t = head[i];
    if (t === "-S") mode = "asm";
    else if (t === "-E" || t === "--dump-pp") mode = "pp";
    else if (t === "--dump-ssa") mode = "ssa";
    else if (t === "--interp") mode = "run";
    else if (t === "-c") binaryKind = "obj";
    else if (t === "--shared" || t === "-shared" || t === "-dynamiclib") binaryKind = "shared";
    else if (t === "-bundle") binaryKind = "macos-bundle";
    else if (t === "--freestanding") binaryKind = "freestanding";
    else if (t === "-mwindows") binaryKind = "win-gui";
    else if (t === "-mconsole") binaryKind = "exe";
    else if (t.startsWith("--subsystem=")) binaryKind = parseSub(t.slice("--subsystem=".length)) || binaryKind;
    else if (t === "--subsystem" && i + 1 < head.length) binaryKind = parseSub(head[++i]) || binaryKind;
    else if (t.startsWith("--target=")) target = t.slice("--target=".length);
    else if (t === "--target" && i + 1 < head.length) target = head[++i];
  }
  return { target, binaryKind, mode };
}
