//! Loader for canonical C3 `project.json` manifests and `.c3l` library bundles.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use badc::Target;

const MAX_JSON_DEPTH: usize = 64;
const MAX_DIR_DEPTH: usize = 64;

#[derive(Debug, Clone)]
enum JsonVal {
    Null,
    Bool,
    Number,
    Str(String),
    Array(Vec<JsonVal>),
    Object(BTreeMap<String, JsonVal>),
}

impl JsonVal {
    fn as_str(&self) -> Option<&str> {
        match self {
            JsonVal::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    fn as_obj(&self) -> Option<&BTreeMap<String, JsonVal>> {
        match self {
            JsonVal::Object(m) => Some(m),
            _ => None,
        }
    }

    fn as_string_list(&self) -> Option<Vec<String>> {
        match self {
            JsonVal::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    if let Some(s) = item.as_str() {
                        out.push(s.to_string());
                    }
                }
                Some(out)
            }
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws_and_comments(&mut self) -> Result<(), String> {
        loop {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
            if self.pos + 1 < self.bytes.len()
                && self.bytes[self.pos] == b'/'
                && self.bytes[self.pos + 1] == b'/'
            {
                self.pos += 2;
                while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                    self.pos += 1;
                }
                continue;
            }
            if self.pos + 1 < self.bytes.len()
                && self.bytes[self.pos] == b'/'
                && self.bytes[self.pos + 1] == b'*'
            {
                let start = self.pos;
                self.pos += 2;
                let mut closed = false;
                while self.pos + 1 < self.bytes.len() {
                    if self.bytes[self.pos] == b'*' && self.bytes[self.pos + 1] == b'/' {
                        self.pos += 2;
                        closed = true;
                        break;
                    }
                    self.pos += 1;
                }
                if !closed {
                    return Err(format!(
                        "unterminated block comment in JSON at offset {start}"
                    ));
                }
                continue;
            }
            return Ok(());
        }
    }

    fn peek(&mut self) -> Result<Option<u8>, String> {
        self.skip_ws_and_comments()?;
        Ok(self.bytes.get(self.pos).copied())
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonVal, String> {
        if depth > MAX_JSON_DEPTH {
            return Err(String::from("JSON nesting depth exceeds limit"));
        }
        let Some(b) = self.peek()? else {
            return Err(String::from("unexpected end of JSON input"));
        };
        match b {
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b'"' => self.parse_string().map(JsonVal::Str),
            b't' => self.expect_lit(b"true").map(|()| JsonVal::Bool),
            b'f' => self.expect_lit(b"false").map(|()| JsonVal::Bool),
            b'n' => self.expect_lit(b"null").map(|()| JsonVal::Null),
            b'-' | b'0'..=b'9' => self.parse_number().map(|()| JsonVal::Number),
            other => Err(format!(
                "unexpected character `{}` in JSON at offset {}",
                other as char, self.pos
            )),
        }
    }

    fn expect_lit(&mut self, lit: &[u8]) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(format!("invalid JSON literal at offset {}", self.pos))
        }
    }

