//! Recursive-descent parser of Rust, which expands macros as it goes.
//!
//! A crate is parsed in two steps. `scan` follows its modules, reads their files, and records the
//! macros and imports of each, expanding the invocations that stand for items. The parse then
//! resolves each macro name in complete tables and gives one syntax tree with all modules.

mod asm;
mod asm_args;
mod attr;
mod bridge;
mod builtin_macros;
mod cfg;
mod delimiters;
mod expand;
mod expr;
mod files;
mod format_args;
mod forms;
mod item;
mod later;
mod locals;
mod pat;
mod path;
mod scan;
mod stringify;
#[cfg(test)]
mod tests;
mod ty;

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{Cell, OnceCell, RefCell};
use core::ops::Deref;

use super::ast::*;
use super::builtin_attrs::Form;
use super::cursor::{Cursor, Mark, Tokens};
use super::diag::{Phase, RustError};
use super::expansions::ExpansionId;
use super::hygiene::{Context, Contexts, CrateId, Hygiene, MacroId};
use super::limit::RecursionLimit;
use super::lints::AllowedLints;
use super::macro_names::{Local, MacroNames, ModId, ProcMacro, TextScope};
use super::macros::{self, FragSpec, MacroDef};
use super::names;
use super::span::{CrateText, Edition, Origin, Source, SourceMap, Span};
use super::token::{Delim, FragGroup, Kw, Token, TokenKind, is_reserved};
use super::unstable::Unstable;

pub use cfg::{CfgContext, cfg_name};
pub(crate) use cfg::{has_descriptors, has_std};
use expand::{CallSite, Replaced};
use files::{Dirs, ModuleFile};
use forms::Edit;

pub use later::{Deferred, LaterPart};
use scan::Scanned;

pub(crate) type GenericArgList = (GenericArgs, Vec<AssocConstraint>);

/// The levels of the shared limit for expressions, 16 KiB of stack each, that one level of the
/// syntax takes: a debug build used up to 33 KB for one on aarch64.
const NESTING_COST: u32 = 4;

/// What a request begins with for a program that waits for the answer to `expand_expr`.
pub const NESTED_REQUEST: u8 = 2;

/// What follows a message of the program that runs a procedural macro.
pub enum Next {
    /// The program waits for this message.
    Answer(Vec<u8>),
    /// The expansion is complete. The program waits for the next request.
    Done,
    /// The message has an error. The program cannot go on.
    Stop,
}

/// What the parse of a crate asks of the program that runs it.
pub trait ParseHost {
    /// The contents of a file, `None` if there is no such file, or why it cannot be read.
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String>;

    /// The value of an environment variable for `env!`.
    fn env(&self, key: &str) -> Option<String>;

    /// Runs a procedural macro: sends `request` to its program and gives each message of the
    /// program to `reply`, up to the last one.
    fn expand(
        &self,
        mac: &ProcMacro,
        request: &[u8],
        reply: &mut dyn FnMut(&[u8]) -> Next,
    ) -> Result<(), String>;
}

/// What the parsers of one crate share.
pub struct ParseEnv<'a> {
    of: Rc<CrateEnv>,
    /// Access to files, the environment, and procedural macros. What is parsed after its crate
    /// has none.
    host: Option<&'a dyn ParseHost>,
}

impl Deref for ParseEnv<'_> {
    type Target = CrateEnv;

    fn deref(&self) -> &CrateEnv {
        &self.of
    }
}

/// What the parse of a crate depends on, and what it finds out about the crate.
pub struct CrateEnv {
    pub sources: Rc<SourceMap>,
    pub names: Rc<RefCell<MacroNames>>,
    pub cfg: CfgContext,
    /// The name of the crate, by which the options call it if it is not the one to compile.
    pub crate_name: Option<String>,
    /// The name that the options give it for itself.
    pub own_name: Option<String>,
    /// The name that its attributes give it.
    stated_name: OnceCell<String>,
    /// Whether its attributes say that it is one of procedural macros.
    is_macro_crate: Cell<bool>,
    /// The part of the compilation that the crate is.
    pub part: CrateText,
    /// The root module of the crate.
    pub root: ModId,
    /// Whether the parse leaves out what the program may not use, see [`LaterPart`], and does not
    /// look at what `cfg` removes.
    pub leaves_parts: bool,
    /// What the macros that such bodies call can bring into them.
    reaches: RefCell<BTreeMap<MacroId, Rc<later::Reach>>>,
    /// The files that the scan has read for a module, in the order of its declarations.
    files: RefCell<BTreeMap<ModId, VecDeque<ModuleFile>>>,
    /// What the scan has made of invocations and derives, by the stream and the position of the
    /// invocation or the item.
    expansions: RefCell<BTreeMap<(u32, Mark), Scanned>>,
    /// The same for items with attribute macros.
    replaced: RefCell<BTreeMap<(u32, Mark), Replaced<Scanned>>>,
    /// The `macro_rules!` items that the scan has read.
    rules: RefCell<BTreeMap<(u32, Mark), Rc<MacroDef>>>,
    /// The number of token streams so far.
    streams: Cell<u32>,
    limit: Cell<RecursionLimit>,
    allowed_lints: Cell<AllowedLints>,
    contexts: Rc<RefCell<Contexts>>,
    /// What is in scope at the `macro` items that the parse has come to.
    macro_sites: RefCell<BTreeMap<MacroId, TextScope>>,
    /// The number of locals that have a name of their own in the syntax tree.
    aliases: Cell<u32>,
    /// The first names of its paths with the modules in which they stand. None is for a name that
    /// can be one of a crate whatever modules there are.
    path_roots: RefCell<BTreeMap<String, BTreeSet<Option<ModId>>>>,
    /// The unstable features that the crate turns on.
    features: RefCell<BTreeSet<String>>,
    errors: RefCell<Vec<RustError>>,
}

