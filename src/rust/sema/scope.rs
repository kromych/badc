//! The names in modules, and the paths that they make up.
//!
//! A module has a table of names for each namespace. A name is declared there, imported by its
//! name, or provided by glob imports, whose names give way to the others.

use crate::hash::{HashMap, HashSet};

use super::constant::ConstId;
use super::typeck::defs::{Def, Scope};
use super::typeck::ty::{AdtId, Symbol};
use super::*;
use crate::rust::attr::feature_of;
use crate::rust::expansions::ExpansionId;
use crate::rust::span::Edition;
use crate::rust::{names, unstable};

pub(crate) mod hints;

/// What a name means in the type namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TypeName {
    Module(usize),
    Adt(AdtId),
    Alias(GenericTypeId),
    Trait(TraitId),
    Variant(AdtId, u32),
    Primitive(TypeId),
}

/// What a name means in the value namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ValueName {
    Const(ConstId),
    Static(GlobalId),
    Fn(Def),
    /// The constructor of a struct, with the index 0, or of a variant.
    Ctor(AdtId, u32),
}

/// From where a name can be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    Everywhere,
    /// The crate with this root module, and those that turn on the unstable feature.
    Feature(usize, Symbol),
    /// The module and those in it.
    Module(usize),
}

/// How an item is declared.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Declaration {
    reach: Reach,
    /// The expansion that has the declaration.
    within: ExpansionId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Binding<T> {
    to: T,
    reach: Reach,
    /// The import that made it.
    import: Option<u32>,
    /// The expansion that has the declaration or the import.
    within: ExpansionId,
}

/// What a name means in a module.
#[derive(Debug, Clone)]
pub(crate) struct Entry<T> {
    /// It is declared or imported by its name, which hides what glob imports provide.
    own: Option<Binding<T>>,
    /// From glob imports. The name is ambiguous if they differ.
    globs: Vec<Binding<T>>,
}

impl Declaration {
    /// Whether only some modules of the crate can use the name.
    pub fn is_restricted(&self) -> bool {
        matches!(self.reach, Reach::Module(_))
    }
}

impl<T> Entry<T> {
    fn new() -> Self {
        let (own, globs) = (None, Vec::new());
        Self { own, globs }
    }

    /// The meanings that nothing hides.
    fn visible(&self) -> &[Binding<T>] {
        self.own.as_ref().map_or(&self.globs, core::slice::from_ref)
    }
}

pub(crate) type Table<T> = HashMap<Symbol, Entry<T>>;

/// The names in one module.
#[derive(Debug, Clone, Default)]
pub(crate) struct Names {
    types: Table<TypeName>,
    values: Table<ValueName>,
    /// The traits that `use Trait as _` imports.
    unnamed: Vec<Binding<TraitId>>,
    /// Counts the changes of the tables.
    version: u32,
    /// The traits in all of the entries, once the imports are resolved.
    traits: HashSet<TraitId>,
}

/// Why a name that exists cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unusable {
    /// Several glob imports provide the name for different items.
    Ambiguous,
}

/// What a lookup finds: nothing, or a meaning with its visibility.
type Lookup<T> = Option<Result<(T, Reach), Unusable>>;

/// A namespace, by what its names mean.
pub(crate) trait Space: Copy + PartialEq + 'static {
    fn table(names: &Names) -> &Table<Self>
    where
        Self: Sized;
    fn table_mut(names: &mut Names) -> &mut Table<Self>
    where
        Self: Sized;
    /// What the name of the variant `index` of the enum `adt`, declared as `v`, means.
    fn variant(adt: AdtId, index: u32, v: &VariantDecl) -> Option<Self>;
    /// What `self` means after the path to a module, an enum, or a trait.
    fn parent(owner: TypeName) -> Option<Self>;
    /// What messages call the item.
    fn kind(self, sema: &Sema) -> &'static str;
    /// Where the item is declared.
    fn place(self, sema: &Sema) -> Option<Span>;
    /// What a name means that no module declares: a crate, or a type of the language.
    fn external(sema: &Sema, name: &str, from: usize) -> Option<Self>;
    /// The type of the language with this name.
    fn primitive(sema: &Sema, name: &str) -> Option<Self>;
}

impl Space for TypeName {
    fn table(names: &Names) -> &Table<Self> {
        &names.types
    }
    fn table_mut(names: &mut Names) -> &mut Table<Self> {
        &mut names.types
    }
    fn variant(adt: AdtId, index: u32, _: &VariantDecl) -> Option<Self> {
        Some(TypeName::Variant(adt, index))
    }
    fn parent(owner: TypeName) -> Option<Self> {
        Some(owner)
    }
    fn place(self, sema: &Sema) -> Option<Span> {
        match self {
            TypeName::Adt(id) => sema.adt_decl(id).ok().map(|d| d.span),
            TypeName::Alias(id) => Some(sema.generic_types[id.0 as usize].span),
            TypeName::Trait(id) => Some(sema.traits[id.0 as usize].decl.span),
            TypeName::Module(_) | TypeName::Variant(..) | TypeName::Primitive(_) => None,
        }
    }
    fn kind(self, sema: &Sema) -> &'static str {
        match self {
            TypeName::Module(m) if sema.modules[m].parent.is_none() => "crate",
            TypeName::Module(_) => "module",
            TypeName::Adt(id) => match sema.adt_decl(id).as_ref().map(|d| &d.kind) {
                Ok(GenericTypeKind::Adt {
                    body: AdtBody::Enum(_),
                    ..
                }) => "enum",
                Ok(GenericTypeKind::Adt {
                    body: AdtBody::Union(_),
                    ..
                }) => "union",
                _ => "struct",
            },
            TypeName::Alias(_) => "type alias",
            TypeName::Trait(_) => "trait",
            TypeName::Variant(..) => "variant",
            TypeName::Primitive(_) => "type",
        }
    }
    fn external(sema: &Sema, name: &str, from: usize) -> Option<Self> {
        sema.crate_named(name, from).map(TypeName::Module)
    }
    fn primitive(sema: &Sema, name: &str) -> Option<Self> {
        match name {
            "f16" => sema.f16_type().map(TypeName::Adt),
            _ => resolve::primitive_type(name).map(TypeName::Primitive),
        }
    }
}