    fn parse_number(&mut self) -> Result<(), String> {
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'-' {
            self.pos += 1;
        }
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if self.pos == start {
            return Err(format!("invalid JSON number at offset {}", self.pos));
        }
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'.' {
            self.pos += 1;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'e' | b'E') {
            self.pos += 1;
            if self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b'+' | b'-') {
                self.pos += 1;
            }
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        Ok(())
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err(String::from("truncated \\uXXXX escape in JSON string"));
        }
        let s = core::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
            .map_err(|_| String::from("invalid UTF-8 in \\uXXXX escape"))?;
        let val = u16::from_str_radix(s, 16)
            .map_err(|_| format!("invalid hex escape `\\u{s}` in JSON string"))?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.bytes.get(self.pos) != Some(&b'"') {
            return Err(format!("expected `\"` at offset {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let Some(esc) = self.src[self.pos..].chars().next() else {
                    return Err(String::from("unterminated escape in JSON string"));
                };
                self.pos += esc.len_utf8();
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000C}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let hi = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&hi)
                            && self.bytes[self.pos..].starts_with(b"\\u")
                        {
                            let saved = self.pos;
                            self.pos += 2;
                            let lo = self.parse_hex4()?;
                            if (0xDC00..=0xDFFF).contains(&lo) {
                                let cp =
                                    0x10000 + (((hi as u32 - 0xD800) << 10) | (lo as u32 - 0xDC00));
                                if let Some(ch) = char::from_u32(cp) {
                                    out.push(ch);
                                    continue;
                                }
                            }
                            // Unpaired high surrogate: rewind so the second `\uXXXX` is parsed normally.
                            self.pos = saved;
                        }
                        if let Some(ch) = char::from_u32(hi as u32) {
                            out.push(ch);
                        } else {
                            out.push('\u{FFFD}');
                        }
                    }
                    other => out.push(other),
                }
                continue;
            }
            let ch = self.src[self.pos..].chars().next().unwrap();
            out.push(ch);
            self.pos += ch.len_utf8();
        }
        Err(String::from("unterminated JSON string"))
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonVal, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        loop {
            match self.peek()? {
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonVal::Array(items));
                }
                None => return Err(String::from("unterminated JSON array")),
                _ => {}
            }
            items.push(self.parse_value(depth)?);
            match self.peek()? {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonVal::Array(items));
                }
                _ => return Err(format!("expected `,` or `]` at offset {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonVal, String> {
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        loop {
            match self.peek()? {
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonVal::Object(map));
                }
                None => return Err(String::from("unterminated JSON object")),
                _ => {}
            }
            let key = self.parse_string()?;
            if self.peek()? != Some(b':') {
                return Err(format!("expected `:` after key `{key}`"));
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            map.insert(key, val);
            match self.peek()? {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonVal::Object(map));
                }
                _ => return Err(format!("expected `,` or `}}` at offset {}", self.pos)),
            }
        }
    }
}

fn parse_relaxed_json(src: &str) -> Result<JsonVal, String> {
    let mut p = JsonParser::new(src);
    let val = p.parse_value(0)?;
    if p.peek()?.is_some() {
        return Err(format!("trailing content in JSON at offset {}", p.pos));
    }
    Ok(val)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum C3TargetType {
    Executable,
    StaticLib,
    DynamicLib,
    SourceLib,
}

/// Resolved inputs and build settings from a `project.json` and/or `.c3l` libraries.
#[derive(Debug, Default)]
pub(crate) struct C3ManifestBundle {
    pub(crate) c3_sources: Vec<String>,
    pub(crate) c_sources: Vec<String>,
    pub(crate) c_include_dirs: Vec<String>,
    pub(crate) features: Vec<String>,
    pub(crate) linked_libraries: Vec<String>,
    pub(crate) search_dirs: Vec<PathBuf>,
    pub(crate) target_type: Option<C3TargetType>,
    pub(crate) default_output: Option<String>,
}

fn target_manifest_keys(target: Target) -> &'static [&'static str] {
    match target {
        Target::MacOSAarch64 => &["macos-aarch64", "macos-arm64"],
        Target::LinuxAarch64 => &["linux-aarch64", "linux-arm64"],
        Target::LinuxX64 => &["linux-x64", "linux-x86_64"],
        Target::WindowsX64 => &["windows-x64", "windows-x86_64"],
        Target::WindowsAarch64 => &["windows-aarch64", "windows-arm64"],
    }
}

fn is_skipped_entry_name(name: &str) -> bool {
    name.starts_with('.') || name == "__MACOSX"
}

