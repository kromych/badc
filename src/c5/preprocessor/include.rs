use super::Preprocessor;
use super::directive::IncludeKind;
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::target::Target;
use crate::c5::headers::embedded_header;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// Which header-search rule a `#include`-family construct follows.
#[derive(Clone, Copy)]
pub(super) struct IncludeForm {
    /// The `"header"` spelling, which searches the including file's
    /// directory first.
    pub(super) quoted: bool,
    /// The `_next` form, which resumes past the current file's entry.
    pub(super) next: bool,
}

impl IncludeForm {
    pub(super) fn plain(quoted: bool) -> Self {
        IncludeForm {
            quoted,
            next: false,
        }
    }
    pub(super) fn next(quoted: bool) -> Self {
        IncludeForm { quoted, next: true }
    }
}

/// Which header set supplied a resolved `#include`. Selects what the
/// `-MM` / `-MMD` dependency filter drops.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IncludeOrigin {
    /// The including file's own directory, an `-iquote` directory or
    /// an `-I` directory or a user framework (`-F`).
    User,
    /// The compiler's own header set: an `own_header_roots` file, or
    /// an in-binary body with no filesystem path.
    Own,
    /// An `-isystem` directory, or a host system directory probed after
    /// the own set (`system_fallback_paths`).
    System,
}

/// A step of the header search; the derived order is the visiting order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum SearchStep {
    /// An absolute name, opened as written; no search step supplies it.
    Absolute,
    /// The including file's directory, for the quoted form.
    SourceDir,
    Quote(usize),
    Path(usize),
    Framework(usize),
    Isystem(usize),
    /// The compiler's own header set.
    Own,
    System(usize),
    /// The in-binary set matched without regard to case, on Windows.
    OwnFolded,
    /// A framework inside the one that holds a header of the include stack.
    Subframework,
}

impl SearchStep {
    fn origin(self) -> IncludeOrigin {
        match self {
            SearchStep::Absolute
            | SearchStep::SourceDir
            | SearchStep::Quote(_)
            | SearchStep::Path(_)
            | SearchStep::Framework(_)
            | SearchStep::Subframework => IncludeOrigin::User,
            SearchStep::Own | SearchStep::OwnFolded => IncludeOrigin::Own,
            SearchStep::Isystem(_) | SearchStep::System(_) => IncludeOrigin::System,
        }
    }

    /// Whether a search resumed past `from` visits this step. The folded
    /// step matches the own set again, so neither own step follows the other.
    fn resumes_after(self, from: SearchStep) -> bool {
        self > from && !(self.origin() == IncludeOrigin::Own && from.origin() == IncludeOrigin::Own)
    }
}

/// What `#pragma once` and the include-guard registry key a file on, so
/// that every spelling of one file is that file.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(super) enum FileId {
    /// A file on disk by device and file number: the inode, or the
    /// volume serial number and 128-bit file id on Windows.
    #[cfg_attr(not(any(unix, windows)), allow(dead_code))]
    Inode(u64, u128),
    /// A file by its canonical path, where the platform reports no inode,
    /// or by its name as spelled when it cannot be resolved.
    Path(String),
    /// A header of the compiler's own set, by its name.
    Own(String),
}

/// A header being expanded, with the search step that supplied it.
pub(super) struct IncludeFrame {
    /// The include spelling, for the nesting diagnostic.
    name: String,
    step: SearchStep,
    /// The directory `step` joined with the name; `None` for an
    /// in-binary body.
    dir: Option<String>,
    /// The file's path; `None` for an in-binary body.
    path: Option<String>,
    pub(super) id: FileId,
}

impl IncludeFrame {
    /// The file came from the compiler's own header set.
    pub(super) fn own(&self) -> bool {
        self.step.origin() == IncludeOrigin::Own
    }

    /// The file came from a user directory, not a system header.
    pub(super) fn user(&self) -> bool {
        self.step.origin() == IncludeOrigin::User
    }
}

/// Where a header search begins.
enum SearchStart<'a> {
    /// `#include "name"`: the including file's directory, then, under cl's
    /// rule, those of the files including it.
    Quoted(Vec<String>),
    Angle,
    /// `#include_next` in the file this frame describes.
    After(&'a IncludeFrame),
}