impl Space for ValueName {
    fn table(names: &Names) -> &Table<Self> {
        &names.values
    }
    fn table_mut(names: &mut Names) -> &mut Table<Self> {
        &mut names.values
    }
    /// A variant with named fields has no constructor (Reference, `names.namespaces.kinds`).
    fn variant(adt: AdtId, index: u32, v: &VariantDecl) -> Option<Self> {
        (!matches!(v.kind, StructKind::Named(_))).then_some(ValueName::Ctor(adt, index))
    }
    fn parent(_: TypeName) -> Option<Self> {
        None
    }
    fn place(self, sema: &Sema) -> Option<Span> {
        match self {
            ValueName::Const(id) => Some(sema.item_name(Def::Const(id)).1),
            ValueName::Static(id) => Some(sema.item_name(Def::Static(id)).1),
            ValueName::Fn(def) => Some(sema.item_name(def).1),
            ValueName::Ctor(id, _) => sema.adt_decl(id).ok().map(|d| d.span),
        }
    }
    fn kind(self, sema: &Sema) -> &'static str {
        let is_tuple = |id| {
            let decl = sema.adt_decl(id);
            decl.is_ok_and(|d| matches!(&d.kind, GenericTypeKind::Adt { body: AdtBody::Struct(s), .. } if matches!(s, StructKind::Tuple(_))))
        };
        match self {
            ValueName::Const(_) => "constant",
            ValueName::Static(_) => "static",
            ValueName::Fn(_) => "function",
            ValueName::Ctor(id, _) if is_tuple(id) => "tuple struct constructor",
            ValueName::Ctor(..) => "unit struct",
        }
    }
    fn external(_: &Sema, _: &str, _: usize) -> Option<Self> {
        None
    }
    fn primitive(_: &Sema, _: &str) -> Option<Self> {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ImportKind {
    /// `use path as name`
    Name(Symbol),
    /// `use path as _`
    Unnamed,
    /// `use path::*`
    Glob,
    /// `use path::{}`
    Nothing,
}

#[derive(Debug)]
pub(super) struct Import {
    into: usize,
    path: UsePath,
    kind: ImportKind,
    reach: Reach,
    within: ExpansionId,
    /// The modules that the last attempt looked at, with their versions.
    seen: Seen,
}

/// A part of a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Name(usize),
    All,
}

/// The modules that a lookup looks at, with their versions, and the import for which it is.
#[derive(Debug, Default)]
struct Seen {
    modules: Vec<(usize, u32)>,
    import: Option<u32>,
    /// Whether the path can name unstable items.
    allows_unstable: bool,
    /// Why the first name of the path that cannot be used where the path is cannot, and what of
    /// the path the message is about.
    private: Option<(String, Part)>,
    /// The index of the name that is looked up in the path.
    index: usize,
}

impl Seen {
    fn of(import: &Import) -> Self {
        Self {
            import: import.seen.import,
            allows_unstable: import.seen.allows_unstable,
            ..Self::default()
        }
    }

    fn add(&mut self, m: usize, names: &Names) {
        if self.import.is_some() {
            self.modules.push((m, names.version));
        }
    }
}

impl Names {
    /// Sets what the glob import of `new` provides for `name`.
    fn set_glob<T: Space>(&mut self, name: Symbol, new: &[Binding<T>]) -> bool {
        let entry = T::table_mut(self).entry(name).or_insert_with(Entry::new);
        let list = &mut entry.globs;
        let import = new[0].import;
        if list.iter().filter(|b| b.import == import).eq(new) {
            return false;
        }
        list.retain(|b| b.import != import);
        list.extend_from_slice(new);
        self.version += 1;
        true
    }

    fn set_own<T: Space>(&mut self, name: Symbol, b: Binding<T>) -> bool {
        let entry = T::table_mut(self).entry(name).or_insert_with(Entry::new);
        // A declaration comes before an import of the same name, and that before the next one.
        // Such a name is an error.
        if entry.own.is_some_and(|x| x == b || x.import < b.import) {
            return false;
        }
        entry.own = Some(b);
        self.version += 1;
        true
    }
}

impl Sema {
    /// The crate that the options of the command call `name` for the crate of the module `from`.
    pub(super) fn resolve_extern_crate(&self, from: usize, name: &str) -> Option<usize> {
        let root = self.modules[from].crate_root;
        let names = self.extern_names.get(&root);
        let known = names.and_then(|names| names.roots.get(name));
        // The library has this one.
        let is_complete = names.is_some_and(|names| names.is_complete) && name != "proc_macro";
        let any = || self.extern_crates.get(name).filter(|_| !is_complete);
        known.or_else(any).copied()
    }

    /// Whether the options tell that the crate of the module `from` knows the crate `name`.
    fn is_told(&self, name: &str, from: usize) -> bool {
        let root = self.modules[from].crate_root;
        let own = self.extern_names.get(&root);
        !self.has_crate_names
            || matches!(name, "std" | "core")
            || own.is_some_and(|names| names.roots.contains_key(name))
    }

    /// Whether a path in the module `from` can begin with the crate `name`.
    pub(super) fn knows_crate(&self, name: &str, from: usize) -> bool {
        self.crate_named(name, from).is_some()
    }

    /// The crate `name` as the crate of the module `from` knows it (Reference,
    /// `names.preludes.extern`).
    fn crate_named(&self, name: &str, from: usize) -> Option<usize> {
        let root = self.modules[from].crate_root;
        let own = self.extern_names.get(&root);
        if let Some(&own) = own.and_then(|names| names.roots.get(name)) {
            return Some(own);
        }
        let found = self.resolve_extern_crate(from, name);
        match name {
            "core" => self.core_mod_id,
            "std" if !self.has_extern_std || found.is_none() => {
                self.core_mod_id.filter(|_| !self.crate_of(from).is_no_std)
            }
            _ => found,
        }
    }

    /// Whether a path that starts at the root of its crate can go on with the crate `name`. In the
    /// edition 2015 the root has only what is declared there, and the crate that `std` or `core`
    /// comes from (Reference, `names.preludes.extern.edition2018`).
    fn has_at_root(&self, name: &str, from: usize) -> bool {
        let krate = self.crate_of(from);
        let own = if krate.is_no_std { "core" } else { "std" };
        krate.edition != Edition::E2015 || name == own
    }