impl<'a> ParseEnv<'a> {
    pub fn new(of: CrateEnv, host: Option<&'a dyn ParseHost>) -> Self {
        let of = Rc::new(of);
        Self { of, host }
    }
}

impl CrateEnv {
    /// The environment of a crate that is one file and has no dependencies.
    pub fn new(sources: &Rc<SourceMap>, names: &Rc<RefCell<MacroNames>>, cfg: CfgContext) -> Self {
        Self {
            sources: Rc::clone(sources),
            names: Rc::clone(names),
            cfg,
            crate_name: None,
            own_name: None,
            stated_name: OnceCell::new(),
            is_macro_crate: Cell::default(),
            part: Origin::Own.into(),
            root: ModId::OWN,
            leaves_parts: false,
            reaches: RefCell::default(),
            files: RefCell::default(),
            expansions: RefCell::default(),
            replaced: RefCell::default(),
            rules: RefCell::default(),
            streams: Cell::new(0),
            limit: Cell::default(),
            allowed_lints: Cell::default(),
            contexts: Rc::clone(&names.borrow().contexts),
            macro_sites: RefCell::default(),
            aliases: Cell::new(0),
            path_roots: RefCell::default(),
            features: RefCell::default(),
            errors: RefCell::default(),
        }
    }

    fn name_for_itself(&self) -> &str {
        let stated = || self.stated_name.get().map(String::as_str);
        let name = self.own_name.as_deref().or_else(stated);
        name.or(self.crate_name.as_deref()).unwrap_or("crate")
    }

    fn crate_id(&self) -> CrateId {
        match self.crate_name.as_deref() {
            Some(name) if self.part.origin != Origin::Own => CrateId::Other(name.into()),
            _ => CrateId::Own,
        }
    }

    fn has_feature(&self, name: &str) -> bool {
        self.features.borrow().contains(name)
    }

    /// The number of a token stream that is scanned and then parsed.
    fn new_stream(&self) -> u32 {
        self.streams.set(self.streams.get() + 1);
        self.streams.get()
    }

    /// Notes the first name of a path in the module `at`, or of one that begins with a crate.
    fn note_root(&self, name: &str, at: Option<ModId>) {
        if name == names::LIBRARY {
            return;
        }
        let at = at.filter(|_| names::crate_key(name).is_none());
        let mut roots = self.path_roots.borrow_mut();
        match roots.get_mut(name) {
            Some(places) => {
                places.insert(at);
            }
            None => {
                roots.insert(name.into(), BTreeSet::from([at]));
            }
        }
    }

    /// The module to which the first name of a path is relative that has `root` before it.
    fn start_of(&self, root: &str, at: Option<ModId>) -> Option<ModId> {
        match root {
            "" => None,
            names::ROOT => Some(self.root),
            _ => at,
        }
    }

    /// Notes the first names of the paths that `tree` imports. As with rustc, an import uses the
    /// crate that its first name can mean, even if that is a module as well.
    fn note_imports(&self, tree: &UseTree, at: Option<ModId>) {
        match tree {
            UseTree::Path { prefix, rest } if ["", names::ROOT].contains(&&*prefix.text) => {
                self.note_imports(rest, self.start_of(&prefix.text, at));
            }
            UseTree::Path { prefix: name, .. } | UseTree::Name { name, .. } => {
                self.note_root(&name.text, at);
            }
            UseTree::Group(list) => list.iter().for_each(|t| self.note_imports(t, at)),
            UseTree::Glob => {}
        }
    }

    /// Notes the first name of the path of a macro, for which the same holds.
    fn note_macro(&self, path: &[String]) {
        if let [root, _, ..] = path
            && !["", names::ROOT].contains(&&**root)
        {
            self.note_root(root, None);
        }
    }