/// A resolved `#include`: the body plus the bookkeeping the callers
/// need once the search has picked a file.
pub(super) struct Resolved {
    pub(super) body: String,
    /// The name the file goes by in line markers and diagnostics: the
    /// filesystem path for a file, the bare name for an own header.
    pub(super) key: String,
    pub(super) id: FileId,
    /// Filesystem path, `None` for an in-binary body.
    pub(super) path: Option<String>,
    pub(super) step: SearchStep,
    pub(super) dir: Option<String>,
}

impl Resolved {
    /// A body served from a supplied file or from disk.
    fn file(body: String, path: String, id: FileId, step: SearchStep, dir: &str) -> Self {
        Resolved {
            body,
            key: path.clone(),
            id,
            path: Some(path),
            step,
            dir: Some(dir.to_string()),
        }
    }

    /// A body of the compiler's own set, from `path` on disk or, with
    /// none, from the binary.
    fn own(body: String, name: &str, path: Option<String>, step: SearchStep) -> Self {
        Resolved {
            body,
            key: name.to_string(),
            id: FileId::Own(name.to_string()),
            dir: None,
            path,
            step,
        }
    }
}

/// What became of one `#include` directive.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IncludeStatus {
    /// The body was spliced into the output.
    Opened,
    /// Resolved but skipped: `#pragma once`, or an include guard whose
    /// controlling macro is defined.
    Cached,
    /// No search path or header set matched.
    Missing,
    /// A `#embed` resource: a `-M` prerequisite, absent from the `-H`
    /// trace.
    Embedded,
}

/// One `#include` resolution. Recorded when include tracking is on;
/// renders the gcc `-H` trace and supplies the `-M` family's
/// prerequisite list, so both read one list rather than each keeping
/// its own.
#[derive(Clone)]
pub struct IncludeRecord {
    /// Nesting depth: 1 for a directive in the primary source.
    pub depth: usize,
    /// The header name as the directive spelled it.
    pub spelling: String,
    /// Filesystem path, `None` for an in-binary header or a miss.
    pub path: Option<String>,
    pub origin: IncludeOrigin,
    pub status: IncludeStatus,
}

impl IncludeRecord {
    /// The `-H` line for this record: leading dots mark nesting
    /// depth, `!` marks a miss. The name is the path the directive
    /// resolved to, so two search directories carrying the same
    /// relative name print apart; a miss or an in-binary header has
    /// no path and prints the spelling.
    pub fn trace_line(&self) -> String {
        let mark = if self.status == IncludeStatus::Missing {
            "!"
        } else {
            "."
        };
        let suffix = match self.status {
            IncludeStatus::Opened => "",
            IncludeStatus::Cached => " (cached)",
            IncludeStatus::Missing => " (missing)",
            IncludeStatus::Embedded => " (embedded)",
        };
        let name = self.path.as_deref().unwrap_or(&self.spelling);
        format!("{} {name}{suffix}", mark.repeat(self.depth))
    }
}

impl Preprocessor {
    /// `#include <name>` / `#include "name"`: splice the named header's
    /// processed contents into the output. The search runs the `-I`
    /// paths then [`crate::c5::headers::embedded_header`]; an unknown
    /// name is an error, since the directive cannot perform the C99
    /// 6.10.2 replacement. A repeat include of a `#pragma once` header
    /// contributes nothing. With [`Self::set_track_includes`] on, each
    /// resolution is appended to `include_records`.
    pub(super) fn process_include(
        &mut self,
        name: &str,
        kind: IncludeKind,
        line_no: usize,
        filename: &str,
        quoted: bool,
        out: &mut String,
    ) -> Result<(), C5Error> {
        let form = match kind {
            IncludeKind::Next => IncludeForm::next(quoted),
            IncludeKind::Include | IncludeKind::Import => IncludeForm::plain(quoted),
        };
        let resolved = self.resolve_include(name, form, filename);
        let import = kind == IncludeKind::Import;
        self.finish_include(resolved, name, import, line_no, filename, out)
    }