    /// The scope in a block whose items are in `block`. They hide the parameters around it.
    pub(super) fn scope_in_block(&self, outer: &Scope, block: usize) -> Scope {
        let mut scope = outer.clone();
        scope.mod_id = block;
        let names = &self.modules[block].names;
        for (i, p) in outer.generics.params.iter().enumerate() {
            let is_hidden = match p.const_ty() {
                Some(_) => names.values.contains_key(&p.name),
                None => names.types.contains_key(&p.name),
            };
            if is_hidden && !scope.hidden.contains(&i) {
                scope.hidden.push(i);
            }
        }
        scope
    }

    /// The module that the scope of a block is in, or `m`.
    fn module_of(&self, mut m: usize) -> usize {
        while let (true, Some(p)) = (self.modules[m].is_transparent_scope, self.modules[m].parent) {
            m = p;
        }
        m
    }

    pub(super) fn is_inside(&self, mut m: usize, outer: usize) -> bool {
        while m != outer {
            match self.modules[m].parent {
                Some(p) => m = p,
                None => return false,
            }
        }
        true
    }

    pub(super) fn reaches(&self, reach: Reach, from: usize) -> bool {
        match reach {
            Reach::Everywhere => true,
            Reach::Feature(owner, feature) => {
                let root = self.modules[from].crate_root;
                let feature = self.tys.name(feature);
                let user = self.crates.get(&root);
                root == owner || user.is_some_and(|krate| krate.features.contains(feature))
            }
            Reach::Module(m) => self.is_inside(from, m),
        }
    }

    /// The place that `reach` is limited to, if the module `from` is outside of it.
    pub(super) fn outside_of(&self, reach: Reach, from: usize) -> Option<String> {
        let Reach::Module(m) = reach else { return None };
        if self.is_inside(from, m) {
            return None;
        }
        let of = &self.modules[m];
        if Some(of.crate_root) == self.core_mod_id {
            return Some(String::from("std"));
        }
        if of.crate_root != self.modules[from].crate_root {
            return Some(self.crates.get(&of.crate_root)?.name.clone());
        }
        Some(match of.path_prefix.as_str() {
            "" => String::from("crate"),
            path => format!("crate::{path}"),
        })
    }

    /// Whether all of `inner` is in `outer`.
    pub(super) fn is_within(&self, inner: Reach, outer: Reach) -> bool {
        match (inner, outer) {
            (_, Reach::Everywhere) => true,
            // The crate of a module to which the name gets turns on the feature.
            (Reach::Module(_), Reach::Feature(..)) => true,
            (Reach::Everywhere | Reach::Feature(..), Reach::Module(_)) => false,
            (Reach::Everywhere, Reach::Feature(..)) => false,
            (Reach::Feature(_, f), Reach::Feature(_, g)) => f == g,
            (Reach::Module(m), Reach::Module(n)) => self.is_inside(m, n),
        }
    }

    /// The narrower of the two, one of which contains the other.
    pub(super) fn narrower(&self, a: Reach, b: Reach) -> Reach {
        if self.is_within(a, b) { a } else { b }
    }

    /// From where an item of the module `m` with the visibility `vis` can be used.
    pub(super) fn reach_of(&self, m: usize, vis: Vis) -> Reach {
        match vis {
            Vis::Pub => Reach::Everywhere,
            Vis::PubCrate => Reach::Module(self.modules[m].crate_root),
            Vis::Above(levels) => {
                let outer = |m: usize, _| self.modules[m].parent.map_or(m, |p| self.module_of(p));
                Reach::Module((0..levels).fold(self.module_of(m), outer))
            }
        }
    }

    /// From where an item with these attributes, declared in the module `m`, can be used.
    pub(super) fn declared(&mut self, m: usize, attrs: &[Attr], by: Decl) -> Declaration {
        let feature = feature_of(attrs, "unstable").filter(|_| by.vis == Vis::Pub);
        let reach = match feature {
            Some(name) => Reach::Feature(self.modules[m].crate_root, self.tys.symbol(&name)),
            None => self.reach_of(m, by.vis),
        };
        let within = by.within;
        Declaration { reach, within }
    }

    /// Declares `name` in the module `m`.
    pub(super) fn declare_name<T: Space>(&mut self, m: usize, name: &str, to: T, by: Declaration) {
        self.bind(m, name, to, by);
    }

    fn bind<T: Space>(
        &mut self,
        m: usize,
        name: &str,
        to: T,
        Declaration { reach, within }: Declaration,
    ) {
        let name = self.tys.symbol(name);
        let binding = Binding {
            to,
            reach,
            import: None,
            within,
        };
        let names = &mut self.modules[m].names;
        let entry = T::table_mut(names).entry(name).or_insert_with(Entry::new);
        entry.own = Some(binding);
        names.version += 1;
    }

    /// Declares the type `id` in the module `m`, and the constructor of a struct, which is as
    /// visible as its fields are.
    pub(super) fn declare_adt_name(&mut self, m: usize, name: &str, id: AdtId, by: Declaration) {
        self.declare_name(m, name, TypeName::Adt(id), by);
        let Ok(decl) = self.adt_decl(id) else {
            return;
        };
        let GenericTypeKind::Adt {
            body: AdtBody::Struct(s),
            ..
        } = &decl.kind
        else {
            return;
        };
        let fields = match s {
            StructKind::Named(_) => return,
            StructKind::Unit => &[][..],
            StructKind::Tuple(fields) => fields,
        };
        let mut reach = by.reach;
        for f in fields {
            reach = self.narrower(reach, self.reach_of(m, f.vis));
        }
        if self.non_exhaustive.contains(&id) {
            reach = self.narrower(reach, self.reach_of(m, Vis::PubCrate));
        }
        self.bind(m, name, ValueName::Ctor(id, 0), Declaration { reach, ..by });
    }

    /// Records the imports of `tree`, which are resolved when all items are declared.
    pub(super) fn declare_imports(&mut self, m: usize, tree: &UseTree, by: Declaration) {
        let Declaration { reach, within } = by;
        for (path, binds) in tree.imports() {
            let kind = match binds {
                Binds::Name(name) => ImportKind::Name(self.tys.symbol(names::written(&name))),
                Binds::Unnamed => ImportKind::Unnamed,
                Binds::Glob => ImportKind::Glob,
                Binds::Nothing => ImportKind::Nothing,
            };
            let seen = Seen {
                import: Some(self.imports.len() as u32),
                allows_unstable: path.place(0).allows_unstable(),
                ..Seen::default()
            };
            self.imports.push(Import {
                into: m,
                path,
                kind,
                reach,
                within,
                seen,
            });
        }
    }