    /// See `Crate::path_roots`. All modules are known.
    fn path_roots(&self) -> BTreeSet<String> {
        let (roots, names) = (self.path_roots.borrow(), self.names.borrow());
        let roots = roots.iter().filter(|(name, places)| {
            let mut places = places.iter();
            places.any(|at| at.is_none_or(|at| !names.is_inner_module(at, name)))
        });
        roots.map(|(name, _)| name.clone()).collect()
    }

    /// Notes which part of the library the crate with the attributes `attrs` has. In the edition
    /// of 2015, that is an item of the crate root, which paths can name.
    fn library_item(&self, attrs: &[Attr]) -> Option<Item> {
        let name = match has_attr(attrs, "no_std") {
            true => "core",
            false => "std",
        };
        let mut names = self.names.borrow_mut();
        if name == "core" {
            names.set_no_std(self.root);
        }
        if self.part.edition != Edition::E2015 || has_attr(attrs, "no_core") {
            return None;
        }
        let vis = Vis::default();
        names.extern_crate(self.root, name, None, Decl::default());
        let decl = ExternCrateDecl {
            name: name.into(),
            alias: None,
        };
        Some(Item {
            attrs: ThinVec::new(),
            vis,
            is_default: false,
            kind: ItemKind::ExternCrate(Box::new(decl)),
            span: Span::DUMMY,
            within: ExpansionId::default(),
            blocks: ThinVec::new(),
        })
    }

    /// Reads the name in the attributes of the crate (Reference, `crate.crate_name`). The first
    /// one counts.
    fn read_name(&self, attrs: &[Attr]) -> Result<(), RustError> {
        let named = attrs.iter().find(|a| a.path == ["crate_name"]);
        // What has no text is an error of `check_attrs`.
        let Some((attr, name)) = named.and_then(|a| Some((a, a.args.text()?))) else {
            return Ok(());
        };
        let error = |message| Err(RustError::new(Phase::Parse, attr.span, message));
        if name.is_empty() {
            return error(String::from("crate name must not be empty"));
        }
        let is_wrong = |c: &char| *c != '_' && !c.is_alphanumeric();
        if let Some(c) = name.chars().find(is_wrong) {
            return error(format!("invalid character {c:?} in crate name: `{name}`"));
        }
        match self.own_name.as_deref() {
            Some(given) if given != name && self.part.origin == Origin::Own => error(format!(
                "`--crate-name` and `#[crate_name]` are required to match, but `{given}` != \
                 `{name}`"
            )),
            _ => {
                self.stated_name.get_or_init(|| name.into());
                Ok(())
            }
        }
    }

    /// Reads whether the attributes of the crate say that it is one of procedural macros, which
    /// can be nothing else (Reference, `link.proc-macro`).
    fn read_type(&self, attrs: &[Attr]) -> Result<(), RustError> {
        let types = attrs.iter().filter(|a| a.path == ["crate_type"]);
        let is_macros = |a: &&Attr| a.args.text() == Some("proc-macro");
        let (macros, others): (Vec<_>, Vec<_>) = types.partition(is_macros);
        // The tests of such a crate are a program.
        self.is_macro_crate
            .set(!macros.is_empty() && !self.cfg.test_mode);
        match (macros.first(), others.first()) {
            (Some(_), Some(other)) => {
                let message = "cannot mix `proc-macro` crate type with others";
                Err(RustError::new(Phase::Parse, other.span, message))
            }
            _ => Ok(()),
        }
    }
}

impl ParseEnv<'_> {
    /// Parses the crate whose root file is `source`.
    pub fn parse(&self, source: &Source) -> Result<Crate, Vec<RustError>> {
        let tokens = Rc::new(self.lex(source)?);
        let place = Place {
            module: self.root,
            is_in_block: false,
            text: TextScope::default(),
            dirs: Rc::new(Dirs::of_file(&source.name, None)),
            within: ExpansionId::default(),
            depth: 0,
            helpers: Rc::default(),
            has_open_attrs: false,
            allowed: Rc::default(),
        };
        let stream = self.new_stream();
        let mut first = Parser::new(self, Tokens::Borrowed(&tokens), place.clone());
        let mut library = None;
        if let Ok(attrs) = first.parse_inner_attrs() {
            let limit = RecursionLimit::of(&attrs);
            self.limit.set(limit.map_err(|e| alloc::vec![e])?);
            *self.features.borrow_mut() = features_of(&attrs);
            self.read_name(&attrs).map_err(|e| alloc::vec![e])?;
            self.read_type(&attrs).map_err(|e| alloc::vec![e])?;
            library = self.library_item(&attrs);
        }
        scan::scan(self, stream, &tokens, place.clone());
        let outside = Parser::new(self, Tokens::Borrowed(&[]), place.clone());
        let mut parser = Parser::new(self, tokens.into(), place);
        parser.stream = stream;
        let parsed = parser.parse_file();
        let mut errors = self.errors.take();
        match parsed {
            Ok(item::Contents { attrs, items }) if errors.is_empty() => {
                let checked = outside.check_attrs(&attrs, Form::Crate);
                checked.map_err(|e| alloc::vec![e])?;
                let items = library.into_iter().chain(items).collect();
                return Ok(Crate {
                    name: self.name_for_itself().into(),
                    edition: self.part.edition,
                    limit: self.limit.get(),
                    allowed_lints: self.allowed_lints.get(),
                    attrs,
                    items,
                    path_roots: self.path_roots(),
                    is_for_host: false,
                    links: Vec::new(),
                    link_folders: Vec::new(),
                });
            }
            Ok(_) => {}
            Err(e) => errors.push(e),
        }
        errors.sort_by_key(|e| e.span);
        // Tokens that were parsed twice have their errors twice.
        errors.dedup_by(|a, b| (a.span, &a.message) == (b.span, &b.message));
        Err(errors)
    }
}

