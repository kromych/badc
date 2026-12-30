//! The types of the syntax tree in an image. Each has its fields in the order of these lists,
//! and an enum has the position of its variant first. A field or a variant that is not listed
//! does not compile.

use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::vec::Vec;

use super::{Reader, Stored, Writer};
use crate::rust::ast::*;
use crate::rust::call_kind::{Abi, CallKind};
use crate::rust::hygiene::Context;
use crate::rust::links::{LinkKind, NativeLink};
use crate::rust::macro_names::{MacroImport, MacroImports, std_derive};
use crate::rust::target_features::TargetFeatures;
use crate::rust::text::Text;
use crate::rust::token::{
    Delim, FloatLit, FloatSuffix, FragGroup, IntSuffix, InvalidLit, Kw, Token, TokenKind, Wide,
};

macro_rules! structs {
    ($($name:ident { $($field:ident),* $(,)? })*) => { $(
        impl Stored for $name {
            fn write(&self, w: &mut Writer) {
                let Self { $($field),* } = self;
                $($field.write(w);)*
            }
            fn read(r: &mut Reader<'_>) -> Self {
                $(let $field = Stored::read(r);)*
                Self { $($field),* }
            }
        }
    )* };
}

macro_rules! enums {
    ($($name:ident {
        $($variant:ident $(($($part:ident),*))? $({ $($field:ident),* })?),* $(,)?
    })*) => { $(
        const _: () = {
            enum Tag {
                $($variant),*
            }
            impl Stored for $name {
                fn write(&self, w: &mut Writer) {
                    match self { $(
                        Self::$variant $(($($part),*))? $({ $($field),* })? => {
                            w.out.push(Tag::$variant as u8);
                            $($($part.write(w);)*)?
                            $($($field.write(w);)*)?
                        }
                    )* }
                }
                fn read(r: &mut Reader<'_>) -> Self {
                    let tag = r.byte();
                    $(
                        if tag == Tag::$variant as u8 {
                            $($(let $part = Stored::read(r);)*)?
                            $($(let $field = Stored::read(r);)*)?
                            return Self::$variant $(($($part),*))? $({ $($field),* })?;
                        }
                    )*
                    r.unknown(stringify!($name))
                }
            }
        };
    )* };
}