    /// Binds the names of all imports. One is looked at again when a module changes that it has
    /// looked at.
    pub(super) fn resolve_imports(&mut self) {
        let mut imports = core::mem::take(&mut self.imports);
        loop {
            let mut changed = false;
            for import in &mut imports {
                let modules = &self.modules;
                let is_same = |&(m, version): &(usize, u32)| modules[m].names.version == version;
                let seen = &import.seen.modules;
                if seen.is_empty() || !seen.iter().all(is_same) {
                    import.seen.modules.clear();
                    changed |= self.apply_import(import);
                }
            }
            if !changed {
                break;
            }
        }
        self.imports = imports;
        for m in 0..self.modules.len() {
            let names = &self.modules[m].names;
            let mut found: Vec<TraitId> = names.unnamed.iter().map(|b| b.to).collect();
            let visible = names.types.values().flat_map(Entry::visible);
            found.extend(visible.filter_map(|b| match b.to {
                TypeName::Trait(id) => Some(id),
                _ => None,
            }));
            // An alias brings the traits that it names.
            let mut next = 0;
            while let Some(&id) = found.get(next) {
                next += 1;
                let tr = &self.traits[id.0 as usize];
                for bound in tr
                    .decl
                    .is_alias
                    .then_some(&tr.decl.bounds)
                    .into_iter()
                    .flatten()
                {
                    if let Bound::Trait(b) = bound
                        && let Some(id) = self.resolve_trait_path(&b.path, tr.mod_id)
                        && !found.contains(&id)
                    {
                        found.push(id);
                    }
                }
            }
            self.modules[m].names.traits = found.into_iter().collect();
        }
    }

    fn apply_import(&mut self, import: &mut Import) -> bool {
        let (into, id) = (import.into, import.seen.import);
        let (path, seen) = (import.path.names(), &mut import.seen);
        let within = import.within;
        let own = |reach| Binding {
            to: (),
            reach,
            import: id,
            within,
        };
        match import.kind {
            ImportKind::Nothing => false,
            ImportKind::Glob => match self.find::<TypeName>(path, into, seen) {
                Some((TypeName::Module(m), _)) if m != into => {
                    seen.add(m, &self.modules[m].names);
                    let types = self.copy_names::<TypeName>(m, into, own(import.reach));
                    let values = self.copy_names::<ValueName>(m, into, own(import.reach));
                    self.copy_unnamed(m, into, own(import.reach)) || types || values
                }
                Some((TypeName::Adt(adt), reach)) => {
                    let binding = own(self.narrower(import.reach, reach));
                    let mut changed = false;
                    for (name, ty, value) in self.names_of_variants(adt) {
                        let names = &mut self.modules[into].names;
                        changed |= names.set_glob(name, &[binding.with(ty)]);
                        if let Some(value) = value {
                            changed |= names.set_glob(name, &[binding.with(value)]);
                        }
                    }
                    changed
                }
                _ => false,
            },
            ImportKind::Unnamed => match self.find::<TypeName>(path, into, seen) {
                Some((TypeName::Trait(t), reach)) => {
                    let binding = own(self.narrower(import.reach, reach)).with(t);
                    self.add_unnamed(into, binding)
                }
                _ => false,
            },
            ImportKind::Name(name) => {
                let types = self.import_name::<TypeName>(name, import);
                self.import_name::<ValueName>(name, import) || types
            }
        }
    }

    /// The errors of the imports of a crate, or of all other crates, that find nothing. One of a
    /// macro has none.
    pub(super) fn import_errors(&self, is_own: bool) -> Vec<RustError> {
        let missing = self.macro_imports.missing.iter().filter(|_| is_own);
        let missing = missing.map(|&span| {
            let message = "imported macro not found";
            RustError::new(Phase::Sema, span, message)
        });
        let imports = self.imports.iter();
        let imports = imports.filter(|i| (self.modules[i.into].crate_root == 0) == is_own);
        let errors = imports.filter_map(|i| {
            let unclear = self.unclear_name(i);
            let unclear = unclear.or_else(|| self.repeats_name(i));
            if let Some(error) = unclear.or_else(|| self.imports_itself(i)) {
                return Some(error);
            }
            let mac = self.macro_imports.get(&i.path);
            if mac.is_some_and(|mac| mac.is_repeated) {
                return Some(self.repeated(i, None));
            }
            let failed = match i.kind {
                _ if mac.is_some() => return self.widens(i),
                ImportKind::Name(_) | ImportKind::Unnamed => {
                    let Some(as_type) = self.failure::<TypeName>(i) else {
                        return self.widens(i);
                    };
                    let Some(as_value) = self.failure::<ValueName>(i) else {
                        return self.widens(i);
                    };
                    if as_type.private.is_some() {
                        as_type
                    } else {
                        as_value
                    }
                }
                ImportKind::Glob | ImportKind::Nothing => match self.failure::<TypeName>(i) {
                    Some(failed) => failed,
                    None => return self.has_no_names(i),
                },
            };
            let path = i.path.names();
            let (message, span) = match failed.private {
                Some((why, Part::Name(index))) => (why, i.path.place(index)),
                Some((why, Part::All)) => (why, i.path.place_up_to(path.len() - 1)),
                None => {
                    // `self` cannot follow the name before it.
                    let is_self = failed.index > 0 && path[failed.index] == "self";
                    let index = failed.index - usize::from(is_self);
                    // The root is no name.
                    let is_root = path[index].is_empty() || path[index] == names::ROOT;
                    let index = index + usize::from(is_root && path.len() > 1);
                    let is_named = matches!(i.kind, ImportKind::Name(_) | ImportKind::Unnamed);
                    let is_whole = index == path.len() - 1 && is_named;
                    let span = match is_whole {
                        true => i.path.place_up_to(index),
                        false => i.path.place(index),
                    };
                    let from = usize::from(path[0] == names::ROOT);
                    let path = names::path(&path[from..=index]);
                    (format!("unresolved import `{path}`"), span)
                }
            };
            Some(RustError::new(Phase::Sema, span, message))
        });
        errors.chain(missing).collect()
    }

