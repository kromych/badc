//! The names in modules, and the paths that they make up.
//!
//! A module has a table of names for each namespace. A name is declared there, imported by its
//! name, or provided by glob imports, whose names give way to the others.

use crate::hash::{HashMap, HashSet};

use super::constant::ConstId;
use super::typeck::defs::{Def, Scope};
use super::typeck::ty::{AdtId, Symbol};
use super::*;
use crate::rust::names;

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
    /// The module and those in it.
    Module(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Binding<T> {
    to: T,
    reach: Reach,
    /// The import that made it.
    import: Option<u32>,
}

/// What a name means in a module.
#[derive(Debug, Clone)]
pub(crate) struct Entry<T> {
    /// It is declared or imported by its name, which hides what glob imports provide.
    own: Option<Binding<T>>,
    /// From glob imports. The name is ambiguous if they differ.
    globs: Vec<Binding<T>>,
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
}

#[derive(Debug)]
pub(super) struct Import {
    into: usize,
    path: UsePath,
    kind: ImportKind,
    reach: Reach,
    /// The modules that the last attempt looked at, with their versions.
    seen: Seen,
}

/// The modules that a lookup looks at, with their versions, and the import for which it is.
#[derive(Debug, Default)]
struct Seen {
    modules: Vec<(usize, u32)>,
    import: Option<u32>,
    /// What the first name of the path is that cannot be used where the path is, and its index.
    private: Option<(String, usize)>,
    /// The index of the name that is looked up in the path.
    index: usize,
}

impl Seen {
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

    /// The crate `name` as the crate of the module `from` knows it.
    fn crate_named(&self, name: &str, from: usize) -> Option<usize> {
        let root = self.modules[from].crate_root;
        let own = self.extern_names.get(&root);
        if let Some(&own) = own.and_then(|names| names.roots.get(name)) {
            return Some(own);
        }
        let found = self.resolve_extern_crate(from, name);
        match name {
            "core" => self.core_mod_id,
            "std" if !self.has_extern_std || found.is_none() => self.core_mod_id,
            "alloc" if !self.has_extern_alloc || found.is_none() => self.core_mod_id,
            _ => found,
        }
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

    fn is_inside(&self, mut m: usize, outer: usize) -> bool {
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
            Reach::Module(m) => self.is_inside(from, m),
        }
    }

    /// The narrower of the two, one of which contains the other.
    fn narrower(&self, a: Reach, b: Reach) -> Reach {
        match (a, b) {
            (Reach::Everywhere, r) | (r, Reach::Everywhere) => r,
            (Reach::Module(m), Reach::Module(n)) if self.is_inside(m, n) => a,
            _ => b,
        }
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

    pub(super) fn declare_name<T: Space>(&mut self, m: usize, name: &str, to: T, reach: Reach) {
        let name = self.tys.symbol(name);
        let import = None;
        let binding = Binding { to, reach, import };
        let names = &mut self.modules[m].names;
        let entry = T::table_mut(names).entry(name).or_insert_with(Entry::new);
        entry.own = Some(binding);
        names.version += 1;
    }

    /// Declares the type `id` in the module `m`, and the constructor of a struct, which is as
    /// visible as its fields are.
    pub(super) fn declare_adt_name(&mut self, m: usize, name: &str, id: AdtId, vis: Vis) {
        let reach = self.reach_of(m, vis);
        self.declare_name(m, name, TypeName::Adt(id), reach);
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
        let mut reach = reach;
        for f in fields {
            reach = self.narrower(reach, self.reach_of(m, f.vis));
        }
        if self.non_exhaustive.contains(&id) {
            reach = self.narrower(reach, self.reach_of(m, Vis::PubCrate));
        }
        self.declare_name(m, name, ValueName::Ctor(id, 0), reach);
    }

    /// Records the imports of `tree`, which are resolved when all items are declared.
    pub(super) fn declare_imports(&mut self, m: usize, tree: &UseTree, vis: Vis) {
        let reach = self.reach_of(m, vis);
        for (path, binds) in tree.imports() {
            let kind = match binds {
                Binds::Name(name) => ImportKind::Name(self.tys.symbol(names::written(&name))),
                Binds::Unnamed => ImportKind::Unnamed,
                Binds::Glob => ImportKind::Glob,
            };
            let import = Some(self.imports.len() as u32);
            self.imports.push(Import {
                into: m,
                path,
                kind,
                reach,
                seen: Seen {
                    import,
                    ..Seen::default()
                },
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
        let own = |reach| Binding {
            to: (),
            reach,
            import: id,
        };
        match import.kind {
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
        let imports = self.imports.iter();
        let imports = imports.filter(|i| (self.modules[i.into].crate_root == 0) == is_own);
        let errors = imports.filter_map(|i| {
            if let Some(error) = self.repeats_name(i).or_else(|| self.imports_itself(i)) {
                return Some(error);
            }
            if self.macro_imports.has(&i.path) {
                return None;
            }
            let failed = match i.kind {
                ImportKind::Name(_) | ImportKind::Unnamed => {
                    let as_type = self.failure::<TypeName>(i)?;
                    let as_value = self.failure::<ValueName>(i)?;
                    if as_type.private.is_some() {
                        as_type
                    } else {
                        as_value
                    }
                }
                ImportKind::Glob => self.failure::<TypeName>(i)?,
            };
            let path = i.path.names();
            let (message, span) = match failed.private {
                Some((what, index)) => (format!("{what} is private"), i.path.place(index)),
                None => {
                    // `self` cannot follow the name before it.
                    let is_self = failed.index > 0 && path[failed.index] == "self";
                    let index = failed.index - usize::from(is_self);
                    // The root is no name.
                    let is_root = path[index].is_empty() || path[index] == names::ROOT;
                    let index = index + usize::from(is_root && path.len() > 1);
                    let is_whole = index == path.len() - 1 && !matches!(i.kind, ImportKind::Glob);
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
        errors.collect()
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
        let own = i.path.place(i.path.names().len() - 1);
        let as_type = self.earlier::<TypeName>(i, name);
        let as_value = || self.earlier::<ValueName>(i, name);
        let other = as_type.or_else(as_value)?;
        let name = names::written(self.tys.name(name));
        let message = format!("the name `{name}` is defined multiple times");
        let span = if other.start() > own.start() {
            other
        } else {
            own
        };
        Some(RustError::new(Phase::Sema, span, message))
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
        let mut seen = Seen {
            import: i.seen.import,
            ..Seen::default()
        };
        let found = self.lookup::<T>(i.path.names(), i.into, &mut seen);
        (found.is_none() || seen.private.is_some()).then_some(seen)
    }

    fn import_name<T: Space>(&mut self, name: Symbol, import: &mut Import) -> bool {
        let path = import.path.names();
        let Some((to, reach)) = self.find::<T>(path, import.into, &mut import.seen) else {
            return false;
        };
        let reach = self.narrower(import.reach, reach);
        let import_id = import.seen.import;
        self.modules[import.into].names.set_own(
            name,
            Binding {
                to,
                reach,
                import: import_id,
            },
        )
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
                if usable.any(|b| b.to != first.to) {
                    return Some(Err(Unusable::Ambiguous));
                }
                first
            }
        };
        if seen.private.is_none() && !self.reaches(found.reach, from) {
            let import = if found.import.is_some() {
                " import"
            } else {
                ""
            };
            let what = format!("{}{import} `{name}`", found.to.kind(self));
            seen.private = Some((what, seen.index));
        }
        Some(Ok((found.to, found.reach)))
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
        if let Some(t) = T::external(self, name, from) {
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
                return found.or_else(|| everywhere(T::external(self, name, from)?));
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
                everywhere(T::variant(adt, index, &e[index as usize])?)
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
        let seen = &mut Seen::default();
        let mut index = path.len().saturating_sub(1);
        let message = match (self.lookup(path, from, seen), &seen.private) {
            (None, _) => return Ok(None),
            // An item of the place where a `macro` item is declared can be private.
            (Some(Ok((t, _))), Some(_)) if path.iter().any(|n| names::is_item(n)) => {
                return Ok(Some(t));
            }
            (Some(Ok((t, _))), None) => return Ok(Some(t)),
            (Some(Ok(_)), Some((what, at))) => {
                index = *at;
                format!("{what} is private")
            }
            (Some(Err(Unusable::Ambiguous)), _) => {
                let name = path.last().map_or("", |n| names::written(n));
                format!("`{name}` is ambiguous")
            }
        };
        let span = self.sources.segment(span, index);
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
