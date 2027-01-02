//! Abstract Syntax Tree for the Rust frontend.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

pub use super::attr::*;
use super::call_kind::CallKind;
use super::diag::RustError;
use super::expansions::ExpansionId;
use super::image::{Stored, StoredPart};
use super::limit::RecursionLimit;
use super::links::{GivenLink, NativeLink};
use super::lints::AllowedLints;
use super::names;
use super::parser::{Deferred, LaterPart};
use super::span::{Edition, Span};
use super::target_features::TargetFeatures;
use super::token::{FloatSuffix, IntSuffix};

/// Heap-boxed vector stored as a single nullable pointer (8 bytes on 64-bit),
/// avoiding heap allocation when empty while dereferencing directly to `&[T]`.
#[allow(clippy::box_collection)]
#[derive(Debug, Clone)]
pub struct ThinVec<T>(Option<Box<Vec<T>>>);

impl<T> Default for ThinVec<T> {
    #[inline]
    fn default() -> Self {
        Self(None)
    }
}

impl<T> ThinVec<T> {
    #[inline]
    pub const fn new() -> Self {
        Self(None)
    }

    #[inline]
    pub fn from_vec(v: Vec<T>) -> Self {
        if v.is_empty() {
            Self(None)
        } else {
            Self(Some(Box::new(v)))
        }
    }

    #[inline]
    pub fn into_vec(self) -> Vec<T> {
        match self.0 {
            Some(v) => *v,
            None => Vec::new(),
        }
    }

    #[inline]
    pub fn as_slice(&self) -> &[T] {
        match &self.0 {
            Some(v) => v.as_slice(),
            None => &[],
        }
    }

    #[inline]
    pub fn push(&mut self, item: T) {
        self.0
            .get_or_insert_with(|| Box::new(Vec::new()))
            .push(item);
    }
}

impl<T> core::ops::Deref for ThinVec<T> {
    type Target = [T];

    #[inline]
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T> core::ops::DerefMut for ThinVec<T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut [T] {
        match &mut self.0 {
            Some(v) => v.as_mut_slice(),
            None => &mut [],
        }
    }
}

impl<T> AsRef<[T]> for ThinVec<T> {
    #[inline]
    fn as_ref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T> From<Vec<T>> for ThinVec<T> {
    #[inline]
    fn from(v: Vec<T>) -> Self {
        Self::from_vec(v)
    }
}

impl<T> From<ThinVec<T>> for Vec<T> {
    #[inline]
    fn from(v: ThinVec<T>) -> Self {
        v.into_vec()
    }
}

impl<T> core::iter::FromIterator<T> for ThinVec<T> {
    #[inline]
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self::from_vec(iter.into_iter().collect())
    }
}

impl<'a, T> IntoIterator for &'a ThinVec<T> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl<'a, T> IntoIterator for &'a mut ThinVec<T> {
    type Item = &'a mut T;
    type IntoIter = core::slice::IterMut<'a, T>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        match &mut self.0 {
            Some(v) => v.iter_mut(),
            None => [].iter_mut(),
        }
    }
}

impl<T> IntoIterator for ThinVec<T> {
    type Item = T;
    type IntoIter = alloc::vec::IntoIter<T>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.into_vec().into_iter()
    }
}

/// 128-bit unsigned integer literal value stored with 8-byte alignment so
/// `ExprKind` stays 8-byte aligned (avoiding 16-byte alignment padding on `Expr`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct IntLitVal([u64; 2]);

impl IntLitVal {
    #[inline]
    pub const fn new(value: u128) -> Self {
        Self([value as u64, (value >> 64) as u64])
    }

    #[inline]
    pub const fn get(self) -> u128 {
        (self.0[0] as u128) | ((self.0[1] as u128) << 64)
    }
}

impl From<u128> for IntLitVal {
    #[inline]
    fn from(value: u128) -> Self {
        Self::new(value)
    }
}

impl From<IntLitVal> for u128 {
    #[inline]
    fn from(value: IntLitVal) -> Self {
        value.get()
    }
}

impl core::fmt::Debug for IntLitVal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(&self.get(), f)
    }
}

impl core::fmt::Display for IntLitVal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.get(), f)
    }
}

/// A lifetime that the source writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lifetime {
    pub name: LifetimeName,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LifetimeName {
    Static,
    /// `'_`
    Anonymous,
    Named(String),
}

/// `<'a, T, 3>`, the arguments of one segment of a path. It is the list of those that are no
/// lifetimes, which come first.
#[derive(Debug, Clone, Default)]
pub struct GenericArgs(Option<Box<GenericArgsInner>>);

#[derive(Debug, Clone, Default)]
struct GenericArgsInner {
    lifetimes: Vec<Lifetime>,
    args: Vec<GenericArg>,
}

impl GenericArgs {
    pub const EMPTY: Self = Self(None);

    pub fn new(lifetimes: Vec<Lifetime>, args: Vec<GenericArg>) -> Self {
        match lifetimes.is_empty() && args.is_empty() {
            true => Self(None),
            false => Self(Some(Box::new(GenericArgsInner { lifetimes, args }))),
        }
    }

    pub fn lifetimes(&self) -> &[Lifetime] {
        self.0.as_ref().map_or(&[], |inner| &inner.lifetimes)
    }

    /// Whether there are not even lifetimes.
    pub fn is_absent(&self) -> bool {
        self.0.is_none()
    }
}

impl core::ops::Deref for GenericArgs {
    type Target = [GenericArg];

    fn deref(&self) -> &[GenericArg] {
        self.0.as_ref().map_or(&[], |inner| &inner.args)
    }
}

impl core::ops::DerefMut for GenericArgs {
    fn deref_mut(&mut self) -> &mut [GenericArg] {
        self.0.as_mut().map_or(&mut [], |inner| &mut inner.args)
    }
}

impl From<Vec<GenericArg>> for GenericArgs {
    fn from(args: Vec<GenericArg>) -> Self {
        Self::new(Vec::new(), args)
    }
}

impl core::iter::FromIterator<GenericArg> for GenericArgs {
    fn from_iter<I: IntoIterator<Item = GenericArg>>(args: I) -> Self {
        args.into_iter().collect::<Vec<_>>().into()
    }
}

#[derive(Debug, Clone, Default)]
pub struct PathArgsInner {
    pub parent_ty_args: GenericArgs,
    pub ty_args: GenericArgs,
}

/// Optional boxed turbofish generic arguments for `ExprKind::Path`.
/// Uses 8 bytes inline and performs zero heap allocations when both
/// `parent_ty_args` and `ty_args` are empty (the common case for identifier paths).
#[derive(Debug, Clone, Default)]
pub struct PathArgs(Option<Box<PathArgsInner>>);

impl PathArgs {
    pub const EMPTY: Self = Self(None);

    pub fn new(parent: impl Into<GenericArgs>, own: impl Into<GenericArgs>) -> Self {
        let (parent_ty_args, ty_args) = (parent.into(), own.into());
        match parent_ty_args.is_absent() && ty_args.is_absent() {
            true => Self(None),
            false => Self(Some(Box::new(PathArgsInner {
                parent_ty_args,
                ty_args,
            }))),
        }
    }

    pub fn parent_ty_args(&self) -> &GenericArgs {
        const NONE: &GenericArgs = &GenericArgs::EMPTY;
        self.0.as_ref().map_or(NONE, |inner| &inner.parent_ty_args)
    }

    pub fn ty_args(&self) -> &GenericArgs {
        const NONE: &GenericArgs = &GenericArgs::EMPTY;
        self.0.as_ref().map_or(NONE, |inner| &inner.ty_args)
    }

    /// The arguments of the type that a constructor makes: `E::A::<u8>` or `E::<u8>::A`.
    pub fn adt_args(&self) -> &GenericArgs {
        match self.ty_args() {
            own if own.is_absent() => self.parent_ty_args(),
            own => own,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    pub fn into_parts(self) -> (GenericArgs, GenericArgs) {
        let inner = self.0.map_or_else(Default::default, |inner| *inner);
        (inner.parent_ty_args, inner.ty_args)
    }
}

#[derive(Debug, Clone)]
pub struct Crate {
    /// Its name for itself, as in `module_path!`.
    pub name: String,
    pub edition: Edition,
    pub limit: RecursionLimit,
    pub allowed_lints: AllowedLints,
    pub attrs: Vec<Attr>,
    pub items: Vec<Item>,
    /// The names with which its paths begin, also those that macros make. Those of other crates
    /// are among them, and so are those of types. What a macro of another crate calls `$crate`
    /// has the segment that `names::crate_root` makes.
    pub path_roots: BTreeSet<String>,
    /// A crate of procedural macros, which run on this machine. A program has nothing of it.
    pub is_for_host: bool,
    /// The libraries that the options name for it.
    pub links: Vec<GivenLink>,
    /// The folders where the options have its libraries.
    pub link_folders: Vec<String>,
}

impl Crate {
    /// A crate of procedural macros. The names of the macros are in the tables of the parser.
    pub fn of_macros(name: String, edition: Edition) -> Self {
        Self {
            name,
            edition,
            limit: RecursionLimit::default(),
            allowed_lints: AllowedLints::default(),
            attrs: Vec::new(),
            items: Vec::new(),
            path_roots: BTreeSet::new(),
            is_for_host: true,
            links: Vec::new(),
            link_folders: Vec::new(),
        }
    }
}

/// From where an item can be used (Reference, `vis`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vis {
    Pub,
    /// From the whole crate.
    PubCrate,
    /// From the module this many levels above that of the item, and from the modules in it.
    Above(u16),
}

impl Vis {
    pub const PRIVATE: Self = Self::Above(0);
}

impl Default for Vis {
    fn default() -> Self {
        Self::PRIVATE
    }
}

/// From where a declaration can be used, and the expansion that it is in.
#[derive(Debug, Clone, Copy, Default)]
pub struct Decl {
    pub vis: Vis,
    pub within: ExpansionId,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub attrs: ThinVec<Attr>,
    pub vis: Vis,
    /// The `default` qualifier of a specializable impl or impl item.
    pub is_default: bool,
    pub kind: ItemKind,
    pub span: Span,
    /// The expansion that has the item.
    pub within: ExpansionId,
    /// The items that blocks in this one declare.
    pub blocks: ThinVec<BlockItems>,
}

impl Item {
    pub fn decl(&self) -> Decl {
        let (vis, within) = (self.vis, self.within);
        Decl { vis, within }
    }