structs! {
    FloatLit { value, suffix, raw }
    InvalidLit { text, reason }
    Lifetime { name, span }
    PathArgsInner { parent_ty_args, ty_args }
    Item { attrs, vis, is_default, kind, span, within, blocks }
    BlockItems { id, items, blocks }
    TypeAliasDecl { name, generics, where_clause, late_where, ty }
    ExternCrateDecl { name, alias }
    ModDecl { name, items }
    SpannedName { text, span }
    FnBound { binder, path, params, ret, span }
    TraitBound { binder, path, args, assocs, span }
    AssocConstraint { name, args, kind, span }
    WherePredicate { binder, ty, bounds }
    LifetimePredicate { lifetime, bounds }
    WhereClause { lifetimes, types }
    TypeGenericParam { name, is_implicit, bounds, default, may_dangle, unstable, span }
    LifetimeParam { lifetime, bounds, may_dangle }
    GenericParams { lifetimes, params }
    ConstGenericParam { name, ty, default, span }
    FnDecl {
        name, name_span, generics, where_clause, call, is_const, params, ret, body, unstable,
        unstable_in_constants, features, span,
    }
    AdtDecl { name, name_span, generics, where_clause, body }
    FieldDecl { attrs, vis, name, ty, default, span }
    TupleFieldDecl { attrs, vis, ty, span }
    VariantDecl { attrs, name, kind, discriminant, is_default, span }
    ConstDecl { name, ty, init, span }
    StaticDecl { name, is_mut, is_unsafe, ty, init, span }
    ExternBlock { is_unsafe, links, wasm_module, items, span }
    ForeignItem { attrs, decl, kind, is_qualified, ordinal, span }
    Decl { vis, within }
    TraitDecl {
        name, generics, bounds, where_clause, items, item_attrs, is_alias, is_auto, is_unsafe,
        implementers, message, notes, span,
    }
    ImplBlock {
        is_unsafe, is_negative, is_default, is_derived, generics, where_clause, trait_path,
        trait_span, target, items, span,
    }
    TypeExpr { kind, span }
    QualifiedTypeExpr { self_ty, trait_path, trait_args, assoc, args }
    FnPtrTypeExpr { binder, params, ret, call }
    Pat { kind, span }
    TupleStructPat { path, args, elems, rest_pos }
    StructPat { path, args, fields, rest }
    SlicePat { prefix, rest, suffix }
    RestPat { span, binding }
    RestBinding { name, is_mut, by_ref }
    FieldPat { name, pat, span }
    Block { attrs, stmts, tail, items, span }
    Stmt { kind, span }
    LetStmt { pat, ty, init, else_blk, is_super }
    MatchArm { pat, guard, body, span }
    ClosureExpr { attrs, is_move, params, ret, body }
    ClosureParam { pat, ty, span }
    Expr { kind, span }
    FloatLitExpr { value, suffix, raw }
    QualifiedPathExpr { self_ty, trait_path, trait_args, item, ty_args }
    IfLetExpr { pat, scrutinee, then_blk, else_expr }
    WhileExpr { label, cond, body }
    WhileLetExpr { label, pat, scrutinee, body }
    ForExpr { label, pat, iter, body }
    MethodCallExpr { receiver, method, span, ty_args, args }
    StructLitExpr { path, args, fields, base, has_rest }
    AsyncExpr { of, ret, body }
    TryBlockExpr { ty, body }
    NakedAsmExpr { template, operands, options, span }
    InlineAsmExpr { template, operands, clobber_abis, options }
    AsmOperandSpec { name, kind, span }
    AsmOptions {
        pure_asm, nomem, readonly, preserves_flags, noreturn, nostack, att_syntax, raw,
    }
    Attr { path, args, is_unsafe, span, at, context }
    CallKind { abi, is_unsafe, is_variadic }
    NativeLink { name, kind, is_verbatim }
    Token { kind, span, is_raw, is_joint, spelling, context }
    MacroImport { is_unclear, is_repeated, is_wider }
    MacroImports { known, missing }
}

