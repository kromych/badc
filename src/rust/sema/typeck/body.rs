//! The state of the check of one body, and what the check finds out.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::num::NonZeroU32;
use core::ops::Range;
use core::ops::{Deref, DerefMut};

use crate::hash::{HashMap, HashSet};

use super::super::GlobalId;
use super::super::scope::ValueName;
use super::super::{Sema, TraitId};
use super::assembly::InRegister;
use super::coerce::Join;
use super::defs::*;
use super::infer::Hidden;
use super::lints::Doubts;
use super::lower::Lower;
use super::pat::PatternOf;
use super::repr::OTHER_SIZE;
use super::select::Cx;
use super::ty::*;
use crate::rust::ast::*;
use crate::rust::diag::{Note, Phase, RustError};
use crate::rust::names;
use crate::rust::span::Span;

/// The address of a node of the syntax tree, which the results are recorded by.
pub(crate) type Key = usize;

pub(crate) fn expr_key(e: &Expr) -> Key {
    core::ptr::from_ref(e) as usize
}

pub(crate) fn pat_key(p: &Pat) -> Key {
    core::ptr::from_ref(p) as usize
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct LocalId(pub u32);

#[derive(Debug, Clone)]
pub(crate) struct LocalInfo {
    pub name: String,
    pub ty: Ty,
    pub span: Span,
    /// Declared with `mut`.
    pub is_mut: bool,
}

/// What an expression path names.
#[derive(Debug, Clone)]
pub(crate) enum Value {
    Local(LocalId),
    ConstParam(u32),
    Static(GlobalId),
    Const(DefId, Args),
    /// A function or the constructor of a tuple struct or variant.
    Fn(DefId, Args),
    /// A unit struct or unit variant.
    Unit(AdtId, u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Autoref {
    None,
    Ref(bool),
    /// `*mut T` is taken as `*const T`.
    ConstPtr,
}

/// How the receiver of a method call becomes the `self` argument.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Adjust {
    pub derefs: u32,
    /// After the dereferences, an array becomes a slice.
    pub unsize: bool,
    pub autoref: Autoref,
}

impl Adjust {
    pub const NONE: Self = Self {
        derefs: 0,
        unsize: false,
        autoref: Autoref::None,
    };
}

#[derive(Debug, Clone)]
pub(crate) struct Callee {
    pub def: DefId,
    pub args: Args,
    pub adjust: Adjust,
}

/// The variant that a struct literal or a struct pattern names.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Variant {
    pub adt: AdtId,
    pub index: u32,
}

/// What calls a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum CallBy {
    /// The async closure that is the value.
    Closure,
    /// One of the traits of the family.
    Trait(Family),
}

/// The call of a value after this many dereferences.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ValueCall {
    pub derefs: u32,
    pub by: CallBy,
    /// How the callee is accessed.
    pub kind: FnKind,
}

#[derive(Debug, Clone)]
pub(crate) struct ClosureInfo {
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub futures: Option<Futures>,
    /// The trait that the context demands. It does not decide which ones the closure
    /// implements.
    pub demanded: Option<FnKind>,
    /// The variables of the bodies around it that the body names.
    pub names: Vec<LocalId>,
    /// The variables that the closure declares.
    pub locals: core::ops::Range<u32>,
    /// The places where a coroutine waits.
    pub waits: u32,
    /// The syntax, and the module or the block with items that it is in.
    pub source: (usize, Nested),
}

/// The syntax of a closure or an `async` block.
#[derive(Debug, Clone)]
pub(crate) enum Nested {
    Closure(Rc<ClosureExpr>),
    Async(Rc<AsyncExpr>),
}

/// The types of a body, in the type parameters of its function.
#[derive(Debug, Default)]
pub(crate) struct BodyTypes {
    /// The type of each expression before the coercion to the type that its context expects.
    pub exprs: HashMap<Key, Ty>,
    pub values: HashMap<Key, Value>,
    /// The functions of method calls, and of the traits that operators stand for.
    pub callees: HashMap<Key, Callee>,
    /// How called values are called, by the callee.
    pub calls: HashMap<Key, ValueCall>,
    /// The positions of those arguments of a call, by its callee, that are const arguments.
    pub const_args: HashMap<Key, Vec<usize>>,
    /// The type of the values that each outermost pattern takes apart.
    pub pats: HashMap<Key, Ty>,
    /// The references and smart pointers that a pattern looks through, the outermost first.
    pub pointers: HashMap<Key, Vec<Ty>>,
    pub variants: HashMap<Key, Variant>,
    /// The fields that field expressions name, after this many dereferences.
    pub fields: HashMap<Key, (u32, u32)>,
    pub locals: Vec<LocalInfo>,
    /// The variable that an identifier pattern, or the rest of a slice pattern, binds.
    pub bindings: HashMap<Key, LocalId>,
    pub closures: HashMap<u32, ClosureInfo>,
    /// The ids of the closures and coroutines that expressions make.
    pub nested: HashMap<Key, u32>,
    /// The references that a coercion reborrows, by `&mut` or `&`.
    pub reborrows: HashMap<Key, bool>,
    /// The references that become references to what so many dereferences of their targets give:
    /// the operand of `?` for its result, the target of an assignment that takes a value apart.
    pub through: HashMap<Key, NonZeroU32>,
    /// The types that `offset_of!` expressions name.
    /// The type of `offset_of!` and the indices of the fields.
    pub offsets: HashMap<Key, (Ty, Vec<u32>)>,
    /// The types that the `impl Trait` types in the return type of the function stand for.
    pub opaques: Vec<Ty>,
    /// The array expressions that copy the value which they repeat.
    pub copies: HashSet<Key>,
    /// The types that the function gives those of aliases, in the parameters of the alias.
    pub defined: HashMap<DefId, Rc<[Ty]>>,
    pub named_elements: NamedElements,
}