    /// An item without attributes, visible in its module.
    pub fn new(kind: ItemKind, span: Span) -> Self {
        Self {
            attrs: ThinVec::new(),
            vis: Vis::PRIVATE,
            is_default: false,
            kind,
            span,
            within: ExpansionId::default(),
            blocks: ThinVec::new(),
        }
    }
}

/// Identifies a block that declares items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockId(u32);

impl BlockId {
    pub(crate) fn fresh() -> Self {
        Self::fresh_ones(1)
    }

    /// The first one of `count` new ones, which follow each other.
    pub(crate) fn fresh_ones(count: u32) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        BlockId(NEXT.fetch_add(count, Ordering::Relaxed))
    }

    pub(crate) fn nth_after(self, n: u32) -> Self {
        Self(self.0 + n)
    }
}

/// The items of the block `id`. Like those of a module they exist once, however often the
/// function around the block is instantiated.
#[derive(Debug, Clone)]
pub struct BlockItems {
    pub id: BlockId,
    pub items: Vec<Item>,
    /// The blocks inside this one that declare items.
    pub blocks: Vec<BlockItems>,
}

impl BlockItems {
    /// Calls `f` with the items of each of `blocks` and of the blocks inside them.
    pub fn visit<'a>(blocks: &'a [BlockItems], f: &mut dyn FnMut(&'a [Item])) {
        for block in blocks {
            f(&block.items);
            Self::visit(&block.blocks, f);
        }
    }

    pub fn visit_mut(blocks: &mut [BlockItems], f: &mut dyn FnMut(&mut [Item])) {
        for block in blocks {
            f(&mut block.items);
            Self::visit_mut(&mut block.blocks, f);
        }
    }
}

#[derive(Debug, Clone)]
pub struct TypeAliasDecl {
    pub name: String,
    pub generics: GenericParams,
    pub where_clause: WhereClause,
    /// The place of the where clause after the type, which only associated types can have.
    pub late_where: Option<Span>,
    pub ty: TypeExpr,
}

#[derive(Debug, Clone)]
pub struct ExternCrateDecl {
    pub name: String,
    pub alias: Option<String>,
}

impl ExternCrateDecl {
    /// The name that it declares, or `_`.
    pub fn binds(&self) -> &str {
        self.alias.as_ref().unwrap_or(&self.name)
    }
}

#[derive(Debug, Clone)]
pub struct ModDecl {
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone)]
pub enum ItemKind {
    Fn(Box<FnDecl>),
    Adt(Box<AdtDecl>),
    TypeAlias(Box<TypeAliasDecl>),
    Const(Box<ConstDecl>),
    Static(Box<StaticDecl>),
    ExternBlock(Box<ExternBlock>),
    ExternCrate(Box<ExternCrateDecl>),
    Trait(Box<TraitDecl>),
    Impl(Box<ImplBlock>),
    Mod(Box<ModDecl>),
    Use(Box<UseTree>),
    GlobalAsm(Box<NakedAsmExpr>),
    /// The impls that the attribute `derive` of this item stands for. The type itself is what an
    /// attribute macro after it has made of the same declaration.
    Derives(Box<AdtDecl>),
}

impl ItemKind {
    /// The name that the item declares, unless that is one of other items.
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Fn(f) => Some(&f.name),
            Self::Adt(a) => Some(&a.name),
            Self::TypeAlias(a) => Some(&a.name),
            Self::Const(c) => Some(&c.name),
            Self::Static(s) => Some(&s.name),
            Self::Trait(t) => Some(&t.name),
            _ => None,
        }
    }
}

/// A name and its place.
#[derive(Debug, Clone)]
pub struct SpannedName {
    pub text: String,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum UseTree {
    Path {
        prefix: SpannedName,
        rest: Box<UseTree>,
    },
    Name {
        name: SpannedName,
        alias: Option<String>,
    },
    Glob,
    Group(Vec<UseTree>),
}

/// The path of an import. Each name has its place.
#[derive(Debug, Clone, Default)]
pub struct UsePath {
    pub(super) names: Vec<String>,
    pub(super) places: Vec<Span>,
    /// How many names precede the innermost group that the import is in.
    pub(super) outer: usize,
}

impl UsePath {
    pub fn new(names: impl IntoIterator<Item = SpannedName>) -> Self {
        let mut path = UsePath::default();
        names.into_iter().for_each(|n| path.push(n));
        path
    }

    fn push(&mut self, name: SpannedName) {
        self.names.push(name.text);
        self.places.push(name.span);
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn place(&self, index: usize) -> Span {
        self.places[index]
    }

    /// The place from the innermost group to the name `index`.
    pub fn place_up_to(&self, index: usize) -> Span {
        self.places[self.outer.min(index)].merge(self.places[index])
    }
}

/// What an import binds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Binds {
    /// `use path;`, `use path as name;`
    Name(String),
    /// `use path as _;`
    Unnamed,
    /// `use path::*;`
    Glob,
    /// `use path::{};`
    Nothing,
}

impl UseTree {
    /// The single imports of the declaration.
    pub fn imports(&self) -> Vec<(UsePath, Binds)> {
        let mut found = Vec::new();
        self.collect(UsePath::default(), &mut found);
        found
    }

    fn collect(&self, mut path: UsePath, found: &mut Vec<(UsePath, Binds)>) {
        match self {
            UseTree::Path { prefix, rest } => {
                path.push(prefix.clone());
                rest.collect(path, found);
            }
            UseTree::Group(list) if list.is_empty() => {
                let is_root = |n: &String| names::is_path_root(n);
                if !path.names.iter().all(is_root) {
                    found.push((path, Binds::Nothing));
                }
            }
            UseTree::Group(list) => {
                path.outer = path.names.len();
                list.iter().for_each(|t| t.collect(path.clone(), found));
            }
            UseTree::Glob => found.push((path, Binds::Glob)),
            UseTree::Name { name, alias } => {
                // `use path::{self}` binds the last name of the path.
                let last = match name.text.as_str() {
                    "self" => path.names.last().unwrap_or(&name.text),
                    _ => &name.text,
                };
                let binds = match alias.as_deref() {
                    Some("_") => Binds::Unnamed,
                    alias => Binds::Name(alias.unwrap_or(last).into()),
                };
                path.push(name.clone());
                found.push((path, binds));
            }
        }
    }
}

/// The function traits. A closure of one kind is also of those after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FnKind {
    Fn,
    FnMut,
    FnOnce,
}

impl FnKind {
    pub const ALL: [Self; 3] = [FnKind::Fn, FnKind::FnMut, FnKind::FnOnce];

    /// The kind of a reference to a value of this kind. `&F` is an `Fn` if `F` is one, and
    /// `&mut F` is an `FnMut` at most.
    pub fn behind(self, mutable: bool) -> Option<Self> {
        match (self, mutable) {
            (FnKind::Fn, false) => Some(FnKind::Fn),
            (FnKind::Fn | FnKind::FnMut, true) => Some(FnKind::FnMut),
            _ => None,
        }
    }

    /// The method that calls.
    pub fn method(self) -> &'static str {
        match self {
            FnKind::Fn => "call",
            FnKind::FnMut => "call_mut",
            FnKind::FnOnce => "call_once",
        }
    }

    pub fn trait_name(self) -> &'static str {
        match self {
            FnKind::Fn => "Fn",
            FnKind::FnMut => "FnMut",
            FnKind::FnOnce => "FnOnce",
        }
    }
}

/// The two families of traits by which values are called.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// `Fn`, `FnMut`, and `FnOnce`.
    Plain,
    /// `AsyncFn`, `AsyncFnMut`, and `AsyncFnOnce`. The calls give futures.
    Async,
}