    /// Resolve `name` the way the matching directive would. Shared by
    /// `#include` / `#include_next` and by the `__has_include` /
    /// `__has_include_next` operators, which keep only the answer.
    ///
    /// [`Resolved::body`] is owned because a filesystem-loaded body has
    /// no static lifetime; the embedded path copies its `&'static str`.
    /// [`Resolved::key`] becomes the new file's name, so a nested quoted
    /// include resolves against the right directory.
    pub(super) fn resolve_include(
        &self,
        name: &str,
        form: IncludeForm,
        filename: &str,
    ) -> Option<Resolved> {
        // `filename` is the including file's path, whose directory the
        // quoted form searches first (C99 6.10.2p2). No search step supplied
        // the primary source or an absolute name, so `#include_next` there
        // searches as `#include` does.
        let start = match self.include_stack.last() {
            Some(frame) if form.next && frame.step != SearchStep::Absolute => {
                SearchStart::After(frame)
            }
            _ if form.quoted => {
                let mut dirs = alloc::vec![include_parent_dir(filename).unwrap_or_default()];
                if self.msvc_include_search {
                    // cl searches the directories of the open files, from the
                    // includer's parent out to the primary source's.
                    let outer = self.open_files.iter().rev().skip(1);
                    dirs.extend(outer.filter_map(|f| include_parent_dir(f)));
                    dirs.dedup();
                }
                SearchStart::Quoted(dirs)
            }
            _ => SearchStart::Angle,
        };
        // With the Microsoft extensions, which a Windows target enables, a
        // `\` in a header name separates directories as `/` does, on any
        // host, as the target's file systems read it.
        if self.target.ms_extensions() && name.contains('\\') {
            return self.find_include(&name.replace('\\', "/"), start);
        }
        self.find_include(name, start)
    }

    /// The bytes of the resource `#embed` names: an absolute name as
    /// written, the quoted form searched in the including file's directory
    /// and then the `--embed-dir` directories, the `<...>` form in those
    /// directories alone. The path is the one read, for the `-M`
    /// prerequisites.
    pub(super) fn find_embed(
        &self,
        name: &str,
        quoted: bool,
        filename: &str,
    ) -> Option<(String, Vec<u8>)> {
        let name = if self.target.ms_extensions() {
            name.replace('\\', "/")
        } else {
            name.to_string()
        };
        let read = |dir: &str| {
            let path = join_include_path(dir, &name);
            self.read_file(&path, |_| false)
                .map(|(bytes, _)| (path, bytes))
        };
        if absolute_path(&name) {
            return read("");
        }
        if quoted && let Some(found) = read(&include_parent_dir(filename).unwrap_or_default()) {
            return Some(found);
        }
        self.embed_search_paths.iter().find_map(|dir| read(dir))
    }

    /// Whether no `--embed-dir` directory was given.
    pub(super) fn embed_paths_empty(&self) -> bool {
        self.embed_search_paths.order.is_empty()
    }