fn ext_matches(path: &Path, exts: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| exts.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Collect files with matching extensions inside `dir`, optionally recursively,
/// skipping hidden entries, `__MACOSX`, and cyclic symlinked directories, and
/// dropping `foo.c3i` whenever a sibling `foo.c3` is present in the same directory.
pub(crate) fn collect_files_in_dir(dir: &Path, recursive: bool, exts: &[&str]) -> Vec<PathBuf> {
    let mut found = BTreeSet::new();
    let mut visited_dirs = BTreeSet::new();
    collect_files_rec(dir, recursive, exts, 0, &mut visited_dirs, &mut found);
    dedup_c3i_against_c3(found)
}

fn collect_files_rec(
    dir: &Path,
    recursive: bool,
    exts: &[&str],
    depth: usize,
    visited_dirs: &mut BTreeSet<PathBuf>,
    out: &mut BTreeSet<PathBuf>,
) {
    if depth >= MAX_DIR_DEPTH {
        return;
    }
    let canon = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    if !visited_dirs.insert(canon) {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if is_skipped_entry_name(name) {
            continue;
        }
        if path.is_dir() {
            if recursive {
                collect_files_rec(&path, true, exts, depth + 1, visited_dirs, out);
            }
        } else if path.is_file() && ext_matches(&path, exts) {
            out.insert(path);
        }
    }
}

fn dedup_c3i_against_c3(paths: BTreeSet<PathBuf>) -> Vec<PathBuf> {
    let c3_stems: BTreeSet<PathBuf> = paths
        .iter()
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("c3"))
        })
        .map(|p| p.with_extension(""))
        .collect();
    paths
        .into_iter()
        .filter(|p| {
            let is_c3i = p
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("c3i"));
            !(is_c3i && c3_stems.contains(&p.with_extension("")))
        })
        .collect()
}

pub(crate) fn path_stays_within_root(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() {
        return Err(format!("path `{rel}` must be relative to project root"));
    }
    let mut depth: i32 = 0;
    for comp in rel_path.components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(_) => depth += 1,
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return Err(format!("path `{rel}` escapes project root"));
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(format!("path `{rel}` must be relative to project root"));
            }
        }
    }
    let candidate = root.join(rel_path);
    if let (Ok(canon_root), Ok(canon_cand)) = (
        std::fs::canonicalize(root),
        std::fs::canonicalize(&candidate),
    ) && !canon_cand.starts_with(&canon_root)
    {
        return Err(format!("path `{rel}` resolves outside project root"));
    }
    Ok(candidate)
}

fn expand_source_entries(
    base_dir: &Path,
    entries: &[String],
    exts: &[&str],
) -> Result<Vec<PathBuf>, String> {
    let mut collected = BTreeSet::new();
    let mut visited_dirs = BTreeSet::new();
    for raw in entries {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(prefix) = trimmed.strip_suffix("/**") {
            let dir = if prefix.is_empty() {
                base_dir.to_path_buf()
            } else {
                path_stays_within_root(base_dir, prefix)?
            };
            collect_files_rec(&dir, true, exts, 0, &mut visited_dirs, &mut collected);
        } else if let Some(prefix) = trimmed.strip_suffix("/*") {
            let dir = if prefix.is_empty() {
                base_dir.to_path_buf()
            } else {
                path_stays_within_root(base_dir, prefix)?
            };
            collect_files_rec(&dir, false, exts, 0, &mut visited_dirs, &mut collected);
        } else if let Some((dir_part, glob_part)) = trimmed.rsplit_once("/*.") {
            let recursive = dir_part.ends_with("/**");
            let clean_dir = dir_part.strip_suffix("/**").unwrap_or(dir_part);
            let dir = if clean_dir.is_empty() {
                base_dir.to_path_buf()
            } else {
                path_stays_within_root(base_dir, clean_dir)?
            };
            let wanted = [glob_part];
            collect_files_rec(
                &dir,
                recursive,
                &wanted,
                0,
                &mut visited_dirs,
                &mut collected,
            );
        } else {
            let path = path_stays_within_root(base_dir, trimmed)?;
            if path.is_dir() {
                collect_files_rec(&path, true, exts, 0, &mut visited_dirs, &mut collected);
            } else if path.is_file() && ext_matches(&path, exts) {
                collected.insert(path);
            }
        }
    }
    Ok(dedup_c3i_against_c3(collected))
}

fn merge_string_list(
    dst: &mut Vec<String>,
    obj: &BTreeMap<String, JsonVal>,
    key: &str,
    override_key: &str,
) -> bool {
    if let Some(v) = obj.get(override_key).and_then(JsonVal::as_string_list) {
        *dst = v;
        true
    } else if let Some(v) = obj.get(key).and_then(JsonVal::as_string_list) {
        dst.extend(v);
        true
    } else {
        false
    }
}

fn push_unique_str(dst: &mut Vec<String>, seen: &mut BTreeSet<String>, item: String) {
    if seen.insert(item.clone()) {
        dst.push(item);
    }
}

