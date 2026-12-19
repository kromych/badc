//! Loading a program's module graph: its named modules, then every file a
//! loaded file imports by a `.zig` or `.zon` path, and the files it embeds. The walk
//! is the same for every host; a [`Loader`] says how a host finds files.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{
    ModuleGraph, SourceFile, ZigError, collect_ast_imports, is_global_module, parse, parse_zon,
};
use crate::zig::diag::{Phase, ZigNote};
use crate::zig::span::{LineMap, Span};
use crate::zig::types::FileId;

/// A file a [`Loader`] found.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// Names the file once, whatever path reached it.
    pub key: String,
    /// The name diagnostics give the file.
    pub path: String,
    pub text: String,
}

/// Where the files of a module graph come from.
pub trait Loader {
    /// The file at `path`, relative to the directory of the file whose key
    /// is `from`, or as given for a module's root (`None`). `Ok(None)` when
    /// there is no such file; `Err` when there is one and it cannot be read.
    fn load(&mut self, from: Option<&str>, path: &str) -> Result<Option<Loaded>, String>;

    /// The bytes of `path` relative to the directory of the file whose key
    /// is `from`, as `@embedFile` names them.
    fn embed(&mut self, from: &str, path: &str) -> Option<Vec<u8>>;
}

/// A loaded graph, with the text of each file for diagnostics: one entry
/// per file, the parsed ones first in [`FileId`] order.
#[derive(Debug)]
pub struct LoadedGraph {
    pub graph: ModuleGraph,
    pub embedded_files: BTreeMap<(FileId, String), Vec<u8>>,
    /// Each parsed file's key, by [`FileId`].
    pub keys: Vec<String>,
    /// Name, text and line map of every file loaded, parsed or not.
    pub sources: Vec<(String, String, LineMap)>,
}

/// Why a graph did not load.
#[derive(Debug)]
pub enum GraphError {
    /// A file that exists could not be read: the loader's message.
    Read(String),
    /// Files that do not parse: their errors, and every loaded file's name,
    /// text and line map.
    Parse(Vec<ZigError>, Vec<(String, String, LineMap)>),
}

/// Builds a [`ModuleGraph`]: [`GraphBuilder::add_module`] for each module,
/// the first being `root`, [`GraphBuilder::add_dep`] for each dependency,
/// then [`GraphBuilder::finish`].
#[derive(Default)]
pub struct GraphBuilder {
    files: Vec<SourceFile>,
    keys: Vec<String>,
    by_key: BTreeMap<String, Option<FileId>>,
    named_modules: BTreeMap<String, FileId>,
    module_deps: BTreeMap<(FileId, String), FileId>,
    file_modules: BTreeMap<FileId, FileId>,
    relative_imports: BTreeMap<(FileId, String), FileId>,
    embedded_files: BTreeMap<(FileId, String), Vec<u8>>,
    texts: Vec<String>,
    unparsed: Vec<(String, String, LineMap)>,
    errors: Vec<ZigError>,
    queue: VecDeque<FileId>,
}