/// How many elements at the start and at the end of an array the patterns and assignments of a
/// body name one by one, at most.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct NamedElements {
    first: u64,
    last: u64,
}

impl NamedElements {
    pub fn add(&mut self, first: usize, last: usize) {
        self.first = self.first.max(first as u64);
        self.last = self.last.max(last as u64);
    }

    /// The positions of the elements of an array of `len` ones that are never named alone.
    pub fn others(self, len: u64) -> Range<u64> {
        let from = self.first.min(len);
        from..len.saturating_sub(self.last).max(from)
    }
}

impl BodyTypes {
    /// Whether the types of both operands are primitive, whatever the arguments of the function
    /// are. Such an operator does not call the method of its trait.
    pub fn are_primitive(&self, tys: &TyTable, operands: [&Expr; 2]) -> bool {
        operands.iter().all(|e| {
            let ty = self.exprs.get(&expr_key(e)).map(|&t| tys.kind(t));
            matches!(
                ty,
                Some(
                    TyKind::Bool | TyKind::Char | TyKind::Int(_) | TyKind::Float(_) | TyKind::Never
                )
            )
        })
    }

    /// The values that a call passes.
    pub fn values_of<'a>(&self, callee: &Expr, args: &'a [Expr]) -> Vec<&'a Expr> {
        let consts = self.const_args.get(&expr_key(callee));
        let is_value = |i: usize| consts.is_none_or(|c| !c.contains(&i));
        let values = args.iter().enumerate().filter(|(i, _)| is_value(*i));
        values.map(|(_, e)| e).collect()
    }

    /// Whether `e` names a constant or is a const block. An array that repeats it evaluates it for
    /// each element (Reference, `expr.array.repeat-const-item`).
    pub fn is_constant(&self, e: &Expr) -> bool {
        matches!(e.kind, ExprKind::ConstBlock(_))
            || matches!(self.values.get(&expr_key(e)), Some(Value::Const(..)))
    }

    /// Whether `e` is a place and not a value.
    pub fn is_place(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Path { .. } | ExprKind::QualifiedPath(_) => matches!(
                self.values.get(&expr_key(e)),
                Some(Value::Local(_) | Value::Static(_))
            ),
            ExprKind::Field { .. } | ExprKind::Index { .. } => true,
            ExprKind::Unary { op, .. } => *op == UnaryOp::Deref,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Expect {
    None,
    Has(Ty),
    /// The expression is the operand of a cast to this type.
    Cast(Ty),
    /// The expression becomes a value of this unsized type behind a pointer.
    Unsized(Ty),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExitOf {
    /// A block with a label.
    Block,
    Loop,
    /// A `while` loop whose condition contains the place.
    Condition,
}

/// Something that `break` leaves.
pub(super) struct Exit {
    pub label: Option<String>,
    pub of: ExitOf,
    /// The type of the values that `break` takes, if it can take one.
    pub join: Option<Join>,
    pub is_used: bool,
}

/// A `try` block. Without a type of its own, its type follows from the residuals of `?` in it.
#[derive(Clone)]
pub(super) struct TryBlock {
    pub target: Ty,
    pub has_type: bool,
}

/// What a body is that of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BodyOf {
    Function,
    /// A constant, a static, a `const` block, or the length of an array.
    Constant,
    Closure(u32),
    /// An `async` block, or the body of an async function or closure.
    Coroutine(u32),
}

impl BodyOf {
    /// The closure or coroutine.
    pub fn unnamed(self) -> Option<u32> {
        match self {
            Self::Closure(id) | Self::Coroutine(id) => Some(id),
            Self::Function | Self::Constant => None,
        }
    }
}

pub(super) struct Frame {
    pub ret: Join,
    pub exits: Vec<Exit>,
    /// The targets of `?` that `try` blocks make.
    pub tries: Vec<TryBlock>,
    pub of: BodyOf,
    /// The first variable of the body.
    pub first_local: u32,
}

pub(super) enum InScope {
    Local(String, LocalId),
    /// The items of the block with this module hide the variables before it.
    Items(usize),
    /// A constant body cannot name the variables before it.
    Barrier,
}

pub(super) struct Cast {
    pub of: Key,
    pub from: Ty,
    pub to: Ty,
    pub span: Span,
    /// The place of `to`.
    pub target: Span,
}

/// What is open at the beginning of an expression. An error in it can leave more of each.
pub(super) struct Open {
    names: usize,
    frames: usize,
    exits: usize,
    tries: usize,
    pattern_of: PatternOf,
}

/// `[value; len]`, whose expression is `array`.
pub(super) struct Repeat {
    pub array: Key,
    pub elem: Ty,
    pub len: Const,
    pub span: Span,
}

pub(crate) struct Checker<'a> {
    pub cx: Cx<'a>,
    /// The item whose body it is.
    pub(super) def: Option<DefId>,
    pub(super) scope: Rc<Scope>,
    pub(super) names: Vec<InScope>,
    /// What the pattern that is being checked is a part of.
    pub(super) pattern_of: PatternOf,
    pub(super) wanted: Wanted,
    /// The places of the expressions that give the result of the function.
    pub(super) results: Vec<Span>,
    pub(super) frames: Vec<Frame>,
    pub(super) diverges: bool,
    /// The place of type `!` that was checked last, if nothing before it diverges.
    pub(super) never_place: Option<Key>,
    /// The places of the arguments, the receiver of a method first, while the path or the name
    /// of a called function is checked.
    pub(super) call: Option<Vec<Span>>,
    pub(super) casts: Vec<Cast>,
    pub(super) constants: Vec<ConstantPat>,
    /// The arguments of `transmute` where the body names it.
    pub(super) transmutes: Vec<(Args, Span)>,
    pub(super) doubts: Doubts,
    /// The types of the literals behind a `-`.
    pub(super) negated: Vec<(Ty, Span)>,
    /// The array expressions that repeat a value which is no constant.
    pub(super) repeats: Vec<Repeat>,
    /// The values in registers before and after assembly.
    pub(super) registers: Vec<InRegister>,
    /// The types of the variable arguments of calls.
    pub(super) variable_args: Vec<(Ty, Span)>,
    pub(super) out: BodyTypes,
}