    /// Shared tail of the include directives: error on a miss, honor
    /// `#pragma once` and `#import`, bound the include depth, and process
    /// the resolved body.
    pub(super) fn finish_include(
        &mut self,
        resolved: Option<Resolved>,
        name: &str,
        import: bool,
        line_no: usize,
        filename: &str,
        out: &mut String,
    ) -> Result<(), C5Error> {
        let Some(found) = resolved else {
            // Missing header is a hard error: the directive cannot perform
            // the replacement C99 6.10.2 requires, and continuing with an
            // empty body miscompiles.
            self.record_include(name, None, IncludeOrigin::User, IncludeStatus::Missing);
            return Err(C5Error::at(
                Code::DIRECTIVE,
                filename,
                line_no,
                format!(
                    "include `{name}` not found \
                     (no header search path or embedded header matched)"
                ),
            ));
        };
        if let Some(r) = self.reuse.as_deref_mut() {
            r.consulted_includes.insert(found.id.clone());
        }
        // Both drops key on the file's identity, not the include spelling,
        // so every spelling of one file is included once. `#pragma once`
        // drops unconditionally; the guard form drops only while its
        // controlling macro is defined, since that is what makes the body
        // inactive.
        let origin = found.step.origin();
        let mut dropped = self.include_dropped(&found.id);
        if import {
            // gcc and clang read an imported file once, as if it held
            // `#pragma once`, and not at all where the unit read it before.
            dropped |= self.entered_files.contains(&found.id);
            self.pragma_once_files.insert(found.id.clone());
            if let Some(r) = self.reuse.as_deref_mut() {
                r.imported.insert(found.id.clone());
            }
        }
        if dropped {
            self.record_include(name, found.path.clone(), origin, IncludeStatus::Cached);
            return Ok(());
        }
        self.entered_files.insert(found.id.clone());
        self.record_include(name, found.path.clone(), origin, IncludeStatus::Opened);
        if origin != IncludeOrigin::User {
            self.system_headers.insert(found.key.clone());
        }
        // A header may legitimately appear more than once on the active
        // include path: a guard-protected re-include where an inner header
        // pulls a guarded outer one back in. The include guard skips the body
        // on the second pass, so this must process normally rather than error.
        // Bound only the nesting depth so a truly unguarded self-include still
        // fails fast instead of recursing without limit; C99 5.2.4.1 sets 15
        // levels as the minimum a translator must support.
        const MAX_INCLUDE_DEPTH: usize = 200;
        if self.include_stack.len() >= MAX_INCLUDE_DEPTH {
            let chain = self
                .include_stack
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>()
                .join(" -> ");
            return Err(C5Error::at(
                Code::LIMIT,
                filename,
                line_no,
                format!("`#include {name}` nested too deeply (chain: {chain} -> {name})"),
            ));
        }
        self.include_stack.push(IncludeFrame {
            name: name.to_string(),
            step: found.step,
            dir: found.dir,
            path: found.path,
            id: found.id,
        });
        let result = self.process_named(&found.body, &found.key, out);
        self.include_stack.pop();
        result
    }

    /// Append one `#include` resolution to the tracking list. A no-op
    /// unless `-H` or a `-M`-family flag asked for it.
    pub(super) fn record_include(
        &mut self,
        spelling: &str,
        path: Option<String>,
        origin: IncludeOrigin,
        status: IncludeStatus,
    ) {
        if !self.track_includes {
            return;
        }
        let depth = self.include_stack.len() + 1;
        self.include_records.push(IncludeRecord {
            depth,
            spelling: spelling.to_string(),
            path,
            origin,
            status,
        });
    }

    /// Whether a repeat `#include` of file `id` would produce nothing: the
    /// file's whole content sits inside one `#ifndef X` / `#endif` pair
    /// and `X` is defined now, so every line of it takes the false arm.
    /// An `#undef X` in between makes this false again, which is why the
    /// answer is recomputed per inclusion rather than cached.
    fn include_is_guarded_out(&self, id: &FileId) -> bool {
        self.include_guards
            .get(id)
            .is_some_and(|m| self.is_defined_name(m))
    }

    /// Whether an `#include` of file `id` contributes nothing, by its
    /// `#pragma once` or its guard.
    fn include_dropped(&self, id: &FileId) -> bool {
        self.pragma_once_files.contains(id) || self.include_is_guarded_out(id)
    }

    /// The identity of the file whose lines are being read, `filename`
    /// naming it: the frame's for a header, the file `filename` names for
    /// the primary source.
    pub(super) fn current_file_id(&self, filename: &str) -> FileId {
        match self.include_stack.last() {
            Some(frame) => frame.id.clone(),
            None => path_file_id(filename),
        }
    }

    /// Whether search directory `dir` is the one `-print-file-name=include`
    /// names ([`Preprocessor::set_compiler_include_dir`]).
    fn is_compiler_include_dir(&self, dir: &str) -> bool {
        #[cfg(not(feature = "std"))]
        let same = |c: &String| normal_path(c) == normal_path(dir);
        #[cfg(feature = "std")]
        let same = |c: &String| std::path::Path::new(c) == std::path::Path::new(dir);
        self.compiler_include_dir.as_ref().is_some_and(same)
    }

