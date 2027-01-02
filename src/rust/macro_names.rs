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

use super::ast::{Attr, Binds, Decl, SpannedName, UsePath, UseTree, Vis};
use super::attr::{Meta, MetaItem};
use super::builtin_attrs::{self, Builtin};
use super::cursor::Cursor;
use super::diag::RustError;
use super::expansions::{ExpansionId, Expansions};
use super::hygiene::{Context, Contexts, MacroId};
use super::lexer::lex_text;
use super::macros::{MacroDef, RuleKind, parse_macro_items};
use super::names;
use super::span::{Edition, SourceMap, Span};
use super::token::{Delim, Token, TokenKind};

/// Whether `name` is a macro that is in scope without an import.
pub fn is_in_prelude(name: &str) -> bool {
    PRELUDE.contains(&name) || LANGUAGE.contains(&name)
}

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

/// Those that are in scope without the preludes, too.
const LANGUAGE: &[&str] = &[
    "assert",
    "cfg",
    "cfg_select",
    "column",
    "compile_error",
    "concat",
    "concat_bytes",
    "env",
    "file",
    "format_args",
    "include",
    "include_bytes",
    "include_str",
    "line",
    "module_path",
    "option_env",
    "panic",
    "stringify",
    "unreachable",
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
    ("alloc_error_handler", "", MacroKind::Attr),
    ("bench", "", MacroKind::Attr),
    ("cfg_accessible", "", MacroKind::Attr),
    ("cfg_eval", "", MacroKind::Attr),
    ("define_opaque", "", MacroKind::Attr),
    ("derive", "", MacroKind::Attr),
    ("derive_const", "", MacroKind::Attr),
    ("global_allocator", "", MacroKind::Attr),
    ("test", "", MacroKind::Attr),
    ("test_case", "", MacroKind::Attr),
];

/// The derive macro `name` of the standard prelude.
pub fn std_derive(name: &str) -> Option<&'static str> {
    let mut all = PRELUDE_ITEM_MACROS.iter();
    let found = all.find(|(known, _, kind)| *known == name && *kind == MacroKind::Derive);
    found.map(|(known, ..)| *known)
}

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
            "is_loongarch_feature_detected",
            "is_riscv_feature_detected",
            "is_s390x_feature_detected",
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

impl MacroKind {
    /// The kind of macro of which `attr` marks the function.
    pub fn of_function(attr: &Attr) -> Option<Self> {
        Self::by_path(&attr.path)
    }

    fn by_path(path: &[String]) -> Option<Self> {
        match path.last()?.as_str() {
            "proc_macro" => Some(Self::Bang),
            "proc_macro_attribute" => Some(Self::Attr),
            "proc_macro_derive" => Some(Self::Derive),
            _ => None,
        }
    }
}

/// Whether `text` is the root file of a procedural macro crate. Only there an attribute can make a
/// macro of a function (Reference, `macro.proc`), also by a `cfg_attr` or in what a macro of the
/// crate makes; such a crate exports no `macro_rules!`. This decides no `cfg`: those of a macro
/// crate are about the host, those of others about the target.
pub fn is_macro_crate(text: &str, edition: Edition) -> bool {
    let has_sign = text.contains("proc_macro") || text.contains("proc-macro");
    let Some(tokens) = has_sign.then(|| lex_text(text, edition).ok()).flatten() else {
        return false;
    };
    let mut cursor = Cursor::over(&tokens);
    let mut is_exported = false;
    while !cursor.is_at_end() {
        if let Some(meta) = eat_attribute(&mut cursor) {
            if makes_macro(&meta) {
                return true;
            }
            is_exported |= meta.path == ["macro_export"];
            continue;
        }
        let is_rules =
            matches!(&cursor.cur().kind, TokenKind::Ident(name) if name == "macro_rules");
        if is_rules && cursor.peek(1).kind == TokenKind::Bang {
            // The name follows, and then the rules.
            cursor.skip(3);
            let start = cursor.mark();
            cursor.skip_tree();
            if !is_exported && has_macro_function(&cursor.since(start)) {
                return true;
            }
        } else {
            cursor.skip_tree();
        }
        is_exported = false;
    }
    false
}

/// Moves past an attribute, if one starts here.
fn eat_attribute(cursor: &mut Cursor<'_>) -> Option<Meta> {
    let start = cursor.mark();
    if cursor.eat_first(&TokenKind::Pound) {
        cursor.eat_first(&TokenKind::Bang);
        let attr = cursor.eat_group(Delim::Bracket);
        let item = attr.map(|attr| MetaItem::parse(&mut Cursor::over(attr)));
        if let Some(Ok(MetaItem::Path(meta))) = item {
            return Some(meta);
        }
    }
    cursor.reset(start);
    None
}

/// Whether the rules of a macro have a function with an attribute that makes it a macro.
fn has_macro_function(rules: &[Token]) -> bool {
    let is_start = |i: &usize| rules[*i].kind == TokenKind::Pound;
    let attributes = (0..rules.len()).filter(is_start);
    let mut found = attributes.filter_map(|i| eat_attribute(&mut Cursor::over(&rules[i..])));
    found.any(|meta| makes_macro(&meta))
}

/// Whether the attribute makes a macro of a function, or states the type of a macro crate. In a
/// `cfg_attr` the predicate comes first.
fn makes_macro(meta: &Meta) -> bool {
    if meta.path == ["cfg_attr"] {
        let items = meta.args.items().unwrap_or_default();
        return items.iter().skip(1).any(|item| match item {
            MetaItem::Path(meta) => makes_macro(meta),
            MetaItem::Literal(..) => false,
        });
    }
    let is_type = meta.path == ["crate_type"] && meta.args.text() == Some("proc-macro");
    is_type || MacroKind::by_path(&meta.path).is_some()
}