impl<'a> Deref for Checker<'a> {
    type Target = Cx<'a>;
    fn deref(&self) -> &Cx<'a> {
        &self.cx
    }
}

impl<'a> DerefMut for Checker<'a> {
    fn deref_mut(&mut self) -> &mut Cx<'a> {
        &mut self.cx
    }
}

/// A pattern that is a constant.
pub(super) struct ConstantPat {
    pub key: Key,
    pub span: Span,
}

/// A body with the parameters and the result type that it is checked against.
pub(crate) struct BodyDecl<'a> {
    pub scope: Rc<Scope>,
    pub preds: Rc<[Pred]>,
    pub def: Option<DefId>,
    pub params: &'a [FnParam],
    pub sig: Sig,
    pub opaques: Vec<Rc<[Pred]>>,
    pub body: &'a Body,
}

/// What a type is expected for, where that decides what helps against another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wanted {
    Value,
    /// The new value of a place.
    Assigned,
    /// The type of a pattern.
    Pattern,
}

/// Adds the places of the expressions that give the value of the block `b`, or its own if it has
/// none.
fn results_of(b: &Block, out: &mut Vec<Span>) {
    fn value(e: &Expr, out: &mut Vec<Span>) {
        match &e.kind {
            ExprKind::Block { block, .. } => results_of(block, out),
            ExprKind::If {
                then_blk,
                else_expr,
                ..
            } => {
                results_of(then_blk, out);
                else_expr.iter().for_each(|e| value(e, out));
            }
            ExprKind::IfLet(i) => {
                results_of(&i.then_blk, out);
                i.else_expr.iter().for_each(|e| value(e, out));
            }
            ExprKind::Match { arms, .. } => arms.iter().for_each(|a| value(&a.body, out)),
            _ => out.push(e.span),
        }
    }
    match &b.tail {
        Some(tail) => value(tail, out),
        None => out.push(b.span),
    }
}

/// The body of a function, or the expression that gives a constant its value. The types of the
/// expressions in it are found by their addresses.
#[derive(Debug, Clone)]
pub(crate) enum Body {
    Block(Rc<Block>),
    Value(Rc<Expr>),
    /// The code of a naked function or of a file.
    Asm(Rc<NakedAsmExpr>),
}

impl Body {
    /// The body of a function, which is read or parsed if it was left for later.
    pub fn of(body: &FnBody) -> Res<Self> {
        Ok(match body {
            FnBody::Block(block) => Self::Block(Rc::clone(block.get()?)),
            FnBody::Asm(asm) => Self::Asm(Rc::clone(asm)),
        })
    }
}

impl Sema {
    pub(crate) fn check_body_types(&mut self, decl: &BodyDecl<'_>) -> Res<BodyTypes> {
        let krate = Rc::clone(self.crate_of(decl.scope.mod_id));
        let mut cx = Cx::new(self, &decl.preds);
        cx.item = decl.def.map(|def| (def, Rc::clone(&decl.scope)));
        cx.krate = Some(krate);
        let c = Checker {
            cx,
            def: decl.def,
            scope: Rc::clone(&decl.scope),
            names: Vec::new(),
            pattern_of: PatternOf::Let,
            wanted: Wanted::Value,
            results: Vec::new(),
            frames: Vec::new(),
            diverges: false,
            never_place: None,
            call: None,
            casts: Vec::new(),
            constants: Vec::new(),
            transmutes: Vec::new(),
            negated: Vec::new(),
            repeats: Vec::new(),
            registers: Vec::new(),
            variable_args: Vec::new(),
            out: BodyTypes::default(),
            doubts: Doubts::default(),
        };
        c.run(decl)
    }
}