    /// The compiler's own copy of `name`: the body from an on-disk
    /// header root if one carries it, else the in-binary registry.
    /// The key is always `name`, so a header reached both directly and
    /// through another bundled header is one file to `#pragma once`;
    /// `path` still carries the root-relative file when one supplied
    /// the body, since dependency output names files. A registry name
    /// the target is not served resolves only for a bundled header
    /// (`from_own`), as [`embedded_header`] states.
    fn own_header(&self, name: &str, from_own: bool) -> Option<Resolved> {
        if !from_own && crate::c5::headers::withheld(name, self.target) {
            return None;
        }
        #[cfg(feature = "std")]
        for root in self.own_header_roots.iter() {
            let candidate = join_include_path(root, name);
            if let Ok(body) = std::fs::read_to_string(&candidate) {
                let body = self.after_features(name, body);
                let mut found = Resolved::own(body, name, Some(candidate), SearchStep::Own);
                found.dir = Some(root.clone());
                return Some(found);
            }
        }
        embedded_header(name, self.target, from_own).map(|b| {
            let body = self.after_features(name, b.to_string());
            Resolved::own(body, name, None, SearchStep::Own)
        })
    }

    /// On Linux a C library header is entered after `<features.h>`, which
    /// derives the feature-test macros from the program's request as the GNU
    /// C library's headers do by including it first; `#line` keeps the
    /// header's own line numbers.
    fn after_features(&self, name: &str, body: String) -> String {
        let linux = matches!(self.target, Target::ElfX64(_) | Target::ElfAarch64(_));
        if linux && crate::c5::headers::follows_features(name) {
            alloc::format!("#include <features.h>\n#line 1\n{body}")
        } else {
            body
        }
    }

