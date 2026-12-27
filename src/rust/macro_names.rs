//! What the names of macros refer to.
//!
//! A `macro_rules!` name has textual scope: it is visible from its definition to the end of
//! the enclosing block or module, inner modules included. A macro that a path or a `use` can
//! name belongs to a module. A single name is looked up in textual scope, in the module it is
//! used in, among the macros of `#[macro_use]` crates, and in the standard prelude.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use super::ast::{Binds, SpannedName, UsePath, UseTree, Vis};
use super::diag::RustError;
use super::hygiene::{Context, Contexts, MacroId};
use super::macros::{MacroDef, RuleKind, parse_macro_items};
use super::names;
use super::span::{Edition, SourceMap, Span};

/// The macros of the standard prelude.
const PRELUDE: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_ne",
    "cfg",
    "cfg_select",
    "column",
    "compile_error",
    "concat",
    "concat_bytes",
    "const_format_args",
    "dbg",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "env",
    "eprint",
    "eprintln",
    "file",
    "format",
    "format_args",
    "include",
    "include_bytes",
    "include_str",
    "is_x86_feature_detected",
    "line",
    "matches",
    "module_path",
    "option_env",
    "panic",
    "pattern_type",
    "print",
    "println",
    "stringify",
    "thread_local",
    "todo",
    "try",
    "unimplemented",
    "unreachable",
    "vec",
    "write",
    "writeln",
];

/// The derive and attribute macros of the standard prelude, with their modules.
const PRELUDE_ITEM_MACROS: &[(&str, &str, MacroKind)] = &[
    ("Clone", "clone", MacroKind::Derive),
    ("Copy", "marker", MacroKind::Derive),
    ("Debug", "fmt", MacroKind::Derive),
    ("Default", "default", MacroKind::Derive),
    ("Eq", "cmp", MacroKind::Derive),
    ("Hash", "hash", MacroKind::Derive),
    ("Ord", "cmp", MacroKind::Derive),
    ("PartialEq", "cmp", MacroKind::Derive),
    ("PartialOrd", "cmp", MacroKind::Derive),
    ("bench", "", MacroKind::Attr),
    ("cfg_eval", "", MacroKind::Attr),
    ("derive", "", MacroKind::Attr),
    ("derive_const", "", MacroKind::Attr),
    ("global_allocator", "", MacroKind::Attr),
    ("test", "", MacroKind::Attr),
    ("test_case", "", MacroKind::Attr),
];

/// The function-like macros of standard library modules outside the prelude; `""` is the
/// crate root.
const STD_MODULES: &[(&str, &[&str])] = &[
    (
        "",
        &[
            "$assert_2015",
            "$panic_2015",
            "assert_matches",
            "debug_assert_matches",
            "format_args_nl",
        ],
    ),
    (
        "arch",
        &[
            "asm",
            "global_asm",
            "is_aarch64_feature_detected",
            "is_x86_feature_detected",
            "naked_asm",
        ],
    ),
    (
        "assert_matches",
        &["assert_matches", "debug_assert_matches"],
    ),
    ("iter", &["iter"]),
    ("mem", &["offset_of"]),
    ("pat", &["pattern_type"]),
    ("pin", &["pin"]),
    ("ptr", &["addr_of", "addr_of_mut"]),
    ("task", &["ready"]),
];

/// How a macro is invoked: `name!(..)`, `#[name]`, or `#[derive(name)]`. A lookup passes over
/// macros of the other kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MacroKind {
    Bang,
    Attr,
    Derive,
}

#[derive(Debug, Clone)]
pub enum MacroRef {
    /// Declared by `macro_rules!` or `macro`.
    Rules(Rc<MacroDef>),
    /// A macro of a procedural macro crate.
    Proc(Rc<ProcMacro>),
    /// A macro of the standard library, which the compiler implements.
    Std(&'static str, MacroKind),
}

impl MacroRef {
    /// Whether an invocation of the `kind` can mean the macro.
    fn is(&self, kind: MacroKind) -> bool {
        match self {
            MacroRef::Rules(def) => def.rules.iter().any(|rule| match rule.kind {
                RuleKind::Bang => kind == MacroKind::Bang,
                RuleKind::Derive => kind == MacroKind::Derive,
                RuleKind::Attr(_) => kind == MacroKind::Attr,
            }),
            MacroRef::Proc(p) => p.kind == kind,
            MacroRef::Std(_, k) => *k == kind,
        }
    }
}

/// A macro of the procedural macro crate `krate`, whose function is `function`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProcMacro {
    pub krate: String,
    /// That of the crate.
    pub edition: Edition,
    pub function: String,
    pub kind: MacroKind,
    /// The attributes in the input of a derive that belong to it.
    pub helpers: Vec<String>,
}

/// What is in scope at a place in the text, the latest first: the names of `macro_rules!` items
/// and, in a function body, the local variables and the labels.
#[derive(Debug, Clone, Default)]
pub struct TextScope(Option<Rc<TextLink>>);

#[derive(Debug)]
struct TextLink {
    outer: TextScope,
    entry: TextEntry,
}

#[derive(Debug)]
enum TextEntry {
    Def(Rc<MacroDef>),
    /// The scope after a macro invocation, known once it is expanded.
    Expansion(RefCell<Option<TextScope>>),
    Local(Local),
    /// The place of a `macro` item. Its name is not looked up here.
    Site(MacroId),
    /// The start of an item, which does not see the locals around it.
    Item,
}