/// The items that macros make in one place.
pub(crate) struct Expansion {
    id: ExpansionId,
    /// The unstable features that the macros can use.
    allowed: Rc<[String]>,
    /// The attributes that belong to derives which are not there any more.
    helpers: Rc<[String]>,
    stream: u32,
    tokens: Rc<Vec<Token>>,
    /// The place of the file that `include!` names.
    dirs: Option<Rc<Dirs>>,
}

/// Where a token stands.
#[derive(Clone)]
pub(crate) struct Place {
    /// The module or block whose names are in scope.
    module: ModId,
    /// Whether the items here are those of a block.
    is_in_block: bool,
    /// The `macro_rules!` names in scope.
    text: TextScope,
    dirs: Rc<Dirs>,
    /// The expansion that the token is in, and the number of those around it.
    within: ExpansionId,
    depth: usize,
    /// The attributes that belong to the derives of the item that an attribute macro made.
    helpers: Rc<[String]>,
    /// Whether another macro still takes the item, whose attributes can be anything then.
    has_open_attrs: bool,
    /// The unstable features that the macros around the token can use.
    allowed: Rc<[String]>,
}

impl Place {
    /// The place of the expansion `within` of an invocation here. The macro can use the unstable
    /// features `allowed`.
    fn inside(&self, within: ExpansionId, allowed: &[String]) -> Self {
        let allowed = match allowed.is_empty() {
            true => Rc::clone(&self.allowed),
            false => [&self.allowed, allowed].concat().into(),
        };
        Self {
            within,
            allowed,
            depth: self.depth + 1,
            helpers: Rc::default(),
            has_open_attrs: false,
            ..self.clone()
        }
    }

    /// The place of the items `made`, which an invocation here stands for.
    fn of(&self, made: &Expansion) -> Self {
        let mut place = self.inside(made.id, &made.allowed);
        place.helpers = Rc::clone(&made.helpers);
        if let Some(dirs) = &made.dirs {
            place.dirs = Rc::clone(dirs);
        }
        place
    }

    /// How an item with the visibility `vis` is declared here.
    fn decl(&self, vis: Vis) -> Decl {
        let within = self.within;
        Decl { vis, within }
    }

    /// Puts `def`, which is defined here, in scope.
    fn define(&mut self, def: Rc<MacroDef>) {
        self.text.define(def, self.module);
    }
}

/// What the tokens belong to. Only the program has macros that are expanded, names that are
/// declared, and rules for what it means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Program,
    /// An item that derive macros will see, of which `cfg` and `cfg_attr` matter.
    DeriveInput,
    /// Code that `cfg` removes, to which the grammar applies.
    Removed,
    /// The input of a macro, of which a rule looks for the end of a fragment. Another rule can
    /// match it as well.
    Fragment,
}

