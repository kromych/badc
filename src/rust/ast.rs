//! Abstract Syntax Tree for the Rust frontend.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

use super::span::Span;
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

#[derive(Debug, Clone, Default)]
pub struct PathArgsInner {
    pub parent_ty_args: Vec<GenericArg>,
    pub ty_args: Vec<GenericArg>,
}

/// Optional boxed turbofish generic arguments for `ExprKind::Path`.
/// Uses 8 bytes inline and performs zero heap allocations when both
/// `parent_ty_args` and `ty_args` are empty (the common case for identifier paths).
#[derive(Debug, Clone, Default)]
pub struct PathArgs(Option<Box<PathArgsInner>>);

impl PathArgs {
    pub const EMPTY: Self = Self(None);

    #[inline]
    pub fn new(parent_ty_args: Vec<GenericArg>, ty_args: Vec<GenericArg>) -> Self {
        if parent_ty_args.is_empty() && ty_args.is_empty() {
            Self(None)
        } else {
            Self(Some(Box::new(PathArgsInner {
                parent_ty_args,
                ty_args,
            })))
        }
    }

    #[inline]
    pub fn parent_ty_args(&self) -> &[GenericArg] {
        match &self.0 {
            Some(inner) => &inner.parent_ty_args,
            None => &[],
        }
    }

    #[inline]
    pub fn ty_args(&self) -> &[GenericArg] {
        match &self.0 {
            Some(inner) => &inner.ty_args,
            None => &[],
        }
    }

    /// The arguments of the type that a constructor makes: `E::A::<u8>` or `E::<u8>::A`.
    pub fn adt_args(&self) -> &[GenericArg] {
        match self.ty_args() {
            [] => self.parent_ty_args(),
            own => own,
        }
    }