impl Family {
    pub fn trait_name(self, kind: FnKind) -> &'static str {
        match (self, kind) {
            (Family::Plain, _) => kind.trait_name(),
            (Family::Async, FnKind::Fn) => "AsyncFn",
            (Family::Async, FnKind::FnMut) => "AsyncFnMut",
            (Family::Async, FnKind::FnOnce) => "AsyncFnOnce",
        }
    }
}

/// `Name(A) -> R`, the notation for bounds with the function traits.
#[derive(Debug, Clone)]
pub struct FnBound {
    pub binder: Binder,
    pub path: Vec<String>,
    pub params: Vec<TypeExpr>,
    /// The result, or the output of the future that a call gives.
    pub ret: Option<Box<TypeExpr>>,
    pub span: Span,
}

impl FnBound {
    fn any(&self, f: &mut dyn FnMut(TypePart<'_>) -> bool) -> bool {
        let mut types = self.params.iter().chain(self.ret.as_deref());
        types.any(|t| t.any(f))
    }
}

/// `for<'a>`, the lifetimes for all of which the type or the bound after it is meant.
pub type Binder = ThinVec<Lifetime>;

/// One of the bounds in `A<X> + Fn(Y) -> Z + ?Sized + 'a + use<'a, T>`.
#[derive(Debug, Clone)]
pub enum Bound {
    Trait(TraitBound),
    Fn(Box<FnBound>),
    /// `?Trait`, which takes back a bound that a declaration has without saying so.
    Relaxed(TraitBound),
    /// The lifetimes in the type outlive this one.
    Outlives(Lifetime),
    /// `use<'a, T>`: the parameters that the `impl Trait` type can depend on.
    Captures(GenericArgs, Span),
}

#[derive(Debug, Clone)]
pub struct TraitBound {
    pub binder: Binder,
    pub path: Vec<String>,
    pub args: GenericArgs,
    pub assocs: Vec<AssocConstraint>,
    pub span: Span,
}

/// `Name<Args> = Type` or `Name<Args>: Bounds` among the arguments of a trait.
#[derive(Debug, Clone)]
pub struct AssocConstraint {
    pub name: String,
    pub args: GenericArgs,
    pub kind: AssocConstraintKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum AssocConstraintKind {
    Is(TypeExpr),
    Bounds(Vec<Bound>),
}

/// `Type: Bounds` in a where clause.
#[derive(Debug, Clone)]
pub struct WherePredicate {
    pub binder: Binder,
    pub ty: TypeExpr,
    pub bounds: Vec<Bound>,
}

impl WherePredicate {
    /// Whether it names a lifetime other than `'static`. With `in_self`, `Self` has one.
    pub fn names_lifetime(&self, in_self: bool) -> bool {
        let mut is_named = |p: TypePart<'_>| match p {
            TypePart::Lifetime(l) => l.name != LifetimeName::Static,
            TypePart::Type(te) => {
                in_self && matches!(&te.kind, TypeExprKind::Path { segs, .. } if segs[0] == "Self")
            }
            TypePart::Const(_) => false,
        };
        self.ty.any(&mut is_named) || self.bounds.iter().any(|b| b.any(&mut is_named))
    }
}

/// `'a: 'b + 'c` in a where clause.
#[derive(Debug, Clone)]
pub struct LifetimePredicate {
    pub lifetime: Lifetime,
    pub bounds: Vec<Lifetime>,
}

/// A where clause. It is the list of what it demands of types.
#[derive(Debug, Clone, Default)]
pub struct WhereClause {
    pub lifetimes: ThinVec<LifetimePredicate>,
    pub types: Vec<WherePredicate>,
}

impl WhereClause {
    pub fn append(&mut self, other: Self) {
        let lifetimes = other.lifetimes.into_vec().into_iter();
        lifetimes.for_each(|p| self.lifetimes.push(p));
        self.types.extend(other.types);
    }
}

impl core::ops::Deref for WhereClause {
    type Target = Vec<WherePredicate>;

    fn deref(&self) -> &Self::Target {
        &self.types
    }
}

impl core::ops::DerefMut for WhereClause {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.types
    }
}

impl Bound {
    /// The lifetimes that it declares.
    pub fn binder(&self) -> &[Lifetime] {
        match self {
            Bound::Trait(b) | Bound::Relaxed(b) => &b.binder,
            Bound::Fn(b) => &b.binder,
            Bound::Outlives(_) | Bound::Captures(..) => &[],
        }
    }

    /// Whether it names a lifetime other than `'static`.
    pub fn names_lifetime(&self) -> bool {
        self.any(&mut |p| matches!(p, TypePart::Lifetime(l) if l.name != LifetimeName::Static))
    }

    /// Whether it demands a trait.
    pub fn is_trait(&self) -> bool {
        matches!(self, Bound::Trait(_) | Bound::Fn(_))
    }

    pub const WRONGLY_RELAXED: &str = "bound modifier `?` can only be applied to `Sized`";