fn is_valid_dep_name(dep: &str) -> bool {
    if dep.is_empty() || dep.contains('/') || dep.contains('\\') {
        return false;
    }
    let mut comps = Path::new(dep).components();
    matches!(comps.next(), Some(Component::Normal(_))) && comps.next().is_none()
}

fn find_dependency_dir(dep: &str, search_paths: &[PathBuf]) -> Result<Option<PathBuf>, String> {
    if !is_valid_dep_name(dep) {
        return Err(format!(
            "invalid C3 dependency name `{dep}` (must be a plain library name)"
        ));
    }
    for dir in search_paths {
        let with_ext = dir.join(format!("{dep}.c3l"));
        if with_ext.is_dir() {
            return Ok(Some(with_ext));
        }
        let bare = dir.join(dep);
        if bare.is_dir() {
            return Ok(Some(bare));
        }
    }
    Ok(None)
}

/// Load a `.c3l` library directory (with optional `manifest.json`) into `bundle`.
pub(crate) fn load_c3_library(
    lib_path: &Path,
    target: Target,
    dep_search_paths: &[PathBuf],
    visited_libs: &mut BTreeSet<PathBuf>,
    bundle: &mut C3ManifestBundle,
) -> Result<(), String> {
    if !lib_path.is_dir() {
        return Err(format!(
            "C3 library `{}` does not exist or is not a directory",
            lib_path.display()
        ));
    }
    let canon = std::fs::canonicalize(lib_path).unwrap_or_else(|_| lib_path.to_path_buf());
    if !visited_libs.insert(canon) {
        return Ok(());
    }
    bundle.search_dirs.push(lib_path.to_path_buf());

    let manifest_path = lib_path.join("manifest.json");
    let mut source_globs: Vec<String> = Vec::new();
    let mut has_explicit_sources = false;
    let mut c_source_globs: Vec<String> = Vec::new();
    let mut c_inc_dirs: Vec<String> = Vec::new();
    let mut linked_libs: Vec<String> = Vec::new();
    let mut deps: Vec<String> = Vec::new();

    if manifest_path.is_file() {
        let text = std::fs::read_to_string(&manifest_path)
            .map_err(|e| format!("cannot read `{}`: {e}", manifest_path.display()))?;
        let val = parse_relaxed_json(&text)
            .map_err(|e| format!("invalid manifest `{}`: {e}", manifest_path.display()))?;
        let Some(root) = val.as_obj() else {
            return Err(format!(
                "manifest `{}` root must be a JSON object",
                manifest_path.display()
            ));
        };
        if merge_string_list(&mut source_globs, root, "sources", "sources-override") {
            has_explicit_sources = true;
        }
        merge_string_list(&mut c_source_globs, root, "c-sources", "c-sources-override");
        merge_string_list(
            &mut c_inc_dirs,
            root,
            "c-include-dirs",
            "c-include-dirs-override",
        );
        merge_string_list(
            &mut linked_libs,
            root,
            "linked-libraries",
            "linked-libraries-override",
        );
        merge_string_list(&mut deps, root, "dependencies", "dependencies-override");

        if let Some(targets) = root.get("targets").and_then(JsonVal::as_obj) {
            for key in target_manifest_keys(target) {
                if let Some(t_obj) = targets.get(*key).and_then(JsonVal::as_obj) {
                    if merge_string_list(&mut source_globs, t_obj, "sources", "sources-override") {
                        has_explicit_sources = true;
                    }
                    merge_string_list(
                        &mut c_source_globs,
                        t_obj,
                        "c-sources",
                        "c-sources-override",
                    );
                    merge_string_list(
                        &mut c_inc_dirs,
                        t_obj,
                        "c-include-dirs",
                        "c-include-dirs-override",
                    );
                    merge_string_list(
                        &mut linked_libs,
                        t_obj,
                        "linked-libraries",
                        "linked-libraries-override",
                    );
                    merge_string_list(&mut deps, t_obj, "dependencies", "dependencies-override");
                    break;
                }
            }
        }
    }

    let c3_files = if !has_explicit_sources && source_globs.is_empty() {
        collect_files_in_dir(lib_path, true, &["c3", "c3i"])
    } else {
        expand_source_entries(lib_path, &source_globs, &["c3", "c3i"])?
    };
    let mut seen_c3: BTreeSet<String> = bundle.c3_sources.iter().cloned().collect();
    for f in c3_files {
        push_unique_str(
            &mut bundle.c3_sources,
            &mut seen_c3,
            f.to_string_lossy().into_owned(),
        );
    }

    let c_files = expand_source_entries(lib_path, &c_source_globs, &["c"])?;
    let mut seen_c: BTreeSet<String> = bundle.c_sources.iter().cloned().collect();
    for f in c_files {
        push_unique_str(
            &mut bundle.c_sources,
            &mut seen_c,
            f.to_string_lossy().into_owned(),
        );
    }

    let mut seen_inc: BTreeSet<String> = bundle.c_include_dirs.iter().cloned().collect();
    for inc in c_inc_dirs {
        let p = lib_path.join(inc);
        push_unique_str(
            &mut bundle.c_include_dirs,
            &mut seen_inc,
            p.to_string_lossy().into_owned(),
        );
    }

    let mut seen_ll: BTreeSet<String> = bundle.linked_libraries.iter().cloned().collect();
    for ll in linked_libs {
        push_unique_str(&mut bundle.linked_libraries, &mut seen_ll, ll);
    }

    let mut sub_search = dep_search_paths.to_vec();
    if let Some(parent) = lib_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        sub_search.push(parent.to_path_buf());
    }
    for dep in deps {
        let Some(dep_dir) = find_dependency_dir(&dep, &sub_search)? else {
            return Err(format!(
                "C3 library `{}` requires dependency `{dep}`, not found on search path",
                lib_path.display()
            ));
        };
        load_c3_library(&dep_dir, target, &sub_search, visited_libs, bundle)?;
    }

    Ok(())
}