    /// The error for a name in the path of an import that can mean several things.
    fn unclear_name(&self, i: &Import) -> Option<RustError> {
        let path = i.path.names();
        let mac = self.macro_imports.get(&i.path);
        if mac.is_some_and(|mac| mac.is_unclear) {
            let message = format!("`{}` is ambiguous", names::written(&path[0]));
            return Some(RustError::new(Phase::Sema, i.path.place(0), message));
        }
        let is_single = path.len() == 1;
        let first = usize::from(path[0] == names::ROOT && !is_single);
        let is_open = self.is_unclear::<TypeName>(i, first)
            || is_single && self.is_unclear::<ValueName>(i, first);
        let index = match is_open {
            true => first,
            false => {
                let seen = &mut Seen::of(i);
                let found = self.lookup::<TypeName>(path, i.into, seen);
                let is_type = matches!(found, Some(Err(Unusable::Ambiguous)));
                let is_value = || {
                    let found = self.lookup::<ValueName>(path, i.into, &mut Seen::default());
                    matches!(found, Some(Err(Unusable::Ambiguous)))
                };
                if !is_type && !is_value() {
                    return None;
                }
                seen.index
            }
        };
        let message = format!("`{}` is ambiguous", names::written(&path[index]));
        Some(RustError::new(Phase::Sema, i.path.place(index), message))
    }

    /// Whether the name `first` of the path of an import, which is looked up in the scopes around
    /// it, can mean several things (Reference, `names.resolution.expansion.imports.ambiguity`).
    fn is_unclear<T: Space>(&self, i: &Import, first: usize) -> bool {
        let (path, from) = (i.path.names(), i.into);
        let name = names::written(&path[first]);
        if names::is_path_root(&path[first]) {
            return false;
        }
        let mut scope = Some(from);
        if first > 0 {
            scope = Some(self.modules[from].crate_root);
        }
        let symbol = self.tys.find_symbol(name);
        let mut found: Vec<(T, bool, ExpansionId)> = Vec::new();
        while let Some(m) = scope {
            let module = &self.modules[m];
            scope = module.parent.filter(|_| module.is_transparent_scope);
            let entry = symbol.and_then(|s| T::table(&module.names).get(&s));
            let usable = |b: &&Binding<T>| {
                (b.import.is_none() || b.import != i.seen.import) && self.reaches(b.reach, from)
            };
            let own = entry.iter().flat_map(|e| &e.own).filter(usable);
            found.extend(own.map(|b| (b.to, false, b.within)));
            let globs = entry.iter().flat_map(|e| &e.globs).filter(usable);
            found.extend(globs.map(|b| (b.to, true, b.within)));
        }
        let mut add = |t: T| found.push((t, false, ExpansionId::default()));
        let external = match first {
            0 => self.extern_prelude(name, from),
            _ => T::external(self, name, from),
        };
        external.filter(|_| self.is_told(name, from)).map(&mut add);
        if first == 0 {
            let prelude = self.prelude_of(from);
            let seen = &mut Seen::default();
            let known = prelude.and_then(|m| self.in_module::<T>(m, name, from, seen));
            known.and_then(Result::ok).map(|r| r.0).map(&mut add);
            T::primitive(self, name).map(&mut add);
        }
        let Some((&(to, by_glob, within), others)) = found.split_first() else {
            return false;
        };
        let expansions = &self.sources.expansions;
        let mut others = others.iter().filter(|c| c.0 != to);
        others.any(|c| by_glob || !expansions.hides(within, c.2, i.within))
    }

    /// The error for a module that imports all names from itself.
    fn imports_itself(&self, i: &Import) -> Option<RustError> {
        let ImportKind::Glob = i.kind else {
            return None;
        };
        let path = i.path.names();
        let from = self.find::<TypeName>(path, i.into, &mut Seen::default())?;
        if !matches!(from.0, TypeName::Module(m) if m == i.into) {
            return None;
        }
        let message = format!("unresolved import `{}::*`", names::path(path));
        Some(RustError::new(Phase::Sema, i.path.place(0), message))
    }

    /// The error for an import by a name that the module declares or that an earlier import has
    /// (Reference, `items.use.restrictions`).
    fn repeats_name(&self, i: &Import) -> Option<RustError> {
        let ImportKind::Name(name) = i.kind else {
            return None;
        };
        let as_type = self.earlier::<TypeName>(i, name);
        let as_value = || self.earlier::<ValueName>(i, name);
        let other = as_type.or_else(as_value)?;
        Some(self.repeated(i, Some(other)))
    }

    /// The error for an import by a name that is also at `other`, at the later one of the two.
    fn repeated(&self, i: &Import, other: Option<Span>) -> RustError {
        let own = i.path.place_up_to(i.path.names().len() - 1);
        let span = other.filter(|other| other.start() > own.start());
        let name = match i.kind {
            ImportKind::Name(name) => names::written(self.tys.name(name)),
            _ => "_",
        };
        let message = format!("the name `{name}` is defined multiple times");
        RustError::new(Phase::Sema, span.unwrap_or(own), message)
    }

    /// The error for all names, or none, from something that is no module and no enum.
    fn has_no_names(&self, i: &Import) -> Option<RustError> {
        let path = i.path.names();
        let (to, _) = self.find::<TypeName>(path, i.into, &mut Seen::default())?;
        let message = match to {
            TypeName::Module(_) => return None,
            _ if to.kind(self) == "enum" => return None,
            TypeName::Trait(_) if i.kind == ImportKind::Nothing => return None,
            TypeName::Trait(_) => String::from("`use` associated items of traits is unstable"),
            _ => {
                let from = usize::from(path[0] == names::ROOT);
                format!("unresolved import `{}`", names::path(&path[from..]))
            }
        };
        let span = i.path.place(path.len() - 1);
        Some(RustError::new(Phase::Sema, span, message))
    }

    /// The error for an import that can be used where none of the things can be that it names
    /// (E0364, E0365).
    fn widens(&self, i: &Import) -> Option<RustError> {
        let as_type = self.wider_than::<TypeName>(i);
        let as_value = self.wider_than::<ValueName>(i);
        let mac = self.macro_imports.get(&i.path);
        let root = Reach::Module(self.modules[i.into].crate_root);
        let as_macro = mac.map(|mac| mac.is_wider.then_some(root));
        let found = [as_type, as_value, as_macro].into_iter().flatten();
        let limits: Option<Vec<Reach>> = found.collect();
        let limits = limits.filter(|limits| !limits.is_empty())?;
        let path = i.path.names();
        let last = path.len() - 1;
        let index = last - usize::from(last > 0 && path[last] == "self");
        let why = match limits.contains(&root) {
            true => "only public within the crate, and cannot be re-exported outside",
            false => "private, and cannot be re-exported",
        };
        let message = format!("`{}` is {why}", names::written(&path[index]));
        Some(RustError::new(
            Phase::Sema,
            i.path.place_up_to(last),
            message,
        ))
    }

