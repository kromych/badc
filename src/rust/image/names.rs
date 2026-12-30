//! What others can know of the macros of a crate: its modules, with the macros and the imports in
//! each. The tokens of a macro have contexts, which refer to macros and expansions of the crate
//! and of others.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::ops::Range;

use super::{Reader, Stored, Writer};
use crate::hash::HashMap;
use crate::rust::ast::{Binds, UsePath};
use crate::rust::hygiene::{Context, Contexts, CrateId, Hygiene, MacroId};
use crate::rust::macro_names::{Import, MacroKind, MacroRef, ModId, Module, ProcMacro, TextScope};
use crate::rust::macros::matcher::{Pattern, Repeat, Step};
use crate::rust::macros::{
    ConcatArg, FragSpec, MacroDef, MacroRule, MetaVar, MetaVarExpr, RepKind, RuleKind, TemplateItem,
};
use crate::rust::span::{Edition, Span};

structs! {
    Module {
        parent, name, decl, is_block, children, items, macros, imports, macro_use, externs,
        knows_externs, self_names, is_std, is_no_std, has_no_prelude,
    }
    ProcMacro { krate, edition, function, kind, helpers, allowed }
    MacroDef { id, name, krate, hygiene, rules, span, within, is_exported, allowed }
    MacroRule { kind, pattern, template }
    Pattern { steps, repeats, vars }
    Repeat { body, after, kind, vars }
    MetaVar { name, number }
}

enums! {
    Binds { Name(name), Unnamed, Glob, Nothing }
    MacroKind { Bang, Attr, Derive }
    CrateId { Own, Other(name) }
    Hygiene { Transparent, Mixed, Definition(module) }
    Edition { E2015, E2018, E2021, E2024 }
    RuleKind { Bang, Derive, Attr(pattern) }
    Step { Token(token), Var(number, frag), Start(repeat), End(repeat), Separator(repeat, token) }
    RepKind { ZeroOrMore, OneOrMore, ZeroOrOne }
    FragSpec {
        Ident, Expr, Expr2021 { is_written }, Ty, Pat, PatParam { is_written }, Stmt, Block, Item,
        Literal, Tt, Path, Vis, Meta, Lifetime,
    }
    TemplateItem {
        Token(token), Group(delim, joins, items), MetaVar(var, kind, span),
        MetaVarExpr { expr, raw, span }, Repeat { items, vars, sep, kind, span },
    }
    MetaVarExpr {
        Ignore(var), Index(depth), Len(depth), Count(var, depth), Concat { args, as_str },
    }
    ConcatArg { Ident(name), Literal(text), MetaVar(var, span) }
}

/// What the numbers of macros, contexts, and modules in an image stand for in a compilation.
#[derive(Debug)]
pub(super) struct Numbers {
    /// The first module and the first macro of the crate.
    pub modules: ModId,
    pub macros: MacroId,
    /// The macros of other crates.
    pub others: Vec<MacroId>,
    /// The first one is that of tokens that no expansion has made.
    pub contexts: Vec<Context>,
    /// The macros that the modules declare.
    pub defs: Vec<Rc<MacroDef>>,
}

impl Numbers {
    /// The macro with the number `n`, whose lowest bit tells those of other crates.
    pub fn mac(&self, n: u64) -> MacroId {
        let index = (n >> 1) as u32;
        match n & 1 {
            0 => self.macros.nth_after(index),
            _ => self.others[index as usize],
        }
    }
}

/// The macros of a crate that the compilation has loaded before.
#[derive(Debug, Clone)]
pub(super) struct KnownMacros {
    pub first: MacroId,
    pub count: u32,
    pub krate: Rc<str>,
}

/// The numbers of what the names of a crate refer to, in the order in which they are found.
pub(super) struct Marks {
    of: Rc<RefCell<Contexts>>,
    /// In the order of the numbers.
    known: Vec<KnownMacros>,
    first_module: ModId,
    own: HashMap<MacroId, u32>,
    others: HashMap<MacroId, u32>,
    contexts: HashMap<Context, u32>,
    pub own_macros: Vec<MacroId>,
    /// The crate of each other macro, and the number that it has there.
    pub other_macros: Vec<(String, u32)>,
    /// The macro of the last expansion of each context, and what the context is without it.
    pub expansions: Vec<(u64, u32)>,
    /// The macros that the modules declare, by their numbers.
    defs: Vec<Rc<MacroDef>>,
    def_numbers: HashMap<MacroId, u32>,
}

impl Marks {
    pub fn new(of: Rc<RefCell<Contexts>>, known: Vec<KnownMacros>, first_module: ModId) -> Self {
        Self {
            of,
            known,
            first_module,
            own: HashMap::default(),
            others: HashMap::default(),
            contexts: HashMap::default(),
            own_macros: Vec::new(),
            other_macros: Vec::new(),
            expansions: Vec::new(),
            defs: Vec::new(),
            def_numbers: HashMap::default(),
        }
    }

    fn def(&mut self, def: &Rc<MacroDef>) -> u32 {
        *self.def_numbers.entry(def.id).or_insert_with(|| {
            self.defs.push(Rc::clone(def));
            self.defs.len() as u32 - 1
        })
    }

    pub fn take_defs(&mut self) -> Vec<Rc<MacroDef>> {
        core::mem::take(&mut self.defs)
    }