    /// Look `name` up from `start`, visiting the [`SearchStep`]s in order:
    /// the including file's directory and the `-iquote` paths for the
    /// quoted form, the `-I`, `-F` and `-isystem` paths, then, unless `-nostdinc`,
    /// the own set (its compiler headers alone under `-nostdlibinc`) and the
    /// sysroot's system directories, and at last the frameworks inside that
    /// of a file being included. `#include_next` visits only the steps past
    /// the one that supplied the current file.
    fn find_include(&self, name: &str, start: SearchStart<'_>) -> Option<Resolved> {
        let after = match start {
            SearchStart::After(frame) => Some(frame.step),
            _ => None,
        };
        let runs = |step: SearchStep| after.is_none_or(|a| step.resumes_after(a));
        let from_own = (self.include_stack.last()).map_or(self.own_source, IncludeFrame::own);
        // A later directory naming the supplying one again (a duplicate
        // `-I` spelled differently, a symlink) would supply the same file.
        #[cfg(feature = "std")]
        let supplier = match start {
            SearchStart::After(frame) => frame.dir.as_deref().map(|d| (d, canonical_dir(d))),
            _ => None,
        };
        let probe = |step: SearchStep, dir: &str| {
            #[cfg(feature = "std")]
            let alias = |(d, canon): &(&str, Option<std::path::PathBuf>)| {
                path_dirs_equal(dir, d, canon.as_deref())
            };
            #[cfg(feature = "std")]
            let duplicate = || supplier.as_ref().is_some_and(alias);
            #[cfg(not(feature = "std"))]
            let duplicate = || {
                matches!(start, SearchStart::After(frame)
                if frame.dir.as_ref().is_some_and(|d| normal_path(d) == normal_path(dir)))
            };
            if !runs(step) || duplicate() {
                return None;
            }
            if let SearchStep::Framework(_) = step {
                let header = framework_header(name)?;
                return (header.iter()).find_map(|h| self.probe_dir(h, dir, step));
            }
            self.probe_dir(name, dir, step)
        };
        {
            if absolute_path(name) {
                return self.probe_dir(name, "", SearchStep::Absolute);
            }
            if let SearchStart::Quoted(dirs) = &start
                && let Some(found) = dirs
                    .iter()
                    .find_map(|dir| probe(SearchStep::SourceDir, dir))
            {
                return Some(found);
            }
            // `-iquote` directories apply to `#include "..."` only (C99
            // 6.10.2p2 leaves the extra places implementation-defined), and
            // to a search resumed from them.
            if !matches!(start, SearchStart::Angle) {
                for (i, dir) in self.quote_search_paths.iter().enumerate() {
                    if let Some(found) = probe(SearchStep::Quote(i), dir) {
                        return Some(found);
                    }
                }
            }
            // One bundled header including another resolves within the
            // bundled set. The compiler's headers form a closed set
            // written against each other; a `-I` directory carrying the
            // same name -- an OS source tree supplies its own
            // `linux/...` uapi headers, which `<sys/mman.h>` reaches for
            // -- would otherwise be spliced into the middle of a
            // standard header. The test is the including file's recorded
            // provenance, not a registry lookup of its spelling: a
            // foreign header that happens to share a bundled name (an OS
            // tree's own `linux/cdrom.h`) is not part of the closed set,
            // and its includes keep `-I`-shadows-bundled. Under `-nostdinc`
            // and `-nostdlibinc` the set is the compiler's own headers: a
            // library header one includes is searched for like any other, as
            // `<mm_malloc.h>` searches for `<stdlib.h>`. It runs where the
            // `-I` paths start, so a search resumed past the own set cannot
            // return to it.
            let closed =
                !(self.nostdinc || self.nostdlibinc) || crate::c5::headers::compiler_header(name);
            if runs(SearchStep::Path(0))
                && from_own
                && closed
                && let Some(found) = self.own_header(name, true)
            {
                return Some(found);
            }
            let paths = self.search_paths.iter().enumerate();
            let frameworks = self.framework_paths.iter().enumerate();
            let isystem = self.isystem_paths.iter().enumerate();
            let dirs = (paths.map(|(i, d)| (SearchStep::Path(i), d)))
                .chain(frameworks.map(|(i, d)| (SearchStep::Framework(i), d)))
                .chain(isystem.map(|(i, d)| (SearchStep::Isystem(i), d)));
            for (step, dir) in dirs {
                // The directory `-print-file-name=include` names serves the
                // compiler's own headers and nothing else.
                if self.is_compiler_include_dir(dir) {
                    if runs(step)
                        && crate::c5::headers::compiler_header(name)
                        && let Some(found) = self.own_header(name, false)
                    {
                        return Some(found);
                    }
                    continue;
                }
                let Some(found) = probe(step, dir) else {
                    continue;
                };
                // Another compiler's intrinsic header is written against its
                // builtins and can never compile here; the name binds badc's.
                let user_dir = step.origin() == IncludeOrigin::User;
                if crate::c5::headers::replaces_found_copy(name, user_dir)
                    && let Some(own) = self.own_header(name, false)
                {
                    return Some(own);
                }
                return Some(found);
            }
        }
        // `-nostdinc` withdraws the bundled headers and the system
        // directories below, leaving only what the command line named;
        // `-nostdlibinc` keeps the compiler's own headers. A name none of
        // the remaining steps carries is then a "not found" error, not a
        // silent bind to badc's own libc.
        let last =
            || (runs(SearchStep::Subframework).then(|| self.subframework_header(name))).flatten();
        if self.nostdinc {
            return last();
        }
        let ours = |n: &str| !self.nostdlibinc || crate::c5::headers::compiler_header(n);
        if runs(SearchStep::Own)
            && ours(name)
            && let Some(found) = self.own_header(name, from_own)
        {
            return Some(found);
        }
        // A header the embedded set lacks (a third-party `zlib.h`,
        // `libfdt.h`) falls back to the sysroot's system directories,
        // probed only here so a standard header still resolves to the
        // embedded copy above. They are the C library's.
        if !self.nostdlibinc {
            for (i, dir) in self.system_fallback_paths.iter().enumerate() {
                if let Some(found) = probe(SearchStep::System(i), dir) {
                    return Some(found);
                }
            }
        }
        // Windows resolves includes case-insensitively (its filesystems
        // are); match the embedded registry the same way there.
        if matches!(self.target, Target::WindowsX64 | Target::WindowsAarch64)
            && runs(SearchStep::OwnFolded)
        {
            let lower = name.to_ascii_lowercase();
            let folded = crate::c5::headers::embedded_headers()
                .iter()
                .find(|(n, ts, _)| {
                    n.eq_ignore_ascii_case(&lower)
                        && ours(n)
                        && (from_own || ts.contains(self.target))
                })
                .map(|(n, _, body)| {
                    Resolved::own(body.to_string(), n, None, SearchStep::OwnFolded)
                });
            if folded.is_some() {
                return folded;
            }
        }
        last()
    }