    /// What limits the use of the item that the import finds, if it finds one, if the import can
    /// be used in other places, too.
    fn wider_than<T: Space>(&self, i: &Import) -> Option<Option<Reach>> {
        let seen = &mut Seen::of(i);
        let (_, reach) = self.find::<T>(i.path.names(), i.into, seen)?;
        let is_limited = matches!(reach, Reach::Module(_)) && !self.is_within(i.reach, reach);
        Some(is_limited.then_some(reach))
    }

    /// What the names that other crates can use in the module `m` mean.
    pub(super) fn public_names<T: Space>(&self, m: usize) -> Vec<T> {
        let entries = T::table(&self.modules[m].names).values();
        let all = entries.flat_map(|entry| entry.visible());
        let public = all.filter(|b| !matches!(b.reach, Reach::Module(_)));
        public.map(|b| b.to).collect()
    }

    /// Whether other crates can use an item of the module `m` with the visibility `vis`.
    pub(super) fn is_public_name(&self, m: usize, vis: Vis) -> bool {
        self.reach_of(m, vis) == Reach::Everywhere
    }

    /// From where the type `adt` can be used by its name.
    pub(super) fn reach_of_adt(&self, adt: AdtId) -> Reach {
        let find = || {
            let decl = self.adt_decl(adt).ok()?;
            let name = self.tys.find_symbol(&decl.name)?;
            let own = self.modules[decl.mod_id].names.types.get(&name)?.own?;
            (own.to == TypeName::Adt(adt)).then_some(own.reach)
        };
        find().unwrap_or(Reach::Everywhere)
    }

    pub(super) fn reach_of_trait(&self, id: TraitId) -> Reach {
        let find = || {
            let of = &self.traits[id.0 as usize];
            let name = self.tys.find_symbol(&of.decl.name)?;
            let own = self.modules[of.mod_id].names.types.get(&name)?.own?;
            (own.to == TypeName::Trait(id)).then_some(own.reach)
        };
        find().unwrap_or(Reach::Everywhere)
    }

    /// The place of what else has the name in the namespace, if the import finds something there.
    fn earlier<T: Space>(&self, i: &Import, name: Symbol) -> Option<Span> {
        let x = T::table(&self.modules[i.into].names).get(&name)?.own?;
        if x.import == i.seen.import || self.failure::<T>(i).is_some() {
            return None;
        }
        Some(x.to.place(self).unwrap_or(Span::DUMMY))
    }

    /// How far the lookup of an import gets, unless it finds something that can be used.
    fn failure<T: Space>(&self, i: &Import) -> Option<Seen> {
        let mut seen = Seen::of(i);
        let found = self.lookup::<T>(i.path.names(), i.into, &mut seen);
        (found.is_none() || seen.private.is_some()).then_some(seen)
    }

    fn import_name<T: Space>(&mut self, name: Symbol, import: &mut Import) -> bool {
        let path = import.path.names();
        let Some((to, reach)) = self.find::<T>(path, import.into, &mut import.seen) else {
            return false;
        };
        let reach = self.narrower(import.reach, reach);
        let binding = Binding {
            to,
            reach,
            import: import.seen.import,
            within: import.within,
        };
        self.modules[import.into].names.set_own(name, binding)
    }

    fn add_unnamed(&mut self, m: usize, b: Binding<TraitId>) -> bool {
        let names = &mut self.modules[m].names;
        let is_new = !names.unnamed.contains(&b);
        if is_new {
            names.unnamed.push(b);
            names.version += 1;
        }
        is_new
    }

    fn copy_unnamed(&mut self, from: usize, into: usize, glob: Binding<()>) -> bool {
        let traits = self.modules[from].names.unnamed.clone();
        let mut changed = false;
        for b in traits {
            if self.reaches(b.reach, into) {
                let reach = self.narrower(glob.reach, b.reach);
                changed |= self.add_unnamed(into, Binding { reach, ..glob }.with(b.to));
            }
        }
        changed
    }

    /// Adds the names of the module `from` that can be used in `into` to those of `into`.
    fn copy_names<T: Space>(&mut self, from: usize, into: usize, glob: Binding<()>) -> bool {
        let table = T::table(&self.modules[from].names);
        let copy = |b: &Binding<T>| {
            let reach = self.narrower(glob.reach, b.reach);
            Binding { reach, ..glob }.with(b.to)
        };
        let mut copied: Vec<(Symbol, Binding<T>)> = Vec::with_capacity(table.len());
        for (&name, entry) in table {
            let usable = entry.visible().iter();
            let usable = usable.filter(|b| self.reaches(b.reach, into));
            copied.extend(usable.map(|b| (name, copy(b))));
        }
        let names = &mut self.modules[into].names;
        let mut changed = false;
        let mut of_name = Vec::new();
        for same in copied.chunk_by(|a, b| a.0 == b.0) {
            of_name.clear();
            for (_, b) in same {
                if !of_name.iter().any(|x: &Binding<T>| x.to == b.to) {
                    of_name.push(*b);
                }
            }
            changed |= names.set_glob(same[0].0, &of_name);
        }
        changed
    }

    /// The names of the variants of an enum, with what they mean.
    fn names_of_variants(&mut self, adt: AdtId) -> Vec<(Symbol, TypeName, Option<ValueName>)> {
        let Ok(decl) = self.adt_decl(adt) else {
            return Vec::new();
        };
        let GenericTypeKind::Adt {
            body: AdtBody::Enum(e),
            ..
        } = &decl.kind
        else {
            return Vec::new();
        };
        let variants = e.iter().zip(0..).filter_map(|(v, i)| {
            let ty = TypeName::variant(adt, i, v)?;
            Some((self.tys.symbol(&v.name), ty, ValueName::variant(adt, i, v)))
        });
        variants.collect()
    }