/// Load a C3 `project.json` (passing either the file or its containing directory).
pub(crate) fn load_c3_project(
    project_arg: &str,
    selected_target: Option<&str>,
    target: Target,
    bundle: &mut C3ManifestBundle,
) -> Result<(), String> {
    let raw = PathBuf::from(project_arg);
    let (project_dir, manifest_path) = if raw.is_dir() {
        (raw.clone(), raw.join("project.json"))
    } else {
        let dir = raw
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        (dir, raw)
    };
    let text = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("cannot read `{}`: {e}", manifest_path.display()))?;
    let val = parse_relaxed_json(&text).map_err(|e| {
        format!(
            "invalid project manifest `{}`: {e}",
            manifest_path.display()
        )
    })?;
    let Some(root) = val.as_obj() else {
        return Err(format!(
            "project manifest `{}` root must be a JSON object",
            manifest_path.display()
        ));
    };

    let mut source_globs = Vec::new();
    let mut c_source_globs = Vec::new();
    let mut c_inc_dirs = Vec::new();
    let mut features = Vec::new();
    let mut dep_paths = Vec::new();
    let mut deps = Vec::new();
    let mut linked_libs = Vec::new();

    merge_string_list(&mut source_globs, root, "sources", "sources-override");
    merge_string_list(&mut c_source_globs, root, "c-sources", "c-sources-override");
    merge_string_list(
        &mut c_inc_dirs,
        root,
        "c-include-dirs",
        "c-include-dirs-override",
    );
    merge_string_list(&mut features, root, "features", "features-override");
    merge_string_list(
        &mut dep_paths,
        root,
        "dependency-search-paths",
        "dependency-search-paths-override",
    );
    merge_string_list(&mut deps, root, "dependencies", "dependencies-override");
    merge_string_list(
        &mut linked_libs,
        root,
        "linked-libraries",
        "linked-libraries-override",
    );

    let root_output = root
        .get("output")
        .and_then(JsonVal::as_str)
        .map(str::to_string);
    let mut target_output_name: Option<String> = None;

    if let Some(targets) = root.get("targets").and_then(JsonVal::as_obj) {
        let picked: Option<(&String, &BTreeMap<String, JsonVal>)> =
            if let Some(req) = selected_target {
                match targets.get(req).and_then(JsonVal::as_obj) {
                    Some(obj) => Some((targets.get_key_value(req).unwrap().0, obj)),
                    None => {
                        return Err(format!(
                            "target `{req}` not found in `{}`",
                            manifest_path.display()
                        ));
                    }
                }
            } else {
                targets
                    .iter()
                    .find_map(|(k, v)| {
                        let obj = v.as_obj()?;
                        (obj.get("type").and_then(JsonVal::as_str) == Some("executable"))
                            .then_some((k, obj))
                    })
                    .or_else(|| targets.iter().find_map(|(k, v)| Some((k, v.as_obj()?))))
            };

        if let Some((t_name, t_obj)) = picked {
            bundle.target_type = match t_obj.get("type").and_then(JsonVal::as_str) {
                Some("executable") => Some(C3TargetType::Executable),
                Some("static-lib") => Some(C3TargetType::StaticLib),
                Some("dynamic-lib") => Some(C3TargetType::DynamicLib),
                Some("source-lib") => Some(C3TargetType::SourceLib),
                _ => None,
            };
            target_output_name = t_obj
                .get("name")
                .and_then(JsonVal::as_str)
                .map(str::to_string)
                .or_else(|| Some(t_name.clone()));
            merge_string_list(&mut source_globs, t_obj, "sources", "sources-override");
            merge_string_list(
                &mut c_source_globs,
                t_obj,
                "c-sources",
                "c-sources-override",
            );
            merge_string_list(
                &mut c_inc_dirs,
                t_obj,
                "c-include-dirs",
                "c-include-dirs-override",
            );
            merge_string_list(&mut features, t_obj, "features", "features-override");
            merge_string_list(
                &mut dep_paths,
                t_obj,
                "dependency-search-paths",
                "dependency-search-paths-override",
            );
            merge_string_list(&mut deps, t_obj, "dependencies", "dependencies-override");
            merge_string_list(
                &mut linked_libs,
                t_obj,
                "linked-libraries",
                "linked-libraries-override",
            );
        }
    }

    bundle.default_output = target_output_name.or(root_output);
    bundle.search_dirs.push(project_dir.clone());

    let c3_files = expand_source_entries(&project_dir, &source_globs, &["c3", "c3i"])?;
    let mut seen_c3: BTreeSet<String> = bundle.c3_sources.iter().cloned().collect();
    for f in c3_files {
        push_unique_str(
            &mut bundle.c3_sources,
            &mut seen_c3,
            f.to_string_lossy().into_owned(),
        );
    }

    let c_files = expand_source_entries(&project_dir, &c_source_globs, &["c"])?;
    let mut seen_c: BTreeSet<String> = bundle.c_sources.iter().cloned().collect();
    for f in c_files {
        push_unique_str(
            &mut bundle.c_sources,
            &mut seen_c,
            f.to_string_lossy().into_owned(),
        );
    }

    let mut seen_inc: BTreeSet<String> = bundle.c_include_dirs.iter().cloned().collect();
    for inc in c_inc_dirs {
        let p = project_dir.join(inc);
        push_unique_str(
            &mut bundle.c_include_dirs,
            &mut seen_inc,
            p.to_string_lossy().into_owned(),
        );
    }

    let mut seen_feat: BTreeSet<String> = bundle.features.iter().cloned().collect();
    for feat in features {
        push_unique_str(&mut bundle.features, &mut seen_feat, feat);
    }

    let mut seen_ll: BTreeSet<String> = bundle.linked_libraries.iter().cloned().collect();
    for ll in linked_libs {
        push_unique_str(&mut bundle.linked_libraries, &mut seen_ll, ll);
    }

    let mut resolved_dep_paths: Vec<PathBuf> =
        dep_paths.iter().map(|p| project_dir.join(p)).collect();
    if resolved_dep_paths.is_empty() {
        resolved_dep_paths.push(project_dir.join("lib"));
    }

    let mut visited_libs = BTreeSet::new();
    for dep in deps {
        let Some(dep_dir) = find_dependency_dir(&dep, &resolved_dep_paths)? else {
            return Err(format!(
                "project `{}` dependency `{dep}` not found in {:?}",
                manifest_path.display(),
                resolved_dep_paths
            ));
        };
        load_c3_library(
            &dep_dir,
            target,
            &resolved_dep_paths,
            &mut visited_libs,
            bundle,
        )?;
    }

    Ok(())
}