#[derive(Debug, Clone)]
pub enum MacroRef {
    /// Declared by `macro_rules!` or `macro`.
    Rules(Rc<MacroDef>),
    /// A macro of a procedural macro crate.
    Proc(Rc<ProcMacro>),
    /// A macro of the standard library, which the compiler implements.
    Std(&'static str, MacroKind),
    /// An attribute of the language, which is no macro.
    Builtin(&'static Builtin),
}

impl MacroRef {
    /// The unstable features that its expansions can use where the crate has not turned them on.
    pub fn allowed(&self) -> &[String] {
        match self {
            MacroRef::Rules(def) => &def.allowed,
            MacroRef::Proc(mac) => &mac.allowed,
            MacroRef::Std(..) | MacroRef::Builtin(_) => &[],
        }
    }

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
            MacroRef::Builtin(_) => kind == MacroKind::Attr,
        }
    }

    /// Whether both are one macro. The scan and the parse of a crate each have a definition of
    /// it.
    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (MacroRef::Rules(a), MacroRef::Rules(b)) => {
                (a.span, a.within, &a.name) == (b.span, b.within, &b.name)
            }
            (MacroRef::Proc(a), MacroRef::Proc(b)) => a == b,
            (MacroRef::Std(a, _), MacroRef::Std(b, _)) => a == b,
            (MacroRef::Builtin(a), MacroRef::Builtin(b)) => a.name == b.name,
            _ => false,
        }
    }

    /// Whether it is one of the two `panic` of the library.
    fn is_panic(&self) -> bool {
        matches!(self, MacroRef::Std("panic" | CORE_PANIC, _))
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
    /// The unstable features that its expansions can use.
    pub allowed: Vec<String>,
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
    /// A definition in this module.
    Def(Rc<MacroDef>, ModId),
    /// The scope after a macro invocation, known once it is expanded.
    Expansion(RefCell<Option<TextScope>>),
    Local(Local),
    /// The place of a `macro` item. Its name is not looked up here.
    Site(MacroId),
    /// The start of an item, which does not see the locals around it.
    Item,
    /// A generic parameter. Items in the one that has it see it, too.
    Param(String),
    /// The start of a module, which does not see the parameters around it.
    Module,
}

impl TextEntry {
    /// The macro that is defined here.
    fn definition(&self) -> Option<MacroId> {
        match self {
            Self::Def(def, _) => Some(def.id),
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
            *scope.borrow_mut() = Some(after.settled());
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

    pub fn define(&mut self, def: Rc<MacroDef>, module: ModId) {
        self.push(TextEntry::Def(def, module));
    }

    /// The scope without the invocations at its end that are expanded. A search does not go
    /// through all of those that define nothing then.
    fn settled(mut self) -> Self {
        while let Some(TextEntry::Expansion(after)) = self.0.as_ref().map(|link| &link.entry) {
            let Some(after) = after.borrow().clone() else {
                break;
            };
            self = after;
        }
        self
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
            TextEntry::Def(def, _) => (def.name == name).then_some(false),
            TextEntry::Expansion(_) => Some(true),
            _ => None,
        });
        found.next().unwrap_or(false)
    }

    /// Whether a macro `name` is in scope.
    pub fn has(&self, name: &str) -> bool {
        self.definitions(name).next().is_some()
    }