enums! {
    LifetimeName { Static, Anonymous, Named(name) }
    Vis { Pub, PubCrate, Above(levels) }
    ItemKind {
        Fn(decl), Adt(decl), TypeAlias(decl), Const(decl), Static(decl), ExternBlock(block),
        ExternCrate(decl), Trait(decl), Impl(block), Mod(decl), Use(tree), GlobalAsm(asm),
        Derives(decl),
    }
    FnBody { Block(part), Asm(asm) }
    UseTree { Path { prefix, rest }, Name { name, alias }, Glob, Group(list) }
    Bound { Trait(bound), Fn(bound), Relaxed(bound), Outlives(lifetime), Captures(args, span) }
    AssocConstraintKind { Is(ty), Bounds(list) }
    GenericParam { Type(param), Const(param) }
    GenericArg { Type(ty), Const(value) }
    SelfBy { Value { is_mut }, Ref { lifetime, mutable } }
    FnParam { SelfParam { by, span }, Typed { pat, ty, span }, Variadic { pat, span } }
    AdtBody { Struct(kind), Enum(variants), Union(fields) }
    StructKind { Unit, Tuple(fields), Named(fields) }
    ForeignKind { Fn(decl), Static(decl), Type(name) }
    Implementers { Anyone, Within(vis), Compiler }
    TraitItem {
        Fn(decl),
        Type { name, generics, bounds, where_clause, default, span },
        Const { name, ty, default, span },
    }
    TypeExprKind {
        Path { segs, args }, Qualified(ty), Tuple(list), Array(ty, len), Slice(ty),
        Ptr { mutable, inner }, Ref { lifetime, mutable, inner }, FnPtr(ty), Impl(bounds),
        Dyn { bounds, is_bare }, Never, Infer,
    }
    PatKind {
        Wildcard, Rest, Ident { is_mut, by_ref, name, subpat }, Lit(lit),
        Range { lo, hi, inclusive }, Path(segs, args), QualifiedPath(path), TupleStruct(pat),
        Struct(pat), Tuple { elems, rest_pos }, Slice(pat), Ref { mutable, inner }, Or(list),
    }
    LitPat {
        Int { neg, value, suffix }, Float { neg, lit }, Bool(value), Char(value), Byte(value),
        Str(text), ByteStr(bytes), Invalid(text),
    }
    StmtKind { Let(stmt), Expr { expr, has_semi } }
    UnaryOp { Neg, Not, Deref, AddrOf, AddrOfMut, RawAddrOfConst, RawAddrOfMut }
    BinOpKind {
        Add, Sub, Mul, Div, Rem, BitAnd, BitOr, BitXor, Shl, Shr, Eq, Ne, Lt, Le, Gt, Ge,
        LogAnd, LogOr,
    }
    FieldName { Named(name), Index(i) }
    Pause { Await, Yield }
    AsyncOf { Block { is_move }, Gen { is_move, owns_params }, Fn, Closure }
    AsmPiece { Text(text), Operand { index, modifier, span } }
    ExprKind {
        IntLit { value, suffix }, FloatLit(lit), BoolLit(value), CharLit(value), ByteLit(value),
        StrLit(text), ByteStrLit(bytes), CStrLit(bytes), InvalidLit(text), Path { segs, args },
        QualifiedPath(path), Block { label, is_unsafe, block }, ConstBlock(block),
        If { cond, then_blk, else_expr }, IfLet(e), Let { pat, scrutinee },
        Match { attrs, scrutinee, arms }, Loop { label, body }, While(e), WhileLet(e), For(e),
        Break { label, value }, Continue { label }, Return { value }, Unary { op, expr },
        Binary { op, lhs, rhs }, Assign { lhs, rhs }, CompoundAssign { op, lhs, rhs },
        Cast { expr, ty }, Call { callee, args }, MethodCall(e), Await { future, pause },
        Field { base, field }, Index { base, index, brackets }, Tuple(list), Array(list),
        ArrayRepeat { value, count }, StructLit(e), Closure(e), Async(e),
        Range { start, end, inclusive, in_parens }, Try(e), Yeet(value), TryBlock(e),
        OffsetOf { ty, fields }, NakedAsm(asm), InlineAsm(asm),
    }
    AsmReg { Class(name), Named(name) }
    AsmOperandKind {
        In { reg, expr }, Out { reg, late, expr }, InOut { reg, late, in_expr, output },
        Const(value), Sym(path), Label(block),
    }
    AsmOutput { Same, Place(expr), Discarded }
    MetaValue { Str(text), Int(value), Bool(value), Other, Expr }
    LinkKind { Dylib, Static { is_whole }, Framework, RawDylib }
    IntSuffix {
        I8, I16, I32, I64, I128, Isize, U8, U16, U32, U64, U128, Usize,
    }
    FloatSuffix { F32, F64 }
    Delim { Paren, Bracket, Brace }
    FragGroup { Expr, Literal, Ty, Pat, Path, Block, Stmt, Item, Vis, Meta }
    TokenKind {
        Kw(word), Ident(name), Lifetime(name), IntLit { value, suffix, is_plain },
        FloatLit(lit), InvalidLit(lit), CharLit(value),
        ByteLit(value), StrLit(text), RawStrLit(text, hashes), ByteStrLit(bytes), CStrLit(bytes),
        LParen, RParen, LBracket, RBracket, LBrace, RBrace, FragOpen(group), FragClose(group),
        Semi, Comma, Dot, At, Pound, Tilde, Question, Colon, Dollar, Eq, Bang, Lt, Gt, Minus, And,
        Or, Plus, Star, Slash, Caret, Percent, ColonColon, Arrow, FatArrow, DotDot, DotDotEq,
        DotDotDot, EqEq, Ne, Le, Ge, AndAnd, OrOr, Shl, Shr, PlusEq, MinusEq, StarEq, SlashEq,
        PercentEq, AndEq, OrEq, CaretEq, ShlEq, LeftArrow, ShrEq, Eof,
    }
}