    /// As clang's last step, `Name/Header.h` in the frameworks inside the
    /// outermost framework of a header being included, the innermost
    /// header's first: `Outer.framework/Frameworks/Name.framework`.
    fn subframework_header(&self, name: &str) -> Option<Resolved> {
        let header = framework_header(name)?;
        (self.include_stack.iter().rev()).find_map(|frame| {
            let path = frame.path.as_deref()?;
            let end = path.find(".framework/")? + ".framework".len();
            let dir = format!("{}/Frameworks", &path[..end]);
            (header.iter()).find_map(|h| self.probe_dir(h, &dir, SearchStep::Subframework))
        })
    }
}

/// Where a framework directory holds the header `name` spells
/// `Name/Header.h`: among its public headers, then its private ones.
fn framework_header(name: &str) -> Option<[String; 2]> {
    let (framework, header) = name.split_once('/')?;
    if framework.is_empty() || header.is_empty() {
        return None;
    }
    Some(["Headers", "PrivateHeaders"].map(|kind| format!("{framework}.framework/{kind}/{header}")))
}

fn absolute_path(name: &str) -> bool {
    #[cfg(feature = "std")]
    return std::path::Path::new(name).is_absolute();
    #[cfg(not(feature = "std"))]
    name.starts_with(['/', '\\'])
}

/// Join a search directory and an include name. An empty directory
/// yields the bare name, which resolves against the working directory.
fn join_include_path(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else if dir.ends_with('/') || dir.ends_with('\\') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}

impl Preprocessor {
    /// `name` in `dir`, as a resolved include supplied by `step`. A file
    /// the include drops ([`Self::include_dropped`]) is left unread.
    fn probe_dir(&self, name: &str, dir: &str, step: SearchStep) -> Option<Resolved> {
        let candidate = join_include_path(dir, name);
        let (bytes, id) = self.read_file(&candidate, |id| self.include_dropped(id))?;
        let body = String::from_utf8(bytes).ok()?;
        Some(Resolved::file(body, candidate, id, step, dir))
    }

    /// The bytes and identity of the file at `path`: a supplied file (see
    /// `set_files`), matched without regard to case where the target's
    /// filesystems are, else the file on disk, whose bytes are not read
    /// when `unread` holds for its identity.
    fn read_file(&self, path: &str, unread: impl Fn(&FileId) -> bool) -> Option<(Vec<u8>, FileId)> {
        if !self.files.is_empty()
            && let Some(key) = normal_path(path)
        {
            let windows = matches!(self.target, Target::WindowsX64 | Target::WindowsAarch64);
            let found = (self.files.get_key_value(&key)).or_else(|| {
                (windows.then(|| {
                    self.files
                        .iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case(&key))
                }))
                .flatten()
            });
            if let Some((k, body)) = found {
                return Some((body.clone(), FileId::Path(k.clone())));
            }
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = unread;
            None
        }
        #[cfg(feature = "std")]
        {
            use std::io::Read;
            let mut file = std::fs::File::open(path).ok()?;
            let meta = file.metadata().ok();
            let id = file_id(&file, meta.as_ref(), path);
            if unread(&id) {
                return Some((Vec::new(), id));
            }
            let mut bytes = Vec::with_capacity(meta.as_ref().map_or(0, |m| m.len() as usize));
            file.read_to_end(&mut bytes).ok()?;
            Some((bytes, id))
        }
    }
}

/// `path` with `.` and empty segments dropped, `..` taken against the
/// segment before it, and `\` read as `/`; `None` for a `..` past the
/// path's start. An absolute path keeps its leading `/`.
pub(super) fn normal_path(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            seg => parts.push(seg),
        }
    }
    let root = if path.starts_with(['/', '\\']) {
        "/"
    } else {
        ""
    };
    (!parts.is_empty()).then(|| format!("{root}{}", parts.join("/")))
}