impl TextEntry {
    /// The macro that is defined here.
    fn definition(&self) -> Option<MacroId> {
        match self {
            Self::Def(def) => Some(def.id),
            Self::Site(id) => Some(*id),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalKind {
    Variable,
    Label,
}

/// A local variable or a label.
#[derive(Debug, Clone)]
pub struct Local {
    pub kind: LocalKind,
    pub name: String,
    pub context: Context,
    /// The name in the syntax tree. It differs from `name` if a name in scope with another
    /// meaning is written in the same way.
    pub alias: String,
}

/// The local that a name refers to.
#[derive(Debug, PartialEq, Eq)]
pub enum FoundLocal {
    /// Its name in the syntax tree.
    Alias(String),
    /// None, but a local in scope has the name in the syntax tree.
    Hidden,
    None,
}

/// Goes through a scope from the latest entry on. The scope after an expansion continues with
/// what precedes the invocation.
struct TextLinks(Option<Rc<TextLink>>);

impl Iterator for TextLinks {
    type Item = Rc<TextLink>;

    fn next(&mut self) -> Option<Rc<TextLink>> {
        loop {
            let link = self.0.take()?;
            if let TextEntry::Expansion(scope) = &link.entry
                && let Some(scope) = &*scope.borrow()
            {
                self.0 = scope.0.clone();
                continue;
            }
            self.0 = link.outer.0.clone();
            return Some(link);
        }
    }
}

impl Drop for TextLink {
    fn drop(&mut self) {
        // A long chain would otherwise recurse once per link.
        let mut next = self.outer.0.take();
        while let Some(Ok(mut link)) = next.map(Rc::try_unwrap) {
            next = link.outer.0.take();
        }
    }
}

/// The place in a `TextScope` of an invocation that is not expanded yet.
#[derive(Debug)]
pub struct Unexpanded(Rc<TextLink>);

impl Unexpanded {
    /// Makes `after`, the scope at the end of the expansion, visible from the invocation on.
    pub fn expanded(&self, after: TextScope) {
        if let TextEntry::Expansion(scope) = &self.0.entry {
            *scope.borrow_mut() = Some(after);
        }
    }
}

impl TextScope {
    fn push(&mut self, entry: TextEntry) -> Rc<TextLink> {
        let outer = core::mem::take(self);
        let link = Rc::new(TextLink { outer, entry });
        self.0 = Some(Rc::clone(&link));
        link
    }

    pub fn define(&mut self, def: Rc<MacroDef>) {
        self.push(TextEntry::Def(def));
    }

    pub fn reserve(&mut self) -> Unexpanded {
        Unexpanded(self.push(TextEntry::Expansion(RefCell::new(None))))
    }

    fn links(&self) -> TextLinks {
        TextLinks(self.0.clone())
    }

    /// Whether an invocation that is not expanded yet comes after the definition of `name`.
    pub fn is_open(&self, name: &str) -> bool {
        let mut found = self.links().filter_map(|link| match &link.entry {
            TextEntry::Def(def) => (def.name == name).then_some(false),
            TextEntry::Expansion(_) => Some(true),
            TextEntry::Local(_) | TextEntry::Site(_) | TextEntry::Item => None,
        });
        found.next().unwrap_or(false)
    }

    pub fn get(&self, name: &str) -> Option<Rc<MacroDef>> {
        self.links().find_map(|link| match &link.entry {
            TextEntry::Def(def) if def.name == name => Some(Rc::clone(def)),
            _ => None,
        })
    }

    pub fn add_local(&mut self, local: Local) {
        self.push(TextEntry::Local(local));
    }

    /// Notes the place of a `macro` item.
    pub fn add_site(&mut self, id: MacroId) {
        self.push(TextEntry::Site(id));
    }

    /// Whether a local variable with this name is in scope.
    pub fn has_variable(&self, name: &str) -> bool {
        let links = self.links();
        let mut links = links.take_while(|link| !matches!(link.entry, TextEntry::Item));
        links.any(|link| match &link.entry {
            TextEntry::Local(l) => l.kind == LocalKind::Variable && l.name == name,
            _ => false,
        })
    }

    /// Enters an item, which does not see the locals so far.
    pub fn enter_item(&mut self) {
        self.push(TextEntry::Item);
    }

    /// The local that `name` with the context `context` refers to.
    pub fn local(
        &self,
        kind: LocalKind,
        name: &str,
        mut context: Context,
        contexts: &Contexts,
    ) -> FoundLocal {
        let mut hidden = false;
        for link in self.links() {
            match &link.entry {
                TextEntry::Local(local) if local.kind == kind => {
                    if local.name == name && local.context == context {
                        return FoundLocal::Alias(local.alias.clone());
                    }
                    hidden |= local.alias == name;
                }
                TextEntry::Item => break,
                // Before the definition of its macro, the name is the one in the definition.
                entry => {
                    if let Some((mac, inner)) = contexts.definition(context)
                        && entry.definition() == Some(mac)
                    {
                        context = inner;
                    }
                }
            }
        }
        match hidden {
            true => FoundLocal::Hidden,
            false => FoundLocal::None,
        }
    }

    /// Whether a new local can have the name `name` in the syntax tree: the latest local with
    /// this name there is one that the new local hides from everybody.
    pub fn can_shadow(&self, kind: LocalKind, name: &str, context: Context) -> bool {
        let mut after_macro = false;
        for link in self.links() {
            match &link.entry {
                TextEntry::Local(local) if local.kind == kind && local.alias == name => {
                    return !after_macro && local.name == name && local.context == context;
                }
                TextEntry::Item => break,
                entry => after_macro |= entry.definition().is_some(),
            }
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModId(u32);

/// The imports that name a macro, by their places and the last names of their paths.
#[derive(Debug, Clone, Default)]
pub struct MacroImports(BTreeSet<(Span, String)>);

impl MacroImports {
    fn key(path: &UsePath) -> (Span, String) {
        let last = path.names().len() - 1;
        (path.place(last), path.names()[last].clone())
    }

    pub fn has(&self, path: &UsePath) -> bool {
        self.0.contains(&Self::key(path))
    }

    pub fn extend(&mut self, other: Self) {
        self.0.extend(other.0);
    }
}

#[derive(Debug, Clone)]
struct Import {
    path: UsePath,
    binds: Binds,
    vis: Vis,
    text: TextScope,
}

impl Import {
    fn is_named(&self, name: &str) -> bool {
        matches!(&self.binds, Binds::Name(n) if n == name)
    }
}

#[derive(Debug, Default)]
struct Module {
    parent: Option<ModId>,
    name: String,
    vis: Vis,
    /// Whether this is the scope of a block, whose names shadow those around it.
    is_block: bool,
    children: BTreeMap<String, ModId>,
    /// The names of the other items that are declared here, which are no macros.
    items: BTreeSet<String>,
    macros: BTreeMap<String, Vec<(MacroRef, Vis)>>,
    imports: Vec<Import>,
    /// For a crate root: `#[macro_use]` crates, each with the names it lists, if any.
    macro_use: Vec<(Vec<String>, Option<Vec<String>>)>,
    /// For a crate root: names of other crates that differ from their keys in `crates`.
    externs: BTreeMap<String, String>,
    /// For a crate root: whether `externs` has all names of other crates.
    knows_externs: bool,
    /// For a crate root: the names of the crate in itself, by `extern crate self as name;`.
    self_names: BTreeSet<String>,
    /// For a crate root: whether the crate is the standard library.
    is_std: bool,
    /// For a crate root: whether the crate has `core` in place of `std`.
    is_no_std: bool,
}

/// What precedes the last segment of a path.
enum Scope {
    Module(ModId),
    /// A module of the standard library, by its path.
    Std(Vec<String>),
}

/// The state of one lookup: the kind wanted, and the names already looked for as macros and
/// as modules, so that import cycles end.
struct Search {
    kind: MacroKind,
    macros: Vec<(ModId, String)>,
    modules: Vec<(ModId, String)>,
}

impl Search {
    fn new(kind: MacroKind) -> Self {
        Self {
            kind,
            macros: Vec::new(),
            modules: Vec::new(),
        }
    }
}

/// Notes a lookup of `name` in `m`; returns whether it is the first.
fn visit(seen: &mut Vec<(ModId, String)>, m: ModId, name: &str) -> bool {
    let first = !seen.iter().any(|(sm, sn)| *sm == m && sn == name);
    if first {
        seen.push((m, String::from(name)));
    }
    first
}

/// The modules of the loaded crates with the macros each declares or imports.
#[derive(Debug, Default)]
pub struct MacroNames {
    modules: Vec<Module>,
    crates: BTreeMap<String, ModId>,
    /// The macros of the standard library that are defined by rules.
    std_rules: BTreeMap<String, Rc<MacroDef>>,
    /// The macros of a crate have tokens with contexts, so all crates share the table.
    pub contexts: Rc<RefCell<Contexts>>,
}

impl MacroNames {
    /// Tables without crates; `sources` has the rules of the standard library's macros.
    pub fn new(sources: &SourceMap) -> Result<Self, RustError> {
        let mut names = Self::default();
        if let Some(rules) = sources.named(SourceMap::MACROS) {
            names.std_rules = parse_macro_items(&rules)?;
        }
        Ok(names)
    }

    fn add_module(&mut self, module: Module) -> ModId {
        let id = ModId(self.modules.len() as u32);
        self.modules.push(module);
        id
    }

    fn module(&self, m: ModId) -> &Module {
        &self.modules[m.0 as usize]
    }

    fn module_mut(&mut self, m: ModId) -> &mut Module {
        &mut self.modules[m.0 as usize]
    }

    /// The root module of the crate `key`.
    pub fn crate_root(&mut self, key: &str) -> ModId {
        if let Some(&root) = self.crates.get(key) {
            return root;
        }
        let root = self.add_module(Module::default());
        self.crates.insert(String::from(key), root);
        root
    }

    /// Makes the crate with the root `root` the standard library, whose modules have the macros
    /// that the compiler implements.
    pub fn set_std(&mut self, root: ModId) {
        self.module_mut(root).is_std = true;
    }

    /// Makes `name` another name of the crate `key`.
    pub fn name_crate(&mut self, name: &str, key: &str) {
        let root = self.crate_root(key);
        self.crates.entry(String::from(name)).or_insert(root);
    }

    /// The procedural macros that the crate `key` declares.
    pub fn proc_macros(&self, key: &str) -> Vec<ProcMacro> {
        let Some(&root) = self.crates.get(key) else {
            return Vec::new();
        };
        let declared = self.module(root).macros.values().flatten();
        let procs = declared.filter_map(|(mac, _)| match mac {
            MacroRef::Proc(mac) => Some(ProcMacro::clone(mac)),
            _ => None,
        });
        procs.collect()
    }

    /// Makes the crate `key` available as `name` in the crate of `m`.
    /// The crate of `m` knows no other crates than those added so far and to come.
    pub fn close_externs(&mut self, m: ModId) {
        let root = self.root(m);
        self.module_mut(root).knows_externs = true;
    }

    pub fn add_extern(&mut self, m: ModId, name: &str, key: &str) {
        let root = self.root(m);
        self.module_mut(root)
            .externs
            .insert(String::from(name), String::from(key));
    }

    /// The module `name` in `parent`.
    pub fn child(&mut self, parent: ModId, name: &str) -> ModId {
        if let Some(&m) = self.module(parent).children.get(name) {
            return m;
        }
        let m = self.add_module(Module {
            parent: Some(parent),
            name: String::from(name),
            ..Module::default()
        });
        self.module_mut(parent)
            .children
            .insert(String::from(name), m);
        m
    }

    pub fn set_vis(&mut self, m: ModId, vis: Vis) {
        self.module_mut(m).vis = vis;
    }

    /// The scope of a block in `parent`.
    pub fn block(&mut self, parent: ModId) -> ModId {
        self.add_module(Module {
            parent: Some(parent),
            is_block: true,
            ..Module::default()
        })
    }

    /// The names of the modules from the crate root to `m`.
    pub fn path(&self, m: ModId) -> Vec<String> {
        let mut path = Vec::new();
        let mut cur = Some(m);
        while let Some(m) = cur {
            let module = self.module(m);
            cur = module.parent;
            if cur.is_some() && !module.is_block {
                path.push(module.name.clone());
            }
        }
        path.reverse();
        path
    }

    /// The macro that `macro name` declares in `m` itself.
    pub fn own_macro(&self, m: ModId, name: &str) -> Option<Rc<MacroDef>> {
        let mut named = self.module(m).macros.get(name).into_iter().flatten();
        named.find_map(|(mac, _)| match mac {
            MacroRef::Rules(def) => Some(Rc::clone(def)),
            _ => None,
        })
    }

    /// Declares an item that is no macro.
    pub fn declare_item(&mut self, m: ModId, name: &str) {
        self.module_mut(m).items.insert(String::from(name));
    }

    /// Declares a macro that `use` and paths can name.
    pub fn declare(&mut self, m: ModId, name: &str, mac: MacroRef, vis: Vis) {
        let named = self
            .module_mut(m)
            .macros
            .entry(String::from(name))
            .or_default();
        let kinds = [MacroKind::Bang, MacroKind::Attr, MacroKind::Derive];
        named.retain(|(old, _)| !kinds.iter().any(|&k| old.is(k) && mac.is(k)));
        named.push((mac, vis));
    }

    /// Declares a `#[macro_export]` macro, which belongs to the crate root.
    pub fn export(&mut self, m: ModId, def: Rc<MacroDef>) {
        let (root, name) = (self.root(m), def.name.clone());
        self.declare(root, &name, MacroRef::Rules(def), Vis::Pub);
    }

    /// Records a `use` declaration; `text` is the textual scope at it.
    pub fn import(&mut self, m: ModId, tree: &UseTree, vis: Vis, text: &TextScope) {
        for (path, binds) in tree.imports() {
            let text = match path.names().len() {
                1 => text.clone(),
                _ => TextScope::default(),
            };
            self.module_mut(m).imports.push(Import {
                path,
                binds,
                vis,
                text,
            });
        }
    }

    /// Records that the crate `root` has `core` in place of `std`.
    pub fn set_no_std(&mut self, root: ModId) {
        self.module_mut(root).is_no_std = true;
    }

    /// Records `extern crate name as alias;`.
    pub fn extern_crate(&mut self, m: ModId, name: &str, alias: Option<&str>, vis: Vis) {
        let path: &[&str] = match name {
            "self" => &["crate"],
            _ => &["", name],
        };
        let path = path.iter().map(|&text| SpannedName {
            text: String::from(text),
            span: Span::DUMMY,
        });
        let local = alias.unwrap_or(name);
        if local == "_" {
            return;
        }
        // At the crate root the name also joins the extern prelude.
        if self.module(m).parent.is_none() {
            if name == "self" {
                self.module_mut(m).self_names.insert(local.into());
            } else {
                let key = self.extern_key(m, name);
                self.add_extern(m, local, &key);
            }
        }
        self.module_mut(m).imports.push(Import {
            path: UsePath::new(path),
            binds: Binds::Name(String::from(local)),
            vis,
            text: TextScope::default(),
        });
    }

    /// Records `#[macro_use(names)] extern crate name;`; no `names` stands for all.
    pub fn use_macros_of(&mut self, m: ModId, name: &str, names: Option<Vec<String>>) {
        let root = self.root(m);
        self.module_mut(root)
            .macro_use
            .push((alloc::vec![String::new(), String::from(name)], names));
    }

    fn root(&self, mut m: ModId) -> ModId {
        while let Some(parent) = self.module(m).parent {
            m = parent;
        }
        m
    }

    /// The module that `self` names at `m`.
    fn enclosing(&self, mut m: ModId) -> ModId {
        while self.module(m).is_block
            && let Some(parent) = self.module(m).parent
        {
            m = parent;
        }
        m
    }

    fn is_visible(&self, vis: Vis, owner: ModId, from: ModId) -> bool {
        let limit = match vis {
            Vis::Pub => return true,
            Vis::PubCrate => self.root(owner),
            Vis::Above(levels) => (0..levels).fold(self.enclosing(owner), |m, _| {
                self.module(m).parent.map_or(m, |p| self.enclosing(p))
            }),
        };
        let mut cur = Some(from);
        while let Some(m) = cur {
            if m == limit {
                return true;
            }
            cur = self.module(m).parent;
        }
        false
    }

    /// The macro that `path` names in the module `at`, where `text` is the textual scope. An
    /// empty first segment stands for a leading `::`.
    pub fn resolve(
        &self,
        at: ModId,
        text: &TextScope,
        path: &[String],
        kind: MacroKind,
    ) -> Option<MacroRef> {
        self.lookup(at, text, path, &mut Search::new(kind))
    }

    /// The macro `found` for an invocation in code of the edition `edition`: some macros of the
    /// library have other rules before 2021.
    pub fn with_rules(&self, found: MacroRef, edition: Edition) -> MacroRef {
        let MacroRef::Std(name, MacroKind::Bang) = found else {
            return found;
        };
        let older = || self.std_rules.get(&format!("{}{name}_2015", names::MARK));
        let older = (edition < Edition::E2021).then(older).flatten();
        let latest = if name == CORE_PANIC { "panic" } else { name };
        let rules = older.or_else(|| self.std_rules.get(latest));
        rules.map_or(found, |def| MacroRef::Rules(Rc::clone(def)))
    }

    /// The imports that name a macro.
    pub fn macro_imports(&self) -> MacroImports {
        let kinds = [MacroKind::Bang, MacroKind::Attr, MacroKind::Derive];
        let mut found = MacroImports::default();
        for (m, module) in (0..).map(ModId).zip(&self.modules) {
            for i in module.imports.iter().filter(|i| i.binds != Binds::Glob) {
                let finds = |&k: &MacroKind| {
                    let search = &mut Search::new(k);
                    self.lookup(m, &i.text, i.path.names(), search).is_some()
                };
                if kinds.iter().any(finds) {
                    found.0.insert(MacroImports::key(&i.path));
                }
            }
        }
        found
    }

    /// The path of the item that `name` means in `m`, which does not depend on the module. There
    /// is none if a glob import or the prelude provides the item.
    pub fn path_of(&self, m: ModId, name: &str) -> Option<Vec<String>> {
        let mut cur = m;
        loop {
            let module = self.module(cur);
            let mut imports = module.imports.iter();
            if let Some(import) = imports.find(|i| i.is_named(name)) {
                let path = match import.path.names() {
                    [item @ .., last] if last == "self" && !item.is_empty() => item,
                    path => path,
                };
                return Some(self.absolute(cur, path));
            }
            if !module.is_block {
                let is_declared = module.items.contains(name)
                    || module.children.contains_key(name)
                    || module.macros.contains_key(name);
                let mut path = alloc::vec![String::from("crate")];
                path.append(&mut self.path(cur));
                path.push(String::from(name));
                return is_declared.then_some(path);
            }
            cur = module.parent?;
        }
    }

    /// `path` as seen from any module of the crate.
    fn absolute(&self, m: ModId, path: &[String]) -> Vec<String> {
        let (mut at, mut rest) = (self.enclosing(m), path);
        while let [first, after @ ..] = rest {
            match first.as_str() {
                "self" => {}
                "super" => at = self.module(at).parent.map_or(at, |m| self.enclosing(m)),
                name if rest.len() == path.len()
                    && !self.module(at).children.contains_key(name) =>
                {
                    return path.to_vec();
                }
                _ => break,
            }
            rest = after;
        }
        let mut absolute = alloc::vec![String::from("crate")];
        absolute.append(&mut self.path(at));
        absolute.extend_from_slice(rest);
        absolute
    }

    fn lookup(
        &self,
        at: ModId,
        text: &TextScope,
        path: &[String],
        search: &mut Search,
    ) -> Option<MacroRef> {
        let (name, prefix) = path.split_last()?;
        if prefix.is_empty() {
            if let Some(def) = text.get(name).map(MacroRef::Rules)
                && def.is(search.kind)
            {
                return Some(def);
            }
            let mut m = at;
            loop {
                if let Some(found) = self.in_module(m, name, at, search) {
                    return Some(found);
                }
                match self.module(m) {
                    Module {
                        is_block: true,
                        parent: Some(parent),
                        ..
                    } => m = *parent,
                    _ => return self.in_prelude(at, name, search),
                }
            }
        }
        match self.scope(at, prefix, search)? {
            Scope::Module(m) => self.in_module(m, name, at, search),
            Scope::Std(path) => std_macro(&path, name, search.kind),
        }
    }

    /// The macro `name` of module `m`, seen from `from`: declared, imported, or in a glob.
    fn in_module(
        &self,
        m: ModId,
        name: &str,
        from: ModId,
        search: &mut Search,
    ) -> Option<MacroRef> {
        if !visit(&mut search.macros, m, name) {
            return None;
        }
        let module = self.module(m);
        let named = module.macros.get(name).into_iter().flatten();
        for (mac, vis) in named {
            if mac.is(search.kind) && self.is_visible(*vis, m, from) {
                return Some(mac.clone());
            }
        }
        let usable = |i: &&Import| self.is_visible(i.vis, m, from);
        for import in module.imports.iter().filter(usable) {
            if import.is_named(name)
                && let Some(mac) = self.lookup(m, &import.text, import.path.names(), search)
            {
                return Some(mac);
            }
        }
        for import in module.imports.iter().filter(usable) {
            if import.binds == Binds::Glob {
                let found = match self.scope(m, import.path.names(), search) {
                    Some(Scope::Module(target)) => self.in_module(target, name, m, search),
                    Some(Scope::Std(path)) => std_macro(&path, name, search.kind),
                    None => None,
                };
                if found.is_some() {
                    return found;
                }
            }
        }
        if !self.module(self.root(m)).is_std {
            return None;
        }
        let mut path = self.path(m);
        path.insert(0, String::from("std"));
        std_macro(&path, name, search.kind)
    }

    fn in_prelude(&self, at: ModId, name: &str, search: &mut Search) -> Option<MacroRef> {
        let root = self.root(at);
        for (path, names) in &self.module(root).macro_use {
            let listed = names.as_ref().is_none_or(|ns| ns.iter().any(|n| n == name));
            if listed
                && let Some(Scope::Module(m)) = self.scope(root, path, search)
                && let Some(mac) = self.in_module(m, name, root, search)
            {
                return Some(mac);
            }
        }
        prelude_macro(name, search.kind, self.module(root).is_no_std)
    }

    /// The module or crate that `path` names in `at`.
    fn scope(&self, at: ModId, path: &[String], search: &mut Search) -> Option<Scope> {
        let (first, mut rest) = path.split_first()?;
        let at = self.enclosing_if_keyword(at, first);
        let mut cur = match first.as_str() {
            "" => {
                let (name, after) = rest.split_first()?;
                rest = after;
                self.krate(at, name)?
            }
            names::ROOT if rest.is_empty() => Scope::Module(self.root(at)),
            names::ROOT => {
                let (name, after) = rest.split_first()?;
                rest = after;
                self.child_scope(self.root(at), name, at, search)
                    .or_else(|| self.krate(at, name))?
            }
            names::LIBRARY => Scope::Std(alloc::vec![String::from("core")]),
            first if let Some(key) = names::crate_key(first) => self.crate_scope(key)?,
            "crate" => Scope::Module(self.root(at)),
            "self" => Scope::Module(at),
            "super" => Scope::Module(self.enclosing(self.module(at).parent?)),
            name => self
                .lexical_child(at, name, search)
                .or_else(|| self.krate(at, name))?,
        };
        for seg in rest.iter().filter(|seg| *seg != "self") {
            cur = match cur {
                Scope::Module(m) => match seg.as_str() {
                    "super" => Scope::Module(self.enclosing(self.module(m).parent?)),
                    name => self.child_scope(m, name, at, search)?,
                },
                Scope::Std(mut path) => {
                    path.push(seg.clone());
                    Scope::Std(path)
                }
            };
        }
        Some(cur)
    }

    /// `self` and `super` skip the scopes of blocks.
    fn enclosing_if_keyword(&self, at: ModId, first: &str) -> ModId {
        match first {
            "self" | "super" => self.enclosing(at),
            _ => at,
        }
    }

    fn lexical_child(&self, at: ModId, name: &str, search: &mut Search) -> Option<Scope> {
        let mut m = at;
        loop {
            if let Some(found) = self.child_scope(m, name, at, search) {
                return Some(found);
            }
            let module = self.module(m);
            m = module.parent.filter(|_| module.is_block)?;
        }
    }

    /// The module that `name` is in `m`: a child or an import.
    fn child_scope(&self, m: ModId, name: &str, from: ModId, search: &mut Search) -> Option<Scope> {
        if let Some(&child) = self.module(m).children.get(name)
            && self.is_visible(self.module(child).vis, m, from)
        {
            return Some(Scope::Module(child));
        }
        if !visit(&mut search.modules, m, name) {
            return None;
        }
        let imports = &self.module(m).imports;
        let usable = |i: &&Import| self.is_visible(i.vis, m, from);
        for import in imports.iter().filter(usable) {
            if import.is_named(name)
                && let Some(found) = self.scope(m, import.path.names(), search)
            {
                return Some(found);
            }
        }
        for import in imports.iter().filter(usable) {
            if import.binds != Binds::Glob {
                continue;
            }
            let found = match self.scope(m, import.path.names(), search) {
                Some(Scope::Module(target)) => self.child_scope(target, name, m, search),
                Some(Scope::Std(mut path)) => {
                    path.push(String::from(name));
                    is_std_module(&path).then_some(Scope::Std(path))
                }
                None => None,
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }

    fn extern_key(&self, at: ModId, name: &str) -> String {
        let externs = &self.module(self.root(at)).externs;
        externs
            .get(name)
            .cloned()
            .unwrap_or_else(|| String::from(name))
    }

    /// The crate that `name` stands for in the crate of `at`.
    fn krate(&self, at: ModId, name: &str) -> Option<Scope> {
        let own = self.root(at);
        let root = self.module(own);
        if root.self_names.contains(name) {
            return Some(Scope::Module(own));
        }
        let key = self.extern_key(at, name);
        let is_known = !root.knows_externs || root.externs.contains_key(name);
        match key.as_str() {
            _ if is_known => self.crate_scope(&key),
            "std" | "core" | "alloc" => Some(Scope::Std(alloc::vec![key])),
            _ => None,
        }
    }

    /// The crate `key`.
    fn crate_scope(&self, key: &str) -> Option<Scope> {
        match self.crates.get(key) {
            Some(&root) => Some(Scope::Module(root)),
            None => matches!(key, "std" | "core" | "alloc")
                .then(|| Scope::Std(alloc::vec![String::from(key)])),
        }
    }
}

/// `panic` of `core`, which differs from that of `std` before 2021.
const CORE_PANIC: &str = "core_panic";

fn prelude_macro(name: &str, kind: MacroKind, of_core: bool) -> Option<MacroRef> {
    let found = match kind {
        MacroKind::Bang if name == "panic" && of_core => Some(CORE_PANIC),
        MacroKind::Bang => PRELUDE.iter().copied().find(|n| *n == name),
        _ => PRELUDE_ITEM_MACROS
            .iter()
            .find(|(n, _, k)| *n == name && *k == kind)
            .map(|(n, ..)| *n),
    };
    found.map(|n| MacroRef::Std(n, kind))
}

/// Whether the module `path` of the standard library has macros.
fn is_std_module(path: &[String]) -> bool {
    match path.get(1..) {
        Some([module]) => module == "prelude" || STD_MODULES.iter().any(|(m, _)| m == module),
        Some([module, edition]) => {
            module == "prelude" && (edition == "v1" || edition.starts_with("rust_"))
        }
        _ => false,
    }
}

/// The macro `name` of the standard library module `path`, whose first segment is the crate.
fn std_macro(path: &[String], name: &str, kind: MacroKind) -> Option<MacroRef> {
    let of_core = path[0] == "core";
    let module = match path.get(1..)? {
        [] => "",
        [first, ..] if first == "prelude" => return prelude_macro(name, kind, of_core),
        [module] => module.as_str(),
        _ => return None,
    };
    if kind != MacroKind::Bang {
        return PRELUDE_ITEM_MACROS
            .iter()
            .find(|(n, m, k)| *n == name && *m == module && *k == kind)
            .map(|(n, ..)| MacroRef::Std(n, kind));
    }
    let declared = STD_MODULES
        .iter()
        .find(|(m, _)| *m == module)
        .and_then(|(_, names)| names.iter().copied().find(|n| *n == name))
        .map(|n| MacroRef::Std(n, kind));
    declared.or_else(|| prelude_macro(name, kind, of_core).filter(|_| module.is_empty()))
}

#[cfg(test)]
mod tests {
    use crate::rust::lexer::lex_text;
    use alloc::rc::Rc;
    use alloc::string::String;
    use alloc::vec::Vec;

    use super::{MacroKind, MacroNames, MacroRef, ModId, ProcMacro, TextScope};
    use crate::rust::ast::{SpannedName, UseTree, Vis};
    use crate::rust::macros::{MacroDef, parse_macro_rules_body};
    use crate::rust::span::{Edition, Span};

    fn def(name: &str) -> Rc<MacroDef> {
        let rules = lex_text("() => {}", Edition::E2024).unwrap();
        let rules = &rules[..rules.len() - 1];
        let edition = Edition::default();
        let def = parse_macro_rules_body(String::from(name), rules, Span::DUMMY, edition);
        Rc::new(def.unwrap())
    }

    fn segs(path: &str) -> Vec<String> {
        path.split("::").map(String::from).collect()
    }

    /// The tree of `use path;`, `use path as name;`, or `use path::*;`.
    fn tree(path: &str) -> UseTree {
        let name = |text| SpannedName {
            text,
            span: Span::DUMMY,
        };
        let (path, alias) = match path.split_once(" as ") {
            Some((p, a)) => (p, Some(String::from(a))),
            None => (path, None),
        };
        let mut parts = segs(path);
        let last = parts.pop().unwrap();
        let mut t = match last.as_str() {
            "*" => UseTree::Glob,
            _ => UseTree::Name {
                name: name(last),
                alias,
            },
        };
        for prefix in parts.into_iter().rev() {
            t = UseTree::Path {
                prefix: name(prefix),
                rest: t.into(),
            };
        }
        t
    }

    fn found(names: &MacroNames, at: ModId, path: &str) -> Option<String> {
        found_as(names, at, path, MacroKind::Bang)
    }

    fn found_as(names: &MacroNames, at: ModId, path: &str, kind: MacroKind) -> Option<String> {
        let mac = names.resolve(at, &TextScope::default(), &segs(path), kind)?;
        Some(match mac {
            MacroRef::Rules(d) => d.name.clone(),
            MacroRef::Proc(p) => p.function.clone(),
            MacroRef::Std(n, _) => alloc::format!("std {n}"),
        })
    }

    #[test]
    fn a_later_definition_shadows_and_a_scope_keeps_what_it_saw() {
        let mut text = TextScope::default();
        text.define(def("a"));
        let before = text.clone();
        let place = text.reserve();
        let mut inner = text.clone();
        text.define(def("c"));
        assert!(text.get("a").is_some() && text.get("b").is_none());
        inner.define(def("b"));
        place.expanded(inner);
        assert!(text.get("b").is_some() && text.get("c").is_some());
        assert!(before.get("b").is_none());
    }

    #[test]
    fn a_long_textual_scope_drops_without_recursion() {
        let mut text = TextScope::default();
        let d = def("m");
        for _ in 0..200_000 {
            text.define(Rc::clone(&d));
        }
        drop(text);
    }

    #[test]
    fn a_macro_of_one_module_is_not_visible_in_another() {
        let mut names = MacroNames::default();
        let root = names.crate_root("a");
        let (m, n) = (names.child(root, "m"), names.child(root, "n"));
        names.declare(m, "vec", MacroRef::Rules(def("vec")), Vis::PubCrate);
        assert_eq!(found(&names, m, "vec").as_deref(), Some("vec"));
        assert_eq!(found(&names, n, "vec").as_deref(), Some("std vec"));
        assert_eq!(found(&names, n, "super::m::vec").as_deref(), Some("vec"));
        names.import(
            n,
            &tree("crate::m::vec as v"),
            Vis::PRIVATE,
            &TextScope::default(),
        );
        assert_eq!(found(&names, n, "v").as_deref(), Some("vec"));
        assert_eq!(found(&names, m, "v"), None);
    }

    #[test]
    fn globs_and_reexports_chain_across_crates_and_cycles_end() {
        let mut names = MacroNames::default();
        let lib = names.crate_root("lib__v1");
        let inner = names.child(lib, "inner");
        names.declare(inner, "emit", MacroRef::Rules(def("emit")), Vis::Pub);
        names.declare(
            inner,
            "hidden",
            MacroRef::Rules(def("hidden")),
            Vis::PRIVATE,
        );
        names.import(
            lib,
            &tree("self::inner::*"),
            Vis::Pub,
            &TextScope::default(),
        );
        names.import(inner, &tree("super::*"), Vis::Pub, &TextScope::default());
        let app = names.crate_root("app");
        names.add_extern(app, "lib", "lib__v1");
        assert_eq!(found(&names, app, "lib::emit").as_deref(), Some("emit"));
        assert_eq!(found(&names, app, "::lib::emit").as_deref(), Some("emit"));
        assert_eq!(found(&names, app, "lib::hidden"), None);
        assert_eq!(found(&names, app, "emit"), None);
        names.use_macros_of(app, "lib", None);
        let deep = names.child(app, "deep");
        assert_eq!(found(&names, deep, "emit").as_deref(), Some("emit"));
        assert_eq!(found(&names, app, "lib::absent"), None);
    }

    #[test]
    fn a_private_module_does_not_hide_the_crate_with_its_name() {
        let mut names = MacroNames::default();
        let lib = names.crate_root("same");
        names.child(lib, "same");
        names.export(lib, def("same"));
        let app = names.crate_root("app");
        names.import(
            app,
            &tree("same::same"),
            Vis::PRIVATE,
            &TextScope::default(),
        );
        assert_eq!(found(&names, app, "same").as_deref(), Some("same"));
        let open = names.child(lib, "open");
        names.declare(open, "m", MacroRef::Rules(def("m")), Vis::Pub);
        assert_eq!(found(&names, app, "same::open::m"), None);
        names.set_vis(open, Vis::Pub);
        assert_eq!(found(&names, app, "same::open::m").as_deref(), Some("m"));
    }

    #[test]
    fn a_glob_import_provides_the_modules_of_the_standard_library() {
        let mut names = MacroNames::default();
        let root = names.crate_root("a");
        let all = names.child(root, "all");
        names.import(all, &tree("core::*"), Vis::Pub, &TextScope::default());
        let of = found(&names, root, "all::ptr::addr_of");
        assert_eq!(of.as_deref(), Some("std addr_of"));
        assert_eq!(found(&names, root, "all::ptr::missing"), None);
        names.import(
            root,
            &tree("std::prelude::v1::*"),
            Vis::PRIVATE,
            &TextScope::default(),
        );
        let lib = names.crate_root("lib");
        names.export(lib, def("lib"));
        assert_eq!(found(&names, root, "lib::lib").as_deref(), Some("lib"));
    }

    #[test]
    fn a_macro_outside_the_prelude_needs_an_import() {
        let mut names = MacroNames::default();
        let root = names.crate_root("a");
        assert_eq!(found(&names, root, "ready"), None);
        assert_eq!(
            found(&names, root, "std::task::ready").as_deref(),
            Some("std ready")
        );
        assert_eq!(found(&names, root, "std::ready"), None);
        names.import(
            root,
            &tree("core::ptr"),
            Vis::PRIVATE,
            &TextScope::default(),
        );
        assert_eq!(
            found(&names, root, "ptr::addr_of").as_deref(),
            Some("std addr_of")
        );
        names.import(
            root,
            &tree("core::arch::*"),
            Vis::PRIVATE,
            &TextScope::default(),
        );
        assert_eq!(found(&names, root, "asm").as_deref(), Some("std asm"));
    }

    #[test]
    fn an_import_names_a_textual_macro_and_a_block_shadows_its_module() {
        let mut names = MacroNames::default();
        let root = names.crate_root("a");
        let m = names.child(root, "m");
        let mut text = TextScope::default();
        text.define(def("local"));
        names.import(m, &tree("local as shared"), Vis::PubCrate, &text);
        assert_eq!(found(&names, root, "m::shared").as_deref(), Some("local"));
        names.import(
            root,
            &tree("m::shared as pick"),
            Vis::PRIVATE,
            &TextScope::default(),
        );
        let block = names.block(root);
        names.import(block, &tree("std::pin::pin as pick"), Vis::PRIVATE, &text);
        assert_eq!(found(&names, root, "pick").as_deref(), Some("local"));
        assert_eq!(found(&names, block, "pick").as_deref(), Some("std pin"));
        assert_eq!(found(&names, block, "m::shared").as_deref(), Some("local"));
        assert_eq!(
            found(&names, block, "self::m::shared").as_deref(),
            Some("local")
        );
    }

    #[test]
    fn a_lookup_passes_over_macros_of_other_kinds() {
        let mut names = MacroNames::default();
        let pm = names.crate_root("pm");
        let proc = |function: &str, kind| {
            MacroRef::Proc(Rc::new(ProcMacro {
                krate: String::from("pm"),
                edition: Edition::default(),
                function: String::from(function),
                kind,
                helpers: Vec::new(),
            }))
        };
        names.declare(
            pm,
            "Debug",
            proc("derive_debug", MacroKind::Derive),
            Vis::Pub,
        );
        names.declare(pm, "vec", proc("attr_vec", MacroKind::Attr), Vis::Pub);
        let app = names.crate_root("app");
        let find = |names: &MacroNames, path, kind| found_as(names, app, path, kind);
        assert_eq!(
            find(&names, "Debug", MacroKind::Derive).as_deref(),
            Some("std Debug")
        );
        assert_eq!(
            find(&names, "std::fmt::Debug", MacroKind::Derive).as_deref(),
            Some("std Debug")
        );
        names.import(app, &tree("pm::*"), Vis::PRIVATE, &TextScope::default());
        assert_eq!(
            find(&names, "Debug", MacroKind::Derive).as_deref(),
            Some("derive_debug")
        );
        assert_eq!(
            find(&names, "vec", MacroKind::Attr).as_deref(),
            Some("attr_vec")
        );
        assert_eq!(
            find(&names, "vec", MacroKind::Bang).as_deref(),
            Some("std vec")
        );
        assert_eq!(find(&names, "Debug", MacroKind::Bang), None);
    }

    #[test]
    fn a_path_of_the_2015_edition_starts_at_the_crate_root() {
        let mut names = MacroNames::default();
        let root = names.crate_root("a");
        let (m, n) = (names.child(root, "m"), names.child(root, "n"));
        names.declare(m, "x", MacroRef::Rules(def("x")), Vis::PubCrate);
        let path = alloc::format!("{}::m::x", crate::rust::names::ROOT);
        assert_eq!(found(&names, n, &path).as_deref(), Some("x"));
        assert!(found(&names, n, "::m::x").is_none());
        assert!(found(&names, n, "m::x").is_none());
    }
}