impl Stored for GenericArgs {
    fn write(&self, w: &mut Writer) {
        w.list(self.lifetimes());
        w.list(self);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        let lifetimes = Vec::read(r);
        Self::new(lifetimes, Vec::read(r))
    }
}

impl Stored for PathArgs {
    fn write(&self, w: &mut Writer) {
        w.out.push(u8::from(!self.is_empty()));
        if !self.is_empty() {
            self.parent_ty_args().write(w);
            self.ty_args().write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Self {
        match r.byte() {
            0 => Self::EMPTY,
            _ => {
                let parent = GenericArgs::read(r);
                Self::new(parent, GenericArgs::read(r))
            }
        }
    }
}

impl Stored for IntLitVal {
    fn write(&self, w: &mut Writer) {
        self.get().write(w);
    }
    fn read(r: &mut Reader<'_>) -> Self {
        Self::new(u128::read(r))
    }
}

impl Stored for AttrArgs {
    fn write(&self, w: &mut Writer) {
        match self {
            Self::Empty => w.out.push(0),
            Self::Value(value) => {
                w.out.push(1);
                value.write(w);
            }
            Self::Group(delim, tokens) => {
                w.out.push(2);
                delim.write(w);
                tokens.write(w);
            }
            Self::Traits(names) => {
                w.out.push(3);
                w.number(names.len() as u64);
                for name in names {
                    assert!(std_derive(name).is_some(), "`{name}` is no derive");
                    w.text(name);
                }
            }
        }
    }
    fn read(r: &mut Reader<'_>) -> Self {
        match r.byte() {
            0 => Self::Empty,
            1 => Self::Value(MetaValue::read(r)),
            2 => {
                let delim = Delim::read(r);
                Self::Group(delim, Rc::read(r))
            }
            _ => Self::Traits((0..r.len()).map(|_| r.name_of(std_derive)).collect()),
        }
    }
}

/// The analysis does not read the context of an attribute.
impl Stored for Context {
    fn write(&self, _: &mut Writer) {}
    fn read(_: &mut Reader<'_>) -> Self {
        Self::default()
    }
}

impl Stored for Abi {
    fn write(&self, w: &mut Writer) {
        w.text(self.name());
    }
    fn read(r: &mut Reader<'_>) -> Self {
        Self::named(r.text()).unwrap_or_default()
    }
}

impl Stored for Kw {
    fn write(&self, w: &mut Writer) {
        w.text(self.as_str());
    }
    fn read(r: &mut Reader<'_>) -> Self {
        match Self::parse(r.text()) {
            Some(word) => word,
            None => r.unknown("keyword"),
        }
    }
}

impl Stored for TargetFeatures {
    fn write(&self, w: &mut Writer) {
        w.number(self.names().len() as u64);
        self.names().iter().for_each(|name| w.text(name));
    }
    fn read(r: &mut Reader<'_>) -> Self {
        let len = r.len();
        Self::from_names((0..len).map(|_| r.text()))
    }
}

impl<K: Stored + Ord, V: Stored> Stored for BTreeMap<K, V> {
    fn write(&self, w: &mut Writer) {
        w.number(self.len() as u64);
        for (key, value) in self {
            key.write(w);
            value.write(w);
        }
    }
    fn read(r: &mut Reader<'_>) -> Self {
        let len = r.len();
        let pairs = (0..len).map(|_| (K::read(r), V::read(r)));
        pairs.collect()
    }
}

impl Stored for Text {
    fn write(&self, w: &mut Writer) {
        w.text(self);
    }

    fn read(r: &mut Reader<'_>) -> Self {
        r.text().into()
    }
}

impl Stored for Wide {
    fn write(&self, w: &mut Writer) {
        self.get().write(w);
    }

    fn read(r: &mut Reader<'_>) -> Self {
        u128::read(r).into()
    }
}