    pub fn into_adt_args(self) -> Vec<GenericArg> {
        match self.into_parts() {
            (parent, own) if own.is_empty() => parent,
            (_, own) => own,
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    #[inline]
    pub fn into_parts(self) -> (Vec<GenericArg>, Vec<GenericArg>) {
        match self.0 {
            Some(inner) => (inner.parent_ty_args, inner.ty_args),
            None => (Vec::new(), Vec::new()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Crate {
    pub attrs: Vec<Attr>,
    pub items: Vec<Item>,
    /// The names with which its paths begin, also those that macros make. Those of other crates
    /// are among them, and so are those of modules and types.
    pub path_roots: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct Attr {
    pub path: Vec<String>,
    pub args: AttrArgs,
    pub span: Span,
}

/// The positions in a call, by `rustc_legacy_const_generics`, of the arguments that stand for the
/// const parameters of the function.
pub fn legacy_const_positions(attrs: &[Attr]) -> Vec<usize> {
    let is_it = |a: &&Attr| a.path == ["rustc_legacy_const_generics"];
    let Some(AttrArgs::List(list)) = attrs.iter().find(is_it).map(|a| &a.args) else {
        return Vec::new();
    };
    let positions = list.iter().filter_map(|meta| match meta {
        AttrMeta::Int(n) => usize::try_from(*n).ok(),
        _ => None,
    });
    positions.collect()
}

/// The message of `diagnostic::on_unimplemented` for a type that has no impl of the trait.
pub fn unimplemented_message(attrs: &[Attr]) -> Option<String> {
    attrs.iter().find_map(|a| match &a.args {
        AttrArgs::List(list)
            if a.path == ["diagnostic", "on_unimplemented"]
                || a.path == ["rustc_on_unimplemented"] =>
        {
            list.iter().find_map(|meta| match meta {
                AttrMeta::NameValue { key, val } if key == "message" => Some(val.clone()),
                _ => None,
            })
        }
        _ => None,
    })
}

#[derive(Debug, Clone)]
pub enum AttrArgs {
    Empty,
    EqStr(String),
    EqInt(i64),
    List(Vec<AttrMeta>),
    Raw(String),
}

#[derive(Debug, Clone)]
pub enum AttrMeta {
    Word(String),
    NameValue { key: String, val: String },
    List { name: String, items: Vec<AttrMeta> },
    RawList { name: String, raw: String },
    Int(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Vis {
    #[default]
    Private,
    Pub,
    PubCrate,
    PubSuper,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub attrs: Vec<Attr>,
    pub vis: Vis,
    /// The `default` qualifier of a specializable impl or impl item.
    pub is_default: bool,
    pub kind: ItemKind,
    pub span: Span,
    /// The items that blocks in this one declare.
    pub blocks: ThinVec<BlockItems>,
}

impl Item {
    /// An item without attributes, visible in its module.
    pub fn new(kind: ItemKind, span: Span) -> Self {
        Self {
            attrs: Vec::new(),
            vis: Vis::Private,
            is_default: false,
            kind,
            span,
            blocks: ThinVec::new(),
        }
    }
}

/// Identifies a block that declares items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockId(u32);

impl BlockId {
    pub(crate) fn fresh() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        BlockId(NEXT.fetch_add(1, Ordering::Relaxed))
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
    pub generics: Vec<GenericParam>,
    pub where_clause: Vec<WherePredicate>,
    pub ty: TypeExpr,
}

#[derive(Debug, Clone)]
pub struct ExternCrateDecl {
    pub name: String,
    pub alias: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ModDecl {
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone)]
pub enum ItemKind {
    Fn(Box<FnDecl>),
    Struct(Box<StructDecl>),
    Enum(Box<EnumDecl>),
    Union(Box<UnionDecl>),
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
}

#[derive(Debug, Clone)]
pub enum UseTree {
    Path { prefix: String, rest: Box<UseTree> },
    Name { name: String, alias: Option<String> },
    Glob,
    Group(Vec<UseTree>),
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

#[derive(Debug, Clone)]
pub struct FnBound {
    pub kind: FnKind,
    pub params: Vec<TypeExpr>,
    pub ret: Option<Box<TypeExpr>>,
    pub is_async: bool,
    pub span: Span,
}

impl FnBound {
    fn any(&self, f: &mut dyn FnMut(TypePart<'_>) -> bool) -> bool {
        let mut types = self.params.iter().chain(self.ret.as_deref());
        types.any(|t| t.any(f))
    }
}

/// One of the bounds in `A<X> + Fn(Y) -> Z + ?Sized`. Lifetimes are not kept.
#[derive(Debug, Clone)]
pub enum Bound {
    Trait(TraitBound),
    Fn(Box<FnBound>),
    /// `?Sized`.
    MaybeUnsized,
}

#[derive(Debug, Clone)]
pub struct TraitBound {
    pub path: Vec<String>,
    pub args: Vec<GenericArg>,
    pub assocs: Vec<AssocConstraint>,
    pub span: Span,
}

/// `Name<Args> = Type` or `Name<Args>: Bounds` among the arguments of a trait.
#[derive(Debug, Clone)]
pub struct AssocConstraint {
    pub name: String,
    pub args: Vec<GenericArg>,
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
    pub ty: TypeExpr,
    pub bounds: Vec<Bound>,
}

impl Bound {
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
            Bound::MaybeUnsized => false,
        }
    }

    fn for_each_type(&mut self, f: &mut dyn FnMut(&mut TypeExpr)) {
        match self {
            Bound::Trait(t) => {
                types_of_args(&mut t.args, f);
                for a in &mut t.assocs {
                    types_of_args(&mut a.args, f);
                    match &mut a.kind {
                        AssocConstraintKind::Is(ty) => ty.for_each_type(f),
                        AssocConstraintKind::Bounds(list) => {
                            list.iter_mut().for_each(|b| b.for_each_type(f));
                        }
                    }
                }
            }
            Bound::Fn(b) => {
                let types = b.params.iter_mut().chain(b.ret.as_deref_mut());
                types.for_each(|t| t.for_each_type(f));
            }
            Bound::MaybeUnsized => {}
        }
    }
}

#[derive(Debug, Clone)]
pub struct TypeGenericParam {
    pub name: String,
    pub bounds: Vec<Bound>,
    pub fn_bound: Option<FnBound>,
    pub trait_bounds: Vec<Vec<String>>,
    pub trait_bound_args: Vec<(Vec<String>, Vec<GenericArg>)>,
    pub assoc_bounds: Vec<(Vec<String>, String, TypeExpr)>,
    pub default: Option<TypeExpr>,
    pub span: Span,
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

#[derive(Debug, Clone)]
pub enum GenericArg {
    Type(TypeExpr),
    Const(Expr),
}

#[derive(Debug, Clone)]
pub struct FnDecl {
    pub name: String,
    pub name_span: Span,
    pub generics: Vec<GenericParam>,
    pub where_clause: Vec<WherePredicate>,
    pub where_assoc_bounds: Vec<(TypeExpr, Vec<String>, String, TypeExpr)>,
    pub where_trait_bounds: Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)>,
    pub is_unsafe: bool,
    pub is_const: bool,
    pub abi: Option<String>,
    /// Shared by the clones of the declaration, as the body is.
    pub params: alloc::rc::Rc<[FnParam]>,
    pub is_variadic: bool,
    pub ret: Option<TypeExpr>,
    pub body: Option<alloc::rc::Rc<Block>>,
    /// The feature that crates other than the library must turn on to use the function.
    pub unstable: Option<alloc::rc::Rc<str>>,
    pub span: Span,
}

impl FnDecl {
    /// Whether the first parameter is `self`, in any of its forms.
    pub fn has_self(&self) -> bool {
        match self.params.first() {
            Some(FnParam::SelfParam { .. }) => true,
            Some(FnParam::Typed { pat, .. }) => {
                matches!(&pat.kind, PatKind::Ident { name, .. } if name == "self")
            }
            None => false,
        }
    }

    /// The types of the parameters other than `self`.
    pub fn typed_params(&self) -> impl Iterator<Item = &TypeExpr> {
        self.params.iter().filter_map(|p| match p {
            FnParam::Typed { ty, .. } => Some(ty),
            FnParam::SelfParam { .. } => None,
        })
    }
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum FnParam {
    SelfParam {
        is_ref: bool,
        is_mut: bool,
        span: Span,
    },
    Typed {
        pat: Pat,
        ty: TypeExpr,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct StructDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub where_clause: Vec<WherePredicate>,
    pub where_bounds: WhereBounds,
    pub kind: StructKind,
    pub span: Span,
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
}

impl<'a> From<&'a FieldDecl> for DeclaredField<'a> {
    fn from(f: &'a FieldDecl) -> Self {
        Self {
            name: f.name.clone(),
            ty: &f.ty,
            vis: f.vis,
            default: f.default.as_ref(),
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
        };
        match self {
            StructKind::Unit => Vec::new(),
            StructKind::Tuple(fields) => fields.iter().enumerate().map(of_tuple).collect(),
            StructKind::Named(fields) => fields.iter().map(DeclaredField::from).collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct EnumDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub where_clause: Vec<WherePredicate>,
    pub where_bounds: WhereBounds,
    pub variants: Vec<VariantDecl>,
    pub span: Span,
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
pub struct UnionDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    pub where_clause: Vec<WherePredicate>,
    pub where_bounds: WhereBounds,
    pub fields: Vec<FieldDecl>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ConstDecl {
    pub name: String,
    pub ty: TypeExpr,
    pub init: alloc::rc::Rc<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct StaticDecl {
    pub name: String,
    pub is_mut: bool,
    pub ty: TypeExpr,
    pub init: Option<alloc::rc::Rc<Expr>>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct ExternBlock {
    pub abi: Option<String>,
    pub items: Vec<Item>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct TraitDecl {
    pub name: String,
    pub generics: Vec<GenericParam>,
    /// The supertraits.
    pub bounds: Vec<Bound>,
    pub where_clause: Vec<WherePredicate>,
    pub supertraits: Vec<Vec<String>>,
    pub supertrait_bound_args: Vec<(Vec<String>, Vec<GenericArg>)>,
    pub supertrait_assocs: Vec<(Vec<String>, String, TypeExpr)>,
    pub supertrait_fn_bound: Option<FnBound>,
    /// The where clause, without the bounds of parameters and of `Self`.
    pub where_bounds: WhereBounds,
    pub items: Vec<TraitItem>,
    /// The attributes of each of `items`.
    pub item_attrs: Vec<Vec<Attr>>,
    pub is_alias: bool,
    pub is_auto: bool,
    /// The message of `on_unimplemented`, in which `{Self}` and `{T}` are the arguments.
    pub message: Option<String>,
    pub span: Span,
}

impl TraitDecl {
    /// The bounds of `Self`, which declare the supertraits.
    pub fn self_bounds(&self) -> impl Iterator<Item = &Bound> {
        let is_self = |w: &&WherePredicate| w.ty.as_ident() == Some("Self");
        let clause = self.where_clause.iter().filter(is_self);
        self.bounds.iter().chain(clause.flat_map(|w| &w.bounds))
    }
}

#[derive(Debug, Clone)]
pub enum TraitItem {
    Fn(FnDecl),
    Type {
        name: String,
        generics: Vec<GenericParam>,
        bounds: Vec<Bound>,
        where_clause: Vec<WherePredicate>,
        fn_bound: Option<Box<FnBound>>,
        trait_bound_args: Vec<(Vec<String>, Vec<GenericArg>)>,
        assoc_bounds: Vec<(Vec<String>, String, TypeExpr)>,
        default: Option<TypeExpr>,
        span: Span,
    },
    Const {
        name: String,
        ty: TypeExpr,
        default: Option<alloc::rc::Rc<Expr>>,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct ImplBlock {
    pub is_negative: bool,
    pub is_default: bool,
    pub generics: Vec<GenericParam>,
    pub where_clause: Vec<WherePredicate>,
    pub where_assoc_bounds: Vec<(TypeExpr, Vec<String>, String, TypeExpr)>,
    pub where_trait_bounds: Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)>,
    pub trait_path: Option<(Vec<String>, Vec<GenericArg>)>,
    /// The place of the trait, or else of the type.
    pub trait_span: Span,
    pub target: TypeExpr,
    pub items: Vec<Item>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct TypeExpr {
    pub kind: TypeExprKind,
    pub span: Span,
}

impl TypeExpr {
    pub fn ident(name: &str, span: Span) -> Self {
        Self {
            kind: TypeExprKind::Path {
                segs: alloc::vec![String::from(name)],
                args: ThinVec::new(),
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
            TypeExprKind::Slice(t)
            | TypeExprKind::Ptr { inner: t, .. }
            | TypeExprKind::Ref { inner: t, .. } => t.any(f),
            TypeExprKind::FnPtr(p) => p.params.iter().chain(p.ret.as_deref()).any(|t| t.any(f)),
            TypeExprKind::Impl(list) | TypeExprKind::Dyn(list) => list.iter().any(|b| b.any(f)),
            TypeExprKind::ImplFn(b) => b.any(f),
            TypeExprKind::ImplTrait(t) => {
                t.bound_args.iter().any(|(_, args)| any_arg(args, f))
                    || t.assoc_bounds.iter().any(|(_, _, t)| t.any(f))
                    || t.where_bounds.any(f)
            }
            TypeExprKind::DynTrait(t) => {
                any_arg(&t.args, f)
                    || t.assoc_bindings.iter().any(|(_, t)| t.any(f))
                    || t.fn_bound.as_ref().is_some_and(|b| b.any(f))
            }
            TypeExprKind::Never | TypeExprKind::Infer => false,
        }
    }

    /// Calls `f` for the types written inside this one and then for this one.
    pub fn for_each_type(&mut self, f: &mut dyn FnMut(&mut TypeExpr)) {
        match &mut self.kind {
            TypeExprKind::Path { args, .. } => types_of_args(args, f),
            TypeExprKind::Qualified(q) => {
                q.self_ty.for_each_type(f);
                types_of_args(&mut q.trait_args, f);
                types_of_args(&mut q.args, f);
            }
            TypeExprKind::Tuple(ts) => ts.iter_mut().for_each(|t| t.for_each_type(f)),
            TypeExprKind::Array(t, _)
            | TypeExprKind::Slice(t)
            | TypeExprKind::Ptr { inner: t, .. }
            | TypeExprKind::Ref { inner: t, .. } => t.for_each_type(f),
            TypeExprKind::FnPtr(p) => {
                let types = p.params.iter_mut().chain(p.ret.as_deref_mut());
                types.for_each(|t| t.for_each_type(f));
            }
            TypeExprKind::Impl(list) | TypeExprKind::Dyn(list) => {
                list.iter_mut().for_each(|b| b.for_each_type(f));
            }
            TypeExprKind::ImplFn(_)
            | TypeExprKind::ImplTrait(_)
            | TypeExprKind::DynTrait(_)
            | TypeExprKind::Never
            | TypeExprKind::Infer => {}
        }
        f(self);
    }

    pub fn is_impl_trait(&self) -> bool {
        matches!(
            self.kind,
            TypeExprKind::Impl(_) | TypeExprKind::ImplTrait(_) | TypeExprKind::ImplFn(_)
        )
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

/// A part of a type that [`TypeExpr::any`] looks at.
pub enum TypePart<'a> {
    Type(&'a TypeExpr),
    Const(&'a Expr),
}

fn any_arg(args: &[GenericArg], f: &mut dyn FnMut(TypePart<'_>) -> bool) -> bool {
    args.iter().any(|a| match a {
        GenericArg::Type(t) => t.any(f),
        GenericArg::Const(e) => f(TypePart::Const(e)),
    })
}

fn types_of_args(args: &mut [GenericArg], f: &mut dyn FnMut(&mut TypeExpr)) {
    for a in args {
        if let GenericArg::Type(t) = a {
            t.for_each_type(f);
        }
    }
}

#[derive(Debug, Clone)]
pub struct QualifiedTypeExpr {
    pub self_ty: Box<TypeExpr>,
    pub trait_path: Option<Vec<String>>,
    pub trait_args: Vec<GenericArg>,
    pub assoc: String,
    pub args: Vec<GenericArg>,
}

/// Whether an ABI string names a calling convention of C functions.
pub fn is_c_abi(abi: Option<&str>) -> bool {
    matches!(
        abi.map(|a| a.strip_suffix("-unwind").unwrap_or(a)),
        Some(
            "C" | "system"
                | "cdecl"
                | "stdcall"
                | "fastcall"
                | "thiscall"
                | "vectorcall"
                | "win64"
                | "sysv64"
                | "efiapi"
                | "aapcs"
        )
    )
}

#[derive(Debug, Clone)]
pub struct FnPtrTypeExpr {
    pub params: Vec<TypeExpr>,
    pub ret: Option<Box<TypeExpr>>,
    pub abi: Option<String>,
    pub is_variadic: bool,
}

#[derive(Debug, Clone)]
pub struct ImplTraitTypeExpr {
    pub bounds: Vec<Vec<String>>,
    pub bound_args: Vec<(Vec<String>, Vec<GenericArg>)>,
    pub assoc_bounds: Vec<(Vec<String>, String, TypeExpr)>,
    /// The bounds of its associated types, `impl Trait<Item: Bound>`.
    pub where_bounds: WhereBounds,
}

/// The bounds that a where clause puts on types other than a parameter.
#[derive(Debug, Clone, Default)]
pub struct WhereBounds {
    /// `Type: Trait<Name = Bound>`.
    pub assocs: Vec<(TypeExpr, Vec<String>, String, TypeExpr)>,
    /// `Type: Trait<Args>`.
    pub traits: Vec<(TypeExpr, Vec<String>, Vec<GenericArg>)>,
}

impl WhereBounds {
    fn any(&self, f: &mut dyn FnMut(TypePart<'_>) -> bool) -> bool {
        self.assocs.iter().any(|(t, _, _, b)| t.any(f) || b.any(f))
            || self
                .traits
                .iter()
                .any(|(t, _, args)| t.any(f) || any_arg(args, f))
    }

    pub fn is_empty(&self) -> bool {
        self.assocs.is_empty() && self.traits.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct DynTraitTypeExpr {
    pub path: Vec<String>,
    pub args: Vec<GenericArg>,
    pub assoc_bindings: Vec<(String, TypeExpr)>,
    pub fn_bound: Option<FnBound>,
}

#[derive(Debug, Clone)]
pub enum TypeExprKind {
    Path {
        segs: Vec<String>,
        args: ThinVec<GenericArg>,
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
        mutable: bool,
        inner: Box<TypeExpr>,
    },
    FnPtr(Box<FnPtrTypeExpr>),
    Impl(Vec<Bound>),
    Dyn(Vec<Bound>),
    // The kinds in place of the two above that only the old type checker knows.
    ImplFn(Box<FnBound>),
    ImplTrait(Box<ImplTraitTypeExpr>),
    DynTrait(Box<DynTraitTypeExpr>),
    Never,
    Infer,
}

#[derive(Debug, Clone)]
pub struct Pat {
    pub kind: PatKind,
    pub span: Span,
}

impl Pat {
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
            | PatKind::Lit(_)
            | PatKind::Range { .. }
            | PatKind::Path(..)
            | PatKind::QualifiedPath(_) => false,
        }
    }
}

impl PatKind {
    pub fn path(segs: Vec<String>) -> Self {
        PatKind::Path(segs, ThinVec::default())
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
    pub ty_args: Vec<GenericArg>,
    pub fields: Vec<FieldPat>,
    pub rest: bool,
}

#[derive(Debug, Clone)]
pub struct SlicePat {
    pub prefix: Vec<Pat>,
    pub rest: Option<Option<String>>,
    /// `ref` or `ref mut` before the binding of the rest.
    pub rest_ref: Option<bool>,
    pub suffix: Vec<Pat>,
}

#[derive(Debug, Clone)]
pub enum PatKind {
    Wildcard,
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
    Path(Vec<String>, ThinVec<GenericArg>),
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
}

#[derive(Debug, Clone)]
pub struct Block {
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

impl core::fmt::Display for FieldName {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Named(name) => f.write_str(name),
            Self::Index(i) => write!(f, "{i}"),
        }
    }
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
    pub trait_args: Vec<GenericArg>,
    pub item: String,
    pub ty_args: Vec<GenericArg>,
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
    pub ty_args: Vec<GenericArg>,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct StructLitExpr {
    pub path: Vec<String>,
    pub ty_args: Vec<GenericArg>,
    pub fields: Vec<(String, Expr)>,
    /// `..value`
    pub base: Option<Box<Expr>>,
    /// Ends with `..`, which has no value.
    pub has_rest: bool,
}

#[derive(Debug, Clone)]
pub struct AsyncExpr {
    pub is_move: bool,
    pub ret: Option<Box<TypeExpr>>,
    pub body: Block,
    /// It is the body of an `async` function or closure, whose parameters belong to the future.
    pub capture_all_locals: bool,
}

#[derive(Debug, Clone)]
pub struct FormatPrintExpr {
    pub stderr: bool,
    pub newline: bool,
    pub fmt: String,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct FormatWriteExpr {
    pub target: Box<Expr>,
    /// Whether `write_fmt` is looked up as a method, or is the one of `core::fmt::Write`.
    pub is_method: bool,
    pub newline: bool,
    pub fmt: String,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct TryBlockExpr {
    pub ty: Option<Box<TypeExpr>>,
    pub body: Block,
}

#[derive(Debug, Clone)]
pub struct PanicExpr {
    pub fmt: Option<String>,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct AssertEqExpr {
    pub is_ne: bool,
    pub lhs: Box<Expr>,
    pub rhs: Box<Expr>,
    pub msg: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NakedAsmExpr {
    pub templates: Vec<String>,
    pub operands: Vec<AsmOperandSpec>,
    pub options: AsmOptions,
}

#[derive(Debug, Clone, Default)]
pub struct InlineAsmExpr {
    pub templates: Vec<String>,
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
    fn parts<'a>(&'a self, f: &mut dyn FnMut(ExprPart<'a>)) {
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
            ExprKind::Match { scrutinee, arms } => {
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
            ExprKind::Field { base, .. } => f(E(base)),
            ExprKind::Index { base, index } => {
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
            ExprKind::Closure { body, .. } => f(E(body)),
            ExprKind::Async(a) => f(B(&a.body)),
            ExprKind::Range { start, end, .. } => {
                start.iter().chain(end).for_each(|e| f(E(e)));
            }
            ExprKind::TryBlock(t) => f(B(&t.body)),
            ExprKind::FormatPrint(p) => p.args.iter().for_each(|e| f(E(e))),
            ExprKind::FormatWrite(w) => {
                f(E(&w.target));
                w.args.iter().for_each(|e| f(E(e)));
            }
            ExprKind::Panic(p) => p.args.iter().for_each(|e| f(E(e))),
            ExprKind::AssertEq(a) => {
                f(E(&a.lhs));
                f(E(&a.rhs));
            }
            ExprKind::NakedAsm(a) => a.operands.iter().for_each(|o| o.parts(f)),
            ExprKind::InlineAsm(a) => a.operands.iter().for_each(|o| o.parts(f)),
        }
    }

    /// Adds the attributes written before the expression. Only closures keep them.
    pub fn with_attrs(mut self, list: Vec<Attr>) -> Self {
        if let ExprKind::Closure { attrs, .. } = &mut self.kind {
            *attrs = list.into();
        }
        self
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
        scrutinee: Box<Expr>,
        arms: Vec<MatchArm>,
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
    Field {
        base: Box<Expr>,
        field: FieldName,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    Tuple(Vec<Expr>),
    Array(Vec<Expr>),
    ArrayRepeat {
        value: Box<Expr>,
        count: Box<Expr>,
    },
    StructLit(Box<StructLitExpr>),
    Closure {
        attrs: ThinVec<Attr>,
        is_move: bool,
        params: ThinVec<ClosureParam>,
        ret: Option<Box<TypeExpr>>,
        body: Box<Expr>,
    },
    Async(Box<AsyncExpr>),
    Range {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        inclusive: bool,
    },
    FormatPrint(Box<FormatPrintExpr>),
    FormatWrite(Box<FormatWriteExpr>),
    Try(Box<Expr>),
    /// `do yeet value`: leaves the function or the `try` block with a failure made of the value.
    Yeet(Option<Box<Expr>>),
    TryBlock(Box<TryBlockExpr>),
    Panic(Box<PanicExpr>),
    AssertEq(Box<AssertEqExpr>),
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

#[derive(Debug, Clone)]
pub enum AsmOperandKind {
    In {
        reg: String,
        expr: Box<Expr>,
    },
    Out {
        reg: String,
        late: bool,
        expr: Option<Box<Expr>>,
    },
    InOut {
        reg: String,
        late: bool,
        in_expr: Box<Expr>,
        output: AsmOutput,
    },
    Const(Box<Expr>),
    /// The path of a function or static.
    Sym(Box<Expr>),
    Label(Block),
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