impl GraphBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads the module `name` rooted at `path`; a module is named by its
    /// root file, so adding that file again gives the same module. `root`,
    /// `std` and `builtin` are imported from every file, and a later one
    /// replaces an earlier; another module is imported where
    /// [`GraphBuilder::add_dep`] binds it. `Ok(None)` when there is no such
    /// file or it does not parse; the parse errors are
    /// [`GraphBuilder::finish`]'s.
    pub fn add_module(
        &mut self,
        loader: &mut dyn Loader,
        name: &str,
        path: &str,
    ) -> Result<Option<FileId>, String> {
        let Some(file) = loader.load(None, path)? else {
            return Ok(None);
        };
        let sub_path = path.rsplit(['/', '\\']).next().unwrap_or(path).to_string();
        let id = self.add_file(file, name.to_string(), sub_path, None);
        if let Some(id) = id
            && is_global_module(name)
        {
            self.named_modules.insert(name.to_string(), id);
        }
        Ok(id)
    }

    /// Lets the files of the module rooted at `module` import the module
    /// rooted at `dep` as `name`.
    pub fn add_dep(&mut self, module: FileId, name: &str, dep: FileId) {
        self.module_deps.insert((module, name.to_string()), dep);
    }

    /// Walks every file the modules import, then gives the graph, or the
    /// parse errors with the sources they point into.
    pub fn finish(
        mut self,
        loader: &mut dyn Loader,
        main_module: Option<FileId>,
    ) -> Result<LoadedGraph, GraphError> {
        self.walk(loader).map_err(GraphError::Read)?;
        let mut sources: Vec<_> = (self.files.iter().zip(&self.texts))
            .map(|(f, t)| (f.path.clone(), t.clone(), f.line_map.clone()))
            .collect();
        sources.append(&mut self.unparsed);
        if !self.errors.is_empty() {
            return Err(GraphError::Parse(self.errors, sources));
        }
        let graph = ModuleGraph {
            files: self.files,
            named_modules: self.named_modules,
            module_deps: self.module_deps,
            file_modules: self.file_modules,
            relative_imports: self.relative_imports,
            main_module,
        };
        let embedded_files = self.embedded_files;
        Ok(LoadedGraph {
            graph,
            embedded_files,
            keys: self.keys,
            sources,
        })
    }

    fn walk(&mut self, loader: &mut dyn Loader) -> Result<(), String> {
        while let Some(id) = self.queue.pop_front() {
            let file = &self.files[id.0 as usize];
            let (imports, embeds) = collect_ast_imports(&file.ast);
            let (key, sub_path) = (self.keys[id.0 as usize].clone(), file.sub_path.clone());
            let module = self.module_of(id);
            for imp in imports {
                let named = is_global_module(&imp)
                    || (self.module_deps).contains_key(&(module, imp.clone()));
                if named || !(imp.ends_with(".zig") || imp.ends_with(".zon")) {
                    continue;
                }
                let Some(found) = loader.load(Some(&key), &imp)? else {
                    continue;
                };
                let stem = imp.rsplit('/').next().unwrap_or(&imp);
                let name = (stem
                    .strip_suffix(".zig")
                    .or_else(|| stem.strip_suffix(".zon")))
                .unwrap_or(stem)
                .to_string();
                let sub = module_sub_path(&sub_path, &imp);
                let Some(child) = self.add_file(found, name, sub, Some(module)) else {
                    continue;
                };
                if let Some(bare) = imp.strip_prefix("./") {
                    self.relative_imports.insert((id, bare.to_string()), child);
                }
                self.relative_imports.insert((id, imp), child);
            }
            for emb in embeds {
                if let Some(bytes) = loader.embed(&key, &emb) {
                    self.embedded_files.insert((id, emb), bytes);
                }
            }
        }
        Ok(())
    }

    /// The file `found`, parsed once per key and queued for the walk: a
    /// file of `module`, or the root of a module of its own. A file belongs
    /// to one module.
    fn add_file(
        &mut self,
        found: Loaded,
        name: String,
        sub_path: String,
        module: Option<FileId>,
    ) -> Option<FileId> {
        if let Some(&id) = self.by_key.get(&found.key) {
            let (Some(id), Some(module)) = (id, module) else {
                return id;
            };
            let had = self.module_of(id);
            if had != module {
                self.report_two_modules(id, [had, module]);
            }
            return Some(id);
        }
        let line_map = LineMap::new(&found.text);
        let parsed = match found.path.ends_with(".zon") {
            true => parse_zon(&found.text),
            false => parse(&found.text),
        };
        let ast = match parsed {
            Ok(ast) => ast,
            Err(errs) => {
                let path = found.path.clone();
                self.errors
                    .extend(errs.into_iter().map(|e| e.with_file(path.clone())));
                self.by_key.insert(found.key, None);
                self.unparsed.push((found.path, found.text, line_map));
                return None;
            }
        };
        let id = FileId(self.files.len() as u32);
        self.by_key.insert(found.key.clone(), Some(id));
        self.files.push(SourceFile {
            name,
            path: found.path,
            sub_path,
            ast,
            line_map,
        });
        self.keys.push(found.key);
        self.texts.push(found.text);
        if let Some(module) = module {
            self.file_modules.insert(id, module);
        }
        self.queue.push_back(id);
        Some(id)
    }

    /// The root file of `file`'s module.
    fn module_of(&self, file: FileId) -> FileId {
        self.file_modules.get(&file).copied().unwrap_or(file)
    }

    /// Zig's error for a file that two modules reach.
    fn report_two_modules(&mut self, file: FileId, modules: [FileId; 2]) {
        let name = |m: FileId| self.files[m.0 as usize].name.clone();
        let msg = format!(
            "file exists in modules '{}' and '{}'",
            name(modules[0]),
            name(modules[1])
        );
        let path = self.files[file.0 as usize].path.clone();
        let mut e = ZigError::new(Phase::Parse, Span::new(0, 0), msg).with_file(path.clone());
        e.notes.push(ZigNote {
            span: Span::new(0, 0),
            file: Some(path),
            message: "files must belong to only one module".into(),
        });
        self.errors.push(e);
    }
}