    /// What `name` means in the module `m`, seen from the module `from`.
    fn in_module<T: Space>(&self, m: usize, name: &str, from: usize, seen: &mut Seen) -> Lookup<T> {
        let names = &self.modules[m].names;
        seen.add(m, names);
        let entry = T::table(names).get(&self.tys.find_symbol(name)?)?;
        // An import does not find itself.
        let is_other = |b: &&Binding<T>| b.import.is_none() || b.import != seen.import;
        let found = match entry.own.as_ref().filter(is_other) {
            Some(b) => b,
            None => {
                let mut usable = entry.globs.iter();
                let mut usable = usable.by_ref().filter(|b| self.reaches(b.reach, from));
                let first = usable.next().or(entry.globs.first())?;
                let mut widest = first;
                for b in usable {
                    if b.to != first.to {
                        return Some(Err(Unusable::Ambiguous));
                    }
                    if !self.is_within(b.reach, widest.reach) {
                        widest = b;
                    }
                }
                widest
            }
        };
        let is_free = seen.allows_unstable && matches!(found.reach, Reach::Feature(..));
        if seen.private.is_none() && !is_free && !self.reaches(found.reach, from) {
            seen.private = Some(match found.reach {
                Reach::Feature(_, name) => (unstable::use_of(self.tys.name(name)), Part::All),
                _ => {
                    let kind = found.to.kind(self);
                    let import = found.import.map_or("", |_| " import");
                    let why = format!("{kind}{import} `{name}` is private");
                    (why, Part::Name(seen.index))
                }
            });
        }
        Some(Ok((found.to, found.reach)))
    }

    /// What `name` means that no module declares, as the first name of a path in `from`.
    fn extern_prelude<T: Space>(&self, name: &str, from: usize) -> Option<T> {
        match self.modules[from].has_no_prelude {
            true => None,
            false => T::external(self, name, from),
        }
    }

    /// What a plain name means: it is looked up in the blocks around it, in the module, among
    /// the crates, in the prelude, and among the primitive types.
    fn lexical<T: Space>(&self, name: &str, from: usize, seen: &mut Seen) -> Lookup<T> {
        let mut m = from;
        loop {
            if let Some(found) = self.in_module(m, name, from, seen) {
                return Some(found);
            }
            let scope = &self.modules[m];
            match (scope.is_transparent_scope, scope.parent) {
                (true, Some(p)) => m = p,
                _ => break,
            }
        }
        let own = |t| Ok((t, Reach::Everywhere));
        if let Some(t) = self.extern_prelude(name, from) {
            return Some(own(t));
        }
        if let Some(prelude) = self.prelude_of(from) {
            let found = self.in_module(prelude, name, from, seen);
            let is_private = |r: &(T, Reach)| !self.reaches(r.1, from);
            match found {
                // The prelude can have the constructor of a type for the library only.
                Some(Ok(r)) if is_private(&r) => seen.private = None,
                Some(found) => return Some(found),
                None => {}
            }
        }
        T::primitive(self, name).map(own)
    }

    /// What the import of `path` can take. It leaves out a namespace where the name is private.
    fn find<T: Space>(&self, path: &[String], from: usize, seen: &mut Seen) -> Option<(T, Reach)> {
        seen.private = None;
        let found = self.lookup(path, from, seen)?.ok()?;
        seen.private.is_none().then_some(found)
    }

    fn lookup<T: Space>(&self, path: &[String], from: usize, seen: &mut Seen) -> Lookup<T> {
        let everywhere = |t| Some(Ok((t, Reach::Everywhere)));
        // A path that the compiler makes reaches what every module of the library does.
        let from = match path.first() {
            Some(first) if first == names::LIBRARY => self.core_mod_id?,
            _ => from,
        };
        if let Some(m) = self.module_path(path, from) {
            return T::parent(TypeName::Module(m)).and_then(everywhere);
        }
        let (name, owner) = path.split_last()?;
        let name = names::written(name);
        let owner = match owner {
            [] => return self.lexical(name, from, seen),
            [root] if root.is_empty() => return everywhere(T::external(self, name, from)?),
            [root] if root == names::ROOT => {
                let root = self.modules[from].crate_root;
                let found = self.in_module(root, name, from, seen);
                let external = || everywhere(T::external(self, name, from)?);
                return found.or_else(|| external().filter(|_| self.has_at_root(name, from)));
            }
            owner => match self.lookup::<TypeName>(owner, from, seen)? {
                Ok((t, _)) => t,
                Err(e) => return Some(Err(e)),
            },
        };
        seen.index = path.len() - 1;
        if name == "self" {
            let is_parent = matches!(owner, TypeName::Module(_) | TypeName::Trait(_))
                || owner.kind(self) == "enum";
            return T::parent(owner).filter(|_| is_parent).and_then(everywhere);
        }
        match owner {
            TypeName::Module(m) => self.in_module(m, name, from, seen),
            TypeName::Adt(adt) => {
                let decl = self.adt_decl(adt).ok()?;
                let index = decl.variant(name)?;
                let GenericTypeKind::Adt {
                    body: AdtBody::Enum(e),
                    ..
                } = &decl.kind
                else {
                    return None;
                };
                let variant = T::variant(adt, index, &e[index as usize])?;
                Some(Ok((variant, self.reach_of_adt(adt))))
            }
            _ => None,
        }
    }

    /// The module that a path of `crate`, `self`, and `super` means.
    fn module_path(&self, path: &[String], from: usize) -> Option<usize> {
        let mut m = match path.first()?.as_str() {
            "crate" | names::ROOT => self.modules[from].crate_root,
            "self" => self.module_of(from),
            "super" => self.module_of(self.modules[self.module_of(from)].parent?),
            names::LIBRARY => self.core_mod_id?,
            first => {
                let key = names::crate_key(first)?;
                let library = matches!(key, "std" | "core" | "alloc").then_some(self.core_mod_id);
                let found = self.extern_crates.get(key).copied();
                found.or(library.flatten())?
            }
        };
        for name in &path[1..] {
            match name.as_str() {
                "super" => m = self.module_of(self.modules[m].parent?),
                "self" => {}
                _ => return None,
            }
        }
        Some(m)
    }