    /// The macros `name`, the latest first, with the modules of their definitions.
    pub(super) fn definitions(&self, name: &str) -> impl Iterator<Item = (Rc<MacroDef>, ModId)> {
        self.links().filter_map(move |link| match &link.entry {
            TextEntry::Def(def, module) if def.name == name => Some((Rc::clone(def), *module)),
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

    pub fn add_param(&mut self, name: &str) {
        self.push(TextEntry::Param(name.into()));
    }

    /// Whether a type or const parameter with this name is in scope.
    pub fn has_param(&self, name: &str) -> bool {
        let links = self.links();
        let mut links = links.take_while(|link| !matches!(link.entry, TextEntry::Module));
        links.any(|link| matches!(&link.entry, TextEntry::Param(param) if param == name))
    }

    pub fn enter_module(&mut self) {
        self.push(TextEntry::Module);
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

impl ModId {
    /// The root of the crate to compile.
    pub const OWN: Self = Self(0);

    /// The number of it from `first` on.
    pub(super) fn after(self, first: Self) -> u32 {
        self.0 - first.0
    }

    pub(super) fn nth_after(self, n: u32) -> Self {
        Self(self.0 + n)
    }
}

/// What is wrong with the import of a macro.
#[derive(Debug, Clone, Copy, Default)]
pub struct MacroImport {
    /// The name can mean several ones.
    pub is_unclear: bool,
    /// The module has another macro with the name.
    pub is_repeated: bool,
    /// It would make the macro more visible than it is.
    pub is_wider: bool,
}

/// The imports that name a macro, by their places and the last names of their paths.
#[derive(Debug, Clone, Default)]
pub struct MacroImports {
    pub(super) known: BTreeMap<(Span, String), MacroImport>,
    /// The places of the names in `#[macro_use(..)]` that name none, in the crate to compile.
    pub missing: Vec<Span>,
}

impl MacroImports {
    fn key(path: &UsePath) -> (Span, String) {
        let last = path.names().len() - 1;
        (path.place(last), path.names()[last].clone())
    }

    pub fn get(&self, path: &UsePath) -> Option<&MacroImport> {
        self.known.get(&Self::key(path))
    }

    pub fn extend(&mut self, other: Self) {
        self.known.extend(other.known);
        self.missing.extend(other.missing);
    }

    /// Those at the positions for which `is_there` holds.
    pub(super) fn part(&self, is_there: impl Fn(u32) -> bool) -> Self {
        let known = self.known.iter();
        let known = known.filter(|((span, _), _)| is_there(span.start()));
        Self {
            known: known.map(|(key, import)| (key.clone(), *import)).collect(),
            missing: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Import {
    pub path: UsePath,
    pub binds: Binds,
    pub decl: Decl,
    pub text: TextScope,
}

impl Import {
    fn is_named(&self, name: &str) -> bool {
        matches!(&self.binds, Binds::Name(n) if n == name)
    }
}

#[derive(Debug, Default)]
pub(super) struct Module {
    pub parent: Option<ModId>,
    pub name: String,
    pub decl: Decl,
    /// Whether this is the scope of a block, whose names shadow those around it.
    pub is_block: bool,
    pub children: BTreeMap<String, ModId>,
    /// The names of the other items that are declared here, which are no macros.
    pub items: BTreeSet<String>,
    pub macros: BTreeMap<String, Vec<(MacroRef, Decl)>>,
    pub imports: Vec<Import>,
    /// For a crate root: `#[macro_use]` crates, each with the names it lists, if any.
    pub macro_use: Vec<(Vec<String>, Option<Vec<SpannedName>>)>,
    /// For a crate root: names of other crates that differ from their keys in `crates`.
    pub externs: BTreeMap<String, String>,
    /// For a crate root: whether `externs` has all names of other crates.
    pub knows_externs: bool,
    /// For a crate root: the names of the crate in itself, by `extern crate self as name;`.
    pub self_names: BTreeSet<String>,
    /// For a crate root: whether the crate is the standard library.
    pub is_std: bool,
    /// For a crate root: whether the crate has `core` in place of `std`.
    pub is_no_std: bool,
    /// Whether the crates and the macros of the preludes are not in scope here and in the modules
    /// inside, except for some of the language (Reference, `names.preludes.no_implicit_prelude`).
    pub has_no_prelude: bool,
}

/// What precedes the last segment of a path.
#[derive(Debug, Clone)]
enum Scope {
    Module(ModId),
    /// A module of the standard library, by its path.
    Std(Vec<String>),
}

impl Scope {
    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Scope::Module(a), Scope::Module(b)) => a == b,
            (Scope::Std(a), Scope::Std(b)) => a[1..] == b[1..],
            _ => false,
        }
    }
}

/// How a name gets into a scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Via {
    /// A `macro_rules!` item.
    Text,
    /// An item, or an import by the name.
    Name,
    Glob,
}

/// Something that a name can mean.
struct Candidate<T> {
    to: T,
    via: Via,
    /// The module in which the name can be used, if it is not everywhere.
    limit: Option<ModId>,
    /// The module or block whose name it is, if it is not one of a prelude.
    scope: Option<ModId>,
    /// The expansion that gives it the name there.
    within: ExpansionId,
}

impl<T> Candidate<T> {
    /// A name that no module declares.
    fn outside(to: T) -> Self {
        Self {
            to,
            via: Via::Name,
            limit: None,
            scope: None,
            within: ExpansionId::default(),
        }
    }
}

/// Takes each meaning of a name in turn, until it gives a result.
type Visitor<'f, T, R> = &'f mut dyn FnMut(Candidate<T>) -> Option<R>;

/// The state of one lookup: the kind wanted, and which names have been looked for as macros and
/// as modules, each with the module that has it and the one that uses it. What a module turned
/// out to be is none for a name that is looked for further up, so that import cycles end.
struct Search {
    kind: MacroKind,
    macros: Vec<(ModId, ModId, String)>,
    modules: Vec<(ModId, ModId, String, Option<Scope>)>,
}

impl Search {
    fn new(kind: MacroKind) -> Self {
        Self {
            kind,
            macros: Vec::new(),
            modules: Vec::new(),
        }
    }

    /// Notes that the macro `name` of `m` is looked for in `from`. Returns whether that is new.
    fn visit(&mut self, m: ModId, from: ModId, name: &str) -> bool {
        let is_known = |x: &(ModId, ModId, String)| (x.0, x.1, &*x.2) == (m, from, name);
        let is_new = !self.macros.iter().any(is_known);
        if is_new {
            self.macros.push((m, from, String::from(name)));
        }
        is_new
    }
}

/// The modules of the loaded crates with the macros each declares or imports.
#[derive(Debug)]
pub struct MacroNames {
    /// The first one is the root of the crate to compile.
    modules: Vec<Module>,
    /// The roots of the other crates, and names that others have for the crate to compile.
    crates: BTreeMap<String, ModId>,
    /// The macros of the standard library that are defined by rules.
    std_rules: BTreeMap<String, Rc<MacroDef>>,
    /// The built-in attributes whose names something else has somewhere.
    shadowed: BTreeSet<&'static str>,
    /// Whether options tell which crates know which others.
    pub has_crate_names: bool,
    /// The macros of a crate have tokens with contexts, so all crates share the table.
    pub contexts: Rc<RefCell<Contexts>>,
}

impl Default for MacroNames {
    fn default() -> Self {
        Self {
            modules: alloc::vec![Module::default()],
            crates: BTreeMap::new(),
            std_rules: BTreeMap::new(),
            shadowed: BTreeSet::new(),
            has_crate_names: false,
            contexts: Rc::default(),
        }
    }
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

    fn note_shadowed(&mut self, name: &str) {
        let builtin = builtin_attrs::find(name);
        self.shadowed.extend(builtin.map(|b| b.name));
    }

    /// Whether the name of a built-in attribute can also mean something else.
    pub fn is_shadowed(&self, name: &str) -> bool {
        self.shadowed.contains(name)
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

    /// The next module that is added.
    pub(super) fn next_module(&self) -> ModId {
        ModId(self.modules.len() as u32)
    }

    pub(super) fn modules_since(&self, first: ModId) -> &[Module] {
        &self.modules[first.0 as usize..]
    }

    /// Adds the crate `key` with these modules, of which the first one is its root.
    pub(super) fn add_crate(&mut self, key: &str, modules: Vec<Module>) {
        self.crates.insert(String::from(key), self.next_module());
        for module in &modules {
            for name in module.macros.keys() {
                self.note_shadowed(name);
            }
            for import in &module.imports {
                if let Binds::Name(name) = &import.binds {
                    self.note_shadowed(name);
                }
            }
        }
        self.modules.extend(modules);
    }

    /// Removes the modules from `first` on, and the crates that they belong to.
    pub(super) fn forget_since(&mut self, first: ModId) {
        self.modules.truncate(first.0 as usize);
        self.crates.retain(|_, root| *root < first);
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

    /// Makes `name` a name of the crate to compile.
    pub fn name_own_crate(&mut self, name: &str) {
        let name = String::from(name);
        self.crates.entry(name).or_insert(ModId::OWN);
    }

    /// The procedural macros that the crate `key` declares, each with its name for invocations.
    pub fn proc_macros(&self, key: &str) -> Vec<(String, ProcMacro)> {
        let Some(&root) = self.crates.get(key) else {
            return Vec::new();
        };
        let declared = self.module(root).macros.iter();
        let declared = declared.flat_map(|(name, all)| all.iter().map(move |(mac, _)| (name, mac)));
        let procs = declared.filter_map(|(name, mac)| match mac {
            MacroRef::Proc(mac) => Some((name.clone(), ProcMacro::clone(mac))),
            _ => None,
        });
        procs.collect()
    }

    /// Declares the procedural macros of the crate `key`, as `proc_macros` gives them.
    pub fn add_proc_macros(&mut self, key: &str, macros: &[(String, ProcMacro)]) {
        let root = self.crate_root(key);
        for (name, mac) in macros {
            let decl = Decl {
                vis: Vis::Pub,
                ..Decl::default()
            };
            self.declare(root, name, MacroRef::Proc(Rc::new(mac.clone())), decl);
        }
    }

    /// The crate of `m` knows no other crates than those added so far and to come.
    pub fn close_externs(&mut self, m: ModId) {
        let root = self.root(m);
        self.module_mut(root).knows_externs = true;
    }

    /// Makes the crate `key` available as `name` in the crate of `m`.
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

    pub fn set_decl(&mut self, m: ModId, decl: Decl) {
        self.module_mut(m).decl = decl;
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

    /// Declares a macro that `use` and paths can name. Returns whether the module has another one
    /// that is written with this name.
    pub fn declare(&mut self, m: ModId, name: &str, mac: MacroRef, decl: Decl) -> bool {
        self.note_shadowed(name);
        let named = self
            .module_mut(m)
            .macros
            .entry(String::from(name))
            .or_default();
        // The scan of a block can come twice to the same definition.
        let is_repeated = named.iter().any(|(old, _)| match (old, &mac) {
            (MacroRef::Rules(old), MacroRef::Rules(mac)) => old.span != mac.span,
            // Two functions with one name are an error of their own.
            (MacroRef::Proc(old), MacroRef::Proc(mac)) => old.function != mac.function,
            _ => false,
        });
        let kinds = [MacroKind::Bang, MacroKind::Attr, MacroKind::Derive];
        named.retain(|(old, _)| !kinds.iter().any(|&k| old.is(k) && mac.is(k)));
        named.push((mac, decl));
        is_repeated
    }

    /// Declares a `#[macro_export]` macro, which belongs to the crate root.
    pub fn export(&mut self, m: ModId, def: Rc<MacroDef>) -> bool {
        let (root, name) = (self.root(m), def.name.clone());
        let (vis, within) = (Vis::Pub, def.within);
        self.declare(root, &name, MacroRef::Rules(def), Decl { vis, within })
    }

    pub fn is_block(&self, m: ModId) -> bool {
        self.module(m).is_block
    }

    /// Records a `use` declaration; `text` is the textual scope at it.
    pub fn import(&mut self, m: ModId, tree: &UseTree, decl: Decl, text: &TextScope) {
        for (path, binds) in tree.imports() {
            let text = match path.names().len() {
                _ if binds == Binds::Nothing => continue,
                1 => text.clone(),
                _ => TextScope::default(),
            };
            if let Binds::Name(name) = &binds {
                self.note_shadowed(name);
            }
            self.module_mut(m).imports.push(Import {
                path,
                binds,
                decl,
                text,
            });
        }
    }

    pub fn set_no_prelude(&mut self, m: ModId) {
        self.module_mut(m).has_no_prelude = true;
    }

    /// Whether `name` is a module in scope in `m`.
    pub fn has_module(&self, m: ModId, name: &str) -> bool {
        let search = &mut Search::new(MacroKind::Attr);
        self.lexical_child(m, name, search).is_some()
    }

    /// Whether the preludes are in scope in `m`.
    pub fn has_prelude(&self, m: ModId) -> bool {
        let mut around = core::iter::successors(Some(m), |&m| self.module(m).parent);
        !around.any(|m| self.module(m).has_no_prelude)
    }

    /// Records that the crate `root` has `core` in place of `std`.
    pub fn set_no_std(&mut self, root: ModId) {
        self.module_mut(root).is_no_std = true;
    }

    /// Records `extern crate name as alias;`.
    pub fn extern_crate(&mut self, m: ModId, name: &str, alias: Option<&str>, decl: Decl) {
        let path = SpannedName {
            text: match name {
                "self" => String::from("crate"),
                _ => names::crate_root(&self.extern_key(m, name)),
            },
            span: Span::DUMMY,
        };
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
            path: UsePath::new([path]),
            binds: Binds::Name(String::from(local)),
            decl,
            text: TextScope::default(),
        });
    }

    /// Records `#[macro_use(names)] extern crate name;`; no `names` stands for all.
    pub fn use_macros_of(&mut self, m: ModId, name: &str, names: Option<Vec<SpannedName>>) {
        let (root, path) = (self.root(m), names::crate_root(&self.extern_key(m, name)));
        self.module_mut(root)
            .macro_use
            .push((alloc::vec![path], names));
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

    /// The module in which a name of `owner` with the visibility `vis` can be used, if it is not
    /// everywhere.
    fn limit(&self, vis: Vis, owner: ModId) -> Option<ModId> {
        match vis {
            Vis::Pub => None,
            Vis::PubCrate => Some(self.root(owner)),
            Vis::Above(levels) => Some((0..levels).fold(self.enclosing(owner), |m, _| {
                self.module(m).parent.map_or(m, |p| self.enclosing(p))
            })),
        }
    }

    fn is_visible(&self, vis: Vis, owner: ModId, from: ModId) -> bool {
        let limit = self.limit(vis, owner);
        limit.is_none_or(|limit| self.is_in(from, limit))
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
    pub fn macro_imports(&self, expansions: &Expansions) -> MacroImports {
        self.macro_imports_since(ModId::OWN, expansions)
    }

    /// Those in the crate to compile and in the modules from `first` on.
    pub(super) fn macro_imports_since(
        &self,
        first: ModId,
        expansions: &Expansions,
    ) -> MacroImports {
        let kinds = [MacroKind::Bang, MacroKind::Attr, MacroKind::Derive];
        let mut found = MacroImports::default();
        let since = (first.0..).take(self.modules.len() - first.0 as usize);
        let own_root = Some(ModId::OWN).filter(|root| *root < first);
        for m in own_root.into_iter().chain(since.map(ModId)) {
            let module = self.module(m);
            let mut taken: BTreeSet<&str> = module.macros.keys().map(|name| &**name).collect();
            for i in module.imports.iter().filter(|i| i.binds != Binds::Glob) {
                let (place, path) = ((m, &i.text), i.path.names());
                let macros = kinds.iter().filter_map(|&kind| {
                    let mac = self.find(place, path, &mut Search::new(kind))?;
                    Some((mac, kind))
                });
                let mut import: Option<MacroImport> = None;
                for (mac, kind) in macros {
                    let expansion = (expansions, i.decl.within);
                    let own = self.limit(i.decl.vis, m);
                    let is_wider = mac
                        .limit
                        .is_some_and(|limit| own.is_none_or(|own| !self.is_in(own, limit)));
                    let import = import.get_or_insert_default();
                    import.is_wider |= is_wider;
                    import.is_unclear |=
                        path.len() == 1 && self.is_ambiguous(place, path, kind, expansion);
                }
                if let Some(mut import) = import {
                    if let Binds::Name(name) = &i.binds {
                        import.is_repeated = !taken.insert(name);
                    }
                    found.known.insert(MacroImports::key(&i.path), import);
                }
            }
        }
        let root = ModId::OWN;
        for (path, names) in &self.module(root).macro_use {
            let is_missing = |name: &&SpannedName| {
                let mut path = path.clone();
                path.push(name.text.clone());
                let text = &TextScope::default();
                let finds = |&k: &MacroKind| self.resolve(root, text, &path, k).is_some();
                !kinds.iter().any(finds)
            };
            let names = names.iter().flatten().filter(is_missing);
            found.missing.extend(names.map(|name| name.span));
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
        self.find((at, text), path, search).map(|c| c.to)
    }

    fn find(
        &self,
        (at, text): (ModId, &TextScope),
        path: &[String],
        search: &mut Search,
    ) -> Option<Candidate<MacroRef>> {
        let (name, prefix) = path.split_last()?;
        if prefix.is_empty() {
            return self.each_macro((at, text), name, search, &mut Some);
        }
        match self.scope(at, prefix, search)? {
            Scope::Module(m) => self.macros_in(m, name, at, search, &mut Some),
            Scope::Std(path) => std_macro(&path, name, search.kind).map(Candidate::outside),
        }
    }

    /// The module `at` and, if it is a block, the scopes around it up to the module.
    fn scopes_from(&self, at: ModId) -> impl Iterator<Item = ModId> {
        core::iter::successors(Some(at), |&m| {
            let module = self.module(m);
            module.parent.filter(|_| module.is_block)
        })
    }

    /// Gives `f` the macros that `name` alone can mean at `at`, where `text` is the textual
    /// scope, in the order of Reference, `names.resolution.expansion.macros.visitation-order`.
    fn each_macro<R>(
        &self,
        (at, text): (ModId, &TextScope),
        name: &str,
        search: &mut Search,
        f: Visitor<'_, MacroRef, R>,
    ) -> Option<R> {
        for (def, module) in text.definitions(name) {
            let (within, is_exported) = (def.within, def.is_exported);
            let c = Candidate {
                to: MacroRef::Rules(def),
                via: Via::Text,
                limit: (!is_exported).then(|| self.root(module)),
                scope: Some(module),
                within,
            };
            if c.to.is(search.kind)
                && let found @ Some(_) = f(c)
            {
                return found;
            }
        }
        for m in self.scopes_from(at) {
            let found = self.macros_in(m, name, at, search, f);
            if found.is_some() {
                return found;
            }
        }
        let of_core = self.module(self.root(at)).is_no_std;
        let known = prelude_macro(name, search.kind, of_core).map(Candidate::outside);
        // Reference, `names.preludes.lang`
        let builtin = builtin_attrs::find(name).filter(|_| search.kind == MacroKind::Attr);
        let known = known.or_else(|| Some(Candidate::outside(MacroRef::Builtin(builtin?))));
        if !self.has_prelude(at) {
            let is_kept = search.kind != MacroKind::Bang || LANGUAGE.contains(&name);
            return known.filter(|_| is_kept).and_then(f);
        }
        let root = self.root(at);
        for (path, names) in &self.module(root).macro_use {
            let listed = names
                .as_ref()
                .is_none_or(|ns| ns.iter().any(|n| n.text == name));
            if listed
                && let Some(Scope::Module(m)) = self.scope(root, path, search)
                && let Some(mac) = self.macro_in(m, name, root, search)
                && let found @ Some(_) = f(Candidate::outside(mac))
            {
                return found;
            }
        }
        known.and_then(f)
    }

    /// The macro `name` of module `m`, seen from `from`.
    fn macro_in(&self, m: ModId, name: &str, from: ModId, search: &mut Search) -> Option<MacroRef> {
        self.macros_in(m, name, from, search, &mut |c| Some(c.to))
    }

    /// Gives `f` the macros that `name` can mean in module `m`, seen from `from`: one that is
    /// declared or imported by its name, then those of globs.
    fn macros_in<R>(
        &self,
        m: ModId,
        name: &str,
        from: ModId,
        search: &mut Search,
        f: Visitor<'_, MacroRef, R>,
    ) -> Option<R> {
        if !search.visit(m, from, name) {
            return None;
        }
        let module = self.module(m);
        let mut give = |to, via, decl: Decl| {
            f(Candidate {
                to,
                via,
                limit: self.limit(decl.vis, m),
                scope: Some(m),
                within: decl.within,
            })
        };
        for (mac, decl) in module.macros.get(name).into_iter().flatten() {
            if mac.is(search.kind)
                && self.is_visible(decl.vis, m, from)
                && let found @ Some(_) = give(mac.clone(), Via::Name, *decl)
            {
                return found;
            }
        }
        let usable = |i: &&Import| self.is_visible(i.decl.vis, m, from);
        for import in module.imports.iter().filter(usable) {
            if import.is_named(name)
                && let Some(mac) = self.lookup(m, &import.text, import.path.names(), search)
                && let found @ Some(_) = give(mac, Via::Name, import.decl)
            {
                return found;
            }
        }
        for import in module.imports.iter().filter(usable) {
            if import.binds != Binds::Glob {
                continue;
            }
            let mac = match self.scope(m, import.path.names(), search) {
                Some(Scope::Module(target)) => self.macro_in(target, name, m, search),
                Some(Scope::Std(path)) => std_macro(&path, name, search.kind),
                None => None,
            };
            if let Some(mac) = mac
                && let found @ Some(_) = give(mac, Via::Glob, import.decl)
            {
                return found;
            }
        }
        if !self.module(self.root(m)).is_std {
            return None;
        }
        let mut path = self.path(m);
        path.insert(0, String::from("std"));
        let mac = std_macro(&path, name, search.kind)?;
        let (vis, within) = (Vis::Pub, ExpansionId::default());
        give(mac, Via::Name, Decl { vis, within })
    }

    /// Whether an invocation in the expansion `within` can mean several macros or modules with
    /// the first name of `path`. The other arguments are those of [`Self::resolve`].
    pub fn is_ambiguous(
        &self,
        (at, text): (ModId, &TextScope),
        path: &[String],
        kind: MacroKind,
        (expansions, within): (&Expansions, ExpansionId),
    ) -> bool {
        let search = &mut Search::new(kind);
        let hides = |declared, other| expansions.hides(declared, other, within);
        if let [name] = path {
            let mut found = Vec::new();
            self.each_macro((at, text), name, search, &mut |c| {
                found.push(c);
                None::<()>
            });
            // Nothing else can have the name of a built-in attribute (Reference,
            // `names.resolution.expansion.macros.ambiguity.built-in-attr`).
            let is_builtin = |c: &Candidate<MacroRef>| matches!(c.to, MacroRef::Builtin(_));
            if !found.first().is_some_and(is_builtin) && found.iter().any(is_builtin) {
                return true;
            }
            // A glob import can provide the other one of the library's two `panic` (Reference,
            // `names.resolution.expansion.imports.ambiguity.panic-hack`).
            let is_from_glob = found
                .first()
                .is_some_and(|c| c.via == Via::Glob && c.to.is_panic());
            found.retain(|c| !(is_from_glob && c.scope.is_none() && c.to.is_panic()));
            return self.is_unclear(&found, MacroRef::is_same, &hides);
        }
        let mut found = Vec::new();
        let add = &mut |c| {
            found.push(c);
            None::<()>
        };
        let (name, scopes) = match path {
            [root, name, ..] if root == names::ROOT => (name, alloc::vec![self.root(at)]),
            [name, ..] if !names::is_path_root(name) => (name, self.scopes_from(at).collect()),
            _ => return false,
        };
        for m in scopes {
            self.scopes_in(m, name, at, search, add);
        }
        let external = match path[0] == names::ROOT {
            true => self.krate(at, name),
            false => self.extern_prelude(at, name),
        };
        let root = self.module(self.root(at));
        let is_told = !self.has_crate_names
            || matches!(&**name, "std" | "core")
            || root.externs.contains_key(name);
        let external = external.filter(|_| is_told);
        external.map(Candidate::outside).and_then(add);
        self.is_unclear(&found, Scope::is_same, &hides)
    }

    /// Whether the first of `found`, the meanings of a name, does not hide the others
    /// (Reference, `names.resolution.expansion.imports.ambiguity`). `hides` tells it of the
    /// names in two expansions.
    fn is_unclear<T>(
        &self,
        found: &[Candidate<T>],
        is_same: fn(&T, &T) -> bool,
        hides: &dyn Fn(ExpansionId, ExpansionId) -> bool,
    ) -> bool {
        let Some((first, others)) = found.split_first() else {
            return false;
        };
        let is_from_outside = |c: &Candidate<T>| {
            let is_text = first.via == Via::Text && c.via != Via::Text;
            matches!((first.scope, c.scope), (Some(outer), Some(m)) if is_text
                && m != outer && self.is_in(m, outer))
        };
        let mut others = others.iter().filter(|c| !is_same(&c.to, &first.to));
        others
            .any(|c| first.via == Via::Glob || !hides(first.within, c.within) || is_from_outside(c))
    }

    /// Whether `m` is `outer` or in it.
    fn is_in(&self, m: ModId, outer: ModId) -> bool {
        let mut around = core::iter::successors(Some(m), |&m| self.module(m).parent);
        around.any(|m| m == outer)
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
                .or_else(|| self.extern_prelude(at, name))?,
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

    /// Whether the first name of a path in `at` is that of a module, and not of a crate.
    pub(super) fn is_inner_module(&self, at: ModId, name: &str) -> bool {
        let mut search = Search::new(MacroKind::Bang);
        match self.lexical_child(at, name, &mut search) {
            Some(Scope::Module(m)) => self.module(m).parent.is_some(),
            Some(Scope::Std(path)) => path.len() > 1,
            None => false,
        }
    }

    fn lexical_child(&self, at: ModId, name: &str, search: &mut Search) -> Option<Scope> {
        let mut scopes = self.scopes_from(at);
        scopes.find_map(|m| self.child_scope(m, name, at, search))
    }

    /// The module that `name` is in `m`, seen from `from`.
    fn child_scope(&self, m: ModId, name: &str, from: ModId, search: &mut Search) -> Option<Scope> {
        let is_known = |x: &&(ModId, ModId, String, _)| (x.0, x.1, &*x.2) == (m, from, name);
        if let Some((.., found)) = search.modules.iter().find(is_known) {
            return found.clone();
        }
        let index = search.modules.len();
        search.modules.push((m, from, String::from(name), None));
        let found = self.scopes_in(m, name, from, search, &mut |c| Some(c.to));
        search.modules[index].3.clone_from(&found);
        found
    }

    /// Gives `f` the modules that `name` can mean in `m`, seen from `from`: a child, or one that
    /// is imported by the name, then those of globs.
    fn scopes_in<R>(
        &self,
        m: ModId,
        name: &str,
        from: ModId,
        search: &mut Search,
        f: Visitor<'_, Scope, R>,
    ) -> Option<R> {
        let mut give = |to, via, decl: Decl| {
            f(Candidate {
                to,
                via,
                limit: self.limit(decl.vis, m),
                scope: Some(m),
                within: decl.within,
            })
        };
        if let Some(&child) = self.module(m).children.get(name) {
            let decl = self.module(child).decl;
            if self.is_visible(decl.vis, m, from)
                && let found @ Some(_) = give(Scope::Module(child), Via::Name, decl)
            {
                return found;
            }
        }
        let imports = &self.module(m).imports;
        let usable = |i: &&Import| self.is_visible(i.decl.vis, m, from);
        for import in imports.iter().filter(usable) {
            // TODO: an import of a library module without macros hides others of the name; one of
            // a function does not. The two are not told apart here.
            let has_macros = |to: &Scope| match to {
                Scope::Std(path) => path.len() == 1 || is_std_module(path),
                Scope::Module(_) => true,
            };
            if import.is_named(name)
                && let Some(to) = self.scope(m, import.path.names(), search)
                && has_macros(&to)
                && let found @ Some(_) = give(to, Via::Name, import.decl)
            {
                return found;
            }
        }
        for import in imports.iter().filter(usable) {
            if import.binds != Binds::Glob {
                continue;
            }
            let to = match self.scope(m, import.path.names(), search) {
                Some(Scope::Module(target)) => self.child_scope(target, name, m, search),
                Some(Scope::Std(mut path)) => {
                    path.push(String::from(name));
                    is_std_module(&path).then_some(Scope::Std(path))
                }
                None => None,
            };
            if let Some(to) = to
                && let found @ Some(_) = give(to, Via::Glob, import.decl)
            {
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

    /// The crate `name` as the first name of a path in `at`.
    fn extern_prelude(&self, at: ModId, name: &str) -> Option<Scope> {
        self.krate(at, name).filter(|_| self.has_prelude(at))
    }

    /// The crate that `name` stands for in the crate of `at`.
    fn krate(&self, at: ModId, name: &str) -> Option<Scope> {
        let own = self.root(at);
        let root = self.module(own);
        if root.self_names.contains(name) {
            return Some(Scope::Module(own));
        }
        let key = self.extern_key(at, name);
        let is_named = root.externs.contains_key(name);
        let is_known = !root.knows_externs || is_named;
        match key.as_str() {
            // Reference, `names.preludes.extern.std`
            "alloc" if !is_named && !self.crates.contains_key(name) => None,
            "std" if !is_named && root.is_no_std => None,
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

    use super::{MacroKind, MacroNames, MacroRef, ModId, ProcMacro, TextScope, is_macro_crate};
    use crate::rust::ast::{Decl, SpannedName, UseTree, Vis};
    use crate::rust::macros::{MacroDef, parse_macro_rules_body};
    use crate::rust::span::{Edition, Span};
    use crate::rust::token::TokenKind;

    #[test]
    fn a_macro_crate_has_functions_that_are_macros_in_its_root_file() {
        let is_one = |text: &str| is_macro_crate(text, Edition::E2021);
        assert!(is_one(
            "extern crate proc_macro; #[doc = \"a\"] #[proc_macro] pub fn a() {}"
        ));
        assert!(is_one(
            "#[proc_macro_derive(A, attributes(b))] pub fn a() {}"
        ));
        assert!(is_one(
            "#[cfg(any())] #[proc_macro_attribute] pub fn a() {}"
        ));
        assert!(is_one(
            "#[cfg_attr(true, inline, cfg_attr(b, proc_macro))] pub fn a() {}"
        ));
        assert!(is_one("#![crate_type = \"proc-macro\"]"));
        let rules =
            "macro_rules! m { ($a:ident) => { $(#[$b])* #[proc_macro] pub fn $a() {} } } m!(a);";
        assert!(is_one(rules));
        // One that exports such a macro is none, nor is one that only names the crate.
        assert!(!is_one(
            &["#[macro_export] #[doc(hidden)] ", rules].concat()
        ));
        assert!(!is_one(
            "use proc_macro::TokenStream; #[cfg_attr(proc_macro, inline)] fn a() {}"
        ));
        assert!(!is_one(
            "fn a() -> T { quote! { #[proc_macro] pub fn a() {} } } // #[proc_macro]"
        ));
        assert!(!is_one("#[proc_macro"));
    }

    fn def(name: &str) -> Rc<MacroDef> {
        let rules = lex_text("() => {}", Edition::E2024).unwrap();
        let rules = &rules[..rules.len() - 1];
        let edition = Edition::default();
        let def = parse_macro_rules_body(
            String::from(name),
            rules,
            (Span::DUMMY, &TokenKind::Semi),
            edition,
        );
        Rc::new(def.unwrap())
    }

    fn by(vis: Vis) -> Decl {
        Decl {
            vis,
            ..Decl::default()
        }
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
            MacroRef::Builtin(b) => alloc::format!("built-in {}", b.name),
        })
    }

    #[test]
    fn a_later_definition_shadows_and_a_scope_keeps_what_it_saw() {
        let mut text = TextScope::default();
        text.define(def("a"), ModId(0));
        let before = text.clone();
        let place = text.reserve();
        let mut inner = text.clone();
        text.define(def("c"), ModId(0));
        assert!(text.has("a") && !text.has("b"));
        inner.define(def("b"), ModId(0));
        place.expanded(inner);
        assert!(text.has("b") && text.has("c"));
        assert!(!before.has("b"));
    }

    #[test]
    fn a_long_textual_scope_drops_without_recursion() {
        let mut text = TextScope::default();
        let d = def("m");
        for _ in 0..200_000 {
            text.define(Rc::clone(&d), ModId(0));
        }
        drop(text);
    }

    #[test]
    fn a_macro_of_one_module_is_not_visible_in_another() {
        let mut names = MacroNames::default();
        let root = names.crate_root("a");
        let (m, n) = (names.child(root, "m"), names.child(root, "n"));
        names.declare(m, "vec", MacroRef::Rules(def("vec")), by(Vis::PubCrate));
        assert_eq!(found(&names, m, "vec").as_deref(), Some("vec"));
        assert_eq!(found(&names, n, "vec").as_deref(), Some("std vec"));
        assert_eq!(found(&names, n, "super::m::vec").as_deref(), Some("vec"));
        names.import(
            n,
            &tree("crate::m::vec as v"),
            by(Vis::PRIVATE),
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
        names.declare(inner, "emit", MacroRef::Rules(def("emit")), by(Vis::Pub));
        names.declare(
            inner,
            "hidden",
            MacroRef::Rules(def("hidden")),
            by(Vis::PRIVATE),
        );
        names.import(
            lib,
            &tree("self::inner::*"),
            by(Vis::Pub),
            &TextScope::default(),
        );
        names.import(
            inner,
            &tree("super::*"),
            by(Vis::Pub),
            &TextScope::default(),
        );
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
            by(Vis::PRIVATE),
            &TextScope::default(),
        );
        assert_eq!(found(&names, app, "same").as_deref(), Some("same"));
        let open = names.child(lib, "open");
        names.declare(open, "m", MacroRef::Rules(def("m")), by(Vis::Pub));
        assert_eq!(found(&names, app, "same::open::m"), None);
        names.set_decl(open, by(Vis::Pub));
        assert_eq!(found(&names, app, "same::open::m").as_deref(), Some("m"));
    }

    #[test]
    fn a_glob_import_provides_the_modules_of_the_standard_library() {
        let mut names = MacroNames::default();
        let root = names.crate_root("a");
        let all = names.child(root, "all");
        names.import(all, &tree("core::*"), by(Vis::Pub), &TextScope::default());
        let of = found(&names, root, "all::ptr::addr_of");
        assert_eq!(of.as_deref(), Some("std addr_of"));
        assert_eq!(found(&names, root, "all::ptr::missing"), None);
        names.import(
            root,
            &tree("std::prelude::v1::*"),
            by(Vis::PRIVATE),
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
            by(Vis::PRIVATE),
            &TextScope::default(),
        );
        assert_eq!(
            found(&names, root, "ptr::addr_of").as_deref(),
            Some("std addr_of")
        );
        names.import(
            root,
            &tree("core::arch::*"),
            by(Vis::PRIVATE),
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
        text.define(def("local"), ModId(0));
        names.import(m, &tree("local as shared"), by(Vis::PubCrate), &text);
        assert_eq!(found(&names, root, "m::shared").as_deref(), Some("local"));
        names.import(
            root,
            &tree("m::shared as pick"),
            by(Vis::PRIVATE),
            &TextScope::default(),
        );
        let block = names.block(root);
        names.import(
            block,
            &tree("std::pin::pin as pick"),
            by(Vis::PRIVATE),
            &text,
        );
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
                allowed: Vec::new(),
            }))
        };
        names.declare(
            pm,
            "Debug",
            proc("derive_debug", MacroKind::Derive),
            by(Vis::Pub),
        );
        names.declare(pm, "vec", proc("attr_vec", MacroKind::Attr), by(Vis::Pub));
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
        names.import(app, &tree("pm::*"), by(Vis::PRIVATE), &TextScope::default());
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
        names.declare(m, "x", MacroRef::Rules(def("x")), by(Vis::PubCrate));
        let path = alloc::format!("{}::m::x", crate::rust::names::ROOT);
        assert_eq!(found(&names, n, &path).as_deref(), Some("x"));
        assert!(found(&names, n, "::m::x").is_none());
        assert!(found(&names, n, "m::x").is_none());
    }
}