    fn any(&self, f: &mut dyn FnMut(TypePart<'_>) -> bool) -> bool {
        match self {
            Bound::Trait(t) => {
                any_arg(&t.args, f)
                    || t.assocs.iter().any(|a| {
                        any_arg(&a.args, f)
                            || match &a.kind {
                                AssocConstraintKind::Is(ty) => ty.any(f),
                                AssocConstraintKind::Bounds(list) => list.iter().any(|b| b.any(f)),
                            }
                    })
            }
            Bound::Fn(b) => b.any(f),
            Bound::Outlives(l) => f(TypePart::Lifetime(l)),
            Bound::Captures(args, _) => any_arg(args, f),
            Bound::Relaxed(_) => false,
        }
    }

    /// See [`TypeExpr::for_each_impl`]. In the bounds of another `impl Trait` type, only an
    /// associated type can be or have one.
    pub fn for_each_impl(&mut self, in_args: bool, f: &mut dyn FnMut(&mut TypeExpr)) {
        let Bound::Trait(t) = self else { return };
        if in_args {
            impls_of_args(&mut t.args, f);
        }
        for a in &mut t.assocs {
            match &mut a.kind {
                AssocConstraintKind::Is(ty) => ty.for_each_impl(f),
                AssocConstraintKind::Bounds(list) => {
                    list.iter_mut().for_each(|b| b.for_each_impl(true, f));
                }
            }
        }
    }

    /// The place of an `impl Trait` type that is an argument of the trait of another one, whose
    /// bound this is. Only an associated type can be one.
    pub fn nested_impl(&self) -> Option<Span> {
        match self {
            Bound::Trait(t) => t.args.iter().find_map(|a| match a {
                GenericArg::Type(t) => t.impl_among_args(),
                GenericArg::Const(_) => None,
            }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TypeGenericParam {
    pub name: String,
    /// Whether it stands for an `impl Trait` type of a function's parameters.
    pub is_implicit: bool,
    pub bounds: Vec<Bound>,
    pub default: Option<TypeExpr>,
    /// `#[may_dangle]`: the destructor that the impl declares does not use values of the type.
    pub may_dangle: bool,
    /// The feature that a crate needs to give an argument for it.
    pub unstable: Option<alloc::rc::Rc<str>>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct LifetimeParam {
    pub lifetime: Lifetime,
    pub bounds: Vec<Lifetime>,
    /// See [`TypeGenericParam::may_dangle`].
    pub may_dangle: bool,
}

/// `<'a: 'b, T: Bound, const N: usize>`, the parameters of an item. It is the list of those that
/// are no lifetimes, which come first.
#[derive(Debug, Clone, Default)]
pub struct GenericParams {
    pub lifetimes: ThinVec<LifetimeParam>,
    pub params: Vec<GenericParam>,
}

impl GenericParams {
    /// Whether there are not even lifetimes.
    pub fn is_absent(&self) -> bool {
        self.lifetimes.is_empty() && self.params.is_empty()
    }
}

impl core::ops::Deref for GenericParams {
    type Target = Vec<GenericParam>;

    fn deref(&self) -> &Self::Target {
        &self.params
    }
}

impl core::ops::DerefMut for GenericParams {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.params
    }
}

#[derive(Debug, Clone)]
pub struct ConstGenericParam {
    pub name: String,
    pub ty: TypeExpr,
    pub default: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum GenericParam {
    Type(Box<TypeGenericParam>),
    Const(Box<ConstGenericParam>),
}

impl GenericParam {
    pub fn name(&self) -> &str {
        match self {
            GenericParam::Type(p) => &p.name,
            GenericParam::Const(p) => &p.name,
        }
    }

    pub fn has_default(&self) -> bool {
        match self {
            GenericParam::Type(p) => p.default.is_some(),
            GenericParam::Const(p) => p.default.is_some(),
        }
    }

    pub fn span(&self) -> Span {
        match self {
            GenericParam::Type(p) => p.span,
            GenericParam::Const(p) => p.span,
        }
    }
}

#[derive(Debug, Clone)]
pub enum GenericArg {
    Type(TypeExpr),
    Const(Expr),
}

impl GenericArg {
    pub fn span(&self) -> Span {
        match self {
            GenericArg::Type(t) => t.span,
            GenericArg::Const(e) => e.span,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub name: String,
    pub name_span: Span,
    pub generics: GenericParams,
    pub where_clause: WhereClause,
    pub call: CallKind,
    pub is_const: bool,
    /// Shared by the clones of the declaration, as the body is.
    pub params: alloc::rc::Rc<[FnParam]>,
    pub ret: Option<TypeExpr>,
    pub body: Option<FnBody>,
    /// The feature that crates other than the library must turn on to use the function.
    pub unstable: Option<alloc::rc::Rc<str>>,
    /// The same for its use in constants.
    pub unstable_in_constants: Option<alloc::rc::Rc<str>>,
    pub features: TargetFeatures,
    pub span: Span,
}

/// The block of a function or the value of a constant. Nothing sees it before something uses the
/// item. The clones of a declaration share it.
#[derive(Debug, Clone)]
pub enum Part<T> {
    Here(Rc<T>),
    /// One of the bundled library, which is read when something asks for it.
    Stored(Rc<StoredPart<T>>),
    /// One of another crate, which is parsed then.
    Later(Rc<LaterPart<T>>),
}

impl<T: Stored + Deferred> Part<T> {
    pub(crate) fn get(&self) -> Result<&Rc<T>, RustError> {
        match self {
            Self::Here(part) => Ok(part),
            Self::Stored(part) => part.get(),
            Self::Later(part) => part.get(),
        }
    }
}

impl<T> From<T> for Part<T> {
    fn from(part: T) -> Self {
        Self::Here(Rc::new(part))
    }
}

/// What a function does.
#[derive(Debug, Clone)]
pub enum FnBody {
    Block(Part<Block>),
    /// The `naked_asm!` that is all of a naked function.
    Asm(Rc<NakedAsmExpr>),
}

impl From<Block> for FnBody {
    fn from(block: Block) -> Self {
        Self::Block(block.into())
    }
}

impl FnDecl {
    /// Whether the first parameter is `self`, in any of its forms.
    pub fn has_self(&self) -> bool {
        match self.params.first() {
            Some(FnParam::SelfParam { .. }) => true,
            Some(FnParam::Typed { pat, .. }) => {
                matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
            }
            Some(FnParam::Variadic { .. }) | None => false,
        }
    }

    /// The types of the parameters other than `self`.
    pub fn typed_params(&self) -> impl Iterator<Item = &TypeExpr> {
        self.params.iter().filter_map(|p| match p {
            FnParam::Typed { ty, .. } => Some(ty),
            FnParam::SelfParam { .. } | FnParam::Variadic { .. } => None,
        })
    }
}

/// How a method takes `self`.
#[derive(Debug, Clone)]
pub enum SelfBy {
    /// `self`, or `mut self`
    Value { is_mut: bool },
    /// `&self`, `&'a self`, or `&'a mut self`
    Ref {
        lifetime: Option<Box<Lifetime>>,
        mutable: bool,
    },
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum FnParam {
    SelfParam {
        by: SelfBy,
        span: Span,
    },
    Typed {
        pat: Pat,
        ty: TypeExpr,
        span: Span,
    },
    /// `pat: ...`, the variable arguments of a C-variadic function. The body sees them as a
    /// `VaList`; the signature does not have them.
    Variadic {
        pat: Pat,
        span: Span,
    },
}

/// A struct, enum, or union.
#[derive(Debug, Clone)]
pub struct AdtDecl {
    pub name: String,
    pub name_span: Span,
    pub generics: GenericParams,
    pub where_clause: WhereClause,
    pub body: AdtBody,
}

#[derive(Debug, Clone)]
pub enum AdtBody {
    Struct(StructKind),
    Enum(Vec<VariantDecl>),
    Union(Vec<FieldDecl>),
}

impl AdtBody {
    /// The places of the types of all fields.
    pub fn types(&self) -> Vec<Span> {
        let of = |kind: &StructKind| -> Vec<Span> {
            match kind {
                StructKind::Unit => Vec::new(),
                StructKind::Tuple(fields) => fields.iter().map(|f| f.ty.span).collect(),
                StructKind::Named(fields) => fields.iter().map(|f| f.ty.span).collect(),
            }
        };
        match self {
            Self::Struct(kind) => of(kind),
            Self::Enum(variants) => variants.iter().flat_map(|v| of(&v.kind)).collect(),
            Self::Union(fields) => fields.iter().map(|f| f.ty.span).collect(),
        }
    }

    /// What messages call such a type.
    pub fn kind(&self) -> &'static str {
        match self {
            AdtBody::Struct(_) => "struct",
            AdtBody::Enum(_) => "enum",
            AdtBody::Union(_) => "union",
        }
    }
}

#[derive(Debug, Clone)]
pub enum StructKind {
    Unit,
    Tuple(Vec<TupleFieldDecl>),
    Named(Vec<FieldDecl>),
}

#[derive(Debug, Clone)]
pub struct FieldDecl {
    pub attrs: Vec<Attr>,
    pub vis: Vis,
    pub name: String,
    pub ty: TypeExpr,
    pub default: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct TupleFieldDecl {
    pub attrs: Vec<Attr>,
    pub vis: Vis,
    pub ty: TypeExpr,
    pub span: Span,
}

/// A field as its declaration gives it. That of a tuple struct has its index as name.
#[derive(Debug)]
pub struct DeclaredField<'a> {
    pub name: String,
    pub ty: &'a TypeExpr,
    pub vis: Vis,
    pub default: Option<&'a Expr>,
    pub span: Span,
}

impl<'a> From<&'a FieldDecl> for DeclaredField<'a> {
    fn from(f: &'a FieldDecl) -> Self {
        Self {
            name: f.name.clone(),
            ty: &f.ty,
            vis: f.vis,
            default: f.default.as_ref(),
            span: f.span,
        }
    }
}

impl StructKind {
    pub fn fields<'a>(&'a self) -> Vec<DeclaredField<'a>> {
        let of_tuple = |(i, f): (usize, &'a TupleFieldDecl)| DeclaredField {
            name: alloc::format!("{i}"),
            ty: &f.ty,
            vis: f.vis,
            default: None,
            span: f.span,
        };
        match self {
            StructKind::Unit => Vec::new(),
            StructKind::Tuple(fields) => fields.iter().enumerate().map(of_tuple).collect(),
            StructKind::Named(fields) => fields.iter().map(DeclaredField::from).collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct VariantDecl {
    pub attrs: Vec<Attr>,
    pub name: String,
    pub kind: StructKind,
    pub discriminant: Option<Expr>,
    pub is_default: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ConstDecl {
    pub name: String,
    pub ty: TypeExpr,
    pub init: Part<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct StaticDecl {
    pub name: String,
    pub is_mut: bool,
    /// Whether it is a foreign one without `safe`.
    pub is_unsafe: bool,
    pub ty: TypeExpr,
    pub init: Option<Part<Expr>>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ExternBlock {
    pub is_unsafe: bool,
    /// The libraries that its attributes name.
    pub links: Vec<NativeLink>,
    /// See [`Link::WasmModule`](super::links::Link).
    pub wasm_module: Option<String>,
    pub items: Vec<ForeignItem>,
    pub span: Span,
}

/// An item of an `extern` block.
#[derive(Debug, Clone)]
pub struct ForeignItem {
    pub attrs: ThinVec<Attr>,
    pub decl: Decl,
    pub kind: ForeignKind,
    /// Whether it says `safe` or `unsafe`.
    pub is_qualified: bool,
    /// The number by which a DLL exports it, if that is not its name.
    pub ordinal: Option<u16>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ForeignKind {
    Fn(Box<FnDecl>),
    Static(Box<StaticDecl>),
    /// `type Name;`
    Type(String),
}

/// Who can implement a trait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Implementers {
    Anyone,
    /// `impl(path) trait`
    Within(Vis),
    /// Only the compiler: `#[rustc_deny_explicit_impl]`.
    Compiler,
}

#[derive(Debug, Clone)]
pub struct TraitDecl {
    pub name: String,
    pub generics: GenericParams,
    /// The supertraits.
    pub bounds: Vec<Bound>,
    pub where_clause: WhereClause,
    pub items: Vec<TraitItem>,
    /// The attributes of each of `items`.
    pub item_attrs: Vec<Vec<Attr>>,
    pub is_alias: bool,
    pub is_auto: bool,
    /// An impl has to be `unsafe` as well.
    pub is_unsafe: bool,
    pub implementers: Implementers,
    /// The message and the notes of `on_unimplemented`, in which `{Self}` and `{T}` are the
    /// arguments.
    pub message: Option<String>,
    pub notes: Vec<String>,
    pub span: Span,
}

impl TraitDecl {
    /// The bounds of `Self`, which declare the supertraits, each with the lifetimes that the
    /// where clause binds for it.
    pub fn self_bounds(&self) -> impl Iterator<Item = (&Binder, &Bound)> {
        const NONE: &Binder = &Binder::new();
        let is_self = |w: &&WherePredicate| w.ty.as_ident() == Some("Self");
        let clause = self.where_clause.iter().filter(is_self);
        let clause = clause.flat_map(|w| w.bounds.iter().map(|b| (&w.binder, b)));
        self.bounds.iter().map(|b| (NONE, b)).chain(clause)
    }
}

#[derive(Debug, Clone)]
pub enum TraitItem {
    Fn(FnDecl),
    Type {
        name: String,
        generics: GenericParams,
        bounds: Vec<Bound>,
        where_clause: WhereClause,
        default: Option<TypeExpr>,
        span: Span,
    },
    Const {
        name: String,
        ty: TypeExpr,
        default: Option<Part<Expr>>,
        span: Span,
    },
}

impl TraitItem {
    pub fn span(&self) -> Span {
        match self {
            Self::Fn(decl) => decl.span,
            Self::Type { span, .. } | Self::Const { span, .. } => *span,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ImplBlock {
    pub is_unsafe: bool,
    pub is_negative: bool,
    /// Whether it only has items for the impls that specialize it.
    pub is_default: bool,
    /// Whether it is what `#[derive(..)]` stands for.
    pub is_derived: bool,
    pub generics: GenericParams,
    pub where_clause: WhereClause,
    pub trait_path: Option<(Vec<String>, GenericArgs)>,
    /// The place of the trait, or else of the type.
    pub trait_span: Span,
    pub target: TypeExpr,
    pub items: Vec<Item>,
    pub span: Span,
}

impl ImplBlock {
    /// Whether another impl can have its own form of one of the items.
    pub fn has_defaults(&self) -> bool {
        self.is_default || self.items.iter().any(|item| item.is_default)
    }

    /// The place for errors without one of their own: the attribute that it stands for, or all
    /// of the impl.
    pub fn place(&self) -> Span {
        if self.is_derived {
            self.trait_span
        } else {
            self.span
        }
    }
}

#[derive(Debug, Clone)]
pub struct TypeExpr {
    pub kind: TypeExprKind,
    pub span: Span,
}

impl TypeExpr {
    /// The name that a path to a type ends with, with `_` for its arguments.
    pub fn head_text(&self) -> String {
        match &self.kind {
            TypeExprKind::Path { segs, args } => {
                let name = segs.last().map_or("_", |name| name.as_str());
                match alloc::vec!["_"; args.len()].join(", ") {
                    list if list.is_empty() => name.into(),
                    list => format!("{name}<{list}>"),
                }
            }
            _ => String::from("_"),
        }
    }

    pub fn ident(name: &str, span: Span) -> Self {
        Self {
            kind: TypeExprKind::Path {
                segs: alloc::vec![String::from(name)],
                args: GenericArgs::EMPTY,
            },
            span,
        }
    }

    /// Whether `f` holds for this type or for a type or constant written inside it.
    pub fn any(&self, f: &mut dyn FnMut(TypePart<'_>) -> bool) -> bool {
        if f(TypePart::Type(self)) {
            return true;
        }
        match &self.kind {
            TypeExprKind::Path { args, .. } => any_arg(args, f),
            TypeExprKind::Qualified(q) => {
                q.self_ty.any(f) || any_arg(&q.trait_args, f) || any_arg(&q.args, f)
            }
            TypeExprKind::Tuple(ts) => ts.iter().any(|t| t.any(f)),
            TypeExprKind::Array(t, len) => t.any(f) || f(TypePart::Const(len)),
            TypeExprKind::Slice(t) | TypeExprKind::Ptr { inner: t, .. } => t.any(f),
            TypeExprKind::Ref {
                lifetime, inner, ..
            } => lifetime.iter().any(|l| f(TypePart::Lifetime(l))) || inner.any(f),
            TypeExprKind::FnPtr(p) => p.params.iter().chain(p.ret.as_deref()).any(|t| t.any(f)),
            TypeExprKind::Impl(list) | TypeExprKind::Dyn { bounds: list, .. } => {
                list.iter().any(|b| b.any(f))
            }
            TypeExprKind::Never | TypeExprKind::Infer => false,
        }
    }

    /// The place of an `impl Trait` type in it.
    pub fn first_impl(&self) -> Option<Span> {
        let mut found = None;
        self.any(&mut |p| {
            if let TypePart::Type(t) = p
                && matches!(t.kind, TypeExprKind::Impl(_))
            {
                found = Some(t.span);
            }
            found.is_some()
        });
        found
    }

    /// Whether an object type in it has an `impl Trait` type inside.
    pub fn has_impl_in_object(&self) -> bool {
        let is_impl = |p: TypePart<'_>| matches!(p, TypePart::Type(t) if matches!(t.kind, TypeExprKind::Impl(_)));
        self.any(&mut |p| match p {
            TypePart::Type(t) if matches!(t.kind, TypeExprKind::Dyn { .. }) => {
                t.any(&mut { is_impl })
            }
            _ => false,
        })
    }

    /// Calls `f` for each `impl Trait` type that a parameter with this type can have, from the
    /// inside out. The types and bounds of functions and qualified paths have none.
    pub fn for_each_impl(&mut self, f: &mut dyn FnMut(&mut TypeExpr)) {
        match &mut self.kind {
            TypeExprKind::Path { args, .. } => impls_of_args(args, f),
            TypeExprKind::Tuple(ts) => ts.iter_mut().for_each(|t| t.for_each_impl(f)),
            TypeExprKind::Array(t, _)
            | TypeExprKind::Slice(t)
            | TypeExprKind::Ptr { inner: t, .. }
            | TypeExprKind::Ref { inner: t, .. } => t.for_each_impl(f),
            TypeExprKind::Dyn { bounds, .. } => {
                bounds.iter_mut().for_each(|b| b.for_each_impl(true, f))
            }
            TypeExprKind::Impl(list) => {
                list.iter_mut().for_each(|b| b.for_each_impl(false, f));
                f(self);
            }
            TypeExprKind::Qualified(_)
            | TypeExprKind::FnPtr(_)
            | TypeExprKind::Never
            | TypeExprKind::Infer => {}
        }
    }

    fn impl_among_args(&self) -> Option<Span> {
        let of_args = |args: &[GenericArg]| {
            args.iter().find_map(|a| match a {
                GenericArg::Type(t) => t.impl_among_args(),
                GenericArg::Const(_) => None,
            })
        };
        match &self.kind {
            TypeExprKind::Impl(_) => Some(self.span),
            TypeExprKind::Path { args, .. } => of_args(args),
            TypeExprKind::Tuple(ts) => ts.iter().find_map(TypeExpr::impl_among_args),
            TypeExprKind::Array(t, _)
            | TypeExprKind::Slice(t)
            | TypeExprKind::Ptr { inner: t, .. }
            | TypeExprKind::Ref { inner: t, .. } => t.impl_among_args(),
            TypeExprKind::Dyn { bounds, .. } => bounds.iter().find_map(Bound::nested_impl),
            _ => None,
        }
    }

    /// Whether it is `<T as Trait>::Name`.
    pub fn is_qualified_with_trait(&self) -> bool {
        matches!(&self.kind, TypeExprKind::Qualified(q) if q.trait_path.is_some())
    }

    pub fn is_impl_trait(&self) -> bool {
        matches!(self.kind, TypeExprKind::Impl(_))
    }

    /// The name that is the whole type.
    pub fn as_ident(&self) -> Option<&str> {
        match &self.kind {
            TypeExprKind::Path { segs, args } if segs.len() == 1 && args.is_empty() => {
                Some(&segs[0])
            }
            _ => None,
        }
    }
}

/// A direct part of an expression or a block.
#[derive(Clone, Copy)]
pub enum ExprPart<'a> {
    Expr(&'a Expr),
    Block(&'a Block),
}

impl GenericParams {
    /// Whether a bound of these parameters, or one in the where clause `clause`, names the
    /// lifetime.
    pub fn bounds_name(&self, clause: &WhereClause, name: &LifetimeName) -> bool {
        let is_it = |l: &Lifetime| l.name == *name;
        let in_lifetimes = |of: &Lifetime, bounds: &[Lifetime]| {
            !bounds.is_empty() && (is_it(of) || bounds.iter().any(is_it))
        };
        let mut is_part = |p: TypePart<'_>| matches!(p, TypePart::Lifetime(l) if is_it(l));
        let mut own = self.lifetimes.iter();
        let mut of_types = self.iter().filter_map(|p| match p {
            GenericParam::Type(p) => Some(&p.bounds),
            GenericParam::Const(_) => None,
        });
        own.any(|p| in_lifetimes(&p.lifetime, &p.bounds))
            || (clause.lifetimes.iter()).any(|p| in_lifetimes(&p.lifetime, &p.bounds))
            || of_types.any(|bounds| bounds.iter().any(|b| b.any(&mut is_part)))
            || (clause.types.iter())
                .any(|w| w.ty.any(&mut is_part) || w.bounds.iter().any(|b| b.any(&mut is_part)))
    }
}

/// A part of a type that [`TypeExpr::any`] looks at.
pub enum TypePart<'a> {
    Type(&'a TypeExpr),
    Const(&'a Expr),
    Lifetime(&'a Lifetime),
}

fn any_arg(args: &GenericArgs, f: &mut dyn FnMut(TypePart<'_>) -> bool) -> bool {
    let mut lifetimes = args.lifetimes().iter();
    lifetimes.any(|l| f(TypePart::Lifetime(l)))
        || args.iter().any(|a| match a {
            GenericArg::Type(t) => t.any(f),
            GenericArg::Const(e) => f(TypePart::Const(e)),
        })
}

fn impls_of_args(args: &mut [GenericArg], f: &mut dyn FnMut(&mut TypeExpr)) {
    for a in args {
        if let GenericArg::Type(t) = a {
            t.for_each_impl(f);
        }
    }
}

#[derive(Debug, Clone)]
pub struct QualifiedTypeExpr {
    pub self_ty: Box<TypeExpr>,
    pub trait_path: Option<Vec<String>>,
    pub trait_args: GenericArgs,
    pub assoc: String,
    pub args: GenericArgs,
}

#[derive(Debug, Clone)]
pub struct FnPtrTypeExpr {
    pub binder: Binder,
    pub params: Vec<TypeExpr>,
    pub ret: Option<Box<TypeExpr>>,
    pub call: CallKind,
}

#[derive(Debug, Clone)]
pub enum TypeExprKind {
    Path {
        segs: Vec<String>,
        args: GenericArgs,
    },
    Qualified(Box<QualifiedTypeExpr>),
    Tuple(Vec<TypeExpr>),
    Array(Box<TypeExpr>, Box<Expr>),
    Slice(Box<TypeExpr>),
    Ptr {
        mutable: bool,
        inner: Box<TypeExpr>,
    },
    Ref {
        lifetime: Option<Box<Lifetime>>,
        mutable: bool,
        inner: Box<TypeExpr>,
    },
    FnPtr(Box<FnPtrTypeExpr>),
    Impl(Vec<Bound>),
    Dyn {
        bounds: Vec<Bound>,
        /// Without the keyword `dyn`, as before the edition of 2021.
        is_bare: bool,
    },
    Never,
    Infer,
}

#[derive(Debug, Clone)]
pub struct Pat {
    pub kind: PatKind,
    pub span: Span,
}

impl RestPat {
    /// The same outside of a list, where only the syntax allows it.
    pub fn into_pat(self) -> Pat {
        let span = self.span;
        let rest = PatKind::Rest;
        let kind = match self.binding {
            Some(b) => PatKind::Ident {
                is_mut: b.is_mut,
                by_ref: b.by_ref,
                name: b.name,
                subpat: Some(Box::new(Pat { kind: rest, span })),
            },
            None => rest,
        };
        Pat { kind, span }
    }
}

impl Pat {
    /// Whether it is `..` or `name @ ..`.
    pub fn is_rest(&self) -> bool {
        match &self.kind {
            PatKind::Rest => true,
            PatKind::Ident { subpat, .. } => subpat.as_ref().is_some_and(|p| p.is_rest()),
            _ => false,
        }
    }

    /// Whether one value can match it in several ways.
    pub fn has_alternatives(&self) -> bool {
        self.any(&mut |p| matches!(&p.kind, PatKind::Or(alts) if alts.len() > 1))
    }

    /// Whether it matches everything and binds nothing, so that it does not use the value.
    pub fn is_any(&self) -> bool {
        match &self.kind {
            PatKind::Wildcard => true,
            PatKind::Or(alts) => alts.iter().all(Self::is_any),
            _ => false,
        }
    }

    /// Whether `f` holds for one of the variables, given whether it is mutable and whether it is
    /// a reference.
    pub fn binds(&self, f: &mut dyn FnMut(bool, bool) -> bool) -> bool {
        self.any(&mut |p| match &p.kind {
            PatKind::Ident { is_mut, by_ref, .. } => f(*is_mut, *by_ref),
            PatKind::Slice(s) => {
                let rest = s.rest.iter().filter_map(|r| r.binding.as_ref());
                rest.into_iter().any(|b| f(b.is_mut, b.by_ref))
            }
            _ => false,
        })
    }

    /// Calls `f` for the names of the variables, with their places.
    pub fn names(&self, f: &mut dyn FnMut(&str, Span)) {
        self.any(&mut |p| {
            match &p.kind {
                PatKind::Ident { name, .. } => f(name, p.span),
                PatKind::Slice(s) => {
                    let rest = s.rest.iter();
                    rest.filter_map(|r| Some((r.binding.as_ref()?, r.span)))
                        .for_each(|(b, span)| f(&b.name, span));
                }
                _ => {}
            }
            false
        });
    }

    /// Whether `f` holds for the pattern or for one inside of it.
    pub fn any(&self, f: &mut dyn FnMut(&Pat) -> bool) -> bool {
        if f(self) {
            return true;
        }
        match &self.kind {
            PatKind::Ident { subpat, .. } => subpat.iter().any(|p| p.any(f)),
            PatKind::TupleStruct(t) => t.elems.iter().any(|p| p.any(f)),
            PatKind::Struct(s) => s.fields.iter().any(|p| p.pat.any(f)),
            PatKind::Tuple { elems: ps, .. } | PatKind::Or(ps) => ps.iter().any(|p| p.any(f)),
            PatKind::Slice(s) => s.prefix.iter().chain(&s.suffix).any(|p| p.any(f)),
            PatKind::Ref { inner, .. } => inner.any(f),
            PatKind::Wildcard
            | PatKind::Rest
            | PatKind::Lit(_)
            | PatKind::Range { .. }
            | PatKind::Path(..)
            | PatKind::QualifiedPath(_) => false,
        }
    }
}

impl PatKind {
    pub fn path(segs: Vec<String>) -> Self {
        PatKind::Path(segs, GenericArgs::EMPTY)
    }

    pub fn tuple_struct(path: Vec<String>, elems: Vec<Pat>, rest_pos: Option<usize>) -> Self {
        PatKind::TupleStruct(Box::new(TupleStructPat {
            path,
            args: PathArgs::EMPTY,
            elems,
            rest_pos,
        }))
    }
}

#[derive(Debug, Clone)]
pub struct TupleStructPat {
    pub path: Vec<String>,
    pub args: PathArgs,
    pub elems: Vec<Pat>,
    pub rest_pos: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct StructPat {
    pub path: Vec<String>,
    pub args: PathArgs,
    pub fields: Vec<FieldPat>,
    pub rest: bool,
}

#[derive(Debug, Clone)]
pub struct SlicePat {
    pub prefix: Vec<Pat>,
    pub rest: Option<RestPat>,
    pub suffix: Vec<Pat>,
}

/// `..` in a slice pattern.
#[derive(Debug, Clone)]
pub struct RestPat {
    pub span: Span,
    pub binding: Option<RestBinding>,
}

/// `name @` before `..`
#[derive(Debug, Clone)]
pub struct RestBinding {
    pub name: String,
    pub is_mut: bool,
    pub by_ref: bool,
}

#[derive(Debug, Clone)]
pub enum PatKind {
    Wildcard,
    /// `..` outside of a list of patterns. Only the syntax allows it, so that a macro can take it.
    Rest,
    Ident {
        is_mut: bool,
        by_ref: bool,
        name: String,
        subpat: Option<Box<Pat>>,
    },
    Lit(Box<LitPat>),
    Range {
        lo: Option<Box<Expr>>,
        hi: Option<Box<Expr>>,
        inclusive: bool,
    },
    /// A constant, unit struct, or unit variant, with the arguments of its last segment.
    Path(Vec<String>, GenericArgs),
    QualifiedPath(Box<QualifiedPathExpr>),
    TupleStruct(Box<TupleStructPat>),
    Struct(Box<StructPat>),
    Tuple {
        elems: Vec<Pat>,
        rest_pos: Option<u32>,
    },
    Slice(Box<SlicePat>),
    Ref {
        mutable: bool,
        inner: Box<Pat>,
    },
    Or(Vec<Pat>),
}

#[derive(Debug, Clone)]
pub struct FieldPat {
    pub name: String,
    pub pat: Pat,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum LitPat {
    Int {
        neg: bool,
        value: u128,
        suffix: Option<IntSuffix>,
    },
    Float {
        neg: bool,
        lit: Box<FloatLitExpr>,
    },
    Bool(bool),
    Char(char),
    Byte(u8),
    Str(String),
    ByteStr(Vec<u8>),
    /// As for expressions.
    Invalid(String),
}

#[derive(Debug, Clone)]
pub struct Block {
    /// Those at its beginning. They belong to the item or the statement that has the block.
    pub attrs: ThinVec<Attr>,
    pub stmts: Vec<Stmt>,
    pub tail: Option<Box<Expr>>,
    /// Set if the block declares items.
    pub items: Option<BlockId>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct LetStmt {
    pub pat: Pat,
    pub ty: Option<TypeExpr>,
    pub init: Option<Expr>,
    pub else_blk: Option<Block>,
    /// `super let`: the variable and the temporaries of `init` live as long as a temporary in
    /// the place of the block does.
    pub is_super: bool,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Let(Box<LetStmt>),
    Expr { expr: Expr, has_semi: bool },
}

#[derive(Debug, Clone)]
pub struct MatchArm {
    pub pat: Pat,
    pub guard: Option<Expr>,
    pub body: Expr,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
    Deref,
    AddrOf,
    AddrOfMut,
    RawAddrOfConst,
    RawAddrOfMut,
}

impl UnaryOp {
    pub fn is_borrow(self) -> bool {
        !matches!(self, Self::Neg | Self::Not | Self::Deref)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOpKind {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    LogAnd,
    LogOr,
}

impl BinOpKind {
    /// How it is written.
    pub fn text(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Rem => "%",
            Self::BitAnd => "&",
            Self::BitOr => "|",
            Self::BitXor => "^",
            Self::Shl => "<<",
            Self::Shr => ">>",
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::LogAnd => "&&",
            Self::LogOr => "||",
        }
    }

    /// Whether the result of integers can be none of their type.
    pub fn is_arithmetic(self) -> bool {
        use BinOpKind::*;
        matches!(self, Add | Sub | Mul | Div | Rem | Shl | Shr)
    }

    pub fn is_comparison(self) -> bool {
        use BinOpKind::*;
        matches!(self, Eq | Ne | Lt | Le | Gt | Ge)
    }

    /// Whether the second operand is not always evaluated.
    pub fn is_lazy(self) -> bool {
        matches!(self, Self::LogAnd | Self::LogOr)
    }
}

#[derive(Debug, Clone)]
pub enum FieldName {
    Named(String),
    Index(u32),
}

/// Where a coroutine pauses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pause {
    /// `future.await`
    Await,
    /// `yield value`. The future hands the value out, and is ready when the block goes on.
    Yield,
}

impl core::fmt::Display for FieldName {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Named(name) => f.write_str(name),
            Self::Index(i) => write!(f, "{i}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClosureExpr {
    pub attrs: ThinVec<Attr>,
    pub is_move: bool,
    pub params: ThinVec<ClosureParam>,
    pub ret: Option<Box<TypeExpr>>,
    pub body: Expr,
}

#[derive(Debug, Clone)]
pub struct ClosureParam {
    pub pat: Pat,
    pub ty: Option<TypeExpr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct FloatLitExpr {
    pub value: f64,
    pub suffix: Option<FloatSuffix>,
    pub raw: String,
}

impl FloatLitExpr {
    /// The value in `f32` or `f64`, rounded once from the decimal digits.
    pub fn rounded(&self, to_f32: bool) -> f64 {
        match self.raw.parse::<f32>() {
            Ok(v) if to_f32 => f64::from(v),
            _ => self.value,
        }
    }
}

#[derive(Debug, Clone)]
pub struct QualifiedPathExpr {
    pub self_ty: Box<TypeExpr>,
    pub trait_path: Option<Vec<String>>,
    pub trait_args: GenericArgs,
    pub item: String,
    pub ty_args: GenericArgs,
}

#[derive(Debug, Clone)]
pub struct IfLetExpr {
    pub pat: Pat,
    pub scrutinee: Box<Expr>,
    pub then_blk: Block,
    pub else_expr: Option<Box<Expr>>,
}

#[derive(Debug, Clone)]
pub struct WhileExpr {
    pub label: Option<String>,
    pub cond: Box<Expr>,
    pub body: Block,
}

#[derive(Debug, Clone)]
pub struct WhileLetExpr {
    pub label: Option<String>,
    pub pat: Pat,
    pub scrutinee: Box<Expr>,
    pub body: Block,
}

#[derive(Debug, Clone)]
pub struct ForExpr {
    pub label: Option<String>,
    pub pat: Pat,
    pub iter: Box<Expr>,
    pub body: Block,
}

#[derive(Debug, Clone)]
pub struct MethodCallExpr {
    pub receiver: Box<Expr>,
    pub method: String,
    /// From the name of the method to the end of the call.
    pub span: Span,
    pub ty_args: GenericArgs,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct StructLitExpr {
    pub path: Vec<String>,
    pub args: PathArgs,
    pub fields: Vec<(String, Expr)>,
    /// `..value`
    pub base: Option<Box<Expr>>,
    /// Ends with `..`, which has no value.
    pub has_rest: bool,
}

/// What an `async` body belongs to. That decides what its future captures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsyncOf {
    Block {
        is_move: bool,
    },
    /// A `gen` block, or the closure of `iter!`, whose parameters it owns. Its value can be moved
    /// at each `yield`.
    Gen {
        is_move: bool,
        owns_params: bool,
    },
    /// The future owns the parameters.
    Fn,
    /// The future owns the parameters. From the closure it captures what the body uses, or all
    /// that the closure has captured if the call consumes the closure.
    Closure,
}

#[derive(Debug, Clone)]
pub struct AsyncExpr {
    pub of: AsyncOf,
    pub ret: Option<Box<TypeExpr>>,
    pub body: Block,
}

#[derive(Debug, Clone)]
pub struct TryBlockExpr {
    pub ty: Option<Box<TypeExpr>>,
    pub body: Block,
}

/// The arguments of `naked_asm!` or `global_asm!`.
#[derive(Debug, Clone)]
pub struct NakedAsmExpr {
    pub template: Vec<AsmPiece>,
    pub operands: Vec<AsmOperandSpec>,
    pub options: AsmOptions,
    /// The invocation.
    pub span: Span,
}

impl NakedAsmExpr {
    pub const MISPLACED: &str = "the `naked_asm!` macro can only be used in functions marked with \
                                 `#[unsafe(naked)]`";
}

/// A part of the template of inline assembly.
#[derive(Debug, Clone)]
pub enum AsmPiece {
    Text(String),
    /// The operand with the number `index`.
    Operand {
        index: usize,
        modifier: Option<char>,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct InlineAsmExpr {
    pub template: Vec<AsmPiece>,
    pub operands: Vec<AsmOperandSpec>,
    pub clobber_abis: Vec<String>,
    pub options: AsmOptions,
}

impl Block {
    /// Calls `f` for the direct parts of the statements and the tail.
    pub fn parts<'a>(&'a self, f: &mut dyn FnMut(ExprPart<'a>)) {
        for s in &self.stmts {
            match &s.kind {
                StmtKind::Let(l) => {
                    l.init.iter().for_each(|e| f(ExprPart::Expr(e)));
                    l.else_blk.iter().for_each(|b| f(ExprPart::Block(b)));
                }
                StmtKind::Expr { expr, .. } => f(ExprPart::Expr(expr)),
            }
        }
        self.tail.iter().for_each(|e| f(ExprPart::Expr(e)));
    }
}

impl AsmOperandSpec {
    pub fn parts<'a>(&'a self, f: &mut dyn FnMut(ExprPart<'a>)) {
        match &self.kind {
            AsmOperandKind::In { expr, .. }
            | AsmOperandKind::Const(expr)
            | AsmOperandKind::Sym(expr) => {
                f(ExprPart::Expr(expr));
            }
            AsmOperandKind::Out { expr, .. } => expr.iter().for_each(|e| f(ExprPart::Expr(e))),
            AsmOperandKind::InOut {
                in_expr, output, ..
            } => {
                f(ExprPart::Expr(in_expr));
                if let AsmOutput::Place(e) = output {
                    f(ExprPart::Expr(e));
                }
            }
            AsmOperandKind::Label(b) => f(ExprPart::Block(b)),
        }
    }
}

impl Expr {
    /// Calls `f` for the direct parts of the expression in the order of the text, without the
    /// constants in types and patterns.
    pub fn parts<'a>(&'a self, f: &mut dyn FnMut(ExprPart<'a>)) {
        use ExprPart::{Block as B, Expr as E};
        match &self.kind {
            ExprKind::IntLit { .. }
            | ExprKind::FloatLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::CharLit(_)
            | ExprKind::ByteLit(_)
            | ExprKind::StrLit(_)
            | ExprKind::ByteStrLit(_)
            | ExprKind::CStrLit(_)
            | ExprKind::InvalidLit(_)
            | ExprKind::Path { .. }
            | ExprKind::QualifiedPath(_)
            | ExprKind::Continue { .. }
            | ExprKind::OffsetOf { .. } => {}
            ExprKind::Block { block, .. } | ExprKind::ConstBlock(block) => f(B(block)),
            ExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => {
                f(E(cond));
                f(B(then_blk));
                else_expr.iter().for_each(|e| f(E(e)));
            }
            ExprKind::IfLet(i) => {
                f(E(&i.scrutinee));
                f(B(&i.then_blk));
                i.else_expr.iter().for_each(|e| f(E(e)));
            }
            ExprKind::Let { scrutinee, .. } => f(E(scrutinee)),
            ExprKind::Match {
                scrutinee, arms, ..
            } => {
                f(E(scrutinee));
                for a in arms {
                    a.guard.iter().for_each(|e| f(E(e)));
                    f(E(&a.body));
                }
            }
            ExprKind::Loop { body, .. } => f(B(body)),
            ExprKind::While(w) => {
                f(E(&w.cond));
                f(B(&w.body));
            }
            ExprKind::WhileLet(w) => {
                f(E(&w.scrutinee));
                f(B(&w.body));
            }
            ExprKind::For(l) => {
                f(E(&l.iter));
                f(B(&l.body));
            }
            ExprKind::Break { value, .. } | ExprKind::Return { value } | ExprKind::Yeet(value) => {
                value.iter().for_each(|e| f(E(e)));
            }
            ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } | ExprKind::Try(expr) => {
                f(E(expr));
            }
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::Assign { lhs, rhs }
            | ExprKind::CompoundAssign { lhs, rhs, .. } => {
                f(E(lhs));
                f(E(rhs));
            }
            ExprKind::Call { callee, args } => {
                f(E(callee));
                args.iter().for_each(|e| f(E(e)));
            }
            ExprKind::MethodCall(m) => {
                f(E(&m.receiver));
                m.args.iter().for_each(|e| f(E(e)));
            }
            ExprKind::Field { base, .. } | ExprKind::Await { future: base, .. } => f(E(base)),
            ExprKind::Index { base, index, .. } => {
                f(E(base));
                f(E(index));
            }
            ExprKind::Tuple(es) | ExprKind::Array(es) => es.iter().for_each(|e| f(E(e))),
            ExprKind::ArrayRepeat { value, count } => {
                f(E(value));
                f(E(count));
            }
            ExprKind::StructLit(s) => {
                s.fields.iter().for_each(|(_, e)| f(E(e)));
                s.base.iter().for_each(|e| f(E(e)));
            }
            ExprKind::Closure(c) => f(E(&c.body)),
            ExprKind::Async(a) => f(B(&a.body)),
            ExprKind::Range { start, end, .. } => {
                start.iter().chain(end).for_each(|e| f(E(e)));
            }
            ExprKind::TryBlock(t) => f(B(&t.body)),
            ExprKind::NakedAsm(a) => a.operands.iter().for_each(|o| o.parts(f)),
            ExprKind::InlineAsm(a) => a.operands.iter().for_each(|o| o.parts(f)),
        }
    }

    /// Adds the attributes written before the expression. Only closures keep them.
    pub fn with_attrs(mut self, list: Vec<Attr>) -> Self {
        if let ExprKind::Closure(c) = &mut self.kind {
            Rc::make_mut(c).attrs = list.into();
        }
        self
    }

    /// The attributes inside of the outermost block or `match`. If the expression is a statement,
    /// they are its own.
    pub fn inner_attrs(&self) -> &[Attr] {
        match &self.kind {
            ExprKind::Block { block, .. } => &block.attrs,
            ExprKind::Loop { body, .. } => &body.attrs,
            ExprKind::While(w) => &w.body.attrs,
            ExprKind::WhileLet(w) => &w.body.attrs,
            ExprKind::For(f) => &f.body.attrs,
            ExprKind::Match { attrs, .. } => attrs,
            _ => &[],
        }
    }

    /// Whether the syntax denotes a place: a path, a dereference, a field, or an element.
    pub fn is_place(&self) -> bool {
        matches!(
            self.kind,
            ExprKind::Path { .. }
                | ExprKind::Field { .. }
                | ExprKind::Index { .. }
                | ExprKind::Unary {
                    op: UnaryOp::Deref,
                    ..
                }
        )
    }
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    IntLit {
        value: IntLitVal,
        suffix: Option<IntSuffix>,
    },
    FloatLit(Box<FloatLitExpr>),
    BoolLit(bool),
    CharLit(char),
    ByteLit(u8),
    StrLit(String),
    ByteStrLit(Vec<u8>),
    CStrLit(Vec<u8>),
    /// A literal with a suffix that no expression has, and what is wrong.
    InvalidLit(String),
    Path {
        segs: Vec<String>,
        args: PathArgs,
    },
    QualifiedPath(Box<QualifiedPathExpr>),
    Block {
        label: Option<String>,
        is_unsafe: bool,
        block: Box<Block>,
    },
    ConstBlock(Box<Block>),
    If {
        cond: Box<Expr>,
        then_blk: Box<Block>,
        else_expr: Option<Box<Expr>>,
    },
    IfLet(Box<IfLetExpr>),
    Let {
        pat: Box<Pat>,
        scrutinee: Box<Expr>,
    },
    Match {
        /// As in a block.
        attrs: ThinVec<Attr>,
        scrutinee: Box<Expr>,
        arms: ThinVec<MatchArm>,
    },
    Loop {
        label: Option<String>,
        body: Box<Block>,
    },
    While(Box<WhileExpr>),
    WhileLet(Box<WhileLetExpr>),
    For(Box<ForExpr>),
    Break {
        label: Option<String>,
        value: Option<Box<Expr>>,
    },
    Continue {
        label: Option<String>,
    },
    Return {
        value: Option<Box<Expr>>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinOpKind,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Assign {
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    CompoundAssign {
        op: BinOpKind,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Cast {
        expr: Box<Expr>,
        ty: Box<TypeExpr>,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    MethodCall(Box<MethodCallExpr>),
    Await {
        future: Box<Expr>,
        pause: Pause,
    },
    Field {
        base: Box<Expr>,
        field: FieldName,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
        brackets: Span,
    },
    Tuple(Vec<Expr>),
    Array(Vec<Expr>),
    ArrayRepeat {
        value: Box<Expr>,
        count: Box<Expr>,
    },
    StructLit(Box<StructLitExpr>),
    /// Its type shares it, as the functions of the closure are lowered by themselves.
    Closure(Rc<ClosureExpr>),
    /// The same for an `async` block.
    Async(Rc<AsyncExpr>),
    Range {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        inclusive: bool,
        /// Whether it is `(..)`, which as the target of an assignment is a tuple.
        in_parens: bool,
    },
    Try(Box<Expr>),
    /// `do yeet value`: leaves the function or the `try` block with a failure made of the value.
    Yeet(Option<Box<Expr>>),
    TryBlock(Box<TryBlockExpr>),
    OffsetOf {
        ty: Box<TypeExpr>,
        fields: Vec<(FieldName, Span)>,
    },
    NakedAsm(Box<NakedAsmExpr>),
    InlineAsm(Box<InlineAsmExpr>),
}

#[derive(Debug, Clone)]
pub struct AsmOperandSpec {
    pub name: Option<String>,
    pub kind: AsmOperandKind,
    pub span: Span,
}

/// Where an operand is: `reg` or `"eax"`.
#[derive(Debug, Clone)]
pub enum AsmReg {
    Class(String),
    Named(String),
}

#[derive(Debug, Clone)]
pub enum AsmOperandKind {
    In {
        reg: AsmReg,
        expr: Box<Expr>,
    },
    Out {
        reg: AsmReg,
        late: bool,
        expr: Option<Box<Expr>>,
    },
    InOut {
        reg: AsmReg,
        late: bool,
        in_expr: Box<Expr>,
        output: AsmOutput,
    },
    Const(Box<Expr>),
    /// The path of a function or static.
    Sym(Box<Expr>),
    Label(Block),
}

impl AsmOperandKind {
    pub fn reg(&self) -> Option<&AsmReg> {
        match self {
            Self::In { reg, .. } | Self::Out { reg, .. } | Self::InOut { reg, .. } => Some(reg),
            Self::Const(_) | Self::Sym(_) | Self::Label(_) => None,
        }
    }
}

/// Where the value of a register goes that an operand has also set.
#[derive(Debug, Clone)]
pub enum AsmOutput {
    /// To the place that the operand is.
    Same,
    Place(Box<Expr>),
    Discarded,
}

#[derive(Debug, Clone, Default)]
pub struct AsmOptions {
    pub pure_asm: bool,
    pub nomem: bool,
    pub readonly: bool,
    pub preserves_flags: bool,
    pub noreturn: bool,
    pub nostack: bool,
    pub att_syntax: bool,
    pub raw: bool,
}

#[cfg(test)]
mod size_tests {
    use super::{Expr, GenericParam, Item, Pat, Stmt, TypeExpr};

    #[test]
    fn ast_node_sizes_are_compact() {
        #[cfg(target_pointer_width = "64")]
        {
            assert!(
                core::mem::size_of::<Expr>() <= 48,
                "Expr grew to {} bytes",
                core::mem::size_of::<Expr>()
            );
            assert!(
                core::mem::size_of::<Stmt>() <= 64,
                "Stmt grew to {} bytes",
                core::mem::size_of::<Stmt>()
            );
            assert!(
                core::mem::size_of::<Item>() <= 64,
                "Item grew to {} bytes",
                core::mem::size_of::<Item>()
            );
            assert!(
                core::mem::size_of::<TypeExpr>() <= 48,
                "TypeExpr grew to {} bytes",
                core::mem::size_of::<TypeExpr>()
            );
            assert!(
                core::mem::size_of::<Pat>() <= 48,
                "Pat grew to {} bytes",
                core::mem::size_of::<Pat>()
            );
            assert!(
                core::mem::size_of::<GenericParam>() <= 16,
                "GenericParam grew to {} bytes",
                core::mem::size_of::<GenericParam>()
            );
        }
    }
}