    /// What `path` means in the module `from`, or nothing if modules and enums do not tell it.
    pub(crate) fn meaning<T: Space>(
        &self,
        path: &[String],
        from: usize,
        span: Span,
    ) -> Result<Option<T>, RustError> {
        let seen = &mut Seen {
            allows_unstable: span.allows_unstable(),
            ..Seen::default()
        };
        let (message, part) = match (self.lookup(path, from, seen), seen.private.take()) {
            (None, _) => return Ok(None),
            // An item of the place where a `macro` item is declared can be private.
            (Some(Ok((t, _))), Some(_)) if path.iter().any(|n| names::is_item(n)) => {
                return Ok(Some(t));
            }
            (Some(Ok((t, _))), None) => return Ok(Some(t)),
            (Some(Ok(_)), Some(private)) => private,
            (Some(Err(Unusable::Ambiguous)), _) => {
                let name = path.last().map_or("", |n| names::written(n));
                let last = Part::Name(path.len().saturating_sub(1));
                (format!("`{name}` is ambiguous"), last)
            }
        };
        let span = match part {
            Part::Name(index) => self.sources.segment(span, index),
            Part::All => span,
        };
        Err(RustError::new(Phase::Sema, span, message))
    }

    /// [`Self::meaning`] where another lookup of the same path reports the errors.
    pub(crate) fn name_if_usable<T: Space>(&self, path: &[String], from: usize) -> Option<T> {
        let found = self.lookup(path, from, &mut Seen::default());
        found?.ok().map(|(t, _)| t)
    }

    /// The item `name` of the module `module` of the library.
    pub(crate) fn library_name<T: Space>(&self, module: &str, name: &str) -> Option<T> {
        let core = self.core_mod_id?;
        let path = [
            String::from("crate"),
            String::from(module),
            String::from(name),
        ];
        let found = self.lookup(&path, core, &mut Seen::default())?.ok();
        found.map(|(t, _)| t)
    }

    /// The module `name` that the module `m` itself declares.
    pub(super) fn own_module(&self, m: usize, name: &str) -> Option<usize> {
        let symbol = self.tys.find_symbol(name)?;
        match self.modules[m].names.types.get(&symbol)?.own?.to {
            TypeName::Module(m) => Some(m),
            _ => None,
        }
    }

    /// Whether `name` has a meaning in the module or the block `m` itself.
    pub(crate) fn has_name<T: Space>(&self, m: usize, name: &str) -> bool {
        let table = T::table(&self.modules[m].names);
        let symbol = self.tys.find_symbol(name);
        symbol.is_some_and(|s| table.contains_key(&s))
    }

    /// Whether the module declares or imports the trait.
    pub(crate) fn has_trait(&self, m: usize, id: TraitId) -> bool {
        self.modules[m].names.traits.contains(&id)
    }
}

impl<T> Binding<T> {
    fn with<U>(self, to: U) -> Binding<U> {
        Binding {
            to,
            reach: self.reach,
            import: self.import,
            within: self.within,
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::collections::BTreeSet;
    use alloc::rc::Rc;
    use alloc::string::String;
    use alloc::vec::Vec;

    use super::{Binding, Reach, Space, TypeName, ValueName};
    use crate::rust::sema::{Sema, SemaConfig};
    use crate::rust::tests::reference;
    use crate::rust::{CompileOptions, parse_source};

    /// The paths of the names that every crate can use in the module `m` and those in it.
    fn paths(sema: &Sema, m: usize, path: &str, seen: &mut Vec<usize>, out: &mut BTreeSet<String>) {
        fn of<T: Space>(sema: &Sema, m: usize) -> Vec<(String, T)> {
            let table = T::table(&sema.modules[m].names).iter();
            let named = table.filter_map(|(&name, entry)| {
                let Binding { to, reach, .. } = *entry.visible().first()?;
                let name = String::from(sema.tys.name(name));
                (reach == Reach::Everywhere && !name.contains('$')).then_some((name, to))
            });
            named.collect()
        }
        seen.push(m);
        for (name, to) in of::<TypeName>(sema, m) {
            let path = alloc::format!("{path}::{name}");
            match to {
                TypeName::Module(inner) if !seen.contains(&inner) => {
                    paths(sema, inner, &path, seen, out);
                }
                _ => {}
            }
            out.insert(path);
        }
        for (name, _) in of::<ValueName>(sema, m) {
            out.insert(alloc::format!("{path}::{name}"));
        }
        seen.pop();
    }

    /// Those of the `paths` that the reference cannot import by the name that `spelled` gives.
    fn unknown_to_the_reference(paths: &[String], spelled: impl Fn(&str) -> String) -> Vec<String> {
        let import = |path: &String| alloc::format!("use {} as _;\n", spelled(path));
        let imports: String = paths.iter().map(import).collect();
        let source = imports + "extern crate alloc;\nextern crate proc_macro;\n";
        let result = reference::check(&source, None, &[]);
        let (errors, mut is_unresolved) = (result.err().unwrap_or_default(), false);
        let mut lines = BTreeSet::new();
        for line in errors.lines() {
            if line.starts_with("error") {
                is_unresolved = ["E0432", "E0433", "E0603"].iter().any(|e| line.contains(e));
            } else if let Some((_, place)) = line.split_once("--> ")
                && is_unresolved
            {
                // The places of notes follow that of the error.
                is_unresolved = false;
                let line = place.split(':').rev().nth(1).unwrap();
                lines.insert(line.parse::<usize>().unwrap() - 1);
            }
        }
        lines.into_iter().map(|i| paths[i].clone()).collect()
    }

    /// Lists the public names of the bundled library that the reference compiler lacks.
    #[test]
    fn the_reference_has_the_public_names_of_the_bundled_library() {
        if !reference::requested() {
            return;
        }
        let graph = parse_source("fn main() {}", &CompileOptions::default()).unwrap();
        let mut sema = Sema::new(Rc::clone(&graph.sources), SemaConfig::default());
        sema.declare_items(graph).unwrap();
        let mut all = BTreeSet::new();
        paths(
            &sema,
            sema.core_mod_id.unwrap(),
            "std",
            &mut Vec::new(),
            &mut all,
        );
        assert!(all.len() > 1000, "{} names", all.len());
        // One module stands in for those of several crates.
        let mut lacking: Vec<String> = all.into_iter().collect();
        for krate in ["std::", "core::", "alloc::", ""] {
            let found = |path: &str| alloc::format!("{krate}{}", &path["std::".len()..]);
            lacking = unknown_to_the_reference(&lacking, found);
        }
        // The compiler makes a program that calls it.
        lacking.retain(|path| path != "std::proc_macro::bridge::serve");
        assert!(lacking.is_empty(), "{lacking:#?}");
    }
}