    /// The macros of the crate whose names are looked up at their definition, with their modules.
    pub fn sites(&self) -> Vec<(u32, u32)> {
        let (contexts, own) = (self.of.borrow(), (0..).zip(&self.own_macros));
        let sites = own.filter_map(|(n, mac)| Some((n, contexts.site(*mac)?)));
        sites
            .map(|(n, site)| (n, site.after(self.first_module)))
            .collect()
    }

    /// See [`Numbers::mac`].
    pub fn mac(&mut self, id: MacroId) -> u64 {
        let behind = self.known.partition_point(|known| known.first <= id);
        let known = behind.checked_sub(1).map(|i| &self.known[i]);
        let known = known.and_then(|known| Some((known, id.within(known.first, known.count)?)));
        let Some((known, there)) = known else {
            let n = *self.own.entry(id).or_insert_with(|| {
                self.own_macros.push(id);
                self.own_macros.len() as u32 - 1
            });
            return u64::from(n) << 1;
        };
        let n = *self.others.entry(id).or_insert_with(|| {
            self.other_macros.push((String::from(&*known.krate), there));
            self.other_macros.len() as u32 - 1
        });
        u64::from(n) << 1 | 1
    }

    fn context(&mut self, context: Context) -> u32 {
        // Those that the image does not have yet, the outermost first.
        let mut new = Vec::new();
        let mut inner = context;
        let mut n = loop {
            if let Some(&n) = self.contexts.get(&inner) {
                break n;
            }
            let Some((mac, next)) = self.of.borrow().definition(inner) else {
                break 0;
            };
            new.push((inner, mac));
            inner = next;
        };
        for (context, mac) in new.into_iter().rev() {
            let mac = self.mac(mac);
            self.expansions.push((mac, n));
            n = self.expansions.len() as u32;
            self.contexts.insert(context, n);
        }
        n
    }
}

impl Writer {
    fn marks(&mut self) -> &mut Marks {
        self.marks.as_mut().expect("only names refer to macros")
    }
}

impl Reader<'_> {
    fn numbers(&self) -> &Numbers {
        let numbers = self.of.numbers.as_ref();
        numbers.expect("only names refer to macros")
    }
}

/// The analysis does not read the contexts of tokens, so only the names of a crate have them.
impl Stored for Context {
    fn write(&self, w: &mut Writer) {
        if let Some(marks) = &mut w.marks {
            let n = marks.context(*self);
            w.number(u64::from(n));
        }
    }
    fn read(r: &mut Reader<'_>) -> Self {
        match &r.of.numbers {
            Some(numbers) => numbers.contexts[r.len()],
            None => Self::default(),
        }
    }
}

impl Stored for MacroId {
    fn write(&self, w: &mut Writer) {
        let n = w.marks().mac(*self);
        w.number(n);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        let n = r.number();
        r.numbers().mac(n)
    }
}

impl Stored for ModId {
    fn write(&self, w: &mut Writer) {
        let first = w.marks().first_module;
        w.number(u64::from(self.after(first)));
    }
    fn read(r: &mut Reader<'_>) -> Self {
        let n = r.number() as u32;
        r.numbers().modules.nth_after(n)
    }
}

/// A macro that a module declares.
impl Stored for MacroRef {
    fn write(&self, w: &mut Writer) {
        match self {
            Self::Proc(mac) => {
                w.number(0);
                mac.write(w);
            }
            Self::Rules(def) => {
                let n = w.marks().def(def);
                w.number(u64::from(n) + 1);
            }
            Self::Std(name, _) => unreachable!("a module declares `{name}` of the compiler"),
            Self::Builtin(attr) => unreachable!("a module declares `{}`", attr.name),
        }
    }
    fn read(r: &mut Reader<'_>) -> Self {
        match r.len() {
            0 => Self::Proc(Rc::read(r)),
            n => Self::Rules(Rc::clone(&r.numbers().defs[n - 1])),
        }
    }
}

/// Of the textual scope only what the import can mean is of use to others, and its place is not.
impl Stored for Import {
    fn write(&self, w: &mut Writer) {
        let Self {
            path,
            binds,
            decl,
            text,
        } = self;
        path.names.write(w);
        path.outer.write(w);
        binds.write(w);
        decl.write(w);
        let defs: Vec<_> = match path.names() {
            [name] => text.definitions(name).collect(),
            _ => Vec::new(),
        };
        w.number(defs.len() as u64);
        for (def, module) in defs.into_iter().rev() {
            MacroRef::Rules(def).write(w);
            module.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Self {
        let names: Vec<String> = Stored::read(r);
        let path = UsePath {
            places: alloc::vec![Span::DUMMY; names.len()],
            names,
            outer: Stored::read(r),
        };
        let binds = Stored::read(r);
        let (decl, mut text) = (Stored::read(r), TextScope::default());
        for _ in 0..r.len() {
            let (mac, module) = (MacroRef::read(r), ModId::read(r));
            if let MacroRef::Rules(def) = mac {
                text.define(def, module);
            }
        }
        Self {
            path,
            binds,
            decl,
            text,
        }
    }
}

impl Stored for Range<usize> {
    fn write(&self, w: &mut Writer) {
        self.start.write(w);
        self.end.write(w);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        usize::read(r)..usize::read(r)
    }
}
