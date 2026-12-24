//! Runtime function body semantic analysis, typechecking, RLS coercions,
//! `inline` unrolling, `defer`/`errdefer` lowering, and HIR construction.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;

use super::atomic::Atomic;
use super::comptime_val::*;
use super::enum_union::EnumToUnion;
use super::eval::{DeferItem, EvalEnv, LocalSlot, const_env};
use super::layout::LayoutReason;
use super::options::{self, BuiltinOption};
use super::{CALL_ARGS, CallModifier, CallPos, DeclBinding, EvalSite, Peer, Sema};
use crate::c5::bigint::BigInt;
use crate::c5::softfloat::F128;
use core::cmp::Ordering;

mod asm;

#[derive(Debug, Clone)]
enum LocalEntry {
    Runtime {
        id: LocalId,
        ty: TypeId,
        comptime_val: Option<TypedComptime>,
    },
    Comptime(TypedComptime),
    ComptimeVar {
        slot: u32,
        ty: TypeId,
    },
}

/// The switch operand an arm's captures read.
#[derive(Clone, Copy)]
struct SwitchArmOperand<'h> {
    cond_ref: &'h HirExpr,
    /// The operand's tag, or the operand itself when it has none.
    disc: &'h HirExpr,
    cond_ty: TypeId,
    tag_ty: TypeId,
    /// The values the other prongs list, for an `else` prong.
    covered: &'h [(BigInt, BigInt)],
}

/// The most values one `inline` prong is expanded to.
const MAX_INLINE_PRONG_VALUES: i128 = 1 << 16;

/// A label's break type, when a `break` to it has a value, and the span of
/// the `break` that gave it.
type LabelBreaks = (Option<TypeId>, Option<Span>);

/// What a pass over the `break`s to a label makes of each one's operand,
/// given the operand, if any, and the `break`'s span.
type BreakOperandFn<'a, 'f> =
    dyn FnMut(&mut FnAnalyzer<'a>, Option<HirExpr>, Span) -> Option<HirExpr> + 'f;

struct Scope {
    bindings: BTreeMap<String, LocalEntry>,
    cleanups: Vec<DeferItem>,
    label: Option<(String, u32)>,
    loop_id: Option<u32>,
    inline_continue_label: Option<u32>,
    continue_ty: Option<TypeId>,
    /// A labeled switch's operand local, and whether it holds a pointer to
    /// the operand: `continue` with an operand stores it there.
    switch_operand: Option<(LocalId, bool)>,
    is_loop: bool,
    /// Where the scope's `break` operands go.
    break_rl: ResultLoc,
    /// The peer type of the `break` operands checked so far.
    break_ty: Option<TypeId>,
    /// Where the first `break` operand is.
    break_at: Option<Span>,
    /// The `break`s that target this scope.
    breaks: u32,
    /// The `continue`s that target this scope.
    continues: u32,
}

/// Where a value goes, as AstGen's `ResultInfo.Loc`: an `if`, `switch`,
/// `catch` or `orelse` passes its own to its branches, and a labeled block
/// or loop to its `break` operands and `else`.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ResultLoc {
    /// No result type: the value keeps its type, branches their peer type.
    None,
    /// The value coerces to the type.
    Ty(TypeId),
    /// `_ =`: the value is discarded, and branches have no peer type.
    Discard,
    /// `&`: the value is taken by reference, with the address's result type.
    Ref(Option<TypeId>),
    /// A destructuring, with the element result types.
    Destructure(Vec<Option<TypeId>>),
}

impl ResultLoc {
    fn of(t: Option<TypeId>) -> Self {
        t.map_or(Self::None, Self::Ty)
    }

    /// The result type the value is analyzed and merged with.
    fn ty(&self) -> Option<TypeId> {
        match self {
            Self::Ty(t) => Some(*t),
            Self::Ref(t) => *t,
            _ => None,
        }
    }

    /// Whether branch values join element by element.
    fn elems(&self) -> bool {
        matches!(self, Self::Destructure(_))
    }
}

/// The operand of a `try`, or of a `catch` or `orelse` with its capture
/// and handler.
type UnwrapRef = (ExprId, Option<(Option<String>, ExprId)>);

impl Scope {
    fn new() -> Self {
        Self {
            bindings: BTreeMap::new(),
            cleanups: Vec::new(),
            label: None,
            loop_id: None,
            inline_continue_label: None,
            continue_ty: None,
            switch_operand: None,
            is_loop: false,
            break_rl: ResultLoc::None,
            break_ty: None,
            break_at: None,
            breaks: 0,
            continues: 0,
        }
    }
}

pub struct FnAnalyzer<'a> {
    pub sema: &'a mut Sema,
    pub fn_id: FnId,
    pub file: FileId,
    pub cid: ContainerId,
    pub ret_ty: TypeId,
    pub locals: Vec<HirLocal>,
    scopes: Vec<Scope>,
    /// The constant slot of each container-level constant at the root of a
    /// place under `&`, which lowers to that slot's global.
    decl_places: BTreeMap<ExprId, u32>,
    /// The span and value of the last comptime field read, which an
    /// assignment to it stores to at comptime.
    comptime_field_read: Option<(Span, TypedComptime)>,
    /// The constant slots of `const` locals that state an alignment.
    aligned_const_slots: BTreeMap<u32, u32>,
    /// The labeled blocks one `break` leaves.
    sole_break_labels: BTreeSet<u32>,
    /// The inline calls whose bodies are being analyzed here, outermost first.
    inlined: Vec<InlineFrame>,
}

/// An inline call whose body is analyzed in the caller, as Zig's
/// `Block.Inlining`: `return` in it breaks to `label`.
struct InlineFrame {
    key: FnTemplateKey,
    comptime_args: bool,
    label: u32,
    /// Where the call is, in the file of the function analyzed.
    call: Span,
}

/// The state of the function being analyzed that an inlined body does not
/// see: its file, container, return type, scopes and expression marks.
struct CallerState {
    file: FileId,
    cid: ContainerId,
    ret_ty: TypeId,
    scopes: Vec<Scope>,
    decl_places: BTreeMap<ExprId, u32>,
    comptime_field_read: Option<(Span, TypedComptime)>,
}

#[allow(clippy::too_many_arguments)]
pub fn analyze_body_expr(
    sema: &mut Sema,
    fn_id: FnId,
    file: FileId,
    cid: ContainerId,
    runtime_params: &[(String, TypeId)],
    comptime_bindings: &BTreeMap<String, TypedComptime>,
    ret_ty: TypeId,
    body_expr: ExprId,
    fn_span: Span,
) -> HirFn {
    let existing = sema.hir_fns[fn_id.0 as usize].clone();
    let mut analyzer = FnAnalyzer {
        sema,
        fn_id,
        file,
        cid,
        ret_ty,
        locals: Vec::new(),
        scopes: vec![Scope::new()],
        decl_places: BTreeMap::new(),
        comptime_field_read: None,
        aligned_const_slots: BTreeMap::new(),
        sole_break_labels: BTreeSet::new(),
        inlined: Vec::new(),
    };

    let mut params = Vec::with_capacity(runtime_params.len());
    for (pname, pty) in runtime_params {
        let lid = analyzer.alloc_local(pname.clone(), *pty, true, None, fn_span);
        analyzer.bind_local(
            pname.clone(),
            LocalEntry::Runtime {
                id: lid,
                ty: *pty,
                comptime_val: None,
            },
        );
        params.push((lid, *pty));
    }
    for (cname, cval) in comptime_bindings {
        if !matches!(cval.val, ComptimeVal::RuntimeValue) {
            analyzer.bind_local(cname.clone(), LocalEntry::Comptime(cval.clone()));
        }
    }

    let body_hir = analyzer.check_expr(body_expr, Some(ret_ty));
    let mut body_block = match body_hir.kind {
        HirExprKind::Block(b) => b,
        _ => HirBlock {
            label: None,
            stmts: vec![HirStmt::Expr(body_hir)],
            result: None,
            ty: ret_ty,
            span: fn_span,
        },
    };
    // Ensure void or error-union-of-void functions end cleanly with an implicit return.
    if analyzer.in_naked_fn() {
        body_block.stmts.push(HirStmt::Expr(HirExpr {
            kind: HirExprKind::NakedEnd,
            ty: TypeId::NORETURN,
            span: fn_span,
        }));
    } else if ret_ty == TypeId::VOID {
        body_block.stmts.push(HirStmt::Expr(HirExpr {
            kind: HirExprKind::Return(None),
            ty: TypeId::NORETURN,
            span: fn_span,
        }));
    } else if let TypeKind::ErrorUnion { payload, .. } = analyzer.sema.types.get(ret_ty).clone()
        && payload == TypeId::VOID
    {
        let ok_void = HirExpr {
            kind: HirExprKind::ErrorUnionOk(Box::new(HirExpr {
                kind: HirExprKind::Void,
                ty: TypeId::VOID,
                span: fn_span,
            })),
            ty: ret_ty,
            span: fn_span,
        };
        body_block.stmts.push(HirStmt::Expr(HirExpr {
            kind: HirExprKind::Return(Some(Box::new(ok_void))),
            ty: TypeId::NORETURN,
            span: fn_span,
        }));
    }

    HirFn {
        id: fn_id,
        name: existing.name,
        link_name: existing.link_name,
        is_exported: existing.is_exported,
        sym: existing.sym.clone(),
        align: existing.align,
        is_noinline: existing.is_noinline,
        is_varargs: existing.is_varargs,
        callconv: existing.callconv,
        stack_align: existing.stack_align,
        params,
        ret: ret_ty,
        locals: analyzer.locals,
        body: body_block,
        file,
        span: fn_span,
    }
}

/// Whether the body `e` of an unrolled iteration, labeled `iter_lid` for
/// `continue`, ends in a `break` out of the loop or a `return`: a jump taken at
/// compile time, after which the loop unrolls no further.
fn leaves_inline_iteration(e: &HirExpr, iter_lid: u32) -> bool {
    if e.ty != TypeId::NORETURN {
        return false;
    }
    match &e.kind {
        HirExprKind::Break { label, .. } => *label != iter_lid,
        HirExprKind::Return(_) => true,
        HirExprKind::Block(b) => match (b.stmts.last(), &b.result) {
            (_, Some(r)) if r.ty == TypeId::NORETURN => leaves_inline_iteration(r, iter_lid),
            (Some(HirStmt::Expr(s)), _) => leaves_inline_iteration(s, iter_lid),
            _ => false,
        },
        _ => false,
    }
}

/// An operand of a run-time `for` loop: a range from `start_loc`, or a
/// slice, many-item or C pointer, or array in `loc`, indexed in place.
enum ForSrc {
    Range {
        start_loc: LocalId,
    },
    Indexed {
        loc: LocalId,
        ty: TypeId,
        elem_ty: TypeId,
    },
}

impl<'a> FnAnalyzer<'a> {
    /// The place `e` names, with each run-time operand in it -- a pointer
    /// it dereferences, an index, a slice it indexes -- evaluated once into
    /// a temporary ahead of `out`, so the place may be read and written.
    fn stable_place(&mut self, e: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        let HirExpr { kind, ty, span } = e;
        let kind = match kind {
            HirExprKind::Deref(p) => HirExprKind::Deref(Box::new(self.once(*p, out))),
            HirExprKind::Field { base, field_idx } => HirExprKind::Field {
                base: Box::new(self.stable_operand(*base, out)),
                field_idx,
            },
            HirExprKind::Index { base, index } => HirExprKind::Index {
                base: Box::new(self.stable_operand(*base, out)),
                index: Box::new(self.once(*index, out)),
            },
            HirExprKind::OptionalUnwrap { base, checked } => HirExprKind::OptionalUnwrap {
                base: Box::new(self.stable_place(*base, out)),
                checked,
            },
            HirExprKind::UnionPayload {
                base,
                field_idx,
                checked,
            } => HirExprKind::UnionPayload {
                base: Box::new(self.stable_place(*base, out)),
                field_idx,
                checked,
            },
            kind => kind,
        };
        HirExpr { kind, ty, span }
    }

    /// The base of a field or an element: a place when it holds the
    /// aggregate, a value once when it is a pointer or slice to it.
    fn stable_operand(&mut self, e: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        match self.sema.types.get(e.ty) {
            TypeKind::Pointer(_) => self.once(e, out),
            _ => self.stable_place(e, out),
        }
    }

    /// `e` evaluated once: itself when it reads only locals, globals and
    /// constants, else a temporary initialized from it ahead of `out`.
    fn once(&mut self, e: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        fn plain(e: &HirExpr) -> bool {
            match &e.kind {
                HirExprKind::Local(_) | HirExprKind::Global(_) | HirExprKind::Int(_) => true,
                HirExprKind::AddrOf(b) | HirExprKind::Deref(b) => plain(b),
                HirExprKind::Field { base, .. } => plain(base),
                HirExprKind::Index { base, index } => plain(base) && plain(index),
                _ => false,
            }
        }
        if plain(&e) {
            return e;
        }
        let (ty, span) = (e.ty, e.span);
        let local = self.alloc_local(String::from("__place"), ty, false, None, span);
        out.push(HirStmt::InitLocal {
            local,
            value: Some(e),
            span,
        });
        HirExpr {
            kind: HirExprKind::Local(local),
            ty,
            span,
        }
    }

    fn alloc_local(
        &mut self,
        name: String,
        ty: TypeId,
        is_param: bool,
        align: Option<u64>,
        span: Span,
    ) -> LocalId {
        let id = LocalId(self.locals.len() as u32);
        // A local of an inlined body is declared at the call, in this file.
        let span = self.inlined.first().map_or(span, |f| f.call);
        self.locals.push(HirLocal {
            id,
            name,
            ty,
            is_param,
            is_var: false,
            align,
            span,
        });
        id
    }

    /// The function is `callconv(.naked)`, whose body has no frame.
    fn in_naked_fn(&self) -> bool {
        self.sema.hir_fns[self.fn_id.0 as usize].callconv == CallConvKind::Naked
    }

    /// Reports a runtime `what` in a naked function, as Zig's `analyzeCall`.
    fn naked_runtime(&mut self, what: &str, span: Span) {
        if self.in_naked_fn() {
            let msg = format!("runtime {what} not allowed in naked function");
            self.sema.err(self.file, span, msg);
        }
    }

    fn fn_callconv(&self, fn_ty: TypeId) -> CallConvKind {
        match self.sema.types.get(fn_ty) {
            TypeKind::Fn(f) => f.callconv,
            _ => CallConvKind::Auto,
        }
    }

    /// Reports a call of a naked function, which Zig's `callConvIsCallable`
    /// refuses, with a note at its declaration when there is one.
    fn check_callable(&mut self, cc: CallConvKind, span: Span, decl: Option<(FileId, Span)>) {
        if cc != CallConvKind::Naked {
            return;
        }
        let msg = "unable to call function with calling convention `naked`";
        match decl {
            Some((f, at)) => (self.sema).err_with_note_in(
                self.file,
                span,
                msg,
                f,
                (at, "function declared here"),
            ),
            None => self.sema.err(self.file, span, msg),
        }
    }

    fn bind_local(&mut self, name: String, entry: LocalEntry) {
        if name == "_" {
            return;
        }
        // A runtime local's type has its layout, which `one_possible_value`
        // reads.
        if let LocalEntry::Runtime { ty, .. } = entry {
            self.sema.ensure_type_laid_out(ty);
        }
        if let Some(s) = self.scopes.last_mut() {
            s.bindings.insert(name, entry);
        }
    }

    fn lookup_local(&self, name: &str) -> Option<LocalEntry> {
        for s in self.scopes.iter().rev() {
            if let Some(e) = s.bindings.get(name) {
                return Some(e.clone());
            }
        }
        None
    }

    /// A runtime local of type `ty` as the evaluator sees it: its value when the
    /// type has only one.
    fn runtime_value(&self, ty: TypeId) -> TypedComptime {
        let v = one_possible_value(&self.sema.types, ty).unwrap_or(ComptimeVal::RuntimeValue);
        TypedComptime::new(ty, v)
    }

    /// The bindings a comptime evaluation sees, as [`Self::current_comptime_slots`].
    fn current_comptime_env(&mut self) -> EvalEnv {
        self.current_comptime_slots()
    }

    /// The comptime value of `@name(args)` when its operands are comptime-known,
    /// reporting nothing otherwise.
    fn fold_comptime_builtin(
        &mut self,
        name: &str,
        args: &[ExprId],
        span: Span,
    ) -> Option<TypedComptime> {
        if args.iter().any(|&a| self.expr_references_runtime_local(a)) {
            return None;
        }
        let env = self.current_comptime_env();
        let cp = self.sema.begin_speculation();
        let mut frame = super::eval::EvalFrame::new(&env);
        let site = EvalSite {
            file: self.file,
            cid: self.cid,
            span,
        };
        let res = (self.sema).eval_comptime_builtin(site, &mut frame, name, args, None);
        self.keep_speculation(cp, res)
    }

    /// The bindings a comptime evaluation sees: each local by name, and as
    /// `&name` the address of each run-time variable and of each constant
    /// whose value is not comptime-known. A constant that states an
    /// alignment is its own constant slot.
    fn current_comptime_slots(&mut self) -> BTreeMap<String, LocalSlot> {
        let mut slots = BTreeMap::new();
        let mut runtime = Vec::new();
        let mut aligned = Vec::new();
        for scope in &self.scopes {
            for (k, entry) in &scope.bindings {
                let slot = match entry {
                    LocalEntry::Comptime(cv) => LocalSlot::Const(cv.clone()),
                    LocalEntry::ComptimeVar { slot, ty } => LocalSlot::Var {
                        slot: *slot,
                        ty: *ty,
                    },
                    LocalEntry::Runtime {
                        id,
                        ty,
                        comptime_val,
                    } => {
                        if comptime_val.is_none() || self.locals[id.0 as usize].is_var {
                            runtime.push((k.clone(), *id, *ty));
                        } else if self.locals[id.0 as usize].align.is_some() {
                            aligned.push((k.clone(), *id, comptime_val.clone()));
                        }
                        let cv = comptime_val.clone();
                        LocalSlot::Const(cv.unwrap_or_else(|| self.runtime_value(*ty)))
                    }
                };
                slots.insert(k.clone(), slot);
            }
        }
        for (k, id, ty) in runtime {
            let place = HirExpr {
                kind: HirExprKind::Local(id),
                ty,
                span: Span::default(),
            };
            let pty = self.place_ptr_ty(&place, ty, false);
            let addr = TypedComptime::new(pty, ComptimeVal::RuntimeValue);
            slots.insert(format!("&{k}"), LocalSlot::Const(addr));
        }
        for (k, id, cv) in aligned {
            if let Some(slot) = cv.and_then(|cv| self.aligned_const_slot(id, &cv)) {
                let ty = self.locals[id.0 as usize].ty;
                slots.insert(k, LocalSlot::Var { slot, ty });
            }
        }
        slots
    }

    fn site(&self, span: Span) -> super::CallSite {
        super::CallSite::at(self.file, span)
    }

    fn eval_comptime_live(
        &mut self,
        expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        Some(self.eval_comptime_live_flow(expr, target_ty)?.0)
    }

    fn eval_comptime_live_flow(
        &mut self,
        expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<(TypedComptime, bool)> {
        let slots = self.current_comptime_slots();
        let tys = (target_ty, Some(self.ret_ty));
        (self.sema).eval_comptime_with_slots(self.file, self.cid, slots, expr, tys)
    }

    /// The value of `expr` if comptime-known in this run-time context, silently.
    fn speculate_comptime(&mut self, expr: ExprId) -> Option<TypedComptime> {
        let cp = self.sema.begin_speculation();
        self.sema.comptime_stop = None;
        let slots = self.current_comptime_slots();
        let (file, cid, tys) = (self.file, self.cid, (None, Some(self.ret_ty)));
        let res = (self.sema).comptime_scope(false, |s| {
            s.eval_comptime_with_slots(file, cid, slots, expr, tys)
        });
        self.keep_speculation(cp, res.and_then(|(v, ret)| (!ret).then_some(v)))
    }

    /// The value of a speculation begun at `cp`, kept when it is fully known,
    /// reported nothing and wrote no comptime variable, which the analysis
    /// that follows does; otherwise none, with the speculation undone.
    fn keep_speculation(
        &mut self,
        cp: super::Checkpoint,
        res: Option<TypedComptime>,
    ) -> Option<TypedComptime> {
        let res = res.filter(|cv| {
            !cv.val.holds_runtime()
                && !self.sema.reported_since(cp)
                && !self.sema.heap.speculation_wrote()
        });
        self.sema.end_speculation(cp, res.is_some());
        res
    }

    /// `a ++ b`, or `a ** repeat`, with an operand known only at run time.
    /// Each run-time operand is evaluated once into a temporary, and the
    /// result is assembled from the elements: a tuple when every operand is
    /// one, otherwise an array of the peer type of the indexable operands'
    /// elements (`getArrayCatInfo`), or a constant pointer to one when an
    /// operand is a pointer.
    fn check_runtime_cat(
        &mut self,
        operands: &[(ExprId, Option<TypedComptime>)],
        repeat: u64,
        span: Span,
    ) -> HirExpr {
        let mut stmts = Vec::new();
        let mut places = Vec::new();
        for (e, known) in operands.iter().cloned() {
            let (ty, place) = match known {
                Some(cv) => (cv.ty, Err(cv)),
                None => {
                    let h = self.check_expr(e, None);
                    let ty = h.ty;
                    let tmp = self.alloc_local(String::from("cat"), ty, false, None, span);
                    stmts.push(HirStmt::InitLocal {
                        local: tmp,
                        value: Some(h),
                        span,
                    });
                    let local = HirExpr {
                        kind: HirExprKind::Local(tmp),
                        ty,
                        span,
                    };
                    (ty, Ok(local))
                }
            };
            places.push((e, ty, place));
        }
        let is_tuple =
            |s: &Self, t| matches!(s.sema.types.get(t), TypeKind::Struct(st) if st.is_tuple);
        let tuple = places.iter().all(|&(_, ty, _)| is_tuple(self, ty));
        // An element known at comptime stays a value until its type is known.
        let mut fields: Vec<(StructFieldInfo, Option<Result<HirExpr, TypedComptime>>)> = Vec::new();
        let (mut elem_ty, mut sentinels, mut by_ptr) = (None, Vec::new(), false);
        for (e, ty, place) in places {
            let tuple_fields = match self.sema.types.get(ty) {
                TypeKind::Struct(s) if s.is_tuple => Some(s.fields.clone()),
                _ => None,
            };
            if let Some(tf) = tuple_fields {
                let vals = place.as_ref().err().and_then(|cv| match &cv.val {
                    ComptimeVal::Struct(v) => Some(v.clone()),
                    _ => None,
                });
                for (i, mut f) in tf.into_iter().enumerate() {
                    f.name = format!("{}", fields.len());
                    let h = match (&place, &vals) {
                        _ if f.is_comptime && tuple => None,
                        (Err(_), Some(v)) => Some(Err(TypedComptime::new(f.ty, v[i].clone()))),
                        _ if f.is_comptime => f
                            .comptime_val_idx
                            .map(|ci| Err(self.sema.comptime_defaults[ci].clone())),
                        (Ok(local), _) => Some(Ok(HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(local.clone()),
                                field_idx: i,
                            },
                            ty: f.ty,
                            span,
                        })),
                        (Err(_), None) => None,
                    };
                    fields.push((f, h));
                }
                continue;
            }
            let (ety, sentinel, ptr) = self.sema.seq_shape(ty);
            let elems: Vec<Result<HirExpr, TypedComptime>> = match &place {
                Err(cv) => {
                    let vals = self.sema.seq_elems(cv).unwrap_or_default();
                    vals.into_iter()
                        .map(|v| Err(TypedComptime::new(ety, v)))
                        .collect()
                }
                Ok(local) => {
                    let arr = match self.sema.types.get(ty) {
                        TypeKind::Pointer(p) => p.child,
                        _ => ty,
                    };
                    let TypeKind::Array(a) = self.sema.types.get(arr).clone() else {
                        let at = self.sema.files[self.file.0 as usize].ast.expr(e).span;
                        self.sema
                            .err(self.file, at, "unable to resolve comptime value");
                        return self.void_expr(span);
                    };
                    let base = if ptr {
                        let k = HirExprKind::Deref(Box::new(local.clone()));
                        HirExpr {
                            kind: k,
                            ty: arr,
                            span,
                        }
                    } else {
                        local.clone()
                    };
                    (0..a.len)
                        .map(|i| {
                            let index = HirExpr {
                                kind: HirExprKind::Int(i128::from(i)),
                                ty: TypeId::USIZE,
                                span,
                            };
                            Ok(self.elem_hir(base.clone(), index, a.child, span))
                        })
                        .collect()
                }
            };
            let at = Some(self.expr_span(e));
            elem_ty = Some(match elem_ty {
                None => (ety, at),
                Some(t) => (self.peer(span, t, (ety, at)), t.1),
            });
            sentinels.push(sentinel);
            by_ptr |= ptr;
            for h in elems {
                let f = StructFieldInfo {
                    name: format!("{}", fields.len()),
                    ty: ety,
                    is_comptime: false,
                    offset: 0,
                    bit_offset: 0,
                    bit_width: 0,
                    align: 0,
                    default_expr: None,
                    comptime_val_idx: None,
                };
                fields.push((f, Some(h)));
            }
        }
        let fields = (0..repeat).flat_map(|_| fields.iter().cloned());
        let fields: Vec<_> = (fields.enumerate())
            .map(|(i, (f, h))| {
                let name = format!("{i}");
                (StructFieldInfo { name, ..f }, h)
            })
            .collect();
        let (ty, kind) = if tuple {
            let (sfields, inits): (Vec<_>, Vec<_>) = fields.into_iter().unzip();
            let inits = (inits.into_iter().zip(&sfields).enumerate())
                .filter_map(|(i, (h, f))| match h? {
                    Ok(h) => Some((i, h)),
                    Err(cv) => Some((i, self.comptime_to_hir(cv, Some(f.ty), span))),
                })
                .collect();
            (
                self.sema.intern_tuple(sfields),
                HirExprKind::StructInit(inits),
            )
        } else {
            let ety = elem_ty.map_or(TypeId::U8, |t| t.0);
            let sentinel = match sentinels[..] {
                [a, b] => super::eval::cat_sentinel(a, b),
                [a] => a,
                _ => None,
            };
            let elems = fields
                .into_iter()
                .filter_map(|(_, h)| match h? {
                    Ok(h) => Some(self.coerce_hir(h, ety)),
                    Err(cv) => Some(self.comptime_to_hir(cv, Some(ety), span)),
                })
                .collect::<Vec<_>>();
            let arr = self
                .sema
                .types
                .intern_array(elems.len() as u64, ety, sentinel);
            (arr, self.array_init(elems, arr, span).kind)
        };
        let mut result = HirExpr { kind, ty, span };
        if by_ptr && !tuple {
            let tmp = self.alloc_local(String::from("cat"), ty, false, None, span);
            stmts.push(HirStmt::InitLocal {
                local: tmp,
                value: Some(result),
                span,
            });
            let local = HirExpr {
                kind: HirExprKind::Local(tmp),
                ty,
                span,
            };
            let pty = self.sema.types.intern_one_ptr(ty, true);
            result = HirExpr {
                kind: HirExprKind::AddrOf(Box::new(local)),
                ty: pty,
                span,
            };
        }
        let ty = result.ty;
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(result)),
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    fn eval_comptime_checked(
        &mut self,
        expr: ExprId,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> Option<TypedComptime> {
        Some(self.eval_comptime_checked_flow(expr, target_ty, span)?.0)
    }

    fn eval_comptime_checked_flow(
        &mut self,
        expr: ExprId,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> Option<(TypedComptime, bool)> {
        let diags = self.sema.reports;
        self.sema.comptime_stop = None;
        match self.eval_comptime_live_flow(expr, target_ty) {
            Some((cv, ret)) if matches!(cv.val, ComptimeVal::RuntimeValue) => {
                self.sema
                    .err(self.file, span, "unable to resolve comptime value");
                Some((cv, ret))
            }
            Some(cv) => Some(cv),
            None => {
                if self.sema.reports == diags {
                    let msg = "unable to evaluate comptime expression";
                    self.sema.err_comptime_failed(self.file, span, msg);
                }
                None
            }
        }
    }

    /// The constant at the root of the place `e`, through fields, elements
    /// and payloads: a container-level constant of a runtime type, or a
    /// comptime-known value interned as one constant, as Zig interns an
    /// anonymous value. Its expression and its constant slot.
    fn const_decl_place_root(&mut self, mut e: ExprId) -> Option<(ExprId, u32)> {
        let start = e;
        loop {
            match self.sema.files[self.file.0 as usize]
                .ast
                .expr(e)
                .kind
                .clone()
            {
                ExprKind::Ident(n) => {
                    if self.lookup_local(&n).is_some() {
                        return None;
                    }
                    let owner = self.sema.declaring_container(self.cid, &n)?;
                    return self.decl_slot(owner, &n).map(|s| (e, s));
                }
                ExprKind::Field { base, name, .. } => {
                    let ns = (self.try_eval_comptime(base, None))
                        .filter(|cv| cv.ty == TypeId::TYPE)
                        .and_then(|cv| cv.val.as_type())
                        .and_then(|t| self.sema.types.container_id_of(t));
                    if let Some(owner) = ns {
                        self.sema.ensure_container_fields(owner);
                        return self.decl_slot(owner, &name).map(|s| (e, s));
                    }
                    e = base;
                }
                ExprKind::Index { base, .. } | ExprKind::UnwrapOptional(base) => e = base,
                _ if e != start && !self.is_place_syntax(e) => {
                    let cv = self.try_eval_comptime(e, None)?;
                    if !self.sema.types.is_aggregate(cv.ty) {
                        return None;
                    }
                    return self.sema.const_slot(&cv).map(|s| (e, s));
                }
                _ => return None,
            }
        }
    }

    /// Whether `e` is place syntax, whose address `&` takes in place rather
    /// than the address of its value.
    fn is_place_syntax(&self, e: ExprId) -> bool {
        matches!(
            self.sema.files[self.file.0 as usize].ast.expr(e).kind,
            ExprKind::Ident(_)
                | ExprKind::Deref(_)
                | ExprKind::Field { .. }
                | ExprKind::Index { .. }
                | ExprKind::Slice { .. }
                | ExprKind::Try(_)
                | ExprKind::Catch { .. }
                | ExprKind::UnwrapOptional(_)
        )
    }

    fn decl_slot(&mut self, owner: ContainerId, name: &str) -> Option<u32> {
        match self.sema.resolve_container_decl(owner, name)? {
            DeclBinding::Comptime(v) => self.sema.decl_const_slot(owner, name, &v),
            _ => None,
        }
    }

    /// The global of the container-level constant held in `slot`, as a place.
    fn decl_place_hir(&mut self, slot: u32, span: Span) -> HirExpr {
        let gid = self.sema.const_slot_global(slot, self.file, span);
        let ty = self.sema.hir_globals[gid.0 as usize].ty;
        HirExpr {
            kind: HirExprKind::Global(gid),
            ty,
            span,
        }
    }

    /// Whether the lvalue `lhs` names a `comptime var` or a part of one.
    fn stores_into_comptime_var(&self, mut lhs: ExprId) -> bool {
        loop {
            match &self.sema.files[self.file.0 as usize].ast.expr(lhs).kind {
                ExprKind::Field { base, .. }
                | ExprKind::Index { base, .. }
                | ExprKind::UnwrapOptional(base) => lhs = *base,
                ExprKind::Ident(n) => {
                    return matches!(self.lookup_local(n), Some(LocalEntry::ComptimeVar { .. }));
                }
                _ => return false,
            }
        }
    }

    /// Whether `e` reads through a constant that refers to a `comptime var`.
    fn through_comptime_var_ptr(&self, mut e: ExprId) -> bool {
        let ast = &self.sema.files[self.file.0 as usize].ast;
        if !matches!(
            ast.expr(e).kind,
            ExprKind::Deref(_)
                | ExprKind::Index { .. }
                | ExprKind::Field { .. }
                | ExprKind::Slice { .. }
        ) {
            return false;
        }
        loop {
            match &ast.expr(e).kind {
                ExprKind::Deref(b)
                | ExprKind::Index { base: b, .. }
                | ExprKind::Field { base: b, .. }
                | ExprKind::Slice { base: b, .. }
                | ExprKind::UnwrapOptional(b) => e = *b,
                ExprKind::Ident(n) => {
                    return matches!(self.lookup_local(n),
                        Some(LocalEntry::Comptime(cv)) if cv.val.refs_comptime_var(&self.sema.heap));
                }
                _ => return false,
            }
        }
    }

    /// Whether the place `lhs` is in a `comptime var`, reached through a pointer.
    fn in_comptime_var(&mut self, lhs: ExprId) -> bool {
        if self.expr_references_runtime_local(lhs) {
            return false;
        }
        let slots = self.current_comptime_slots();
        let cp = self.sema.begin_speculation();
        let addr = (self.sema).eval_comptime_addr_of(self.file, self.cid, slots, lhs);
        self.sema.end_speculation(cp, false);
        let heap = &self.sema.heap;
        addr.is_some_and(|a| {
            matches!(a.val, ComptimeVal::Ptr(ComptimePtr::Slot { slot, .. }) if !heap.is_const(slot))
        })
    }

    /// The value of `dest` when it points into a `comptime var`.
    fn comptime_var_dest(&mut self, dest: ExprId) -> Option<TypedComptime> {
        if self.expr_references_runtime_local(dest) {
            return None;
        }
        let cp = self.sema.begin_speculation();
        let v = self.eval_comptime_live(dest, None);
        self.sema.end_speculation(cp, false);
        let v = v?;
        let heap = &self.sema.heap;
        let slot_ptr =
            |p: &ComptimePtr| matches!(p, ComptimePtr::Slot { slot, .. } if !heap.is_const(*slot));
        match &v.val {
            ComptimeVal::Ptr(p) | ComptimeVal::Slice { ptr: p, .. } if slot_ptr(p) => Some(v),
            _ => None,
        }
    }

    /// Try to evaluate `expr` purely at comptime without recording errors if it uses runtime locals.
    fn try_eval_comptime(
        &mut self,
        expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        if self.expr_references_runtime_local(expr) {
            return None;
        }
        let env = self.current_comptime_env();
        let cp = self.sema.begin_speculation();
        let (file, cid) = (self.file, self.cid);
        let res = (self.sema).comptime_scope(false, |s| {
            s.eval_comptime_with_slots(file, cid, env, expr, (target_ty, None))
        });
        let res = res.and_then(|(v, ret)| (!ret).then_some(v));
        // A speculative evaluation that reports anything, or whose value has a
        // run-time part, leaves the expression to runtime analysis.
        self.keep_speculation(cp, res)
    }

    fn expr_references_runtime_local(&mut self, expr_id: ExprId) -> bool {
        let expr = self.sema.files[self.file.0 as usize]
            .ast
            .expr(expr_id)
            .kind
            .clone();
        match &expr {
            ExprKind::Ident(n) => matches!(
                self.lookup_local(n),
                Some(LocalEntry::Runtime {
                    ty,
                    comptime_val: None,
                    ..
                }) if one_possible_value(&self.sema.types, ty).is_none()
            ),
            ExprKind::Unary {
                op: UnaryOp::AddrOf,
                operand,
            } => {
                self.lvalue_root_is_runtime_local(*operand)
                    || self.expr_references_runtime_local(*operand)
            }
            // The length of an array, or of the array a pointer points to, is
            // its type's.
            ExprKind::Field { base, name, .. }
                if name == "len" && self.local_has_array_len(*base) =>
            {
                false
            }
            // A `comptime` field is read from the type; the evaluator decides.
            ExprKind::Field { base, .. } if self.local_has_comptime_field(*base) => false,
            ExprKind::Index { base, index } if self.local_has_comptime_field(*base) => {
                self.expr_references_runtime_local(*index)
            }
            ExprKind::BuiltinCall { name, args }
                if name == "field"
                    && args
                        .first()
                        .is_some_and(|&b| self.local_has_comptime_field(b)) =>
            {
                args[1..]
                    .iter()
                    .any(|&a| self.expr_references_runtime_local(a))
            }
            ExprKind::Unary { operand, .. }
            | ExprKind::Deref(operand)
            | ExprKind::UnwrapOptional(operand)
            | ExprKind::Try(operand)
            | ExprKind::Field { base: operand, .. } => self.expr_references_runtime_local(*operand),
            // An operand known at comptime to decide `and` or `or` decides it
            // alone. The left one short-circuits; the right one drops the left
            // from a folded result, which must then have no effects.
            ExprKind::Binary {
                op: op @ (BinaryOp::And | BinaryOp::Or),
                lhs,
                rhs,
            } => {
                let decides = *op == BinaryOp::Or;
                let (l, r) = (*lhs, *rhs);
                let decided = |s: &mut Self, e: ExprId| {
                    !s.expr_references_runtime_local(e)
                        && s.try_eval_comptime(e, Some(TypeId::BOOL))
                            .is_some_and(|v| v.val.as_bool() == Some(decides))
                };
                match (
                    self.expr_references_runtime_local(l),
                    self.expr_references_runtime_local(r),
                ) {
                    (false, false) => false,
                    (false, true) => !decided(self, l),
                    (true, false) => self.has_effects(l) || !decided(self, r),
                    (true, true) => true,
                }
            }
            ExprKind::Binary { lhs, rhs, .. } | ExprKind::Catch { lhs, rhs, .. } => {
                self.expr_references_runtime_local(*lhs) || self.expr_references_runtime_local(*rhs)
            }
            ExprKind::Index { base, index } => {
                self.expr_references_runtime_local(*base)
                    || self.expr_references_runtime_local(*index)
            }
            ExprKind::Slice {
                base, start, end, ..
            } => {
                self.expr_references_runtime_local(*base)
                    || self.expr_references_runtime_local(*start)
                    || end.is_some_and(|e| self.expr_references_runtime_local(e))
            }
            ExprKind::Call { callee, args, .. } => {
                self.expr_references_runtime_local(*callee)
                    || args.iter().any(|&a| self.expr_references_runtime_local(a))
            }
            ExprKind::BuiltinCall { name, args } => {
                if super::reify::is_reflection_builtin(name) {
                    false
                } else {
                    args.iter().any(|&a| self.expr_references_runtime_local(a))
                }
            }
            ExprKind::Init { fields, .. } => fields.iter().any(|f| match f {
                InitField::Named { value, .. } | InitField::Positional(value) => {
                    self.expr_references_runtime_local(*value)
                }
            }),
            // A comptime-known condition or operand selects one branch: only a
            // run-time local in that one stops the evaluation.
            ExprKind::If {
                cond,
                then_expr,
                else_expr,
                ..
            } => {
                if self.expr_references_runtime_local(*cond) {
                    return true;
                }
                match self
                    .try_eval_comptime(*cond, None)
                    .and_then(|c| c.val.as_bool())
                {
                    Some(true) => self.expr_references_runtime_local(*then_expr),
                    Some(false) => else_expr.is_some_and(|e| self.expr_references_runtime_local(e)),
                    None => {
                        self.expr_references_runtime_local(*then_expr)
                            || else_expr.is_some_and(|e| self.expr_references_runtime_local(e))
                    }
                }
            }
            ExprKind::Switch {
                label,
                cond,
                prongs,
            } => {
                if self.expr_references_runtime_local(*cond) {
                    return true;
                }
                let taken = match label {
                    None => self
                        .try_eval_comptime(*cond, None)
                        .and_then(|cv| self.comptime_prong(&cv, prongs)),
                    Some(_) => None,
                };
                match taken {
                    Some(i) => self.expr_references_runtime_local(prongs[i].body),
                    None => prongs
                        .iter()
                        .any(|p| self.expr_references_runtime_local(p.body)),
                }
            }
            ExprKind::Block { stmts, .. } => stmts
                .iter()
                .any(|&st| self.stmt_references_runtime_local(st)),
            ExprKind::Break { value, .. } | ExprKind::Continue { value, .. } => {
                value.is_some_and(|e| self.expr_references_runtime_local(e))
            }
            // A `return` the evaluation takes is no value; folding refuses it.
            ExprKind::Return(value) => value.is_some_and(|e| self.expr_references_runtime_local(e)),
            ExprKind::While { .. } | ExprKind::For { .. } => true,
            _ => false,
        }
    }

    /// [`Self::expr_references_runtime_local`] for a statement of a block: a
    /// run-time `var` the block declares makes its value run-time too.
    /// Whether `e` can have run-time effects: it holds a call or a block.
    fn has_effects(&self, e: ExprId) -> bool {
        self.sema.files[self.file.0 as usize].ast.any_expr(e, |k| {
            matches!(
                k,
                ExprKind::Call { .. }
                    | ExprKind::BuiltinCall { .. }
                    | ExprKind::Block { .. }
                    | ExprKind::Asm(_)
            )
        })
    }

    /// The prong of `prongs` a switch on the comptime-known `cv` takes: the
    /// first whose case matches, else the `else` prong.
    fn comptime_prong(&mut self, cv: &TypedComptime, prongs: &[SwitchProng]) -> Option<usize> {
        let env = self.current_comptime_env();
        let case_target = match self.sema.types.get(cv.ty) {
            TypeKind::Union(u) if !self.sema.types.is_packed(cv.ty) => u.tag_ty,
            TypeKind::ErrorSet(_) => Some(TypeId::ANYERROR),
            _ => Some(cv.ty),
        };
        let (file, cid) = (self.file, self.cid);
        let matches = |s: &mut Self, case: &SwitchCase, span: Span| match case {
            SwitchCase::Single(ce) => {
                (s.sema.eval_comptime_expr(file, cid, &env, *ce, case_target))
                    .is_some_and(|ccv| s.sema.comptime_eq(cv, &ccv))
            }
            SwitchCase::Range(..) => {
                let ranges = s.switch_case_ranges(case, span, cv.ty, &env);
                switch_value(&s.sema.types, &cv.val, cv.ty)
                    .is_some_and(|v| ranges.iter().any(|(lo, hi)| *lo <= v && v <= *hi))
            }
            SwitchCase::Unnamed => s.sema.types.is_unnamed_enum_value(cv.ty, &cv.val),
        };
        for (i, p) in prongs.iter().enumerate() {
            if !p.is_else && p.cases.iter().any(|c| matches(self, c, p.span)) {
                return Some(i);
            }
        }
        prongs.iter().position(|p| p.is_else)
    }

    fn stmt_references_runtime_local(&mut self, st: StmtId) -> bool {
        match &self.sema.files[self.file.0 as usize]
            .ast
            .stmt(st)
            .kind
            .clone()
        {
            StmtKind::VarDecl(vd) => {
                !(vd.is_const || vd.is_comptime)
                    || (vd.ty.iter().chain(&vd.init))
                        .any(|&e| self.expr_references_runtime_local(e))
            }
            StmtKind::Assign { lhs, rhs, .. } => {
                self.expr_references_runtime_local(*lhs) || self.expr_references_runtime_local(*rhs)
            }
            StmtKind::Expr(e) | StmtKind::Comptime(e) | StmtKind::NoSuspend(e) => {
                self.expr_references_runtime_local(*e)
            }
            StmtKind::Destructure { .. } | StmtKind::Defer { .. } | StmtKind::ErrDefer { .. } => {
                true
            }
        }
    }

    fn local_has_array_len(&self, expr_id: ExprId) -> bool {
        let Some(ty) = self.local_place_type(expr_id) else {
            return false;
        };
        matches!(
            self.sema.types.get(self.one_ptr_child(ty)),
            TypeKind::Array(_)
        )
    }

    /// The child of `ty` when it is a single-item pointer, else `ty`.
    fn one_ptr_child(&self, ty: TypeId) -> TypeId {
        match self.sema.types.get(ty) {
            TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
            _ => ty,
        }
    }

    /// The type of the place `e` names from a run-time local through
    /// fields, elements, dereferences and unwraps, without analyzing it.
    fn local_place_type(&self, e: ExprId) -> Option<TypeId> {
        let types = &self.sema.types;
        Some(
            match &self.sema.files[self.file.0 as usize].ast.expr(e).kind {
                ExprKind::Ident(n) => match self.lookup_local(n)? {
                    LocalEntry::Runtime { ty, .. } => ty,
                    _ => return None,
                },
                ExprKind::Field { base, name, .. } => {
                    match types.get(self.one_ptr_child(self.local_place_type(*base)?)) {
                        TypeKind::Struct(s) => s.fields.iter().find(|f| f.name == *name)?.ty,
                        TypeKind::Union(u) => u.fields.iter().find(|f| f.name == *name)?.ty,
                        _ => return None,
                    }
                }
                ExprKind::Index { base, .. } => {
                    match types.get(self.one_ptr_child(self.local_place_type(*base)?)) {
                        TypeKind::Array(ArrayTypeInfo { child, .. })
                        | TypeKind::Vector(VectorTypeInfo { child, .. }) => *child,
                        TypeKind::Pointer(p) if p.size != PtrSize::One => p.child,
                        _ => return None,
                    }
                }
                ExprKind::Deref(base) => match types.get(self.local_place_type(*base)?) {
                    TypeKind::Pointer(p) => p.child,
                    _ => return None,
                },
                ExprKind::UnwrapOptional(base) => match types.get(self.local_place_type(*base)?) {
                    TypeKind::Optional(c) => *c,
                    _ => return None,
                },
                _ => return None,
            },
        )
    }

    fn points_to_comptime_data(&self, ty: TypeId) -> bool {
        let t = &self.sema.types;
        match t.get(ty) {
            TypeKind::Pointer(p) if !matches!(t.get(p.child), TypeKind::Fn(_)) => {
                t.is_comptime_only(p.child)
            }
            _ => false,
        }
    }

    fn local_has_comptime_field(&self, expr_id: ExprId) -> bool {
        let ExprKind::Ident(n) = &self.sema.files[self.file.0 as usize].ast.expr(expr_id).kind
        else {
            return false;
        };
        let Some(LocalEntry::Runtime { ty, .. }) = self.lookup_local(n) else {
            return false;
        };
        let ty = match self.sema.types.get(ty) {
            TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
            _ => ty,
        };
        matches!(self.sema.types.get(ty), TypeKind::Struct(s) if s.fields.iter().any(|f| f.is_comptime))
    }

    /// `&x` of a local constant whose value is comptime-known: the value in
    /// constant data, which outlives the frame, as Zig places a comptime
    /// value whose address is taken.
    fn known_const_addr(&mut self, operand: ExprId, span: Span) -> Option<HirExpr> {
        let ExprKind::Ident(name) = &self.sema.files[self.file.0 as usize].ast.expr(operand).kind
        else {
            return None;
        };
        let (ty, cv, align, ptr_ty) = match self.lookup_local(name)? {
            LocalEntry::Runtime {
                id,
                ty,
                comptime_val: Some(cv),
            } => {
                let local = &self.locals[id.0 as usize];
                if local.is_var || local.is_param {
                    return None;
                }
                let align = local.align.unwrap_or(1);
                let place = HirExpr {
                    kind: HirExprKind::Local(id),
                    ty,
                    span,
                };
                (ty, cv, align, self.place_ptr_ty(&place, ty, true))
            }
            LocalEntry::Comptime(cv)
                if !self.sema.comptime_only(cv.ty)
                    && !cv.val.refs_comptime_var(&self.sema.heap) =>
            {
                let ptr_ty = self.sema.types.intern_one_ptr(cv.ty, true);
                (cv.ty, cv, 1, ptr_ty)
            }
            _ => return None,
        };
        if matches!(cv.val, ComptimeVal::RuntimeValue) {
            return None;
        }
        let align = self.sema.align_of(ty).max(align) as usize;
        let (bytes, relocs) = self.sema.serialize_value(ty, &cv.val, self.file, span);
        Some(HirExpr {
            kind: HirExprKind::ConstData {
                bytes,
                align,
                relocs,
            },
            ty: ptr_ty,
            span,
        })
    }

    fn lvalue_root_is_runtime_local(&self, expr_id: ExprId) -> bool {
        match &self.sema.files[self.file.0 as usize].ast.expr(expr_id).kind {
            // A comptime-known constant is at a comptime-known address.
            ExprKind::Ident(n) => matches!(
                self.lookup_local(n),
                Some(LocalEntry::Runtime { id, comptime_val, .. })
                    if comptime_val.is_none() || self.locals[id.0 as usize].is_var
            ),
            ExprKind::Field { base, .. }
            | ExprKind::Index { base, .. }
            | ExprKind::Slice { base, .. } => self.lvalue_root_is_runtime_local(*base),
            _ => false,
        }
    }

    /// The result type `target_ty` when it fixes the type of a merge: Zig
    /// coerces each result to a run-time result type.
    fn result_type(&mut self, target_ty: Option<TypeId>) -> Option<TypeId> {
        target_ty.filter(|&t| !self.sema.comptime_only(t))
    }

    /// The type of a merge of results `a` and `b` at `at`: the result type
    /// `target_ty` if it fixes one, else their peer type.
    fn merge_type(&mut self, target_ty: Option<TypeId>, at: Span, a: Peer, b: Peer) -> TypeId {
        self.merge_in(target_ty, at, a, b, false)
    }

    /// `merge_type`, of the values of a destructuring when `elems`.
    fn merge_in(
        &mut self,
        target_ty: Option<TypeId>,
        at: Span,
        a: Peer,
        b: Peer,
        elems: bool,
    ) -> TypeId {
        match self.result_type(target_ty) {
            Some(t) => t,
            None => self.sema.peer_type_in(self.file, at, a, b, elems),
        }
    }

    /// The peer type of `a` and `b`, reported as incompatible at `at`.
    fn peer(&mut self, at: Span, a: Peer, b: Peer) -> TypeId {
        self.sema.peer_type_at(self.file, at, a, b)
    }

    /// The operand `h` of `e` beside an operand of type `other`: a
    /// comptime-known integer takes a float's type whatever its width, as
    /// Zig's `fixed_float` peer strategy admits it.
    fn known_int_operand(&mut self, h: HirExpr, e: ExprId, other: TypeId) -> HirExpr {
        let t = &self.sema.types;
        if !t.is_int(h.ty) || !t.is_float(other) || self.try_eval_comptime(e, None).is_none() {
            return h;
        }
        self.coerce_value(e, h, other)
    }

    /// The literal `v` of the float type `ty`, rounded to its precision.
    fn float_lit(&self, v: F128, ty: TypeId, span: Span) -> HirExpr {
        let kind = HirExprKind::Float(self.sema.round_float(ty, v));
        HirExpr { kind, ty, span }
    }

    fn void_expr(&self, span: Span) -> HirExpr {
        HirExpr {
            kind: HirExprKind::Void,
            ty: TypeId::VOID,
            span,
        }
    }

    /// `e`, whose value is not used: a loop body or continue expression, or
    /// a `defer` body, as AstGen's `unusedResultExpr` and `addEnsureResult`.
    fn check_unused(&mut self, e: ExprId) -> HirExpr {
        let h = self.check_expr(e, None);
        let span = self.expr_span(e);
        self.sema.ensure_result_used(self.file, span, h.ty);
        h
    }

    /// The expression statement `e`, as AstGen's `blockExprStmts`: its
    /// value is not used, nor is the value of a loop's `else`.
    fn check_stmt_expr(&mut self, e: ExprId) -> HirExpr {
        let expr = self.sema.files[self.file.0 as usize].ast.expr(e).clone();
        let h = match expr.kind {
            ExprKind::While {
                label,
                is_inline,
                cond,
                capture,
                cont,
                body,
                else_capture,
                else_expr,
            } => self.check_while(
                Label::name_of(&label),
                is_inline,
                cond,
                capture.as_ref(),
                cont,
                body,
                else_capture.as_ref(),
                else_expr,
                &ResultLoc::None,
                true,
                expr.span,
            ),
            ExprKind::For {
                label,
                is_inline,
                inputs,
                captures,
                body,
                else_expr,
            } => self.check_for(
                Label::name_of(&label),
                is_inline,
                &inputs,
                &captures,
                body,
                else_expr,
                &ResultLoc::None,
                true,
                expr.span,
            ),
            _ => self.check_expr(e, None),
        };
        self.sema.ensure_result_used(self.file, expr.span, h.ty);
        h
    }

    fn emit_defers_from(&mut self, from_scope: usize, out: &mut Vec<HirStmt>) {
        let mut to_run = Vec::new();
        for s in self.scopes[from_scope..].iter().rev() {
            for item in s.cleanups.iter().rev() {
                if let DeferItem::Defer(d) = item {
                    to_run.push(*d);
                }
            }
        }
        for d in to_run {
            let e = self.check_unused(d);
            out.push(HirStmt::Expr(e));
        }
    }

    fn emit_cleanups_lifo(
        &mut self,
        from_scope: usize,
        err_local: Option<LocalId>,
        conditional_err: bool,
        span: Span,
        out: &mut Vec<HirStmt>,
    ) {
        let mut items = Vec::new();
        for s in self.scopes[from_scope..].iter().rev() {
            for item in s.cleanups.iter().rev() {
                items.push(item.clone());
            }
        }
        for item in items {
            match item {
                DeferItem::Defer(d) => {
                    let e = self.check_unused(d);
                    out.push(HirStmt::Expr(e));
                }
                DeferItem::ErrDefer { capture, body } => {
                    let Some(el) = err_local else {
                        continue;
                    };
                    self.scopes.push(Scope::new());
                    if let Some(cname) = capture {
                        self.bind_local(
                            cname,
                            LocalEntry::Runtime {
                                id: el,
                                ty: TypeId::ANYERROR,
                                comptime_val: None,
                            },
                        );
                    }
                    let e = self.check_unused(body);
                    self.scopes.pop();
                    if conditional_err {
                        out.push(HirStmt::Expr(HirExpr {
                            kind: HirExprKind::If {
                                cond: Box::new(HirExpr {
                                    kind: HirExprKind::Binary {
                                        op: HirBinOp::Ne,
                                        lhs: Box::new(HirExpr {
                                            kind: HirExprKind::Cast {
                                                kind: HirCastKind::IntToInt,
                                                operand: Box::new(HirExpr {
                                                    kind: HirExprKind::Local(el),
                                                    ty: TypeId::ANYERROR,
                                                    span,
                                                }),
                                            },
                                            ty: TypeId::U16,
                                            span,
                                        }),
                                        rhs: Box::new(HirExpr {
                                            kind: HirExprKind::Int(0),
                                            ty: TypeId::U16,
                                            span,
                                        }),
                                    },
                                    ty: TypeId::BOOL,
                                    span,
                                }),
                                then_expr: Box::new(e),
                                else_expr: None,
                            },
                            ty: TypeId::VOID,
                            span,
                        }));
                    } else {
                        out.push(HirStmt::Expr(e));
                    }
                }
            }
        }
    }

    fn check_block_stmts(&mut self, stmts: &[StmtId], out: &mut Vec<HirStmt>) -> bool {
        for &sid in stmts {
            let stmt = self.sema.files[self.file.0 as usize].ast.stmt(sid).clone();
            let before = out.len();
            self.check_stmt(&stmt, out);
            if out.len() > before
                && matches!(out.last(), Some(HirStmt::Expr(e)) if e.ty == TypeId::NORETURN)
            {
                return true;
            }
        }
        false
    }

    /// `place` as the target of a later store: a variable stands for itself,
    /// and another place's address is evaluated now and held in a local.
    fn hold_place(&mut self, place: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        if matches!(place.kind, HirExprKind::Local(_) | HirExprKind::Global(_)) {
            return place;
        }
        let (ty, span) = (place.ty, place.span);
        let ptr_ty = self.place_ptr_ty(&place, ty, false);
        let addr = HirExpr {
            kind: HirExprKind::AddrOf(Box::new(place)),
            ty: ptr_ty,
            span,
        };
        let held = self.alloc_local(String::from("__dplace"), ptr_ty, false, None, span);
        out.push(HirStmt::InitLocal {
            local: held,
            value: Some(addr),
            span,
        });
        let ptr = HirExpr {
            kind: HirExprKind::Local(held),
            ty: ptr_ty,
            span,
        };
        HirExpr {
            kind: HirExprKind::Deref(Box::new(ptr)),
            ty,
            span,
        }
    }

    /// Whether `e` is the bare `_` a destructuring discards an element to.
    fn is_discard_ident(&self, e: ExprId) -> bool {
        matches!(
            &self.sema.files[self.file.0 as usize].ast.expr(e).kind,
            ExprKind::Ident(n) if n == "_"
        )
    }

    /// `a, b = value`: each target takes its element of `value`.
    fn check_destructure(
        &mut self,
        targets: &[DestructureTarget],
        value: ExprId,
        span: Span,
        out: &mut Vec<HirStmt>,
    ) {
        let ct_rhs = self.try_eval_comptime(value, None);
        if let Some(ref cv) = ct_rhs
            && let Some(cid) = self.sema.types.container_id_of(cv.ty)
        {
            self.sema.ensure_container_fields(cid);
        }
        let ct_elems: Option<Vec<(ComptimeVal, TypeId)>> =
            ct_rhs.as_ref().and_then(|cv| match &cv.val {
                ComptimeVal::Struct(vs) => {
                    let tys: Vec<TypeId> = match self.sema.types.get(cv.ty) {
                        TypeKind::Struct(s) => s.fields.iter().map(|f| f.ty).collect(),
                        _ => Vec::new(),
                    };
                    Some(
                        vs.iter()
                            .enumerate()
                            .map(|(i, v)| {
                                (
                                    v.clone(),
                                    tys.get(i).copied().unwrap_or(TypeId::COMPTIME_INT),
                                )
                            })
                            .collect(),
                    )
                }
                ComptimeVal::Array(vs) | ComptimeVal::Vector(vs) => {
                    let ety = match self.sema.types.get(cv.ty) {
                        TypeKind::Array(a) => a.child,
                        TypeKind::Vector(v) => v.child,
                        _ => TypeId::COMPTIME_INT,
                    };
                    Some(vs.iter().map(|v| (v.clone(), ety)).collect())
                }
                _ => None,
            });
        // Pure comptime-only destructuring (e.g. `const a, const b = comptime_tuple_fn()`).
        if let Some(ref cv) = ct_rhs
            && self.sema.comptime_only(cv.ty)
            && targets
                .iter()
                .all(|t| matches!(t, DestructureTarget::VarDecl { .. }))
            && let Some(ref elems) = ct_elems
        {
            for (i, t) in targets.iter().enumerate() {
                if let DestructureTarget::VarDecl {
                    name,
                    ty,
                    span: tspan,
                    ..
                } = t
                {
                    if name == "_" {
                        continue;
                    }
                    let env = self.current_comptime_env();
                    let explicit_ty =
                        ty.and_then(|e| self.sema.eval_type_expr(self.file, self.cid, &env, e));
                    let raw = elems
                        .get(i)
                        .map(|(v, et)| TypedComptime::new(*et, v.clone()))
                        .unwrap_or_else(|| TypedComptime::new(TypeId::VOID, ComptimeVal::Void));
                    let bound = if let Some(et_dst) = explicit_ty {
                        self.sema.coerce_comptime(self.file, *tspan, raw, et_dst)
                    } else {
                        raw
                    };
                    self.bind_local(name.clone(), LocalEntry::Comptime(bound));
                }
            }
            return;
        }
        // The elements take their targets' types as result types: a
        // literal's each, another value's as a tuple when all are typed.
        // An assigned target is analyzed first and passes its type to its
        // element of a literal or of a branch.
        let lit = self.sema.files[self.file.0 as usize]
            .ast
            .expr(value)
            .kind
            .clone();
        let env = self.current_comptime_env();
        let tys: Vec<Option<TypeId>> = (targets.iter())
            .map(|t| match t {
                DestructureTarget::VarDecl { ty: Some(e), .. } => {
                    self.sema.eval_type_expr(self.file, self.cid, &env, *e)
                }
                _ => None,
            })
            .collect();
        let mut assigned: Vec<Option<HirExpr>> = (targets.iter())
            .map(|t| match t {
                DestructureTarget::Expr(le) if !self.is_discard_ident(*le) => {
                    Some(self.check_expr(*le, None))
                }
                _ => None,
            })
            .collect();
        let elem_tys: Vec<Option<TypeId>> = (tys.iter().zip(&assigned))
            .map(|(t, a)| t.or(a.as_ref().map(|h| h.ty)))
            .collect();
        let rhs = match lit {
            ExprKind::Init { ty: None, fields }
                if fields.len() == targets.len()
                    && fields.iter().all(|f| matches!(f, InitField::Positional(_))) =>
            {
                self.check_anon_init(&fields, &elem_tys, span)
            }
            _ => {
                let rl = ResultLoc::Destructure(elem_tys.clone());
                match self.passes_result(value, &rl) {
                    true => self.check_expr_kind(value, &rl),
                    false => self.check_expr_kind(value, &ResultLoc::None),
                }
            }
        };
        let rhs_ty = rhs.ty;
        let known: Vec<_> = (0..targets.len())
            .map(|i| self.known_tuple_elem(&rhs, i))
            .collect();
        // Each assigned target's place is evaluated ahead of the value.
        for (t, place) in targets.iter().zip(assigned.iter_mut()) {
            if let (DestructureTarget::Expr(le), Some(lhs)) = (t, place.take()) {
                self.check_assignable(*le, &lhs, span);
                *place = Some(self.hold_place(lhs, out));
            }
        }
        // A value that does not complete ends the block, as a declaration's
        // initializer does.
        if rhs_ty == TypeId::NORETURN {
            out.push(HirStmt::Expr(rhs));
            return;
        }
        let tmp = self.alloc_local(String::from("__destr"), rhs_ty, false, None, span);
        out.push(HirStmt::InitLocal {
            local: tmp,
            value: Some(rhs),
            span,
        });
        let tmp_expr = HirExpr {
            kind: HirExprKind::Local(tmp),
            ty: rhs_ty,
            span,
        };
        for (i, t) in targets.iter().enumerate() {
            let elem_expr = self.extract_destructure_elem(tmp_expr.clone(), rhs_ty, i, span);
            // A known element may fit a target narrower than its type,
            // whether the target is declared here or assigned to.
            let field = match self.sema.types.get(rhs_ty) {
                TypeKind::Struct(s) => s.fields.get(i).and_then(|f| f.comptime_val_idx),
                _ => None,
            };
            let elem = field
                .map(|ci| self.sema.comptime_defaults[ci].clone())
                .or_else(|| {
                    let (v, et) = ct_elems.as_ref()?.get(i)?;
                    Some(TypedComptime::new(*et, v.clone()))
                })
                .or_else(|| known[i].clone());
            let elem = elem.map(|cv| match elem_tys[i] {
                Some(dst) => self.sema.coerce_comptime(self.file, span, cv, dst),
                None => cv,
            });
            let elem_expr = match (&elem, elem_tys[i]) {
                (Some(cv), Some(dst)) if dst != elem_expr.ty => {
                    self.comptime_to_hir(cv.clone(), None, span)
                }
                _ => elem_expr,
            };
            match t {
                DestructureTarget::VarDecl {
                    is_const,
                    name,
                    align,
                    span: tspan,
                    ..
                } => {
                    let env = self.current_comptime_env();
                    let explicit_ty = tys[i];
                    let align =
                        align.and_then(|e| self.sema.resolve_align(self.file, self.cid, &env, e));
                    let ct_elem = if *is_const { elem } else { None };
                    if let Some(ref cv) = ct_elem
                        && (field.is_some()
                            || explicit_ty.is_none() && self.sema.comptime_only(cv.ty))
                    {
                        self.bind_local(name.clone(), LocalEntry::Comptime(cv.clone()));
                        continue;
                    }
                    let dst_ty = explicit_ty.unwrap_or(elem_expr.ty);
                    let val = self.coerce_hir(elem_expr, dst_ty);
                    if name == "_" {
                        out.push(HirStmt::Expr(val));
                    } else {
                        let lid = self.alloc_local(name.clone(), dst_ty, false, align, *tspan);
                        self.locals[lid.0 as usize].is_var = !*is_const;
                        self.bind_local(
                            name.clone(),
                            LocalEntry::Runtime {
                                id: lid,
                                ty: dst_ty,
                                comptime_val: ct_elem,
                            },
                        );
                        out.push(HirStmt::InitLocal {
                            local: lid,
                            value: Some(val),
                            span: *tspan,
                        });
                    }
                }
                DestructureTarget::Expr(_) => {
                    let Some(lhs_hir) = assigned[i].take() else {
                        continue;
                    };
                    let val = self.coerce_hir(elem_expr, lhs_hir.ty);
                    out.push(HirStmt::Assign {
                        lhs: lhs_hir,
                        rhs: val,
                        span,
                    });
                }
            }
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt, out: &mut Vec<HirStmt>) {
        let span = stmt.span;
        match &stmt.kind {
            StmtKind::VarDecl(vd) => {
                let env = self.current_comptime_env();
                let explicit_ty = vd
                    .ty
                    .and_then(|e| self.sema.eval_type_expr(self.file, self.cid, &env, e));
                let align = vd
                    .align
                    .and_then(|e| self.sema.resolve_align(self.file, self.cid, &env, e));
                let runtime_var = !vd.is_const && !vd.is_comptime;
                if let Some(t) = explicit_ty.filter(|&t| runtime_var && self.sema.comptime_only(t))
                {
                    let at = vd.ty.map_or(span, |e| self.expr_span(e));
                    self.sema.report_comptime_only_var(self.file, t, at);
                }
                if let Some(ie) = vd.init {
                    let (file, cid) = (self.file, self.cid);
                    self.sema
                        .name_local_container(file, cid, span, ie, &vd.name);
                }

                let comptime_init = vd.is_const
                    && vd.init.is_some_and(|ie| {
                        matches!(
                            self.sema.files[self.file.0 as usize].ast.expr(ie).kind,
                            ExprKind::Comptime(_)
                        )
                    });
                // A branch can have one known result and still exit at run time.
                let runtime_branch = vd.is_const
                    && explicit_ty.is_some_and(comptime_number)
                    && vd.init.is_some_and(|e| {
                        self.passes_result(e, &ResultLoc::None)
                            && self.expr_references_runtime_local(e)
                    });
                let comptime_decl = vd.is_comptime
                    || comptime_init
                    || (!runtime_branch && explicit_ty.is_some_and(|t| self.sema.comptime_only(t)));
                let diags = self.sema.reports;
                self.sema.comptime_stop = None;
                let live = (vd.init)
                    .filter(|_| comptime_decl)
                    .and_then(|ie| self.eval_comptime_live(ie, explicit_ty));
                if let Some(ie) = vd.init
                    && live
                        .as_ref()
                        .is_some_and(|cv| matches!(cv.val, ComptimeVal::RuntimeValue))
                {
                    let at = self.sema.files[self.file.0 as usize].ast.expr(ie).span;
                    self.sema
                        .err(self.file, at, "unable to resolve comptime value");
                }
                if let Some(cv) = live.filter(|cv| !matches!(cv.val, ComptimeVal::RuntimeValue)) {
                    let ty = explicit_ty.unwrap_or(cv.ty);
                    let c = self.sema.coerce_comptime(self.file, span, cv, ty);
                    if vd.is_const {
                        self.bind_local(vd.name.clone(), LocalEntry::Comptime(c));
                    } else {
                        // An undefined aggregate gets elements that stores can reach.
                        let val = if matches!(c.val, ComptimeVal::Undef) {
                            self.sema.ensure_type_fields_deep(ty);
                            default_undef_val(&self.sema.types, ty)
                        } else {
                            c.val
                        };
                        let slot = self.sema.heap.alloc(ty, val);
                        self.bind_local(vd.name.clone(), LocalEntry::ComptimeVar { slot, ty });
                    }
                    return;
                }
                // A comptime declaration whose value is unknown is reported once and
                // declares the local without analyzing its initializer again.
                let failed = comptime_decl && vd.init.is_some();
                if let Some(ie) = vd.init.filter(|_| failed)
                    && self.sema.reports == diags
                {
                    let at = self.sema.files[self.file.0 as usize].ast.expr(ie).span;
                    let msg = "unable to evaluate comptime expression";
                    self.sema.err_comptime_failed(self.file, at, msg);
                }

                // Try comptime eval for `const` bindings (to keep comptime_val if constant!).
                let ct_val = if vd.is_const && !failed {
                    vd.init
                        .and_then(|ie| self.try_eval_comptime(ie, explicit_ty))
                } else {
                    None
                };

                // Comptime-only, or referring to a comptime variable: no run-time value.
                if let Some(ref cv) = ct_val
                    && ((explicit_ty.is_none() && self.sema.comptime_only(cv.ty))
                        || self.points_to_comptime_data(cv.ty)
                        || cv.val.refs_comptime_var(&self.sema.heap))
                {
                    let c = match explicit_ty {
                        Some(t) => self.sema.coerce_comptime(self.file, span, cv.clone(), t),
                        None => cv.clone(),
                    };
                    self.bind_local(vd.name.clone(), LocalEntry::Comptime(c));
                    return;
                }

                let mut init_hir = (vd.init)
                    .filter(|_| !failed)
                    .map(|ie| self.check_expr(ie, explicit_ty));
                // An initializer that does not complete ends the block, as an
                // expression statement of type `noreturn` does.
                if let Some(h) = init_hir.as_ref().filter(|h| h.ty == TypeId::NORETURN) {
                    out.push(HirStmt::Expr(h.clone()));
                    return;
                }
                if vd.is_const
                    && (explicit_ty.is_none() || runtime_branch)
                    && let Some(h) = init_hir.as_mut().filter(|h| constant_of(h).is_some())
                    && let Some(c) = take_constant(h)
                    && let Some(val) = match c.kind {
                        HirExprKind::Comptime(v) => Some(v),
                        ref k => literal_val(k),
                    }
                {
                    if !matches!(h.kind, HirExprKind::Void) {
                        out.push(HirStmt::Expr(core::mem::replace(h, self.void_expr(span))));
                    }
                    let cv = TypedComptime::new(c.ty, val);
                    let cv = match explicit_ty {
                        Some(t) => self.sema.coerce_comptime(self.file, span, cv, t),
                        None => cv,
                    };
                    self.bind_local(vd.name.clone(), LocalEntry::Comptime(cv));
                    return;
                }
                if let Some(h) = init_hir
                    .as_ref()
                    .filter(|_| runtime_var && explicit_ty.is_none())
                    && self.sema.comptime_only(h.ty)
                {
                    self.sema.report_comptime_only_var(self.file, h.ty, span);
                }
                let known = init_hir.as_ref().filter(|_| vd.is_const);
                let ct_val = ct_val.or_else(|| known.and_then(|h| self.known_value(h)));
                let raw_ty = explicit_ty
                    .or_else(|| init_hir.as_ref().map(|h| h.ty))
                    .unwrap_or(TypeId::VOID);
                let ty = raw_ty;

                let init_coerced = init_hir.map(|h| match (explicit_ty, vd.init) {
                    (Some(_), Some(ie)) => self.coerce_value(ie, h, ty),
                    _ => self.coerce_hir(h, ty),
                });
                if vd.name == "_" {
                    if let Some(h) = init_coerced {
                        out.push(HirStmt::Expr(h));
                    }
                    return;
                }
                if self.in_naked_fn()
                    && !vd.is_const
                    && self.sema.size_of(ty) != 0
                    && !self.sema.comptime_only(ty)
                {
                    self.sema
                        .err(self.file, span, "local variable in naked function");
                }
                // A naked function has no frame for a comptime-known constant.
                if self.in_naked_fn()
                    && vd.is_const
                    && let Some(c) = ct_val.clone()
                {
                    let c = self.sema.coerce_comptime(self.file, span, c, ty);
                    self.bind_local(vd.name.clone(), LocalEntry::Comptime(c));
                    return;
                }
                let lid = self.alloc_local(vd.name.clone(), ty, false, align, span);
                self.locals[lid.0 as usize].is_var = !vd.is_const;
                let ct_coerced = ct_val.map(|c| self.sema.coerce_comptime(self.file, span, c, ty));
                let ct_coerced = ct_coerced.or_else(|| {
                    if !vd.is_const {
                        return None;
                    }
                    self.sema.ensure_type_laid_out(ty);
                    one_possible_value(&self.sema.types, ty).map(|v| TypedComptime::new(ty, v))
                });
                self.bind_local(
                    vd.name.clone(),
                    LocalEntry::Runtime {
                        id: lid,
                        ty,
                        comptime_val: ct_coerced,
                    },
                );
                out.push(HirStmt::InitLocal {
                    local: lid,
                    value: init_coerced,
                    span,
                });
            }
            StmtKind::Destructure {
                targets,
                value,
                is_comptime: true,
            } => self.check_comptime_destructure(targets, *value, span),
            StmtKind::Destructure { targets, value, .. } => {
                self.check_destructure(targets, *value, span, out);
            }
            StmtKind::Assign { lhs, op, rhs } => {
                // Discard `_ = rhs;`
                if matches!(
                    &self.sema.files[self.file.0 as usize].ast.expr(*lhs).kind,
                    ExprKind::Ident(n) if n == "_"
                ) {
                    if self
                        .try_eval_comptime(*rhs, None)
                        .is_some_and(|cv| cv.val.refs_comptime_var(&self.sema.heap))
                    {
                        return;
                    }
                    let r = self.check_expr_rl(*rhs, &ResultLoc::Discard);
                    if !self.sema.comptime_only(r.ty) {
                        out.push(HirStmt::Expr(r));
                    }
                    return;
                }
                // A store into a `comptime var`, by name or through a pointer, is at comptime.
                if self.stores_into_comptime_var(*lhs) || self.in_comptime_var(*lhs) {
                    let diags = self.sema.reports;
                    let slots = self.current_comptime_slots();
                    self.sema.comptime_stop = None;
                    if !self
                        .sema
                        .exec_comptime_stmt(self.file, self.cid, slots, stmt)
                        && self.sema.reports == diags
                    {
                        let msg = "unable to evaluate comptime expression";
                        self.sema.err_comptime_failed(self.file, span, msg);
                    }
                    return;
                }
                self.comptime_field_read = None;
                let lhs_hir = self.check_place_expr(*lhs, None);
                if let Some((at, field)) = self.comptime_field_read.take()
                    && let Some(field) = self.comptime_field_part(*lhs, at, field)
                {
                    self.store_comptime_field(*op, *rhs, field, span);
                    return;
                }
                self.check_assignable(*lhs, &lhs_hir, span);
                // `a op= b` reads and writes one place: its operands run once.
                let lhs_hir = match op {
                    AssignOp::Assign => lhs_hir,
                    _ => self.stable_place(lhs_hir, out),
                };
                let dst_ty = lhs_hir.ty;
                let final_rhs = match op.binary() {
                    None => {
                        let rhs_hir = self.check_expr(*rhs, Some(dst_ty));
                        self.coerce_value(*rhs, rhs_hir, dst_ty)
                    }
                    Some(bop) => {
                        let rty = self.sema.compound_operand_type(*op, dst_ty);
                        let rv = self.check_expr(*rhs, rty);
                        let rv = match rty {
                            Some(t) => self.coerce_value(*rhs, rv, t),
                            None => rv,
                        };
                        let l = (lhs_hir.clone(), *lhs);
                        let res = self.binary_operation(bop, l, (rv, *rhs), span);
                        self.coerce_hir(res, dst_ty)
                    }
                };
                out.push(HirStmt::Assign {
                    lhs: lhs_hir,
                    rhs: final_rhs,
                    span,
                });
            }
            StmtKind::Expr(e) | StmtKind::NoSuspend(e) => {
                let h = self.check_stmt_expr(*e);
                out.push(HirStmt::Expr(h));
            }
            StmtKind::Comptime(e) => match self.check_comptime_transfer(*e) {
                Some(h) => out.push(HirStmt::Expr(h)),
                None => {
                    if let Some((cv, true)) = self.eval_comptime_checked_flow(*e, None, span) {
                        let ret = self.comptime_return(cv, span);
                        out.push(HirStmt::Expr(ret));
                    }
                }
            },
            StmtKind::Defer { body } => {
                if let Some(s) = self.scopes.last_mut() {
                    s.cleanups.push(DeferItem::Defer(*body));
                }
            }
            StmtKind::ErrDefer { capture, body } => {
                if let Some(s) = self.scopes.last_mut() {
                    s.cleanups.push(DeferItem::ErrDefer {
                        capture: capture.as_ref().map(|c| c.name.clone()),
                        body: *body,
                    });
                }
            }
        }
    }

    /// `comptime a, var b, const c = rhs;`: the value is comptime-known, each
    /// `var` is a comptime variable, and each stored-to expression a comptime one.
    fn check_comptime_destructure(
        &mut self,
        targets: &[DestructureTarget],
        value: ExprId,
        span: Span,
    ) {
        let Some(rhs) = self.eval_comptime_live(value, None) else {
            self.sema
                .err(self.file, span, "unable to resolve comptime value");
            return;
        };
        self.sema.ensure_fields(rhs.ty);
        let elems = self.sema.extract_val_list(&rhs.val).unwrap_or_default();
        for (i, t) in targets.iter().enumerate() {
            let ety = match self.sema.types.get(rhs.ty) {
                TypeKind::Struct(s) => s.fields.get(i).map_or(TypeId::COMPTIME_INT, |f| f.ty),
                TypeKind::Array(a) => a.child,
                TypeKind::Vector(v) => v.child,
                _ => TypeId::COMPTIME_INT,
            };
            let ev = TypedComptime::new(ety, elems.get(i).cloned().unwrap_or(ComptimeVal::Undef));
            match t {
                DestructureTarget::VarDecl { name, .. } if name == "_" => {}
                DestructureTarget::VarDecl {
                    is_const,
                    name,
                    ty,
                    span: tspan,
                    ..
                } => {
                    let env = self.current_comptime_env();
                    let dst_ty = ty
                        .and_then(|e| self.sema.eval_type_expr(self.file, self.cid, &env, e))
                        .unwrap_or(ety);
                    let c = self.sema.coerce_comptime(self.file, *tspan, ev, dst_ty);
                    let entry = if *is_const {
                        LocalEntry::Comptime(c)
                    } else {
                        let slot = self.sema.heap.alloc(dst_ty, c.val);
                        LocalEntry::ComptimeVar { slot, ty: dst_ty }
                    };
                    self.bind_local(name.clone(), entry);
                }
                DestructureTarget::Expr(le) => {
                    let ast = &self.sema.files[self.file.0 as usize].ast;
                    let le_span = ast.expr(*le).span;
                    if matches!(&ast.expr(*le).kind, ExprKind::Ident(n) if n == "_") {
                        continue;
                    }
                    let slots = self.current_comptime_slots();
                    if !self
                        .sema
                        .store_comptime_lvalue(self.file, self.cid, slots, *le, ev)
                    {
                        self.sema.err(
                            self.file,
                            le_span,
                            "unable to evaluate comptime expression: store to a runtime value",
                        );
                    }
                }
            }
        }
    }

    /// Field `idx` of the struct `base`; a `comptime` field is its value.
    /// The value of comptime field `ci`, read at `span`, which an assignment
    /// to the field checks.
    fn read_comptime_field(&mut self, ci: usize, span: Span) -> TypedComptime {
        let dv = self.sema.comptime_defaults[ci].clone();
        self.comptime_field_read = Some((span, dv.clone()));
        dv
    }

    fn struct_field_read(
        &mut self,
        base: HirExpr,
        s: &StructInfo,
        idx: usize,
        span: Span,
    ) -> HirExpr {
        let Some(f) = s.fields.get(idx) else {
            return self.void_expr(span);
        };
        if let Some(ci) = f.comptime_val_idx.filter(|_| f.is_comptime) {
            let dv = self.read_comptime_field(ci, span);
            return self.comptime_to_hir(dv, None, span);
        }
        HirExpr {
            kind: HirExprKind::Field {
                base: Box::new(base),
                field_idx: idx,
            },
            ty: f.ty,
            span,
        }
    }

    /// A tuple coerced to another tuple type field by field, as Zig's
    /// `coerceTupleToTuple`: a comptime field of `dst` takes only its own
    /// value, and a field the source lacks must be one.
    fn coerce_tuple_to_tuple(
        &mut self,
        expr: HirExpr,
        src: &StructInfo,
        dst: &StructInfo,
        dst_ty: TypeId,
    ) -> HirExpr {
        let (span, src_ty) = (expr.span, expr.ty);
        if src.fields.len() > dst.fields.len() {
            self.sema.err_coercion(self.file, span, src_ty, dst_ty);
            return expr;
        }
        let tmp = self.alloc_local(String::from("__tuple"), src_ty, false, None, span);
        let base = HirExpr {
            kind: HirExprKind::Local(tmp),
            ty: src_ty,
            span,
        };
        let mut inits = Vec::new();
        for (i, df) in dst.fields.iter().enumerate() {
            let want = df.comptime_val_idx.filter(|_| df.is_comptime);
            let want = want.map(|ci| self.sema.comptime_defaults[ci].clone());
            if i >= src.fields.len() {
                if want.is_none() {
                    self.sema
                        .err(self.file, span, format!("missing tuple field: {i}"));
                }
                continue;
            }
            let Some(want) = want else {
                let elem = self.struct_field_read(base.clone(), src, i, span);
                inits.push((i, self.coerce_hir(elem, df.ty)));
                continue;
            };
            let sf = &src.fields[i];
            let have = sf.comptime_val_idx.filter(|_| sf.is_comptime);
            let have = have.map(|ci| self.sema.comptime_defaults[ci].clone());
            match have.map(|h| self.sema.coerce_comptime(self.file, span, h, df.ty)) {
                Some(h) if h.val.to_key() == want.val.to_key() => {}
                Some(_) => {
                    let msg = "value stored in comptime field does not match the default value of the field";
                    self.sema.err(self.file, span, msg);
                }
                None => self
                    .sema
                    .err(self.file, span, "unable to resolve comptime value"),
            }
        }
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![HirStmt::InitLocal {
                    local: tmp,
                    value: Some(expr),
                    span,
                }],
                result: Some(Box::new(HirExpr {
                    kind: HirExprKind::StructInit(inits),
                    ty: dst_ty,
                    span,
                })),
                ty: dst_ty,
                span,
            }),
            ty: dst_ty,
            span,
        }
    }

    /// The value `rhs` stores in element `i` of the tuple it yields when it
    /// is a constant with no run-time control flow before it: reached through
    /// block results and the one `break` to a labeled block, as Zig keeps a
    /// `const` comptime-known whose one store is.
    fn known_tuple_elem(&self, rhs: &HirExpr, i: usize) -> Option<TypedComptime> {
        if let TypeKind::Struct(s) = self.sema.types.get(rhs.ty)
            && let Some(f) = s.fields.get(i).filter(|f| f.is_comptime)
        {
            return f
                .comptime_val_idx
                .map(|ci| self.sema.comptime_defaults[ci].clone());
        }
        match &rhs.kind {
            HirExprKind::Block(b) => match (&b.result, b.label) {
                (Some(r), _) => self.known_tuple_elem(r, i),
                (None, Some(l)) if self.sole_break_labels.contains(&l) => match b.stmts.last() {
                    Some(HirStmt::Expr(HirExpr {
                        kind:
                            HirExprKind::Break {
                                label,
                                value: Some(v),
                            },
                        ..
                    })) if *label == l => self.known_tuple_elem(v, i),
                    _ => None,
                },
                _ => None,
            },
            HirExprKind::StructInit(inits) => {
                let (_, e) = inits.iter().find(|(j, _)| *j == i)?;
                Some(TypedComptime::new(e.ty, literal_val(&e.kind)?))
            }
            _ => None,
        }
    }

    /// A destructured branch or `break` operand as a tuple. Coerce each
    /// typed target before joining branches, while a known element of
    /// the selected array, vector or tuple can still be recovered.
    fn destructure_elems(&mut self, value: ExprId, h: HirExpr, tys: &[Option<TypeId>]) -> HirExpr {
        let (span, ty) = (h.span, h.ty);
        let n = tys.len();
        let elem = match self.sema.types.get(ty) {
            TypeKind::Array(a) if a.len == n as u64 => a.child,
            TypeKind::Vector(v) if v.len as usize == n => v.child,
            TypeKind::Struct(s) if s.is_tuple && s.fields.len() == n => {
                if tys.iter().all(Option::is_some)
                    || tys
                        .iter()
                        .zip(&s.fields)
                        .any(|(t, f)| t.is_some_and(|t| t != f.ty))
                {
                    let fields: Vec<_> = tys
                        .iter()
                        .zip(&s.fields)
                        .map(|(t, f)| t.unwrap_or(f.ty))
                        .collect();
                    let tuple = self.sema.tuple_of(&fields);
                    return self.coerce_value(value, h, tuple);
                }
                return h;
            }
            _ => return h,
        };
        let fields: Vec<_> = tys.iter().map(|t| t.unwrap_or(elem)).collect();
        let known = if fields.iter().any(|&t| t != elem) {
            self.try_eval_comptime(value, None)
                .and_then(|v| self.sema.seq_elems(&v))
        } else {
            None
        };
        let tmp = self.alloc_local(String::from("__destr_elems"), ty, false, None, span);
        let base = HirExpr {
            kind: HirExprKind::Local(tmp),
            ty,
            span,
        };
        let inits = fields
            .iter()
            .enumerate()
            .map(|(i, &dst)| {
                let v = match known.as_ref().and_then(|elems| elems.get(i)) {
                    Some(v) if dst != elem => {
                        let cv = TypedComptime::new(elem, v.clone());
                        self.comptime_to_hir(cv, Some(dst), span)
                    }
                    _ => self.extract_destructure_elem(base.clone(), ty, i, span),
                };
                (i, self.coerce_hir(v, dst))
            })
            .collect();
        let tuple = self.sema.tuple_of(&fields);
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![HirStmt::InitLocal {
                    local: tmp,
                    value: Some(h),
                    span,
                }],
                result: Some(Box::new(HirExpr {
                    kind: HirExprKind::StructInit(inits),
                    ty: tuple,
                    span,
                })),
                ty: tuple,
                span,
            }),
            ty: tuple,
            span,
        }
    }

    fn extract_destructure_elem(
        &mut self,
        base: HirExpr,
        base_ty: TypeId,
        idx: usize,
        span: Span,
    ) -> HirExpr {
        self.sema.ensure_fields(base_ty);
        match self.sema.types.get(base_ty).clone() {
            TypeKind::Struct(s) => self.struct_field_read(base, &s, idx, span),
            TypeKind::Array(a) => {
                let at = HirExpr {
                    kind: HirExprKind::Int(idx as i128),
                    ty: TypeId::USIZE,
                    span,
                };
                self.elem_hir(base, at, a.child, span)
            }
            TypeKind::Vector(v) => {
                let at = HirExpr {
                    kind: HirExprKind::Int(idx as i128),
                    ty: TypeId::USIZE,
                    span,
                };
                self.elem_hir(base, at, v.child, span)
            }
            _ => base,
        }
    }

    fn check_expr(&mut self, expr_id: ExprId, target_ty: Option<TypeId>) -> HirExpr {
        self.check_expr_rl(expr_id, &ResultLoc::of(target_ty))
    }

    /// `expr_id` with the result location `rl`, which a branching
    /// expression passes to its branches and any other takes.
    fn check_expr_rl(&mut self, expr_id: ExprId, rl: &ResultLoc) -> HirExpr {
        let passes = self.passes_result(expr_id, rl);
        if let ResultLoc::Ref(t) = rl
            && !passes
        {
            let span = self.sema.files[self.file.0 as usize].ast.expr(expr_id).span;
            return self.check_unary(UnaryOp::AddrOf, expr_id, *t, span);
        }
        if let Some(slot) = self.decl_places.remove(&expr_id) {
            let span = self.sema.files[self.file.0 as usize].ast.expr(expr_id).span;
            return self.decl_place_hir(slot, span);
        }
        match rl {
            ResultLoc::Destructure(tys) if !passes => self.check_destructured(expr_id, tys),
            ResultLoc::Discard if passes => {
                let h = self.check_expr_kind(expr_id, rl);
                self.discard_value(h)
            }
            ResultLoc::Discard => {
                let h = self.check_expr_kind(expr_id, &ResultLoc::None);
                let span = self.expr_span(expr_id);
                self.sema.ensure_result_non_error(self.file, span, h.ty);
                self.discard_value(h)
            }
            _ => self.check_expr_kind(expr_id, rl),
        }
    }

    /// Whether `expr_id` passes the result location `rl` to its branches:
    /// an `if` with an `else`, a `switch`, a labeled block, and a loop pass
    /// any; a `catch`, `orelse`, and an `if` with no `else` pass a result
    /// type or a discard.
    fn passes_result(&self, expr_id: ExprId, rl: &ResultLoc) -> bool {
        let discard = !matches!(rl, ResultLoc::Ref(_) | ResultLoc::Destructure(_));
        match &self.sema.files[self.file.0 as usize].ast.expr(expr_id).kind {
            ExprKind::If { else_expr, .. } => discard || else_expr.is_some(),
            ExprKind::Switch { .. }
            | ExprKind::Block { label: Some(_), .. }
            | ExprKind::While { .. }
            | ExprKind::For { .. } => true,
            ExprKind::Catch { .. } => discard,
            ExprKind::Binary {
                op: BinaryOp::Orelse,
                ..
            } => discard,
            _ => false,
        }
    }

    /// `h` as a statement of type `void` whose value is discarded.
    fn discard_value(&mut self, h: HirExpr) -> HirExpr {
        let span = h.span;
        match h.ty {
            TypeId::VOID | TypeId::NORETURN => h,
            t if self.sema.comptime_only(t) => self.void_expr(span),
            _ => HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts: vec![HirStmt::Expr(h)],
                    result: None,
                    ty: TypeId::VOID,
                    span,
                }),
                ty: TypeId::VOID,
                span,
            },
        }
    }

    /// The branch value or `break` operand `value` of a destructuring with
    /// the element result types `tys`, as a tuple: a tuple literal takes
    /// them, and with every target typed each element has its target's
    /// type, as Zig stores it to the target.
    fn check_destructured(&mut self, value: ExprId, tys: &[Option<TypeId>]) -> HirExpr {
        let expr = self.sema.files[self.file.0 as usize].ast.expr(value);
        let h = match expr.kind.clone() {
            ExprKind::Init { ty: None, fields }
                if fields.len() == tys.len()
                    && fields.iter().all(|f| matches!(f, InitField::Positional(_))) =>
            {
                self.check_anon_init(&fields, tys, expr.span)
            }
            _ => self.check_expr_kind(value, &ResultLoc::None),
        };
        self.destructure_elems(value, h, tys)
    }

    fn check_expr_kind(&mut self, expr_id: ExprId, rl: &ResultLoc) -> HirExpr {
        let target_ty = rl.ty();
        let expr = self.sema.files[self.file.0 as usize]
            .ast
            .expr(expr_id)
            .clone();
        let span = expr.span;
        // A load through a pointer into a `comptime var` is at comptime.
        if self.through_comptime_var_ptr(expr_id)
            && let Some(cv) = self.eval_comptime_live(expr_id, target_ty)
        {
            return self.comptime_to_hir(cv, target_ty, span);
        }

        match expr.kind {
            ExprKind::IntLit(v) => {
                let ty = match target_ty {
                    Some(t) if self.sema.types.is_int(t) || self.sema.types.is_float(t) => t,
                    _ => TypeId::COMPTIME_INT,
                };
                if self.sema.types.is_float(ty) {
                    let lit = self.sema.int_lit(self.file, span, v, TypeId::COMPTIME_INT);
                    match lit {
                        Some(cv) => self.comptime_to_hir(cv, Some(ty), span),
                        None => self.void_expr(span),
                    }
                } else {
                    match self.sema.int_lit(self.file, span, v, ty) {
                        Some(cv) => self.comptime_to_hir(cv, None, span),
                        None => self.void_expr(span),
                    }
                }
            }
            ExprKind::BigIntLit(limbs) => {
                let v = ComptimeVal::from_big(BigInt::from_limbs(&limbs));
                let cv = TypedComptime::new(TypeId::COMPTIME_INT, v);
                let target =
                    target_ty.filter(|&t| self.sema.types.is_int(t) || self.sema.types.is_float(t));
                self.comptime_to_hir(cv, target, span)
            }
            ExprKind::FloatLit(v) => {
                let ty = match target_ty {
                    Some(t) if self.sema.types.is_float(t) => t,
                    _ => TypeId::COMPTIME_FLOAT,
                };
                self.float_lit(v, ty, span)
            }
            ExprKind::CharLit(c) => {
                let cv = TypedComptime::new(TypeId::COMPTIME_INT, ComptimeVal::Int(i128::from(c)));
                let target = target_ty.filter(|&t| self.sema.types.is_int(t));
                self.comptime_to_hir(cv, target, span)
            }
            ExprKind::StringLit(bytes) => {
                let len = bytes.len() as u64;
                let arr_ty = self
                    .sema
                    .types
                    .intern_array(len, TypeId::U8, Some(Sentinel::ZERO));
                let ptr_ty = self.sema.types.intern_one_ptr(arr_ty, true);
                let mut data = bytes;
                data.push(0);
                let raw = HirExpr {
                    kind: HirExprKind::ConstData {
                        bytes: data,
                        align: 1,
                        relocs: Vec::new(),
                    },
                    ty: ptr_ty,
                    span,
                };
                if let Some(tt) = target_ty {
                    self.coerce_hir(raw, tt)
                } else {
                    raw
                }
            }
            ExprKind::Unreachable => HirExpr {
                kind: HirExprKind::Unreachable,
                ty: TypeId::NORETURN,
                span,
            },
            ExprKind::EnumLiteral(name) => {
                let lit = HirExpr {
                    kind: HirExprKind::EnumLiteral(name),
                    ty: TypeId::ENUM_LITERAL,
                    span,
                };
                match target_ty {
                    Some(tt) => self.coerce_enum_literal(lit, tt),
                    None => lit,
                }
            }
            ExprKind::ErrorValue(name) => {
                let code = self.sema.intern_error(&name);
                let es = self.sema.types.intern_error_set(vec![name]);
                let raw = HirExpr {
                    kind: HirExprKind::ErrorCode(code),
                    ty: es,
                    span,
                };
                match target_ty {
                    Some(tt) => self.coerce_value(expr_id, raw, tt),
                    None => raw,
                }
            }
            ExprKind::Ident(name) => {
                if let Some(b) = self.sema.bare_primitive(self.file, expr_id, &name) {
                    return self.binding_to_hir(b, target_ty, span);
                }
                if let Some(entry) = self.lookup_local(&name) {
                    return match entry {
                        LocalEntry::Runtime {
                            id,
                            comptime_val: Some(cv),
                            ..
                        } if !self.locals[id.0 as usize].is_var
                            && let Some(g) = self.local_const_global(id, &cv, target_ty, span) =>
                        {
                            g
                        }
                        LocalEntry::Runtime { id, ty, .. } => HirExpr {
                            kind: HirExprKind::Local(id),
                            ty,
                            span,
                        },
                        LocalEntry::Comptime(cv) => self.comptime_to_hir(cv, target_ty, span),
                        LocalEntry::ComptimeVar { slot, ty } => {
                            let val = self
                                .sema
                                .heap
                                .read_slot(slot)
                                .cloned()
                                .unwrap_or(ComptimeVal::Undef);
                            self.comptime_to_hir(TypedComptime::new(ty, val), target_ty, span)
                        }
                    };
                }
                if let Some(binding) = self.sema.lookup_lexical(self.cid, &name) {
                    if let DeclBinding::Comptime(cv) = &binding
                        && let Some(g) = self.const_global_expr(cv, Some(&name), target_ty, span)
                    {
                        return g;
                    }
                    return self.binding_to_hir(binding, target_ty, span);
                }
                if !self.sema.declared_lexically(self.cid, &name) {
                    self.sema.unresolved_name(self.file, span, &name);
                }
                self.void_expr(span)
            }
            ExprKind::Comptime(inner) => match self.check_comptime_transfer(inner) {
                Some(h) => h,
                None => match self.eval_comptime_checked_flow(inner, target_ty, span) {
                    Some((cv, true)) => self.comptime_return(cv, span),
                    Some((cv, false)) => self.comptime_to_hir(cv, target_ty, span),
                    None => self.void_expr(span),
                },
            },
            ExprKind::NoSuspend(inner) | ExprKind::Resume(inner) => {
                self.check_expr(inner, target_ty)
            }
            ExprKind::Suspend(_) => self.void_expr(span),
            ExprKind::Unary { op, operand } => self.check_unary(op, operand, target_ty, span),
            ExprKind::Binary { op, lhs, rhs } => self.check_binary(op, lhs, rhs, rl, span),
            ExprKind::Try(inner) => self.check_try(inner, target_ty, span),
            ExprKind::Catch { lhs, capture, rhs } => self.check_catch(
                lhs,
                capture.as_ref().map(|c| c.name.as_str()),
                rhs,
                rl,
                span,
            ),
            ExprKind::Field {
                base,
                name,
                name_at,
            } => self.check_field(base, (&name, name_at), target_ty, span),
            ExprKind::Deref(base) => {
                let b = self.check_expr(base, None);
                let b = self.slice_array_pointer(base, b);
                let child = match self.sema.types.get(b.ty).clone() {
                    TypeKind::Pointer(p) if matches!(p.size, PtrSize::One | PtrSize::C) => p.child,
                    TypeKind::Void | TypeKind::NoReturn | TypeKind::Generic => b.ty,
                    kind => {
                        let what = match kind {
                            TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                                "index syntax required for slice type"
                            }
                            TypeKind::Pointer(_) => {
                                "index syntax required for unknown-length pointer type"
                            }
                            _ => "cannot dereference non-pointer type",
                        };
                        let name = self.sema.types.type_name(b.ty);
                        self.sema.err(self.file, span, format!("{what} `{name}`"));
                        return self.void_expr(span);
                    }
                };
                // A load resolves the layout of what it reads, as Zig's
                // `analyzeLoad`; one of a comptime-only type is comptime-known.
                self.sema.ensure_type_laid_out(child);
                if child != b.ty && self.sema.comptime_only(child) {
                    if let Some(cv) = self.try_eval_comptime(expr_id, None) {
                        return self.comptime_to_hir(cv, None, span);
                    }
                    let (cn, pn) = (
                        self.sema.types.type_name(child),
                        self.sema.types.type_name(b.ty),
                    );
                    let note = (b.span, format!("pointer of type `{pn}` is runtime-known"));
                    let msg = format!("cannot load comptime-only type `{cn}`");
                    self.sema.err_with_notes(self.file, span, &msg, vec![note]);
                    return self.void_expr(span);
                }
                HirExpr {
                    kind: HirExprKind::Deref(Box::new(b)),
                    ty: child,
                    span,
                }
            }
            ExprKind::UnwrapOptional(base) => {
                // A payload of a comptime-only type has no run-time value: a
                // comptime-known optional decides the unwrap, as Zig's
                // `zirOptionalPayload`.
                if let Some(cv) = self.try_eval_comptime(base, None)
                    && let TypeKind::Optional(payload) = *self.sema.types.get(cv.ty)
                    && self.sema.comptime_only(payload)
                {
                    match cv.val {
                        ComptimeVal::Optional(Some(v)) => {
                            let v = TypedComptime::new(payload, *v);
                            return self.comptime_to_hir(v, target_ty, span);
                        }
                        ComptimeVal::Optional(None) => {
                            return HirExpr {
                                kind: HirExprKind::FailedCheck(PanicFn::UnwrapNull),
                                ty: TypeId::NORETURN,
                                span,
                            };
                        }
                        _ => {}
                    }
                }
                let b = self.check_expr(base, None);
                let inner_ty = match self.sema.types.get(b.ty) {
                    TypeKind::Optional(c) => *c,
                    _ => return b,
                };
                HirExpr {
                    kind: HirExprKind::OptionalUnwrap {
                        base: Box::new(b),
                        checked: true,
                    },
                    ty: inner_ty,
                    span,
                }
            }
            ExprKind::Index { base, index } => {
                let mut b = self.check_expr(base, None);
                // A single-item pointer to a tuple or a vector indexes its pointee.
                let mut through_ptr = false;
                if let TypeKind::Pointer(p) = self.sema.types.get(b.ty).clone()
                    && p.size == PtrSize::One
                {
                    self.sema.ensure_type_laid_out(p.child);
                    if matches!(self.sema.types.get(p.child), TypeKind::Struct(s) if s.is_tuple)
                        || matches!(self.sema.types.get(p.child), TypeKind::Vector(_))
                    {
                        let kind = HirExprKind::Deref(Box::new(b));
                        b = HirExpr {
                            kind,
                            ty: p.child,
                            span,
                        };
                        through_ptr = true;
                    }
                }
                self.sema.ensure_fields(b.ty);
                // A tuple's fields have their own types and comptime fields have no
                // storage, so its index is a comptime-known field number.
                if let TypeKind::Struct(s) = self.sema.types.get(b.ty).clone()
                    && s.is_tuple
                {
                    let len = s.fields.len();
                    let Some(cv) = self.try_eval_comptime(index, Some(TypeId::USIZE)) else {
                        self.sema.err(
                            self.file,
                            span,
                            "a tuple index must be a comptime-known integer",
                        );
                        return self.void_expr(span);
                    };
                    let Some(i) = self
                        .sema
                        .checked_usize(self.file, index, cv)
                        .and_then(|v| v.as_usize())
                    else {
                        return self.void_expr(span);
                    };
                    if i < len {
                        return self.struct_field_read(b, &s, i, span);
                    }
                    self.sema.err(
                        self.file,
                        span,
                        format!("index {i} outside tuple of length {len}"),
                    );
                    return self.void_expr(span);
                }
                let idx_raw = self.check_expr(index, Some(TypeId::USIZE));
                let mut idx = self.coerce_value(index, idx_raw, TypeId::USIZE);
                // A comptime-known lane index is the constant that addresses
                // the lane as a place.
                if matches!(self.sema.types.get(b.ty), TypeKind::Vector(_))
                    && !matches!(idx.kind, HirExprKind::Int(_))
                    && let Some(k) = self
                        .try_eval_comptime(index, Some(TypeId::USIZE))
                        .and_then(|cv| cv.val.as_int())
                {
                    idx.kind = HirExprKind::Int(k);
                }
                // Zig's `elemVal` reads a lane through a pointer by its address.
                if through_ptr {
                    self.check_lane_index(b.ty, &idx);
                }
                let elem_ty = match self.sema.types.get(b.ty).clone() {
                    TypeKind::Array(a) => a.child,
                    TypeKind::Vector(v) => v.child,
                    TypeKind::Pointer(p) => match self.sema.types.get(p.child) {
                        TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                        _ => p.child,
                    },
                    _ => {
                        if b.ty != TypeId::VOID {
                            let name = self.sema.types.type_name(b.ty);
                            let msg = format!("type `{name}` does not support indexing");
                            self.sema.err(self.file, span, msg);
                        }
                        return self.void_expr(span);
                    }
                };
                // An element of a comptime-only type is comptime-known, as Zig's
                // `elemVal`, which rejects a runtime index.
                if self.sema.comptime_only(elem_ty) {
                    if let Some(cv) = self.try_eval_comptime(expr_id, None) {
                        return self.comptime_to_hir(cv, None, span);
                    }
                    let tn = self.sema.types.type_name(b.ty);
                    let msg = format!(
                        "values of type `{tn}` must be comptime-known, but index value is runtime-known"
                    );
                    self.sema.err(self.file, span, msg);
                    return self.void_expr(span);
                }
                self.elem_hir(b, idx, elem_ty, span)
            }
            ExprKind::Slice {
                base,
                start,
                end,
                sentinel,
            } => self.check_slice(base, start, end, sentinel, span),
            ExprKind::Call {
                callee,
                args,
                lparen,
            } => {
                let inline = self.sema.call_inline.get(&(self.file, expr_id)).copied();
                let pos = CallPos {
                    span,
                    lparen,
                    inline,
                };
                self.check_call(callee, &args, target_ty, pos)
            }
            ExprKind::BuiltinCall { name, args } => {
                self.check_builtin(&name, &args, target_ty, span)
            }
            ExprKind::Init { ty, fields } => self.check_init(ty, &fields, target_ty, span),
            ExprKind::Block { label, stmts } => {
                self.check_block(Label::name_of(&label), &stmts, rl, span)
            }
            ExprKind::If {
                cond,
                capture,
                then_expr,
                else_capture,
                else_expr,
            } => hoist_constant(self.check_if(
                cond,
                capture.as_ref(),
                then_expr,
                else_capture.as_ref(),
                else_expr,
                rl,
                span,
            )),
            ExprKind::While {
                label,
                is_inline,
                cond,
                capture,
                cont,
                body,
                else_capture,
                else_expr,
            } => self.check_while(
                Label::name_of(&label),
                is_inline,
                cond,
                capture.as_ref(),
                cont,
                body,
                else_capture.as_ref(),
                else_expr,
                rl,
                false,
                span,
            ),
            ExprKind::For {
                label,
                is_inline,
                inputs,
                captures,
                body,
                else_expr,
            } => self.check_for(
                Label::name_of(&label),
                is_inline,
                &inputs,
                &captures,
                body,
                else_expr,
                rl,
                false,
                span,
            ),
            ExprKind::Switch {
                label,
                cond,
                prongs,
            } => self.check_switch(Label::name_of(&label), cond, &prongs, rl, span, None),
            ExprKind::Return(val_expr) => self.check_return(val_expr, span),
            ExprKind::Break { label, value } => {
                self.check_break(label.as_deref(), value, false, span)
            }
            ExprKind::Continue { label, value } => {
                self.check_continue(label.as_deref(), value, false, span)
            }
            // Type expressions in value context evaluate at comptime.
            ExprKind::OptionalType(_)
            | ExprKind::PtrType(_)
            | ExprKind::ArrayType { .. }
            | ExprKind::ErrorSet(_)
            | ExprKind::ErrorUnion { .. }
            | ExprKind::InferredErrorUnion(_)
            | ExprKind::FnType(_)
            | ExprKind::AnyFrameType(_)
            | ExprKind::Container { .. } => {
                let env = self.current_comptime_env();
                if let Some(cv) = self
                    .sema
                    .eval_comptime_expr(self.file, self.cid, &env, expr_id, target_ty)
                {
                    self.comptime_to_hir(cv, target_ty, span)
                } else {
                    self.void_expr(span)
                }
            }
            ExprKind::Asm(asm) => self.check_asm(&asm, span),
        }
    }

    fn check_unary(
        &mut self,
        op: UnaryOp,
        operand: ExprId,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        if op == UnaryOp::AddrOf {
            // `&func` is the function's address.
            match self.try_eval_comptime(operand, None) {
                Some(TypedComptime {
                    val: ComptimeVal::FnTemplate(key),
                    ..
                }) => {
                    if let Some(fid) = self.sema.instantiate_concrete(&key, self.site(span)) {
                        let ptr_ty = self.sema.fn_ptr_type(fid);
                        return HirExpr {
                            kind: HirExprKind::FnAddr(fid),
                            ty: ptr_ty,
                            span,
                        };
                    }
                }
                Some(TypedComptime {
                    val: ComptimeVal::ExternFn(eid),
                    ty,
                }) => {
                    return HirExpr {
                        kind: HirExprKind::ExternFnAddr(eid),
                        ty: self.sema.extern_fn_ptr_type(eid, ty),
                        span,
                    };
                }
                _ => {}
            }
            if self.passes_result(operand, &ResultLoc::Ref(None)) {
                return self.check_expr_rl(operand, &ResultLoc::Ref(target_ty));
            }
            let inner_target = self.sema.ref_operand_ty(self.file, operand, target_ty);
            // In Zig, `&rvalue` of a comptime-known non-lvalue (e.g. `&.{ .drain = ... }`,
            // `&[_]u8{1, 2}`) has static lifetime and lives in static constant data.
            if !self.is_place_syntax(operand)
                && let Some(cv) = self.try_eval_comptime(operand, inner_target)
                && !matches!(cv.val, ComptimeVal::RuntimeValue)
            {
                let to = self.sema.ref_value_ty(target_ty, cv.ty).or(inner_target);
                return self.const_data_addr(cv, to, span);
            }
            if let Some(h) = self.check_addr_of_unwrap(operand, span) {
                return h;
            }
            if let Some(h) = self.known_const_addr(operand, span) {
                return h;
            }
            // The address of a part of a `comptime var` is comptime-known.
            if self.stores_into_comptime_var(operand) {
                let slots = self.current_comptime_slots();
                let addr = (self.sema).eval_comptime_addr_of(self.file, self.cid, slots, operand);
                if let Some(cv) = addr {
                    return self.comptime_to_hir(cv, None, span);
                }
            }
            // A comptime-only value has no run-time place.
            if let Some(cv) = self.try_eval_comptime(operand, inner_target)
                && !matches!(cv.val, ComptimeVal::RuntimeValue)
                && self.sema.comptime_only(cv.ty)
            {
                return self.const_data_addr(cv, inner_target, span);
            }
            // A container-level constant is one object, as Zig's `decl_ref`:
            // its places are in the global its comptime address lowers to.
            let decl_root = self.const_decl_place_root(operand);
            let inner = match decl_root {
                Some((root, slot)) if root == operand => self.decl_place_hir(slot, span),
                root => {
                    if let Some((root, slot)) = root {
                        self.decl_places.insert(root, slot);
                    }
                    let inner = self.check_place_expr(operand, inner_target);
                    if let Some((root, _)) = root {
                        self.decl_places.remove(&root);
                    }
                    inner
                }
            };
            // A branch that does not complete yields no place.
            if inner.ty == TypeId::NORETURN {
                return inner;
            }
            // A value that is not a place takes the pointer's child type.
            let inner = match self.sema.ref_value_ty(target_ty, inner.ty) {
                Some(t) if !self.is_place_syntax(operand) => self.coerce_value(operand, inner, t),
                _ => inner,
            };
            let child_ty = inner.ty;
            self.check_vector_lane_place(&inner);
            let ptr_ty = self.place_ptr_ty(&inner, child_ty, false);
            return HirExpr {
                kind: HirExprKind::AddrOf(Box::new(inner)),
                ty: ptr_ty,
                span,
            };
        }
        if matches!(op, UnaryOp::Neg | UnaryOp::NegWrap)
            && let Some(v) = self.sema.int_lit_value(self.file, operand)
            && target_ty.is_none_or(|t| !self.sema.types.is_float(t))
        {
            return match self.sema.neg_int_lit(self.file, span, v, target_ty) {
                Some(cv) => self.comptime_to_hir(cv, None, span),
                None => self.void_expr(span),
            };
        }
        // A comptime-known `comptime_int` negates exactly: its run-time form
        // past i128::MAX is a `u128`.
        if matches!(op, UnaryOp::Neg | UnaryOp::NegWrap)
            && let Some(cv) = self.try_eval_comptime(operand, None)
            && cv.ty == TypeId::COMPTIME_INT
            && let Some(v) = int_value(&self.sema.types, &cv.val, cv.ty)
        {
            let neg = ComptimeVal::from_big(v.neg());
            return self.comptime_to_hir(TypedComptime::new(TypeId::COMPTIME_INT, neg), None, span);
        }
        // The operand has no result type, as AstGen evaluates it.
        let inner = self.check_expr(operand, None);
        let hop = match op {
            UnaryOp::Not => HirUnaryOp::Not,
            UnaryOp::Neg => HirUnaryOp::Neg,
            UnaryOp::NegWrap => HirUnaryOp::NegWrap,
            UnaryOp::BitNot => HirUnaryOp::BitNot,
            UnaryOp::AddrOf => unreachable!(),
        };
        // Fold literal unary negation/not directly so comptime_int/comptime_float
        // literals keep their exact constant value during coercion.
        match (hop, &inner.kind) {
            (
                HirUnaryOp::Neg | HirUnaryOp::NegWrap,
                HirExprKind::Int(_) | HirExprKind::WideInt(_),
            ) => {
                let v = literal_val(&inner.kind)
                    .and_then(|v| int_value(&self.sema.types, &v, inner.ty))
                    .unwrap_or_else(|| BigInt::from_i128(0));
                let wrap = hop == HirUnaryOp::NegWrap;
                let Some(r) = int_of_type(&self.sema.types, &v.neg(), inner.ty, wrap) else {
                    self.sema.int_overflow(self.file, span, inner.ty, &v.neg());
                    return HirExpr {
                        kind: HirExprKind::Int(0),
                        ty: inner.ty,
                        span,
                    };
                };
                return self.comptime_to_hir(TypedComptime::new(inner.ty, r), None, span);
            }
            (HirUnaryOp::Neg | HirUnaryOp::NegWrap, HirExprKind::Float(v)) => {
                return HirExpr {
                    kind: HirExprKind::Float(-*v),
                    ty: inner.ty,
                    span,
                };
            }
            (HirUnaryOp::BitNot, HirExprKind::Int(_) | HirExprKind::WideInt(_)) => {
                let r = literal_val(&inner.kind)
                    .and_then(|v| int_value(&self.sema.types, &v, inner.ty))
                    .and_then(|v| int_of_type(&self.sema.types, &v.not(), inner.ty, true))
                    .unwrap_or(ComptimeVal::Int(0));
                return self.comptime_to_hir(TypedComptime::new(inner.ty, r), None, span);
            }
            (HirUnaryOp::Not, HirExprKind::Bool(b)) => {
                return HirExpr {
                    kind: HirExprKind::Bool(!*b),
                    ty: TypeId::BOOL,
                    span,
                };
            }
            _ => {}
        }
        let is_vector = matches!(self.sema.types.get(inner.ty), TypeKind::Vector(_));
        let rty = if hop == HirUnaryOp::Not && !is_vector {
            TypeId::BOOL
        } else {
            inner.ty
        };
        HirExpr {
            kind: HirExprKind::Unary {
                op: hop,
                operand: Box::new(inner),
            },
            ty: rty,
            span,
        }
    }

    fn binding_to_hir(
        &mut self,
        binding: DeclBinding,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        match binding {
            DeclBinding::Comptime(cv) => self.comptime_to_hir(cv, target_ty, span),
            DeclBinding::Global { id, ty, .. } => HirExpr {
                kind: HirExprKind::Global(id),
                ty,
                span,
            },
            DeclBinding::ExternFn { id, ty } => HirExpr {
                kind: HirExprKind::ExternFnAddr(id),
                ty,
                span,
            },
            DeclBinding::FnTemplate(key) => {
                // If target expects a function pointer, instantiate with zero comptime args.
                if let Some(tt) = target_ty
                    && let TypeKind::Pointer(p) = self.sema.types.get(tt).clone()
                    && matches!(self.sema.types.get(p.child), TypeKind::Fn(_))
                    && let Some(fid) = self.sema.instantiate_concrete(&key, self.site(span))
                {
                    return HirExpr {
                        kind: HirExprKind::FnAddr(fid),
                        ty: tt,
                        span,
                    };
                }
                // Otherwise instantiate directly if non-generic.
                if let Some(fid) = self.sema.instantiate_concrete(&key, self.site(span)) {
                    let pty = self.sema.fn_ptr_type(fid);
                    return HirExpr {
                        kind: HirExprKind::FnAddr(fid),
                        ty: pty,
                        span,
                    };
                }
                self.void_expr(span)
            }
        }
    }

    /// The amount `r` of a saturating shift of `lty`, as Zig's `zirShl`: a
    /// comptime-known amount takes the smallest unsigned type that holds the
    /// bit count, clamped to it, and a run-time amount must be unsigned.
    fn saturating_shift_amount(&mut self, lty: TypeId, r: HirExpr) -> Option<HirExpr> {
        let types = &self.sema.types;
        let Some((_, bits)) = types.int_info(types.scalar_type(lty)) else {
            return Some(r);
        };
        let span = r.span;
        if r.ty == TypeId::COMPTIME_INT {
            let negative = match &r.kind {
                HirExprKind::Int(v) => (*v < 0).then(|| format!("{v}")),
                HirExprKind::WideInt(v) => v.is_neg().then(|| format!("{v}")),
                _ => None,
            };
            if let Some(v) = negative {
                let msg = format!("shift by negative amount `{v}`");
                self.sema.err(self.file, span, msg);
                return None;
            }
            let n = match r.kind {
                HirExprKind::Int(v) => v.min(i128::from(bits)),
                HirExprKind::WideInt(_) => i128::from(bits),
                _ => return Some(r),
            };
            let width = (u16::BITS - bits.leading_zeros()) as u16;
            let ty = self.sema.types.intern_int(false, width);
            let kind = HirExprKind::Int(n);
            return Some(HirExpr { kind, ty, span });
        }
        let scalar = self.sema.types.scalar_type(r.ty);
        if self
            .sema
            .types
            .int_info(scalar)
            .is_some_and(|(signed, _)| signed)
        {
            let name = self.sema.types.type_name(r.ty);
            self.sema
                .err(self.file, span, format!("shift by signed type `{name}`"));
            return None;
        }
        Some(r)
    }

    /// The constant global that holds the aggregate constant `cv` at run
    /// time, for the container-level declaration `decl` of this scope or
    /// for a local: its places are that global's, at comptime too.
    fn const_global_expr(
        &mut self,
        cv: &TypedComptime,
        decl: Option<&str>,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> Option<HirExpr> {
        if !self.sema.types.is_aggregate(cv.ty) || target_ty.is_some_and(|t| t != cv.ty) {
            return None;
        }
        let owner = decl.and_then(|n| self.sema.declaring_container(self.cid, n));
        let slot = match (owner, decl) {
            (Some(owner), Some(name)) => self.sema.decl_const_slot(owner, name, cv)?,
            _ => self.sema.const_slot(cv)?,
        };
        let id = self.sema.const_slot_global(slot, self.file, span);
        Some(HirExpr {
            kind: HirExprKind::Global(id),
            ty: cv.ty,
            span,
        })
    }

    /// The constant global that holds the comptime-known value of the
    /// `const` local `id`: the one for its aggregate value, or its own when
    /// it states an alignment.
    fn local_const_global(
        &mut self,
        id: LocalId,
        cv: &TypedComptime,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> Option<HirExpr> {
        if self.locals[id.0 as usize].align.is_none() {
            return self.const_global_expr(cv, None, target_ty, span);
        }
        if target_ty.is_some_and(|t| t != cv.ty) {
            return None;
        }
        let slot = self.aligned_const_slot(id, cv)?;
        let gid = self.sema.const_slot_global(slot, self.file, span);
        Some(HirExpr {
            kind: HirExprKind::Global(gid),
            ty: cv.ty,
            span,
        })
    }

    /// The constant slot of the `const` local `id` that states an alignment
    /// and holds the comptime-known `cv`, made on first use.
    fn aligned_const_slot(&mut self, id: LocalId, cv: &TypedComptime) -> Option<u32> {
        let align = self.locals[id.0 as usize].align?;
        if let Some(&slot) = self.aligned_const_slots.get(&id.0) {
            return Some(slot);
        }
        if !self.sema.const_representable(cv) {
            return None;
        }
        let slot = self.sema.heap.alloc_const(cv.ty, cv.val.clone());
        self.sema.heap.set_align(slot, align);
        self.aligned_const_slots.insert(id.0, slot);
        Some(slot)
    }

    /// `cv`, a pointer into a constant slot made a pointer into the constant
    /// global that the slot lowers to.
    fn const_ptr_as_global(&mut self, cv: TypedComptime, span: Span) -> TypedComptime {
        let (slot, path, offset, len) = match &cv.val {
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                (*slot, path.clone(), *offset, None)
            }
            ComptimeVal::Slice {
                ptr: ComptimePtr::Slot { slot, path, offset },
                len,
            } => (*slot, path.clone(), *offset, Some(*len)),
            _ => return cv,
        };
        let heap = &self.sema.heap;
        let Some(at) = (heap.is_const(slot))
            .then(|| heap.place_offset(&self.sema.types, slot, &path, offset))
            .flatten()
        else {
            return cv;
        };
        let id = self.sema.const_slot_global(slot, self.file, span);
        let ptr = ComptimePtr::Global { id, offset: at };
        let val = match len {
            Some(len) => ComptimeVal::Slice { ptr, len },
            None => ComptimeVal::Ptr(ptr),
        };
        TypedComptime::new(cv.ty, val)
    }

    /// A `*const T` to the first element of `cv`, the comptime-known sequence
    /// `expr` gives with `elem` its element type, sentinel and length: the
    /// address `expr` has at run time, which pointers taken into it share,
    /// none for a sequence in a comptime variable. With it, the comptime
    /// pointer to the sequence when there is one.
    fn inline_seq_base(
        &mut self,
        expr: ExprId,
        cv: TypedComptime,
        elem: (TypeId, Option<Sentinel>, usize),
        span: Span,
    ) -> (Option<HirExpr>, Option<TypedComptime>) {
        let (ety, sent, len) = elem;
        let addr = if matches!(self.sema.types.get(cv.ty), TypeKind::Pointer(_)) {
            Some(cv.clone())
        } else {
            let slots = self.current_comptime_slots();
            let cp = self.sema.begin_speculation();
            let a = (self.sema).eval_comptime_addr_of(self.file, self.cid, slots, expr);
            let a = a.filter(|_| !self.sema.reported_since(cp));
            self.sema.end_speculation(cp, a.is_some());
            a.filter(|a| !a.val.refs_comptime_var(&self.sema.heap))
        };
        if addr
            .as_ref()
            .is_some_and(|a| a.val.refs_comptime_var(&self.sema.heap))
        {
            return (None, addr);
        }
        let seq = addr.clone();
        let ptr = match addr {
            Some(a) if self.sema.types.is_slice(a.ty) => {
                let mptr = self.sema.types.intern_many_ptr(ety, true, sent);
                let slice = self.comptime_to_hir(a, None, span);
                HirExpr {
                    kind: HirExprKind::SlicePtr(Box::new(slice)),
                    ty: mptr,
                    span,
                }
            }
            Some(a) => self.comptime_to_hir(a, None, span),
            None => self.const_seq_ptr(ety, sent, &cv.val, len, span),
        };
        let base = HirExpr {
            kind: HirExprKind::Cast {
                kind: HirCastKind::PtrToPtr,
                operand: Box::new(ptr),
            },
            ty: self.sema.types.intern_one_ptr(ety, true),
            span,
        };
        (Some(base), seq)
    }

    /// A division builtin or exact shift of two constants, folded.
    fn fold_binary_builtin(
        &mut self,
        name: &str,
        a: &HirExpr,
        b: &HirExpr,
        span: Span,
    ) -> Option<HirExpr> {
        let (x, y) = (literal_val(&a.kind)?, literal_val(&b.kind)?);
        let (x, y) = (TypedComptime::new(a.ty, x), TypedComptime::new(b.ty, y));
        let reports = self.sema.reports;
        let folded = match name {
            "shlExact" | "shrExact" => self.sema.comptime_exact_shift(self.file, span, name, x, y),
            _ => self.sema.comptime_div_builtin(self.file, span, name, x, y),
        };
        match folded {
            Some(cv) => Some(self.comptime_to_hir(cv, None, span)),
            None if self.sema.reports != reports => Some(self.void_expr(span)),
            None => None,
        }
    }

    /// A pointer to the interned read-only object holding the comptime
    /// sequence `val`. A slice of comptime bytes points into the whole
    /// string, sentinel included: the object a pointer to those bytes
    /// serializes to, so both have one address.
    fn const_seq_ptr(
        &mut self,
        elem_ty: TypeId,
        sentinel: Option<Sentinel>,
        val: &ComptimeVal,
        len: usize,
        span: Span,
    ) -> HirExpr {
        let (gid, offset) = match val {
            ComptimeVal::Slice {
                ptr: ptr @ ComptimePtr::Bytes { .. },
                ..
            } if self.sema.size_of(elem_ty) == 1 => {
                let (data, at) = ptr.byte_object().unwrap_or_default();
                let n = data.len();
                let whole = ComptimeVal::Bytes(data);
                let g =
                    (self.sema).intern_const_seq_global(elem_ty, None, &whole, n, self.file, span);
                (g, at as i64)
            }
            _ => (
                self.sema
                    .intern_const_seq_global(elem_ty, sentinel, val, len, self.file, span),
                0,
            ),
        };
        let gty = self.sema.hir_globals[gid.0 as usize].ty;
        let base = HirExpr {
            kind: HirExprKind::AddrOf(Box::new(HirExpr {
                kind: HirExprKind::Global(gid),
                ty: gty,
                span,
            })),
            ty: self.sema.types.intern_one_ptr(gty, true),
            span,
        };
        match offset {
            0 => base,
            byte_offset => {
                let ty = self.sema.types.intern_many_ptr(elem_ty, true, None);
                let kind = HirExprKind::PtrByteOffset {
                    base: Box::new(base),
                    byte_offset,
                };
                HirExpr { kind, ty, span }
            }
        }
    }

    /// The array `elems` of type `ty`, followed by the sentinel `ty` has.
    fn array_init(&mut self, elems: Vec<HirExpr>, ty: TypeId, span: Span) -> HirExpr {
        let sentinel = self.array_sentinel(ty, span);
        HirExpr {
            kind: HirExprKind::ArrayInit { elems, sentinel },
            ty,
            span,
        }
    }

    fn array_sentinel(&mut self, ty: TypeId, span: Span) -> Option<Box<HirExpr>> {
        let TypeKind::Array(a) = self.sema.types.get(ty) else {
            return None;
        };
        Some(Box::new(self.sentinel_hir(a.sentinel?, a.child, span)))
    }

    /// The sentinel `s` as a value of `elem`.
    fn sentinel_hir(&mut self, s: Sentinel, elem: TypeId, span: Span) -> HirExpr {
        let v = TypedComptime::new(elem, self.sema.types.sentinel_val(s).clone());
        self.comptime_to_hir(v, Some(elem), span)
    }

    fn comptime_to_hir(
        &mut self,
        cv: TypedComptime,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        let coerced = if let Some(tt) = target_ty {
            if !self.sema.comptime_only(tt) {
                self.sema.coerce_comptime(self.file, span, cv, tt)
            } else {
                cv
            }
        } else {
            cv
        };
        let ty = coerced.ty;
        if !self.sema.comptime_only(ty) && coerced.val.refs_comptime_var(&self.sema.heap) {
            self.sema.err_with_notes(
                self.file,
                span,
                "runtime value contains reference to comptime var",
                vec![(
                    span,
                    "comptime var pointers are not available at runtime".into(),
                )],
            );
        }
        let coerced = self.const_ptr_as_global(coerced, span);
        match coerced.val {
            ComptimeVal::Void => HirExpr {
                kind: HirExprKind::Void,
                ty: TypeId::VOID,
                span,
            },
            ComptimeVal::Undef => HirExpr {
                kind: HirExprKind::Undef,
                ty,
                span,
            },
            ComptimeVal::Null => HirExpr {
                kind: HirExprKind::Null,
                ty,
                span,
            },
            ComptimeVal::Bool(b) => HirExpr {
                kind: HirExprKind::Bool(b),
                ty: TypeId::BOOL,
                span,
            },
            ComptimeVal::Int(i) | ComptimeVal::Ptr(ComptimePtr::Address(i)) => HirExpr {
                kind: HirExprKind::Int(i),
                ty,
                span,
            },
            ComptimeVal::BigInt(v)
                if (self.sema.types.int_info(self.sema.types.tag_int_ty(ty)))
                    .is_some_and(|(_, bits)| bits > 128) =>
            {
                HirExpr {
                    kind: HirExprKind::WideInt(*v),
                    ty,
                    span,
                }
            }
            // A `comptime_int` above i128::MAX is held at run time as a `u128`.
            ComptimeVal::BigInt(v) if v.fits(false, 128) => HirExpr {
                kind: HirExprKind::Int(v.low_u128() as i128),
                ty: TypeId::U128,
                span,
            },
            ComptimeVal::BigInt(v) if ty == TypeId::COMPTIME_INT => HirExpr {
                kind: HirExprKind::WideInt(*v),
                ty,
                span,
            },
            ComptimeVal::BigInt(v) => {
                let msg = format!("integer value `{v}` does not fit a run-time integer type");
                self.sema.err(self.file, span, msg);
                self.void_expr(span)
            }
            ComptimeVal::Float(f) => self.float_lit(f, ty, span),
            ComptimeVal::Error(e) => HirExpr {
                kind: HirExprKind::ErrorCode(e),
                ty,
                span,
            },
            ComptimeVal::Type(t) => HirExpr {
                kind: HirExprKind::Comptime(ComptimeVal::Type(t)),
                ty: TypeId::TYPE,
                span,
            },
            ComptimeVal::FnTemplate(key) => {
                if let Some(fid) = self.sema.instantiate_concrete(&key, self.site(span)) {
                    HirExpr {
                        kind: HirExprKind::FnAddr(fid),
                        ty,
                        span,
                    }
                } else {
                    self.void_expr(span)
                }
            }
            ComptimeVal::FnConcrete(fid) => HirExpr {
                kind: HirExprKind::FnAddr(fid),
                ty,
                span,
            },
            ComptimeVal::ExternFn(eid) => HirExpr {
                kind: HirExprKind::ExternFnAddr(eid),
                ty,
                span,
            },
            ComptimeVal::Ptr(ComptimePtr::Fn(fid)) => HirExpr {
                kind: HirExprKind::FnAddr(fid),
                ty,
                span,
            },
            ComptimeVal::Ptr(ComptimePtr::ExternFn(eid)) => HirExpr {
                kind: HirExprKind::ExternFnAddr(eid),
                ty,
                span,
            },
            ComptimeVal::Ptr(ptr @ ComptimePtr::Bytes { .. }) => {
                let (bytes, offset) = ptr.byte_object().unwrap_or_default();
                let base = HirExpr {
                    kind: HirExprKind::ConstData {
                        bytes,
                        align: 1,
                        relocs: Vec::new(),
                    },
                    ty,
                    span,
                };
                if offset > 0 {
                    HirExpr {
                        kind: HirExprKind::PtrByteOffset {
                            base: Box::new(base),
                            byte_offset: offset as i64,
                        },
                        ty,
                        span,
                    }
                } else {
                    base
                }
            }
            ComptimeVal::Ptr(ComptimePtr::Global { id, offset }) => {
                let gty = self.sema.hir_globals[id.0 as usize].ty;
                let base = HirExpr {
                    kind: HirExprKind::AddrOf(Box::new(HirExpr {
                        kind: HirExprKind::Global(id),
                        ty: gty,
                        span,
                    })),
                    ty,
                    span,
                };
                if offset != 0 {
                    HirExpr {
                        kind: HirExprKind::PtrByteOffset {
                            base: Box::new(base),
                            byte_offset: offset,
                        },
                        ty,
                        span,
                    }
                } else {
                    base
                }
            }
            ComptimeVal::Ptr(ComptimePtr::Const { val, ty: inner_ty }) => {
                let (bytes, relocs) = self.sema.serialize_value(inner_ty, &val, self.file, span);
                HirExpr {
                    kind: HirExprKind::ConstData {
                        bytes,
                        align: self.sema.align_of(inner_ty).max(1) as usize,
                        relocs,
                    },
                    ty,
                    span,
                }
            }
            ComptimeVal::Ptr(ComptimePtr::Null) => HirExpr {
                kind: HirExprKind::Null,
                ty,
                span,
            },
            ComptimeVal::Slice {
                ptr: ptr @ (ComptimePtr::Global { .. } | ComptimePtr::Address(_)),
                len,
            } if self.sema.types.is_slice(ty) => {
                // A global or numeric address has no elements to copy.
                let TypeKind::Pointer(p) = self.sema.types.get(ty).clone() else {
                    unreachable!()
                };
                let mptr = self
                    .sema
                    .types
                    .intern_many_ptr(p.child, p.is_const, p.sentinel);
                let at = TypedComptime::new(mptr, ptr.into_val());
                let ptr = self.comptime_to_hir(at, None, span);
                let len = HirExpr {
                    kind: HirExprKind::Int(len as i128),
                    ty: TypeId::USIZE,
                    span,
                };
                HirExpr {
                    kind: HirExprKind::SliceInit {
                        ptr: Box::new(ptr),
                        len: Box::new(len),
                    },
                    ty,
                    span,
                }
            }
            ComptimeVal::Slice { ref ptr, len } => {
                if let TypeKind::Pointer(p) = self.sema.types.get(ty).clone()
                    && p.size == PtrSize::Slice
                    && len > 0
                    && self.sema.size_of(p.child) != 0
                {
                    let slice_val = ComptimeVal::Slice {
                        ptr: ptr.clone(),
                        len,
                    };
                    let base = self.const_seq_ptr(p.child, p.sentinel, &slice_val, len, span);
                    let mptr = self
                        .sema
                        .types
                        .intern_many_ptr(p.child, p.is_const, p.sentinel);
                    return HirExpr {
                        kind: HirExprKind::SliceInit {
                            ptr: Box::new(HirExpr {
                                kind: HirExprKind::Cast {
                                    kind: HirCastKind::PtrToPtr,
                                    operand: Box::new(base),
                                },
                                ty: mptr,
                                span,
                            }),
                            len: Box::new(HirExpr {
                                kind: HirExprKind::Int(len as i128),
                                ty: TypeId::USIZE,
                                span,
                            }),
                        },
                        ty,
                        span,
                    };
                }
                let rty = ty;
                let (bytes, relocs) = self.sema.serialize_value(
                    rty,
                    &ComptimeVal::Slice {
                        ptr: ptr.clone(),
                        len,
                    },
                    self.file,
                    span,
                );
                HirExpr {
                    kind: HirExprKind::ConstAggregate {
                        bytes,
                        align: self.sema.align_of(rty).max(1) as usize,
                        relocs,
                    },
                    ty: rty,
                    span,
                }
            }
            other => {
                // Serialize any aggregate / slice / optional / error union / array / vector / struct constant into static data
                let rty = ty;
                if self.sema.size_of(rty) == 0 {
                    return HirExpr {
                        kind: HirExprKind::Void,
                        ty: rty,
                        span,
                    };
                }
                let (bytes, relocs) = self.sema.serialize_value(rty, &other, self.file, span);
                HirExpr {
                    kind: HirExprKind::ConstAggregate {
                        bytes,
                        align: self.sema.align_of(rty).max(1) as usize,
                        relocs,
                    },
                    ty: rty,
                    span,
                }
            }
        }
    }

    fn check_binary(
        &mut self,
        op: BinaryOp,
        lhs_expr: ExprId,
        rhs_expr: ExprId,
        rl: &ResultLoc,
        span: Span,
    ) -> HirExpr {
        let target_ty = rl.ty();
        // `++`, `**` and `||` are comptime operations on comptime-known operands.
        if matches!(
            op,
            BinaryOp::ArrayCat | BinaryOp::ArrayMul | BinaryOp::ErrorMerge
        ) {
            let span_of = |s: &Self, e: ExprId| s.sema.files[s.file.0 as usize].ast.expr(e).span;
            let (lspan, rspan) = (span_of(self, lhs_expr), span_of(self, rhs_expr));
            let known = if op == BinaryOp::ArrayCat {
                match (
                    self.speculate_comptime(lhs_expr),
                    self.speculate_comptime(rhs_expr),
                ) {
                    (Some(l), Some(r)) => Some((l, r)),
                    (l, r) => {
                        return self.check_runtime_cat(&[(lhs_expr, l), (rhs_expr, r)], 1, span);
                    }
                }
            } else if op == BinaryOp::ArrayMul && self.speculate_comptime(lhs_expr).is_none() {
                let n = self.eval_comptime_checked(rhs_expr, Some(TypeId::USIZE), rspan);
                let Some(n) =
                    n.and_then(|n| self.sema.checked_usize(self.file, rhs_expr, n)?.as_usize())
                else {
                    return self.void_expr(span);
                };
                return self.check_runtime_cat(&[(lhs_expr, None)], n as u64, span);
            } else {
                None
            };
            let (Some(lv), Some(rv)) = (match known {
                Some((l, r)) => (Some(l), Some(r)),
                None => (
                    self.eval_comptime_checked(lhs_expr, None, lspan),
                    self.eval_comptime_checked(
                        rhs_expr,
                        (op == BinaryOp::ArrayMul).then_some(TypeId::USIZE),
                        rspan,
                    ),
                ),
            }) else {
                return self.void_expr(span);
            };
            let rv = if op == BinaryOp::ArrayMul {
                let Some(n) = self.sema.checked_usize(self.file, rhs_expr, rv) else {
                    return self.void_expr(span);
                };
                n
            } else {
                rv
            };
            let diags = self.sema.reports;
            return match self.sema.eval_binary_values(self.file, span, op, lv, rv) {
                super::eval::EvalFlow::Value(cv) => self.comptime_to_hir(cv, target_ty, span),
                _ => {
                    if self.sema.reports == diags {
                        let msg = "unable to evaluate comptime expression";
                        self.sema.err_comptime_failed(self.file, span, msg);
                    }
                    self.void_expr(span)
                }
            };
        }

        // Short-circuit comptime `and` / `or` so dead RHS (e.g. `@TypeOf(x) == T and x.field`) is not analyzed
        if op == BinaryOp::And
            && let Some(lv) = self.try_eval_comptime(lhs_expr, Some(TypeId::BOOL))
            && let Some(b) = lv.val.as_bool()
        {
            if !b {
                return HirExpr {
                    kind: HirExprKind::Bool(false),
                    ty: TypeId::BOOL,
                    span,
                };
            }
            let rv = self.check_expr(rhs_expr, Some(TypeId::BOOL));
            return self.coerce_value(rhs_expr, rv, TypeId::BOOL);
        }
        if op == BinaryOp::Or
            && let Some(lv) = self.try_eval_comptime(lhs_expr, Some(TypeId::BOOL))
            && let Some(b) = lv.val.as_bool()
        {
            if b {
                return HirExpr {
                    kind: HirExprKind::Bool(true),
                    ty: TypeId::BOOL,
                    span,
                };
            }
            let rv = self.check_expr(rhs_expr, Some(TypeId::BOOL));
            return self.coerce_value(rhs_expr, rv, TypeId::BOOL);
        }

        // Operands of comptime-only types (`u8 != u16`, `180.0 / math.pi`) have
        // no run-time values: fold them at their own precision before coercing
        // to `target_ty`. A shift of one takes any comptime-known amount.
        let shift = matches!(op, BinaryOp::Shl | BinaryOp::ShlSat | BinaryOp::Shr);
        if !matches!(op, BinaryOp::Orelse | BinaryOp::And | BinaryOp::Or)
            && let (Some(lv), Some(rv)) = (
                self.try_eval_comptime(lhs_expr, None),
                self.try_eval_comptime(rhs_expr, None),
            )
            && self.sema.comptime_only(lv.ty)
            && (self.sema.comptime_only(rv.ty) || shift)
        {
            return match self.sema.eval_binary_values(self.file, span, op, lv, rv) {
                super::eval::EvalFlow::Value(cv) => self.comptime_to_hir(cv, target_ty, span),
                _ => self.void_expr(span),
            };
        }

        // `orelse`: `opt orelse default`
        if op == BinaryOp::Orelse {
            if let Some(taken) = self.unwrap_taken_branch(lhs_expr, None, rhs_expr, rl, span, true)
            {
                return taken;
            }
            let l = self.check_expr(lhs_expr, None);
            // An optional or a C pointer; `null orelse b` is `b`.
            let (inner_ty, c_ptr) = match self.sema.types.get(l.ty) {
                TypeKind::Optional(c) => (*c, false),
                TypeKind::Pointer(p) if p.size == PtrSize::C => (l.ty, true),
                TypeKind::Null => return self.check_expr_rl(rhs_expr, rl),
                _ => {
                    let name = self.sema.types.type_name(l.ty);
                    let msg = format!("expected optional type, found `{name}`");
                    self.sema.err(self.file, span, msg);
                    return self.void_expr(span);
                }
            };
            let tmp = self.alloc_local(String::from("__orelse"), l.ty, false, None, span);
            let held = HirExpr {
                kind: HirExprKind::Local(tmp),
                ty: l.ty,
                span,
            };
            let unwrapped = self.payload_hir(held.clone(), inner_ty, c_ptr, span);
            let unwrapped = self.coerce_payload_result(unwrapped, rl);
            let inner_ty = unwrapped.ty;
            let r = self.check_expr_rl(rhs_expr, rl);
            let r = self.check_branch(rhs_expr, r, rl.ty());
            let discard = *rl == ResultLoc::Discard;
            let res_ty = if discard {
                TypeId::VOID
            } else if r.ty == TypeId::NORETURN {
                inner_ty
            } else {
                let l_at = Some(self.expr_span(lhs_expr));
                let r_at = Some(self.expr_span(rhs_expr));
                self.merge_type(target_ty, span, (inner_ty, l_at), (r.ty, r_at))
            };
            let unwrap = match discard {
                true => self.discard_value(unwrapped),
                false => self.coerce_hir(unwrapped, res_ty),
            };
            let r_coerced = if r.ty == TypeId::NORETURN {
                r
            } else {
                self.coerce_hir(r, res_ty)
            };
            let cond = self.non_null_hir(held, c_ptr, span);
            return HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts: vec![HirStmt::InitLocal {
                        local: tmp,
                        value: Some(l),
                        span,
                    }],
                    result: Some(Box::new(HirExpr {
                        kind: HirExprKind::If {
                            cond: Box::new(cond),
                            then_expr: Box::new(unwrap),
                            else_expr: Some(Box::new(r_coerced)),
                        },
                        ty: res_ty,
                        span,
                    })),
                    ty: res_ty,
                    span,
                }),
                ty: res_ty,
                span,
            };
        }

        // Comparisons & equality: propagate enum/union target type across `==` / `!=`
        let lhs_is_lit = matches!(
            self.sema.files[self.file.0 as usize]
                .ast
                .expr(lhs_expr)
                .kind,
            ExprKind::EnumLiteral(_)
        );
        let rhs_is_lit = matches!(
            self.sema.files[self.file.0 as usize]
                .ast
                .expr(rhs_expr)
                .kind,
            ExprKind::EnumLiteral(_)
        );

        let (l, r) = if lhs_is_lit && !rhs_is_lit {
            let rv = self.check_expr(rhs_expr, None);
            let lt = match self.sema.types.get(rv.ty) {
                TypeKind::Union(u) => u.tag_ty.or(Some(rv.ty)),
                _ => Some(rv.ty),
            };
            let lv = self.check_expr(lhs_expr, lt);
            (lv, rv)
        } else if rhs_is_lit && !lhs_is_lit {
            let lv = self.check_expr(lhs_expr, None);
            let rt = match self.sema.types.get(lv.ty) {
                TypeKind::Union(u) => u.tag_ty.or(Some(lv.ty)),
                TypeKind::ErrorUnion { err, .. } if matches!(op, BinaryOp::Eq | BinaryOp::Ne) => {
                    Some(*err)
                }
                _ => Some(lv.ty),
            };
            let rv = self.check_expr(rhs_expr, rt);
            (lv, rv)
        } else if matches!(op, BinaryOp::Shl | BinaryOp::ShlSat | BinaryOp::Shr) {
            let lv = self.check_expr(lhs_expr, None);
            // The amount of `<<` and `>>` has the result type `Log2Int(@TypeOf(lhs))`.
            let amount_ty = (op != BinaryOp::ShlSat).then(|| self.sema.types.log2_int_type(lv.ty));
            let rv = self.check_expr(rhs_expr, amount_ty.flatten());
            let rv = match amount_ty.flatten() {
                Some(t) => self.coerce_value(rhs_expr, rv, t),
                None => rv,
            };
            (lv, rv)
        } else {
            let lv = self.check_expr(lhs_expr, None);
            // A left operand analysis folded decides `and` and `or` as a
            // comptime-known one does.
            if matches!(op, BinaryOp::And | BinaryOp::Or)
                && let Some(b) = known_bool(&lv)
            {
                let rest = if b == (op == BinaryOp::Or) {
                    HirExpr {
                        kind: HirExprKind::Bool(b),
                        ty: TypeId::BOOL,
                        span,
                    }
                } else {
                    let rv = self.check_expr(rhs_expr, Some(TypeId::BOOL));
                    self.coerce_value(rhs_expr, rv, TypeId::BOOL)
                };
                return after_effects(lv, rest);
            }
            let is_cmp = matches!(
                op,
                BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
            );
            let rhs_target = if matches!(self.sema.types.get(lv.ty), TypeKind::Pointer(_))
                && matches!(op, BinaryOp::Add | BinaryOp::Sub)
            {
                Some(TypeId::USIZE)
            } else if let elem = match self.sema.types.get(lv.ty) {
                TypeKind::Vector(v) => v.child,
                _ => lv.ty,
            } && (self.sema.types.int_info(elem).is_some()
                || self.sema.types.is_float(elem)
                || matches!(elem, TypeId::COMPTIME_INT | TypeId::COMPTIME_FLOAT))
            {
                // Zig gives the operands no result type: they resolve as peers.
                None
            } else if let TypeKind::ErrorUnion { err, .. } = self.sema.types.get(lv.ty)
                && is_cmp
            {
                Some(*err)
            } else if is_cmp {
                // Compared operands resolve as peers: `*T` and `?*T` are `?*T`.
                None
            } else {
                Some(lv.ty)
            };
            let mut rv = self.check_expr(rhs_expr, rhs_target);
            // A comptime-known right operand of `and` and `or` is a constant
            // operand, whose value decides the result in `binary_hir`.
            if matches!(op, BinaryOp::And | BinaryOp::Or)
                && known_bool(&rv).is_none()
                && let Some(b) = self
                    .try_eval_comptime(rhs_expr, Some(TypeId::BOOL))
                    .and_then(|v| v.val.as_bool())
            {
                let kind = HirExprKind::Bool(b);
                let span = rv.span;
                rv = after_effects(
                    rv,
                    HirExpr {
                        kind,
                        ty: TypeId::BOOL,
                        span,
                    },
                );
            }
            (lv, rv)
        };
        self.binary_operation(op, (l, lhs_expr), (r, rhs_expr), span)
    }

    /// `l op r` of the checked operands of `lhs_expr op rhs_expr`, which an
    /// operator and a compound assignment share.
    fn binary_operation(
        &mut self,
        op: BinaryOp,
        (mut l, lhs_expr): (HirExpr, ExprId),
        (mut r, rhs_expr): (HirExpr, ExprId),
        span: Span,
    ) -> HirExpr {
        let vector_like = |s: &Self, t| {
            matches!(
                s.sema.types.get(t),
                TypeKind::Vector(_) | TypeKind::Array(_)
            )
        };
        let optional = |s: &Self, t| matches!(s.sema.types.get(t), TypeKind::Optional(_));
        if !optional(self, l.ty)
            && !optional(self, r.ty)
            && vector_like(self, l.ty) != vector_like(self, r.ty)
        {
            let (lt, rt) = (
                self.sema.types.type_name(l.ty),
                self.sema.types.type_name(r.ty),
            );
            let msg = format!("mixed scalar and vector operands: `{lt}` and `{rt}`");
            let (lnote, rnote) = if vector_like(self, l.ty) {
                ("vector here", "scalar here")
            } else {
                ("scalar here", "vector here")
            };
            let notes = vec![(l.span, lnote.into()), (r.span, rnote.into())];
            self.sema.err_with_notes(self.file, span, &msg, notes);
        }

        // Comparison between tagged union and its tag enum: extract union tag
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            if let TypeKind::Union(u) = self.sema.types.get(l.ty).clone()
                && let Some(tty) = u.tag_ty
            {
                l = HirExpr {
                    kind: HirExprKind::UnionTag(Box::new(l)),
                    ty: tty,
                    span,
                };
            }
            if let TypeKind::Union(u) = self.sema.types.get(r.ty).clone()
                && let Some(tty) = u.tag_ty
            {
                r = HirExpr {
                    kind: HirExprKind::UnionTag(Box::new(r)),
                    ty: tty,
                    span,
                };
            }
        }

        // An error union equals an error when it holds it: its error code, 0
        // for a payload, is the error's.
        let is_eu =
            |s: &Self, t: TypeId| matches!(s.sema.types.get(t), TypeKind::ErrorUnion { .. });
        let is_set = |s: &Self, t: TypeId| {
            matches!(
                s.sema.types.get(t),
                TypeKind::ErrorSet(_) | TypeKind::AnyError
            )
        };
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne)
            && (is_eu(self, l.ty) && is_set(self, r.ty) || is_set(self, l.ty) && is_eu(self, r.ty))
        {
            let code = |e: HirExpr, s: &Self| {
                let e = match s.sema.types.get(e.ty) {
                    TypeKind::ErrorUnion { err, .. } => HirExpr {
                        ty: *err,
                        kind: HirExprKind::ErrorUnionCode(Box::new(e)),
                        span,
                    },
                    _ => e,
                };
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntToInt,
                        operand: Box::new(e),
                    },
                    ty: TypeId::U16,
                    span,
                }
            };
            let (lc, rc) = (code(l, self), code(r, self));
            let hop = if op == BinaryOp::Eq {
                HirBinOp::Eq
            } else {
                HirBinOp::Ne
            };
            return HirExpr {
                kind: HirExprKind::Binary {
                    op: hop,
                    lhs: Box::new(lc),
                    rhs: Box::new(rc),
                },
                ty: TypeId::BOOL,
                span,
            };
        }

        if matches!(
            op,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        ) {
            for (h, expr) in [(&mut l, lhs_expr), (&mut r, rhs_expr)] {
                if self.sema.types.is_float(h.ty)
                    && !matches!(h.kind, HirExprKind::Float(_))
                    && !self.has_effects(expr)
                    && let Some(TypedComptime {
                        val: ComptimeVal::Float(f),
                        ..
                    }) = self.try_eval_comptime(expr, None)
                {
                    *h = self.float_lit(f, h.ty, h.span);
                }
            }
        }
        let l = self.known_int_operand(l, lhs_expr, r.ty);
        let r = self.known_int_operand(r, rhs_expr, l.ty);
        // Optional == null or null == Optional
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            let l_null = l.ty == TypeId::NULL || self.is_null_literal(lhs_expr);
            let r_null = r.ty == TypeId::NULL || self.is_null_literal(rhs_expr);
            if matches!(self.sema.types.get(l.ty), TypeKind::Optional(_)) && r_null {
                let is_some = HirExpr {
                    kind: HirExprKind::OptionalIsSome(Box::new(l)),
                    ty: TypeId::BOOL,
                    span,
                };
                return if op == BinaryOp::Eq {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: HirUnaryOp::Not,
                            operand: Box::new(is_some),
                        },
                        ty: TypeId::BOOL,
                        span,
                    }
                } else {
                    is_some
                };
            }
            if l_null && matches!(self.sema.types.get(r.ty), TypeKind::Optional(_)) {
                let is_some = HirExpr {
                    kind: HirExprKind::OptionalIsSome(Box::new(r)),
                    ty: TypeId::BOOL,
                    span,
                };
                return if op == BinaryOp::Eq {
                    HirExpr {
                        kind: HirExprKind::Unary {
                            op: HirUnaryOp::Not,
                            operand: Box::new(is_some),
                        },
                        ty: TypeId::BOOL,
                        span,
                    }
                } else {
                    is_some
                };
            }
            // Numeric comparisons use the integer range or the known float
            // operand before resolving a common type.
            let number = |ty| self.sema.types.is_int(ty) || self.sema.types.is_float(ty);
            if number(l.ty) && number(r.ty) {
                return self.binary_hir(op, l, r, Some((lhs_expr, rhs_expr)), span);
            }
            let (l_at, r_at) = (self.expr_span(lhs_expr), self.expr_span(rhs_expr));
            let pty = self.peer(span, (l.ty, Some(l_at)), (r.ty, Some(r_at)));
            if !self.sema.types.equality_comparable(pty) {
                let sym = if op == BinaryOp::Eq { "==" } else { "!=" };
                let name = self.sema.types.type_name(pty);
                let msg = format!("operator {sym} not allowed for type `{name}`");
                self.sema.err(self.file, span, msg);
                return HirExpr {
                    kind: HirExprKind::Bool(false),
                    ty: TypeId::BOOL,
                    span,
                };
            }
        }

        if matches!(op, BinaryOp::Add | BinaryOp::Sub)
            && self.sema.is_non_slice_ptr(l.ty)
            && !self.sema.is_non_slice_ptr(r.ty)
        {
            let r = self.coerce_value(rhs_expr, r, TypeId::USIZE);
            return self.binary_hir(op, l, r, Some((lhs_expr, rhs_expr)), span);
        }
        self.binary_hir(op, l, r, Some((lhs_expr, rhs_expr)), span)
    }

    /// `e` is the literal `null`, which no declaration may shadow.
    fn is_null_literal(&self, e: ExprId) -> bool {
        self.sema.is_bare_ident(self.file, e, "null")
    }

    /// Element `index` of `base`, of type `elem`, whose layout is resolved
    /// as Zig's `elemPtr` and `elemVal` resolve it to address the element.
    fn elem_hir(&mut self, base: HirExpr, index: HirExpr, elem: TypeId, span: Span) -> HirExpr {
        self.sema.ensure_type_laid_out(elem);
        HirExpr {
            kind: HirExprKind::Index {
                base: Box::new(base),
                index: Box::new(index),
            },
            ty: elem,
            span,
        }
    }

    /// The pointer `n` elements past `ptr`, or before it with `op` a
    /// subtraction: the elements' layout is resolved, as Zig's
    /// `analyzeArithmetic` resolves it to size them.
    fn ptr_offset(&mut self, op: HirBinOp, ptr: HirExpr, n: HirExpr, span: Span) -> HirExpr {
        self.sema.ensure_pointee_layout(ptr.ty);
        let index = self
            .const_value(&n)
            .and_then(|v| u64::try_from(v.as_int()?).ok());
        let ty = self.sema.types.offset_ptr(ptr.ty, index);
        let n = self.coerce_hir(n, TypeId::USIZE);
        HirExpr {
            kind: HirExprKind::Binary {
                op,
                lhs: Box::new(ptr),
                rhs: Box::new(n),
            },
            ty,
            span,
        }
    }

    /// The run-time `l op r` of two checked operands: pointer arithmetic,
    /// shifts, folded comparisons, or the operation in their peer type.
    fn binary_hir(
        &mut self,
        op: BinaryOp,
        l: HirExpr,
        r: HirExpr,
        src: Option<(ExprId, ExprId)>,
        span: Span,
    ) -> HirExpr {
        let hop = match op {
            BinaryOp::Add => HirBinOp::Add,
            BinaryOp::AddWrap => HirBinOp::AddWrap,
            BinaryOp::AddSat => HirBinOp::AddSat,
            BinaryOp::Sub => HirBinOp::Sub,
            BinaryOp::SubWrap => HirBinOp::SubWrap,
            BinaryOp::SubSat => HirBinOp::SubSat,
            BinaryOp::Mul => HirBinOp::Mul,
            BinaryOp::MulWrap => HirBinOp::MulWrap,
            BinaryOp::MulSat => HirBinOp::MulSat,
            BinaryOp::Div => HirBinOp::Div,
            BinaryOp::Rem => HirBinOp::Rem,
            BinaryOp::BitAnd => HirBinOp::BitAnd,
            BinaryOp::BitOr => HirBinOp::BitOr,
            BinaryOp::BitXor => HirBinOp::BitXor,
            BinaryOp::Shl => HirBinOp::Shl,
            BinaryOp::ShlSat => HirBinOp::ShlSat,
            BinaryOp::Shr => HirBinOp::Shr,
            BinaryOp::Eq => HirBinOp::Eq,
            BinaryOp::Ne => HirBinOp::Ne,
            BinaryOp::Lt => HirBinOp::Lt,
            BinaryOp::Le => HirBinOp::Le,
            BinaryOp::Gt => HirBinOp::Gt,
            BinaryOp::Ge => HirBinOp::Ge,
            BinaryOp::And => HirBinOp::LogAnd,
            BinaryOp::Or => HirBinOp::LogOr,
            _ => HirBinOp::Add,
        };

        if hop == HirBinOp::Sub
            && self.sema.is_non_slice_ptr(l.ty)
            && self.sema.is_non_slice_ptr(r.ty)
        {
            return self.ptr_diff(l, r, span);
        }
        if matches!(hop, HirBinOp::Add | HirBinOp::Sub)
            && matches!(self.sema.types.get(l.ty), TypeKind::Pointer(_))
        {
            return self.ptr_offset(hop, l, r, span);
        }

        if matches!(hop, HirBinOp::Shl | HirBinOp::ShlSat | HirBinOp::Shr) {
            if l.ty == TypeId::COMPTIME_INT {
                let msg = "LHS of shift must be a fixed-width integer type, or RHS must be comptime-known";
                self.sema.err(self.file, span, msg);
                return self.void_expr(span);
            }
            let lty = l.ty;
            let r = match hop {
                HirBinOp::ShlSat => match self.saturating_shift_amount(lty, r) {
                    Some(r) => r,
                    None => return self.void_expr(span),
                },
                _ => r,
            };
            return HirExpr {
                kind: HirExprKind::Binary {
                    op: hop,
                    lhs: Box::new(l),
                    rhs: Box::new(r),
                },
                ty: lty,
                span,
            };
        }

        if let Some(known) = self.cmp_constants(hop, &l, &r) {
            return HirExpr {
                kind: HirExprKind::Bool(known),
                ty: TypeId::BOOL,
                span,
            };
        }
        if let Some(known) = self.cmp_out_of_range(hop, &l, &r) {
            return HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts: vec![HirStmt::Expr(l), HirStmt::Expr(r)],
                    result: Some(Box::new(HirExpr {
                        kind: HirExprKind::Bool(known),
                        ty: TypeId::BOOL,
                        span,
                    })),
                    ty: TypeId::BOOL,
                    span,
                }),
                ty: TypeId::BOOL,
                span,
            };
        }

        let cmp = matches!(
            hop,
            HirBinOp::Eq | HirBinOp::Ne | HirBinOp::Lt | HirBinOp::Le | HirBinOp::Gt | HirBinOp::Ge
        );
        let (l, r) = if cmp {
            let lt = l.ty;
            (
                self.float_cmp_integer(l, r.ty),
                self.float_cmp_integer(r, lt),
            )
        } else {
            (l, r)
        };
        let pty = match cmp.then(|| self.sema.int_cmp_type(l.ty, r.ty)).flatten() {
            Some(t) => t,
            None => self.peer(span, (l.ty, Some(l.span)), (r.ty, Some(r.span))),
        };
        let l = self.coerce(src.map(|(a, _)| a), l, pty);
        let r = self.coerce(src.map(|(_, b)| b), r, pty);

        let res_ty = if matches!(
            hop,
            HirBinOp::Eq | HirBinOp::Ne | HirBinOp::Lt | HirBinOp::Le | HirBinOp::Gt | HirBinOp::Ge
        ) {
            if let TypeKind::Vector(v) = self.sema.types.get(pty).clone() {
                self.sema.types.intern_vector(v.len, TypeId::BOOL)
            } else {
                TypeId::BOOL
            }
        } else if matches!(hop, HirBinOp::LogAnd | HirBinOp::LogOr) {
            TypeId::BOOL
        } else {
            pty
        };
        // A comptime-known RHS that decides `and` or `or` makes the result
        // comptime-known, as Zig's `zirBoolBr` does.
        let decided = match hop {
            HirBinOp::LogAnd if known_bool(&r) == Some(false) => Some(false),
            HirBinOp::LogOr if known_bool(&r) == Some(true) => Some(true),
            HirBinOp::Eq | HirBinOp::Ne
                if matches!(self.sema.types.get(pty), TypeKind::Enum(_))
                    && one_possible_value(&self.sema.types, pty).is_some() =>
            {
                Some(matches!(hop, HirBinOp::Eq))
            }
            _ => None,
        };
        let e = HirExpr {
            kind: HirExprKind::Binary {
                op: hop,
                lhs: Box::new(l),
                rhs: Box::new(r),
            },
            ty: res_ty,
            span,
        };
        match decided {
            Some(b) => {
                let kind = HirExprKind::Bool(b);
                after_effects(
                    e,
                    HirExpr {
                        kind,
                        ty: TypeId::BOOL,
                        span,
                    },
                )
            }
            None => e,
        }
    }

    /// `l - r` of two pointers: the elements between them, as a `usize`.
    fn ptr_diff(&mut self, l: HirExpr, r: HirExpr, span: Span) -> HirExpr {
        let Some(size) = self.sema.ptr_diff_elem_size(self.file, span, l.ty, r.ty) else {
            return self.void_expr(span);
        };
        let usize_of = |e: HirExpr| HirExpr {
            kind: HirExprKind::Cast {
                kind: HirCastKind::PtrToInt,
                operand: Box::new(e),
            },
            ty: TypeId::USIZE,
            span,
        };
        let bin = |op, lhs, rhs| HirExpr {
            kind: HirExprKind::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            ty: TypeId::USIZE,
            span,
        };
        let bytes = bin(HirBinOp::SubWrap, usize_of(l), usize_of(r));
        if size == 1 {
            return bytes;
        }
        let n = HirExpr {
            kind: HirExprKind::Int(i128::from(size)),
            ty: TypeId::USIZE,
            span,
        };
        bin(HirBinOp::Div, bytes, n)
    }

    /// `@errorCast`: error codes are global, so the operand keeps its bits
    /// under the result type, and an error becomes an error union's error.
    fn check_error_cast(&mut self, arg: ExprId, dst: Option<TypeId>, span: Span) -> HirExpr {
        let v = self.check_expr(arg, None);
        let Some(dst) = dst else {
            self.sema
                .err(self.file, span, "@errorCast must have a known result type");
            return v;
        };
        let Some((src_set, dst_set)) = self.sema.error_cast_sets(self.file, span, v.ty, dst) else {
            return v;
        };
        // The safe modes check the error against the destination set, as
        // Zig's `zirErrorCast`; an operand whose set lies within it passes.
        let members = |s: &mut Self, t| match s.sema.types.get(t) {
            TypeKind::AnyError => None,
            _ if s.sema.collecting(t) => None,
            _ => s.sema.error_set_members(t),
        };
        let (dst_names, src_names) = (members(self, dst_set), members(self, src_set));
        let within =
            |names: &[String]| src_names.is_some_and(|s| s.iter().all(|n| names.contains(n)));
        let codes = dst_names.filter(|names| !within(names));
        let (code, v) = match codes {
            Some(_) => self.error_code_local(v, span),
            None => (None, v),
        };
        let kind = match self.sema.types.get(v.ty) {
            TypeKind::ErrorUnion { .. } => v.kind,
            _ if matches!(self.sema.types.get(dst), TypeKind::ErrorUnion { .. }) => {
                HirExprKind::ErrorUnionErr(Box::new(v))
            }
            _ => v.kind,
        };
        let result = HirExpr {
            kind,
            ty: dst,
            span,
        };
        let allow_none = matches!(self.sema.types.get(dst), TypeKind::ErrorUnion { .. });
        let codes = codes.map(|names| names.iter().map(|n| self.sema.intern_error(n)).collect());
        match code {
            Some(code) => self.checked_error_code(Some(code), allow_none, codes, result),
            None => result,
        }
    }

    /// `v`, an error set's or error union's value, held in a local: the
    /// local's initialization and error code, and the local.
    fn error_code_local(
        &mut self,
        v: HirExpr,
        span: Span,
    ) -> (Option<(HirStmt, HirExpr)>, HirExpr) {
        let tmp = self.alloc_local(String::from("__ecode"), v.ty, false, None, span);
        let local = HirExpr {
            kind: HirExprKind::Local(tmp),
            ty: v.ty,
            span,
        };
        let code = match self.sema.types.get(v.ty) {
            TypeKind::ErrorUnion { err, .. } => HirExpr {
                kind: HirExprKind::ErrorUnionCode(Box::new(local.clone())),
                ty: *err,
                span,
            },
            _ => local.clone(),
        };
        let init = HirStmt::InitLocal {
            local: tmp,
            value: Some(v),
            span,
        };
        (Some((init, code)), local)
    }

    /// `result` after the safe modes' check of an error code: no error when
    /// `allow_none`, and `codes`, or else any error of the program.
    fn checked_error_code(
        &mut self,
        code: Option<(HirStmt, HirExpr)>,
        allow_none: bool,
        codes: Option<Vec<u16>>,
        result: HirExpr,
    ) -> HirExpr {
        let Some((init, code)) = code else {
            return result;
        };
        let (span, ty) = (result.span, result.ty);
        let flag = |b: bool| HirExpr {
            kind: HirExprKind::Bool(b),
            ty: TypeId::BOOL,
            span,
        };
        let mut args = vec![code, flag(allow_none), flag(codes.is_none())];
        args.extend(codes.unwrap_or_default().into_iter().map(|c| HirExpr {
            kind: HirExprKind::Int(i128::from(c)),
            ty: TypeId::U16,
            span,
        }));
        let check = HirExpr {
            kind: HirExprKind::Builtin {
                op: HirBuiltinOp::CheckErrorCode,
                args,
            },
            ty: TypeId::VOID,
            span,
        };
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![init, HirStmt::Expr(check)],
                result: Some(Box::new(result)),
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    /// Two integer constants compare at comptime.
    fn cmp_constants(&self, op: HirBinOp, l: &HirExpr, r: &HirExpr) -> Option<bool> {
        let (HirExprKind::Int(a), HirExprKind::Int(b)) = (&l.kind, &r.kind) else {
            return None;
        };
        let types = &self.sema.types;
        let ord = int_key(types, *a, l.ty).cmp(&int_key(types, *b, r.ty));
        Some(match op {
            HirBinOp::Eq => ord.is_eq(),
            HirBinOp::Ne => ord.is_ne(),
            HirBinOp::Lt => ord.is_lt(),
            HirBinOp::Le => ord.is_le(),
            HirBinOp::Gt => ord.is_gt(),
            HirBinOp::Ge => ord.is_ge(),
            _ => return None,
        })
    }

    /// A known float compared with an integer is converted exactly. The
    /// integer never has to fit in the significand of the float.
    fn float_cmp_integer(&mut self, e: HirExpr, other: TypeId) -> HirExpr {
        if let HirExprKind::Float(f) = e.kind
            && self.sema.types.int_info(other).is_some()
            && let Some(v) = self.sema.int_from_float(self.file, e.span, f, other, true)
        {
            return self.comptime_to_hir(TypedComptime::new(other, v), None, e.span);
        }
        e
    }

    /// A comparison whose result is fixed for all values of one operand.
    fn cmp_out_of_range(&self, op: HirBinOp, l: &HirExpr, r: &HirExpr) -> Option<bool> {
        let (c, c_ty, other_ty, c_left) = match (literal_val(&l.kind), literal_val(&r.kind)) {
            (Some(c), None) => (c, l.ty, r.ty, true),
            (None, Some(c)) => (c, r.ty, l.ty, false),
            _ => return None,
        };
        let types = &self.sema.types;
        let holds: fn(Ordering) -> bool = match op {
            HirBinOp::Eq => |o| o.is_eq(),
            HirBinOp::Ne => |o| o.is_ne(),
            HirBinOp::Lt => |o| o.is_lt(),
            HirBinOp::Le => |o| o.is_le(),
            HirBinOp::Gt => |o| o.is_gt(),
            HirBinOp::Ge => |o| o.is_ge(),
            _ => return None,
        };
        let other = if c_left { r } else { l };
        if matches!(op, HirBinOp::Eq | HirBinOp::Ne)
            && let HirExprKind::UnionTag(base) = &other.kind
            && let TypeKind::Union(u) = types.get(base.ty)
            && u.tag_ty == Some(c_ty)
            && let Some(i) = u.field_with_tag(types, &c)
            && no_possible_value(types, u.fields[i].ty)
        {
            return Some(op == HirBinOp::Ne);
        }
        known_number_comparison(
            types,
            &TypedComptime::new(c_ty, c),
            c_left,
            other_ty,
            op == HirBinOp::Ne,
            holds,
        )
    }

    /// Reports the operand `e` of `try` or `catch`, which is not an error
    /// union, unless its analysis reported an error since `diags`.
    fn expect_error_union(&mut self, e: &HirExpr, diags: usize) {
        if e.ty != TypeId::NORETURN && self.sema.reports == diags {
            let msg = format!(
                "expected error union type, found `{}`",
                self.sema.types.type_name(e.ty)
            );
            self.sema.err(self.file, e.span, msg);
        }
    }

    /// `try inner`. The operand has no result type, but in `try .f(...)` the
    /// decl literal `.f` is looked up in the result type, as in Zig.
    fn check_try(&mut self, inner_expr: ExprId, target_ty: Option<TypeId>, span: Span) -> HirExpr {
        let decl_call = match &self.sema.files[self.file.0 as usize]
            .ast
            .expr(inner_expr)
            .kind
        {
            &ExprKind::Call {
                callee,
                ref args,
                lparen,
            } => Some((callee, args.clone(), lparen)),
            _ => None,
        };
        let diags = self.sema.reports;
        let decl_call = decl_call.and_then(|(c, args, lparen)| {
            Some((self.decl_literal_fn(c, target_ty)?, args, lparen))
        });
        // A comptime-known operand decides the branch by its value, which
        // leaves its inferred error set unresolved, as in Zig.
        let known = match decl_call {
            Some(_) => None,
            None => self.try_eval_comptime(inner_expr, None),
        };
        let known_err = match known.map(|cv| (self.sema.types.get(cv.ty).clone(), cv.val)) {
            Some((TypeKind::ErrorUnion { payload, .. }, ComptimeVal::ErrorUnion(Ok(v)))) => {
                return self.comptime_to_hir(TypedComptime::new(payload, *v), None, span);
            }
            Some((TypeKind::ErrorUnion { .. }, _)) => true,
            _ => false,
        };
        let inner = match decl_call {
            Some((key, args, lparen)) => {
                let pos = CallPos {
                    span,
                    lparen,
                    inline: None,
                };
                self.call_fn_template(&key, None, &args, None, pos)
            }
            None => self.check_expr(inner_expr, None),
        };
        if !matches!(self.sema.types.get(inner.ty), TypeKind::ErrorUnion { .. }) {
            self.expect_error_union(&inner, diags);
            return inner;
        }
        let (stmts, ok_val) = self.try_unwrap(inner, span, known_err);
        let ty = ok_val.ty;
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(ok_val)),
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    /// The operand of an unwrap that Zig evaluates by reference under `&`:
    /// a place, or a `try`, `catch` or `orelse` of one, recursively.
    fn unwrap_ref_operand(&self, e: ExprId) -> Option<UnwrapRef> {
        let ast = &self.sema.files[self.file.0 as usize].ast;
        let is_ref = |e: ExprId| {
            matches!(
                ast.expr(e).kind,
                ExprKind::Ident(_)
                    | ExprKind::Deref(_)
                    | ExprKind::Field { .. }
                    | ExprKind::Index { .. }
                    | ExprKind::UnwrapOptional(_)
            ) || self.unwrap_ref_operand(e).is_some()
        };
        match ast.expr(e).kind.clone() {
            ExprKind::Try(place) if is_ref(place) => Some((place, None)),
            ExprKind::Catch { lhs, capture, rhs } if is_ref(lhs) => {
                Some((lhs, Some((capture.map(|c| c.name), rhs))))
            }
            ExprKind::Binary {
                op: BinaryOp::Orelse,
                lhs,
                rhs,
            } if is_ref(lhs) => Some((lhs, Some((None, rhs)))),
            _ => None,
        }
    }

    /// `&(try place)`, `&(place catch rhs)` or `&(place orelse rhs)`, `place`
    /// a place or another of these, or `None` when `operand` is none of them.
    /// The address of the comptime-known `cv` in constant data, as the type
    /// `inner_target` when the result type gives the pointee one.
    fn const_data_addr(
        &mut self,
        cv: TypedComptime,
        inner_target: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        let child_ty = inner_target.unwrap_or(cv.ty);
        let cv = self.sema.coerce_comptime(self.file, span, cv, child_ty);
        let (bytes, relocs) = (self.sema).serialize_value(child_ty, &cv.val, self.file, span);
        let align = self.sema.align_of(child_ty).max(1) as usize;
        HirExpr {
            kind: HirExprKind::ConstData {
                bytes,
                align,
                relocs,
            },
            ty: self.sema.types.intern_one_ptr(child_ty, true),
            span,
        }
    }

    fn check_addr_of_unwrap(&mut self, operand: ExprId, span: Span) -> Option<HirExpr> {
        match self.unwrap_ref_operand(operand)? {
            (place, None) => self.check_addr_of_try_place(place, span),
            (place, Some((cap, rhs))) => {
                self.check_addr_of_unwrap_place(place, cap.as_deref(), rhs, span)
            }
        }
    }

    /// The place an unwrap under `&` reads: `place_expr` itself, or what the
    /// pointer of a nested unwrap points to.
    fn check_unwrap_place(&mut self, place_expr: ExprId, span: Span) -> HirExpr {
        let Some(ptr) = self.check_addr_of_unwrap(place_expr, span) else {
            return self.check_expr(place_expr, None);
        };
        let ty = match self.sema.types.get(ptr.ty) {
            TypeKind::Pointer(p) => p.child,
            _ => return ptr,
        };
        HirExpr {
            kind: HirExprKind::Deref(Box::new(ptr)),
            ty,
            span,
        }
    }

    /// `&(place catch |capture| rhs)` or `&(place orelse rhs)`: a pointer into
    /// the payload at `place` while it holds one, else to the handler's value,
    /// as Zig takes the operand of `catch` and `orelse` by reference under `&`.
    fn check_addr_of_unwrap_place(
        &mut self,
        place_expr: ExprId,
        capture: Option<&str>,
        rhs_expr: ExprId,
        span: Span,
    ) -> Option<HirExpr> {
        // A comptime-known operand takes one branch, which `check_catch` and
        // the `orelse` check analyze alone.
        if self.try_eval_comptime(place_expr, None).is_some() {
            return None;
        }
        let place = self.check_unwrap_place(place_expr, span);
        let (payload_ty, is_eu, err_ty) = match self.sema.types.get(place.ty) {
            TypeKind::ErrorUnion { err, payload } => (*payload, true, *err),
            TypeKind::Optional(c) => (*c, false, TypeId::ANYERROR),
            _ => return None,
        };
        let holder_ty = place.ty;
        let ptr_ty = self.place_ptr_ty(&place, holder_ty, false);
        let tmp = self.alloc_local(String::from("__unwrap"), ptr_ty, false, None, span);
        let held = HirExpr {
            kind: HirExprKind::Deref(Box::new(HirExpr {
                kind: HirExprKind::Local(tmp),
                ty: ptr_ty,
                span,
            })),
            ty: holder_ty,
            span,
        };
        let mut stmts = vec![HirStmt::InitLocal {
            local: tmp,
            value: Some(HirExpr {
                kind: HirExprKind::AddrOf(Box::new(place)),
                ty: ptr_ty,
                span,
            }),
            span,
        }];
        let (cond, payload) = if is_eu {
            let err = self.alloc_local(
                capture.unwrap_or("__unwrap_err").into(),
                err_ty,
                false,
                None,
                span,
            );
            stmts.push(HirStmt::InitLocal {
                local: err,
                value: Some(HirExpr {
                    kind: HirExprKind::ErrorUnionCode(Box::new(held.clone())),
                    ty: err_ty,
                    span,
                }),
                span,
            });
            self.scopes.push(Scope::new());
            if let Some(name) = capture {
                let entry = LocalEntry::Runtime {
                    id: err,
                    ty: err_ty,
                    comptime_val: None,
                };
                self.bind_local(String::from(name), entry);
            }
            let code = HirExpr {
                kind: HirExprKind::Cast {
                    kind: HirCastKind::IntToInt,
                    operand: Box::new(HirExpr {
                        kind: HirExprKind::Local(err),
                        ty: err_ty,
                        span,
                    }),
                },
                ty: TypeId::U16,
                span,
            };
            let zero = HirExpr {
                kind: HirExprKind::Int(0),
                ty: TypeId::U16,
                span,
            };
            let cond = HirExpr {
                kind: HirExprKind::Binary {
                    op: HirBinOp::Eq,
                    lhs: Box::new(code),
                    rhs: Box::new(zero),
                },
                ty: TypeId::BOOL,
                span,
            };
            let payload = HirExpr {
                kind: HirExprKind::ErrorUnionPayload(Box::new(held)),
                ty: payload_ty,
                span,
            };
            (cond, payload)
        } else {
            self.scopes.push(Scope::new());
            let cond = self.non_null_hir(held.clone(), false, span);
            (cond, self.payload_hir(held, payload_ty, false, span))
        };
        let handler = self.check_expr(rhs_expr, None);
        self.scopes.pop();
        let then_ty = self.place_ptr_ty(&payload, payload_ty, false);
        let then_ptr = HirExpr {
            kind: HirExprKind::AddrOf(Box::new(payload)),
            ty: then_ty,
            span,
        };
        let (else_ptr, res_ty) = if handler.ty == TypeId::NORETURN {
            (handler, then_ty)
        } else {
            let hty = match self.sema.comptime_only(handler.ty) {
                true => payload_ty,
                false => handler.ty,
            };
            let handler = self.coerce_hir(handler, hty);
            let else_ty = self.place_ptr_ty(&handler, hty, true);
            let then_at = Some(self.expr_span(place_expr));
            let else_at = Some(self.expr_span(rhs_expr));
            let res_ty = self.peer(span, (then_ty, then_at), (else_ty, else_at));
            let else_ptr = HirExpr {
                kind: HirExprKind::AddrOf(Box::new(handler)),
                ty: else_ty,
                span,
            };
            (self.coerce_hir(else_ptr, res_ty), res_ty)
        };
        let then_ptr = self.coerce_hir(then_ptr, res_ty);
        let result = HirExpr {
            kind: HirExprKind::If {
                cond: Box::new(cond),
                then_expr: Box::new(then_ptr),
                else_expr: Some(Box::new(else_ptr)),
            },
            ty: res_ty,
            span,
        };
        Some(HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(result)),
                ty: res_ty,
                span,
            }),
            ty: res_ty,
            span,
        })
    }

    /// `&(try place)`: the address of the payload of the error union at `place`,
    /// which the check reads through a pointer rather than a copy.
    fn check_addr_of_try_place(&mut self, place_expr: ExprId, span: Span) -> Option<HirExpr> {
        let place = self.check_unwrap_place(place_expr, span);
        if !matches!(self.sema.types.get(place.ty), TypeKind::ErrorUnion { .. }) {
            return None;
        }
        let ptr_ty = self.place_ptr_ty(&place, place.ty, false);
        let ptr = HirExpr {
            kind: HirExprKind::AddrOf(Box::new(place)),
            ty: ptr_ty,
            span,
        };
        let (stmts, ok_val) = self.try_unwrap(ptr, span, false);
        let addr_ty = self.place_ptr_ty(&ok_val, ok_val.ty, false);
        let addr = HirExpr {
            kind: HirExprKind::AddrOf(Box::new(ok_val)),
            ty: addr_ty,
            span,
        };
        Some(HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(addr)),
                ty: addr_ty,
                span,
            }),
            ty: addr_ty,
            span,
        })
    }

    /// The statements of `try` that return the error of the error union `held`
    /// holds, or of the one it points to, and the payload they leave;
    /// `known_err` when `held` is known to hold an error.
    fn try_unwrap(
        &mut self,
        held: HirExpr,
        span: Span,
        known_err: bool,
    ) -> (Vec<HirStmt>, HirExpr) {
        let by_ptr = match self.sema.types.get(held.ty) {
            TypeKind::Pointer(p) => Some(p.child),
            _ => None,
        };
        let eu_ty = by_ptr.unwrap_or(held.ty);
        self.sema.note_error_flow(eu_ty, self.ret_ty);
        let (payload_ty, err_ty) = match self.sema.types.get(eu_ty).clone() {
            TypeKind::ErrorUnion { payload, err } => (payload, err),
            _ => (TypeId::VOID, TypeId::ANYERROR),
        };
        let inner = held;
        let tmp = self.alloc_local(String::from("__try"), inner.ty, false, None, span);
        let holder = |s: &Self| {
            let local = HirExpr {
                kind: HirExprKind::Local(tmp),
                ty: s.locals[tmp.0 as usize].ty,
                span,
            };
            if by_ptr.is_some() {
                HirExpr {
                    kind: HirExprKind::Deref(Box::new(local)),
                    ty: eu_ty,
                    span,
                }
            } else {
                local
            }
        };
        let err_code = self.alloc_local(
            String::from("__try_err"),
            TypeId::ANYERROR,
            false,
            None,
            span,
        );

        let init = HirStmt::InitLocal {
            local: tmp,
            value: Some(inner),
            span,
        };
        // With no error possible the error path, and the errdefers it runs,
        // are not analyzed.
        if !known_err && self.sema.error_set_empty(err_ty) {
            let ok_val = HirExpr {
                kind: HirExprKind::ErrorUnionPayload(Box::new(holder(self))),
                ty: payload_ty,
                span,
            };
            return (vec![init], ok_val);
        }
        let mut stmts = vec![
            init,
            HirStmt::InitLocal {
                local: err_code,
                value: Some(HirExpr {
                    kind: HirExprKind::ErrorUnionCode(Box::new(holder(self))),
                    ty: TypeId::ANYERROR,
                    span,
                }),
                span,
            },
        ];

        // On error: run defers & errdefers in exact LIFO order, then return ErrorUnionErr(err_code)
        let mut err_stmts = Vec::new();
        self.emit_cleanups_lifo(0, Some(err_code), false, span, &mut err_stmts);
        let ret_err = HirExpr {
            kind: HirExprKind::ErrorUnionErr(Box::new(HirExpr {
                kind: HirExprKind::Local(err_code),
                ty: TypeId::ANYERROR,
                span,
            })),
            ty: self.ret_ty,
            span,
        };
        let leave = self.leave_fn(Some(Box::new(ret_err)), span);
        err_stmts.push(HirStmt::Expr(leave));

        let cond = HirExpr {
            kind: HirExprKind::Binary {
                op: HirBinOp::Ne,
                lhs: Box::new(HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntToInt,
                        operand: Box::new(HirExpr {
                            kind: HirExprKind::Local(err_code),
                            ty: TypeId::ANYERROR,
                            span,
                        }),
                    },
                    ty: TypeId::U16,
                    span,
                }),
                rhs: Box::new(HirExpr {
                    kind: HirExprKind::Int(0),
                    ty: TypeId::U16,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };

        stmts.push(HirStmt::Expr(HirExpr {
            kind: HirExprKind::If {
                cond: Box::new(cond),
                then_expr: Box::new(HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: err_stmts,
                        result: None,
                        ty: TypeId::VOID,
                        span,
                    }),
                    ty: TypeId::VOID,
                    span,
                }),
                else_expr: None,
            },
            ty: TypeId::VOID,
            span,
        }));

        let ok_val = HirExpr {
            kind: HirExprKind::ErrorUnionPayload(Box::new(holder(self))),
            ty: payload_ty,
            span,
        };
        (stmts, ok_val)
    }

    /// What `&place` takes from `e`: from the local or global it names, the
    /// pointer it is reached through, and the fields and elements on the way.
    fn place_attrs(&self, e: &HirExpr) -> PlaceAttrs {
        let t = &self.sema.types;
        let through = |ty: TypeId| t.pointee_place(ty);
        match &e.kind {
            HirExprKind::Deref(p) => through(p.ty).unwrap_or_default(),
            HirExprKind::Local(lid) => {
                let l = &self.locals[lid.0 as usize];
                let (is_const, align) = (!l.is_var, l.align);
                PlaceAttrs {
                    is_const,
                    align,
                    ..Default::default()
                }
            }
            HirExprKind::Global(g) => {
                let g = &self.sema.hir_globals[g.0 as usize];
                let (is_const, align) = (g.is_const, g.align);
                PlaceAttrs {
                    is_const,
                    align,
                    ..Default::default()
                }
            }
            HirExprKind::Field { base, field_idx } => {
                let (holder, b) = match t.get(base.ty) {
                    TypeKind::Pointer(p) => (p.child, through(base.ty).unwrap_or_default()),
                    _ => (base.ty, self.place_attrs(base)),
                };
                t.field_place(b, holder, *field_idx)
            }
            HirExprKind::Index { base, index } => {
                let index = match index.kind {
                    HirExprKind::Int(i) => u64::try_from(i).ok(),
                    _ => None,
                };
                let b = through(base.ty).unwrap_or_else(|| self.place_attrs(base));
                // A lane of packed lanes lies in the bits of the vector.
                if let (Some(w), Some(k)) = (t.packed_lanes(base.ty), index) {
                    let host = b.packed.unwrap_or(PackedOffset {
                        host_size: t.size_of(base.ty) as u16,
                        bit_offset: 0,
                    });
                    let packed = Some(PackedOffset {
                        bit_offset: host.bit_offset + (k as u32 * w) as u16,
                        ..host
                    });
                    let align = Some(b.align.unwrap_or(t.align_of(base.ty)));
                    return PlaceAttrs { align, packed, ..b };
                }
                t.elem_place(b, e.ty, index)
            }
            HirExprKind::UnionPayload {
                base, field_idx, ..
            } => t.field_place(self.place_attrs(base), base.ty, *field_idx),
            HirExprKind::ErrorUnionPayload(base) | HirExprKind::OptionalUnwrap { base, .. } => {
                self.place_attrs(base)
            }
            HirExprKind::SlicePtr(base) | HirExprKind::SliceLen(base) => PlaceAttrs {
                align: None,
                ..self.place_attrs(base)
            },
            // Any other value is a temporary, whose address Zig's `analyzeRef`
            // gives a `*const` pointer.
            _ => PlaceAttrs {
                is_const: true,
                ..Default::default()
            },
        }
    }

    /// The type of `&place` for a place of type `child`, `const` also when
    /// `want_const`.
    fn place_ptr_ty(&mut self, place: &HirExpr, child: TypeId, want_const: bool) -> TypeId {
        let mut attrs = self.place_attrs(place);
        attrs.is_const |= want_const;
        self.sema.types.place_ptr(child, attrs)
    }

    /// `lhs catch |capture| rhs` or `lhs orelse rhs` when `lhs` is
    /// comptime-known: only the branch it takes is analyzed, as Zig's
    /// branch on the operand analyzes it, the payload or the handler with
    /// its own type, `capture` holding the comptime-known error.
    fn unwrap_taken_branch(
        &mut self,
        lhs_expr: ExprId,
        capture: Option<&str>,
        rhs_expr: ExprId,
        rl: &ResultLoc,
        span: Span,
        optional: bool,
    ) -> Option<HirExpr> {
        let target_ty = rl.ty();
        let cv =
            (self.try_eval_comptime(lhs_expr, None)).filter(|v| !self.sema.null_unknown(&v.val))?;
        let cv = if optional {
            self.sema.c_pointer_optional(cv)
        } else {
            cv
        };
        match (self.sema.types.get(cv.ty).clone(), cv.val) {
            (TypeKind::ErrorUnion { payload, .. }, ComptimeVal::ErrorUnion(Ok(v)))
            | (TypeKind::Optional(payload), ComptimeVal::Optional(Some(v))) => {
                Some(self.comptime_to_hir(TypedComptime::new(payload, *v), target_ty, span))
            }
            (TypeKind::ErrorUnion { err, .. }, ComptimeVal::ErrorUnion(Err(code))) => {
                self.scopes.push(Scope::new());
                if let Some(name) = capture {
                    let e = TypedComptime::new(err, ComptimeVal::Error(code));
                    self.bind_local(String::from(name), LocalEntry::Comptime(e));
                }
                let handler = self.check_expr_rl(rhs_expr, rl);
                self.scopes.pop();
                Some(handler)
            }
            (TypeKind::Optional(_), ComptimeVal::Optional(None)) => {
                Some(self.check_expr_rl(rhs_expr, rl))
            }
            _ => None,
        }
    }

    fn check_catch(
        &mut self,
        lhs_expr: ExprId,
        capture: Option<&str>,
        rhs_expr: ExprId,
        rl: &ResultLoc,
        span: Span,
    ) -> HirExpr {
        let target_ty = rl.ty();
        if let Some(taken) = self.unwrap_taken_branch(lhs_expr, capture, rhs_expr, rl, span, false)
        {
            return taken;
        }
        let diags = self.sema.reports;
        let lhs = self.check_expr(lhs_expr, None);
        let (err_ty, payload_ty) = match self.sema.types.get(lhs.ty).clone() {
            TypeKind::ErrorUnion { err, payload } => (err, payload),
            // An error set is always an error: as Zig's `is_non_err` decides
            // at compile time, only the handler is analyzed, which no capture
            // takes the error code into.
            TypeKind::ErrorSet(_) | TypeKind::AnyError if capture.is_none() => {
                let rhs = self.check_expr_rl(rhs_expr, rl);
                return HirExpr {
                    ty: rhs.ty,
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: vec![HirStmt::Expr(lhs)],
                        ty: rhs.ty,
                        result: Some(Box::new(rhs)),
                        span,
                    }),
                    span,
                };
            }
            _ => {
                self.expect_error_union(&lhs, diags);
                return lhs;
            }
        };
        // With no error possible the handler is not analyzed.
        if self.sema.error_set_empty(err_ty) {
            return HirExpr {
                kind: HirExprKind::ErrorUnionPayload(Box::new(lhs)),
                ty: payload_ty,
                span,
            };
        }
        let tmp = self.alloc_local(String::from("__catch"), lhs.ty, false, None, span);
        let payload = HirExpr {
            kind: HirExprKind::ErrorUnionPayload(Box::new(HirExpr {
                kind: HirExprKind::Local(tmp),
                ty: lhs.ty,
                span,
            })),
            ty: payload_ty,
            span,
        };
        let payload = self.coerce_payload_result(payload, rl);
        let payload_ty = payload.ty;
        let err_local = self.alloc_local(
            capture.unwrap_or("__catch_err").into(),
            err_ty,
            false,
            None,
            span,
        );

        self.scopes.push(Scope::new());
        if let Some(cname) = capture {
            self.bind_local(
                String::from(cname),
                LocalEntry::Runtime {
                    id: err_local,
                    ty: err_ty,
                    comptime_val: None,
                },
            );
        }
        // `catch unreachable` reports the error, as Zig's `maybeErrorUnwrap`.
        let rhs_ast = &self.sema.files[self.file.0 as usize]
            .ast
            .expr(rhs_expr)
            .kind;
        let rhs = match (capture, rhs_ast) {
            (None, ExprKind::Unreachable) => HirExpr {
                kind: HirExprKind::Builtin {
                    op: HirBuiltinOp::UnwrapErrorPanic,
                    args: vec![HirExpr {
                        kind: HirExprKind::Local(err_local),
                        ty: err_ty,
                        span,
                    }],
                },
                ty: TypeId::NORETURN,
                span,
            },
            _ => {
                let at = Some(self.expr_span(lhs_expr));
                let r = self.check_err_handler(rhs_expr, capture, (payload_ty, at), rl);
                self.check_branch(rhs_expr, r, rl.ty())
            }
        };
        self.scopes.pop();

        let discard = *rl == ResultLoc::Discard;
        let res_ty = if discard {
            TypeId::VOID
        } else if rhs.ty == TypeId::NORETURN {
            payload_ty
        } else {
            let l_at = Some(self.expr_span(lhs_expr));
            let r_at = Some(self.expr_span(rhs_expr));
            self.merge_type(target_ty, span, (payload_ty, l_at), (rhs.ty, r_at))
        };
        let ok_val = match discard {
            true => self.discard_value(payload),
            false => self.coerce_hir(payload, res_ty),
        };
        let rhs_c = if rhs.ty == TypeId::NORETURN {
            rhs
        } else {
            self.coerce_hir(rhs, res_ty)
        };

        let cond = HirExpr {
            kind: HirExprKind::Binary {
                op: HirBinOp::Eq,
                lhs: Box::new(HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntToInt,
                        operand: Box::new(HirExpr {
                            kind: HirExprKind::Local(err_local),
                            ty: err_ty,
                            span,
                        }),
                    },
                    ty: TypeId::U16,
                    span,
                }),
                rhs: Box::new(HirExpr {
                    kind: HirExprKind::Int(0),
                    ty: TypeId::U16,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };

        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![
                    HirStmt::InitLocal {
                        local: tmp,
                        value: Some(lhs),
                        span,
                    },
                    HirStmt::InitLocal {
                        local: err_local,
                        value: Some(HirExpr {
                            kind: HirExprKind::ErrorUnionCode(Box::new(HirExpr {
                                kind: HirExprKind::Local(tmp),
                                ty: self.locals[tmp.0 as usize].ty,
                                span,
                            })),
                            ty: err_ty,
                            span,
                        }),
                        span,
                    },
                ],
                result: Some(Box::new(HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(cond),
                        then_expr: Box::new(ok_val),
                        else_expr: Some(Box::new(rhs_c)),
                    },
                    ty: res_ty,
                    span,
                })),
                ty: res_ty,
                span,
            }),
            ty: res_ty,
            span,
        }
    }

    fn check_field(
        &mut self,
        base_expr: ExprId,
        name: (&str, Span),
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        self.check_field_as(base_expr, name, target_ty, span, false)
    }

    /// A store and an address both need the field's place even when its
    /// type has just one possible value.
    fn check_place_expr(&mut self, expr: ExprId, target: Option<TypeId>) -> HirExpr {
        let e = self.sema.files[self.file.0 as usize].ast.expr(expr);
        if let ExprKind::Field {
            base,
            name,
            name_at,
        } = e.kind.clone()
        {
            self.check_field_as(base, (&name, name_at), target, e.span, true)
        } else {
            self.check_expr(expr, target)
        }
    }

    /// `base.fname`; as a `place` (the operand of `&`) a field with run-time
    /// values stays a place in its container even when its value is known.
    fn check_field_as(
        &mut self,
        base_expr: ExprId,
        (fname, name_at): (&str, Span),
        target_ty: Option<TypeId>,
        span: Span,
        place: bool,
    ) -> HirExpr {
        // First check if `base_expr` is a comptime type / namespace (e.g. `std.math.pi`, `MyEnum.foo`)
        // or a comptime value (e.g. `f.value` on `std.builtin.Type.EnumField` in `inline for`).
        if let Some(mut cv) = self.try_eval_comptime(base_expr, None) {
            // A single-item pointer to a type reaches the type's declarations.
            if let TypeKind::Pointer(p) = self.sema.types.get(cv.ty)
                && p.size == PtrSize::One
                && p.child == TypeId::TYPE
                && let Some(v) = self.sema.read_comptime_ptr(&cv.val, TypeId::TYPE)
            {
                cv = TypedComptime::new(TypeId::TYPE, v);
            }
            if cv.ty == TypeId::TYPE {
                if let Some(target_t) = cv.val.as_type() {
                    if let Some(tcid) = self.sema.types.container_id_of(target_t)
                        && let Some(binding) = self.sema.resolve_container_decl(tcid, fname)
                    {
                        return self.binding_to_hir(binding, target_ty, span);
                    }
                    if let Some(val) = self
                        .sema
                        .eval_comptime_field_access(self.file, self.cid, cv, fname, span)
                    {
                        return self.comptime_to_hir(val, target_ty, span);
                    }
                }
            } else if !matches!(cv.val, ComptimeVal::RuntimeValue)
                && matches!(
                    self.sema.types.get(cv.ty),
                    TypeKind::Struct(_) | TypeKind::Union(_)
                )
                && let Some(val) = self
                    .sema
                    .eval_comptime_field_access(self.file, self.cid, cv, fname, span)
                && (self.sema.comptime_only(val.ty)
                    || !place
                        && matches!(
                            val.val,
                            ComptimeVal::Int(_)
                                | ComptimeVal::Float(_)
                                | ComptimeVal::Bool(_)
                                | ComptimeVal::Type(_)
                                | ComptimeVal::EnumLiteral(_)
                        ))
            {
                return self.comptime_to_hir(val, target_ty, span);
            }
        }

        let mut base = self.check_expr(base_expr, None);

        // Auto-dereference a single-item pointer: `ptr.field`, `ptr.len`.
        if let TypeKind::Pointer(p) = self.sema.types.get(base.ty).clone()
            && p.size == PtrSize::One
        {
            if let TypeKind::Array(a) = self.sema.types.get(p.child).clone()
                && fname == "len"
            {
                return HirExpr {
                    kind: HirExprKind::Int(i128::from(a.len)),
                    ty: TypeId::USIZE,
                    span,
                };
            }
            // `.ptr` of a pointer to an array: a many-item pointer to its elements.
            if let TypeKind::Array(a) = self.sema.types.get(p.child).clone()
                && fname == "ptr"
            {
                let ty = self.sema.types.intern_ptr(PtrTypeInfo {
                    size: PtrSize::Many,
                    child: a.child,
                    sentinel: a.sentinel,
                    ..p
                });
                let kind = HirExprKind::Cast {
                    kind: HirCastKind::PtrToPtr,
                    operand: Box::new(base),
                };
                return HirExpr { kind, ty, span };
            }
            base = HirExpr {
                kind: HirExprKind::Deref(Box::new(base)),
                ty: p.child,
                span,
            };
        }
        // Slice `.ptr` and `.len`
        if let TypeKind::Pointer(p) = self.sema.types.get(base.ty).clone()
            && p.size == PtrSize::Slice
        {
            if fname == "len" {
                return HirExpr {
                    kind: HirExprKind::SliceLen(Box::new(base)),
                    ty: TypeId::USIZE,
                    span,
                };
            }
            if fname == "ptr" {
                let mptr_ty = self.sema.types.intern_ptr(PtrTypeInfo {
                    size: PtrSize::Many,
                    ..p
                });
                return HirExpr {
                    kind: HirExprKind::SlicePtr(Box::new(base)),
                    ty: mptr_ty,
                    span,
                };
            }
        }

        self.sema.ensure_fields(base.ty);

        match self.sema.types.get(base.ty).clone() {
            TypeKind::Array(a) if fname == "len" => HirExpr {
                kind: HirExprKind::Int(i128::from(a.len)),
                ty: TypeId::USIZE,
                span,
            },
            TypeKind::Struct(s) => {
                if s.is_tuple && fname == "len" {
                    return HirExpr {
                        kind: HirExprKind::Int(s.fields.len() as i128),
                        ty: TypeId::USIZE,
                        span,
                    };
                }
                if let Some((idx, f)) = s.fields.iter().enumerate().find(|(_, f)| f.name == fname) {
                    if f.is_comptime
                        && let Some(ci) = f.comptime_val_idx
                    {
                        let dv = self.read_comptime_field(ci, span);
                        return self.comptime_to_hir(dv, target_ty, span);
                    }
                    return HirExpr {
                        kind: HirExprKind::Field {
                            base: Box::new(base),
                            field_idx: idx,
                        },
                        ty: f.ty,
                        span,
                    };
                }
                self.sema
                    .report_missing_field(self.file, name_at, base.ty, fname);
                self.void_expr(span)
            }
            TypeKind::Union(u) => {
                if let Some((idx, f)) = u.fields.iter().enumerate().find(|(_, f)| f.name == fname) {
                    if let Some(tag_ty) = u.runtime_tag() {
                        self.sema.generic_panic(PanicFn::InactiveUnionField, tag_ty);
                    }
                    return HirExpr {
                        kind: HirExprKind::UnionPayload {
                            base: Box::new(base),
                            field_idx: idx,
                            checked: true,
                        },
                        ty: f.ty,
                        span,
                    };
                }
                self.sema
                    .report_missing_field(self.file, name_at, base.ty, fname);
                self.void_expr(span)
            }
            _ => {
                self.sema.err(
                    self.file,
                    span,
                    format!(
                        "cannot access field `{fname}` on type `{}`",
                        self.sema.types.type_name(base.ty)
                    ),
                );
                self.void_expr(span)
            }
        }
    }

    /// For `@ptrCast` of a single-item pointer of type `src` to the slice type
    /// `dst`, the many-item pointer the slice holds and its length: the
    /// pointee's bytes in `dst`'s elements, as Zig infers it.
    fn ptr_cast_slice_len(
        &mut self,
        src: TypeId,
        dst: TypeId,
        span: Span,
    ) -> Option<(TypeId, u64)> {
        let types = &self.sema.types;
        let (TypeKind::Pointer(sp), TypeKind::Pointer(dp)) = (types.get(src), types.get(dst))
        else {
            return None;
        };
        if dp.size != PtrSize::Slice || sp.size == PtrSize::Slice {
            return None;
        }
        let (sp, dp) = (sp.clone(), dp.clone());
        let msg = match sp.size {
            PtrSize::Many => Some(String::from("many-item pointer")),
            PtrSize::C => Some(String::from("C pointer")),
            _ => None,
        };
        if let Some(what) = msg {
            let msg = format!("cannot infer length of slice from {what}");
            self.sema.err(self.file, span, msg);
            return None;
        }
        let (src_elem, src_len) = match types.get(sp.child) {
            TypeKind::Array(a) => (a.child, a.len),
            _ => (sp.child, 1),
        };
        let len = if src_elem == dp.child {
            src_len
        } else {
            let (se, de) = (self.sema.size_of(src_elem), self.sema.size_of(dp.child));
            let name = |t| self.sema.types.type_name(t);
            let msg = match (self.sema.types.get(src_elem), de) {
                (TypeKind::Opaque { .. }, _) => Some(format!(
                    "cannot infer length of slice of '{}' from pointer to opaque type '{}' with unknown size",
                    name(dp.child),
                    name(src_elem)
                )),
                (_, 0) => Some(format!(
                    "cannot infer length of slice of zero-bit '{}' from '{}'",
                    name(dp.child),
                    name(src)
                )),
                _ if (src_len * se) % de != 0 => Some(format!(
                    "type '{}' does not divide exactly into destination elements",
                    name(sp.child)
                )),
                _ => None,
            };
            if let Some(msg) = msg {
                self.sema.err(self.file, span, msg);
                return None;
            }
            src_len * se / de
        };
        let many = PtrTypeInfo {
            size: PtrSize::Many,
            ..dp
        };
        Some((self.sema.types.intern_ptr(many), len))
    }

    /// The pointer `index` elements of `elem_ty` past `base`, of type `ty`.
    fn advance_ptr(
        &mut self,
        base: HirExpr,
        index: HirExpr,
        elem_ty: TypeId,
        ty: TypeId,
        span: Span,
    ) -> HirExpr {
        let usize_expr = |kind| HirExpr {
            kind,
            ty: TypeId::USIZE,
            span,
        };
        let elem_sz = usize_expr(HirExprKind::Int(i128::from(self.sema.size_of(elem_ty))));
        let byte_off = usize_expr(HirExprKind::Binary {
            op: HirBinOp::MulWrap,
            lhs: Box::new(index),
            rhs: Box::new(elem_sz),
        });
        let ptr_int = usize_expr(HirExprKind::Cast {
            kind: HirCastKind::PtrToInt,
            operand: Box::new(base),
        });
        let sum = usize_expr(HirExprKind::Binary {
            op: HirBinOp::AddWrap,
            lhs: Box::new(ptr_int),
            rhs: Box::new(byte_off),
        });
        HirExpr {
            kind: HirExprKind::Cast {
                kind: HirCastKind::IntToPtr,
                operand: Box::new(sum),
            },
            ty,
            span,
        }
    }

    fn check_slice(
        &mut self,
        base_expr: ExprId,
        start_expr: ExprId,
        end_expr: Option<ExprId>,
        sentinel_expr: Option<ExprId>,
        span: Span,
    ) -> HirExpr {
        let base = self.check_expr(base_expr, None);
        let base_ty = base.ty;
        let ct_start = self
            .try_eval_comptime(start_expr, None)
            .and_then(|cv| cv.val.as_int())
            .and_then(|v| u64::try_from(v).ok());
        let ct_end_explicit = end_expr.and_then(|e| {
            self.try_eval_comptime(e, None)
                .and_then(|cv| cv.val.as_int())
                .and_then(|v| u64::try_from(v).ok())
        });
        let lo_raw = self.check_expr(start_expr, Some(TypeId::USIZE));
        let lo = self.coerce_value(start_expr, lo_raw, TypeId::USIZE);
        let env = self.current_comptime_env();
        let elem = match self.sema.types.get(base.ty) {
            TypeKind::Array(a) => a.child,
            TypeKind::Pointer(p) => match self.sema.types.get(p.child) {
                TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                _ => p.child,
            },
            _ => TypeId::U8,
        };
        // Zig's `analyzeSlice` resolves the elements' layout to address them.
        self.sema.ensure_type_laid_out(elem);
        let (file, cid) = (self.file, self.cid);
        let sent = sentinel_expr.and_then(|s| self.sema.eval_sentinel(file, cid, &env, s, elem));

        // The pointer the slice goes through, or the array place it takes.
        let attrs = match self.sema.types.pointee_place(base.ty) {
            Some(a) => a,
            None => PlaceAttrs {
                is_const: self.place_is_const(&base),
                ..self.place_attrs(&base)
            },
        };
        let (base_ptr, base_len, base_ct_len, elem_ty) = match self.sema.types.get(base.ty).clone()
        {
            TypeKind::Array(a) => {
                let mptr = self.sema.types.intern_many_ptr(a.child, false, a.sentinel);
                let arr_ty = self.sema.types.intern_array(a.len, a.child, a.sentinel);
                let one_ptr_arr = self.sema.types.intern_one_ptr(arr_ty, false);
                let ptr = HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::PtrToPtr,
                        operand: Box::new(HirExpr {
                            kind: HirExprKind::AddrOf(Box::new(base)),
                            ty: one_ptr_arr,
                            span,
                        }),
                    },
                    ty: mptr,
                    span,
                };
                let len = HirExpr {
                    kind: HirExprKind::Int(i128::from(a.len)),
                    ty: TypeId::USIZE,
                    span,
                };
                (ptr, Some(len), Some(a.len), a.child)
            }
            TypeKind::Pointer(p) => match p.size {
                PtrSize::Slice => {
                    let mptr = self
                        .sema
                        .types
                        .intern_many_ptr(p.child, p.is_const, p.sentinel);
                    let tmp = self.alloc_local(String::from("__sl"), base.ty, false, None, span);
                    let ptr = HirExpr {
                        kind: HirExprKind::Block(HirBlock {
                            label: None,
                            stmts: vec![HirStmt::InitLocal {
                                local: tmp,
                                value: Some(base),
                                span,
                            }],
                            result: Some(Box::new(HirExpr {
                                kind: HirExprKind::SlicePtr(Box::new(HirExpr {
                                    kind: HirExprKind::Local(tmp),
                                    ty: self.locals[tmp.0 as usize].ty,
                                    span,
                                })),
                                ty: mptr,
                                span,
                            })),
                            ty: mptr,
                            span,
                        }),
                        ty: mptr,
                        span,
                    };
                    let len = HirExpr {
                        kind: HirExprKind::SliceLen(Box::new(HirExpr {
                            kind: HirExprKind::Local(tmp),
                            ty: self.locals[tmp.0 as usize].ty,
                            span,
                        })),
                        ty: TypeId::USIZE,
                        span,
                    };
                    (ptr, Some(len), None, p.child)
                }
                PtrSize::One => {
                    if let TypeKind::Array(a) = self.sema.types.get(p.child).clone() {
                        let mptr = self
                            .sema
                            .types
                            .intern_many_ptr(a.child, p.is_const, a.sentinel);
                        let ptr = HirExpr {
                            kind: HirExprKind::Cast {
                                kind: HirCastKind::PtrToPtr,
                                operand: Box::new(base),
                            },
                            ty: mptr,
                            span,
                        };
                        let len = HirExpr {
                            kind: HirExprKind::Int(i128::from(a.len)),
                            ty: TypeId::USIZE,
                            span,
                        };
                        (ptr, Some(len), Some(a.len), a.child)
                    } else {
                        (base, None, None, p.child)
                    }
                }
                PtrSize::Many | PtrSize::C => (base, None, None, p.child),
            },
            _ => {
                self.sema
                    .err(self.file, span, "cannot slice non-array/pointer type");
                return self.void_expr(span);
            }
        };
        // `p[a..]` of a many-item or C pointer is the pointer `a` elements on,
        // of the same kind and sentinel, as Zig's pointer arithmetic gives it.
        if end_expr.is_none()
            && let TypeKind::Pointer(p) = self.sema.types.get(base_ty).clone()
            && matches!(p.size, PtrSize::Many | PtrSize::C)
        {
            if sent.is_some_and(|s| Some(s) != p.sentinel) {
                let msg =
                    "sentinel-terminated slicing of many-item pointer must match existing sentinel";
                self.sema.err(self.file, span, msg);
            }
            let ty = self.sema.types.offset_ptr(base_ty, ct_start);
            return self.advance_ptr(base_ptr, lo, elem_ty, ty, span);
        }

        let ct_end = if end_expr.is_some() {
            ct_end_explicit
        } else {
            base_ct_len
        };
        let ends_at_len = end_expr.is_none() || (ct_end.is_some() && ct_end == base_ct_len);
        let seq_sentinel = self.sema.types.seq_sentinel(base_ty);
        let result_ty = (self.sema.types).slice_result_ty(
            elem_ty,
            attrs,
            ct_start,
            ct_end,
            ends_at_len,
            seq_sentinel,
            sent,
        );

        let check_len = base_len.clone();
        let hi = match end_expr {
            Some(e) => {
                let raw = self.check_expr(e, Some(TypeId::USIZE));
                self.coerce_value(e, raw, TypeId::USIZE)
            }
            None => base_len.unwrap_or(HirExpr {
                kind: HirExprKind::Int(0),
                ty: TypeId::USIZE,
                span,
            }),
        };

        let lo_local = self.alloc_local(String::from("__slo"), TypeId::USIZE, false, None, span);
        let attrs = self.sema.types.elem_place(attrs, elem_ty, ct_start);
        let mptr_ty = (self.sema.types).attrs_ptr(PtrSize::Many, elem_ty, attrs, sent);
        let lo_ref = HirExpr {
            kind: HirExprKind::Local(lo_local),
            ty: TypeId::USIZE,
            span,
        };
        let new_ptr = self.advance_ptr(base_ptr, lo_ref, elem_ty, mptr_ty, span);
        // The pointer and the end, in locals, precede the safe modes' checks:
        // `start <= end`, then `end <= len`, each end and length counting a
        // sentinel.
        let ptr_local = self.alloc_local(String::from("__sptr"), mptr_ty, false, None, span);
        let hi_local = self.alloc_local(String::from("__shi"), TypeId::USIZE, false, None, span);
        let local = |id: LocalId, ty: TypeId| HirExpr {
            kind: HirExprKind::Local(id),
            ty,
            span,
        };
        let plus_one = |e: HirExpr, sentinel: bool| match sentinel {
            false => e,
            true => HirExpr {
                kind: HirExprKind::Binary {
                    op: HirBinOp::AddWrap,
                    lhs: Box::new(e),
                    rhs: Box::new(HirExpr {
                        kind: HirExprKind::Int(1),
                        ty: TypeId::USIZE,
                        span,
                    }),
                },
                ty: TypeId::USIZE,
                span,
            },
        };
        let mut checks = vec![
            local(lo_local, TypeId::USIZE),
            local(hi_local, TypeId::USIZE),
            plus_one(local(hi_local, TypeId::USIZE), sent.is_some()),
        ];
        checks.extend(check_len.map(|len| plus_one(len, seq_sentinel.is_some())));
        let mut stmts = vec![
            HirStmt::InitLocal {
                local: lo_local,
                value: Some(lo),
                span,
            },
            HirStmt::InitLocal {
                local: ptr_local,
                value: Some(new_ptr),
                span,
            },
            HirStmt::InitLocal {
                local: hi_local,
                value: Some(hi),
                span,
            },
            HirStmt::Expr(HirExpr {
                kind: HirExprKind::Builtin {
                    op: HirBuiltinOp::CheckSlice,
                    args: checks,
                },
                ty: TypeId::VOID,
                span,
            }),
        ];
        if let Some(value) = sent {
            let len = HirExpr {
                kind: HirExprKind::Binary {
                    op: HirBinOp::SubWrap,
                    lhs: Box::new(local(hi_local, TypeId::USIZE)),
                    rhs: Box::new(local(lo_local, TypeId::USIZE)),
                },
                ty: TypeId::USIZE,
                span,
            };
            let at_end = self.elem_hir(local(ptr_local, mptr_ty), len, elem_ty, span);
            let expected = self.sentinel_hir(value, elem_ty, span);
            // `!=` of the element type: `null` is no payload, a NaN differs.
            let differs = match expected.kind {
                HirExprKind::Null => HirExpr {
                    kind: HirExprKind::OptionalIsSome(Box::new(at_end.clone())),
                    ty: TypeId::BOOL,
                    span,
                },
                _ => self.binary_hir(BinaryOp::Ne, at_end.clone(), expected.clone(), None, span),
            };
            self.sema.generic_panic(PanicFn::SentinelMismatch, elem_ty);
            stmts.push(HirStmt::Expr(HirExpr {
                kind: HirExprKind::Builtin {
                    op: HirBuiltinOp::CheckSentinel,
                    args: vec![differs, expected, at_end],
                },
                ty: TypeId::VOID,
                span,
            }));
        }
        let new_ptr = local(ptr_local, mptr_ty);
        // Slicing with comptime-known start and end gives `*[N]T`.
        let result = match self.sema.types.get(result_ty) {
            TypeKind::Pointer(rp) if rp.size == PtrSize::One => HirExpr {
                kind: HirExprKind::Cast {
                    kind: HirCastKind::PtrToPtr,
                    operand: Box::new(new_ptr),
                },
                ty: result_ty,
                span,
            },
            _ => HirExpr {
                kind: HirExprKind::SliceInit {
                    ptr: Box::new(new_ptr),
                    len: Box::new(HirExpr {
                        kind: HirExprKind::Binary {
                            op: HirBinOp::SubWrap,
                            lhs: Box::new(local(hi_local, TypeId::USIZE)),
                            rhs: Box::new(local(lo_local, TypeId::USIZE)),
                        },
                        ty: TypeId::USIZE,
                        span,
                    }),
                },
                ty: result_ty,
                span,
            },
        };
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(result)),
                ty: result_ty,
                span,
            }),
            ty: result_ty,
            span,
        }
    }

    /// The function a decl literal callee `.name` names in `target_ty`.
    fn decl_literal_fn(
        &mut self,
        callee_expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<FnTemplateKey> {
        self.decl_literal_binding(callee_expr, target_ty)?
            .fn_template()
            .cloned()
    }

    /// The declaration a decl literal callee `.name` names in `target_ty`.
    fn decl_literal_binding(
        &mut self,
        callee_expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<DeclBinding> {
        let ExprKind::EnumLiteral(mname) = &self.sema.files[self.file.0 as usize]
            .ast
            .expr(callee_expr)
            .kind
        else {
            return None;
        };
        let mname = mname.clone();
        let scope = self.sema.types.decl_literal_scope(target_ty?);
        let tcid = self.sema.types.container_id_of(scope)?;
        self.sema.resolve_container_decl(tcid, &mname)
    }

    fn check_call(
        &mut self,
        callee_expr: ExprId,
        arg_exprs: &[ExprId],
        target_ty: Option<TypeId>,
        pos: CallPos,
    ) -> HirExpr {
        let span = pos.span;
        let ce = self.sema.files[self.file.0 as usize]
            .ast
            .expr(callee_expr)
            .clone();

        // 1. Decl literal call: `.init(args...)` inferred from `target_ty`
        let decl = self.decl_literal_binding(callee_expr, target_ty);
        if let Some(key) = decl.as_ref().and_then(|b| b.fn_template().cloned()) {
            return self.call_fn_template(&key, None, arg_exprs, target_ty, pos);
        }
        if let Some((id, ty)) = decl.as_ref().and_then(DeclBinding::extern_fn) {
            return self.call_extern_fn(id, ty, None, arg_exprs, pos);
        }

        // 2. Method call (`obj.method(...)`) or namespace call (`Mod.func(...)`).
        if let ExprKind::Field {
            base,
            name,
            name_at,
        } = ce.kind.clone()
        {
            // Check namespace call first (comptime `Type` base).
            if let Some(cv) = self.try_eval_comptime(base, None)
                && cv.ty == TypeId::TYPE
                && let Some(target_t) = cv.val.as_type()
                && let Some(tcid) = self.sema.types.container_id_of(target_t)
                && let Some(binding) = self.sema.resolve_container_decl(tcid, &name)
            {
                return match binding {
                    DeclBinding::FnTemplate(key)
                    | DeclBinding::Comptime(TypedComptime {
                        val: ComptimeVal::FnTemplate(key),
                        ..
                    }) => self.call_fn_template(&key, None, arg_exprs, target_ty, pos),
                    DeclBinding::ExternFn { id, ty }
                    | DeclBinding::Comptime(TypedComptime {
                        val: ComptimeVal::ExternFn(id),
                        ty,
                    }) => self.call_extern_fn(id, ty, None, arg_exprs, pos),
                    _ => {
                        let cal = self.binding_to_hir(binding, None, span);
                        self.call_indirect(cal, arg_exprs, pos)
                    }
                };
            }

            // Runtime receiver method call: `recv.method(args...)`
            let recv_ct = self.try_eval_comptime(base, None);
            let recv_hir = self.check_expr(base, None);
            let recv_struct_ty = match self.sema.types.get(recv_hir.ty) {
                TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
                _ => recv_hir.ty,
            };
            let method = (self.sema.types.container_id_of(recv_struct_ty))
                .and_then(|tcid| self.sema.resolve_container_decl(tcid, &name));
            if let Some(key) = method.as_ref().and_then(|b| b.fn_template().cloned()) {
                return self.call_fn_template(
                    &key,
                    Some((recv_hir, recv_ct)),
                    arg_exprs,
                    target_ty,
                    pos,
                );
            }
            if let Some((id, ty)) = method.as_ref().and_then(DeclBinding::extern_fn) {
                return self.call_extern_fn(id, ty, Some(recv_hir), arg_exprs, pos);
            }
            if let Some(h) = self.call_known_fn(callee_expr, arg_exprs, target_ty, pos) {
                return h;
            }
            // Otherwise, `obj.fn_ptr_field(args...)`
            let field_hir = self.check_field(base, (&name, name_at), None, span);
            return self.call_indirect(field_hir, arg_exprs, pos);
        }

        // 3. Direct identifier call (`foo(args...)`).
        if let ExprKind::Ident(ref name) = ce.kind {
            if self.lookup_local(name).is_none() {
                if let Some(binding) = self.sema.lookup_lexical(self.cid, name) {
                    return match binding {
                        DeclBinding::FnTemplate(key)
                        | DeclBinding::Comptime(TypedComptime {
                            val: ComptimeVal::FnTemplate(key),
                            ..
                        }) => self.call_fn_template(&key, None, arg_exprs, target_ty, pos),
                        DeclBinding::ExternFn { id, ty }
                        | DeclBinding::Comptime(TypedComptime {
                            val: ComptimeVal::ExternFn(id),
                            ty,
                        }) => self.call_extern_fn(id, ty, None, arg_exprs, pos),
                        _ => {
                            let cal = self.binding_to_hir(binding, None, span);
                            self.call_indirect(cal, arg_exprs, pos)
                        }
                    };
                }
            } else if let Some(LocalEntry::Comptime(cv)) = self.lookup_local(name) {
                if let ComptimeVal::FnTemplate(key) = cv.val {
                    return self.call_fn_template(&key, None, arg_exprs, target_ty, pos);
                }
                if let ComptimeVal::ExternFn(id) = cv.val {
                    return self.call_extern_fn(id, cv.ty, None, arg_exprs, pos);
                }
            }
        }

        // 4. Indirect call through function pointer or comptime-resolved template.
        if !matches!(ce.kind, ExprKind::Call { .. })
            && let Some(h) = self.call_known_fn(callee_expr, arg_exprs, target_ty, pos)
        {
            return h;
        }
        let cal = self.check_expr(callee_expr, None);
        self.call_indirect(cal, arg_exprs, pos)
    }

    /// A callee that is a comptime-known function body, such as a field of a
    /// comptime-known struct, is called directly, generic or not.
    fn call_known_fn(
        &mut self,
        callee_expr: ExprId,
        arg_exprs: &[ExprId],
        target_ty: Option<TypeId>,
        pos: CallPos,
    ) -> Option<HirExpr> {
        let cv = self.try_eval_comptime(callee_expr, None)?;
        match cv.val {
            ComptimeVal::FnTemplate(key) => {
                Some(self.call_fn_template(&key, None, arg_exprs, target_ty, pos))
            }
            ComptimeVal::ExternFn(id) => Some(self.call_extern_fn(id, cv.ty, None, arg_exprs, pos)),
            _ => None,
        }
    }

    fn call_fn_template(
        &mut self,
        key: &FnTemplateKey,
        receiver: Option<(HirExpr, Option<TypedComptime>)>,
        arg_exprs: &[ExprId],
        target_ty: Option<TypeId>,
        pos: CallPos,
    ) -> HirExpr {
        let span = pos.span;
        let decl = self.sema.files[key.file.0 as usize]
            .ast
            .decl(key.decl)
            .clone();
        let DeclKind::Fn(fdecl) = decl.kind else {
            return self.void_expr(span);
        };
        let proto = &fdecl.proto;

        let inline = self.sema.is_inline_fn(key);
        let returns_type = self.sema.is_bare_ident(key.file, proto.ret_ty, "type");
        if returns_type && !inline && pos.inline != Some(true) {
            let mut ct_args = Vec::new();
            for &ae in arg_exprs {
                let env = self.current_comptime_env();
                if let Some(cv) = self
                    .sema
                    .eval_comptime_expr(self.file, self.cid, &env, ae, None)
                {
                    ct_args.push(cv);
                }
            }
            if let Some(res) = self.sema.call_comptime_fn(key, &ct_args, self.site(span)) {
                return self.comptime_to_hir(res, target_ty, span);
            }
            return self.void_expr(span);
        }

        if self.sema.fn_failed(key) {
            return self.void_expr(span);
        }
        if inline && pos.inline == Some(false) {
            let msg = "cannot perform inline call with 'never_inline' modifier";
            self.sema.err(self.file, span, msg);
            return self.void_expr(span);
        }
        let inline = inline || pos.inline == Some(true);
        // Evaluate parameter specs & runtime argument HIR expressions.
        let mut arg_specs: Vec<(TypeId, Option<TypedComptime>)> = Vec::new();
        let mut runtime_args: Vec<HirExpr> = Vec::new();
        let mut ct_env: BTreeMap<String, TypedComptime> = BTreeMap::new();

        let has_recv = receiver.is_some();
        for (pi, p) in proto.params.iter().enumerate() {
            let pname = p.name.clone().unwrap_or_else(|| format!("__p{pi}"));
            let Ok(p_expected) = self.sema.declared_param_type(key, proto, pi, &ct_env) else {
                return self.void_expr(span);
            };
            let p_is_comptime =
                p.is_comptime || p_expected.is_some_and(|t| self.sema.comptime_only(t));

            if pi == 0 && has_recv {
                let (mut recv, recv_ct) = receiver.clone().unwrap();
                if p_is_comptime && let Some(cv) = recv_ct {
                    let coerced = if let Some(et) = p_expected {
                        self.sema.coerce_comptime(self.file, span, cv, et)
                    } else {
                        cv
                    };
                    ct_env.insert(pname, coerced.clone());
                    arg_specs.push((coerced.ty, Some(coerced)));
                    continue;
                }
                recv = match p_expected {
                    Some(et) => self.method_receiver(recv, et, span),
                    None => self.receiver_address(recv, span),
                };
                ct_env.insert(
                    pname,
                    TypedComptime::new(recv.ty, ComptimeVal::RuntimeValue),
                );
                arg_specs.push((recv.ty, None));
                runtime_args.push(recv);
                continue;
            }

            let arg_idx = if has_recv { pi - 1 } else { pi };
            let Some(&ae) = arg_exprs.get(arg_idx) else {
                break;
            };

            if p_is_comptime {
                let env = self.current_comptime_env();
                let diags = self.sema.reports;
                let cv = (self.sema)
                    .eval_comptime_expr(self.file, self.cid, &env, ae, p_expected)
                    .filter(|cv| !cv.val.holds_runtime());
                let Some(cv) = cv else {
                    if self.sema.reports == diags {
                        let at = self.sema.files[self.file.0 as usize].ast.expr(ae).span;
                        let note = "argument to comptime parameter must be comptime-known";
                        let notes = vec![(at, String::from(note))];
                        let msg = "unable to resolve comptime value";
                        self.sema.err_with_notes(self.file, at, msg, notes);
                    }
                    return self.void_expr(span);
                };
                let coerced = if let Some(et) = p_expected {
                    self.sema.coerce_comptime(self.file, span, cv, et)
                } else {
                    cv
                };
                ct_env.insert(pname, coerced.clone());
                arg_specs.push((coerced.ty, Some(coerced)));
            } else {
                if inline && let Some(cv) = self.try_eval_comptime(ae, p_expected) {
                    let coerced = match p_expected {
                        Some(et) => self.sema.coerce_comptime(self.file, span, cv, et),
                        None => cv,
                    };
                    ct_env.insert(pname, coerced.clone());
                    arg_specs.push((coerced.ty, Some(coerced)));
                    continue;
                }
                // Check if `anytype` parameter receives a comptime-only value (e.g. a `type` or tuple with comptime fields).
                if p_expected.is_none()
                    && let Some(cv) = self.try_eval_comptime(ae, None)
                    && self.sema.comptime_only(cv.ty)
                {
                    ct_env.insert(pname, cv.clone());
                    arg_specs.push((cv.ty, Some(cv)));
                    continue;
                }
                let mut h = self.check_expr(ae, p_expected);
                let final_ty = p_expected.unwrap_or(h.ty);
                h = self.coerce_value(ae, h, final_ty);
                ct_env.insert(
                    pname,
                    TypedComptime::new(final_ty, ComptimeVal::RuntimeValue),
                );
                arg_specs.push((final_ty, None));
                runtime_args.push(h);
            }
        }

        // An inline call may have run-time side effects and yield a type.
        if inline && let Some(body) = fdecl.body {
            return self.inline_call(key, proto, body, &arg_specs, runtime_args, span);
        }
        let eval_ret_ty =
            self.sema
                .instance_return_type(key, &const_env(&ct_env), proto.ret_ty, None);
        if eval_ret_ty.is_some_and(|rt| self.sema.comptime_only(rt))
            && let Some(ct_args) = self.comptime_call_args(&arg_specs, has_recv, arg_exprs)
            && let Some(res) = self.sema.call_comptime_fn(key, &ct_args, self.site(span))
        {
            return self.comptime_to_hir(res, target_ty, span);
        }

        let Some(fid) = self.sema.instantiate_fn(key, &arg_specs, self.site(span)) else {
            return self.void_expr(span);
        };
        let callee = &self.sema.hir_fns[fid.0 as usize];
        let (cc, decl) = (callee.callconv, (callee.file, callee.span));
        self.check_callable(cc, span, Some(decl));
        self.naked_runtime("call", span);
        let ret_ty = self.sema.hir_fns[fid.0 as usize].ret;
        let param_tys: Vec<TypeId> = self.sema.hir_fns[fid.0 as usize]
            .params
            .iter()
            .map(|&(_, t)| t)
            .collect();
        let mut coerced_args: Vec<HirExpr> = runtime_args
            .into_iter()
            .enumerate()
            .map(|(i, a)| {
                if let Some(&pt) = param_tys.get(i) {
                    self.coerce_hir(a, pt)
                } else {
                    a
                }
            })
            .collect();

        if proto.is_varargs {
            let fixed = proto.params.len().saturating_sub(usize::from(has_recv));
            let extra = arg_exprs.get(fixed..).unwrap_or_default();
            coerced_args.extend(self.check_call_args(&[], true, extra));
        }
        HirExpr {
            kind: HirExprKind::Call {
                must_tail: false,
                callee: fid,
                args: coerced_args,
                at: pos.lparen,
            },
            ty: ret_ty,
            span,
        }
    }

    /// A call of an inline function, analyzed as Zig's `analyzeCall` does
    /// one: the body here, in a block of the caller that `return` leaves,
    /// with the run-time arguments in locals. As Zig's
    /// `resolveAnalyzedBlock`, the call is comptime-known when one `return`
    /// leaves it with a known value.
    fn inline_call(
        &mut self,
        key: &FnTemplateKey,
        proto: &FnProto,
        body: ExprId,
        specs: &[(TypeId, Option<TypedComptime>)],
        args: Vec<HirExpr>,
        span: Span,
    ) -> HirExpr {
        // As an instantiation, an analysis that failed inlines nothing more.
        if self.sema.unit_failed == Some(true) {
            return self.void_expr(span);
        }
        let site = super::CallSite {
            inline: true,
            ..self.site(span)
        };
        let Some((env, params, _)) = self.sema.instance_params(key, proto, specs, site) else {
            return self.void_expr(span);
        };
        let comptime_args = specs.iter().any(|(_, c)| c.is_some());
        let recursive = |f: &InlineFrame| !f.comptime_args && f.key == *key;
        if !comptime_args && self.inlined.iter().any(recursive) {
            self.sema.err(self.file, span, "inline call is recursive");
            return self.void_expr(span);
        }
        self.sema.eval_steps += 1;
        if self.sema.eval_steps > self.sema.eval_quota {
            let msg = "comptime evaluation exceeded branch quota";
            self.sema.err(self.file, span, msg);
            return self.void_expr(span);
        }
        if !self.sema.enter_nested(site) {
            return self.void_expr(span);
        }
        let ies = (self.sema.infers_error_set(key.file, proto.ret_ty))
            .then(|| self.sema.inline_error_set(key));
        let ret_ty = self
            .sema
            .instance_return_type(key, &const_env(&env), proto.ret_ty, ies)
            .unwrap_or(TypeId::VOID);
        self.sema.ensure_type_laid_out(ret_ty);
        let label = self.sema.fresh_label();
        let call = self.inlined.first().map_or(span, |f| f.call);
        self.inlined.push(InlineFrame {
            key: key.clone(),
            comptime_args,
            label,
            call,
        });
        let args: Vec<HirExpr> = (params.iter().zip(args))
            .map(|(&(_, ty), arg)| self.coerce_hir(arg, ty))
            .collect();
        let caller = self.enter_body(key, ret_ty, label);
        let mut stmts = Vec::new();
        for ((name, ty), arg) in params.into_iter().zip(args) {
            let local = self.alloc_local(name.clone(), ty, false, None, span);
            stmts.push(HirStmt::InitLocal {
                local,
                value: Some(arg),
                span,
            });
            let comptime_val = None;
            self.bind_local(
                name,
                LocalEntry::Runtime {
                    id: local,
                    ty,
                    comptime_val,
                },
            );
        }
        for (name, cv) in env {
            if !matches!(cv.val, ComptimeVal::RuntimeValue) {
                self.bind_local(name, LocalEntry::Comptime(cv));
            }
        }
        stmts.push(HirStmt::SourceFile(key.file));
        let outer_set = self.sema.open_inline_set(ies);
        let body = self.check_expr(body, Some(ret_ty));
        self.sema.close_inferred_set(outer_set);
        self.sema.leave_nested();
        let diverged = body.ty == TypeId::NORETURN;
        stmts.push(HirStmt::Expr(body));
        if !diverged {
            let end = self.implicit_return(ret_ty, span);
            stmts.push(HirStmt::Expr(end));
        }
        let popped = self.leave_body(caller);
        self.inlined.pop();
        self.finish_block(popped, Some(label), true, stmts, span)
    }

    /// Enters the body of the inline function `key`, whose `return`s break
    /// to `label` with a `ret_ty`: the caller's state, which it does not see.
    fn enter_body(&mut self, key: &FnTemplateKey, ret_ty: TypeId, label: u32) -> CallerState {
        let mut root = Scope::new();
        root.label = Some((String::from("return"), label));
        (root.break_rl, root.break_ty) = (ResultLoc::Ty(ret_ty), Some(ret_ty));
        use core::mem::take;
        CallerState {
            file: core::mem::replace(&mut self.file, key.file),
            cid: core::mem::replace(&mut self.cid, key.container),
            ret_ty: core::mem::replace(&mut self.ret_ty, ret_ty),
            scopes: core::mem::replace(&mut self.scopes, vec![root]),
            decl_places: take(&mut self.decl_places),
            comptime_field_read: take(&mut self.comptime_field_read),
        }
    }

    /// Returns to the caller's state `c`: the root scope of the body left.
    fn leave_body(&mut self, c: CallerState) -> Scope {
        (self.file, self.cid, self.ret_ty) = (c.file, c.cid, c.ret_ty);
        let mut scopes = c.scopes;
        core::mem::swap(&mut self.scopes, &mut scopes);
        self.decl_places = c.decl_places;
        self.comptime_field_read = c.comptime_field_read;
        scopes.swap_remove(0)
    }

    /// The end of a function body reached with no `return`: `return {}` of
    /// a function returning `void` or an error union with it, as Zig's
    /// `zirRetImplicit`; the end of any other is not reached.
    fn implicit_return(&mut self, ret_ty: TypeId, span: Span) -> HirExpr {
        let void = self.void_expr(span);
        let value = match self.sema.types.get(ret_ty) {
            _ if ret_ty == TypeId::VOID => None,
            TypeKind::ErrorUnion { payload, .. } if *payload == TypeId::VOID => Some(HirExpr {
                kind: HirExprKind::ErrorUnionOk(Box::new(void)),
                ty: ret_ty,
                span,
            }),
            _ => {
                return HirExpr {
                    kind: HirExprKind::Unreachable,
                    ty: TypeId::NORETURN,
                    span,
                };
            }
        };
        self.leave_fn(value.map(Box::new), span)
    }

    /// The arguments of a call to a function with parameters `params`, each
    /// coerced to its parameter's type; one past them, of a variadic callee,
    /// to the type [`Self::vararg_type`] gives it.
    fn check_call_args(
        &mut self,
        params: &[TypeId],
        is_varargs: bool,
        arg_exprs: &[ExprId],
    ) -> Vec<HirExpr> {
        let mut args = Vec::with_capacity(arg_exprs.len());
        for (i, &ae) in arg_exprs.iter().enumerate() {
            let expected = params.get(i).copied();
            let h = self.check_expr(ae, expected);
            let dst = match expected {
                Some(t) => t,
                None if is_varargs => self.vararg_type(&h),
                None => h.ty,
            };
            args.push(self.coerce_value(ae, h, dst));
        }
        args
    }

    /// The type a variadic argument `h` passes as, after Zig's
    /// `coerceVarArgParam`: a float narrower than `f64` as `f64`, an integer
    /// as the first of `c_int`, `c_long` and `c_longlong` of its signedness
    /// that holds it. A literal or an array is an error.
    fn vararg_type(&mut self, h: &HirExpr) -> TypeId {
        let msg = match self.sema.types.get(h.ty) {
            TypeKind::ComptimeInt | TypeKind::ComptimeFloat => Some(
                "integer and float literals passed to variadic function must be casted to a fixed-size number type",
            ),
            TypeKind::Array(_) => Some("arrays must be passed by reference to variadic function"),
            _ => None,
        };
        if let Some(msg) = msg {
            self.sema.err(self.file, h.span, msg);
            return h.ty;
        }
        let types = &self.sema.types;
        if types.float_bits(h.ty).is_some_and(|b| b < 64) {
            return TypeId::F64;
        }
        if let Some((signed, bits)) = types.int_info(h.ty) {
            let ranks = [
                (TypeId::C_INT, TypeId::C_UINT),
                (TypeId::C_LONG, TypeId::C_ULONG),
                (TypeId::C_LONGLONG, TypeId::C_ULONGLONG),
            ];
            for (s, u) in ranks {
                let c = if signed { s } else { u };
                if types.int_info(c).is_some_and(|(_, cb)| bits <= cb) {
                    return c;
                }
            }
        }
        h.ty
    }

    /// The receiver of a method call as its first parameter, of type `et`,
    /// takes it: by address (`val` -> `&val`) or through the pointer
    /// (`*T` -> `T`) as that parameter needs.
    fn method_receiver(&mut self, recv: HirExpr, et: TypeId, span: Span) -> HirExpr {
        let inner = self.sema.receiver_type(et);
        let recv = match (self.sema.types.get(inner), self.sema.types.get(recv.ty)) {
            (TypeKind::Pointer(ep), r) if ep.size == PtrSize::One => {
                match matches!(r, TypeKind::Pointer(_)) {
                    true => recv,
                    false => HirExpr {
                        kind: HirExprKind::AddrOf(Box::new(recv)),
                        ty: inner,
                        span,
                    },
                }
            }
            (TypeKind::Pointer(_), _) => recv,
            (_, TypeKind::Pointer(rp)) if rp.size == PtrSize::One && rp.child == inner => HirExpr {
                kind: HirExprKind::Deref(Box::new(recv)),
                ty: inner,
                span,
            },
            _ => recv,
        };
        self.coerce_hir(recv, et)
    }

    /// An array or vector operand of `@shuffle` or `@select` as a vector of `elem`.
    fn vector_operand(&mut self, op: HirExpr, elem: TypeId) -> HirExpr {
        let len = match self.sema.types.get(op.ty) {
            TypeKind::Array(a) => a.len as u32,
            TypeKind::Vector(v) => v.len,
            _ if op.ty == TypeId::UNDEFINED => return op,
            _ => {
                let (en, on) = (
                    self.sema.types.type_name(elem),
                    self.sema.types.type_name(op.ty),
                );
                self.sema.err(
                    self.file,
                    op.span,
                    format!("expected vector of `{en}`, found `{on}`"),
                );
                return op;
            }
        };
        let vty = self.sema.types.intern_vector(len, elem);
        self.coerce_hir(op, vty)
    }

    /// The comptime values of a call's arguments: those analyzed as
    /// comptime-known and the others evaluated now; none when one is known
    /// only at run time.
    fn comptime_call_args(
        &mut self,
        specs: &[(TypeId, Option<TypedComptime>)],
        has_recv: bool,
        arg_exprs: &[ExprId],
    ) -> Option<Vec<TypedComptime>> {
        let mut out = Vec::with_capacity(specs.len());
        for (i, (ty, ct)) in specs.iter().enumerate() {
            let v = match ct {
                Some(v) => v.clone(),
                None => {
                    let ae = *arg_exprs.get(i.checked_sub(usize::from(has_recv))?)?;
                    let v = self.try_eval_comptime(ae, Some(*ty))?;
                    self.sema
                        .coerce_comptime(self.file, self.expr_span(ae), v, *ty)
                }
            };
            out.push(v);
        }
        Some(out)
    }

    /// The receiver of a method call as an `anytype` first parameter: Zig's
    /// `fieldCallBind` passes its address, or the receiver itself when it is
    /// a single-item pointer.
    fn receiver_address(&mut self, recv: HirExpr, span: Span) -> HirExpr {
        let single_ptr = matches!(self.sema.types.get(recv.ty),
            TypeKind::Pointer(p) if p.size == PtrSize::One);
        if single_ptr || self.sema.comptime_only(recv.ty) {
            return recv;
        }
        let child = recv.ty;
        let ty = self.place_ptr_ty(&recv, child, false);
        HirExpr {
            kind: HirExprKind::AddrOf(Box::new(recv)),
            ty,
            span,
        }
    }

    fn call_extern_fn(
        &mut self,
        id: ExternFnId,
        fn_ty: TypeId,
        receiver: Option<HirExpr>,
        arg_exprs: &[ExprId],
        pos: CallPos,
    ) -> HirExpr {
        let span = pos.span;
        self.check_callable(self.fn_callconv(fn_ty), span, None);
        self.naked_runtime("call", span);
        let (param_tys, ret_ty, is_varargs) = match self.sema.types.get(fn_ty).clone() {
            TypeKind::Fn(fi) => (fi.params, fi.ret, fi.is_varargs),
            _ => (Vec::new(), TypeId::VOID, false),
        };
        let mut args = Vec::with_capacity(arg_exprs.len() + 1);
        let mut rest = &param_tys[..];
        if let Some(recv) = receiver {
            let et = param_tys.first().copied().unwrap_or(recv.ty);
            args.push(self.method_receiver(recv, et, span));
            rest = param_tys.get(1..).unwrap_or(&[]);
        }
        args.extend(self.check_call_args(rest, is_varargs, arg_exprs));
        HirExpr {
            kind: HirExprKind::CallExtern {
                must_tail: false,
                callee: id,
                args,
                at: pos.lparen,
            },
            ty: ret_ty,
            span,
        }
    }

    fn call_indirect(&mut self, callee: HirExpr, arg_exprs: &[ExprId], pos: CallPos) -> HirExpr {
        let span = pos.span;
        let fn_ty = match self.sema.types.get(callee.ty).clone() {
            TypeKind::Pointer(p) if matches!(self.sema.types.get(p.child), TypeKind::Fn(_)) => {
                p.child
            }
            TypeKind::Fn(_) => callee.ty,
            // A callee that does not return leaves the call unreached.
            TypeKind::NoReturn => return callee,
            _ => {
                let name = self.sema.types.type_name(callee.ty);
                self.sema.err(
                    self.file,
                    callee.span,
                    format!("type `{name}` not a function"),
                );
                return self.void_expr(span);
            }
        };
        let (param_tys, ret_ty, is_varargs) = match self.sema.types.get(fn_ty).clone() {
            TypeKind::Fn(fi) => (fi.params, fi.ret, fi.is_varargs),
            _ => (Vec::new(), TypeId::VOID, false),
        };
        self.check_callable(self.fn_callconv(fn_ty), span, None);
        self.naked_runtime("call", span);
        let args = self.check_call_args(&param_tys, is_varargs, arg_exprs);
        HirExpr {
            kind: HirExprKind::CallIndirect {
                must_tail: false,
                callee: Box::new(callee),
                args,
                fn_ty,
                at: pos.lparen,
            },
            ty: ret_ty,
            span,
        }
    }

    fn check_init(
        &mut self,
        ty_expr: Option<ExprId>,
        fields: &[InitField],
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        // Handle inferred-length array literal `[_]T{ ... }`.
        if let Some(te) = ty_expr
            && let ExprKind::ArrayType {
                len: None,
                sentinel,
                child,
            } = self.sema.files[self.file.0 as usize]
                .ast
                .expr(te)
                .kind
                .clone()
        {
            let env = self.current_comptime_env();
            let child_ty = self
                .sema
                .eval_type_expr(self.file, self.cid, &env, child)
                .unwrap_or(TypeId::U8);
            let (file, cid) = (self.file, self.cid);
            let sent = sentinel.and_then(|s| self.sema.eval_sentinel(file, cid, &env, s, child_ty));
            let arr_ty = self
                .sema
                .types
                .intern_array(fields.len() as u64, child_ty, sent);
            let mut elems = Vec::with_capacity(fields.len());
            for f in fields {
                if let InitField::Positional(ve) = f {
                    let e = self.check_expr(*ve, Some(child_ty));
                    elems.push(self.coerce_value(*ve, e, child_ty));
                }
            }
            return self.array_init(elems, arr_ty, span);
        }

        let explicit_ty = if let Some(te) = ty_expr {
            let env = self.current_comptime_env();
            self.sema.eval_type_expr(self.file, self.cid, &env, te)
        } else {
            target_ty.map(|t| self.sema.types.init_result_type(t))
        };

        if let Some(ty) = explicit_ty {
            if !self
                .sema
                .ensure_layout_resolved(self.file, span, ty, LayoutReason::Init)
                || !self.sema.ensure_struct_defaults(self.file, span, ty)
            {
                return self.void_expr(span);
            }
            match self.sema.types.get(ty).clone() {
                TypeKind::Struct(s) => {
                    if !self.sema.struct_init_names(self.file, ty, fields) {
                        return self.void_expr(span);
                    }
                    let mut out_fields = Vec::new();
                    let mut missing = Vec::new();
                    let is_named = fields.iter().any(|f| matches!(f, InitField::Named { .. }));
                    for (idx, f) in s.fields.iter().enumerate() {
                        if f.is_comptime {
                            continue;
                        }
                        let expr_opt = if is_named || fields.is_empty() {
                            fields.iter().find_map(|fi| match fi {
                                InitField::Named { name, value, .. } if name == &f.name => {
                                    Some(*value)
                                }
                                _ => None,
                            })
                        } else {
                            fields.get(idx).and_then(|fi| match fi {
                                InitField::Positional(v) => Some(*v),
                                _ => None,
                            })
                        };
                        let val_hir = if let Some(ve) = expr_opt {
                            let h = self.check_expr(ve, Some(f.ty));
                            self.coerce_value(ve, h, f.ty)
                        } else if let Some(ci) = f.comptime_val_idx {
                            let dv = self.sema.comptime_defaults[ci].clone();
                            self.comptime_to_hir(dv, Some(f.ty), span)
                        } else if let Some((dfile, dexpr)) = f.default_expr {
                            let saved_file = self.file;
                            let saved_cid = self.cid;
                            self.file = dfile;
                            if let Some(scid) = s.container_id {
                                self.cid = scid;
                            }
                            let h = self.check_expr(dexpr, Some(f.ty));
                            let h = self.coerce_value(dexpr, h, f.ty);
                            self.file = saved_file;
                            self.cid = saved_cid;
                            h
                        } else {
                            missing.push((idx, f.name.clone()));
                            HirExpr {
                                kind: HirExprKind::Undef,
                                ty: f.ty,
                                span,
                            }
                        };
                        out_fields.push((idx, val_hir));
                    }
                    (self.sema).report_missing_fields(self.file, span, s.is_tuple, &missing);
                    // The initializers run in source order, then the defaults.
                    let source_pos = |name: &str| {
                        fields.iter().position(
                            |fi| matches!(fi, InitField::Named { name: n, .. } if n == name),
                        )
                    };
                    if is_named {
                        out_fields.sort_by_key(|(idx, _)| {
                            source_pos(&s.fields[*idx].name).unwrap_or(usize::MAX)
                        });
                    }
                    let res = HirExpr {
                        kind: HirExprKind::StructInit(out_fields),
                        ty,
                        span,
                    };
                    return if let Some(tt) = target_ty {
                        self.coerce_hir(res, tt)
                    } else {
                        res
                    };
                }
                TypeKind::Union(u) => {
                    let file = self.file;
                    let Some((idx, value)) = self.sema.union_init_field(file, span, ty, fields)
                    else {
                        return self.void_expr(span);
                    };
                    let fty = u.fields[idx].ty;
                    let p = if fty == TypeId::VOID {
                        None
                    } else {
                        let h = self.check_expr(value, Some(fty));
                        Some(Box::new(self.coerce_value(value, h, fty)))
                    };
                    let res = HirExpr {
                        kind: HirExprKind::UnionInit {
                            field_idx: idx,
                            payload: p,
                        },
                        ty,
                        span,
                    };
                    return if let Some(tt) = target_ty {
                        self.coerce_hir(res, tt)
                    } else {
                        res
                    };
                }
                TypeKind::Array(a) => {
                    let mut elems = Vec::with_capacity(fields.len());
                    for f in fields {
                        if let InitField::Positional(ve) = f {
                            let h = self.check_expr(*ve, Some(a.child));
                            elems.push(self.coerce_value(*ve, h, a.child));
                        }
                    }
                    return self.array_init(elems, ty, span);
                }
                TypeKind::Vector(v) => {
                    let mut elems = Vec::with_capacity(fields.len());
                    for f in fields {
                        if let InitField::Positional(ve) = f {
                            let h = self.check_expr(*ve, Some(v.child));
                            elems.push(self.coerce_value(*ve, h, v.child));
                        }
                    }
                    return HirExpr {
                        kind: HirExprKind::VectorInit(elems),
                        ty,
                        span,
                    };
                }
                _ => {}
            }
        }

        self.check_anon_init(fields, &[], span)
    }

    /// The anonymous tuple or struct literal `.{ ... }`, its type built from
    /// its elements, element `i` analyzed with the result type `elem_tys[i]`.
    /// A comptime-known element is a `comptime` field holding its value.
    fn check_anon_init(
        &mut self,
        fields: &[InitField],
        elem_tys: &[Option<TypeId>],
        span: Span,
    ) -> HirExpr {
        let mut sfields = Vec::with_capacity(fields.len());
        let mut hir_fields = Vec::with_capacity(fields.len());
        let is_tuple = !fields.iter().any(|f| matches!(f, InitField::Named { .. }));
        for (i, f) in fields.iter().enumerate() {
            let (fname, ve) = match f {
                InitField::Named { name, value, .. } => (name.clone(), *value),
                InitField::Positional(value) => (format!("{i}"), *value),
            };
            let et = elem_tys.get(i).copied().flatten();
            // A pointer into a `comptime var` is not a comptime field, though
            // its value is comptime-known.
            let into_comptime_var = match self.sema.files[self.file.0 as usize].ast.expr(ve).kind {
                ExprKind::Unary {
                    op: UnaryOp::AddrOf,
                    operand,
                } => self.stores_into_comptime_var(operand),
                _ => false,
            };
            if !into_comptime_var && let Some(cv) = self.try_eval_comptime(ve, et) {
                let ci = self.sema.comptime_defaults.len();
                let ty = cv.ty;
                self.sema.comptime_defaults.push(cv);
                sfields.push(StructFieldInfo {
                    name: fname,
                    ty,
                    is_comptime: true,
                    offset: 0,
                    bit_offset: 0,
                    bit_width: 0,
                    align: 0,
                    default_expr: None,
                    comptime_val_idx: Some(ci),
                });
                continue;
            }
            let h = self.check_expr(ve, et);
            let fty = et.unwrap_or(h.ty);
            let h = self.coerce_value(ve, h, fty);
            sfields.push(StructFieldInfo {
                name: fname,
                ty: fty,
                is_comptime: false,
                offset: 0,
                bit_offset: 0,
                bit_width: 0,
                align: 0,
                default_expr: None,
                comptime_val_idx: None,
            });
            hir_fields.push((i, h));
        }
        let sty = if is_tuple {
            self.sema.intern_tuple(sfields)
        } else {
            let site = EvalSite {
                file: self.file,
                cid: self.cid,
                span,
            };
            self.sema.intern_anon_struct(site, sfields)
        };
        HirExpr {
            kind: HirExprKind::StructInit(hir_fields),
            ty: sty,
            span,
        }
    }

    fn check_block(
        &mut self,
        label: Option<&str>,
        stmts: &[StmtId],
        rl: &ResultLoc,
        span: Span,
    ) -> HirExpr {
        let lid = label.map(|_| self.sema.fresh_label());
        let mut sc = Scope::new();
        if let (Some(name), Some(id)) = (label, lid) {
            sc.label = Some((String::from(name), id));
            (sc.break_rl, sc.break_ty) = (rl.clone(), rl.ty());
        }
        self.scopes.push(sc);
        let mut hir_stmts = Vec::new();
        let diverged = self.check_block_stmts(stmts, &mut hir_stmts);
        let scope_idx = self.scopes.len() - 1;
        if !diverged {
            self.emit_defers_from(scope_idx, &mut hir_stmts);
        }
        // A labeled block whose end is reachable leaves it as `break :l {}`.
        if let Some(id) = lid.filter(|_| !diverged) {
            let value = self.void_break(scope_idx, span);
            self.scopes[scope_idx].breaks += 1;
            hir_stmts.push(HirStmt::Expr(HirExpr {
                kind: HirExprKind::Break { label: id, value },
                ty: TypeId::NORETURN,
                span,
            }));
        }
        let popped = self.scopes.pop().unwrap();
        self.finish_block(popped, lid, diverged, hir_stmts, span)
    }

    /// The block `lid` whose scope `popped` ended, with statements
    /// `hir_stmts`: a sole `break` that leaves it with a known value is
    /// taken out, as Zig's `resolveAnalyzedBlock` takes the one merge.
    fn finish_block(
        &mut self,
        popped: Scope,
        lid: Option<u32>,
        diverged: bool,
        mut hir_stmts: Vec<HirStmt>,
        span: Span,
    ) -> HirExpr {
        if let Some(id) = lid.filter(|_| popped.breaks == 1) {
            self.sole_break_labels.insert(id);
        }
        // A `break` with no operand leaves the block with `{}`.
        let bty = if lid.is_some() {
            popped
                .break_ty
                .unwrap_or(if diverged && popped.breaks == 0 {
                    TypeId::NORETURN
                } else {
                    TypeId::VOID
                })
        } else if diverged {
            TypeId::NORETURN
        } else {
            TypeId::VOID
        };
        // Zig takes the operand of a sole trailing `break` as the block's
        // value; merged `break`s of a comptime-only type are an error.
        let comptime_ty = matches!(bty, TypeId::COMPTIME_INT | TypeId::COMPTIME_FLOAT);
        if let Some(id) = lid.filter(|_| popped.breaks == 1) {
            if comptime_ty && let Some(v) = sole_trailing_break(&mut hir_stmts, id) {
                let block = HirBlock {
                    label: None,
                    stmts: hir_stmts,
                    result: Some(Box::new(v)),
                    ty: bty,
                    span,
                };
                return HirExpr {
                    kind: HirExprKind::Block(block),
                    ty: bty,
                    span,
                };
            }
            // Elsewhere, the block yields `{}` and its known value follows it.
            if let Some(v) = self.take_sole_break(&mut hir_stmts, id) {
                return followed_by(labeled_void(hir_stmts, id, span), v, span);
            }
        }
        if popped.breaks > 1 && self.sema.comptime_only(bty) {
            self.err_runtime_merge(bty, span, None);
        }
        if let Some(id) = lid
            && bty != TypeId::VOID
            && bty != TypeId::NORETURN
        {
            self.coerce_breaks_in_stmts(&mut hir_stmts, id, bty);
        }
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: lid,
                stmts: hir_stmts,
                result: None,
                ty: bty,
                span,
            }),
            ty: bty,
            span,
        }
    }

    /// The option operand `e` of a builtin; `None` after an error.
    fn option_operand(&mut self, e: ExprId, opt: BuiltinOption) -> Option<TypedComptime> {
        let env = self.current_comptime_env();
        let mut frame = super::eval::EvalFrame::new(&env);
        let at = (self.file, self.cid);
        (self.sema.builtin_option(at, &mut frame, e, opt, true)).known()
    }

    /// Zig's `handleTailCall` checks the runtime function type after
    /// resolving generic arguments. A tail call returns from this function
    /// even when its value is discarded.
    fn check_modified_call(
        &mut self,
        node: ExprId,
        modifier: CallModifier,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        if modifier != CallModifier::AlwaysTail {
            return self.check_expr(node, target_ty);
        }
        let cp = self.sema.checkpoint();
        let ret = self.sema.hir_fns[self.fn_id.0 as usize].ret;
        let mut call = self.check_expr(node, Some(ret));
        if call.ty != ret {
            self.coerce_hir(call.clone(), ret);
        }
        if self.sema.reported_since(cp) {
            return self.void_expr(span);
        }
        let owner = &self.sema.hir_fns[self.fn_id.0 as usize];
        let params = || owner.params.iter().map(|&(_, t)| t);
        let matches = match &mut call.kind {
            HirExprKind::Call {
                callee, must_tail, ..
            } => {
                let f = &self.sema.hir_fns[callee.0 as usize];
                *must_tail = true;
                if owner.is_varargs && f.is_varargs {
                    self.sema.err(self.file,span,"unable to perform tail call: variadic calls cannot reuse the caller's frame");
                    return self.void_expr(span);
                }
                !f.is_varargs
                    && owner.callconv == f.callconv
                    && owner.stack_align == f.stack_align
                    && params().eq(f.params.iter().map(|&(_, t)| t))
            }
            HirExprKind::CallExtern {
                callee, must_tail, ..
            } => {
                let f = &self.sema.hir_extern_fns[callee.0 as usize];
                *must_tail = true;
                !f.is_varargs
                    && owner.callconv == f.callconv
                    && params().eq(f.params.iter().copied())
            }
            HirExprKind::CallIndirect {
                fn_ty, must_tail, ..
            } => {
                *must_tail = true;
                matches!(self.sema.types.get(*fn_ty), TypeKind::Fn(f)
                    if !f.is_varargs && owner.callconv == f.callconv
                    && owner.stack_align == f.stack_align
                    && params().eq(f.params.iter().copied()))
            }
            _ => false,
        };
        if !matches || owner.is_varargs || owner.ret != call.ty {
            self.sema.err(
                self.file,
                span,
                "unable to perform tail call: type of function being called does not match type of calling function",
            );
            return self.void_expr(span);
        }
        // As in Zig's handleTailCall, control leaves the enclosing runtime
        // function directly, without a break from an inline block or any
        // deferred statements after the call.
        HirExpr {
            kind: HirExprKind::Return(Some(Box::new(call))),
            ty: TypeId::NORETURN,
            span,
        }
    }

    /// `@call(modifier, f, args)`: the call it stands for. An argument tuple
    /// that contains a call is evaluated once, into a local.
    fn check_call_builtin(
        &mut self,
        args: &[ExprId],
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        let &[modifier, callee, tuple] = args else {
            let msg = "`@call` takes a modifier, a function and an argument tuple";
            self.sema.err(self.file, span, msg);
            return self.void_expr(span);
        };
        let args = [modifier, callee, tuple];
        let at = self.expr_span(modifier);
        let cv = self.option_operand(modifier, options::CALL_MODIFIER);
        let Some(m) = cv.and_then(|cv| self.sema.call_modifier(self.file, at, &cv)) else {
            return self.void_expr(span);
        };
        if self.sema.tuple_literal_elems(self.file, tuple).is_some() {
            let node = (self.sema).call_builtin_node(self.file, (args, span.start), 0, false, m);
            return self.check_modified_call(node, m, target_ty, span);
        }
        let bound = self.sema.files[self.file.0 as usize]
            .ast
            .any_expr(tuple, |k| {
                matches!(k, ExprKind::Call { .. } | ExprKind::BuiltinCall { .. })
            });
        let h = self.check_expr(tuple, None);
        let len = match self.sema.types.get(h.ty) {
            TypeKind::Struct(s) if s.is_tuple => s.fields.len(),
            _ => {
                let name = self.sema.types.type_name(h.ty);
                let msg = format!("`@call` takes an argument tuple, not `{name}`");
                self.sema.err(self.file, span, msg);
                return self.void_expr(span);
            }
        };
        if !bound {
            let node = (self.sema).call_builtin_node(self.file, (args, span.start), len, false, m);
            return self.check_modified_call(node, m, target_ty, span);
        }
        self.scopes.push(Scope::new());
        let lid = self.alloc_local(String::from(CALL_ARGS), h.ty, false, None, span);
        let entry = LocalEntry::Runtime {
            id: lid,
            ty: h.ty,
            comptime_val: None,
        };
        self.bind_local(String::from(CALL_ARGS), entry);
        let node = (self.sema).call_builtin_node(self.file, (args, span.start), len, true, m);
        let call = self.check_modified_call(node, m, target_ty, span);
        self.scopes.pop();
        let ty = call.ty;
        let init = HirStmt::InitLocal {
            local: lid,
            value: Some(h),
            span,
        };
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![init],
                result: Some(Box::new(call)),
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    /// The `else` branch `e` of a loop labeled `label`. A `break :label`
    /// there leaves the loop and an unlabeled `break` an enclosing loop, so
    /// the branch is checked in a labeled scope that is not a loop scope.
    /// Returns the branch and, when it breaks to the label, the label's id
    /// and break type, for `labeled_value` around the loop.
    fn check_loop_else(
        &mut self,
        label: Option<&str>,
        e: ExprId,
        rl: &ResultLoc,
        is_statement: bool,
        break_ty: Option<TypeId>,
    ) -> (HirExpr, Option<(u32, LabelBreaks)>) {
        let Some(name) = label else {
            return (self.check_loop_else_value(e, rl, is_statement), None);
        };
        let id = self.sema.fresh_label();
        let mut sc = Scope::new();
        sc.label = Some((String::from(name), id));
        (sc.break_rl, sc.break_ty) = (rl.clone(), break_ty);
        self.scopes.push(sc);
        let h = self.check_loop_else_value(e, rl, is_statement);
        let sc = self.scopes.pop().unwrap();
        (
            h,
            (sc.breaks > 0).then_some((id, (sc.break_ty, sc.break_at))),
        )
    }

    /// The value of a loop's `else` branch `e`, which a loop statement does
    /// not use.
    fn check_loop_else_value(&mut self, e: ExprId, rl: &ResultLoc, is_statement: bool) -> HirExpr {
        let h = self.check_expr_rl(e, rl);
        if is_statement {
            let span = self.expr_span(e);
            self.sema.ensure_result_used(self.file, span, h.ty);
        }
        self.check_branch(e, h, rl.ty())
    }

    /// `res`, the loop the `else` branch of which breaks as `brk` says.
    fn loop_with_else_breaks(
        &mut self,
        res: HirExpr,
        brk: Option<(u32, LabelBreaks)>,
        elems: bool,
        span: Span,
    ) -> HirExpr {
        match brk {
            Some((id, ty)) => self.labeled_value(id, ty, res, elems, span),
            None => res,
        }
    }

    /// The block labeled `id` that yields `res` and the values of the breaks
    /// to it, which have the type `break_ty`, joined element by element when
    /// `elems`.
    fn labeled_value(
        &mut self,
        id: u32,
        (break_ty, break_at): LabelBreaks,
        res: HirExpr,
        elems: bool,
        span: Span,
    ) -> HirExpr {
        let diverges = res.ty == TypeId::NORETURN;
        let (file, at) = (self.file, Some(res.span));
        let ty = match break_ty {
            Some(b) if !diverges => {
                (self.sema).peer_type_in(file, span, (b, break_at), (res.ty, at), elems)
            }
            Some(b) => b,
            None if diverges => TypeId::VOID,
            None => res.ty,
        };
        let brk = |value| HirExpr {
            kind: HirExprKind::Break { label: id, value },
            ty: TypeId::NORETURN,
            span,
        };
        let mut stmts = Vec::new();
        if diverges || ty == TypeId::VOID {
            stmts.push(HirStmt::Expr(res));
            if !diverges {
                stmts.push(HirStmt::Expr(brk(None)));
            }
        } else {
            stmts.push(HirStmt::Expr(brk(Some(Box::new(res)))));
        }
        if ty != TypeId::VOID {
            self.coerce_breaks_in_stmts(&mut stmts, id, ty);
        }
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: Some(id),
                stmts,
                result: None,
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    /// The type of a loop whose scope was `sc`: the peer type of its `break`
    /// operands and its `else`, a run-time one when that is a comptime
    /// number. An unrolled loop whose last iteration jumps out of it with no
    /// `break` to it does not complete.
    fn loop_result_type(
        &mut self,
        sc: &Scope,
        exited: bool,
        else_hir: Option<&HirExpr>,
        span: Span,
    ) -> TypeId {
        let break_ty = sc.break_ty;
        if exited && sc.breaks == 0 {
            return TypeId::NORETURN;
        }
        let Some(bt) = break_ty else {
            return match else_hir {
                Some(e) if e.ty != TypeId::NORETURN || sc.breaks == 0 => e.ty,
                _ => TypeId::VOID,
            };
        };
        let value = else_hir.filter(|e| e.ty != TypeId::NORETURN);
        let (file, at, elems) = (self.file, sc.break_at, sc.break_rl.elems());
        let ty = match value {
            Some(e) => {
                (self.sema).peer_type_in(file, e.span, (bt, at), (e.ty, Some(e.span)), elems)
            }
            None => bt,
        };
        if sc.breaks + u32::from(value.is_some()) > 1 && self.sema.comptime_only(ty) {
            self.err_runtime_merge(ty, span, None);
        }
        ty
    }

    /// Whether the unrolled iteration `body` leaves the loop of scope `sidx`
    /// on every path: it ends in a jump out, and no `continue` beyond the
    /// scope's `conts` before it reaches the next iteration at run time.
    fn leaves_iteration(&self, body: &HirExpr, iter_lid: u32, sidx: usize, conts: u32) -> bool {
        self.scopes[sidx].continues == conts && leaves_inline_iteration(body, iter_lid)
    }

    /// The operand of the one `break` to `id` in `stmts`, taken out when
    /// it is a comptime number or known: Zig yields a comptime-known sole merge after its block,
    /// whose `break` then gives `{}`.
    fn take_sole_break(&mut self, stmts: &mut [HirStmt], id: u32) -> Option<HirExpr> {
        let mut taken = None;
        let mut take = |s: &mut Self, v: Option<HirExpr>, _| match v {
            Some(v) if comptime_number(v.ty) || s.known_value(&v).is_some() => {
                taken = Some(v);
                None
            }
            v => v,
        };
        self.map_breaks_in_stmts(stmts, id, &mut take);
        taken
    }

    /// `take_sole_break` over the expressions `bodies`.
    fn take_sole_break_in<'b>(
        &mut self,
        bodies: impl Iterator<Item = &'b mut HirExpr>,
        id: u32,
        span: Span,
    ) -> Option<HirExpr> {
        let mut taken = None;
        for body in bodies {
            let mut stmts = [HirStmt::Expr(core::mem::replace(
                body,
                self.void_expr(span),
            ))];
            taken = taken.or_else(|| self.take_sole_break(&mut stmts, id));
            let [HirStmt::Expr(b)] = stmts else {
                unreachable!("one expression statement")
            };
            *body = b;
        }
        taken
    }

    /// The comptime number or known value of the one merge of the loop
    /// `lid`, taken out: the `else` value when nothing breaks out of the
    /// loop, or the one `break` operand when the loop does not complete.
    /// As Zig's block with one merge, the loop yields `{}` and the value
    /// follows it. The `break`s in an `else` are merges too.
    fn take_loop_merge(
        &mut self,
        sc: &Scope,
        lid: u32,
        stmts: &mut [HirStmt],
        else_hir: Option<&mut HirExpr>,
        else_breaks: bool,
    ) -> Option<HirExpr> {
        let completes = else_hir.as_ref().is_some_and(|e| e.ty != TypeId::NORETURN);
        match (sc.breaks, else_hir) {
            _ if else_breaks => None,
            (0, Some(e)) if completes => take_constant(e),
            (1, _) if !completes => self.take_sole_break(stmts, lid),
            _ => None,
        }
    }

    /// The literal of a number or `bool` type `e` yields after its control
    /// flow: `e` itself, or the result of an unlabeled block that yields one.
    fn known_value(&self, e: &HirExpr) -> Option<TypedComptime> {
        let types = &self.sema.types;
        match &e.kind {
            HirExprKind::Block(b) if b.label.is_none() => self.known_value(b.result.as_deref()?),
            HirExprKind::Comptime(v) => Some(TypedComptime::new(e.ty, v.clone())),
            _ if !(types.is_int(e.ty) || types.is_float(e.ty) || e.ty == TypeId::BOOL) => None,
            kind => literal_val(kind).map(|v| TypedComptime::new(e.ty, v)),
        }
    }

    /// The `{}` that an `else`-less loop yields when it completes, if its
    /// `break`s or its result type make that a value to merge.
    fn loop_completion(&mut self, sc: &Scope, span: Span) -> Option<HirExpr> {
        sc.break_ty.filter(|&t| t != TypeId::VOID)?;
        let t = self.result_type(sc.break_rl.ty());
        self.void_under(t, span)
    }

    fn loop_peer_type(
        &mut self,
        lid: u32,
        sc: &Scope,
        body: &mut HirExpr,
        else_hir: &mut Option<Box<HirExpr>>,
        span: Span,
    ) -> TypeId {
        let break_ty = sc.break_ty;
        let ty = self.loop_result_type(sc, false, else_hir.as_deref(), span);
        if let Some(e) = else_hir.take() {
            let e = match e.ty == ty || e.ty == TypeId::NORETURN {
                true => *e,
                false => self.coerce_hir(*e, ty),
            };
            *else_hir = Some(Box::new(e));
        }
        if break_ty.is_some() {
            self.coerce_breaks_in_expr(body, lid, ty);
        }
        ty
    }

    fn coerce_breaks_in_stmts(&mut self, stmts: &mut [HirStmt], target_lid: u32, dst_ty: TypeId) {
        self.map_breaks_in_stmts(stmts, target_lid, &mut Self::coerce_break_operand(dst_ty));
    }

    fn coerce_breaks_in_expr(&mut self, expr: &mut HirExpr, target_lid: u32, dst_ty: TypeId) {
        self.map_breaks_in_expr(expr, target_lid, &mut Self::coerce_break_operand(dst_ty));
    }

    /// A `break` operand coerced to `dst_ty`; a `break` with none gives `{}`.
    fn coerce_break_operand(
        dst_ty: TypeId,
    ) -> impl FnMut(&mut Self, Option<HirExpr>, Span) -> Option<HirExpr> {
        move |s, v, span| {
            let v = v.unwrap_or_else(|| s.void_expr(span));
            Some(s.coerce_hir(v, dst_ty))
        }
    }

    /// Replaces the operand of each `break` to `target_lid` in `stmts` with
    /// what `f` makes of it.
    fn map_breaks_in_stmts(
        &mut self,
        stmts: &mut [HirStmt],
        target_lid: u32,
        f: &mut BreakOperandFn<'a, '_>,
    ) {
        for s in stmts {
            match s {
                HirStmt::InitLocal { value: Some(e), .. } | HirStmt::Expr(e) => {
                    self.map_breaks_in_expr(e, target_lid, f)
                }
                HirStmt::Assign { lhs, rhs, .. } => {
                    self.map_breaks_in_expr(lhs, target_lid, f);
                    self.map_breaks_in_expr(rhs, target_lid, f);
                }
                HirStmt::InitLocal { value: None, .. } | HirStmt::SourceFile(_) => {}
            }
        }
    }

    /// `map_breaks_in_stmts` over the expression `expr`, through every
    /// subexpression: a `break` may sit in any operand, and an operand of a
    /// `break` may hold `break`s to the same label, as the loop `else` that
    /// `labeled_value` puts a block around does.
    fn map_breaks_in_expr(
        &mut self,
        expr: &mut HirExpr,
        target_lid: u32,
        f: &mut BreakOperandFn<'a, '_>,
    ) {
        expr.for_each_child_mut(&mut |e| self.map_breaks_in_expr(e, target_lid, f));
        let span = expr.span;
        if let HirExprKind::Break { label, value } = &mut expr.kind
            && *label == target_lid
        {
            *value = f(self, value.take().map(|v| *v), span).map(Box::new);
        }
    }

    /// Reports a payload capture on a condition of type `ty`, which is
    /// neither an optional nor an error union, and whether there is one.
    fn check_payload_cond(
        &mut self,
        ty: TypeId,
        capture: Option<&Capture>,
        else_capture: Option<&Capture>,
        cond_expr: ExprId,
    ) -> bool {
        let want = match (capture, else_capture) {
            (_, Some(_)) => "error union",
            (Some(_), None) => "optional",
            (None, None) => return false,
        };
        let at = self.sema.files[self.file.0 as usize]
            .ast
            .expr(cond_expr)
            .span;
        let msg = format!(
            "expected {want} type, found `{}`",
            self.sema.types.type_name(ty)
        );
        self.sema.err(self.file, at, msg);
        true
    }

    /// Whether the optional, or with `c_ptr` the C pointer, `v` is not null.
    fn non_null_hir(&self, v: HirExpr, c_ptr: bool, span: Span) -> HirExpr {
        let kind = if c_ptr {
            let addr = HirExprKind::Cast {
                kind: HirCastKind::PtrToInt,
                operand: Box::new(v),
            };
            let lhs = Box::new(HirExpr {
                kind: addr,
                ty: TypeId::USIZE,
                span,
            });
            let rhs = Box::new(HirExpr {
                kind: HirExprKind::Int(0),
                ty: TypeId::USIZE,
                span,
            });
            HirExprKind::Binary {
                op: HirBinOp::Ne,
                lhs,
                rhs,
            }
        } else {
            HirExprKind::OptionalIsSome(Box::new(v))
        };
        HirExpr {
            kind,
            ty: TypeId::BOOL,
            span,
        }
    }

    /// The payload of the optional, or with `c_ptr` the C pointer, `v`.
    fn payload_hir(&self, v: HirExpr, inner: TypeId, c_ptr: bool, span: Span) -> HirExpr {
        match c_ptr {
            true => v,
            false => HirExpr {
                kind: HirExprKind::OptionalUnwrap {
                    base: Box::new(v),
                    checked: false,
                },
                ty: inner,
                span,
            },
        }
    }

    /// Reports a run-time branch on `cond` that merges two or more `results`
    /// of the comptime-only type `ty`, as Zig does: such a value exists only
    /// at comptime.
    fn check_runtime_merge(
        &mut self,
        ty: TypeId,
        results: impl IntoIterator<Item = bool>,
        cond: ExprId,
        span: Span,
    ) {
        if results.into_iter().filter(|&r| r).count() < 2 || !self.sema.comptime_only(ty) {
            return;
        }
        let cond_span = self.sema.files[self.file.0 as usize].ast.expr(cond).span;
        self.err_runtime_merge(ty, span, Some(cond_span));
    }

    /// Reports the merge at `span` of values of the comptime-only type `ty`,
    /// which only comptime control flow may choose between.
    fn err_runtime_merge(&mut self, ty: TypeId, span: Span, flow: Option<Span>) {
        let name = self.sema.types.type_name(ty);
        let msg = format!("value with comptime-only type `{name}` depends on runtime control flow");
        let notes = (flow.into_iter())
            .map(|at| (at, String::from("runtime control flow here")))
            .collect();
        self.sema.err_with_notes(self.file, span, &msg, notes);
    }

    /// An `if` whose condition is comptime-known analyzes only the branch
    /// it takes; `None` when the condition is not comptime-known.
    #[allow(clippy::too_many_arguments)]
    fn check_comptime_if(
        &mut self,
        cond_expr: ExprId,
        capture: Option<&Capture>,
        then_expr: ExprId,
        else_capture: Option<&Capture>,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        span: Span,
    ) -> Option<HirExpr> {
        let cv = (self.try_eval_comptime(cond_expr, None))
            .filter(|v| !self.sema.null_unknown(&v.val))?;
        let cv = self.sema.capture_condition(cv, capture);
        match self.sema.types.get(cv.ty).clone() {
            TypeKind::Bool => {
                let cspan = self.sema.files[self.file.0 as usize]
                    .ast
                    .expr(cond_expr)
                    .span;
                let taken = self
                    .sema
                    .comptime_cond(self.file, cspan, &cv)
                    .unwrap_or(false);
                Some(if taken {
                    self.check_expr_rl(then_expr, rl)
                } else if let Some(ee) = else_expr {
                    self.check_expr_rl(ee, rl)
                } else {
                    self.void_expr(span)
                })
            }
            TypeKind::ErrorUnion { err, payload } => {
                let pick = match cv.val {
                    ComptimeVal::ErrorUnion(Ok(v)) => Some((Some(then_expr), capture, payload, *v)),
                    ComptimeVal::ErrorUnion(Err(c)) | ComptimeVal::Error(c) => {
                        Some((else_expr, else_capture, err, ComptimeVal::Error(c)))
                    }
                    _ => None,
                };
                let (taken, bind, ty, val) = pick?;
                let Some(taken) = taken else {
                    return Some(self.void_expr(span));
                };
                self.scopes.push(Scope::new());
                if let Some(cap) = bind {
                    let v = self
                        .sema
                        .bind_payload(cap.is_ptr, None, (cv.ty, None), ty, val);
                    self.bind_local(cap.name.clone(), LocalEntry::Comptime(v));
                }
                let res = self.check_expr_rl(taken, rl);
                self.scopes.pop();
                Some(res)
            }
            TypeKind::Optional(inner_ty) => Some(match cv.val {
                ComptimeVal::Optional(Some(inner)) => {
                    self.scopes.push(Scope::new());
                    if let Some(cap) = capture {
                        let v = self.sema.bind_payload(
                            cap.is_ptr,
                            None,
                            (cv.ty, None),
                            inner_ty,
                            *inner,
                        );
                        self.bind_local(cap.name.clone(), LocalEntry::Comptime(v));
                    }
                    let res = self.check_expr_rl(then_expr, rl);
                    self.scopes.pop();
                    res
                }
                _ => {
                    if let Some(ee) = else_expr {
                        self.check_expr_rl(ee, rl)
                    } else {
                        self.void_expr(span)
                    }
                }
            }),
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check_if(
        &mut self,
        cond_expr: ExprId,
        capture: Option<&Capture>,
        then_expr: ExprId,
        else_capture: Option<&Capture>,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        span: Span,
    ) -> HirExpr {
        if let Some(h) = self.check_comptime_if(
            cond_expr,
            capture,
            then_expr,
            else_capture,
            else_expr,
            rl,
            span,
        ) {
            return h;
        }
        let (target_ty, elems) = (rl.ty(), rl.elems());

        let cond = self.check_expr(cond_expr, None);
        // A condition analysis folded, such as an `and` its comptime-known
        // left operand decides, selects one branch.
        if let Some(taken) = known_bool(&cond) {
            let branch = if taken {
                self.check_expr_rl(then_expr, rl)
            } else if let Some(ee) = else_expr {
                self.check_expr_rl(ee, rl)
            } else {
                self.void_expr(span)
            };
            return after_effects(cond, branch);
        }
        // A C pointer's payload is the pointer, known not null.
        let c_ptr = capture.is_some() && self.sema.types.is_c_ptr(cond.ty);
        let kind = match c_ptr {
            true => TypeKind::Optional(cond.ty),
            false => self.sema.types.get(cond.ty).clone(),
        };
        match kind {
            TypeKind::Optional(inner_ty) => {
                // `if (opt) |val|` or `if (opt) |*ptr|`
                let is_ptr_cap = capture.is_some_and(|c| c.is_ptr);
                let (cond_bool, opt_ref_expr, init_stmt) = if is_ptr_cap {
                    let opt_addr = HirExpr {
                        kind: HirExprKind::AddrOf(Box::new(cond.clone())),
                        ty: self.sema.types.intern_one_ptr(cond.ty, false),
                        span,
                    };
                    let ploc =
                        self.alloc_local(String::from("__optp"), opt_addr.ty, false, None, span);
                    let deref = HirExpr {
                        kind: HirExprKind::Deref(Box::new(HirExpr {
                            kind: HirExprKind::Local(ploc),
                            ty: opt_addr.ty,
                            span,
                        })),
                        ty: cond.ty,
                        span,
                    };
                    let cbool = self.non_null_hir(deref.clone(), c_ptr, span);
                    (
                        cbool,
                        deref,
                        HirStmt::InitLocal {
                            local: ploc,
                            value: Some(opt_addr),
                            span,
                        },
                    )
                } else {
                    let tmp = self.alloc_local(String::from("__opt"), cond.ty, false, None, span);
                    let lref = HirExpr {
                        kind: HirExprKind::Local(tmp),
                        ty: cond.ty,
                        span,
                    };
                    let cbool = self.non_null_hir(lref.clone(), c_ptr, span);
                    (
                        cbool,
                        lref,
                        HirStmt::InitLocal {
                            local: tmp,
                            value: Some(cond),
                            span,
                        },
                    )
                };

                // As for an error union's, the branch a `?noreturn` never
                // takes is not analyzed.
                let never_some = inner_ty == TypeId::NORETURN;
                self.scopes.push(Scope::new());
                let mut then_stmts = Vec::new();
                if let Some(cap) = capture
                    && cap.name != "_"
                    && !never_some
                {
                    let unwrap = self.payload_hir(opt_ref_expr, inner_ty, c_ptr, span);
                    let (cap_ty, cap_init) = if cap.is_ptr {
                        let pty = self.sema.types.intern_one_ptr(inner_ty, false);
                        (
                            pty,
                            HirExpr {
                                kind: HirExprKind::AddrOf(Box::new(unwrap)),
                                ty: pty,
                                span,
                            },
                        )
                    } else {
                        (inner_ty, unwrap)
                    };
                    let cloc = self.alloc_local(cap.name.clone(), cap_ty, false, None, cap.span);
                    self.bind_local(
                        cap.name.clone(),
                        LocalEntry::Runtime {
                            id: cloc,
                            ty: cap_ty,
                            comptime_val: None,
                        },
                    );
                    then_stmts.push(HirStmt::InitLocal {
                        local: cloc,
                        value: Some(cap_init),
                        span: cap.span,
                    });
                }
                let then_body = match never_some {
                    true => self.unreachable_expr(span),
                    false => self.check_expr_rl(then_expr, rl),
                };
                let then_body = self.check_branch(then_expr, then_body, target_ty);
                self.scopes.pop();

                let eb = match else_expr {
                    Some(ee) => {
                        let eb = self.check_expr_rl(ee, rl);
                        self.check_branch(ee, eb, target_ty)
                    }
                    None => self.void_expr(span),
                };
                let then_at = Some(self.expr_span(then_expr));
                let else_at = else_expr.map(|e| self.expr_span(e));
                let p = self.merge_in(
                    target_ty,
                    span,
                    (then_body.ty, then_at),
                    (eb.ty, else_at),
                    elems,
                );
                let merged = [then_body.ty, eb.ty].map(|t| t != TypeId::NORETURN);
                self.check_runtime_merge(target_ty.unwrap_or(p), merged, cond_expr, span);
                let res_ty = target_ty.unwrap_or(p);
                let then_coerced = self.coerce_hir(then_body, res_ty);
                let else_coerced = Some(self.coerce_hir(eb, res_ty));
                let then_wrapped = HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: then_stmts,
                        result: Some(Box::new(then_coerced)),
                        ty: res_ty,
                        span,
                    }),
                    ty: res_ty,
                    span,
                };
                HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: vec![init_stmt],
                        result: Some(Box::new(HirExpr {
                            kind: HirExprKind::If {
                                cond: Box::new(cond_bool),
                                then_expr: Box::new(then_wrapped),
                                else_expr: else_coerced.map(Box::new),
                            },
                            ty: res_ty,
                            span,
                        })),
                        ty: res_ty,
                        span,
                    }),
                    ty: res_ty,
                    span,
                }
            }
            TypeKind::ErrorUnion {
                err: err_ty,
                payload,
            } => {
                // `|*v|` points into the operand, which is held by reference.
                let is_ptr_cap = capture.is_some_and(|c| c.is_ptr);
                let eu_ty = cond.ty;
                let held = match is_ptr_cap {
                    true => HirExpr {
                        ty: self.sema.types.intern_one_ptr(eu_ty, false),
                        kind: HirExprKind::AddrOf(Box::new(cond)),
                        span,
                    },
                    false => cond,
                };
                let tmp = self.alloc_local(String::from("__eu"), held.ty, false, None, span);
                let mut lref = HirExpr {
                    kind: HirExprKind::Local(tmp),
                    ty: held.ty,
                    span,
                };
                if is_ptr_cap {
                    lref = HirExpr {
                        kind: HirExprKind::Deref(Box::new(lref)),
                        ty: eu_ty,
                        span,
                    };
                }
                let err_code = HirExpr {
                    kind: HirExprKind::ErrorUnionCode(Box::new(lref.clone())),
                    ty: err_ty,
                    span,
                };
                let is_ok = HirExpr {
                    kind: HirExprKind::Binary {
                        op: HirBinOp::Eq,
                        lhs: Box::new(HirExpr {
                            kind: HirExprKind::Cast {
                                kind: HirCastKind::IntToInt,
                                operand: Box::new(err_code.clone()),
                            },
                            ty: TypeId::U16,
                            span,
                        }),
                        rhs: Box::new(HirExpr {
                            kind: HirExprKind::Int(0),
                            ty: TypeId::U16,
                            span,
                        }),
                    },
                    ty: TypeId::BOOL,
                    span,
                };

                // A branch the operand's type rules out is not analyzed: the
                // payload of a `!noreturn`, the error of an empty error set.
                let never_ok = payload == TypeId::NORETURN;
                let never_err = self.sema.error_set_empty(err_ty);
                self.scopes.push(Scope::new());
                let mut then_stmts = Vec::new();
                if let Some(cap) = capture
                    && cap.name != "_"
                    && !never_ok
                {
                    let mut value = HirExpr {
                        kind: HirExprKind::ErrorUnionPayload(Box::new(lref)),
                        ty: payload,
                        span,
                    };
                    if cap.is_ptr {
                        value = HirExpr {
                            ty: self.sema.types.intern_one_ptr(payload, false),
                            kind: HirExprKind::AddrOf(Box::new(value)),
                            span,
                        };
                    }
                    let cty = value.ty;
                    let cloc = self.alloc_local(cap.name.clone(), cty, false, None, cap.span);
                    self.bind_local(
                        cap.name.clone(),
                        LocalEntry::Runtime {
                            id: cloc,
                            ty: cty,
                            comptime_val: None,
                        },
                    );
                    then_stmts.push(HirStmt::InitLocal {
                        local: cloc,
                        value: Some(value),
                        span: cap.span,
                    });
                }
                let then_body = match never_ok {
                    true => self.unreachable_expr(span),
                    false => self.check_expr_rl(then_expr, rl),
                };
                let then_body = self.check_branch(then_expr, then_body, target_ty);
                self.scopes.pop();

                let else_body = else_expr.map(|ee| {
                    if never_err {
                        return (Vec::new(), self.unreachable_expr(span));
                    }
                    self.scopes.push(Scope::new());
                    let mut estmts = Vec::new();
                    if let Some(ec) = else_capture
                        && ec.name != "_"
                    {
                        let eloc = self.alloc_local(ec.name.clone(), err_ty, false, None, ec.span);
                        self.bind_local(
                            ec.name.clone(),
                            LocalEntry::Runtime {
                                id: eloc,
                                ty: err_ty,
                                comptime_val: None,
                            },
                        );
                        estmts.push(HirStmt::InitLocal {
                            local: eloc,
                            value: Some(err_code),
                            span: ec.span,
                        });
                    }
                    let then_at = Some(self.expr_span(then_expr));
                    let name = else_capture.map(|c| c.name.as_str());
                    let eb = self.check_err_handler(ee, name, (then_body.ty, then_at), rl);
                    let eb = self.check_branch(ee, eb, target_ty);
                    self.scopes.pop();
                    (estmts, eb)
                });
                let (estmts, eb) = else_body.unwrap_or_else(|| (Vec::new(), self.void_expr(span)));
                let then_at = Some(self.expr_span(then_expr));
                let else_at = else_expr.map(|e| self.expr_span(e));
                let res_ty = match target_ty {
                    Some(t) => t,
                    None => (self.sema).peer_type_in(
                        self.file,
                        span,
                        (then_body.ty, then_at),
                        (eb.ty, else_at),
                        elems,
                    ),
                };
                let merged = [then_body.ty, eb.ty].map(|t| t != TypeId::NORETURN);
                self.check_runtime_merge(res_ty, merged, cond_expr, span);
                let then_c = self.coerce_hir(then_body, res_ty);
                let then_wrapped = HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: then_stmts,
                        result: Some(Box::new(then_c)),
                        ty: res_ty,
                        span,
                    }),
                    ty: res_ty,
                    span,
                };
                let ebc = self.coerce_hir(eb, res_ty);
                let else_wrapped = Some(Box::new(HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: estmts,
                        result: Some(Box::new(ebc)),
                        ty: res_ty,
                        span,
                    }),
                    ty: res_ty,
                    span,
                }));
                HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: vec![HirStmt::InitLocal {
                            local: tmp,
                            value: Some(held),
                            span,
                        }],
                        result: Some(Box::new(HirExpr {
                            kind: HirExprKind::If {
                                cond: Box::new(is_ok),
                                then_expr: Box::new(then_wrapped),
                                else_expr: else_wrapped,
                            },
                            ty: res_ty,
                            span,
                        })),
                        ty: res_ty,
                        span,
                    }),
                    ty: res_ty,
                    span,
                }
            }
            _ => {
                if self.check_payload_cond(cond.ty, capture, else_capture, cond_expr) {
                    return self.void_expr(span);
                }
                let then_b = self.check_expr_rl(then_expr, rl);
                let then_b = self.check_branch(then_expr, then_b, target_ty);
                let eb = match else_expr {
                    Some(ee) => {
                        let eb = self.check_expr_rl(ee, rl);
                        self.check_branch(ee, eb, target_ty)
                    }
                    None => self.void_expr(span),
                };
                let then_at = Some(self.expr_span(then_expr));
                let else_at = else_expr.map(|e| self.expr_span(e));
                let p = self.merge_in(
                    target_ty,
                    span,
                    (then_b.ty, then_at),
                    (eb.ty, else_at),
                    elems,
                );
                let merged = [then_b.ty, eb.ty].map(|t| t != TypeId::NORETURN);
                self.check_runtime_merge(target_ty.unwrap_or(p), merged, cond_expr, span);
                let res_ty = match target_ty {
                    Some(tt) if !self.sema.comptime_only(tt) => tt,
                    _ => p,
                };
                let then_c = self.coerce_hir(then_b, res_ty);
                let else_c = self.coerce_hir(eb, res_ty);
                HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(cond),
                        then_expr: Box::new(then_c),
                        else_expr: Some(Box::new(else_c)),
                    },
                    ty: res_ty,
                    span,
                }
            }
        }
    }

    /// A capturing loop's body and continue expression, unreachable and not
    /// analyzed when `never` says the payload's type is `noreturn`.
    fn loop_body(
        &mut self,
        never: bool,
        body_expr: ExprId,
        cont_expr: Option<ExprId>,
        cont: &mut Option<Box<HirExpr>>,
        span: Span,
    ) -> HirExpr {
        if never {
            *cont = cont_expr.map(|_| Box::new(self.unreachable_expr(span)));
            return self.unreachable_expr(span);
        }
        let body = self.check_unused(body_expr);
        *cont = cont_expr.map(|ce| Box::new(self.check_unused(ce)));
        body
    }

    #[allow(clippy::too_many_arguments)]
    fn check_while(
        &mut self,
        label: Option<&str>,
        is_inline: bool,
        cond_expr: ExprId,
        capture: Option<&Capture>,
        cont_expr: Option<ExprId>,
        body_expr: ExprId,
        else_capture: Option<&Capture>,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        is_statement: bool,
        span: Span,
    ) -> HirExpr {
        let target_ty = rl.ty();
        if is_inline {
            let lid = self.sema.fresh_label();
            let mut sc = Scope::new();
            sc.is_loop = true;
            sc.loop_id = Some(lid);
            (sc.break_rl, sc.break_ty) = (rl.clone(), target_ty);
            if let Some(name) = label {
                sc.label = Some((String::from(name), lid));
            }
            let outer_scope_idx = self.scopes.len();
            self.scopes.push(sc);
            let mut stmts = Vec::new();
            let mut exited = false;
            let cspan = self.sema.files[self.file.0 as usize]
                .ast
                .expr(cond_expr)
                .span;
            // A failed analysis unrolls no further: Zig abandons it at its
            // first error.
            while self.sema.unit_failed != Some(true) {
                self.sema.eval_steps += 1;
                if self.sema.eval_steps > self.sema.eval_quota {
                    self.sema.err(
                        self.file,
                        cspan,
                        "comptime evaluation exceeded branch quota",
                    );
                    break;
                }
                let Some(cv) = self.eval_comptime_checked(cond_expr, None, cspan) else {
                    break;
                };
                if self.sema.null_unknown(&cv.val) {
                    let msg = "unable to resolve comptime value";
                    self.sema.err(self.file, cspan, msg);
                    break;
                }
                let (keep, cap_val) = match self.sema.types.get(cv.ty).clone() {
                    TypeKind::Optional(inner_ty) => match cv.val {
                        ComptimeVal::Optional(Some(v)) => {
                            (true, Some(TypedComptime::new(inner_ty, *v)))
                        }
                        _ => (false, None),
                    },
                    _ => match self.sema.comptime_cond(self.file, cspan, &cv) {
                        Some(b) => (b, None),
                        None => break,
                    },
                };
                if !keep {
                    break;
                }
                let iter_lid = self.sema.fresh_label();
                self.scopes[outer_scope_idx].inline_continue_label = Some(iter_lid);
                self.scopes.push(Scope::new());
                if let (Some(cap), Some(val)) = (capture, cap_val.clone())
                    && cap.name != "_"
                {
                    self.bind_local(cap.name.clone(), LocalEntry::Comptime(val));
                }
                let mut iter_stmts = Vec::new();
                let conts = self.scopes[outer_scope_idx].continues;
                let bh = self.check_unused(body_expr);
                exited = self.leaves_iteration(&bh, iter_lid, outer_scope_idx, conts);
                if bh.ty != TypeId::VOID || !matches!(bh.kind, HirExprKind::Void) {
                    iter_stmts.push(HirStmt::Expr(bh));
                }
                let sidx = self.scopes.len() - 1;
                self.emit_defers_from(sidx, &mut iter_stmts);
                self.scopes.pop();
                if !iter_stmts.is_empty() {
                    stmts.push(HirStmt::Expr(HirExpr {
                        kind: HirExprKind::Block(HirBlock {
                            label: Some(iter_lid),
                            stmts: iter_stmts,
                            result: None,
                            ty: TypeId::VOID,
                            span,
                        }),
                        ty: TypeId::VOID,
                        span,
                    }));
                }
                if exited {
                    break;
                }
                if let Some(ce) = cont_expr {
                    self.scopes.push(Scope::new());
                    if let (Some(cap), Some(val)) = (capture, cap_val)
                        && cap.name != "_"
                    {
                        self.bind_local(cap.name.clone(), LocalEntry::Comptime(val));
                    }
                    let ch = self.check_unused(ce);
                    self.scopes.pop();
                    if !matches!(ch.kind, HirExprKind::Void) {
                        stmts.push(HirStmt::Expr(ch));
                    }
                }
            }
            let popped = self.scopes.pop().unwrap();
            let mut else_brk = None;
            let else_hir = else_expr.filter(|_| !exited).map(|ee| {
                let (h, brk) = self.check_loop_else(label, ee, rl, is_statement, popped.break_ty);
                else_brk = brk;
                h
            });
            let mut else_hir = match exited {
                true => else_hir,
                false => else_hir.or_else(|| self.loop_completion(&popped, span)),
            };
            let (eh, eb) = (else_hir.as_mut(), else_brk.is_some());
            if let Some(v) = self.take_loop_merge(&popped, lid, &mut stmts, eh, eb) {
                stmts.extend(else_hir.map(HirStmt::Expr));
                return followed_by(labeled_void(stmts, lid, span), v, span);
            }
            let bty = self.loop_result_type(&popped, exited, else_hir.as_ref(), span);
            if popped.break_ty.is_some() && bty != TypeId::NORETURN {
                self.coerce_breaks_in_stmts(&mut stmts, lid, bty);
            }
            let else_coerced = else_hir.map(|eh| {
                Box::new(if eh.ty != TypeId::NORETURN {
                    self.coerce_hir(eh, bty)
                } else {
                    eh
                })
            });
            let res = HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: Some(lid),
                    stmts,
                    result: else_coerced,
                    ty: bty,
                    span,
                }),
                ty: bty,
                span,
            };
            return self.loop_with_else_breaks(res, else_brk, rl.elems(), span);
        }
        let lid = self.sema.fresh_label();
        let mut sc = Scope::new();
        sc.is_loop = true;
        sc.loop_id = Some(lid);
        (sc.break_rl, sc.break_ty) = (rl.clone(), target_ty);
        if let Some(name) = label {
            sc.label = Some((String::from(name), lid));
        }
        // As AstGen's `whileExpr`, the condition is outside the loop's own
        // `break` and `continue` targets.
        let cond_raw = self.check_expr(cond_expr, None);
        self.scopes.push(sc);
        // A comptime-known false condition leaves the body and the continue
        // expression unanalyzed, as `if` does its branch not taken.
        if matches!(cond_raw.kind, HirExprKind::Bool(false)) {
            self.scopes.pop();
            return match else_expr {
                Some(ee) => self.check_expr_rl(ee, rl),
                None => self.void_expr(span),
            };
        }
        let mut err_else_local: Option<LocalId> = None;
        // The continue expression sees the payload capture, so a capturing
        // arm checks it in the capture's scope.
        let mut cont = None;
        let c_ptr = capture.is_some() && self.sema.types.is_c_ptr(cond_raw.ty);
        let kind = match c_ptr {
            true => TypeKind::Optional(cond_raw.ty),
            false => self.sema.types.get(cond_raw.ty).clone(),
        };
        let (cond_bool, body_wrapped) = match kind {
            TypeKind::Optional(inner_ty) => {
                // `while (opt) |val| : (cont) body` or `while (opt) |*ptr| : (cont) body`
                let cap_is_ptr = capture.is_some_and(|c| c.is_ptr);
                let (assign_and_test, opt_ref_expr) = if cap_is_ptr {
                    let pty = self.sema.types.intern_one_ptr(cond_raw.ty, false);
                    let ploc = self.alloc_local(String::from("__woptp"), pty, false, None, span);
                    let deref = HirExpr {
                        kind: HirExprKind::Deref(Box::new(HirExpr {
                            kind: HirExprKind::Local(ploc),
                            ty: pty,
                            span,
                        })),
                        ty: cond_raw.ty,
                        span,
                    };
                    let test = HirExpr {
                        kind: HirExprKind::Block(HirBlock {
                            label: None,
                            stmts: vec![HirStmt::InitLocal {
                                local: ploc,
                                value: Some(HirExpr {
                                    kind: HirExprKind::AddrOf(Box::new(cond_raw)),
                                    ty: pty,
                                    span,
                                }),
                                span,
                            }],
                            result: Some(Box::new(self.non_null_hir(deref.clone(), c_ptr, span))),
                            ty: TypeId::BOOL,
                            span,
                        }),
                        ty: TypeId::BOOL,
                        span,
                    };
                    (test, deref)
                } else {
                    let tmp =
                        self.alloc_local(String::from("__wopt"), cond_raw.ty, false, None, span);
                    let lref = HirExpr {
                        kind: HirExprKind::Local(tmp),
                        ty: cond_raw.ty,
                        span,
                    };
                    let test = HirExpr {
                        kind: HirExprKind::Block(HirBlock {
                            label: None,
                            stmts: vec![HirStmt::InitLocal {
                                local: tmp,
                                value: Some(cond_raw),
                                span,
                            }],
                            result: Some(Box::new(self.non_null_hir(lref.clone(), c_ptr, span))),
                            ty: TypeId::BOOL,
                            span,
                        }),
                        ty: TypeId::BOOL,
                        span,
                    };
                    (test, lref)
                };
                // A `?noreturn` payload leaves the body and the continue
                // expression unreachable and unanalyzed.
                let never_some = inner_ty == TypeId::NORETURN;
                self.scopes.push(Scope::new());
                let mut bstmts = Vec::new();
                if let Some(cap) = capture
                    && cap.name != "_"
                    && !never_some
                {
                    let unwrap = self.payload_hir(opt_ref_expr, inner_ty, c_ptr, span);
                    let (cap_ty, cap_init) = if cap.is_ptr {
                        let pty = self.sema.types.intern_one_ptr(inner_ty, false);
                        (
                            pty,
                            HirExpr {
                                kind: HirExprKind::AddrOf(Box::new(unwrap)),
                                ty: pty,
                                span,
                            },
                        )
                    } else {
                        (inner_ty, unwrap)
                    };
                    let cloc = self.alloc_local(cap.name.clone(), cap_ty, false, None, cap.span);
                    self.bind_local(
                        cap.name.clone(),
                        LocalEntry::Runtime {
                            id: cloc,
                            ty: cap_ty,
                            comptime_val: None,
                        },
                    );
                    bstmts.push(HirStmt::InitLocal {
                        local: cloc,
                        value: Some(cap_init),
                        span: cap.span,
                    });
                }
                let body = self.loop_body(never_some, body_expr, cont_expr, &mut cont, span);
                self.scopes.pop();
                bstmts.push(HirStmt::Expr(body));
                (
                    assign_and_test,
                    HirExpr {
                        kind: HirExprKind::Block(HirBlock {
                            label: None,
                            stmts: bstmts,
                            result: None,
                            ty: TypeId::VOID,
                            span,
                        }),
                        ty: TypeId::VOID,
                        span,
                    },
                )
            }
            TypeKind::ErrorUnion {
                err: err_ty,
                payload,
            } => {
                // `while (eu) |val| : (cont) body else |err| else_body`
                let tmp = self.alloc_local(String::from("__weu"), cond_raw.ty, false, None, span);
                let eloc = self.alloc_local(String::from("__werr"), err_ty, false, None, span);
                err_else_local = Some(eloc);
                let lref = HirExpr {
                    kind: HirExprKind::Local(tmp),
                    ty: cond_raw.ty,
                    span,
                };
                let assign_and_test = HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        label: None,
                        stmts: vec![
                            HirStmt::InitLocal {
                                local: tmp,
                                value: Some(cond_raw),
                                span,
                            },
                            HirStmt::InitLocal {
                                local: eloc,
                                value: Some(HirExpr {
                                    kind: HirExprKind::ErrorUnionCode(Box::new(lref.clone())),
                                    ty: err_ty,
                                    span,
                                }),
                                span,
                            },
                        ],
                        result: Some(Box::new(HirExpr {
                            kind: HirExprKind::Binary {
                                op: HirBinOp::Eq,
                                lhs: Box::new(HirExpr {
                                    kind: HirExprKind::Cast {
                                        kind: HirCastKind::IntToInt,
                                        operand: Box::new(HirExpr {
                                            kind: HirExprKind::Local(eloc),
                                            ty: err_ty,
                                            span,
                                        }),
                                    },
                                    ty: TypeId::U16,
                                    span,
                                }),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::Int(0),
                                    ty: TypeId::U16,
                                    span,
                                }),
                            },
                            ty: TypeId::BOOL,
                            span,
                        })),
                        ty: TypeId::BOOL,
                        span,
                    }),
                    ty: TypeId::BOOL,
                    span,
                };
                let never_some = payload == TypeId::NORETURN;
                self.scopes.push(Scope::new());
                let mut bstmts = Vec::new();
                if let Some(cap) = capture
                    && cap.name != "_"
                    && !never_some
                {
                    let unwrap = HirExpr {
                        kind: HirExprKind::ErrorUnionPayload(Box::new(lref)),
                        ty: payload,
                        span,
                    };
                    let (cap_ty, cap_init) = if cap.is_ptr {
                        let pty = self.sema.types.intern_one_ptr(payload, false);
                        (
                            pty,
                            HirExpr {
                                kind: HirExprKind::AddrOf(Box::new(unwrap)),
                                ty: pty,
                                span,
                            },
                        )
                    } else {
                        (payload, unwrap)
                    };
                    let cloc = self.alloc_local(cap.name.clone(), cap_ty, false, None, cap.span);
                    self.bind_local(
                        cap.name.clone(),
                        LocalEntry::Runtime {
                            id: cloc,
                            ty: cap_ty,
                            comptime_val: None,
                        },
                    );
                    bstmts.push(HirStmt::InitLocal {
                        local: cloc,
                        value: Some(cap_init),
                        span: cap.span,
                    });
                }
                let body = self.loop_body(never_some, body_expr, cont_expr, &mut cont, span);
                self.scopes.pop();
                bstmts.push(HirStmt::Expr(body));
                (
                    assign_and_test,
                    HirExpr {
                        kind: HirExprKind::Block(HirBlock {
                            label: None,
                            stmts: bstmts,
                            result: None,
                            ty: TypeId::VOID,
                            span,
                        }),
                        ty: TypeId::VOID,
                        span,
                    },
                )
            }
            _ => {
                if self.check_payload_cond(cond_raw.ty, capture, else_capture, cond_expr) {
                    self.scopes.pop();
                    return self.void_expr(span);
                }
                let body = self.check_unused(body_expr);
                (cond_raw, body)
            }
        };

        let cont = cont.or_else(|| cont_expr.map(|ce| Box::new(self.check_unused(ce))));
        let popped = self.scopes.pop().unwrap();
        let mut else_brk = None;
        let else_hir = else_expr.map(|ee| {
            let capture = (else_capture.zip(err_else_local)).filter(|(ec, _)| ec.name != "_");
            if let Some((ec, eloc)) = capture {
                self.scopes.push(Scope::new());
                let ty = self.locals[eloc.0 as usize].ty;
                let entry = LocalEntry::Runtime {
                    id: eloc,
                    ty,
                    comptime_val: None,
                };
                self.bind_local(ec.name.clone(), entry);
            }
            let (eb, brk) = self.check_loop_else(label, ee, rl, is_statement, popped.break_ty);
            if capture.is_some() {
                self.scopes.pop();
            }
            else_brk = brk;
            Box::new(eb)
        });
        // A loop whose condition is `true` and that nothing breaks out of never
        // completes.
        let always = matches!(cond_bool.kind, HirExprKind::Bool(true)) && else_hir.is_none();
        let endless = always && popped.breaks == 0;
        let mut else_hir = match always {
            true => else_hir,
            false => else_hir.or_else(|| self.loop_completion(&popped, span).map(Box::new)),
        };
        let mut body_wrapped = [HirStmt::Expr(body_wrapped)];
        let (eh, eb) = (else_hir.as_deref_mut(), else_brk.is_some());
        let value = self.take_loop_merge(&popped, lid, &mut body_wrapped, eh, eb);
        let [HirStmt::Expr(mut body_wrapped)] = body_wrapped else {
            unreachable!("the loop body is one expression")
        };
        let res_ty = if endless {
            TypeId::NORETURN
        } else if value.is_some() {
            TypeId::VOID
        } else {
            self.loop_peer_type(lid, &popped, &mut body_wrapped, &mut else_hir, span)
        };

        let res = HirExpr {
            kind: HirExprKind::While {
                label: lid,
                cond: Box::new(cond_bool),
                cont,
                body: Box::new(body_wrapped),
                else_expr: else_hir,
            },
            ty: res_ty,
            span,
        };
        if let Some(v) = value {
            return followed_by(res, v, span);
        }
        self.loop_with_else_breaks(res, else_brk, rl.elems(), span)
    }

    /// The comptime-known length of the range `start..end`.
    fn range_len(&mut self, start: ExprId, end: Option<ExprId>) -> Option<u64> {
        let s = self
            .try_eval_comptime(start, Some(TypeId::USIZE))?
            .val
            .as_int()?;
        let e = self
            .try_eval_comptime(end?, Some(TypeId::USIZE))?
            .val
            .as_int()?;
        u64::try_from(e.checked_sub(s)?).ok()
    }

    /// The comptime-known length of the `for` operand `e` of type `ty`: an
    /// array's or vector's, or a comptime-known slice's.
    fn for_operand_len(&mut self, e: ExprId, ty: TypeId) -> Option<u64> {
        match self.sema.types.get(ty).clone() {
            TypeKind::Array(a) => Some(a.len),
            TypeKind::Vector(v) => Some(u64::from(v.len)),
            TypeKind::Pointer(p) if p.size == PtrSize::One => match self.sema.types.get(p.child) {
                TypeKind::Array(a) => Some(a.len),
                _ => None,
            },
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                let cv = self.try_eval_comptime(e, None)?;
                let list = self.sema.extract_val_list(&cv.val)?;
                Some(list.len() as u64)
            }
            _ => None,
        }
    }

    /// Reports `for` operands whose comptime-known lengths `known` differ.
    fn check_for_lens(&mut self, known: &[(Span, u64)], span: Span) -> bool {
        let Some(&(first_at, first)) = known.first() else {
            return true;
        };
        let Some(&(at, n)) = known.iter().find(|&&(_, n)| n != first) else {
            return true;
        };
        let notes = vec![
            (first_at, format!("length {first} here")),
            (at, format!("length {n} here")),
        ];
        let msg = "non-matching for loop lengths";
        self.sema.err_with_notes(self.file, span, msg, notes);
        false
    }

    pub(super) fn expr_span(&self, e: ExprId) -> Span {
        self.sema.files[self.file.0 as usize].ast.expr(e).span
    }

    /// Reports the `for` operand `e` of type `ty`, which is neither indexable
    /// nor a range.
    fn report_for_operand(&mut self, e: ExprId, ty: TypeId) {
        let at = self.expr_span(e);
        let name = self.sema.types.type_name(ty);
        let msg = format!("type `{name}` is not indexable and not a range");
        self.sema.err(self.file, at, msg);
    }

    /// Whether the operand `e` of type `ty` suits its capture: Zig's
    /// `elemPtr` of a by-reference capture takes a pointer operand.
    fn capture_operand_ok(&mut self, e: ExprId, ty: TypeId, cap: Option<&Capture>) -> bool {
        let t = &self.sema.types;
        let Some(cap) = cap.filter(|c| c.is_ptr && !matches!(t.get(ty), TypeKind::Pointer(_)))
        else {
            return true;
        };
        let indexable = matches!(t.get(ty), TypeKind::Array(_) | TypeKind::Vector(_))
            || matches!(t.get(ty), TypeKind::Struct(st) if st.is_tuple);
        let name = t.type_name(ty);
        let msg = format!("pointer capture of non pointer type `{name}`");
        let notes = (indexable.then(|| (self.expr_span(e), "consider using `&` here".into())))
            .into_iter()
            .collect();
        self.sema.err_with_notes(self.file, cap.span, &msg, notes);
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn check_for(
        &mut self,
        label: Option<&str>,
        is_inline: bool,
        inputs: &[ForInput],
        captures: &[Capture],
        body_expr: ExprId,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        is_statement: bool,
        span: Span,
    ) -> HirExpr {
        // Handle `inline for` by unrolling at compile time
        if is_inline {
            return self.unroll_inline_for(
                label,
                inputs,
                captures,
                body_expr,
                else_expr,
                rl,
                is_statement,
                span,
            );
        }
        let target_ty = rl.ty();

        // Desugar runtime `for (in0, in1, ...) |c0, c1, ...| body` into a `While` loop over `__i: usize`
        let mut init_stmts = Vec::new();
        let mut sources = Vec::with_capacity(inputs.len());
        // The length of each operand that has one; the first is the loop's.
        let mut lens: Vec<HirExpr> = Vec::new();
        let mut known = Vec::new();
        // The captures are checked in the body, which a zero length leaves
        // unanalyzed.
        let mut operands = Vec::new();

        for (i, inp) in inputs.iter().enumerate() {
            match inp {
                ForInput::Range { start, end } => {
                    if let Some(n) = self.range_len(*start, *end) {
                        known.push((self.expr_span(*start), n));
                    }
                    let s = self.check_expr(*start, Some(TypeId::USIZE));
                    let s = self.coerce_value(*start, s, TypeId::USIZE);
                    let sloc =
                        self.alloc_local(format!("__fstart{i}"), TypeId::USIZE, false, None, span);
                    init_stmts.push(HirStmt::InitLocal {
                        local: sloc,
                        value: Some(s),
                        span,
                    });
                    if let Some(ee) = end {
                        let e = self.check_expr(*ee, Some(TypeId::USIZE));
                        let e = self.coerce_value(*ee, e, TypeId::USIZE);
                        let el = self.alloc_local(
                            format!("__fend{i}"),
                            TypeId::USIZE,
                            false,
                            None,
                            span,
                        );
                        init_stmts.push(HirStmt::InitLocal {
                            local: el,
                            value: Some(e),
                            span,
                        });
                        lens.push(HirExpr {
                            kind: HirExprKind::Binary {
                                op: HirBinOp::Sub,
                                lhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(el),
                                    ty: TypeId::USIZE,
                                    span,
                                }),
                                rhs: Box::new(HirExpr {
                                    kind: HirExprKind::Local(sloc),
                                    ty: TypeId::USIZE,
                                    span,
                                }),
                            },
                            ty: TypeId::USIZE,
                            span,
                        });
                    }
                    sources.push(ForSrc::Range { start_loc: sloc });
                }
                ForInput::Expr(e) => {
                    let v = self.check_expr(*e, None);
                    let vty = v.ty;
                    operands.push((*e, vty, captures.get(i)));
                    if let Some(n) = self.for_operand_len(*e, vty) {
                        known.push((self.expr_span(*e), n));
                    }
                    match self.sema.types.get(vty).clone() {
                        TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                            let sloc =
                                self.alloc_local(format!("__fsl{i}"), vty, false, None, span);
                            init_stmts.push(HirStmt::InitLocal {
                                local: sloc,
                                value: Some(v),
                                span,
                            });
                            lens.push(HirExpr {
                                kind: HirExprKind::SliceLen(Box::new(HirExpr {
                                    kind: HirExprKind::Local(sloc),
                                    ty: vty,
                                    span,
                                })),
                                ty: TypeId::USIZE,
                                span,
                            });
                            sources.push(ForSrc::Indexed {
                                loc: sloc,
                                ty: vty,
                                elem_ty: p.child,
                            });
                        }
                        // A many-item pointer takes its length from another operand.
                        TypeKind::Pointer(p) if matches!(p.size, PtrSize::Many | PtrSize::C) => {
                            let ploc =
                                self.alloc_local(format!("__fmp{i}"), vty, false, None, span);
                            init_stmts.push(HirStmt::InitLocal {
                                local: ploc,
                                value: Some(v),
                                span,
                            });
                            sources.push(ForSrc::Indexed {
                                loc: ploc,
                                ty: vty,
                                elem_ty: p.child,
                            });
                        }
                        TypeKind::Pointer(p) if p.size == PtrSize::One => {
                            if let TypeKind::Array(a) = self.sema.types.get(p.child).clone() {
                                let aloc =
                                    self.alloc_local(format!("__farr{i}"), vty, false, None, span);
                                init_stmts.push(HirStmt::InitLocal {
                                    local: aloc,
                                    value: Some(v),
                                    span,
                                });
                                lens.push(HirExpr {
                                    kind: HirExprKind::Int(i128::from(a.len)),
                                    ty: TypeId::USIZE,
                                    span,
                                });
                                sources.push(ForSrc::Indexed {
                                    loc: aloc,
                                    ty: vty,
                                    elem_ty: a.child,
                                });
                            } else {
                                self.report_for_operand(*e, vty);
                                return self.void_expr(span);
                            }
                        }
                        TypeKind::Vector(vt) if !captures.get(i).is_some_and(|c| c.is_ptr) => {
                            let vloc =
                                self.alloc_local(format!("__fvec{i}"), vty, false, None, span);
                            init_stmts.push(HirStmt::InitLocal {
                                local: vloc,
                                value: Some(v),
                                span,
                            });
                            lens.push(HirExpr {
                                kind: HirExprKind::Int(i128::from(vt.len)),
                                ty: TypeId::USIZE,
                                span,
                            });
                            sources.push(ForSrc::Indexed {
                                loc: vloc,
                                ty: vty,
                                elem_ty: vt.child,
                            });
                        }
                        TypeKind::Array(a) => {
                            let cap_wants_ptr = captures.get(i).is_some_and(|c| c.is_ptr);
                            if cap_wants_ptr {
                                let pty = self.sema.types.intern_one_ptr(vty, false);
                                let aloc =
                                    self.alloc_local(format!("__farrp{i}"), pty, false, None, span);
                                init_stmts.push(HirStmt::InitLocal {
                                    local: aloc,
                                    value: Some(HirExpr {
                                        kind: HirExprKind::AddrOf(Box::new(v)),
                                        ty: pty,
                                        span,
                                    }),
                                    span,
                                });
                                lens.push(HirExpr {
                                    kind: HirExprKind::Int(i128::from(a.len)),
                                    ty: TypeId::USIZE,
                                    span,
                                });
                                sources.push(ForSrc::Indexed {
                                    loc: aloc,
                                    ty: pty,
                                    elem_ty: a.child,
                                });
                            } else {
                                let aloc =
                                    self.alloc_local(format!("__farr{i}"), vty, false, None, span);
                                init_stmts.push(HirStmt::InitLocal {
                                    local: aloc,
                                    value: Some(v),
                                    span,
                                });
                                lens.push(HirExpr {
                                    kind: HirExprKind::Int(i128::from(a.len)),
                                    ty: TypeId::USIZE,
                                    span,
                                });
                                sources.push(ForSrc::Indexed {
                                    loc: aloc,
                                    ty: vty,
                                    elem_ty: a.child,
                                });
                            }
                        }
                        _ => {
                            self.report_for_operand(*e, vty);
                            return self.void_expr(span);
                        }
                    }
                }
            }
        }
        let mut lens = lens.into_iter();
        let len_expr = lens.next();
        if len_expr.is_none() && !inputs.is_empty() {
            self.sema.err(self.file, span, "unbounded for loop");
            return self.void_expr(span);
        }
        // The comptime-known length is the loop's; with 0 the body is never analyzed.
        if !self.check_for_lens(&known, span) {
            return self.void_expr(span);
        }
        if known.first().is_some_and(|&(_, n)| n == 0) {
            let res = else_expr.map(|ee| self.check_expr_rl(ee, rl));
            let ty = res.as_ref().map_or(TypeId::VOID, |h| h.ty);
            return HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts: init_stmts,
                    result: res.map(Box::new),
                    ty,
                    span,
                }),
                ty,
                span,
            };
        }
        for (e, ty, cap) in operands {
            if !self.capture_operand_ok(e, ty, cap) {
                return self.void_expr(span);
            }
        }

        let idx_loc = self.alloc_local(String::from("__fi"), TypeId::USIZE, false, None, span);
        init_stmts.push(HirStmt::InitLocal {
            local: idx_loc,
            value: Some(HirExpr {
                kind: HirExprKind::Int(0),
                ty: TypeId::USIZE,
                span,
            }),
            span,
        });
        let len_loc = self.alloc_local(String::from("__flen"), TypeId::USIZE, false, None, span);
        init_stmts.push(HirStmt::InitLocal {
            local: len_loc,
            value: Some(len_expr.unwrap_or(HirExpr {
                kind: HirExprKind::Int(0),
                ty: TypeId::USIZE,
                span,
            })),
            span,
        });
        let other_lens: Vec<HirExpr> = lens.collect();
        if !other_lens.is_empty() {
            let len = HirExpr {
                kind: HirExprKind::Local(len_loc),
                ty: TypeId::USIZE,
                span,
            };
            init_stmts.push(HirStmt::Expr(HirExpr {
                kind: HirExprKind::Builtin {
                    op: HirBuiltinOp::CheckForLens,
                    args: core::iter::once(len).chain(other_lens).collect(),
                },
                ty: TypeId::VOID,
                span,
            }));
        }

        let lid = self.sema.fresh_label();
        let mut sc = Scope::new();
        sc.is_loop = true;
        sc.loop_id = Some(lid);
        (sc.break_rl, sc.break_ty) = (rl.clone(), target_ty);
        if let Some(name) = label {
            sc.label = Some((String::from(name), lid));
        }
        self.scopes.push(sc);

        let mut body_stmts = self.bind_for_captures(&sources, captures, idx_loc, span);
        let body = self.check_unused(body_expr);
        body_stmts.push(HirStmt::Expr(body));
        let popped = self.scopes.pop().unwrap();

        let cond = HirExpr {
            kind: HirExprKind::Binary {
                op: HirBinOp::Lt,
                lhs: Box::new(HirExpr {
                    kind: HirExprKind::Local(idx_loc),
                    ty: TypeId::USIZE,
                    span,
                }),
                rhs: Box::new(HirExpr {
                    kind: HirExprKind::Local(len_loc),
                    ty: TypeId::USIZE,
                    span,
                }),
            },
            ty: TypeId::BOOL,
            span,
        };
        let cont = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![HirStmt::Assign {
                    lhs: HirExpr {
                        kind: HirExprKind::Local(idx_loc),
                        ty: TypeId::USIZE,
                        span,
                    },
                    rhs: HirExpr {
                        kind: HirExprKind::Binary {
                            op: HirBinOp::AddWrap,
                            lhs: Box::new(HirExpr {
                                kind: HirExprKind::Local(idx_loc),
                                ty: TypeId::USIZE,
                                span,
                            }),
                            rhs: Box::new(HirExpr {
                                kind: HirExprKind::Int(1),
                                ty: TypeId::USIZE,
                                span,
                            }),
                        },
                        ty: TypeId::USIZE,
                        span,
                    },
                    span,
                }],
                result: None,
                ty: TypeId::VOID,
                span,
            }),
            ty: TypeId::VOID,
            span,
        };
        let mut else_brk = None;
        let else_hir = else_expr.map(|ee| {
            let (h, brk) = self.check_loop_else(label, ee, rl, is_statement, popped.break_ty);
            else_brk = brk;
            Box::new(h)
        });
        let mut else_hir = else_hir.or_else(|| self.loop_completion(&popped, span).map(Box::new));
        let (eh, eb) = (else_hir.as_deref_mut(), else_brk.is_some());
        let value = self.take_loop_merge(&popped, lid, &mut body_stmts, eh, eb);
        let mut body = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: body_stmts,
                result: None,
                ty: TypeId::VOID,
                span,
            }),
            ty: TypeId::VOID,
            span,
        };
        let res_ty = match value {
            Some(_) => TypeId::VOID,
            None => self.loop_peer_type(lid, &popped, &mut body, &mut else_hir, span),
        };

        let res = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: init_stmts,
                result: Some(Box::new(HirExpr {
                    kind: HirExprKind::While {
                        label: lid,
                        cond: Box::new(cond),
                        cont: Some(Box::new(cont)),
                        body: Box::new(body),
                        else_expr: else_hir,
                    },
                    ty: res_ty,
                    span,
                })),
                ty: res_ty,
                span,
            }),
            ty: res_ty,
            span,
        };
        if let Some(v) = value {
            return followed_by(res, v, span);
        }
        self.loop_with_else_breaks(res, else_brk, rl.elems(), span)
    }

    /// The statements binding each capture of a run-time `for` loop to its
    /// operand's element at index `idx_loc`.
    fn bind_for_captures(
        &mut self,
        sources: &[ForSrc],
        captures: &[Capture],
        idx_loc: LocalId,
        span: Span,
    ) -> Vec<HirStmt> {
        let mut stmts = Vec::new();
        for (src, cap) in sources.iter().zip(captures.iter()) {
            if cap.name == "_" {
                continue;
            }
            let idx_ref = HirExpr {
                kind: HirExprKind::Local(idx_loc),
                ty: TypeId::USIZE,
                span,
            };
            let (cty, cval) = match *src {
                ForSrc::Range { start_loc } => {
                    let start = HirExpr {
                        kind: HirExprKind::Local(start_loc),
                        ty: TypeId::USIZE,
                        span,
                    };
                    let kind = HirExprKind::Binary {
                        op: HirBinOp::AddWrap,
                        lhs: Box::new(start),
                        rhs: Box::new(idx_ref),
                    };
                    (
                        TypeId::USIZE,
                        HirExpr {
                            kind,
                            ty: TypeId::USIZE,
                            span,
                        },
                    )
                }
                ForSrc::Indexed { loc, ty, elem_ty } => {
                    let base = HirExpr {
                        kind: HirExprKind::Local(loc),
                        ty,
                        span,
                    };
                    let elem = self.elem_hir(base, idx_ref, elem_ty, span);
                    if cap.is_ptr {
                        let pty = self.place_ptr_ty(&elem, elem_ty, false);
                        let kind = HirExprKind::AddrOf(Box::new(elem));
                        (
                            pty,
                            HirExpr {
                                kind,
                                ty: pty,
                                span,
                            },
                        )
                    } else {
                        (elem_ty, elem)
                    }
                }
            };
            let cloc = self.alloc_local(cap.name.clone(), cty, false, None, cap.span);
            let entry = LocalEntry::Runtime {
                id: cloc,
                ty: cty,
                comptime_val: None,
            };
            self.bind_local(cap.name.clone(), entry);
            stmts.push(HirStmt::InitLocal {
                local: cloc,
                value: Some(cval),
                span: cap.span,
            });
        }
        stmts
    }

    #[allow(clippy::too_many_arguments)]
    fn unroll_inline_for(
        &mut self,
        label: Option<&str>,
        inputs: &[ForInput],
        captures: &[Capture],
        body_expr: ExprId,
        else_expr: Option<ExprId>,
        rl: &ResultLoc,
        is_statement: bool,
        span: Span,
    ) -> HirExpr {
        let target_ty = rl.ty();
        let env = self.current_comptime_env();
        enum InlineSrc {
            Range(usize),
            List {
                elems: Vec<(ComptimeVal, TypeId)>,
                /// For pointer captures: a `*const T` to the first element at
                /// run time, and the pointer to the sequence when it is
                /// comptime-known.
                base: Option<Box<(Option<HirExpr>, Option<TypedComptime>)>>,
            },
            RuntimeSeq {
                loc: LocalId,
                ty: TypeId,
            },
            /// A range whose start is known at run time, held in a local.
            RuntimeRange(LocalId),
        }
        let mut init_stmts = Vec::new();
        let mut srcs = Vec::new();
        let mut known: Vec<(Span, u64)> = Vec::new();
        let mut runtime_len = false;
        for (idx, inp) in inputs.iter().enumerate() {
            match inp {
                ForInput::Range { start, end } => {
                    let Some(s) = self
                        .sema
                        .eval_comptime_usize(self.file, self.cid, &env, *start)
                    else {
                        let h = self.check_expr(*start, Some(TypeId::USIZE));
                        let h = self.coerce_value(*start, h, TypeId::USIZE);
                        let loc = self.alloc_local(
                            format!("__ifstart{idx}"),
                            TypeId::USIZE,
                            false,
                            None,
                            span,
                        );
                        init_stmts.push(HirStmt::InitLocal {
                            local: loc,
                            value: Some(h),
                            span,
                        });
                        runtime_len = true;
                        srcs.push(InlineSrc::RuntimeRange(loc));
                        continue;
                    };
                    let e = end.and_then(|ee| {
                        self.sema.eval_comptime_usize(self.file, self.cid, &env, ee)
                    });
                    if let Some(ev) = e {
                        let n = ev.saturating_sub(s);
                        known.push((self.expr_span(*start), n as u64));
                    }
                    if e.is_none() && end.is_some() {
                        runtime_len = true;
                    }
                    srcs.push(InlineSrc::Range(s));
                }
                ForInput::Expr(e) => {
                    if let Some(cv) = self
                        .sema
                        .eval_comptime_expr(self.file, self.cid, &env, *e, None)
                        && !cv.val.holds_runtime()
                        && let Some(list) = self.sema.seq_elems(&cv)
                    {
                        if !self.capture_operand_ok(*e, cv.ty, captures.get(idx)) {
                            return self.void_expr(span);
                        }
                        self.sema.ensure_fields(cv.ty);
                        let (typed_list, uniform_elem) = self.sema.typed_seq_elems(cv.ty, list);
                        let base = if captures.get(idx).is_some_and(|c| c.is_ptr)
                            && !typed_list.is_empty()
                        {
                            uniform_elem.and_then(|(ety, sent)| {
                                if self.sema.size_of(ety) == 0 || self.sema.comptime_only(ety) {
                                    None
                                } else {
                                    Some(Box::new(self.inline_seq_base(
                                        *e,
                                        cv.clone(),
                                        (ety, sent, typed_list.len()),
                                        span,
                                    )))
                                }
                            })
                        } else {
                            None
                        };
                        known.push((self.expr_span(*e), typed_list.len() as u64));
                        srcs.push(InlineSrc::List {
                            elems: typed_list,
                            base,
                        });
                        continue;
                    }
                    // Runtime fixed-length array, vector, pointer-to-array, or tuple:
                    // unroll using its comptime-known length and bind runtime elements.
                    let hir = self.check_expr(*e, None);
                    let hty = hir.ty;
                    if !self.capture_operand_ok(*e, hty, captures.get(idx)) {
                        return self.void_expr(span);
                    }
                    self.sema.ensure_fields(hty);
                    let seq_len = match self.sema.types.get(hty).clone() {
                        TypeKind::Array(a) => Some(a.len as usize),
                        TypeKind::Vector(v) => Some(v.len as usize),
                        TypeKind::Pointer(p) if p.size == PtrSize::One => {
                            self.sema.ensure_fields(p.child);
                            match self.sema.types.get(p.child) {
                                TypeKind::Array(a) => Some(a.len as usize),
                                TypeKind::Vector(v) => Some(v.len as usize),
                                TypeKind::Struct(s) if s.is_tuple => Some(s.fields.len()),
                                _ => None,
                            }
                        }
                        TypeKind::Struct(s) if s.is_tuple => Some(s.fields.len()),
                        _ => None,
                    };
                    // A slice or many-item pointer takes its length from another operand.
                    let unbounded = matches!(self.sema.types.get(hty),
                        TypeKind::Pointer(p) if p.size != PtrSize::One);
                    if seq_len.is_none() && !unbounded {
                        self.report_for_operand(*e, hty);
                        return self.void_expr(span);
                    }
                    let loc = self.alloc_local(format!("__ifseq{idx}"), hty, false, None, span);
                    init_stmts.push(HirStmt::InitLocal {
                        local: loc,
                        value: Some(hir),
                        span,
                    });
                    if let Some(n) = seq_len {
                        known.push((self.expr_span(*e), n as u64));
                    }
                    runtime_len |= unbounded;
                    srcs.push(InlineSrc::RuntimeSeq { loc, ty: hty });
                }
            }
        }
        if !self.check_for_lens(&known, span) {
            return self.void_expr(span);
        }
        let count = known.first().map(|&(_, n)| n as usize);
        if count.is_none() && !inputs.is_empty() {
            let msg = match runtime_len {
                true => {
                    "unable to resolve comptime value: inline loop operands must be comptime-known"
                }
                false => "unbounded for loop",
            };
            self.sema.err(self.file, span, msg);
            return self.void_expr(span);
        }
        let n = count.unwrap_or(0);
        let lid = self.sema.fresh_label();
        let mut sc = Scope::new();
        sc.is_loop = true;
        sc.loop_id = Some(lid);
        (sc.break_rl, sc.break_ty) = (rl.clone(), target_ty);
        if let Some(name) = label {
            sc.label = Some((String::from(name), lid));
        }
        let outer_scope_idx = self.scopes.len();
        self.scopes.push(sc);

        let mut stmts = init_stmts;
        let mut exited = false;
        for i in 0..n {
            if exited || self.sema.unit_failed == Some(true) {
                break;
            }
            let iter_lid = self.sema.fresh_label();
            self.scopes[outer_scope_idx].inline_continue_label = Some(iter_lid);
            self.scopes.push(Scope::new());
            let mut iter_stmts = Vec::new();
            for (src, cap) in srcs.iter().zip(captures.iter()) {
                if cap.name == "_" {
                    continue;
                }
                match src {
                    InlineSrc::Range(s) => {
                        let val =
                            TypedComptime::new(TypeId::USIZE, ComptimeVal::Int((s + i) as i128));
                        self.bind_local(cap.name.clone(), LocalEntry::Comptime(val));
                    }
                    InlineSrc::RuntimeRange(loc) => {
                        let usize_expr = |kind| HirExpr {
                            kind,
                            ty: TypeId::USIZE,
                            span,
                        };
                        let v = usize_expr(HirExprKind::Binary {
                            op: HirBinOp::AddWrap,
                            lhs: Box::new(usize_expr(HirExprKind::Local(*loc))),
                            rhs: Box::new(usize_expr(HirExprKind::Int(i as i128))),
                        });
                        let cloc = self.alloc_local(
                            cap.name.clone(),
                            TypeId::USIZE,
                            false,
                            None,
                            cap.span,
                        );
                        let entry = LocalEntry::Runtime {
                            id: cloc,
                            ty: TypeId::USIZE,
                            comptime_val: None,
                        };
                        self.bind_local(cap.name.clone(), entry);
                        iter_stmts.push(HirStmt::InitLocal {
                            local: cloc,
                            value: Some(v),
                            span,
                        });
                    }
                    InlineSrc::List { elems, base } => {
                        let (ev, ety) = elems
                            .get(i)
                            .cloned()
                            .unwrap_or((ComptimeVal::Undef, TypeId::VOID));
                        if cap.is_ptr {
                            let seq = base.as_ref().and_then(|b| b.1.clone());
                            let pty =
                                match seq.as_ref().map(|s| self.sema.types.pointee_place(s.ty)) {
                                    Some(Some(a)) => {
                                        let a = self.sema.types.elem_place(a, ety, Some(i as u64));
                                        self.sema.types.place_ptr(ety, a)
                                    }
                                    _ => self.sema.types.intern_one_ptr(ety, true),
                                };
                            let ct_ptr = seq
                                .and_then(|s| self.sema.seq_elem_ptr(&s, i, pty))
                                .unwrap_or_else(|| {
                                    let ptr = ComptimePtr::Const {
                                        val: Box::new(ev),
                                        ty: ety,
                                    };
                                    TypedComptime::new(pty, ComptimeVal::Ptr(ptr))
                                });
                            if let Some(b) = base.as_ref().and_then(|b| b.0.as_ref()) {
                                let mut base_ptr = b.clone();
                                base_ptr.ty = pty;
                                let esz = self.sema.size_of(ety) as i64;
                                let elem_ptr = if i == 0 || esz == 0 {
                                    base_ptr
                                } else {
                                    HirExpr {
                                        kind: HirExprKind::PtrByteOffset {
                                            base: Box::new(base_ptr),
                                            byte_offset: (i as i64) * esz,
                                        },
                                        ty: pty,
                                        span,
                                    }
                                };
                                let ploc =
                                    self.alloc_local(cap.name.clone(), pty, false, None, cap.span);
                                self.bind_local(
                                    cap.name.clone(),
                                    LocalEntry::Runtime {
                                        id: ploc,
                                        ty: pty,
                                        comptime_val: Some(ct_ptr),
                                    },
                                );
                                iter_stmts.push(HirStmt::InitLocal {
                                    local: ploc,
                                    value: Some(elem_ptr),
                                    span: cap.span,
                                });
                            } else {
                                self.bind_local(cap.name.clone(), LocalEntry::Comptime(ct_ptr));
                            }
                        } else {
                            self.bind_local(
                                cap.name.clone(),
                                LocalEntry::Comptime(TypedComptime::new(ety, ev)),
                            );
                        }
                    }
                    InlineSrc::RuntimeSeq { loc, ty: seq_ty } => {
                        // A comptime field of a tuple is comptime-known.
                        let tuple = match self.sema.types.get(*seq_ty).clone() {
                            TypeKind::Pointer(p) => self.sema.types.get(p.child).clone(),
                            t => t,
                        };
                        if let TypeKind::Struct(s) = tuple
                            && !cap.is_ptr
                            && let Some(f) = s.fields.get(i).filter(|f| f.is_comptime)
                            && let Some(ci) = f.comptime_val_idx
                        {
                            let v = self.read_comptime_field(ci, span);
                            self.bind_local(cap.name.clone(), LocalEntry::Comptime(v));
                            continue;
                        }
                        let base_expr = HirExpr {
                            kind: HirExprKind::Local(*loc),
                            ty: *seq_ty,
                            span,
                        };
                        let elem = match self.sema.types.get(*seq_ty).clone() {
                            TypeKind::Struct(s) => self.struct_field_read(base_expr, &s, i, span),
                            TypeKind::Array(a) => {
                                let at = HirExpr {
                                    kind: HirExprKind::Int(i as i128),
                                    ty: TypeId::USIZE,
                                    span,
                                };
                                self.elem_hir(base_expr, at, a.child, span)
                            }
                            TypeKind::Vector(v) => {
                                let at = HirExpr {
                                    kind: HirExprKind::Int(i as i128),
                                    ty: TypeId::USIZE,
                                    span,
                                };
                                self.elem_hir(base_expr, at, v.child, span)
                            }
                            TypeKind::Pointer(p) => match self.sema.types.get(p.child).clone() {
                                TypeKind::Struct(s) if s.is_tuple => {
                                    let base = HirExpr {
                                        kind: HirExprKind::Deref(Box::new(base_expr)),
                                        ty: p.child,
                                        span,
                                    };
                                    self.struct_field_read(base, &s, i, span)
                                }
                                other => {
                                    let child = match other {
                                        TypeKind::Array(a) => a.child,
                                        TypeKind::Vector(v) => v.child,
                                        _ => p.child,
                                    };
                                    let at = HirExpr {
                                        kind: HirExprKind::Int(i as i128),
                                        ty: TypeId::USIZE,
                                        span,
                                    };
                                    self.elem_hir(base_expr, at, child, span)
                                }
                            },
                            _ => base_expr,
                        };
                        let (cty, cinit) = if cap.is_ptr {
                            let pty = self.place_ptr_ty(&elem, elem.ty, false);
                            (
                                pty,
                                HirExpr {
                                    kind: HirExprKind::AddrOf(Box::new(elem)),
                                    ty: pty,
                                    span,
                                },
                            )
                        } else {
                            (elem.ty, elem)
                        };
                        let cloc = self.alloc_local(cap.name.clone(), cty, false, None, cap.span);
                        self.bind_local(
                            cap.name.clone(),
                            LocalEntry::Runtime {
                                id: cloc,
                                ty: cty,
                                comptime_val: None,
                            },
                        );
                        iter_stmts.push(HirStmt::InitLocal {
                            local: cloc,
                            value: Some(cinit),
                            span,
                        });
                    }
                }
            }
            let conts = self.scopes[outer_scope_idx].continues;
            let h = self.check_unused(body_expr);
            exited = self.leaves_iteration(&h, iter_lid, outer_scope_idx, conts);
            let mut defer_stmts = Vec::new();
            self.emit_defers_from(self.scopes.len() - 1, &mut defer_stmts);
            self.scopes.pop();
            iter_stmts.push(HirStmt::Expr(h));
            iter_stmts.extend(defer_stmts);
            stmts.push(HirStmt::Expr(HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: Some(iter_lid),
                    stmts: iter_stmts,
                    result: None,
                    ty: TypeId::VOID,
                    span,
                }),
                ty: TypeId::VOID,
                span,
            }));
        }
        let popped = self.scopes.pop().unwrap();
        let mut else_brk = None;
        let else_hir = else_expr.filter(|_| !exited).map(|ee| {
            let (h, brk) = self.check_loop_else(label, ee, rl, is_statement, popped.break_ty);
            else_brk = brk;
            Box::new(h)
        });
        let mut else_hir = match exited {
            true => else_hir,
            false => else_hir.or_else(|| self.loop_completion(&popped, span).map(Box::new)),
        };
        let (eh, eb) = (else_hir.as_deref_mut(), else_brk.is_some());
        if let Some(v) = self.take_loop_merge(&popped, lid, &mut stmts, eh, eb) {
            stmts.extend(else_hir.map(|e| HirStmt::Expr(*e)));
            return followed_by(labeled_void(stmts, lid, span), v, span);
        }
        let res_ty = self.loop_result_type(&popped, exited, else_hir.as_deref(), span);
        let else_hir = else_hir.map(|eh| match eh.ty == res_ty || eh.ty == TypeId::NORETURN {
            true => eh,
            false => Box::new(self.coerce_hir(*eh, res_ty)),
        });
        if popped.break_ty.is_some() && res_ty != TypeId::NORETURN {
            self.coerce_breaks_in_stmts(&mut stmts, lid, res_ty);
        }
        let res = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: Some(lid),
                stmts,
                result: else_hir,
                ty: res_ty,
                span,
            }),
            ty: res_ty,
            span,
        };
        self.loop_with_else_breaks(res, else_brk, rl.elems(), span)
    }

    /// The handler `e` of an error captured as `capture`. As Zig's
    /// `catch |err| switch (err)` and `else |err| switch (err)`, a `switch`
    /// on the capture merges its prongs with `peer`, the other branch's value.
    fn check_err_handler(
        &mut self,
        e: ExprId,
        capture: Option<&str>,
        peer: Peer,
        rl: &ResultLoc,
    ) -> HirExpr {
        let ast = &self.sema.files[self.file.0 as usize].ast;
        if let ExprKind::Switch {
            label,
            cond,
            prongs,
        } = ast.expr(e).kind.clone()
            && let ExprKind::Ident(name) = &ast.expr(cond).kind
            && capture == Some(name.as_str())
        {
            let span = ast.expr(e).span;
            let discard = *rl == ResultLoc::Discard;
            let peer = Some(peer).filter(|p| p.0 != TypeId::NORETURN && !discard);
            return self.check_switch(Label::name_of(&label), cond, &prongs, rl, span, peer);
        }
        self.check_expr_rl(e, rl)
    }

    /// `switch`; its prongs' values merge with `other` too when it is given.
    fn check_switch(
        &mut self,
        label: Option<&str>,
        cond_expr: ExprId,
        prongs: &[SwitchProng],
        rl: &ResultLoc,
        span: Span,
        other: Option<Peer>,
    ) -> HirExpr {
        let target_ty = rl.ty();
        // A comptime-known operand selects one prong, unless a `continue`
        // to the switch's label can dispatch again on a runtime value.
        let ast = &self.sema.files[self.file.0 as usize].ast;
        let is_loop = label.is_some_and(|l| {
            prongs.iter().any(|p| {
                ast.any_expr(
                    p.body,
                    |k| matches!(k, ExprKind::Continue { label: Some(c), .. } if c == l),
                )
            })
        });
        if !is_loop && let Some(cv) = self.try_eval_comptime(cond_expr, None) {
            let env = self.current_comptime_env();
            self.validate_switch(cv.ty, prongs, &env, span);
            let taken = self.comptime_prong(&cv, prongs);
            if let Some(p) = taken.map(|i| &prongs[i]) {
                let lid = label.map(|_| self.sema.fresh_label());
                let mut sc = Scope::new();
                if let (Some(name), Some(id)) = (label, lid) {
                    sc.label = Some((String::from(name), id));
                    (sc.break_rl, sc.break_ty) = (rl.clone(), target_ty);
                }
                self.scopes.push(sc);
                if let Some(ref cap) = p.capture
                    && cap.name != "_"
                {
                    let mut frame = super::eval::EvalFrame::new(&env);
                    let cap_v = self.sema.switch_payload(
                        (self.file, self.cid),
                        &mut frame,
                        (cond_expr, None),
                        prongs,
                        p,
                        &cv,
                    );
                    self.bind_local(cap.name.clone(), LocalEntry::Comptime(cap_v));
                }
                if let Some(tname) = p.tag_capture.as_ref().map(|c| &c.name)
                    && tname != "_"
                {
                    let tag_v = match (&cv.val, self.sema.types.get(cv.ty)) {
                        (ComptimeVal::Union { field_idx, .. }, TypeKind::Union(u)) => {
                            let tag = u.fields.get(*field_idx).map(|f| f.tag().clone());
                            TypedComptime::new(
                                u.tag_ty.unwrap_or(TypeId::COMPTIME_INT),
                                tag.unwrap_or(ComptimeVal::Undef),
                            )
                        }
                        _ => cv.clone(),
                    };
                    self.bind_local(tname.clone(), LocalEntry::Comptime(tag_v));
                }
                let res = self.check_expr_rl(p.body, rl);
                let popped = self.scopes.pop().unwrap();
                return match lid.filter(|_| popped.breaks > 0) {
                    Some(id) => {
                        let brk = (popped.break_ty, popped.break_at);
                        self.labeled_value(id, brk, res, rl.elems(), span)
                    }
                    None => res,
                };
            }
        }

        let cond = self.check_expr(cond_expr, None);
        let cond_ty = cond.ty;
        let tag = match self.sema.types.get(cond_ty) {
            TypeKind::Union(u) => u.tag_ty,
            _ => None,
        };
        let tag_ty = tag.unwrap_or(cond_ty);

        let has_ptr_cap = prongs
            .iter()
            .any(|p| p.capture.as_ref().is_some_and(|c| c.is_ptr));
        let (cond_init_stmt, cond_ref, operand_loc) = if has_ptr_cap {
            let pty = self.place_ptr_ty(&cond, cond_ty, false);
            let ploc = self.alloc_local(String::from("__swp"), pty, false, None, span);
            let init = HirStmt::InitLocal {
                local: ploc,
                value: Some(HirExpr {
                    kind: HirExprKind::AddrOf(Box::new(cond)),
                    ty: pty,
                    span,
                }),
                span,
            };
            let deref = HirExpr {
                kind: HirExprKind::Deref(Box::new(HirExpr {
                    kind: HirExprKind::Local(ploc),
                    ty: pty,
                    span,
                })),
                ty: cond_ty,
                span,
            };
            (init, deref, ploc)
        } else {
            let cond_loc = self.alloc_local(String::from("__sw"), cond_ty, false, None, span);
            let init = HirStmt::InitLocal {
                local: cond_loc,
                value: Some(cond),
                span,
            };
            let lref = HirExpr {
                kind: HirExprKind::Local(cond_loc),
                ty: cond_ty,
                span,
            };
            (init, lref, cond_loc)
        };
        let sw_disc = if tag.is_some() {
            HirExpr {
                kind: HirExprKind::UnionTag(Box::new(cond_ref.clone())),
                ty: tag_ty,
                span,
            }
        } else {
            cond_ref.clone()
        };

        // A destructuring passes on its prongs' and `break`s' values.
        let elems = rl.elems();
        let sw_label = label.map(|_| self.sema.fresh_label());
        if let (Some(name), Some(id)) = (label, sw_label) {
            let mut sc = Scope::new();
            sc.label = Some((String::from(name), id));
            sc.is_loop = true;
            (sc.break_rl, sc.break_ty) = (rl.clone(), target_ty);
            sc.continue_ty = Some(cond_ty);
            sc.switch_operand = Some((operand_loc, has_ptr_cap));
            self.scopes.push(sc);
        }

        let env = self.current_comptime_env();
        self.validate_switch(cond_ty, prongs, &env, span);
        let mut cases = Vec::new();
        let mut else_hir = None;
        let mut res_ty: Option<TypeId> = target_ty;
        let fixed = self.result_type(target_ty);
        let (file, mut res_at) = (self.file, None);
        let mut peer = |sema: &mut Sema, b: &HirExpr| {
            res_ty = Some(match (fixed, res_ty) {
                (Some(t), _) => t,
                (None, Some(rt)) => {
                    sema.peer_type_in(file, span, (rt, res_at), (b.ty, Some(b.span)), elems)
                }
                (None, None) => b.ty,
            });
            res_at = res_at.or(Some(b.span));
        };

        let arm = SwitchArmOperand {
            cond_ref: &cond_ref,
            disc: &sw_disc,
            cond_ty,
            tag_ty,
            covered: &[],
        };
        let mut else_prong = None;
        for p in prongs {
            if p.is_else {
                else_prong = Some(p);
                continue;
            }
            let ranges = self.switch_prong_ranges(p, tag_ty, &env);
            let arms: Vec<Vec<(BigInt, BigInt)>> = if p.is_inline {
                self.inline_prong_values(&ranges, p.span)
                    .into_iter()
                    .map(|v| vec![(v.clone(), v)])
                    .collect()
            } else {
                vec![ranges]
            };
            for ranges in arms {
                let field = self.union_field_for(cond_ty, &ranges);
                let body = if self.uninhabited_switch_arm(cond_ty, &ranges, false) {
                    self.unreachable_expr(p.span)
                } else {
                    self.check_switch_arm(p, &arm, field, &ranges, rl)
                };
                peer(self.sema, &body);
                cases.push(HirSwitchCase { ranges, body });
            }
        }
        if let Some(p) = else_prong {
            let expanded = match p.is_inline {
                true => self.inline_else_values(tag_ty, &cases, p.span),
                false => None,
            };
            match expanded {
                Some(values) => {
                    for v in values {
                        let covered = cases
                            .iter()
                            .any(|c| c.ranges.iter().any(|(lo, hi)| *lo <= v && v <= *hi));
                        if covered {
                            continue;
                        }
                        let ranges = [(v.clone(), v)];
                        let field = self.union_field_for(cond_ty, &ranges);
                        let body = if self.uninhabited_switch_arm(cond_ty, &ranges, false) {
                            self.unreachable_expr(p.span)
                        } else {
                            self.check_switch_arm(p, &arm, field, &ranges, rl)
                        };
                        peer(self.sema, &body);
                        cases.push(HirSwitchCase {
                            ranges: ranges.into(),
                            body,
                        });
                    }
                }
                _ => {
                    let covered: Vec<(BigInt, BigInt)> = cases
                        .iter()
                        .flat_map(|c| c.ranges.iter().cloned())
                        .collect();
                    let body = if self.uninhabited_switch_arm(cond_ty, &covered, true) {
                        self.unreachable_expr(p.span)
                    } else {
                        let arm = SwitchArmOperand {
                            covered: &covered,
                            ..arm
                        };
                        self.check_switch_arm(p, &arm, None, &[], rl)
                    };
                    peer(self.sema, &body);
                    else_hir = Some(body);
                }
            }
        }

        // The values `break`s to the label give are results too, `{}` for a
        // `break` with no operand.
        let mut breaks = 0;
        if label.is_some()
            && let Some(sc) = self.scopes.pop()
            && sc.breaks > 0
        {
            let bt = sc.break_ty.unwrap_or(TypeId::VOID);
            breaks = sc.breaks;
            res_ty = Some(match res_ty {
                Some(rt) => self.merge_in(fixed, span, (rt, res_at), (bt, sc.break_at), elems),
                None => bt,
            });
        }

        // The other branch's value merges with the prongs' when one completes.
        let completes = res_ty.is_some_and(|t| t != TypeId::NORETURN);
        let merged = other.is_some() && target_ty.is_none() && completes;
        if let (Some(o), Some(rt), true) = (other, res_ty, merged) {
            res_ty = Some((self.sema).peer_type_in(file, span, o, (rt, res_at), elems));
        }
        let results = (cases.iter().map(|c| c.body.ty))
            .chain(else_hir.iter().map(|e| e.ty))
            .map(|t| t != TypeId::NORETURN)
            .chain(core::iter::repeat_n(true, breaks as usize))
            .chain(merged.then_some(true));
        if let Some(ty) = res_ty {
            self.check_runtime_merge(ty, results, cond_expr, span);
        }
        // As Zig's block with one result, a run-time switch whose one value
        // is a comptime number literal has that value after its control flow,
        // whether a prong or a `break` gives it.
        let bodies_yield = (cases.iter().map(|c| &c.body))
            .chain(else_hir.as_ref())
            .any(|b| b.ty != TypeId::NORETURN);
        let sole = match (res_ty.is_some_and(|t| self.sema.comptime_only(t)), breaks) {
            (false, _) => None,
            (true, 0) => take_sole_constant(
                cases
                    .iter_mut()
                    .map(|c| &mut c.body)
                    .chain(else_hir.as_mut()),
            ),
            (true, 1) if !bodies_yield => sw_label.and_then(|lid| {
                let bodies = cases.iter_mut().map(|c| &mut c.body);
                self.take_sole_break_in(bodies.chain(else_hir.as_mut()), lid, span)
            }),
            _ => None,
        };
        let final_ty = match sole {
            Some(_) => TypeId::VOID,
            None => res_ty.unwrap_or(TypeId::VOID),
        };
        for c in &mut cases {
            if c.body.ty != TypeId::NORETURN {
                let old = core::mem::replace(&mut c.body, self.void_expr(span));
                c.body = self.coerce_hir(old, final_ty);
            }
        }
        // Each `break` operand is coerced to the peer type of all of them.
        if let Some(lid) = sw_label.filter(|_| breaks > 0)
            && final_ty != TypeId::VOID
            && final_ty != TypeId::NORETURN
        {
            for body in cases
                .iter_mut()
                .map(|c| &mut c.body)
                .chain(else_hir.as_mut())
            {
                self.coerce_breaks_in_expr(body, lid, final_ty);
            }
        }
        let else_c = else_hir.map(|e| {
            Box::new(if e.ty != TypeId::NORETURN {
                self.coerce_hir(e, final_ty)
            } else {
                e
            })
        });

        let switch = HirExpr {
            kind: HirExprKind::Switch {
                label: sw_label,
                cond: Box::new(sw_disc),
                cases,
                else_expr: else_c,
            },
            ty: final_ty,
            span,
        };
        let (stmts, result) = match sole {
            Some(v) => (vec![cond_init_stmt, HirStmt::Expr(switch)], v),
            None => (vec![cond_init_stmt], switch),
        };
        let ty = result.ty;
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(result)),
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    /// The operand values a prong's cases name, as inclusive ranges of the
    /// tag type's integer representation.
    fn switch_prong_ranges(
        &mut self,
        p: &SwitchProng,
        tag_ty: TypeId,
        env: &EvalEnv,
    ) -> Vec<(BigInt, BigInt)> {
        (p.cases.iter())
            .flat_map(|c| self.switch_case_ranges(c, p.span, tag_ty, env))
            .collect()
    }

    pub(super) fn switch_case_ranges(
        &mut self,
        c: &SwitchCase,
        span: Span,
        tag_ty: TypeId,
        env: &EvalEnv,
    ) -> Vec<(BigInt, BigInt)> {
        match c {
            SwitchCase::Single(ce) => (self.switch_item(*ce, span, tag_ty, env))
                .map(|v| vec![(v.clone(), v)])
                .unwrap_or_default(),
            SwitchCase::Range(lo_e, hi_e) => {
                let lo = self.switch_item(*lo_e, span, tag_ty, env);
                let hi = self.switch_item(*hi_e, span, tag_ty, env);
                lo.zip(hi).into_iter().collect()
            }
            SwitchCase::Unnamed => match unnamed_enum_ranges(&self.sema.types, tag_ty) {
                Some(r) => r,
                None => {
                    let msg = "'_' prong only allowed when switching on non-exhaustive enums";
                    self.sema.err(self.file, span, msg);
                    Vec::new()
                }
            },
        }
    }

    /// The value of the switch item `e`, coerced to the operand type.
    fn switch_item(
        &mut self,
        e: ExprId,
        span: Span,
        tag_ty: TypeId,
        env: &EvalEnv,
    ) -> Option<BigInt> {
        let item_ty = match self.sema.types.get(tag_ty) {
            TypeKind::ErrorSet(_) => TypeId::ANYERROR,
            _ => tag_ty,
        };
        let cv = (self.sema).eval_comptime_expr(self.file, self.cid, env, e, Some(item_ty))?;
        let cv = self.sema.coerce_comptime(self.file, span, cv, item_ty);
        if self.sema.types.is_packed(tag_ty) {
            let backing = self.sema.types.backing_int_of(tag_ty)?;
            let bits = self.sema.comptime_bitcast(cv, backing);
            return switch_value(&self.sema.types, &bits.val, backing);
        }
        switch_value(&self.sema.types, &cv.val, tag_ty)
    }

    /// The values an `inline else` prong is analyzed with, as Zig's
    /// `iterateUnhandledItems`: the named tags of an enum or a tagged union,
    /// and each `bool` or integer value the other prongs leave.
    fn inline_else_values(
        &mut self,
        tag_ty: TypeId,
        cases: &[HirSwitchCase],
        span: Span,
    ) -> Option<Vec<BigInt>> {
        self.sema.ensure_type_laid_out(tag_ty);
        let scalar = self.sema.types.backing_int_of(tag_ty).unwrap_or(tag_ty);
        let types = &self.sema.types;
        if let Some(values) = types.named_tag_values(tag_ty) {
            return Some(
                values
                    .into_iter()
                    .map(|v| tag_value(types, tag_ty, &v))
                    .collect(),
            );
        }
        let (min, max) = match (types.get(tag_ty), types.int_info(scalar)) {
            (TypeKind::Bool, _) => (BigInt::from_i128(0), BigInt::from_i128(1)),
            (_, Some((signed, bits))) => BigInt::int_range(signed, bits),
            (TypeKind::ErrorSet(names), _) => {
                let codes = names.iter().filter_map(|n| self.sema.errors_map.get(n));
                return Some(codes.map(|&c| BigInt::from_i128(i128::from(c))).collect());
            }
            (TypeKind::AnyError, _) => {
                let msg = "cannot enumerate values of type `anyerror` for `inline else`";
                self.sema.err(self.file, span, msg);
                return Some(Vec::new());
            }
            _ => return None,
        };
        let mut covered: Vec<_> = cases
            .iter()
            .flat_map(|c| c.ranges.iter().cloned())
            .collect();
        covered.sort();
        let (one, mut next, mut free) = (BigInt::from_i128(1), min, Vec::new());
        for (lo, hi) in covered {
            if lo > next {
                free.push((next.clone(), lo.sub(&one)));
            }
            if hi >= next {
                next = hi.add(&one);
            }
        }
        if next <= max {
            free.push((next, max));
        }
        Some(self.inline_prong_values(&free, span))
    }

    /// Each value of an `inline` prong's ranges: the prong is analyzed once
    /// per value, as Zig instantiates it.
    fn inline_prong_values(&mut self, ranges: &[(BigInt, BigInt)], span: Span) -> Vec<BigInt> {
        let one = BigInt::from_i128(1);
        let count = (ranges.iter()).fold(BigInt::from_i128(0), |n, (lo, hi)| {
            n.add(&hi.sub(lo)).add(&one)
        });
        if count > BigInt::from_i128(MAX_INLINE_PRONG_VALUES) {
            self.sema.err(
                self.file,
                span,
                format!("an inline prong names {count} values; at most {MAX_INLINE_PRONG_VALUES} are expanded"),
            );
            return Vec::new();
        }
        let mut values = Vec::new();
        for (lo, hi) in ranges {
            let mut v = lo.clone();
            while v <= *hi {
                let next = v.add(&one);
                values.push(core::mem::replace(&mut v, next));
            }
        }
        values
    }

    /// The union field whose tag the last single value of `ranges` names.
    fn union_field_for(
        &self,
        cond_ty: TypeId,
        ranges: &[(BigInt, BigInt)],
    ) -> Option<(usize, TypeId)> {
        let types = &self.sema.types;
        let TypeKind::Union(u) = types.get(cond_ty) else {
            return None;
        };
        let tag_ty = u.tag_ty?;
        let tag = |f: &&UnionFieldInfo| tag_value(types, tag_ty, f.tag());
        ranges
            .iter()
            .filter(|(lo, hi)| lo == hi)
            .filter_map(|(v, _)| u.fields.iter().enumerate().find(|(_, f)| tag(f) == *v))
            .map(|(idx, f)| (idx, f.ty))
            .next_back()
    }

    /// A prong with no possible operand is unreachable.
    fn uninhabited_switch_arm(
        &self,
        cond_ty: TypeId,
        ranges: &[(BigInt, BigInt)],
        complement: bool,
    ) -> bool {
        let types = &self.sema.types;
        if let TypeKind::ErrorSet(names) = types.get(cond_ty)
            && !types.is_inferred_error_set(cond_ty)
        {
            return !names.iter().any(|name| {
                let Some(code) = self.sema.errors_map.get(name) else {
                    return true;
                };
                let v = BigInt::from_i128(i128::from(*code));
                ranges.iter().any(|(lo, hi)| *lo <= v && v <= *hi) != complement
            });
        }
        let TypeKind::Union(u) = types.get(cond_ty) else {
            return false;
        };
        let Some(tag_ty) = u.tag_ty else {
            return false;
        };
        let mut fields = u.fields.iter().filter(|f| {
            let v = tag_value(types, tag_ty, f.tag());
            ranges.iter().any(|(lo, hi)| *lo <= v && v <= *hi) != complement
        });
        fields.clone().next().is_some() && fields.all(|f| no_possible_value(types, f.ty))
    }

    fn unreachable_expr(&self, span: Span) -> HirExpr {
        HirExpr {
            kind: HirExprKind::Unreachable,
            ty: TypeId::NORETURN,
            span,
        }
    }

    /// A prong's body for one arm: `field` is the union field the arm
    /// selects, and `ranges` the values it matches. The value an `inline`
    /// arm stands for is comptime-known to its captures (the payload
    /// capture only for an integer or enum operand); a tag capture is
    /// comptime-known when the arm matches one value, and reads the
    /// operand's tag otherwise.
    /// The type of a prong's capture over the error set `op.cond_ty`: the
    /// errors the prong lists, or for a non-inline `else` those no other
    /// prong lists, as Zig types it. `None` for an operand of another type or
    /// an inferred set not yet resolved.
    fn error_capture_ty(
        &mut self,
        op: &SwitchArmOperand<'_>,
        p: &SwitchProng,
        ranges: &[(BigInt, BigInt)],
    ) -> Option<TypeId> {
        let TypeKind::ErrorSet(names) = self.sema.types.get(op.cond_ty).clone() else {
            return None;
        };
        if names.is_empty() {
            return None;
        }
        let within =
            |rs: &[(BigInt, BigInt)], c: &BigInt| rs.iter().any(|(lo, hi)| lo <= c && c <= hi);
        let rest = p.is_else && ranges.is_empty();
        let keep = (names.into_iter()).filter(|n| {
            let code = self.sema.errors_map.get(n).copied().unwrap_or(0);
            let c = BigInt::from_i128(i128::from(code));
            if rest {
                !within(op.covered, &c)
            } else {
                within(ranges, &c)
            }
        });
        Some(self.sema.types.intern_error_set(keep.collect()))
    }

    fn check_switch_arm(
        &mut self,
        p: &SwitchProng,
        op: &SwitchArmOperand<'_>,
        field: Option<(usize, TypeId)>,
        ranges: &[(BigInt, BigInt)],
        rl: &ResultLoc,
    ) -> HirExpr {
        let single = match ranges {
            [(lo, hi)] if lo == hi => Some(lo.clone()),
            _ => None,
        };
        let tag = single.clone().filter(|_| {
            p.is_inline || matches!(self.sema.types.get(op.cond_ty), TypeKind::Enum(_))
        });
        self.scopes.push(Scope::new());
        let mut stmts = Vec::new();
        if let Some(ref cap) = p.capture
            && cap.name != "_"
        {
            let scalar = matches!(
                self.sema.types.get(op.cond_ty),
                TypeKind::Int { .. } | TypeKind::Enum(_) | TypeKind::Bool | TypeKind::ErrorSet(_)
            );
            match tag {
                Some(v) if field.is_none() && !cap.is_ptr && scalar => {
                    let (ty, v) = match self.sema.types.get(op.cond_ty) {
                        TypeKind::Bool => {
                            (op.cond_ty, ComptimeVal::Bool(v != BigInt::from_i128(0)))
                        }
                        TypeKind::ErrorSet(_) => {
                            let ty = self.error_capture_ty(op, p, ranges).unwrap_or(op.cond_ty);
                            (ty, ComptimeVal::Error(v.low_u128() as u16))
                        }
                        _ => (op.cond_ty, switch_comptime(&self.sema.types, op.cond_ty, v)),
                    };
                    let val = TypedComptime::new(ty, v);
                    self.bind_local(cap.name.clone(), LocalEntry::Comptime(val));
                }
                _ => {
                    let base = match field {
                        Some((field_idx, fty)) => HirExpr {
                            kind: HirExprKind::UnionPayload {
                                base: Box::new(op.cond_ref.clone()),
                                field_idx,
                                checked: false,
                            },
                            ty: fty,
                            span: cap.span,
                        },
                        None => {
                            let mut b = op.cond_ref.clone();
                            b.ty = self.error_capture_ty(op, p, ranges).unwrap_or(b.ty);
                            b
                        }
                    };
                    let (cap_ty, cap_init) = if cap.is_ptr {
                        let mut pty = self.place_ptr_ty(&base, base.ty, false);
                        if field.is_some() && !p.is_inline && ranges.len() > 1 {
                            let attrs = self.place_attrs(op.cond_ref);
                            for range in ranges {
                                if let Some((i, ty)) =
                                    self.union_field_for(op.cond_ty, core::slice::from_ref(range))
                                {
                                    let place = self.sema.types.field_place(attrs, op.cond_ty, i);
                                    let next = self.sema.types.place_ptr(ty, place);
                                    pty = self.sema.peer_type_at(
                                        self.file,
                                        p.span,
                                        (pty, None),
                                        (next, Some(cap.span)),
                                    );
                                }
                            }
                        }
                        let addr = HirExpr {
                            kind: HirExprKind::AddrOf(Box::new(base)),
                            ty: pty,
                            span: cap.span,
                        };
                        (pty, addr)
                    } else {
                        (base.ty, base)
                    };
                    let cloc = self.alloc_local(cap.name.clone(), cap_ty, false, None, cap.span);
                    self.bind_local(
                        cap.name.clone(),
                        LocalEntry::Runtime {
                            id: cloc,
                            ty: cap_ty,
                            comptime_val: None,
                        },
                    );
                    stmts.push(HirStmt::InitLocal {
                        local: cloc,
                        value: Some(cap_init),
                        span: cap.span,
                    });
                }
            }
        }
        if let Some(tname) = p.tag_capture.as_ref().map(|c| &c.name)
            && tname != "_"
        {
            match single {
                Some(v) => {
                    let v = switch_comptime(&self.sema.types, op.tag_ty, v);
                    let val = TypedComptime::new(op.tag_ty, v);
                    self.bind_local(tname.clone(), LocalEntry::Comptime(val));
                }
                None => {
                    let tloc = self.alloc_local(tname.clone(), op.tag_ty, false, None, p.span);
                    self.bind_local(
                        tname.clone(),
                        LocalEntry::Runtime {
                            id: tloc,
                            ty: op.tag_ty,
                            comptime_val: None,
                        },
                    );
                    stmts.push(HirStmt::InitLocal {
                        local: tloc,
                        value: Some(op.disc.clone()),
                        span: p.span,
                    });
                }
            }
        }
        let b = self.check_expr_rl(p.body, rl);
        let b = self.check_branch(p.body, b, rl.ty());
        self.scopes.pop();
        if stmts.is_empty() {
            return b;
        }
        let ty = b.ty;
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(b)),
                ty,
                span: p.span,
            }),
            ty,
            span: p.span,
        }
    }

    /// Whether `e` cannot evaluate to an error by its form, as Zig's
    /// `nodeMayEvalToError` decides: an initializer, a literal, an operator
    /// other than `orelse`, an unlabeled block or a type.
    fn never_an_error(&self, mut e: ExprId) -> bool {
        loop {
            return match &self.sema.files[self.file.0 as usize].ast.expr(e).kind {
                ExprKind::Try(x)
                | ExprKind::Comptime(x)
                | ExprKind::NoSuspend(x)
                | ExprKind::UnwrapOptional(x) => {
                    e = *x;
                    continue;
                }
                ExprKind::ErrorValue(_)
                | ExprKind::Asm(_)
                | ExprKind::Ident(_)
                | ExprKind::Field { .. }
                | ExprKind::Deref(_)
                | ExprKind::Index { .. }
                | ExprKind::Call { .. }
                | ExprKind::If { .. }
                | ExprKind::While { .. }
                | ExprKind::For { .. }
                | ExprKind::Switch { .. }
                | ExprKind::Catch { .. }
                | ExprKind::Block { label: Some(_), .. } => false,
                ExprKind::Binary { op, .. } => *op != BinaryOp::Orelse,
                ExprKind::BuiltinCall { name, .. } => !matches!(
                    name.as_str(),
                    "as" | "call" | "errorCast" | "field" | "errorFromInt"
                ),
                _ => true,
            };
        }
    }

    /// Whether the error union `e` holds no error: a wrapped payload or a
    /// constant whose error code is 0. A `return` of one runs no errdefer.
    fn known_non_error(&self, e: &HirExpr) -> bool {
        matches!(self.sema.types.get(e.ty), TypeKind::ErrorUnion { .. })
            && match &e.kind {
                HirExprKind::ErrorUnionOk(_) => true,
                HirExprKind::ConstAggregate { bytes, .. } => bytes.get(..2) == Some(&[0, 0][..]),
                _ => false,
            }
    }

    fn check_return(&mut self, val_expr: Option<ExprId>, span: Span) -> HirExpr {
        if self.in_naked_fn() && self.inlined.is_empty() {
            let note = vec![(span, String::from("can only return using assembly"))];
            let msg = "cannot return from naked function";
            self.sema.err_with_notes(self.file, span, msg, note);
        }
        let val = val_expr.map(|ve| {
            let raw = self.check_expr(ve, Some(self.ret_ty));
            // As Zig's `ret_is_non_err`, an operand that cannot be an error
            // runs no errdefer, which is then never analyzed.
            let may_err = !self.never_an_error(ve)
                && matches!(
                    self.sema.types.get(raw.ty),
                    TypeKind::ErrorUnion { .. } | TypeKind::ErrorSet(_) | TypeKind::AnyError
                );
            (self.coerce_value(ve, raw, self.ret_ty), may_err)
        });
        self.return_value(val, span)
    }

    /// Leaves the function with `value`: a `return`, or a `break` out of the
    /// block an inlined body is analyzed in, as Zig's `analyzeRet`.
    fn leave_fn(&mut self, value: Option<Box<HirExpr>>, span: Span) -> HirExpr {
        let kind = match self.inlined.last() {
            Some(f) => {
                self.scopes[0].breaks += 1;
                HirExprKind::Break {
                    label: f.label,
                    value,
                }
            }
            None => HirExprKind::Return(value),
        };
        HirExpr {
            kind,
            ty: TypeId::NORETURN,
            span,
        }
    }

    /// The run-time `return` of the value a `comptime` block returned.
    fn comptime_return(&mut self, cv: TypedComptime, span: Span) -> HirExpr {
        if self.ret_ty == TypeId::VOID {
            return self.return_value(None, span);
        }
        let may_err = matches!(
            cv.val,
            ComptimeVal::Error(_) | ComptimeVal::ErrorUnion(Err(_))
        );
        let raw = self.comptime_to_hir(cv, Some(self.ret_ty), span);
        self.return_value(Some((raw, may_err)), span)
    }

    /// `return` with the analyzed operand `val` and whether it may be an error.
    fn return_value(&mut self, val: Option<(HirExpr, bool)>, span: Span) -> HirExpr {
        let mut stmts = Vec::new();
        let has_defers = self
            .scopes
            .iter()
            .any(|s| s.cleanups.iter().any(|c| matches!(c, DeferItem::Defer(_))));
        let has_errdefers = self.scopes.iter().any(|s| {
            s.cleanups
                .iter()
                .any(|c| matches!(c, DeferItem::ErrDefer { .. }))
        });

        let ret_val = match val {
            Some((raw, may_err)) => {
                let coerced = self.coerce_hir(raw, self.ret_ty);
                let may_err = may_err && !self.known_non_error(&coerced);
                let is_eu = matches!(
                    self.sema.types.get(self.ret_ty),
                    TypeKind::ErrorUnion { .. }
                );
                let known = (!is_eu && (has_defers || has_errdefers))
                    .then(|| self.known_value(&coerced))
                    .flatten();
                if let Some(cv) = known {
                    // As in Zig's ZIR, the operand keeps its value across the
                    // `defer`s; a type with no errors runs no `errdefer`.
                    stmts.push(HirStmt::Expr(coerced));
                    self.emit_cleanups_lifo(0, None, true, span, &mut stmts);
                    Some(Box::new(self.comptime_to_hir(cv, Some(self.ret_ty), span)))
                } else if has_defers || has_errdefers {
                    let rloc =
                        self.alloc_local(String::from("__ret"), self.ret_ty, false, None, span);
                    stmts.push(HirStmt::InitLocal {
                        local: rloc,
                        value: Some(coerced),
                        span,
                    });
                    let eloc = if has_errdefers
                        && may_err
                        && matches!(
                            self.sema.types.get(self.ret_ty),
                            TypeKind::ErrorUnion { .. }
                        ) {
                        let el = self.alloc_local(
                            String::from("__reterr"),
                            TypeId::ANYERROR,
                            false,
                            None,
                            span,
                        );
                        stmts.push(HirStmt::InitLocal {
                            local: el,
                            value: Some(HirExpr {
                                kind: HirExprKind::ErrorUnionCode(Box::new(HirExpr {
                                    kind: HirExprKind::Local(rloc),
                                    ty: self.ret_ty,
                                    span,
                                })),
                                ty: TypeId::ANYERROR,
                                span,
                            }),
                            span,
                        });
                        Some(el)
                    } else {
                        None
                    };
                    self.emit_cleanups_lifo(0, eloc, true, span, &mut stmts);
                    Some(Box::new(HirExpr {
                        kind: HirExprKind::Local(rloc),
                        ty: self.ret_ty,
                        span,
                    }))
                } else {
                    Some(Box::new(coerced))
                }
            }
            None => {
                if has_defers {
                    self.emit_defers_from(0, &mut stmts);
                }
                if matches!(
                    self.sema.types.get(self.ret_ty),
                    TypeKind::ErrorUnion { .. }
                ) {
                    Some(Box::new(HirExpr {
                        kind: HirExprKind::ErrorUnionOk(Box::new(self.void_expr(span))),
                        ty: self.ret_ty,
                        span,
                    }))
                } else {
                    None
                }
            }
        };

        let ret_hir = self.leave_fn(ret_val, span);
        if stmts.is_empty() {
            ret_hir
        } else {
            stmts.push(HirStmt::Expr(ret_hir));
            HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts,
                    result: None,
                    ty: TypeId::NORETURN,
                    span,
                }),
                ty: TypeId::NORETURN,
                span,
            }
        }
    }

    /// The scope a `break` or `continue` transfers to: the one its label
    /// names, else the innermost loop. A labeled switch is reached only by
    /// its label.
    fn find_target_scope(&self, label: Option<&str>) -> Option<(usize, u32)> {
        for (i, s) in self.scopes.iter().enumerate().rev() {
            if let Some(target_name) = label {
                if let Some((ref name, id)) = s.label
                    && name == target_name
                {
                    return Some((i, id));
                }
            } else if s.is_loop && s.switch_operand.is_none() {
                if let Some(id) = s.loop_id {
                    return Some((i, id));
                }
                if let Some((_, id)) = s.label {
                    return Some((i, id));
                }
            }
        }
        None
    }

    /// `comptime break :blk v` and `comptime continue`: control transfers at
    /// run time and the operand is evaluated at comptime. `None` for any
    /// other operand of `comptime`. A statement's operand is the block the
    /// parser wraps it in.
    fn check_comptime_transfer(&mut self, e: ExprId) -> Option<HirExpr> {
        let ast = &self.sema.files[self.file.0 as usize].ast;
        let mut ie = ast.expr(e).clone();
        if let ExprKind::Block { label: None, stmts } = &ie.kind
            && let [s] = stmts.as_slice()
            && let StmtKind::Expr(inner) = ast.stmt(*s).kind
        {
            ie = ast.expr(inner).clone();
        }
        Some(match ie.kind {
            ExprKind::Break { label, value } => {
                self.check_break(label.as_deref(), value, true, ie.span)
            }
            ExprKind::Continue { label, value } => {
                self.check_continue(label.as_deref(), value, true, ie.span)
            }
            // `comptime if (c) break;`: the branch `c` selects, at comptime.
            ExprKind::If {
                cond,
                capture: None,
                then_expr,
                else_expr,
                ..
            } if self.transfers_control(then_expr)
                || else_expr.is_some_and(|x| self.transfers_control(x)) =>
            {
                let c = self.eval_comptime_checked(cond, Some(TypeId::BOOL), ie.span)?;
                let branch = match c.val {
                    ComptimeVal::Bool(true) => Some(then_expr),
                    ComptimeVal::Bool(false) => else_expr,
                    _ => return None,
                };
                let Some(b) = branch else {
                    return Some(self.void_expr(ie.span));
                };
                if let Some(h) = self.check_comptime_transfer(b) {
                    return Some(h);
                }
                let cv = self.eval_comptime_checked(b, None, ie.span)?;
                self.comptime_to_hir(cv, None, ie.span)
            }
            _ => return None,
        })
    }

    /// Whether `e` is a `break` or `continue`, alone or in a block.
    fn transfers_control(&self, e: ExprId) -> bool {
        let ast = &self.sema.files[self.file.0 as usize].ast;
        match &ast.expr(e).kind {
            ExprKind::Break { .. } | ExprKind::Continue { .. } => true,
            ExprKind::Block { label: None, stmts } => match stmts.as_slice() {
                [s] => matches!(ast.stmt(*s).kind, StmtKind::Expr(x) if self.transfers_control(x)),
                _ => false,
            },
            _ => false,
        }
    }

    /// Expression `e`, evaluated at comptime when `comptime`.
    fn check_operand(&mut self, e: ExprId, rl: &ResultLoc, comptime: bool) -> HirExpr {
        if !comptime {
            return self.check_expr_rl(e, rl);
        }
        let target = rl.ty();
        let span = self.sema.files[self.file.0 as usize].ast.expr(e).span;
        match self.eval_comptime_checked(e, target, span) {
            Some(cv) => self.comptime_to_hir(cv, target, span),
            None => self.void_expr(span),
        }
    }

    fn check_break(
        &mut self,
        label: Option<&str>,
        value: Option<ExprId>,
        comptime: bool,
        span: Span,
    ) -> HirExpr {
        let Some((sidx, lid)) = self.find_target_scope(label) else {
            self.sema.err(self.file, span, "break target not found");
            return self.void_expr(span);
        };
        let rl = self.scopes[sidx].break_rl.clone();
        let target_ty = rl.ty();
        self.scopes[sidx].breaks += 1;
        let val = value.map(|ve| {
            let h = self.check_operand(ve, &rl, comptime);
            let (prev_at, at) = (self.scopes[sidx].break_at, Some(self.expr_span(ve)));
            let elems = rl.elems();
            let bty = match self.scopes[sidx].break_ty {
                Some(prev) => self.merge_in(target_ty, span, (prev, prev_at), (h.ty, at), elems),
                None => h.ty,
            };
            self.scopes[sidx].break_ty = Some(bty);
            self.scopes[sidx].break_at = prev_at.or(at);
            // Without a result type, the operand is coerced once, to the peer
            // type of all the `break`s, where its block or loop ends.
            Box::new(match self.result_type(target_ty) {
                Some(t) => self.coerce_value(ve, h, t),
                None => h,
            })
        });
        let val = match value {
            Some(_) => val,
            None => self.void_break(sidx, span),
        };
        let mut defers = Vec::new();
        self.emit_defers_from(sidx, &mut defers);
        let mut stmts = Vec::new();
        // The operand is evaluated before the defers the `break` runs.
        let val = match val {
            Some(v)
                if !defers.is_empty()
                    && constant_of(&v).is_none()
                    && !self.sema.comptime_only(v.ty) =>
            {
                let by_ref = matches!(rl, ResultLoc::Ref(_));
                Some(Box::new(self.evaluate_first(*v, by_ref, &mut stmts)))
            }
            v => v,
        };
        stmts.append(&mut defers);
        let brk = HirExpr {
            kind: HirExprKind::Break {
                label: lid,
                value: val,
            },
            ty: TypeId::NORETURN,
            span,
        };
        if stmts.is_empty() {
            brk
        } else {
            stmts.push(HirStmt::Expr(brk));
            HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts,
                    result: None,
                    ty: TypeId::NORETURN,
                    span,
                }),
                ty: TypeId::NORETURN,
                span,
            }
        }
    }

    /// The `{}` that a `break` with no operand gives the scope `sidx`: its
    /// type joins the scope's break type, and under a result type it is the
    /// `break`'s operand, coerced.
    fn void_break(&mut self, sidx: usize, span: Span) -> Option<Box<HirExpr>> {
        let target_ty = self.scopes[sidx].break_rl.ty();
        let (at, sc) = (Some(span), &self.scopes[sidx]);
        let prev_at = sc.break_at;
        let bty = match sc.break_ty {
            Some(p) => self.merge_type(target_ty, span, (p, prev_at), (TypeId::VOID, at)),
            None => TypeId::VOID,
        };
        let sc = &mut self.scopes[sidx];
        sc.break_ty = Some(bty);
        sc.break_at = prev_at.or(at);
        let t = self.result_type(target_ty).filter(|&t| t != TypeId::VOID)?;
        self.void_under(Some(t), span).map(Box::new)
    }

    /// `{}`, coerced to the result type `t` if any: `None` when it does not
    /// coerce, which `coerce_hir` reports.
    fn void_under(&mut self, t: Option<TypeId>, span: Span) -> Option<HirExpr> {
        let v = self.void_expr(span);
        let Some(t) = t else {
            return Some(v);
        };
        let coerces = self.sema.coercion_ok(TypeId::VOID, t, false);
        let h = self.coerce_hir(v, t);
        coerces.then_some(h)
    }

    /// `e` evaluated into a temporary ahead of `out`: the temporary, or the
    /// place it points to when `by_ref`.
    fn evaluate_first(&mut self, e: HirExpr, by_ref: bool, out: &mut Vec<HirStmt>) -> HirExpr {
        let (ty, span) = (e.ty, e.span);
        let (init, held_ty) = match by_ref {
            true => {
                let pty = self.sema.types.intern_one_ptr(ty, false);
                let addr = HirExpr {
                    kind: HirExprKind::AddrOf(Box::new(e)),
                    ty: pty,
                    span,
                };
                (addr, pty)
            }
            false => (e, ty),
        };
        let local = self.alloc_local(String::from("__break"), held_ty, false, None, span);
        out.push(HirStmt::InitLocal {
            local,
            value: Some(init),
            span,
        });
        let held = HirExpr {
            kind: HirExprKind::Local(local),
            ty: held_ty,
            span,
        };
        match by_ref {
            true => HirExpr {
                kind: HirExprKind::Deref(Box::new(held)),
                ty,
                span,
            },
            false => held,
        }
    }

    fn check_continue(
        &mut self,
        label: Option<&str>,
        value: Option<ExprId>,
        comptime: bool,
        span: Span,
    ) -> HirExpr {
        let Some((sidx, lid)) = self.find_target_scope(label) else {
            self.sema.err(self.file, span, "continue target not found");
            return self.void_expr(span);
        };
        self.scopes[sidx].continues += 1;
        let cont_ty = self.scopes[sidx].continue_ty;
        let operand = self.scopes[sidx].switch_operand;
        let mut stmts = Vec::new();
        if let Some(ve) = value {
            let h = self.check_operand(ve, &ResultLoc::of(cont_ty), comptime);
            let h = match cont_ty {
                Some(ct) => self.coerce_value(ve, h, ct),
                None => h,
            };
            match operand {
                Some((loc, by_ref)) => {
                    let ty = self.locals[loc.0 as usize].ty;
                    let rhs = if by_ref {
                        HirExpr {
                            kind: HirExprKind::AddrOf(Box::new(h)),
                            ty,
                            span,
                        }
                    } else {
                        h
                    };
                    stmts.push(HirStmt::Assign {
                        lhs: HirExpr {
                            kind: HirExprKind::Local(loc),
                            ty,
                            span,
                        },
                        rhs,
                        span,
                    });
                }
                None => self.sema.err(
                    self.file,
                    span,
                    "only a labeled switch's `continue` takes an operand",
                ),
            }
        }
        self.emit_defers_from(sidx + 1, &mut stmts);
        let cont = if let Some(iter_lid) = self.scopes[sidx].inline_continue_label {
            HirExpr {
                kind: HirExprKind::Break {
                    label: iter_lid,
                    value: None,
                },
                ty: TypeId::NORETURN,
                span,
            }
        } else {
            HirExpr {
                kind: HirExprKind::Continue { label: lid },
                ty: TypeId::NORETURN,
                span,
            }
        };
        if stmts.is_empty() {
            cont
        } else {
            stmts.push(HirStmt::Expr(cont));
            HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts,
                    result: None,
                    ty: TypeId::NORETURN,
                    span,
                }),
                ty: TypeId::NORETURN,
                span,
            }
        }
    }

    fn unwrap_rls_target(&self, mut ty: Option<TypeId>) -> Option<TypeId> {
        loop {
            match ty.map(|t| self.sema.types.get(t)) {
                Some(TypeKind::ErrorUnion { payload, .. }) => ty = Some(*payload),
                Some(TypeKind::Optional(inner)) => ty = Some(*inner),
                _ => return ty,
            }
        }
    }

    /// `@unionInit(U, name, payload)`: the union `U` with field `name` holding
    /// `payload`.
    fn check_union_init(&mut self, args: &[ExprId], span: Span) -> HirExpr {
        let env = self.current_comptime_env();
        let uty = args
            .first()
            .and_then(|&a| self.sema.eval_type_expr(self.file, self.cid, &env, a))
            .unwrap_or(TypeId::VOID);
        let fname = args
            .get(1)
            .and_then(|&a| {
                self.sema
                    .eval_comptime_expr(self.file, self.cid, &env, a, None)
            })
            .and_then(|cv| cv.val.as_bytes(&self.sema.heap, &self.sema.types))
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or_default();
        self.sema.ensure_fields(uty);
        if let TypeKind::Union(u) = self.sema.types.get(uty).clone()
            && let Some((idx, f)) = u.fields.iter().enumerate().find(|(_, f)| f.name == fname)
        {
            let pv = if f.ty == TypeId::VOID {
                None
            } else {
                args.get(2).map(|&a| {
                    let h = self.check_expr(a, Some(f.ty));
                    Box::new(self.coerce_value(a, h, f.ty))
                })
            };
            return HirExpr {
                kind: HirExprKind::UnionInit {
                    field_idx: idx,
                    payload: pv,
                },
                ty: uty,
                span,
            };
        }
        self.void_expr(span)
    }

    /// `@ptrCast`, `@alignCast`, `@constCast` and `@volatileCast`.
    fn check_ptr_cast(
        &mut self,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        // As AstGen's `ptrCast`, a chain of only `@constCast` and
        // `@volatileCast` takes no result type: its value has the
        // operand's type without those qualifiers.
        let no_dest = matches!(name, "constCast" | "volatileCast")
            && !self.sema.ptr_cast_chain_has_dest(self.file, args[0]);
        let dst_raw = match no_dest {
            true => None,
            false => self.sema.cast_dest(name, target_ty),
        };
        // As AstGen's `ptrCast`, the chain's innermost operand takes no
        // result type; a cast in the chain takes the chain's.
        let chained = match &self.sema.files[self.file.0 as usize].ast.expr(args[0]).kind {
            ExprKind::BuiltinCall { name, .. } => matches!(
                name.as_str(),
                "ptrCast"
                    | "alignCast"
                    | "constCast"
                    | "volatileCast"
                    | "addrSpaceCast"
                    | "fieldParentPtr"
            ),
            _ => false,
        };
        let inner_target = match matches!(name, "alignCast" | "constCast" | "volatileCast") {
            true => dst_raw.filter(|_| chained),
            false => None,
        };
        let v = self.check_expr(args[0], inner_target);
        // With no result type, `@constCast` and `@volatileCast` drop their qualifier.
        let own = match name {
            "constCast" => self.sema.types.without_qualifier(v.ty, true),
            "volatileCast" => self.sema.types.without_qualifier(v.ty, false),
            _ => v.ty,
        };
        let dst = if !matches!(self.sema.types.get(v.ty), TypeKind::Optional(_)) {
            self.unwrap_rls_target(dst_raw).unwrap_or(own)
        } else {
            dst_raw.unwrap_or(own)
        };
        if !no_dest {
            self.sema.ensure_pointee_layout(v.ty);
            self.sema.ensure_pointee_layout(dst);
        }
        let slice_len = (name == "ptrCast")
            .then(|| self.ptr_cast_slice_len(v.ty, dst, span))
            .flatten();
        let (ptr_ty, len) = match slice_len {
            Some((many, len)) => (many, Some(len)),
            None => (dst, None),
        };
        let ptr = HirExpr {
            kind: HirExprKind::Cast {
                kind: HirCastKind::PtrCast,
                operand: Box::new(v),
            },
            ty: ptr_ty,
            span,
        };
        let Some(len) = len else {
            return ptr;
        };
        let len = HirExpr {
            kind: HirExprKind::Int(i128::from(len)),
            ty: TypeId::USIZE,
            span,
        };
        HirExpr {
            kind: HirExprKind::SliceInit {
                ptr: Box::new(ptr),
                len: Box::new(len),
            },
            ty: dst,
            span,
        }
    }

    /// `@setRuntimeSafety`, `@setFloatMode`, `@branchHint`, and `@prefetch`,
    /// whose options are comptime-known.
    fn check_option_builtin(&mut self, name: &str, args: &[ExprId], span: Span) -> Option<HirExpr> {
        let opt = match name {
            "setRuntimeSafety" => options::RUNTIME_SAFETY,
            "setFloatMode" => options::FLOAT_MODE,
            "branchHint" => options::BRANCH_HINT,
            "prefetch" => options::PREFETCH_OPTIONS,
            _ => return None,
        };
        let ptr = (name == "prefetch").then(|| self.check_expr(args[0], None));
        if let Some(p) = &ptr
            && !matches!(self.sema.types.get(p.ty), TypeKind::Pointer(_))
        {
            let found = self.sema.types.type_name(p.ty);
            let msg = format!("expected pointer, found `{found}`");
            self.sema.err(self.file, self.expr_span(args[0]), msg);
        }
        let Some(cv) = self.option_operand(*args.last()?, opt) else {
            return Some(self.void_expr(span));
        };
        if let (ComptimeVal::Bool(on), "setRuntimeSafety") = (&cv.val, name) {
            if *on {
                self.sema.panic_namespace();
            }
            let on = HirExpr {
                kind: HirExprKind::Bool(*on),
                ty: TypeId::BOOL,
                span,
            };
            let op = HirBuiltinOp::SetRuntimeSafety;
            let kind = HirExprKind::Builtin { op, args: vec![on] };
            return Some(HirExpr {
                kind,
                ty: TypeId::VOID,
                span,
            });
        }
        let Some(ptr) = ptr else {
            return Some(self.void_expr(span));
        };
        let stmts = vec![HirStmt::Expr(ptr)];
        let (label, result, ty) = (None, None, TypeId::VOID);
        let block = HirBlock {
            label,
            stmts,
            result,
            ty,
            span,
        };
        Some(HirExpr {
            kind: HirExprKind::Block(block),
            ty,
            span,
        })
    }

    fn check_builtin(
        &mut self,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        if let Some(h) = self.check_option_builtin(name, args, span) {
            return h;
        }
        let env = self.current_comptime_env();
        // Purely comptime builtins:
        match name {
            _ if (name != "TypeOf" && super::reify::is_reflection_builtin(name))
                || (matches!(
                    name,
                    "atomicLoad" | "atomicStore" | "atomicRmw" | "cmpxchgStrong" | "cmpxchgWeak"
                ) && self.comptime_var_dest(args[1]).is_some())
                || matches!(
                    name,
                    "embedFile"
                        | "compileError"
                        | "compileLog"
                        | "export"
                        | "extern"
                        | "setEvalBranchQuota"
                        | "src"
                        | "disableInstrumentation"
                        | "disableIntrinsics"
                ) =>
            {
                let mut frame = super::eval::EvalFrame::new(&env);
                let diags = self.sema.reports;
                self.sema.comptime_stop = None;
                if let Some(cv) = self.sema.eval_comptime_builtin(
                    EvalSite {
                        file: self.file,
                        cid: self.cid,
                        span,
                    },
                    &mut frame,
                    name,
                    args,
                    target_ty,
                ) {
                    return self.comptime_to_hir(cv, target_ty, span);
                }
                if self.sema.reports == diags {
                    let msg = "unable to resolve comptime value";
                    self.sema.err_comptime_failed(self.file, span, msg);
                }
                self.void_expr(span)
            }
            "inComptime" => HirExpr {
                kind: HirExprKind::Bool(false),
                ty: TypeId::BOOL,
                span,
            },
            "call" => self.check_call_builtin(args, target_ty, span),
            "wasmMemorySize" | "wasmMemoryGrow" => {
                let site = EvalSite {
                    file: self.file,
                    cid: self.cid,
                    span,
                };
                let Some(index) = self.sema.wasm_memory_index(site, &env, name, args[0]) else {
                    return self.void_expr(span);
                };
                let index = HirExpr {
                    kind: HirExprKind::Int(index),
                    ty: TypeId::U32,
                    span: self.expr_span(args[0]),
                };
                let (op, ty, args) = if name == "wasmMemorySize" {
                    (HirBuiltinOp::WasmMemorySize, TypeId::USIZE, vec![index])
                } else {
                    let d = self.check_expr(args[1], Some(TypeId::USIZE));
                    let delta = self.coerce_value(args[1], d, TypeId::USIZE);
                    (
                        HirBuiltinOp::WasmMemoryGrow,
                        TypeId::ISIZE,
                        vec![index, delta],
                    )
                };
                HirExpr {
                    kind: HirExprKind::Builtin { op, args },
                    ty,
                    span,
                }
            }
            "TypeOf" => {
                // The type is the comptime evaluation's; one that failed
                // leaves the operands' peer type to be reported here.
                let peers: Vec<Peer> = (args.iter())
                    .map(|&a| (self.check_expr(a, None).ty, Some(self.expr_span(a))))
                    .collect();
                self.sema.peer_types_at(self.file, span, &peers);
                HirExpr {
                    kind: HirExprKind::Void,
                    ty: TypeId::TYPE,
                    span,
                }
            }
            "as" => {
                let dst = args
                    .first()
                    .and_then(|&a| self.sema.eval_type_expr(self.file, self.cid, &env, a))
                    .unwrap_or(TypeId::VOID);
                match args.get(1) {
                    Some(&a) => {
                        let val = self.check_expr(a, Some(dst));
                        self.coerce_value(a, val, dst)
                    }
                    None => self.void_expr(span),
                }
            }
            "field" => {
                let fname = args
                    .get(1)
                    .and_then(|&a| {
                        self.sema
                            .eval_comptime_expr(self.file, self.cid, &env, a, None)
                    })
                    .and_then(|cv| cv.val.as_bytes(&self.sema.heap, &self.sema.types))
                    .and_then(|b| String::from_utf8(b).ok())
                    .unwrap_or_default();
                if let Some(&base_e) = args.first() {
                    let name_at = args.get(1).map_or(span, |&a| self.expr_span(a));
                    return self.check_field(base_e, (&fname, name_at), target_ty, span);
                }
                self.void_expr(span)
            }
            "unionInit" => self.check_union_init(args, span),
            "intCast" => {
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(TypeId::I64);
                let v = self.check_expr(args[0], None);
                if let HirExprKind::Int(iv) = v.kind {
                    self.sema.check_int_fits(self.file, span, iv, v.ty, dst);
                    let wrapped = if let Some((signed, bits)) = self.sema.types.int_info(dst) {
                        wrap_int(iv, signed, bits)
                    } else {
                        iv
                    };
                    return HirExpr {
                        kind: HirExprKind::Int(wrapped),
                        ty: dst,
                        span,
                    };
                }
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntCast,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            // Error return traces are off (`builtin.have_error_return_tracing`).
            "errorReturnTrace" => {
                let st = self.sema.std_builtin_type("StackTrace");
                let ty = st.map_or(TypeId::NULL, |st| {
                    let p = self.sema.types.intern_one_ptr(st, false);
                    self.sema.types.intern_optional(p)
                });
                let null = HirExpr {
                    kind: HirExprKind::Null,
                    ty: TypeId::NULL,
                    span,
                };
                self.coerce_hir(null, ty)
            }
            "truncate" => {
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(TypeId::U8);
                // A `comptime_int` operand, of any width, truncates at comptime.
                if let Some(cv) = self.try_eval_comptime(args[0], None)
                    && cv.ty == TypeId::COMPTIME_INT
                    && let Some(v) = int_value(&self.sema.types, &cv.val, cv.ty)
                    && let Some(t) = int_of_type(&self.sema.types, &v, dst, true)
                {
                    return self.comptime_to_hir(TypedComptime::new(dst, t), Some(dst), span);
                }
                let v = self.check_expr(args[0], None);
                if let HirExprKind::Int(iv) = v.kind {
                    let wrapped = if let Some((signed, bits)) = self.sema.types.int_info(dst) {
                        wrap_int(iv, signed, bits)
                    } else {
                        iv
                    };
                    return HirExpr {
                        kind: HirExprKind::Int(wrapped),
                        ty: dst,
                        span,
                    };
                }
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::Truncate,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "floatCast" => {
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(TypeId::F64);
                let v = self.check_expr(args[0], None);
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::FloatToFloat,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "floatFromInt" | "intToFloat" => {
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(TypeId::F64);
                let v = self.check_expr(args[0], None);
                // A comptime-known integer converts at compile time, as Zig's
                // `floatFromIntAdvanced`, to the nearest value.
                let known = match &v.kind {
                    HirExprKind::Int(i) => int_value(&self.sema.types, &ComptimeVal::Int(*i), v.ty),
                    HirExprKind::WideInt(b) => Some(b.clone()),
                    _ => None,
                };
                if let Some(b) = known.filter(|_| self.sema.types.is_float(dst)) {
                    let fmt = float_format(&self.sema.types, dst);
                    return self.float_lit(F128::from_big(&b, fmt), dst, span);
                }
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntToFloat,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "intFromFloat" => {
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(TypeId::I64);
                let v = self.check_expr(args[0], None);
                if !self.sema.check_float_operand(self.file, v.span, v.ty) {
                    return self.void_expr(span);
                }
                if v.ty == TypeId::COMPTIME_INT && self.sema.types.is_int(dst) {
                    return self.coerce_hir(v, dst);
                }
                if let HirExprKind::Float(fv) = v.kind
                    && self.sema.types.is_int(dst)
                {
                    return match self.sema.int_from_float(self.file, span, fv, dst, false) {
                        Some(val) => self.comptime_to_hir(TypedComptime::new(dst, val), None, span),
                        None => self.void_expr(span),
                    };
                }
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::FloatToInt,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "intFromBool" => {
                // A vector of `bool` converts lane by lane to a vector of `u1`.
                let v = self.check_expr(args[0], Some(TypeId::BOOL));
                let (v, ty) = match self.sema.types.get(v.ty).clone() {
                    TypeKind::Vector(vt) if vt.child == TypeId::BOOL => {
                        (v, self.sema.types.intern_vector(vt.len, TypeId::U1))
                    }
                    _ => (self.coerce_value(args[0], v, TypeId::BOOL), TypeId::U1),
                };
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::BoolToInt,
                        operand: Box::new(v),
                    },
                    ty,
                    span,
                }
            }
            "intFromEnum" | "backingInt" => {
                let mut v = self.check_expr(args[0], None);
                if let TypeKind::Union(u) = self.sema.types.get(v.ty).clone()
                    && let Some(tty) = u.tag_ty
                {
                    v = HirExpr {
                        kind: HirExprKind::UnionTag(Box::new(v)),
                        ty: tty,
                        span,
                    };
                }
                let dst = self
                    .sema
                    .types
                    .backing_int_of(v.ty)
                    .or(target_ty)
                    .unwrap_or(TypeId::I64);
                let kind = if matches!(
                    self.sema.types.get(v.ty),
                    TypeKind::Struct(_) | TypeKind::Union(_)
                ) {
                    HirCastKind::BitCast
                } else {
                    HirCastKind::IntToInt
                };
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "enumFromInt" | "fromBackingInt" => {
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(TypeId::I64);
                self.sema.ensure_type_laid_out(dst);
                // `@fromBackingInt` coerces its operand to the backing integer.
                let backing = (name == "fromBackingInt")
                    .then(|| self.sema.types.backing_int_of(dst))
                    .flatten();
                let v = self.check_expr(args[0], backing);
                let v = match backing {
                    Some(b) => self.coerce_value(args[0], v, b),
                    None => v,
                };
                let kind = match self.sema.types.get(dst) {
                    TypeKind::Struct(_) | TypeKind::Union(_) => HirCastKind::BitCast,
                    TypeKind::Enum(_) => HirCastKind::EnumFromInt,
                    _ => HirCastKind::IntToInt,
                };
                if name == "enumFromInt"
                    && let Some(val) = self
                        .const_value(&v)
                        .map(|n| TypedComptime::new(v.ty, n))
                        .or_else(|| self.try_eval_comptime(args[0], None))
                {
                    self.sema.enum_from_int(self.file, span, dst, val);
                }
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "intFromError" => {
                let v = self.check_expr(args[0], None);
                if let Some(code) = self.sema.sole_error_code(v.ty) {
                    return HirExpr {
                        kind: HirExprKind::Int(code),
                        ty: TypeId::U16,
                        span,
                    };
                }
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntToInt,
                        operand: Box::new(v),
                    },
                    ty: TypeId::U16,
                    span,
                }
            }
            "errorFromInt" => {
                let v = self.check_expr(args[0], Some(TypeId::U16));
                let v = self.coerce_value(args[0], v, TypeId::U16);
                let (code, local) = self.error_code_local(v, span);
                let cast = HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::IntToInt,
                        operand: Box::new(local),
                    },
                    ty: TypeId::ANYERROR,
                    span,
                };
                self.checked_error_code(code, false, None, cast)
            }
            "errorCast" => self.check_error_cast(args[0], target_ty, span),
            "ptrCast" | "alignCast" | "constCast" | "volatileCast" => {
                self.check_ptr_cast(name, args, target_ty, span)
            }
            "intFromPtr" => {
                let v = self.check_expr(args[0], None);
                let ty = self.sema.int_from_ptr_type(v.ty);
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::PtrToInt,
                        operand: Box::new(v),
                    },
                    ty,
                    span,
                }
            }
            "ptrFromInt" => {
                let dst = self
                    .sema
                    .cast_dest(name, target_ty)
                    .unwrap_or(self.sema.types.intern_one_ptr(TypeId::U8, false));
                self.sema.ensure_pointee_layout(dst);
                let v = self.check_expr(args[0], Some(TypeId::USIZE));
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::PtrFromInt,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "bitCast" => {
                let v = self.check_expr(args[0], None);
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(v.ty);
                let at = self.sema.files[self.file.0 as usize].ast.expr(args[0]).span;
                self.sema.check_bitcast(self.file, span, at, v.ty, dst);
                HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::BitCast,
                        operand: Box::new(v),
                    },
                    ty: dst,
                    span,
                }
            }
            "fieldParentPtr" => {
                // `@fieldParentPtr("field_name", field_ptr)`
                let fname = self
                    .sema
                    .eval_comptime_expr(self.file, self.cid, &env, args[0], None)
                    .and_then(|cv| cv.val.as_bytes(&self.sema.heap, &self.sema.types))
                    .and_then(|b| String::from_utf8(b).ok())
                    .unwrap_or_default();
                let ptr = self.check_expr(args[1], None);
                let dst = self.sema.cast_dest(name, target_ty).unwrap_or(ptr.ty);
                let parent_ty = match self.sema.types.get(dst) {
                    TypeKind::Pointer(p) => p.child,
                    _ => dst,
                };
                self.sema.ensure_fields(parent_ty);
                // A union's fields all start at its payload; a packed struct's
                // field pointer addresses the struct, its host integer.
                let offset = match self.sema.types.get(parent_ty) {
                    TypeKind::Struct(s) => {
                        (s.fields.iter().find(|f| f.name == fname)).map(|f| match s.layout {
                            ContainerLayout::Packed => 0,
                            _ => f.offset,
                        })
                    }
                    TypeKind::Union(u) => u
                        .fields
                        .iter()
                        .any(|f| f.name == fname)
                        .then_some(u.payload_offset),
                    _ => None,
                };
                let idx = match self.sema.types.get(parent_ty) {
                    TypeKind::Struct(s) => s.fields.iter().position(|f| f.name == fname),
                    TypeKind::Union(u) => u.fields.iter().position(|f| f.name == fname),
                    _ => None,
                };
                if let Some(idx) = idx
                    && !(self.sema).field_parent_ptr_aligned(self.file, span, args[1], dst, idx)
                {
                    return self.void_expr(span);
                }
                let Some(offset) = offset.map(|o| o as i64) else {
                    let at = self.expr_span(args[0]);
                    if !self
                        .sema
                        .report_missing_field(self.file, at, parent_ty, &fname)
                    {
                        let tname = self.sema.types.type_name(parent_ty);
                        let msg = format!("type `{tname}` does not support field access");
                        self.sema.err(self.file, at, msg);
                    }
                    return self.void_expr(span);
                };
                HirExpr {
                    kind: HirExprKind::PtrByteOffset {
                        base: Box::new(ptr),
                        byte_offset: -offset,
                    },
                    ty: dst,
                    span,
                }
            }
            _ => self.check_operation_builtin(name, args, target_ty, span, &env),
        }
    }

    /// `@name(arg)` of a float math builtin, or `@abs`, with result type
    /// `target_ty`.
    fn check_unary_math(
        &mut self,
        name: &str,
        arg: ExprId,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        // Rounding to an integer result type, or a vector of integers,
        // converts the rounded float, as Zig's `zirRoundCast`.
        let int_dst = self
            .sema
            .cast_dest(name, target_ty)
            .filter(|&t| self.sema.types.is_int(self.sema.types.scalar_type(t)))
            .filter(|_| matches!(name, "floor" | "ceil" | "trunc" | "round"));
        // Zig gives the operand of `@abs` no result type.
        let at = self.expr_span(arg);
        let operand_ty = match name {
            "abs" => None,
            _ => match (self.sema).float_operand_type(self.file, at, name, target_ty) {
                Ok(t) => t,
                Err(()) => return self.void_expr(span),
            },
        };
        // The operand of a rounding builtin takes the type as a hint only.
        let rounds = matches!(name, "floor" | "ceil" | "trunc" | "round");
        let a = self.check_expr(arg, operand_ty);
        let a = match operand_ty {
            Some(t) if !rounds => self.coerce_value(arg, a, t),
            _ => a,
        };
        let to_result = rounds && target_ty.is_some();
        if name != "abs" && !(self.sema).check_float_math_operand(self.file, at, a.ty, to_result) {
            return self.void_expr(span);
        }
        // A comptime-known operand gives a comptime-known result.
        if let Some(val) = literal_val(&a.kind) {
            let (v, reports) = (TypedComptime::new(a.ty, val), self.sema.reports);
            let folded = if name == "abs" {
                self.sema.comptime_abs(v)
            } else {
                self.sema
                    .unary_math_value(self.file, span, name, v, int_dst)
            };
            match folded {
                Some(cv) => return self.comptime_to_hir(cv, None, span),
                None if self.sema.reports != reports => return self.void_expr(span),
                None => {}
            }
        }
        let rty = a.ty;
        let out_ty = if name == "abs" {
            self.sema.abs_type(rty)
        } else {
            rty
        };
        let op = match name {
            "sqrt" => HirBuiltinOp::Sqrt,
            "sin" => HirBuiltinOp::Sin,
            "cos" => HirBuiltinOp::Cos,
            "tan" => HirBuiltinOp::Tan,
            "exp" => HirBuiltinOp::Exp,
            "exp2" => HirBuiltinOp::Exp2,
            "log" => HirBuiltinOp::Log,
            "log2" => HirBuiltinOp::Log2,
            "log10" => HirBuiltinOp::Log10,
            "floor" => HirBuiltinOp::Floor,
            "ceil" => HirBuiltinOp::Ceil,
            "trunc" => HirBuiltinOp::Trunc,
            "round" => HirBuiltinOp::Round,
            _ => HirBuiltinOp::Abs,
        };
        let res = HirExpr {
            kind: HirExprKind::Builtin { op, args: vec![a] },
            ty: out_ty,
            span,
        };
        match int_dst {
            Some(dst) => HirExpr {
                kind: HirExprKind::Cast {
                    kind: HirCastKind::FloatToInt,
                    operand: Box::new(res),
                },
                ty: dst,
                span,
            },
            None => res,
        }
    }

    fn va_list_type(&mut self) -> TypeId {
        if let Some(ty) = self.sema.std_builtin_type("VaList") {
            return ty;
        }
        // A freestanding compilation without std still needs the cursor
        // or the register-save-area structure in its target's layout.
        let target = self.sema.config.target;
        let types = &mut self.sema.types;
        match target {
            crate::Target::LinuxX64 => types.intern_array(3, TypeId::USIZE, None),
            crate::Target::LinuxAarch64 => types.intern_array(4, TypeId::USIZE, None),
            t if t.is_wasm() => types.intern_one_ptr(TypeId::ANYOPAQUE, false),
            _ => types.intern_one_ptr(TypeId::U8, false),
        }
    }

    fn check_va_builtin(
        &mut self,
        name: &str,
        args: &[ExprId],
        span: Span,
        env: &EvalEnv,
    ) -> HirExpr {
        let list = self.va_list_type();
        if name == "cVaStart" {
            if !self.sema.hir_fns[self.fn_id.0 as usize].is_varargs {
                self.sema
                    .err(self.file, span, "'@cVaStart' in a non-variadic function");
                return self.void_expr(span);
            }
            return HirExpr {
                kind: HirExprKind::VaStart,
                ty: list,
                span,
            };
        }
        let ptr = self.sema.types.intern_one_ptr(list, false);
        let ap = self.check_expr(args[0], Some(ptr));
        let ap = Box::new(self.coerce_value(args[0], ap, ptr));
        let (kind, ty) = match name {
            "cVaCopy" => (HirExprKind::VaCopy(ap), list),
            "cVaEnd" => (HirExprKind::VaEnd(ap), TypeId::VOID),
            "cVaArg" => {
                let Some(ty) = self.sema.eval_type_expr(self.file, self.cid, env, args[1]) else {
                    return self.void_expr(span);
                };
                let at = self.sema.files[self.file.0 as usize].ast.expr(args[1]).span;
                self.sema.check_va_arg_type(self.file, at, ty);
                (HirExprKind::VaArg(ap), ty)
            }
            _ => unreachable!(),
        };
        HirExpr { kind, ty, span }
    }

    fn check_atomic(&mut self, name: &str, args: &[ExprId], span: Span, env: &EvalEnv) -> HirExpr {
        let site = EvalSite {
            file: self.file,
            cid: self.cid,
            span,
        };
        let mut frame = super::eval::EvalFrame::new(env);
        let ty = self
            .sema
            .eval_type_expr(self.file, self.cid, env, args[0])
            .unwrap_or(TypeId::U64);
        let ptr = self.check_expr(args[1], None);
        let Some(dst) = self
            .sema
            .atomic_pointer(self.file, ptr.span, name, ty, ptr.ty)
        else {
            return self.void_expr(span);
        };
        // The 16-byte load is a compare-exchange. Even a failed exchange
        // may write, so a runtime pointer must permit writes.
        if name == "atomicLoad"
            && self.sema.size_of(ty) == 16
            && let TypeKind::Pointer(p) = self.sema.types.get(ptr.ty)
            && p.is_const
        {
            let volatile = p.is_volatile;
            self.sema
                .atomic_orders(site, &mut frame, Atomic::Load, args, true);
            if !volatile
                && !self.has_effects(args[1])
                && let Some(v) = self.try_eval_comptime(args[1], None)
                && self.sema.coercion_ok(v.ty, dst, true)
                && match &v.val {
                    ComptimeVal::Ptr(ComptimePtr::Slot { slot, .. }) => {
                        self.sema.heap.is_const(*slot)
                    }
                    ComptimeVal::Ptr(ComptimePtr::Const { .. }) => true,
                    _ => false,
                }
                && let Some(value) = self.sema.read_comptime_ptr(&v.val, ty)
                && !value.holds_runtime()
            {
                return self.comptime_to_hir(TypedComptime::new(ty, value), None, span);
            }
            self.sema.err(
                self.file,
                ptr.span,
                "a runtime 16-byte atomic load requires a writable pointer",
            );
            return self.void_expr(span);
        }
        let ptr = Box::new(self.coerce_hir(ptr, dst));
        let Some(op) = self.sema.atomic_op(site, &mut frame, name, args, ty, true) else {
            return self.void_expr(span);
        };
        let mut operand = |i: usize| {
            let v = self.check_expr(args[i], Some(ty));
            Box::new(self.coerce_value(args[i], v, ty))
        };
        let (kind, ty) = match op {
            Atomic::Load => (HirExprKind::AtomicLoad { ptr }, ty),
            Atomic::Store => (
                HirExprKind::AtomicStore {
                    ptr,
                    val: operand(2),
                },
                TypeId::VOID,
            ),
            Atomic::Rmw(op) => (
                HirExprKind::AtomicRmw {
                    op,
                    ptr,
                    val: operand(3),
                },
                ty,
            ),
            Atomic::Cmpxchg => (
                HirExprKind::Cmpxchg {
                    ptr,
                    expected: operand(2),
                    desired: operand(3),
                },
                self.sema.types.intern_optional(ty),
            ),
        };
        self.sema.atomic_orders(site, &mut frame, op, args, true);
        HirExpr { kind, ty, span }
    }

    /// The vector, overflow-arithmetic and atomic builtins, and those that map
    /// to a [`HirBuiltinOp`].
    fn check_operation_builtin(
        &mut self,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
        span: Span,
        env: &EvalEnv,
    ) -> HirExpr {
        match name {
            "splat" => {
                let Some(dst) = self.sema.cast_dest(name, target_ty) else {
                    self.sema
                        .err(self.file, span, "@splat must have a known result type");
                    return self.void_expr(span);
                };
                let elem_ty = match self.sema.types.get(dst).clone() {
                    TypeKind::Array(a) => a.child,
                    TypeKind::Vector(v) => v.child,
                    _ => {
                        let name = self.sema.types.type_name(dst);
                        let msg = format!("expected array or vector type, found `{name}`");
                        self.sema.err(self.file, span, msg);
                        return self.void_expr(span);
                    }
                };
                let val = self.check_expr(args[0], Some(elem_ty));
                let val = self.coerce_value(args[0], val, elem_ty);
                return HirExpr {
                    kind: HirExprKind::Splat {
                        elem: Box::new(val),
                        sentinel: self.array_sentinel(dst, span),
                    },
                    ty: dst,
                    span,
                };
            }
            "shuffle" => {
                let elem_ty = self
                    .sema
                    .eval_type_expr(self.file, self.cid, env, args[0])
                    .unwrap_or(TypeId::F32);
                let a = self.check_expr(args[1], None);
                let b = self.check_expr(args[2], Some(a.ty));
                let (a, b) = (
                    self.vector_operand(a, elem_ty),
                    self.vector_operand(b, elem_ty),
                );
                let mask_cv = self
                    .sema
                    .eval_comptime_expr(self.file, self.cid, env, args[3], None);
                let mask: Vec<i32> = mask_cv
                    .and_then(|c| self.sema.extract_val_list(&c.val))
                    .unwrap_or_default()
                    .into_iter()
                    .map(|v| v.as_int().unwrap_or(0) as i32)
                    .collect();
                let rty = self.sema.types.intern_vector(mask.len() as u32, elem_ty);
                return HirExpr {
                    kind: HirExprKind::Shuffle {
                        a: Box::new(a),
                        b: Box::new(b),
                        mask,
                    },
                    ty: rty,
                    span,
                };
            }
            "select" => {
                let elem_ty = self
                    .sema
                    .eval_type_expr(self.file, self.cid, env, args[0])
                    .unwrap_or(TypeId::F32);
                let pred = self.check_expr(args[1], None);
                let pred = if matches!(self.sema.types.get(pred.ty), TypeKind::Array(_)) {
                    self.vector_operand(pred, TypeId::BOOL)
                } else {
                    pred
                };
                let a = self.check_expr(args[2], None);
                let b = self.check_expr(args[3], Some(a.ty));
                let vlen = match self.sema.types.get(pred.ty) {
                    TypeKind::Vector(v) => v.len,
                    _ => 4,
                };
                let rty = self.sema.types.intern_vector(vlen, elem_ty);
                return HirExpr {
                    kind: HirExprKind::Select {
                        pred: Box::new(pred),
                        a: Box::new(self.coerce_value(args[2], a, rty)),
                        b: Box::new(self.coerce_value(args[3], b, rty)),
                    },
                    ty: rty,
                    span,
                };
            }
            "reduce" => {
                let op_cv = self.option_operand(args[0], options::REDUCE_OP);
                let op_span = self.expr_span(args[0]);
                let op = op_cv.and_then(|cv| self.sema.reduce_op(self.file, op_span, &cv));
                let Some(op) = op else {
                    return self.void_expr(span);
                };
                let v = self.check_expr(args[1], None);
                let elem_ty = match self.sema.types.get(v.ty) {
                    TypeKind::Vector(vi) => vi.child,
                    _ => v.ty,
                };
                return HirExpr {
                    kind: HirExprKind::Reduce {
                        op,
                        val: Box::new(v),
                    },
                    ty: elem_ty,
                    span,
                };
            }
            "addWithOverflow" | "subWithOverflow" | "mulWithOverflow" | "shlWithOverflow" => {
                // The operands resolve as peers, but the amount of
                // `@shlWithOverflow` is a `Log2Int` of the operand.
                let a = self.check_expr(args[0], None);
                let shl = name == "shlWithOverflow";
                let amount_ty = shl.then(|| self.sema.types.log2_int_type(a.ty)).flatten();
                let b = self.check_expr(args[1], amount_ty);
                let lty = match shl {
                    true => a.ty,
                    false => {
                        let (a_at, b_at) = (self.expr_span(args[0]), self.expr_span(args[1]));
                        self.peer(span, (a.ty, Some(a_at)), (b.ty, Some(b_at)))
                    }
                };
                if !self.sema.check_overflow_type(self.file, span, lty) {
                    return self.void_expr(span);
                }
                let b_ty = match shl {
                    true => self.sema.types.log2_int_type(lty).unwrap_or(lty),
                    false => lty,
                };
                let a = self.coerce_value(args[0], a, lty);
                let b = self.coerce_value(args[1], b, b_ty);
                let op = match name {
                    "addWithOverflow" => HirOverflowOp::Add,
                    "subWithOverflow" => HirOverflowOp::Sub,
                    "mulWithOverflow" => HirOverflowOp::Mul,
                    _ => HirOverflowOp::Shl,
                };
                // The overflow bits of vector operands are a vector of `u1`.
                let ov_ty = match self.sema.types.get(lty).clone() {
                    TypeKind::Vector(v) => self.sema.types.intern_vector(v.len, TypeId::U1),
                    _ => TypeId::U1,
                };
                let tuple_ty = self.sema.intern_tuple(vec![
                    StructFieldInfo {
                        name: String::from("0"),
                        ty: lty,
                        is_comptime: false,
                        offset: 0,
                        bit_offset: 0,
                        bit_width: 0,
                        align: 0,
                        default_expr: None,
                        comptime_val_idx: None,
                    },
                    StructFieldInfo {
                        name: String::from("1"),
                        ty: ov_ty,
                        is_comptime: false,
                        offset: 0,
                        bit_offset: 0,
                        bit_width: 0,
                        align: 0,
                        default_expr: None,
                        comptime_val_idx: None,
                    },
                ]);
                return HirExpr {
                    kind: HirExprKind::OverflowOp {
                        op,
                        lhs: Box::new(a),
                        rhs: Box::new(b),
                    },
                    ty: tuple_ty,
                    span,
                };
            }
            "cVaStart" | "cVaArg" | "cVaCopy" | "cVaEnd" => {
                return self.check_va_builtin(name, args, span, env);
            }
            "atomicLoad" | "atomicStore" | "atomicRmw" | "cmpxchgStrong" | "cmpxchgWeak" => {
                return self.check_atomic(name, args, span, env);
            }
            _ => {}
        }

        // Standard runtime builtins mapped to `HirBuiltinOp`:
        let (bop, ret_ty, hargs) = match name {
            "sqrt" | "sin" | "cos" | "tan" | "exp" | "exp2" | "log" | "log2" | "log10"
            | "floor" | "ceil" | "trunc" | "round" | "abs" => {
                return self.check_unary_math(name, args[0], target_ty, span);
            }
            "min" | "max" => {
                let hargs: Vec<HirExpr> =
                    args.iter().map(|&ae| self.check_expr(ae, None)).collect();
                // A comptime-known operand, scalar or vector, bounds the result.
                let mut ops: Vec<(TypeId, Option<ComptimeVal>)> = Vec::with_capacity(args.len());
                for (&ae, h) in args.iter().zip(&hargs) {
                    let known = match h.kind {
                        HirExprKind::Int(_) | HirExprKind::WideInt(_) => literal_val(&h.kind),
                        _ => self.try_eval_comptime(ae, None).map(|c| c.val),
                    };
                    ops.push((h.ty, known));
                }
                let known: Option<Vec<_>> = (ops.iter().zip(args))
                    .map(|((t, v), &a)| {
                        Some((TypedComptime::new(*t, v.clone()?), self.expr_span(a)))
                    })
                    .collect();
                if let Some(vals) = known {
                    let reports = self.sema.reports;
                    match self
                        .sema
                        .comptime_min_max(self.file, span, &vals, name == "max")
                    {
                        Some(cv) => return self.comptime_to_hir(cv, None, span),
                        None if self.sema.reports != reports => return self.void_expr(span),
                        None => {}
                    }
                }
                let refs: Vec<_> = ops.iter().map(|(t, v)| (*t, v.as_ref())).collect();
                let op = if name == "min" {
                    HirBuiltinOp::Min
                } else {
                    HirBuiltinOp::Max
                };
                if let Some((rty, oty)) = self.sema.min_max_types(&refs, name == "max")
                    && rty != TypeId::COMPTIME_INT
                {
                    let hargs = hargs
                        .into_iter()
                        .zip(args)
                        .map(|(h, &a)| self.coerce_value(a, h, oty))
                        .collect();
                    let res = HirExpr {
                        kind: HirExprKind::Builtin { op, args: hargs },
                        ty: oty,
                        span,
                    };
                    if rty == oty {
                        return res;
                    }
                    return HirExpr {
                        kind: HirExprKind::Cast {
                            kind: HirCastKind::IntToInt,
                            operand: Box::new(res),
                        },
                        ty: rty,
                        span,
                    };
                }
                let peers: Vec<Peer> = (hargs.iter().zip(args))
                    .map(|(h, &a)| (h.ty, Some(self.expr_span(a))))
                    .collect();
                let pty = self.sema.peer_types_at(self.file, span, &peers);
                let hargs: Vec<HirExpr> = hargs
                    .into_iter()
                    .zip(args)
                    .map(|(h, &a)| self.coerce_value(a, h, pty))
                    .collect();
                (op, pty, hargs)
            }
            "mulAdd" => {
                let ty = self
                    .sema
                    .eval_type_expr(self.file, self.cid, env, args[0])
                    .unwrap_or(TypeId::F32);
                let a0 = self.check_expr(args[1], Some(ty));
                let a = self.coerce_value(args[1], a0, ty);
                let b0 = self.check_expr(args[2], Some(ty));
                let b = self.coerce_value(args[2], b0, ty);
                let c0 = self.check_expr(args[3], Some(ty));
                let c = self.coerce_value(args[3], c0, ty);
                (HirBuiltinOp::MulAdd, ty, vec![a, b, c])
            }
            "clz" | "ctz" | "popCount" => {
                let a = self.check_expr(args[0], None);
                let aty = a.ty;
                if !(self.sema).check_int_or_vector(self.file, self.expr_span(args[0]), aty) {
                    return self.void_expr(span);
                }
                let (elem, len) = match self.sema.types.get(aty) {
                    TypeKind::Vector(v) => (v.child, Some(v.len)),
                    _ => (aty, None),
                };
                let bits = self.sema.bit_size_of(elem).clamp(1, 128) as u16;
                let log_bits = (16 - bits.leading_zeros()).max(1) as u16;
                let rty = self.sema.types.intern_int(false, log_bits);
                let rty = len.map_or(rty, |n| self.sema.types.intern_vector(n, rty));
                let op = match name {
                    "clz" => HirBuiltinOp::Clz,
                    "ctz" => HirBuiltinOp::Ctz,
                    _ => HirBuiltinOp::PopCount,
                };
                (op, rty, vec![a])
            }
            "bitReverse" | "byteSwap" => {
                let a = self.check_expr(args[0], None);
                let aty = a.ty;
                if !(self.sema).check_int_or_vector(self.file, self.expr_span(args[0]), aty) {
                    return self.void_expr(span);
                }
                let op = if name == "bitReverse" {
                    HirBuiltinOp::BitReverse
                } else {
                    HirBuiltinOp::ByteSwap
                };
                (op, aty, vec![a])
            }
            "divExact" | "divFloor" | "divCeil" | "divTrunc" | "mod" | "rem" => {
                // Zig gives the operands no result type: they resolve as peers.
                let a = self.check_expr(args[0], None);
                let b = self.check_expr(args[1], None);
                if let Some(h) = self.fold_binary_builtin(name, &a, &b, span) {
                    return h;
                }
                let a = self.known_int_operand(a, args[0], b.ty);
                let b = self.known_int_operand(b, args[1], a.ty);
                let (a_at, b_at) = (self.expr_span(args[0]), self.expr_span(args[1]));
                let pty = self.peer(span, (a.ty, Some(a_at)), (b.ty, Some(b_at)));
                let a = self.coerce_value(args[0], a, pty);
                let b = self.coerce_value(args[1], b, pty);
                let op = match name {
                    "divExact" => HirBuiltinOp::DivExact,
                    "divFloor" => HirBuiltinOp::DivFloor,
                    "divCeil" => HirBuiltinOp::DivCeil,
                    "divTrunc" => HirBuiltinOp::DivTrunc,
                    "mod" => HirBuiltinOp::Mod,
                    _ => HirBuiltinOp::Rem,
                };
                (op, pty, vec![a, b])
            }
            "shlExact" | "shrExact" => {
                // The operand has no result type, the amount its `Log2Int`.
                let a = self.check_expr(args[0], None);
                let amount_ty = self.sema.types.log2_int_type(a.ty);
                let b = self.check_expr(args[1], amount_ty);
                if let Some(h) = self.fold_binary_builtin(name, &a, &b, span) {
                    return h;
                }
                if a.ty == TypeId::COMPTIME_INT {
                    let msg = "LHS of shift must be a fixed-width integer type, or RHS must be comptime-known";
                    self.sema.err(self.file, span, msg);
                    return self.void_expr(span);
                }
                let aty = a.ty;
                let b = match amount_ty {
                    Some(t) => self.coerce_value(args[1], b, t),
                    None => b,
                };
                let op = if name == "shlExact" {
                    HirBuiltinOp::ShlExact
                } else {
                    HirBuiltinOp::ShrExact
                };
                (op, aty, vec![a, b])
            }
            "memcpy" | "memmove" | "memset" if self.comptime_var_dest(args[0]).is_some() => {
                // A store into a `comptime var` happens at comptime.
                let dst = self
                    .comptime_var_dest(args[0])
                    .unwrap_or_else(|| unreachable!());
                let elem_ty = self.sema.types.memory_elem(dst.ty);
                let src_target = if name == "memset" { elem_ty } else { None };
                if let Some(src) = self.eval_comptime_checked(args[1], src_target, span) {
                    if name == "memset" {
                        self.sema.exec_comptime_memset(&dst, &src);
                    } else {
                        self.sema.exec_comptime_memcpy(&dst, &src);
                    }
                }
                return self.void_expr(span);
            }
            "memcpy" | "memmove" => {
                let dst = self.check_expr(args[0], None);
                let src = self.check_expr(args[1], None);
                let op = if name == "memcpy" {
                    HirBuiltinOp::Memcpy
                } else {
                    HirBuiltinOp::Memmove
                };
                (op, TypeId::VOID, vec![dst, src])
            }
            "memset" => {
                let dst = self.check_expr(args[0], None);
                if matches!(self.sema.types.get(dst.ty), TypeKind::Pointer(p) if p.is_const) {
                    self.sema
                        .err(self.file, dst.span, "cannot memset constant pointer");
                    return self.void_expr(span);
                }
                let elem_ty = self.sema.types.memory_elem(dst.ty).unwrap_or(TypeId::U8);
                let v0 = self.check_expr(args[1], Some(elem_ty));
                let val = self.coerce_value(args[1], v0, elem_ty);
                (HirBuiltinOp::Memset, TypeId::VOID, vec![dst, val])
            }
            "panic" => {
                self.naked_runtime("@panic", span);
                let str_ty = self.sema.types.intern_slice(TypeId::U8, true, None);
                let m0 = self.check_expr(args[0], Some(str_ty));
                let msg = self.coerce_hir(m0, str_ty);
                self.sema.panic_namespace();
                if let Some(&callee) = self.sema.panic_handlers.fns.get(&PanicFn::Call) {
                    let ty = self.sema.types.intern_optional(TypeId::USIZE);
                    let null = HirExpr {
                        kind: HirExprKind::Null,
                        ty,
                        span,
                    };
                    let args = vec![msg, null];
                    return HirExpr {
                        kind: HirExprKind::Call {
                            must_tail: false,
                            callee,
                            args,
                            at: span.start,
                        },
                        ty: TypeId::NORETURN,
                        span,
                    };
                }
                (HirBuiltinOp::Panic, TypeId::NORETURN, vec![msg])
            }
            "trap" | "breakpoint" => (HirBuiltinOp::Trap, TypeId::NORETURN, Vec::new()),
            "returnAddress" => (HirBuiltinOp::ReturnAddress, TypeId::USIZE, Vec::new()),
            "frameAddress" => (HirBuiltinOp::FrameAddress, TypeId::USIZE, Vec::new()),
            // A name of a comptime-known operand is a string literal.
            "errorName" | "tagName"
                if let Some(cv) = self.fold_comptime_builtin(name, args, span) =>
            {
                return self.comptime_to_hir(cv, None, span);
            }
            "errorName" => {
                let err = self.check_expr(args[0], None);
                let str_ty = (self.sema.types).intern_slice(TypeId::U8, true, Some(Sentinel::ZERO));
                (HirBuiltinOp::ErrorName, str_ty, vec![err])
            }
            "tagName" => {
                let val = self.check_expr(args[0], None);
                let str_ty = (self.sema.types).intern_slice(TypeId::U8, true, Some(Sentinel::ZERO));
                (HirBuiltinOp::TagName, str_ty, vec![val])
            }
            "fence" => (HirBuiltinOp::Fence, TypeId::VOID, Vec::new()),
            _ => {
                self.sema
                    .err(self.file, span, format!("unsupported builtin `@{name}`"));
                return self.void_expr(span);
            }
        };

        HirExpr {
            kind: HirExprKind::Builtin {
                op: bop,
                args: hargs,
            },
            ty: ret_ty,
            span,
        }
    }

    /// The part of a comptime field a store selects, stopping at a pointer.
    fn comptime_field_part(
        &mut self,
        lhs: ExprId,
        at: Span,
        field: TypedComptime,
    ) -> Option<TypedComptime> {
        let expr = self.sema.files[self.file.0 as usize].ast.expr(lhs).clone();
        if expr.span == at {
            return Some(field);
        }
        match expr.kind {
            ExprKind::Index { base, index } => {
                let value = self.comptime_field_part(base, at, field)?;
                if !matches!(
                    self.sema.types.get(value.ty),
                    TypeKind::Array(_) | TypeKind::Vector(_)
                ) {
                    return None;
                }
                let i = self
                    .eval_comptime_checked(index, Some(TypeId::USIZE), expr.span)?
                    .as_usize()?;
                match self
                    .sema
                    .eval_comptime_index(self.file, expr.span, value, i)
                {
                    super::eval::EvalFlow::Value(v) => Some(v),
                    _ => None,
                }
            }
            ExprKind::Field { base, name, .. } => {
                let value = self.comptime_field_part(base, at, field)?;
                if !matches!(
                    self.sema.types.get(value.ty),
                    TypeKind::Struct(_) | TypeKind::Union(_)
                ) {
                    return None;
                }
                self.sema
                    .eval_comptime_field_access(self.file, self.cid, value, &name, expr.span)
            }
            _ => None,
        }
    }

    /// A store to a comptime field whose value is `field`: Zig checks it at
    /// comptime (`storeComptimePtr`), and the value stored must equal it.
    fn store_comptime_field(
        &mut self,
        op: AssignOp,
        rhs: ExprId,
        field: TypedComptime,
        span: Span,
    ) {
        let target = match op.binary() {
            None => Some(field.ty),
            Some(_) => self.sema.compound_operand_type(op, field.ty),
        };
        let Some(v) = self.eval_comptime_checked(rhs, target, span) else {
            return;
        };
        let (file, cur) = (self.file, field.val.clone());
        let stored = self
            .sema
            .apply_comptime_compound_op(file, span, op, field.ty, cur, v);
        if stored.is_some_and(|s| s.to_key() != field.val.to_key()) {
            let msg =
                "value stored in comptime field does not match the default value of the field";
            self.sema.err(self.file, span, msg);
        }
    }

    /// Reports an assignment to `place`, checked from `lhs`, that is not a variable.
    fn check_assignable(&mut self, lhs: ExprId, place: &HirExpr, span: Span) {
        self.check_vector_lane_place(place);
        // A place with one possible value is checked as its value, so its
        // constness is its root's.
        self.sema.ensure_type_laid_out(place.ty);
        let is_const = match one_possible_value(&self.sema.types, place.ty) {
            Some(_) => self.root_is_const(lhs),
            None => self.place_is_const(place),
        };
        if is_const {
            self.sema.err(self.file, span, "cannot assign to constant");
        }
    }

    /// Reports a lane of a vector used as a place at an index that is not
    /// comptime-known: Zig's `elemPtrVector` addresses only a known lane.
    fn check_vector_lane_place(&mut self, place: &HirExpr) {
        if let HirExprKind::Index { base, index } = &place.kind {
            self.check_lane_index(base.ty, index);
        }
    }

    fn check_lane_index(&mut self, base_ty: TypeId, index: &HirExpr) {
        if matches!(self.sema.types.get(base_ty), TypeKind::Vector(_))
            && !matches!(index.kind, HirExprKind::Int(_))
        {
            self.sema
                .err(self.file, index.span, "vector index not comptime known");
        }
    }

    /// Whether the local that `lhs` projects fields, elements or payloads
    /// of is a constant, or the pointer it reaches them through is.
    fn root_is_const(&self, mut lhs: ExprId) -> bool {
        let mut projected = false;
        loop {
            match &self.sema.files[self.file.0 as usize].ast.expr(lhs).kind {
                ExprKind::Field { base, .. }
                | ExprKind::Index { base, .. }
                | ExprKind::UnwrapOptional(base) => (lhs, projected) = (*base, true),
                ExprKind::Ident(n) => {
                    return match self.lookup_local(n) {
                        Some(LocalEntry::Runtime { id, ty, .. }) => match self.sema.types.get(ty) {
                            TypeKind::Pointer(p) if projected => p.is_const,
                            _ => !self.locals[id.0 as usize].is_var,
                        },
                        Some(LocalEntry::Comptime(_)) => true,
                        _ => false,
                    };
                }
                _ => return false,
            }
        }
    }

    /// Whether `place` is a constant: a local not declared `var`, a `const`
    /// global, memory reached through a `*const` pointer, or a comptime-known value.
    fn place_is_const(&self, e: &HirExpr) -> bool {
        match &e.kind {
            HirExprKind::Int(_)
            | HirExprKind::WideInt(_)
            | HirExprKind::Bool(_)
            | HirExprKind::Float(_)
            | HirExprKind::Null
            | HirExprKind::ErrorCode(_)
            | HirExprKind::EnumLiteral(_)
            | HirExprKind::ConstData { .. }
            | HirExprKind::ConstAggregate { .. } => true,
            _ => self.place_attrs(e).is_const,
        }
    }

    /// The tuple type `src` and the element type of `dst`, an array or vector
    /// of as many elements as `src` has fields.
    fn tuple_to_array(&self, src: TypeId, dst: TypeId) -> Option<(StructInfo, TypeId, bool)> {
        let TypeKind::Struct(s) = self.sema.types.get(src) else {
            return None;
        };
        let (len, elem, vector) = match self.sema.types.get(dst) {
            TypeKind::Array(a) => (a.len, a.child, false),
            TypeKind::Vector(v) => (u64::from(v.len), v.child, true),
            _ => return None,
        };
        (s.is_tuple && len == s.fields.len() as u64).then(|| (s.clone(), elem, vector))
    }

    /// The array `expr` as the array type `dst_ty` of `len` elements of
    /// `child`, each element coerced.
    fn coerce_array_elems(
        &mut self,
        expr: HirExpr,
        dst_ty: TypeId,
        len: u64,
        child: TypeId,
    ) -> HirExpr {
        let (span, src_ty) = (expr.span, expr.ty);
        let tmp = self.alloc_local(String::from("__array"), src_ty, false, None, span);
        let init = HirStmt::InitLocal {
            local: tmp,
            value: Some(expr),
            span,
        };
        let mut elems = Vec::with_capacity(len as usize);
        for i in 0..len {
            let base = HirExpr {
                kind: HirExprKind::Local(tmp),
                ty: src_ty,
                span,
            };
            let e = self.extract_destructure_elem(base, src_ty, i as usize, span);
            elems.push(self.coerce_hir(e, child));
        }
        let result = self.array_init(elems, dst_ty, span);
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![init],
                result: Some(Box::new(result)),
                ty: dst_ty,
                span,
            }),
            ty: dst_ty,
            span,
        }
    }

    /// A pointer to a tuple coerced to a slice, as Zig's
    /// `coerceTupleToSlicePtrs`: the tuple loaded, coerced to an array and
    /// referenced. A tuple of `comptime` fields is a constant array; another
    /// is copied to a temporary. `None` for any other pointer coercion.
    fn coerce_tuple_ptr(
        &mut self,
        expr: HirExpr,
        (sp, dp): (&PtrTypeInfo, &PtrTypeInfo),
        dst_ty: TypeId,
    ) -> Option<HirExpr> {
        let span = expr.span;
        let TypeKind::Struct(st) = self.sema.types.get(sp.child).clone() else {
            return None;
        };
        let n = st.fields.len() as u64;
        if !(st.is_tuple && sp.size == PtrSize::One && dp.size == PtrSize::Slice) {
            return None;
        }
        let arr = (self.sema.types).intern_array(n, dp.child, dp.sentinel);
        if !dp.is_const && n > 0 {
            let name = self.sema.types.type_name(dst_ty);
            let msg = format!("cannot cast pointer to tuple to `{name}`");
            let note = (
                span,
                String::from("pointers to tuples can only coerce to constant pointers"),
            );
            self.sema.err_with_notes(self.file, span, &msg, vec![note]);
            return Some(self.void_expr(span));
        }
        let aptr = self.sema.types.intern_one_ptr(arr, true);
        let known: Option<Vec<ComptimeVal>> = (st.fields.iter())
            .map(|f| {
                f.comptime_val_idx
                    .filter(|_| f.is_comptime)
                    .map(|ci| self.sema.comptime_defaults[ci].val.clone())
            })
            .collect();
        let ptr = match known {
            Some(vals) => {
                let tuple = TypedComptime::new(sp.child, ComptimeVal::Struct(vals));
                let a = self.sema.coerce_comptime(self.file, span, tuple, arr);
                let ptr = ComptimePtr::Const {
                    val: Box::new(a.val),
                    ty: arr,
                };
                let ptr = self.comptime_to_hir(
                    TypedComptime::new(aptr, ComptimeVal::Ptr(ptr)),
                    None,
                    span,
                );
                followed_by(expr, ptr, span)
            }
            None => {
                let loaded = HirExpr {
                    kind: HirExprKind::Deref(Box::new(expr)),
                    ty: sp.child,
                    span,
                };
                let value = self.coerce_hir(loaded, arr);
                let tmp = self.alloc_local(String::from("__tuple_array"), arr, false, None, span);
                let init = HirStmt::InitLocal {
                    local: tmp,
                    value: Some(value),
                    span,
                };
                let local = HirExpr {
                    kind: HirExprKind::Local(tmp),
                    ty: arr,
                    span,
                };
                let addr = HirExpr {
                    kind: HirExprKind::AddrOf(Box::new(local)),
                    ty: aptr,
                    span,
                };
                let block = HirBlock {
                    label: None,
                    stmts: vec![init],
                    result: Some(Box::new(addr)),
                    ty: aptr,
                    span,
                };
                HirExpr {
                    kind: HirExprKind::Block(block),
                    ty: aptr,
                    span,
                }
            }
        };
        Some(self.coerce_hir(ptr, dst_ty))
    }

    /// A tuple coerced to an array or vector of as many elements: each its
    /// field coerced to the element type, a `comptime` field's value taken
    /// from the tuple type, which gives it no storage.
    fn coerce_tuple_to_array(
        &mut self,
        expr: HirExpr,
        dst_ty: TypeId,
        (s, elem, vector): (StructInfo, TypeId, bool),
    ) -> HirExpr {
        let (span, src_ty) = (expr.span, expr.ty);
        let tmp = self.alloc_local(String::from("__tuple"), src_ty, false, None, span);
        let init = HirStmt::InitLocal {
            local: tmp,
            value: Some(expr),
            span,
        };
        let mut elems = Vec::with_capacity(s.fields.len());
        for (field_idx, f) in s.fields.iter().enumerate() {
            let v = match f.comptime_val_idx.filter(|_| f.is_comptime) {
                Some(ci) => {
                    let cv = self.sema.comptime_defaults[ci].clone();
                    self.comptime_to_hir(cv, Some(elem), span)
                }
                None => {
                    let base = HirExpr {
                        kind: HirExprKind::Local(tmp),
                        ty: src_ty,
                        span,
                    };
                    let base = Box::new(base);
                    let kind = HirExprKind::Field { base, field_idx };
                    HirExpr {
                        kind,
                        ty: f.ty,
                        span,
                    }
                }
            };
            elems.push(self.coerce_hir(v, elem));
        }
        let result = match vector {
            true => HirExpr {
                kind: HirExprKind::VectorInit(elems),
                ty: dst_ty,
                span,
            },
            false => self.array_init(elems, dst_ty, span),
        };
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts: vec![init],
                result: Some(Box::new(result)),
                ty: dst_ty,
                span,
            }),
            ty: dst_ty,
            span,
        }
    }

    /// Coerce a branch, handler or break result while its captures are still in scope.
    fn check_branch(&mut self, src: ExprId, value: HirExpr, result: Option<TypeId>) -> HirExpr {
        match self.result_type(result) {
            Some(t) => self.coerce_value(src, value, t),
            None => value,
        }
    }

    /// Coerce the payload of `catch` or `orelse` ahead of the handler.
    fn coerce_payload_result(&mut self, value: HirExpr, rl: &ResultLoc) -> HirExpr {
        match self.result_type(rl.ty()) {
            Some(t) => self.coerce_hir(value, t),
            None => value,
        }
    }

    fn coerce_value(&mut self, src: ExprId, value: HirExpr, dst: TypeId) -> HirExpr {
        self.coerce(Some(src), value, dst)
    }

    fn coerce_hir(&mut self, value: HirExpr, dst: TypeId) -> HirExpr {
        self.coerce(None, value, dst)
    }

    /// As Zig's `coerceExtra`, decide and lower each coercion at its use.
    /// The source expression, when present, can supply a comptime value
    /// which its lowered form no longer carries.
    fn coerce(&mut self, src: Option<ExprId>, mut value: HirExpr, dst: TypeId) -> HirExpr {
        if let Some(src) = src
            && self.sema.types.is_array_ptr(dst)
        {
            value = self.slice_array_pointer(src, value);
        }
        if value.ty == dst || value.ty == TypeId::NORETURN {
            return value;
        }
        self.sema.note_error_flow(value.ty, dst);
        if matches!(value.kind, HirExprKind::EnumLiteral(_)) {
            value = self.coerce_enum_literal(value, dst);
            if value.ty == dst {
                return value;
            }
        }
        if self.coerce_block_result(&mut value, dst) {
            return value;
        }
        let span = value.span;
        let notes = self.sema.ptr_coercion_notes(value.ty, dst);
        if !notes.is_empty() {
            let (d, s) = (
                self.sema.types.type_name(dst),
                self.sema.types.type_name(value.ty),
            );
            let msg = format!("expected type `{d}`, found `{s}`");
            let notes = notes.into_iter().map(|n| (span, n)).collect();
            self.sema.err_with_notes(self.file, span, &msg, notes);
            return value;
        }
        let (mut num_src, mut num_dst) = (value.ty, dst);
        let t = &self.sema.types;
        let wraps = |k: &TypeKind| matches!(k, TypeKind::ErrorUnion { .. } | TypeKind::Optional(_));
        while !wraps(t.get(value.ty)) {
            match t.get(num_dst) {
                TypeKind::ErrorUnion { payload, .. } => num_dst = *payload,
                TypeKind::Optional(child) => num_dst = *child,
                _ => break,
            }
        }
        let target = num_dst;
        // Arrays coerce by their elements' types; a vector coerces element
        // by element, as Zig's `coerceArrayLike`, which reports the elements.
        let elem = |k: &TypeKind| match k {
            TypeKind::Array(a) => Some((a.child, false)),
            TypeKind::Vector(v) => Some((v.child, true)),
            _ => None,
        };
        let mut elementwise = false;
        while let (Some((a, av)), Some((b, bv))) = (elem(t.get(num_src)), elem(t.get(num_dst))) {
            (num_src, num_dst) = (a, b);
            elementwise |= av || bv;
        }
        let enum_union = matches!(t.get(value.ty), TypeKind::Enum(_))
            && matches!(t.get(target), TypeKind::Union(_));
        // A widening is exact but for a signaling NaN, which Zig's round trip rejects.
        let widening =
            t.float_bits(value.ty).is_some() && t.float_bits(value.ty) < t.float_bits(target);
        let literal = matches!(
            value.kind,
            HirExprKind::Int(_)
                | HirExprKind::Float(_)
                | HirExprKind::WideInt(_)
                | HirExprKind::Undef
        );
        // A tuple with only comptime fields already holds each element
        // evaluated in its own result location. Re-evaluating its syntax
        // without that context would lose the types of declaration and
        // container literals.
        let tuple = matches!(t.get(value.ty), TypeKind::Struct(s)
            if s.is_tuple && s.fields.iter().any(|f| !f.is_comptime))
            && matches!(
                t.get(target),
                TypeKind::Struct(_) | TypeKind::Array(_) | TypeKind::Vector(_)
            );
        let accepted = self.sema.coercion_ok(value.ty, dst, literal);
        if accepted && !tuple {
            if widening
                && !literal
                && let Some(v) = self.const_value(&value)
            {
                let cv = TypedComptime::new(value.ty, v);
                self.sema.coerce_comptime(self.file, span, cv, target);
            }
            return self.lower_coercion(value, dst);
        }
        if self.sema.coercion_ok(value.ty, dst, true) {
            let known = self
                .const_value(&value)
                .map(|v| TypedComptime::new(value.ty, v))
                .or_else(|| self.known_value(&value))
                .or_else(|| self.try_eval_comptime(src?, None));
            if let Some(cv) = known {
                let c = match target == dst {
                    true => self.sema.coerce_comptime(self.file, span, cv, target),
                    false => self
                        .sema
                        .coerce_comptime_payload(self.file, span, cv, (target, dst)),
                };
                let v = self.fold_coercion(value, c);
                return if target == dst {
                    v
                } else {
                    self.coerce_hir(v, dst)
                };
            }
        }
        if accepted || enum_union {
            // enum_to_union reports the fields which require an operand.
            return self.lower_coercion(value, dst);
        }
        let (s, d) = if elementwise && self.sema.number_coercion(num_src, num_dst) == Some(false) {
            (num_src, num_dst)
        } else {
            (value.ty, dst)
        };
        self.sema.err_coercion(self.file, span, s, d);
        HirExpr {
            kind: HirExprKind::Undef,
            ty: dst,
            span,
        }
    }

    fn slice_array_pointer(&mut self, src: ExprId, value: HirExpr) -> HirExpr {
        if self.sema.types.is_slice(value.ty)
            && let Some(v) = self
                .known_value(&value)
                .or_else(|| self.try_eval_comptime(src, None))
            && let ComptimeVal::Slice { len, .. } = v.val
            && let Some(ty) = self.sema.types.slice_array_ptr(value.ty, len)
        {
            return HirExpr {
                span: value.span,
                kind: HirExprKind::SlicePtr(Box::new(value)),
                ty,
            };
        }
        value
    }

    /// Keep a known result that made the coercion possible, evaluating
    /// the original expression once for its effects.
    fn fold_coercion(&mut self, value: HirExpr, c: TypedComptime) -> HirExpr {
        let (span, ty) = (value.span, c.ty);
        let v = self.comptime_to_hir(c, None, span);
        if matches!(value.kind, HirExprKind::Local(_) | HirExprKind::Global(_)) {
            return v;
        }
        let block = HirBlock {
            label: None,
            stmts: vec![HirStmt::Expr(value)],
            result: Some(Box::new(v)),
            ty,
            span,
        };
        HirExpr {
            kind: HirExprKind::Block(block),
            ty,
            span,
        }
    }

    /// Coerces what `expr` yields to `dst_ty`, its result and the operands
    /// of the `break`s to it, when `expr` is a block yielding a comptime
    /// number, `null`, `undefined` or an enum literal; whether it was one.
    /// The block's statements stay.
    fn coerce_block_result(&mut self, expr: &mut HirExpr, dst_ty: TypeId) -> bool {
        let HirExprKind::Block(b) = &mut expr.kind else {
            return false;
        };
        let literal_ty = matches!(
            expr.ty,
            TypeId::COMPTIME_INT
                | TypeId::COMPTIME_FLOAT
                | TypeId::NULL
                | TypeId::UNDEFINED
                | TypeId::ENUM_LITERAL
        );
        if !literal_ty || (b.result.is_none() && b.label.is_none()) {
            return false;
        }
        if let Some(r) = b.result.take() {
            b.result = Some(Box::new(self.coerce_hir(*r, dst_ty)));
        }
        if let Some(lid) = b.label {
            self.coerce_breaks_in_stmts(&mut b.stmts, lid, dst_ty);
        }
        (b.ty, expr.ty) = (dst_ty, dst_ty);
        true
    }

    /// An enum literal under `tt`: a field of an enum, a void field of a
    /// union, a declaration of a container (a decl literal), or one of
    /// these wrapped in an optional or error union. Any other `tt` keeps it.
    /// The comptime-known value of `e`: a constant, or a `const` local
    /// initialized with one.
    fn const_value(&self, e: &HirExpr) -> Option<ComptimeVal> {
        match &e.kind {
            HirExprKind::Int(v) => Some(ComptimeVal::Int(*v)),
            HirExprKind::Float(v) => Some(ComptimeVal::Float(*v)),
            HirExprKind::Comptime(v) => Some(v.clone()),
            HirExprKind::Local(id) if !self.locals[id.0 as usize].is_var => {
                match self.lookup_local(&self.locals[id.0 as usize].name)? {
                    LocalEntry::Runtime {
                        id: bound,
                        comptime_val: Some(cv),
                        ..
                    } if bound == *id && !matches!(cv.val, ComptimeVal::RuntimeValue) => {
                        Some(cv.val)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The enum value `expr` as the union `dst_ty`, by [`Sema::enum_to_union`].
    fn coerce_enum_to_union(&mut self, expr: HirExpr, dst_ty: TypeId) -> HirExpr {
        let span = expr.span;
        let val = self.const_value(&expr);
        let kind = match (self.sema).enum_to_union(self.file, span, (expr.ty, val.as_ref()), dst_ty)
        {
            EnumToUnion::Field(field_idx) => HirExprKind::UnionInit {
                field_idx,
                payload: None,
            },
            EnumToUnion::Runtime => HirExprKind::Cast {
                kind: HirCastKind::BitCast,
                operand: Box::new(expr),
            },
            EnumToUnion::Invalid => HirExprKind::Undef,
        };
        HirExpr {
            kind,
            ty: dst_ty,
            span,
        }
    }

    fn coerce_enum_literal(&mut self, lit: HirExpr, tt: TypeId) -> HirExpr {
        let (HirExprKind::EnumLiteral(name), span) = (&lit.kind, lit.span) else {
            return lit;
        };
        let name = name.clone();
        let scope = self.sema.types.decl_literal_scope(tt);
        if let Some(tcid) = self.sema.types.container_id_of(scope) {
            self.sema.ensure_container_fields(tcid);
            if let Some(binding) = self.sema.resolve_container_decl(tcid, &name) {
                return self.binding_to_hir(binding, Some(tt), span);
            }
        }
        let (kind, wrap) = match self.sema.types.get(tt).clone() {
            TypeKind::Enum(e) => match e.fields.iter().find(|f| f.name == name) {
                Some(f) => {
                    let cv = TypedComptime::new(tt, f.value().clone());
                    return self.comptime_to_hir(cv, None, span);
                }
                None => ("enum", None),
            },
            TypeKind::Union(u) => {
                match u.tag_ty.filter(|_| u.fields.iter().any(|f| f.name == name)) {
                    Some(tag_ty) => {
                        let lit = HirExpr {
                            kind: lit.kind,
                            ty: tag_ty,
                            span,
                        };
                        let lit = self.coerce_enum_literal(lit, tag_ty);
                        return self.coerce_enum_to_union(lit, tt);
                    }
                    None => ("union", None),
                }
            }
            TypeKind::Struct(_) => ("struct", None),
            TypeKind::Optional(inner) => ("", Some((inner, true))),
            TypeKind::ErrorUnion { payload, .. } => ("", Some((payload, false))),
            _ => return lit,
        };
        if let Some((inner, optional)) = wrap {
            let inner = Box::new(self.coerce_enum_literal(lit, inner));
            let kind = match optional {
                true => HirExprKind::OptionalWrap(inner),
                false => HirExprKind::ErrorUnionOk(inner),
            };
            return HirExpr { kind, ty: tt, span };
        }
        let tn = self.sema.types.type_name(tt);
        let msg = format!("{kind} `{tn}` has no member named `{name}`");
        let note = (tt, None, format!("{kind} declared here"));
        (self.sema).err_with_decl_notes(self.file, span, &msg, [note]);
        HirExpr {
            kind: HirExprKind::Undef,
            ty: tt,
            span,
        }
    }

    /// `expr` coerced to `payload`, the payload of the optional or error
    /// union `dst_ty`. A failure is a mismatch with `dst_ty`, as Zig's
    /// `coerceExtra` tries the payload without reporting; the pointer notes
    /// of one `coerce_hir` reported for `dst_ty` already.
    fn coerce_payload(&mut self, expr: HirExpr, payload: TypeId, dst_ty: TypeId) -> HirExpr {
        let (src_ty, span) = (expr.ty, expr.span);
        let cp = self.sema.checkpoint();
        let c = self.coerce_hir(expr, payload);
        if self.sema.reported_since(cp) {
            self.sema.rollback(cp);
            if self.sema.ptr_coercion_notes(src_ty, dst_ty).is_empty() {
                self.sema.err_coercion(self.file, span, src_ty, dst_ty);
            }
        }
        c
    }

    /// Lower an admitted coercion. Elements and payloads are themselves
    /// coerced, with their own result locations.
    fn lower_coercion(&mut self, expr: HirExpr, dst_ty: TypeId) -> HirExpr {
        let span = expr.span;
        if expr.ty == TypeId::UNDEFINED {
            return HirExpr {
                kind: HirExprKind::Undef,
                ty: dst_ty,
                span,
            };
        }
        if matches!(expr.kind, HirExprKind::Undef) && !self.sema.wraps_payload(expr.ty, dst_ty) {
            return HirExpr {
                kind: HirExprKind::Undef,
                ty: dst_ty,
                span,
            };
        }

        // Keep the operand's load width when an integer becomes a C pointer.
        if self.sema.types.is_c_ptr(dst_ty)
            && matches!(self.sema.types.get(expr.ty), TypeKind::Int { .. })
        {
            self.sema.ensure_pointee_layout(dst_ty);
            return HirExpr {
                kind: HirExprKind::Cast {
                    kind: HirCastKind::PtrFromInt,
                    operand: Box::new(expr),
                },
                ty: dst_ty,
                span,
            };
        }

        // `null` -> `?T`
        if expr.ty == TypeId::NULL && matches!(self.sema.types.get(dst_ty), TypeKind::Optional(_)) {
            return HirExpr {
                kind: HirExprKind::Null,
                ty: dst_ty,
                span,
            };
        }

        // `T` -> `?T`, `?T` -> `??T`; a C pointer's null is the optional's.
        if let TypeKind::Optional(inner) = self.sema.types.get(dst_ty).clone()
            && (!matches!(self.sema.types.get(expr.ty), TypeKind::Optional(_))
                || self.sema.optional_wraps_optional(dst_ty, expr.ty))
        {
            let c = match self.sema.types.get(expr.ty) {
                TypeKind::Pointer(p) if p.size == PtrSize::C => HirExpr {
                    kind: HirExprKind::Cast {
                        kind: HirCastKind::PtrToPtr,
                        operand: Box::new(expr),
                    },
                    ty: inner,
                    span,
                },
                _ => self.coerce_payload(expr, inner, dst_ty),
            };
            return HirExpr {
                kind: HirExprKind::OptionalWrap(Box::new(c)),
                ty: dst_ty,
                span,
            };
        }

        // `Error` -> `E!T` or `T` -> `E!T`
        if let TypeKind::ErrorUnion { payload, .. } = self.sema.types.get(dst_ty).clone() {
            if matches!(
                self.sema.types.get(expr.ty),
                TypeKind::ErrorSet(_) | TypeKind::AnyError
            ) {
                return HirExpr {
                    kind: HirExprKind::ErrorUnionErr(Box::new(expr)),
                    ty: dst_ty,
                    span,
                };
            }
            if !matches!(self.sema.types.get(expr.ty), TypeKind::ErrorUnion { .. }) {
                let c = self.coerce_payload(expr, payload, dst_ty);
                return HirExpr {
                    kind: HirExprKind::ErrorUnionOk(Box::new(c)),
                    ty: dst_ty,
                    span,
                };
            }
            // `E1!T1` to `E2!T2` keeps its bits when `T1` is `T2` in memory; an
            // error union the payload takes is the payload, as Zig's `T` to `E!T`.
            if let TypeKind::ErrorUnion { payload: sp, .. } = self.sema.types.get(expr.ty).clone()
                && !self.sema.in_memory(payload, sp, false)
                && self.sema.in_memory(payload, expr.ty, false)
            {
                let c = self.coerce_hir(expr, payload);
                return HirExpr {
                    kind: HirExprKind::ErrorUnionOk(Box::new(c)),
                    ty: dst_ty,
                    span,
                };
            }
            if !self.sema.in_memory(dst_ty, expr.ty, false) {
                self.sema.err_coercion(self.file, span, expr.ty, dst_ty);
            }
            return HirExpr {
                kind: expr.kind,
                ty: dst_ty,
                span,
            };
        }

        // Tagged union -> tag enum
        if let TypeKind::Union(u) = self.sema.types.get(expr.ty).clone()
            && u.tag_ty == Some(dst_ty)
        {
            return HirExpr {
                kind: HirExprKind::UnionTag(Box::new(expr)),
                ty: dst_ty,
                span,
            };
        }

        if matches!(self.sema.types.get(expr.ty), TypeKind::Enum(_))
            && matches!(self.sema.types.get(dst_ty), TypeKind::Union(_))
        {
            return self.coerce_enum_to_union(expr, dst_ty);
        }

        // `*[N]T` -> `[]T` or `[*]T` or `[*c]T`
        if let (TypeKind::Pointer(sp), TypeKind::Pointer(dp)) = (
            self.sema.types.get(expr.ty).clone(),
            self.sema.types.get(dst_ty).clone(),
        ) {
            if let Some(c) = self.coerce_tuple_ptr(expr.clone(), (&sp, &dp), dst_ty) {
                return c;
            }
            if sp.size == PtrSize::One
                && dp.size == PtrSize::Slice
                && let TypeKind::Array(a) = self.sema.types.get(sp.child).clone()
            {
                let mptr = self
                    .sema
                    .types
                    .intern_many_ptr(dp.child, dp.is_const, dp.sentinel);
                return HirExpr {
                    kind: HirExprKind::SliceInit {
                        ptr: Box::new(HirExpr {
                            kind: HirExprKind::Cast {
                                kind: HirCastKind::PtrToPtr,
                                operand: Box::new(expr),
                            },
                            ty: mptr,
                            span,
                        }),
                        len: Box::new(HirExpr {
                            kind: HirExprKind::Int(i128::from(a.len)),
                            ty: TypeId::USIZE,
                            span,
                        }),
                    },
                    ty: dst_ty,
                    span,
                };
            }
            // `[:s]T` -> `[*:s]T` and `[:0]T` -> `[*c]T`: the slice's pointer.
            let to_ptr = match dp.size {
                PtrSize::Many => sp.sentinel.is_some() && sp.sentinel == dp.sentinel,
                PtrSize::C => sp.sentinel == Some(Sentinel::ZERO),
                _ => false,
            };
            if sp.size == PtrSize::Slice && to_ptr {
                let many = PtrTypeInfo {
                    size: PtrSize::Many,
                    ..sp
                };
                let ptr = HirExpr {
                    kind: HirExprKind::SlicePtr(Box::new(expr)),
                    ty: self.sema.types.intern_ptr(many),
                    span,
                };
                return self.coerce_hir(ptr, dst_ty);
            }
            if sp.size == PtrSize::Slice && dp.size == PtrSize::Slice {
                // `[]T` -> `[]const T` or `[:0]T` -> `[]T`: identical layout
                return HirExpr {
                    kind: expr.kind,
                    ty: dst_ty,
                    span,
                };
            }
            if sp.size != PtrSize::Slice && dp.size != PtrSize::Slice {
                // The safe modes check a C pointer for null, as Zig's
                // `coerceCompatiblePtrs`.
                let kind = match sp.size == PtrSize::C && !dp.is_allowzero {
                    true => HirCastKind::PtrCast,
                    false => HirCastKind::PtrToPtr,
                };
                return HirExpr {
                    kind: HirExprKind::Cast {
                        kind,
                        operand: Box::new(expr),
                    },
                    ty: dst_ty,
                    span,
                };
            }
        }

        if let Some(shape) = self.tuple_to_array(expr.ty, dst_ty) {
            return self.coerce_tuple_to_array(expr, dst_ty, shape);
        }
        if let (TypeKind::Struct(src), TypeKind::Struct(dst)) = (
            self.sema.types.get(expr.ty).clone(),
            self.sema.types.get(dst_ty).clone(),
        ) && src.is_tuple
            && dst.is_tuple
        {
            return self.coerce_tuple_to_tuple(expr, &src, &dst, dst_ty);
        }

        // `[N]A` -> `[N]B` coerces each element, as Zig's `coerceArrayLike`.
        if let (TypeKind::Array(sa), TypeKind::Array(da)) = (
            self.sema.types.get(expr.ty).clone(),
            self.sema.types.get(dst_ty).clone(),
        ) {
            if sa.len != da.len || da.sentinel.is_some_and(|d| sa.sentinel != Some(d)) {
                self.sema.err_coercion(self.file, span, expr.ty, dst_ty);
            } else if sa.child != da.child {
                return self.coerce_array_elems(expr, dst_ty, sa.len, da.child);
            }
        }

        // `[N]A` <-> `@Vector(N, B)`, as Zig's `coerceArrayLike`: the lengths
        // match, and an element that is not `B` in memory is coerced.
        let array_like = |t: &TypeKind| match t {
            TypeKind::Array(a) => Some((a.len, a.child, false)),
            TypeKind::Vector(v) => Some((u64::from(v.len), v.child, true)),
            _ => None,
        };
        if let (Some((sl, sc, sv)), Some((dl, dc, dv))) = (
            array_like(self.sema.types.get(expr.ty)),
            array_like(self.sema.types.get(dst_ty)),
        ) && sv != dv
        {
            if sl != dl {
                self.sema.err_coercion(self.file, span, expr.ty, dst_ty);
            }
            let bitcast = |e: HirExpr, ty| HirExpr {
                kind: HirExprKind::Cast {
                    kind: HirCastKind::BitCast,
                    operand: Box::new(e),
                },
                ty,
                span,
            };
            // A vector has no lane for an array's trailing sentinel.
            if self.sema.in_memory(dc, sc, false)
                && !matches!(self.sema.types.get(expr.ty), TypeKind::Array(a) if a.sentinel.is_some())
            {
                return bitcast(expr, dst_ty);
            }
            let array = self.sema.types.intern_array(sl, dc, None);
            return match dv {
                true => {
                    let elems = self.coerce_array_elems(expr, array, sl, dc);
                    bitcast(elems, dst_ty)
                }
                false => {
                    let src = self.sema.types.intern_array(sl, sc, None);
                    self.coerce_array_elems(bitcast(expr, src), dst_ty, sl, dc)
                }
            };
        }

        // `@Vector(N, A)` -> `@Vector(N, B)`: each element widens, or an
        // integer converts to a float holding its precision.
        if let (TypeKind::Vector(sv), TypeKind::Vector(dv)) = (
            self.sema.types.get(expr.ty).clone(),
            self.sema.types.get(dst_ty).clone(),
        ) && sv.len == dv.len
        {
            let t = &self.sema.types;
            let kind = if t.is_int(sv.child) && t.is_int(dv.child) {
                Some(HirCastKind::IntToInt)
            } else if t.is_float(sv.child) && t.is_float(dv.child) {
                Some(HirCastKind::FloatToFloat)
            } else if t.is_int(sv.child) && t.is_float(dv.child) {
                Some(HirCastKind::IntToFloat)
            } else {
                None
            };
            if let Some(kind) = kind {
                return HirExpr {
                    kind: HirExprKind::Cast {
                        kind,
                        operand: Box::new(expr),
                    },
                    ty: dst_ty,
                    span,
                };
            }
        }

        // A numeric literal takes the same precision and range checks
        // as an operand evaluated wholly at comptime.
        let t = &self.sema.types;
        if (t.is_int(expr.ty) || t.is_float(expr.ty)) && (t.is_int(dst_ty) || t.is_float(dst_ty)) {
            let literal = match &expr.kind {
                HirExprKind::Int(i) => Some(ComptimeVal::Int(*i)),
                HirExprKind::WideInt(i) => Some(ComptimeVal::from_big(i.clone())),
                HirExprKind::Float(f) => Some(ComptimeVal::Float(*f)),
                _ => None,
            };
            if let Some(v) = literal {
                let cv = TypedComptime::new(expr.ty, v);
                let c = self.sema.coerce_comptime(self.file, span, cv, dst_ty);
                return self.comptime_to_hir(c, None, span);
            }
            let kind = if t.is_int(dst_ty) {
                HirCastKind::IntToInt
            } else if t.is_int(expr.ty) {
                HirCastKind::IntToFloat
            } else {
                HirCastKind::FloatToFloat
            };
            return HirExpr {
                kind: HirExprKind::Cast {
                    kind,
                    operand: Box::new(expr),
                },
                ty: dst_ty,
                span,
            };
        }
        if matches!(self.sema.types.get(expr.ty), TypeKind::ErrorSet(_))
            && dst_ty == TypeId::ANYERROR
        {
            return HirExpr {
                kind: expr.kind,
                ty: dst_ty,
                span,
            };
        }
        HirExpr { ty: dst_ty, ..expr }
    }
}

/// `stmts` in a block labeled `id` that yields `{}`.
fn labeled_void(stmts: Vec<HirStmt>, id: u32, span: Span) -> HirExpr {
    let void_block = HirBlock {
        label: Some(id),
        stmts,
        result: None,
        ty: TypeId::VOID,
        span,
    };
    HirExpr {
        kind: HirExprKind::Block(void_block),
        ty: TypeId::VOID,
        span,
    }
}

/// `e`, which yields `{}`, followed by `v`.
fn followed_by(e: HirExpr, v: HirExpr, span: Span) -> HirExpr {
    let ty = v.ty;
    let block = HirBlock {
        label: None,
        stmts: vec![HirStmt::Expr(e)],
        result: Some(Box::new(v)),
        ty,
        span,
    };
    HirExpr {
        kind: HirExprKind::Block(block),
        ty,
        span,
    }
}

/// The operand of the `break` to `label` that ends `stmts`, taken out.
fn sole_trailing_break(stmts: &mut Vec<HirStmt>, label: u32) -> Option<HirExpr> {
    match stmts.last() {
        Some(HirStmt::Expr(HirExpr {
            kind:
                HirExprKind::Break {
                    label: l,
                    value: Some(_),
                },
            ..
        })) if *l == label => {}
        _ => return None,
    }
    match stmts.pop() {
        Some(HirStmt::Expr(HirExpr {
            kind: HirExprKind::Break { value: Some(v), .. },
            ..
        })) => Some(*v),
        _ => None,
    }
}

/// The value of the `bool` condition `e` when analysis folded it: a literal,
/// or a block that evaluates operands for their effects and yields one.
fn known_bool(e: &HirExpr) -> Option<bool> {
    match &e.kind {
        HirExprKind::Bool(b) => Some(*b),
        HirExprKind::Unary {
            op: HirUnaryOp::Not,
            operand,
        } => Some(!known_bool(operand)?),
        HirExprKind::Block(b) if b.label.is_none() => known_bool(b.result.as_deref()?),
        _ => None,
    }
}

/// `value` after the effects of the folded condition `cond`.
fn after_effects(cond: HirExpr, value: HirExpr) -> HirExpr {
    if matches!(cond.kind, HirExprKind::Bool(_)) {
        return value;
    }
    let (ty, span) = (value.ty, value.span);
    let block = HirBlock {
        label: None,
        stmts: vec![HirStmt::Expr(cond)],
        result: Some(Box::new(value)),
        ty,
        span,
    };
    HirExpr {
        kind: HirExprKind::Block(block),
        ty,
        span,
    }
}

/// The value of the number or `bool` literal `kind`.
/// Whether `ty` is `comptime_int` or `comptime_float`.
fn comptime_number(ty: TypeId) -> bool {
    matches!(ty, TypeId::COMPTIME_INT | TypeId::COMPTIME_FLOAT)
}

/// The comptime number literal `e` yields after its control flow: `e`
/// itself, or the result of an unlabeled block that yields one.
fn constant_of(e: &HirExpr) -> Option<&HirExpr> {
    match &e.kind {
        HirExprKind::Comptime(_) => Some(e),
        _ if !comptime_number(e.ty) && e.ty != TypeId::TYPE => None,
        HirExprKind::Int(_) | HirExprKind::WideInt(_) | HirExprKind::Float(_) => Some(e),
        HirExprKind::Block(b) if b.label.is_none() => constant_of(b.result.as_deref()?),
        _ => None,
    }
}

/// Takes out the comptime number `e` yields as its one result, as Zig's
/// block with one merge yields it after its control flow, and leaves `{}`:
/// a literal, an unlabeled block's result, or the one branch of an `if` or
/// `switch` that is not `noreturn`.
fn take_constant(e: &mut HirExpr) -> Option<HirExpr> {
    let span = e.span;
    let c = match &mut e.kind {
        HirExprKind::Comptime(_) => {
            let void = HirExpr {
                kind: HirExprKind::Void,
                ty: TypeId::VOID,
                span,
            };
            return Some(core::mem::replace(e, void));
        }
        _ if !comptime_number(e.ty) && e.ty != TypeId::TYPE => return None,
        HirExprKind::Int(_) | HirExprKind::WideInt(_) | HirExprKind::Float(_) => {
            let void = HirExpr {
                kind: HirExprKind::Void,
                ty: TypeId::VOID,
                span,
            };
            return Some(core::mem::replace(e, void));
        }
        HirExprKind::Block(b) if b.label.is_none() => {
            let c = take_constant(b.result.as_deref_mut()?)?;
            b.ty = TypeId::VOID;
            c
        }
        HirExprKind::If {
            then_expr,
            else_expr: Some(else_expr),
            ..
        } => take_sole_constant([&mut **then_expr, &mut **else_expr])?,
        HirExprKind::Switch {
            cases, else_expr, ..
        } => {
            let bodies = cases.iter_mut().map(|c| &mut c.body);
            take_sole_constant(bodies.chain(else_expr.as_deref_mut()))?
        }
        _ => return None,
    };
    e.ty = TypeId::VOID;
    Some(c)
}

/// `take_constant` over the one of `bodies` that is not `noreturn`.
fn take_sole_constant<'b>(bodies: impl IntoIterator<Item = &'b mut HirExpr>) -> Option<HirExpr> {
    let mut vals = bodies.into_iter().filter(|b| b.ty != TypeId::NORETURN);
    let v = vals.next()?;
    if vals.next().is_some() {
        return None;
    }
    take_constant(v)
}

/// `e` followed by the comptime number it yields as its one result.
fn hoist_constant(mut e: HirExpr) -> HirExpr {
    if constant_of(&e).is_some() {
        return e;
    }
    let Some(c) = take_constant(&mut e) else {
        return e;
    };
    let (ty, span) = (c.ty, e.span);
    let block = HirBlock {
        label: None,
        stmts: vec![HirStmt::Expr(e)],
        result: Some(Box::new(c)),
        ty,
        span,
    };
    HirExpr {
        kind: HirExprKind::Block(block),
        ty,
        span,
    }
}

fn literal_val(kind: &HirExprKind) -> Option<ComptimeVal> {
    Some(match kind {
        HirExprKind::Int(v) => ComptimeVal::Int(*v),
        HirExprKind::WideInt(v) => ComptimeVal::from_big(v.clone()),
        HirExprKind::Bool(b) => ComptimeVal::Bool(*b),
        HirExprKind::Float(f) => ComptimeVal::Float(*f),
        _ => return None,
    })
}