/// Replaces the `impl Trait` types in the signature of `def` by variables.
pub(super) struct RevealOpaque {
    def: DefId,
    vars: Vec<Ty>,
    memo: Memo,
}

impl RevealOpaque {
    pub fn new(def: DefId, vars: Vec<Ty>) -> Self {
        let memo = Memo::default();
        Self { def, vars, memo }
    }
}

impl Folder for RevealOpaque {
    fn ty(&mut self, table: &mut TyTable, ty: Ty) -> Option<Ty> {
        match *table.kind(ty) {
            TyKind::Opaque(d, i, _) if d == self.def => Some(self.vars[i as usize]),
            _ => None,
        }
    }
    fn flags(&self) -> u8 {
        HAS_OPAQUE
    }
    fn memo(&mut self) -> &mut Memo {
        &mut self.memo
    }
}

impl Checker<'_> {
    pub(super) fn mod_id(&self) -> usize {
        self.scope.mod_id
    }

    /// Runs `f` and undoes its bindings and obligations.
    pub(super) fn probe<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let mark = self.cx.mark();
        let r = f(self);
        self.cx.undo(mark);
        r
    }

    pub(super) fn err<T>(&self, msg: impl Into<String>) -> Res<T> {
        Err(RustError::new(Phase::Sema, self.span, msg.into()))
    }

    /// The type that `te` writes. `_` and omitted arguments are variables.
    pub(super) fn lower_ty(&mut self, te: &TypeExpr) -> Res<Ty> {
        let ty = self.lower_with(|l| l.ty(te))?;
        let outer = core::mem::replace(&mut self.cx.span, te.span);
        if let Err(error) = self.well_formed(ty) {
            return Err(self.innermost_error(te, error));
        }
        self.cx.span = outer;
        Ok(self.normalize(ty))
    }

    /// The error in the innermost part of `te` that has one; `error` is about the whole type.
    fn innermost_error(&mut self, te: &TypeExpr, mut error: RustError) -> RustError {
        let mut parts = Vec::new();
        te.any(&mut |part| {
            if let TypePart::Type(t) = part {
                parts.push(t.clone());
            }
            false
        });
        for part in parts {
            self.cx.span = part.span;
            let ty = self.lower_with(|l| l.ty(&part));
            if let Err(inner) = ty.and_then(|ty| self.well_formed(ty)) {
                error = inner;
            }
        }
        error
    }

    pub(super) fn lower_with<R>(&mut self, f: impl FnOnce(&mut Lower<'_>) -> Res<R>) -> Res<R> {
        let mut lower = Lower::new(self.cx.sema, &self.scope);
        lower.holes = Some(&mut self.cx.infer);
        f(&mut lower)
    }

    fn run(mut self, decl: &BodyDecl<'_>) -> Res<BodyTypes> {
        let result = self.check(decl);
        self.cx.no_overflow()?;
        result
    }

    fn check(&mut self, decl: &BodyDecl<'_>) -> Res<BodyTypes> {
        // The body gives the opaque types of its own signature their types.
        let vars: Vec<Ty> = decl.opaques.iter().map(|_| self.fresh()).collect();
        let mut ret = decl.sig.ret;
        let mut params = decl.sig.params.clone();
        if let Some(def) = decl.def
            && !vars.is_empty()
        {
            let mut f = RevealOpaque::new(def, vars.clone());
            ret = self.cx.sema.tys.fold(ret, &mut f);
            for preds in &decl.opaques {
                for p in preds.iter() {
                    let p = p.fold(&mut self.cx.sema.tys, &mut f);
                    let p = self.normalize_goal(&p);
                    self.require(p, 0);
                }
            }
            let generics = Rc::clone(&self.sema.def_info(def)?.generics);
            self.infer.hidden = Some(Hidden {
                def,
                args: generics.identity(&mut self.sema.tys).into(),
                types: vars.clone(),
                returned: Vec::new(),
            });
        }
        if let Some(def) = decl.def {
            self.start_defining(def)?;
        }
        let ret = self.normalize(ret);
        for p in &mut params {
            *p = self.normalize(*p);
        }
        self.require_defined()?;
        if let Some(Def::Static(id)) = decl.def.map(|d| self.sema.def(d)) {
            self.require_shared(id, ret);
        }
        let mut types = params.iter();
        let first = self.names.len();
        for p in decl.params {
            if let FnParam::Variadic { pat, .. } = p {
                let id = self.core_adt("ffi", "VaList")?;
                let list = self.sema.tys.adt(id, Vec::new());
                self.param(pat, list, first)?;
                break;
            }
            let Some(&ty) = types.next() else {
                break;
            };
            match p {
                FnParam::Variadic { .. } => {}
                FnParam::SelfParam { by, span } => {
                    let id = self.declare("self", ty, *span);
                    let is_mut = matches!(by, SelfBy::Value { is_mut: true });
                    self.out.locals[id.0 as usize].is_mut = is_mut;
                }
                FnParam::Typed { pat, ty: te, .. } => {
                    self.cx.sized.push((ty, te.span));
                    let known = self.cx.sized.len();
                    self.param(pat, ty, first)?;
                    let parts = self.cx.sized.split_off(known);
                    let parts = parts.into_iter().filter(|(part, _)| *part != ty);
                    self.cx.sized.extend(parts);
                }
            }
        }
        let declared = decl.def.and_then(|d| self.sema.fn_decl(self.sema.def(d)));
        let result = declared.and_then(|f| f.ret.as_ref()).map(|te| te.span);
        if let Some(span) = result {
            self.cx.sized.push((ret, span));
        }
        self.frames.push(Frame {
            ret: Join::new(ret),
            exits: Vec::new(),
            tries: Vec::new(),
            of: match decl.body {
                Body::Block(_) | Body::Asm(_) => BodyOf::Function,
                Body::Value(_) => BodyOf::Constant,
            },
            first_local: 0,
        });
        self.cx.errors = Some(Vec::new());
        let e = match decl.body {
            Body::Value(e) => Some(&**e),
            Body::Block(_) | Body::Asm(_) => None,
        };
        if let Body::Block(b) = decl.body {
            results_of(b, &mut self.results);
        }
        let checked = self
            .value(decl.body, ret)
            .and_then(|ty| self.returns(ty, e));
        let checked = checked.map_err(|mut error| {
            // The declared type asks for the value that the block does not have.
            if let (Body::Block(b), Some(result)) = (decl.body, result)
                && error.span == b.span
            {
                error.span = result;
            }
            error
        });
        let mut checked = checked.and_then(|()| self.meet_goals());
        let noted = self.cx.errors.as_ref();
        if checked.is_err() || noted.is_some_and(|noted| !noted.is_empty()) {
            let sized = self.check_sized();
            checked = checked.and(sized);
        }
        self.end_of_errors(decl, checked)?;
        self.finish(decl, vars)
    }

    /// Reports the errors that have been noted, and the one of `checked`.
    fn end_of_errors(&mut self, decl: &BodyDecl<'_>, checked: Res<()>) -> Res<()> {
        let mut errors = self.cx.errors.take().unwrap_or_default();
        errors.extend(checked.err());
        if errors.iter().any(|e| !e.may_follow) {
            errors.retain(|e| !e.may_follow);
        }
        let is_own = self.is_own(decl);
        self.report(errors, is_own)
    }

    /// The type of the value that the body gives, which should be `ret`.
    fn value(&mut self, body: &Body, ret: Ty) -> Res<Ty> {
        match body {
            Body::Block(b) => self.block(b, Expect::Has(ret)),
            Body::Value(e) => {
                let ty = self.expr(e, Expect::Has(ret))?;
                self.cx.span = e.span;
                Ok(ty)
            }
            Body::Asm(asm) => {
                self.asm_operands(&asm.operands, &asm.template)?;
                Ok(self.sema.tys.never)
            }
        }
    }

    pub(super) fn open(&self) -> Open {
        let frame = self.frames.last();
        Open {
            names: self.names.len(),
            frames: self.frames.len(),
            exits: frame.map_or(0, |f| f.exits.len()),
            tries: frame.map_or(0, |f| f.tries.len()),
            pattern_of: self.pattern_of,
        }
    }

    /// Leaves what has been opened since `open`.
    pub(super) fn close(&mut self, open: &Open) {
        self.names.truncate(open.names);
        self.frames.truncate(open.frames);
        if let Some(frame) = self.frames.last_mut() {
            frame.exits.truncate(open.exits);
            frame.tries.truncate(open.tries);
        }
        self.call = None;
        self.pattern_of = open.pattern_of;
        self.diverges = false;
    }

    /// Notes what is wrong, and goes on.
    pub(super) fn or_note(&mut self, checked: Res<()>) -> Res<()> {
        checked.or_else(|error| self.cx.note(error))
    }

    /// The threads of the program share the static `id`, unless each has its own.
    fn require_shared(&mut self, id: GlobalId, ty: Ty) {
        let decl = Rc::clone(&self.sema.constants.static_item(id).1);
        if decl.is_mut || self.sema.globals[id.0 as usize].is_thread_local {
            return;
        }
        if let Some(sync) = self.lang.sync {
            let goal = self.trait_goal(sync, alloc::vec![ty]);
            let span = core::mem::replace(&mut self.cx.span, decl.ty.span);
            self.require(goal, 0);
            self.cx.span = span;
        }
    }

    /// Joins the type of the value of a body or of `return` with the result type.
    pub(super) fn returns(&mut self, ty: Ty, e: Option<&Expr>) -> Res<()> {
        let last = self.frames.len() - 1;
        let mut join = self.frames[last].ret.clone();
        self.join(&mut join, ty, e)?;
        self.frames[last].ret = join;
        Ok(())
    }

    /// A value that an array has more than once is copied (Reference, `expr.array.repeat-copy`).
    /// Lengths that are not known are left for the last time.
    fn check_repeats(&mut self, is_last: bool) {
        let copy = self.cx.lang.copy;
        for r in core::mem::take(&mut self.repeats) {
            match self.cx.infer.shallow_const(r.len) {
                Const::Value(0 | 1) => continue,
                Const::Var(_) if !is_last => {
                    self.repeats.push(r);
                    continue;
                }
                _ => {}
            }
            self.out.copies.insert(r.array);
            if let Some(trait_id) = copy {
                let args = Rc::new([Arg::Ty(r.elem)]);
                self.span = r.span;
                self.require(Pred::Trait(TraitRef { trait_id, args }), 0);
            }
        }
    }

    /// The place of the first closure or coroutine that captures something with its own type.
    fn endless_closure(&self, out: &BodyTypes) -> Option<Span> {
        let tys = &self.sema.tys;
        let captured = |id: u32, open: &mut Vec<Ty>| {
            let captures = super::capture::captures_of(&self.cx, id);
            let types = captures.iter().map(|c| c.place.ty());
            open.extend(types.filter(|&t| tys.has(t, HAS_LOCAL)));
        };
        let is_endless = |&id: &u32| {
            let (mut open, mut seen) = (Vec::new(), HashSet::default());
            captured(id, &mut open);
            while let Some(ty) = open.pop() {
                if !seen.insert(ty) {
                    continue;
                }
                let kind = tys.kind(ty);
                if let TyKind::Closure(inner, _) | TyKind::Coroutine(inner, _) = kind {
                    if *inner == id {
                        return true;
                    }
                    captured(*inner, &mut open);
                }
                super::infer::parts(kind, &mut |t| {
                    if tys.has(t, HAS_LOCAL) {
                        open.push(t);
                    }
                });
            }
            false
        };
        let found = out.closures.keys().filter(|id| is_endless(id));
        let places = found.map(|&id| self.sema.defs.unnamed[id as usize].span);
        places.min_by_key(|span| span.start())
    }

    /// The first of the function's `impl Trait` types that stands for a type with itself in it.
    fn endless_opaque(&mut self, types: &[Ty]) -> Option<usize> {
        let hidden = self.infer.hidden.take()?;
        let mut of_itself = RevealOpaque::new(hidden.def, types.to_vec());
        types.iter().position(|&ty| {
            let ty = self.resolve(ty);
            self.cx.sema.tys.fold(ty, &mut of_itself) != ty
        })
    }

    /// Checks what depends on the types of the whole body, which gets the rest of them.
    fn conclude(&mut self, opaques: &[Ty]) -> Res<()> {
        self.meet_goals()?;
        // Which types can be copied can tell what a number is.
        self.check_repeats(false);
        self.meet_goals()?;
        let never = self.sema.tys.never;
        self.cx.infer.apply_defaults(&mut self.cx.sema.tys, never);
        self.meet_goals()?;
        self.check_casts()?;
        self.meet_goals()?;
        self.settle_opaques(opaques, never)?;
        self.check_negated()?;
        self.check_repeats(true);
        self.check_registers()?;
        self.check_variable_args()?;
        self.meet_goals()?;
        self.check_sized()
    }

    /// Checks that the body tells what the `impl Trait` types in the result of its function are.
    fn settle_opaques(&mut self, opaques: &[Ty], never: Ty) -> Res<()> {
        for (i, &ty) in (0..).zip(opaques) {
            if !self.is_var(ty) {
                continue;
            }
            // A function whose result comes only from itself does not return.
            if let Some(hidden) = &self.infer.hidden
                && !hidden.returned.contains(&i)
            {
                let span = self.sema.span_of_opaque(hidden.def, i);
                let message = String::from("type annotations needed for this `impl Trait` type");
                return Err(RustError::new(Phase::Sema, span, message));
            }
            self.equate(ty, never)?;
        }
        Ok(())
    }

    /// The message about the first variable whose type is not known at the end of the body, and
    /// what helps.
    fn open_local(&mut self) -> Option<(String, Note)> {
        for i in 0..self.out.locals.len() {
            let (ty, span) = (self.out.locals[i].ty, self.out.locals[i].span);
            let ty = self.resolve(ty);
            if !self.sema.tys.has(ty, HAS_VAR) || span == Span::DUMMY {
                continue;
            }
            let shown = self.show(ty);
            let name = names::written(&self.out.locals[i].name);
            let (what, wanted) = match self.is_var(ty) {
                true => (String::new(), String::from("...")),
                false => (alloc::format!(" for `{shown}`"), shown),
            };
            let help = alloc::format!("consider giving `{name}` a type: `{name}: {wanted}`");
            let note = Note {
                span,
                message: help,
            };
            return Some((alloc::format!("type annotations needed{what}"), note));
        }
        None
    }

    fn finish(&mut self, decl: &BodyDecl<'_>, opaques: Vec<Ty>) -> Res<BodyTypes> {
        self.cx.errors = Some(Vec::new());
        let concluded = self.conclude(&opaques);
        self.end_of_errors(decl, concluded)?;
        if let (Some(i), Some(def)) = (self.endless_opaque(&opaques), decl.def) {
            let span = self.sema.span_of_opaque(def, i as u32);
            let message = String::from("cannot resolve opaque type");
            return Err(RustError::new(Phase::Sema, span, message));
        }
        let open = self.open_local();
        if let Some(o) = self.pending.first().cloned() {
            let unmet = self.cx.cannot_decide(&o);
            return Err(match open {
                Some((message, note)) => RustError::new(Phase::Sema, note.span, message)
                    .with_note(unmet.span, unmet.message)
                    .with_note(Span::DUMMY, note.message),
                None => unmet,
            });
        }
        if let Some((message, note)) = open {
            let error = RustError::new(Phase::Sema, note.span, message);
            return Err(error.with_note(Span::DUMMY, note.message));
        }
        let mut out = core::mem::take(&mut self.out);
        out.opaques = opaques;
        out.defined = self.defined()?;
        let mut open = None;
        let mut resolve = |t: &mut Ty, what: Key| {
            *t = self.cx.infer.resolve(&mut self.cx.sema.tys, *t);
            if self.cx.sema.tys.has(*t, HAS_VAR) {
                open.get_or_insert((*t, what));
            }
        };
        for (k, t) in out.exprs.iter_mut() {
            resolve(t, *k);
        }
        for (k, t) in out.pats.iter_mut() {
            resolve(t, *k);
        }
        for (k, ts) in out.pointers.iter_mut() {
            ts.iter_mut().for_each(|t| resolve(t, *k));
        }
        for (k, (t, _)) in out.offsets.iter_mut() {
            resolve(t, *k);
        }
        for l in &mut out.locals {
            resolve(&mut l.ty, 0);
        }
        for t in &mut out.opaques {
            resolve(t, 0);
        }
        for c in out.closures.values_mut() {
            c.params.iter_mut().for_each(|t| resolve(t, 0));
            resolve(&mut c.ret, 0);
        }
        let args = |s: &mut Self, args: &mut Args| {
            *args = s.cx.infer.resolve_args(&mut s.cx.sema.tys, args).into();
            s.cx.sema.tys.args_have(args, HAS_VAR)
        };
        let mut open_args = false;
        for v in out.values.values_mut() {
            open_args |= match v {
                Value::Fn(_, a) | Value::Const(_, a) => args(self, a),
                _ => false,
            };
        }
        for c in out.callees.values_mut() {
            open_args |= args(self, &mut c.args);
        }
        if let Some((t, _)) = open {
            let what = self.sema.show_ty(t);
            return self.err(alloc::format!("type annotations needed for `{what}`"));
        }
        if open_args {
            return self.err("type annotations needed for the arguments of a function");
        }
        super::exhaustive::check_constants(&mut self.cx, &out, &self.constants)?;
        let mut errors = super::privacy::check(self.cx.sema, &out, decl);
        errors.extend(super::exhaustive::check(&mut self.cx, &out, decl));
        let is_own = self.is_own(decl);
        self.report(errors, is_own)?;
        let borrows = super::borrows::Borrows::without_lifetimes(&mut self.cx, &out, decl);
        let (mut flow, _) = super::flow::build(borrows, &out, decl)?;
        // The bodies of other crates have been checked with them.
        let is_own = self.is_own(decl);
        self.report(core::mem::take(&mut flow.errors), is_own)?;
        let calls = super::capture::analyze(&mut self.cx, &out, decl.def, &flow);
        if let Some(span) = self.endless_closure(&out) {
            let msg = "mismatched types: a closure cannot capture a value whose type contains the \
                       closure";
            return Err(RustError::new(Phase::Sema, span, msg));
        }
        for (id, span) in core::mem::take(&mut self.cx.pointers) {
            if !super::capture::captures_of(&self.cx, id).is_empty() {
                let msg = "mismatched types: closures can only be coerced to `fn` types if they do not capture any \
                           variables";
                return Err(RustError::new(Phase::Sema, span, msg));
            }
        }
        let mut errors = super::moves::check(&mut self.cx, &out, &flow);
        let has_moves = !errors.is_empty();
        errors.extend(self.check_transmutes());
        errors.extend(self.check_doubts(&out.locals));
        for (callee, kind) in calls {
            if let Some(c) = out.calls.get_mut(&callee) {
                c.kind = kind;
            }
        }
        // Whether another thread can take a future depends on what it holds while it waits.
        let is_asked = !flow.waits.is_empty() && !self.cx.waiting.is_empty();
        let is_surveyed = self.cx.sema.is_surveyed;
        if is_own || is_asked || is_surveyed {
            let found = super::borrows::check(&mut self.cx, &out, decl)?;
            if is_own {
                errors.extend(found);
            } else if is_surveyed {
                self.cx.sema.surveyed.extend(found);
            }
        }
        self.cx.pending = core::mem::take(&mut self.cx.waiting);
        // What a closure does with its captures tells more than the trait that it does not have.
        if !has_moves {
            errors.extend(self.solve().err());
            errors.extend(self.cx.undecided());
        }
        self.report(errors, is_own)?;
        Ok(out)
    }

    /// Reports each `transmute` between types that have other sizes, or sizes that depend on the
    /// arguments of the function. One that changes only lifetimes is allowed for all types.
    fn check_transmutes(&mut self) -> Vec<RustError> {
        let mut errors = Vec::new();
        for (args, span) in core::mem::take(&mut self.transmutes) {
            let args = self.cx.infer.resolve_args(&mut self.cx.sema.tys, &args);
            let (Some(from), Some(to)) = (args[0].ty(), args[1].ty()) else {
                continue;
            };
            let (from, to) = (self.cx.normalize(from), self.cx.normalize(to));
            if from != to && !self.cx.size(from).can_be(self.cx.size(to)) {
                errors.push(RustError::new(Phase::Sema, span, OTHER_SIZE));
            }
        }
        errors
    }

    /// Whether the errors of the body are those of the crate.
    fn is_own(&self, decl: &BodyDecl<'_>) -> bool {
        let root = self.cx.sema.modules[decl.scope.mod_id].crate_root;
        root == 0 && !self.cx.sema.defs.has_wrong_items
    }

    /// The first of the errors is that of the body.
    fn report(&mut self, mut errors: Vec<RustError>, is_own: bool) -> Res<()> {
        errors.sort_by_key(|e| (e.is_consequence, e.span.start()));
        let mut errors = errors.into_iter();
        let Some(first) = errors.next() else {
            return Ok(());
        };
        if is_own {
            self.cx.sema.more_errors.extend(errors);
        }
        Err(first)
    }

    pub(super) fn declare(&mut self, name: &str, ty: Ty, span: Span) -> LocalId {
        let id = self.new_local(name, ty, span);
        self.names.push(InScope::Local(String::from(name), id));
        id
    }

    pub(super) fn new_local(&mut self, name: &str, ty: Ty, span: Span) -> LocalId {
        let id = LocalId(self.out.locals.len() as u32);
        self.cx.sized.push((ty, span));
        let name = String::from(name);
        self.out.locals.push(LocalInfo {
            name,
            ty,
            span,
            is_mut: false,
        });
        id
    }

    /// The variable that `name` means here.
    pub(super) fn find_local(&mut self, name: &str) -> Option<LocalId> {
        for n in self.names.iter().rev() {
            match n {
                InScope::Local(n, id) if n == name => {
                    let id = *id;
                    for f in &self.frames {
                        if let Some(c) = f.of.unnamed()
                            && id.0 < f.first_local
                            && let Some(c) = self.out.closures.get_mut(&c)
                            && !c.names.contains(&id)
                        {
                            c.names.push(id);
                        }
                    }
                    return Some(id);
                }
                InScope::Items(m) if self.cx.sema.has_name::<ValueName>(*m, name) => return None,
                InScope::Barrier => return None,
                _ => {}
            }
        }
        None
    }

    /// The names of the variables in scope.
    pub(super) fn visible_locals(&self) -> Vec<String> {
        let inner = self.names.iter().rev();
        let inner = inner.take_while(|n| !matches!(n, InScope::Barrier));
        let locals = inner.filter_map(|n| match n {
            InScope::Local(name, _) => Some(names::written(name).into()),
            _ => None,
        });
        locals.collect()
    }

    /// Runs `f` with the scope of `block`, and drops the names that it declares.
    pub(super) fn in_block<R>(
        &mut self,
        block: &Block,
        f: impl FnOnce(&mut Self) -> Res<R>,
    ) -> Res<R> {
        let names = self.names.len();
        let outer = Rc::clone(&self.scope);
        if block.items.is_some() {
            let items = self.sema.block_scope(outer.mod_id, block);
            self.names.push(InScope::Items(items));
            self.scope = Rc::new(self.sema.scope_in_block(&outer, items));
        }
        let r = f(self)?;
        self.names.truncate(names);
        self.scope = outer;
        Ok(r)
    }

    /// The id for the type of a closure or a coroutine.
    pub(super) fn new_unnamed(&mut self, kind: UnnamedKind, span: Span) -> u32 {
        let owner = self.item.as_ref().map(|(def, _)| *def);
        let within = match kind {
            UnnamedKind::AsyncBody { of, .. } => Some(of),
            _ => self.frames.last().and_then(|f| f.of.unnamed()),
        };
        let unnamed = &mut self.sema.defs.unnamed;
        unnamed.push(Unnamed {
            kind,
            owner,
            within,
            span,
        });
        unnamed.len() as u32 - 1
    }

    pub(super) fn trait_goal(&self, trait_id: TraitId, args: Vec<Ty>) -> Pred {
        let args = args.into_iter().map(Arg::Ty).collect();
        Pred::Trait(TraitRef { trait_id, args })
    }
}

impl Expect {
    pub(super) fn only_has(self) -> Option<Ty> {
        match self {
            Expect::Has(t) => Some(t),
            _ => None,
        }
    }

    pub(super) fn any(self) -> Option<Ty> {
        match self {
            Expect::None => None,
            Expect::Has(t) | Expect::Cast(t) | Expect::Unsized(t) => Some(t),
        }
    }
}