/// The identity of `file`, open at `path` with metadata `meta`: its device
/// and file number where the platform reports them, read off the open
/// handle, else its canonical path, else `path` as spelled.
#[cfg(feature = "std")]
fn file_id(file: &std::fs::File, meta: Option<&std::fs::Metadata>, path: &str) -> FileId {
    #[cfg(unix)]
    if let Some(m) = meta {
        use std::os::unix::fs::MetadataExt;
        return FileId::Inode(m.dev(), m.ino().into());
    }
    #[cfg(windows)]
    if let Some(id) = windows_file_id(file) {
        return id;
    }
    let _ = (file, meta);
    let canonical = std::fs::canonicalize(path).ok();
    FileId::Path(canonical.map_or_else(|| path.to_string(), |p| p.to_string_lossy().into_owned()))
}

/// The volume serial number and 128-bit file id of `file`
/// (`GetFileInformationByHandleEx`, `FileIdInfo`): every path that reaches
/// the file, a hard link included, reports the same pair. The 64-bit index
/// of `GetFileInformationByHandle` is not unique on ReFS.
#[cfg(all(feature = "std", windows))]
fn windows_file_id(file: &std::fs::File) -> Option<FileId> {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    struct FileIdInfo {
        volume_serial_number: u64,
        file_id: [u8; 16],
    }
    const FILE_ID_INFO_CLASS: i32 = 18;
    unsafe extern "system" {
        fn GetFileInformationByHandleEx(
            file: *mut core::ffi::c_void,
            class: i32,
            info: *mut core::ffi::c_void,
            size: u32,
        ) -> i32;
    }
    let mut info = FileIdInfo {
        volume_serial_number: 0,
        file_id: [0; 16],
    };
    // SAFETY: the handle is open for the call, and `info` is a writable
    // `FILE_ID_INFO` of the size passed.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FILE_ID_INFO_CLASS,
            (&raw mut info).cast(),
            core::mem::size_of::<FileIdInfo>() as u32,
        )
    };
    let id = u128::from_le_bytes(info.file_id);
    (ok != 0).then_some(FileId::Inode(info.volume_serial_number, id))
}

/// The identity of the file `path` names, read from the filesystem.
fn path_file_id(path: &str) -> FileId {
    #[cfg(feature = "std")]
    return match std::fs::File::open(path) {
        Ok(file) => file_id(&file, file.metadata().ok().as_ref(), path),
        Err(_) => FileId::Path(path.to_string()),
    };
    #[cfg(not(feature = "std"))]
    FileId::Path(path.to_string())
}

/// Parent directory of an include path, or `None` when the path has
/// no directory component (a bare name, the embedded-header label, or
/// the synthetic `<force-include>` / top-level labels). Handles both
/// `/` and `\` separators. Used to resolve a quoted include against
/// the including file's directory.
pub(super) fn include_parent_dir(filename: &str) -> Option<alloc::string::String> {
    // A bare filename (no directory component) names a file in the
    // current working directory, so a quoted include in it searches the
    // cwd. Return an empty directory; `find_include` joins that as a
    // cwd-relative name. `None` would skip the source-directory step and
    // miss a same-directory header.
    match filename.rfind(['/', '\\']) {
        Some(cut) => Some(filename[..cut].to_string()),
        None => Some(alloc::string::String::new()),
    }
}

/// Whether two directory paths name the same directory. Canonicalizes
/// both when possible (so `a/b` and `./a/b` and an absolute spelling
/// compare equal); falls back to a trailing-slash-insensitive string
/// compare when a path cannot be resolved. `canon_b` is `b` already
/// resolved, so a loop over search paths resolves the fixed side once.
#[cfg(feature = "std")]
fn path_dirs_equal(a: &str, b: &str, canon_b: Option<&std::path::Path>) -> bool {
    match (canonical_dir(a), canon_b) {
        (Some(pa), Some(pb)) => pa == pb,
        _ => a.trim_end_matches(['/', '\\']) == b.trim_end_matches(['/', '\\']),
    }
}

/// `dir` resolved; the empty directory is the working directory.
#[cfg(feature = "std")]
fn canonical_dir(dir: &str) -> Option<std::path::PathBuf> {
    std::fs::canonicalize(if dir.is_empty() { "." } else { dir }).ok()
}