pub struct Parser<'a> {
    pub(crate) env: &'a ParseEnv<'a>,
    pub(crate) place: Place,
    /// The number of the token stream.
    stream: u32,
    cursor: Cursor<'a>,
    mode: Mode,
    /// How derive macros see what they get, in the order of the places.
    edits: Vec<Edit>,
    /// The start of the last statement or element of a list, where an expression can have
    /// attributes (Reference, `expr.attr.restriction`), and its first one.
    whole_expr: Option<(Mark, Option<Span>)>,
    /// The variable that gets the values of `yield`.
    yields_to: Option<String>,
    /// How deep the current construct is inside of others, and how deep what has been read of it
    /// nests. All later phases walk down the whole tree.
    nesting: u32,
    height: u32,
    /// The blocks with items that were parsed since the start of the current item.
    pub(crate) blocks: Rc<RefCell<Vec<BlockItems>>>,
    /// The variables of the patterns parsed so far that are not in scope yet.
    pub(crate) bound: Vec<Local>,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(env: &'a ParseEnv<'a>, tokens: Tokens<'a>, place: Place) -> Self {
        Self {
            env,
            place,
            stream: env.new_stream(),
            cursor: Cursor::of_parser(tokens, Span::DUMMY),
            mode: Mode::Program,
            edits: Vec::new(),
            whole_expr: None,
            yields_to: None,
            nesting: 0,
            height: 0,
            blocks: Rc::default(),
            bound: Vec::new(),
        }
    }

    fn child<'b>(&self, tokens: Tokens<'b>) -> Parser<'b>
    where
        'a: 'b,
    {
        Parser {
            mode: self.mode,
            yields_to: self.yields_to.clone(),
            nesting: self.nesting,
            height: 0,
            blocks: Rc::clone(&self.blocks),
            cursor: Cursor::of_parser(tokens, self.prev_span()),
            ..Parser::new(self.env, Tokens::Borrowed(&[]), self.place.clone())
        }
    }

    /// Whether the parse has no effects, because what it reads is no part of the program.
    fn is_dry(&self) -> bool {
        self.mode != Mode::Program
    }

    /// Whether `cfg` decides here. It does not count in code that is removed anyway.
    fn asks_cfg(&self) -> bool {
        matches!(self.mode, Mode::Program | Mode::DeriveInput)
    }

    /// Goes on with something that is no part of the program if `is_removed`. Returns the mode to
    /// restore after it.
    fn leave_program(&mut self, is_removed: bool) -> Mode {
        let outer = self.mode;
        if is_removed && self.asks_cfg() {
            self.mode = Mode::Removed;
        }
        outer
    }

    /// Whether the unstable feature is on here.
    fn has_feature(&self, name: &str) -> bool {
        self.env.has_feature(name) || self.place.allowed.iter().any(|allowed| allowed == name)
    }

    /// Reports a part of the language that the crate has not turned on, which the current token
    /// begins.
    fn gate(&self, part: Unstable) -> Result<(), RustError> {
        let token = self.cur();
        self.gate_at(part, (token.span, token.context))
    }

    /// The same for a part that begins with a token at `span` with this context. Macros of the
    /// library can use all.
    fn gate_at(&self, part: Unstable, (span, context): (Span, Context)) -> Result<(), RustError> {
        let is_free = matches!(self.mode, Mode::Fragment | Mode::DeriveInput)
            || self.mode == Mode::Removed && !part.is_never_syntax()
            || self.env.part.origin == Origin::Library
            || part.is_on(|feature| self.has_feature(feature))
            || self.is_from_library(context);
        match is_free {
            true => Ok(()),
            false => Err(RustError::new(Phase::Parse, span, part.message())),
        }
    }

    /// The number of the token stream and the current place in it.
    fn position(&self) -> (u32, Mark) {
        (self.stream, self.cursor.mark())
    }

    /// Another parser over the same tokens, at the place `mark`.
    fn at_mark(&self, mark: Mark) -> Parser<'a> {
        Parser {
            stream: self.stream,
            cursor: self.cursor.at(mark),
            ..self.sub_parser_slice(&[])
        }
    }

    /// A parser over `tokens` in the place of this one.
    pub(crate) fn sub_parser(&self, tokens: impl Into<Tokens<'a>>) -> Parser<'a> {
        self.child(tokens.into())
    }

    pub(crate) fn sub_parser_slice<'b>(&self, tokens: &'b [Token]) -> Parser<'b>
    where
        'a: 'b,
    {
        self.child(Tokens::Borrowed(tokens))
    }

    pub(crate) fn cur(&self) -> &Token {
        self.cursor.cur()
    }

    pub(crate) fn peek(&self, offset: usize) -> &Token {
        self.cursor.peek(offset)
    }

    /// The span of the last token taken.
    fn prev_span(&self) -> Span {
        self.cursor.prev_span()
    }

    pub(crate) fn at(&self, kind: &TokenKind) -> bool {
        self.cur().kind.is(kind)
    }

    /// Whether `word` comes next, which is a keyword in some places only.
    pub(super) fn at_word(&self, word: &str) -> bool {
        self.cur().is_word(word)
    }

    pub(crate) fn at_kw(&self, kw: Kw) -> bool {
        matches!(self.cur().kind, TokenKind::Kw(k) if k == kw)
    }

    pub(crate) fn at_eof(&self) -> bool {
        matches!(self.cur().kind, TokenKind::Eof)
    }

    /// The current token, past which it moves.
    pub(crate) fn bump(&mut self) -> Token {
        let tok = self.cur().clone();
        self.advance();
        tok
    }

    /// Moves past the current token and returns its span.
    pub(crate) fn advance(&mut self) -> Span {
        let span = self.cur().span;
        self.cursor.skip(1);
        span
    }

    /// Whether the current token begins with the character `kind`: `>>` begins with `>`.
    fn at_first(&self, kind: &TokenKind) -> bool {
        self.at(kind)
            || self
                .cur()
                .kind
                .split()
                .is_some_and(|(first, _)| first == *kind)
    }

    /// Takes the character `kind`, which can be the first one of an operator.
    fn eat_first(&mut self, kind: &TokenKind) -> bool {
        self.cursor.eat_first(kind)
    }

    fn expect_first(&mut self, kind: &TokenKind) -> Result<Span, RustError> {
        let span = self.cur().span;
        if self.eat_first(kind) {
            Ok(span)
        } else {
            self.expect(kind)
        }
    }

    pub(crate) fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.at(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    pub(crate) fn eat_kw(&mut self, kw: Kw) -> bool {
        if self.at_kw(kw) {
            self.advance();
            true
        } else {
            false
        }
    }

    pub(crate) fn expect(&mut self, kind: &TokenKind) -> Result<Span, RustError> {
        if self.at(kind) {
            Ok(self.advance())
        } else if *kind == TokenKind::Semi {
            Err(self.missing_semi())
        } else {
            Err(RustError::new(
                Phase::Parse,
                self.cur().span,
                format!(
                    "expected `{}`, found {}",
                    kind.to_source_string(),
                    self.cur().description()
                ),
            ))
        }
    }

    /// The error if the current token should be `;`.
    fn missing_semi(&self) -> RustError {
        let is_ternary = || {
            let mut rest = self.at_mark(self.cursor.mark());
            rest.mode = Mode::Removed;
            rest.parse_expr().is_ok() && rest.at(&TokenKind::Colon)
        };
        if self.cursor.is_after(&TokenKind::Question) && is_ternary() {
            let message = "Rust has no ternary operator";
            let error = RustError::new(Phase::Parse, self.prev_span(), message);
            return error.with_note(Span::DUMMY, "use `if ... { ... } else { ... }` instead");
        }
        self.missing("`;`")
    }

    /// The error if `what` should come next, which separates or ends something. If the current
    /// token is in another line than the last one, the place is behind the last one.
    fn missing(&self, what: &str) -> RustError {
        let (last, token) = (self.prev_span(), self.cur());
        let line = |span: Span| {
            let at = self.env.sources.file(span.start());
            at.map(|(file, at)| (file, at.line))
        };
        let span = match line(last.end_of(1)) == line(token.span) {
            true => token.span,
            false => last.end_of(0),
        };
        let message = format!("expected {what}, found {}", token.description());
        RustError::new(Phase::Parse, span, message)
    }

    /// Takes the comma between two elements of a list that `close` ends. Returns whether there is
    /// one.
    fn eat_separator(&mut self, close: &TokenKind) -> Result<bool, RustError> {
        if self.eat(&TokenKind::Comma) {
            return Ok(true);
        }
        if self.at_first(close) || self.at_eof() {
            return Ok(false);
        }
        let close = close.to_source_string();
        Err(self.missing(&format!("`,` or `{close}`")))
    }

    pub(crate) fn expect_kw(&mut self, kw: Kw) -> Result<Span, RustError> {
        if self.at_kw(kw) {
            Ok(self.advance())
        } else {
            Err(RustError::new(
                Phase::Parse,
                self.cur().span,
                format!(
                    "expected `{}`, found {}",
                    kw.as_str(),
                    self.cur().description()
                ),
            ))
        }
    }

    /// The name that comes next. A reserved word is none (Reference, `lex.keywords`).
    pub(crate) fn expect_ident(&mut self) -> Result<(String, Span), RustError> {
        match self.cur().name() {
            Some(name) => Ok((String::from(name), self.advance())),
            None => Err(self.expected_ident()),
        }
    }

    /// The same where an item can have `_` in the place of its name.
    pub(crate) fn expect_ident_or_underscore(&mut self) -> Result<(String, Span), RustError> {
        match &self.cur().kind {
            TokenKind::Ident(name) if name == "_" => Ok((String::from("_"), self.advance())),
            _ => self.expect_ident(),
        }
    }

    fn expected_ident(&self) -> RustError {
        let token = self.cur();
        let message = format!("expected identifier, found {}", token.description());
        RustError::new(Phase::Parse, token.span, message)
    }

    /// Reports the lifetime that comes next if its name is a keyword (Reference,
    /// `lex.token.life.syntax`). `what` are the lifetimes of its kind.
    fn check_lifetime_name(&self, what: &str) {
        let token = self.cur();
        let TokenKind::Lifetime(name) = &token.kind else {
            return;
        };
        let is_label = what == "labels";
        let message = match name.as_str() {
            "static" | "_" if !is_label => return,
            _ if token.is_raw => return,
            word if Kw::parse(word).is_some() || is_reserved(word, token.span.edition()) => {
                format!("{what} cannot use keyword names")
            }
            _ => return,
        };
        let error = RustError::new(Phase::Parse, token.span, message);
        self.env.errors.borrow_mut().push(error);
    }

    pub(crate) fn expect_path_seg(&mut self) -> Result<(String, Span), RustError> {
        match &self.cur().kind {
            TokenKind::Kw(k) if k.is_path_root() => {
                let name = String::from(k.as_str());
                Ok((name, self.advance()))
            }
            _ => self.expect_ident(),
        }
    }

    pub(crate) fn is_path_start(&self) -> bool {
        self.at(&TokenKind::ColonColon) || is_segment(&self.cur().kind)
    }

    /// Takes `$crate` and returns the name that it stands for.
    fn eat_dollar_crate(&mut self) -> Option<String> {
        if !self.at_kw(Kw::DollarCrate) {
            return None;
        }
        let context = self.cur().context;
        self.advance();
        let contexts = self.env.contexts.borrow();
        let own = self.env.crate_id();
        Some(match contexts.crate_of(context).filter(|id| **id != own) {
            Some(CrateId::Other(name)) => names::crate_root(name),
            Some(CrateId::Own) | None => String::from("crate"),
        })
    }

    /// Whether absolute paths and those of imports at `span` start at the root of the crate.
    fn starts_at_root(&self, span: Span) -> bool {
        span.edition() == Edition::E2015
    }

    /// Takes the `::` of an absolute path and returns the segment that stands for its root.
    fn eat_path_root(&mut self) -> Option<String> {
        let span = self.cur().span;
        self.eat(&TokenKind::ColonColon).then(|| {
            let root = if self.starts_at_root(span) {
                names::ROOT
            } else {
                ""
            };
            String::from(root)
        })
    }

    /// Notes the crate that the path of a macro can use.
    fn note_macro(&self, path: &[String]) {
        if !self.is_dry() {
            self.env.note_macro(path);
        }
    }

    pub(crate) fn parse_simple_path(&mut self) -> Result<(Vec<String>, Span), RustError> {
        let start = self.cur().span;
        // The path that a substituted type consists of.
        let is_type = self.eat(&TokenKind::FragOpen(FragGroup::Ty));
        let mut segs = Vec::from_iter(self.eat_path_root());
        let mut end = self.cur().span;
        segs.push(match self.eat_dollar_crate() {
            Some(root) => root,
            None => self.expect_path_seg()?.0,
        });
        while self.at(&TokenKind::ColonColon) && is_segment(&self.peek(1).kind) {
            self.advance();
            let (seg, sp) = self.expect_path_seg()?;
            segs.push(seg);
            end = sp;
        }
        if let [root, next, ..] = &segs[..] {
            let has_root = root.is_empty() || root == names::ROOT;
            if !self.is_dry() {
                let at = self.env.start_of(root, Some(self.place.module));
                self.env.note_root(if has_root { next } else { root }, at);
            }
        }
        if is_type {
            self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
        }
        Ok((segs, start.merge(end)))
    }

    /// Reads a construct inside of the current one with `f`.
    pub(crate) fn nested<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, RustError>,
    ) -> Result<T, RustError> {
        let span = self.cur().span;
        let siblings = core::mem::take(&mut self.height);
        self.nesting += 1;
        let result = self.check_nesting(span).and_then(|()| f(self));
        self.nesting -= 1;
        self.height = siblings.max(self.height + 1);
        result
    }

    /// Notes that what has been read of the current construct is now a part of another one.
    pub(crate) fn wrap(&mut self, span: Span) -> Result<(), RustError> {
        self.height += 1;
        self.check_nesting(span)
    }

    fn check_nesting(&self, span: Span) -> Result<(), RustError> {
        let limit = crate::depth::expr_depth_limit() / NESTING_COST;
        if self.nesting + self.height <= limit {
            return Ok(());
        }
        let message = "maximum syntax nesting depth exceeded";
        Err(RustError::new(Phase::Parse, span, message))
    }

    /// Consume a balanced delimited token group `(...)`, `[...]`, or `{...}`,
    /// returning `(delim, inner_tokens, full_span)`.
    pub(crate) fn parse_delim_group(&mut self) -> Result<(Delim, Vec<Token>, Span), RustError> {
        let open = self.cur().clone();
        let Some(delim) = open.kind.is_open_delim() else {
            return Err(RustError::new(
                Phase::Parse,
                open.span,
                format!("expected `(`, `[`, or `{{`, found {}", open.description()),
            ));
        };
        let unclosed = || RustError::new(Phase::Parse, open.span, "unclosed delimiter");
        let inner = self.cursor.eat_group(delim).ok_or_else(unclosed)?.to_vec();
        Ok((delim, inner, open.span.merge(self.prev_span())))
    }

    /// Runs `f` for something that is no part of the program, whose macros need not exist.
    pub(crate) fn without_macros<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = self.leave_program(true);
        let found = f(self);
        self.mode = outer;
        found
    }

    /// Expands a macro that is defined by rules. The parser finds the ends of the fragments.
    pub(crate) fn expand_user_macro(
        &self,
        def: &MacroDef,
        input: macros::Input<'_>,
        at: CallSite,
    ) -> Result<Vec<Token>, RustError> {
        self.check_depth(&def.name, at.span)?;
        let parse = |tokens: &[Token], frag: FragSpec| -> Result<Mark, RustError> {
            let mut sub = self.sub_parser_slice(tokens);
            sub.mode = Mode::Fragment;
            sub.blocks = Rc::default();
            let parsed = sub.skip_fragment(frag);
            let end = sub.cursor.end();
            parsed.map(|()| end).map_err(|mut error| {
                if sub.at_eof() {
                    error.span = at.span.end_of(1);
                    error.message = error.message.replace("`<eof>`", "end of macro arguments");
                }
                error
            })
        };
        let site = macros::Site {
            span: at.span,
            context: at.context,
            path_of: &|name| {
                let Hygiene::Definition(module) = def.hygiene else {
                    return None;
                };
                let sites = self.env.macro_sites.borrow();
                let is_local = sites
                    .get(&def.id)
                    .is_some_and(|text| text.has_variable(name));
                match is_local {
                    true => None,
                    false => self.env.names.borrow().path_of(module, name),
                }
            },
            note_name: &|name| self.env.sources.note_name(name),
            contexts: &self.env.contexts,
            parse: &parse,
        };
        def.expand(input, &site)
    }

    fn skip_fragment(&mut self, frag: FragSpec) -> Result<(), RustError> {
        match frag {
            FragSpec::Path => self.parse_type_path_fragment()?,
            FragSpec::Expr | FragSpec::Expr2021 { .. } => drop(self.parse_expr()?),
            FragSpec::Ty => drop(self.parse_type()?),
            FragSpec::Pat => drop(self.parse_pat()?),
            FragSpec::PatParam { .. } => drop(self.parse_pat_no_or()?),
            FragSpec::Stmt => self.parse_stmt_fragment()?,
            FragSpec::Item => {
                self.parse_outer_attrs()?;
                self.skim_item()?;
            }
            FragSpec::Meta => self.skip_attr_body()?,
            // The matcher takes these.
            FragSpec::Block
            | FragSpec::Ident
            | FragSpec::Lifetime
            | FragSpec::Literal
            | FragSpec::Tt
            | FragSpec::Vis => {}
        }
        Ok(())
    }

    /// Checks that the macro `name` can be expanded inside those around it.
    pub(crate) fn check_depth(&self, name: &str, span: Span) -> Result<(), RustError> {
        if self.env.limit.get().allows(self.place.depth + 1) {
            return Ok(());
        }
        let message = format!("recursion limit reached while expanding `{name}!`");
        Err(RustError::new(Phase::Macro, span, message))
    }

    /// Parse a Rust `TypePath` fragment for `$p:path` macro matchers, including
    /// generic arguments (`Foo<T>`, `Foo::<T>`) and parenthesized trait bounds (`FnMut(A) -> B`).
    fn parse_type_path_fragment(&mut self) -> Result<(), RustError> {
        if matches!(&self.cur().kind, TokenKind::Ident(name) if name == "_") {
            let message = "expected identifier, found reserved identifier `_`";
            return Err(RustError::new(Phase::Parse, self.cur().span, message));
        }
        let _ = self.eat(&TokenKind::ColonColon);
        let _ = self.expect_path_seg()?;
        loop {
            if self.at(&TokenKind::LParen) {
                self.advance();
                while !self.at(&TokenKind::RParen) && !self.at_eof() {
                    let _ = self.parse_type()?;
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RParen)?;
                if self.eat(&TokenKind::Arrow) {
                    let _ = self.parse_type()?;
                }
                break;
            }
            if self.at_generic_args() {
                let _ = self.parse_type_generic_args()?;
                if self.at(&TokenKind::ColonColon) && is_segment(&self.peek(1).kind) {
                    self.advance();
                    let _ = self.expect_path_seg()?;
                    continue;
                }
                break;
            }
            if self.at(&TokenKind::ColonColon) {
                let next = &self.peek(1).kind;
                if next.opens_args() || *next == TokenKind::LParen {
                    self.advance();
                    continue;
                }
                if is_segment(&self.peek(1).kind) {
                    self.advance();
                    let _ = self.expect_path_seg()?;
                    continue;
                }
            }
            break;
        }
        Ok(())
    }
}

/// Whether a token can be a segment of a path.
fn is_segment(kind: &TokenKind) -> bool {
    match kind {
        TokenKind::Ident(_) => true,
        TokenKind::Kw(kw) => kw.is_path_root(),
        _ => false,
    }
}