/// The module-relative path of `imp` imported from the file at `from`.
pub fn module_sub_path(from: &str, imp: &str) -> String {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for c in imp.split('/') {
        match c {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            _ => parts.push(c),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    /// Files by path from one root directory; `unreadable` exists and
    /// cannot be read.
    struct Mem(&'static [(&'static str, &'static str)]);

    fn join(from: Option<&str>, path: &str) -> String {
        let dir = from.and_then(|f| f.rsplit_once('/')).map_or("", |(d, _)| d);
        let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
        for p in path.split('/') {
            match p {
                "" | "." => {}
                ".." => drop(parts.pop()),
                _ => parts.push(p),
            }
        }
        parts.join("/")
    }

    impl Loader for Mem {
        fn load(&mut self, from: Option<&str>, path: &str) -> Result<Option<Loaded>, String> {
            let key = join(from, path);
            if key.ends_with("unreadable.zig") {
                return Err(format!("cannot read `{key}`"));
            }
            let found = self.0.iter().find(|(name, _)| *name == key);
            Ok(found.map(|(name, text)| Loaded {
                key: name.to_string(),
                path: format!("shown/{name}"),
                text: text.to_string(),
            }))
        }

        fn embed(&mut self, from: &str, path: &str) -> Option<Vec<u8>> {
            (join(Some(from), path) == "src/data.bin").then(|| b"bytes".to_vec())
        }
    }

    /// The walk loads what the roots reach, once per file, and records how
    /// each file names the ones it imports.
    #[test]
    fn the_walk_loads_each_reachable_file_once() {
        let mut mem = Mem(&[
            (
                "src/main.zig",
                "const a = @import(\"./a.zig\");\nconst b = @import(\"util/b.zig\");\n\
                 const d = @import(\"dep\");\nconst s = @import(\"std\");\n\
                 const e = @embedFile(\"data.bin\");\n",
            ),
            (
                "src/a.zig",
                "const b = @import(\"util/b.zig\");\nconst m = @import(\"missing.zig\");\n",
            ),
            ("src/util/b.zig", "const a = @import(\"../a.zig\");\n"),
            ("src/unused.zig", "this does not parse"),
            ("lib/dep.zig", "pub const x = 1;\n"),
        ]);
        let mut builder = GraphBuilder::new();
        let root = builder
            .add_module(&mut mem, "root", "src/main.zig")
            .unwrap();
        builder.add_module(&mut mem, "dep", "lib/dep.zig").unwrap();
        let loaded = builder.finish(&mut mem, None).expect("loads");
        let g = &loaded.graph;
        let files: Vec<_> = (g.files.iter())
            .map(|f| (&*f.name, &*f.path, &*f.sub_path))
            .collect();
        assert_eq!(
            files,
            [
                ("root", "shown/src/main.zig", "main.zig"),
                ("dep", "shown/lib/dep.zig", "dep.zig"),
                ("a", "shown/src/a.zig", "a.zig"),
                ("b", "shown/src/util/b.zig", "util/b.zig"),
            ]
        );
        assert_eq!(root, Some(FileId(0)));
        let imports: Vec<_> = (g.relative_imports.iter())
            .map(|((f, i), t)| (f.0, &**i, t.0))
            .collect();
        assert_eq!(
            imports,
            [
                (0, "./a.zig", 2),
                (0, "a.zig", 2),
                (0, "util/b.zig", 3),
                (2, "util/b.zig", 3),
                (3, "../a.zig", 2)
            ]
        );
        assert_eq!(
            loaded
                .embedded_files
                .get(&(FileId(0), "data.bin".to_string())),
            Some(&b"bytes".to_vec())
        );
        assert_eq!(
            loaded.keys,
            ["src/main.zig", "lib/dep.zig", "src/a.zig", "src/util/b.zig"]
        );
    }

    /// Every reachable file that does not parse is reported, each error
    /// naming its file; a file that cannot be read ends the walk.
    #[test]
    fn parse_errors_are_reported_together_and_a_read_failure_ends_the_walk() {
        let mut mem = Mem(&[
            (
                "main.zig",
                "const a = @import(\"a.zig\");\nconst b = @import(\"b.zig\");\n",
            ),
            ("a.zig", "const = ;\n"),
            ("b.zig", "fn (\n"),
        ]);
        let mut builder = GraphBuilder::new();
        builder.add_module(&mut mem, "root", "main.zig").unwrap();
        let Err(GraphError::Parse(errs, sources)) = builder.finish(&mut mem, None) else {
            panic!("the parse errors");
        };
        let mut files: Vec<_> = errs.iter().filter_map(|e| e.file.as_deref()).collect();
        files.dedup();
        assert_eq!(files, ["shown/a.zig", "shown/b.zig"]);
        let names: Vec<_> = sources.iter().map(|s| &*s.0).collect();
        assert_eq!(names, ["shown/main.zig", "shown/a.zig", "shown/b.zig"]);

        let mut mem = Mem(&[("main.zig", "const u = @import(\"unreadable.zig\");\n")]);
        let mut builder = GraphBuilder::new();
        builder.add_module(&mut mem, "root", "main.zig").unwrap();
        let Err(GraphError::Read(e)) = builder.finish(&mut mem, None) else {
            panic!("the read failure");
        };
        assert_eq!(e, "cannot read `unreadable.zig`");
    }
}
