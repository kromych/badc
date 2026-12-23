//! `Ast` -> `FunctionSsa` walker: drives `SsaBuilder` from a
//! per-function AST, and is the production SSA source for every parsed
//! function. A shape it cannot lower comes back as a `WalkError`
//! carrying the offending node. This module holds the walk context and
//! the error type; each submodule lowers one part of the grammar.

use super::ast::{
    Ast, AtomicKind, BitfieldDesc, Decl, DeclId, Expr, ExprId, FinishedFunction, LabelId,
    LocalInit, LocalInitPrelude, MemTransferOp, RuntimeInitValue, SLOT_ALIGN, ShortCircuitOp, Stmt,
    StmtId, UnOp, bitfield_slice_mask, mem_transfer_accesses, mem_transfer_chunks,
};
use super::codegen::ssa::build::SsaBuilder;
use super::codegen::{ArgPlacement, offset_align, plan_param_regs_aggs};
use super::compiler::types::{
    Segment, is_atomic_object_ty, is_long_double_scalar, is_pointer_ty, is_struct_ty,
    is_struct_value_ty, is_unsigned_ty, is_vector_ty, is_void_ty, is_volatile_object_ty,
    is_volatile_ty, load_kind, segment_of_object_ty, strip_unsigned, struct_id_of,
    struct_ptr_depth, unsigned_ty, with_signedness_of,
};
use super::ir::{
    AsmSeg, AtomicRmwOp, BinOp, BlockId, FpCastKind, FunctionSsa, LoadKind, MemOrder, NO_VALUE,
    StoreKind, ValueId,
};
use super::op::Intrinsic;
use super::symbol::Symbol;
use super::token::{Token, Ty};
use crate::c5::ir::MAX_MEM_FILL_ACCESSES;
use crate::c5::target::{LongDoubleKind, Target};

mod access;
mod atomic;
mod atomic_object;
mod bitfield;
mod builtin;
mod decl;
mod expr;
mod function;
mod int128;
mod ms_intrinsic;
mod seh;
mod stmt;
#[cfg(test)]
mod tests;
mod types;
mod vector;

pub(crate) use function::walk_function;

/// Which value a read-modify-write expression yields: the object's value
/// before the update (postfix `++` and `--`), or after it (the prefix
/// forms and compound assignment).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Yields {
    Old,
    New,
}
pub(crate) use types::fold_const_int_binop;
#[cfg(test)]
pub(crate) use types::fold_int_binop;

/// The low and high 64-bit halves of a 128-bit value, in that order.
type Halves = (ValueId, ValueId);

/// A shape the walker does not lower. The `Unsupported` variants
/// reject constructs the target or the backend does not provide,
/// reachable from valid input; the `Invalid` variants mean a front-end
/// invariant did not hold, and carry the AST node.
#[derive(Debug)]
pub(crate) enum WalkError {
    UnsupportedExpr {
        /// The node, which the `Debug` form shows.
        #[allow(dead_code)]
        id: ExprId,
        kind: &'static str,
    },
    Unsupported(&'static str),
    InvalidExpr {
        id: ExprId,
        kind: &'static str,
    },
    InvalidStmt {
        id: StmtId,
        kind: &'static str,
    },
    UnknownSymbolClass {
        sym: u32,
        class: i64,
    },
}

impl core::fmt::Display for WalkError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            WalkError::UnsupportedExpr { kind, .. } => write!(f, "{kind}"),
            WalkError::Unsupported(reason) => write!(f, "{reason}"),
            WalkError::InvalidExpr { id, kind } => {
                write!(f, "ast::walk: expression #{id} ({kind}) not handled")
            }
            WalkError::InvalidStmt { id, kind } => {
                write!(f, "ast::walk: statement #{id} ({kind}) not handled")
            }
            WalkError::UnknownSymbolClass { sym, class } => {
                let named = [
                    (Token::Loc, "Loc"),
                    (Token::Glo, "Glo"),
                    (Token::Fun, "Fun"),
                    (Token::Sys, "Sys"),
                ]
                .iter()
                .find(|(t, _)| *t as i64 == *class)
                .map(|(_, n)| *n);
                match named {
                    Some(n) => write!(
                        f,
                        "ast::walk: symbol #{sym} has class {n}, which takes no address here"
                    ),
                    None => write!(
                        f,
                        "ast::walk: symbol #{sym} class {class} not recognized \
                         (expected one of Loc, Glo, Fun, Sys)"
                    ),
                }
            }
        }
    }
}

impl WalkError {
    /// `true` when the error reports a broken compiler invariant rather
    /// than a construct the target does not provide. Only these carry the
    /// `internal compiler error` marker.
    pub(crate) fn is_internal(&self) -> bool {
        matches!(
            self,
            WalkError::InvalidExpr { .. }
                | WalkError::InvalidStmt { .. }
                | WalkError::UnknownSymbolClass { .. }
        )
    }
}

/// Resolution of a `Token::Glo` address producer. `Resolved(off)`
/// selects `Inst::ImmData(off)`; `Extern` selects `Inst::ImmData(0)`
/// plus an `extern_imm_data_refs` entry the linker patches from the
/// merged symbol table.
#[derive(Clone, Copy)]
pub(crate) enum GloAddr {
    Resolved(i64),
    Extern,
}

/// A `Token::Fun` binding, or a scoped declaration scope exit unwound.
pub(crate) fn live_fun_sym(symbols: &[Symbol], sym: u32) -> Option<&Symbol> {
    symbols.get(sym as usize).filter(|s| s.is_fun_entity())
}

/// The function's live `ent_pc`: a sys trampoline's `val` is patched late.
pub(crate) fn live_fun_val(symbols: &[Symbol], sym: u32, fallback_val: i64) -> i64 {
    live_fun_sym(symbols, sym).map_or(fallback_val, |s| s.val)
}

/// The `ent_pc` its address denotes: an inline definition's import (C99 6.2.2p2).
pub(crate) fn live_fun_addr_val(symbols: &[Symbol], sym: u32, fallback_val: i64) -> i64 {
    match live_fun_sym(symbols, sym).and_then(|s| s.inline_addr_pc) {
        Some(pc) => pc,
        None => live_fun_val(symbols, sym, fallback_val),
    }
}

/// Whether a `Token::Sys` snapshot names a function the unit defined later.
pub(crate) fn binding_defined_here(symbols: &[Symbol], sym: u32, class: i64) -> bool {
    class == Token::Sys as i64
        && symbols
            .get(sym as usize)
            .is_some_and(|s| s.class == Token::Fun as i64)
}

/// The binding index of a `Token::Fun` snapshot whose name a later
/// `#pragma binding` gave to the library: every declaration of the name
/// denotes the one function (C17 6.2.2p2), the library's.
pub(crate) fn bound_later(symbols: &[Symbol], sym: u32, class: i64) -> Option<i64> {
    let s = symbols.get(sym as usize)?;
    (class == Token::Fun as i64 && s.class == Token::Sys as i64).then_some(s.val)
}

/// The address the non-TLS `Token::Glo` identifier node `id` lowers to.
pub(crate) fn glo_ident_addr(
    symbols: &[Symbol],
    ast: &Ast,
    id: ExprId,
    sym: u32,
    val: i64,
) -> GloAddr {
    if ast.block_extern_refs.contains(&id) {
        block_extern_glo_addr(symbols, sym)
    } else {
        live_glo_addr(symbols, sym, val)
    }
}

/// An `extern` declaration not defined here resolves by name.
fn live_glo_addr(symbols: &[Symbol], sym: u32, fallback_val: i64) -> GloAddr {
    use crate::c5::symbol::Linkage;
    if let Some(s) = symbols.get(sym as usize) {
        if s.class == Token::Glo as i64
            && s.is_extern_decl
            && s.linkage == Linkage::External
            && !s.defined_here
        {
            return if s.val == 0 {
                GloAddr::Extern
            } else {
                GloAddr::Resolved(s.val)
            };
        }
        if s.class == Token::Glo as i64
            && s.is_extern_decl
            && s.linkage == Linkage::External
            && s.val != 0
        {
            return GloAddr::Resolved(s.val);
        }
        // A block-scope `extern` parsed before the definition (C99 6.2.2p4)
        // snapshots 0; a shadowed global snapshots its own nonzero offset.
        if s.class == Token::Glo as i64
            && s.defined_here
            && !s.is_extern_decl
            && fallback_val == 0
            && s.val != 0
        {
            return GloAddr::Resolved(s.val);
        }
    }
    GloAddr::Resolved(fallback_val)
}

/// A block-scope `extern` that shadowed a binding: the unit's definition,
/// else a reference by name.
fn block_extern_glo_addr(symbols: &[Symbol], sym: u32) -> GloAddr {
    match symbols.get(sym as usize) {
        Some(s) if s.class == Token::Glo as i64 && s.defined_here => GloAddr::Resolved(s.val),
        _ => GloAddr::Extern,
    }
}

/// A C99 6.6p9 address constant: a static-storage object plus a byte
/// offset into it. `base` is the naming identifier's symbol index and
/// its parse-time data offset, which together identify the object.
#[derive(Clone, Copy, PartialEq, Eq)]
struct AddrConst {
    base: (u32, i64),
    off: i64,
}

/// The blocks one `switch` reserved for its labels.
#[derive(Default)]
struct SwitchLabels {
    /// `(value, block)` per `case`.
    cases: alloc::vec::Vec<(i128, BlockId)>,
    /// The block of each value in `cases`.
    block_of: crate::hash::HashMap<i128, BlockId>,
    /// `(low, high, block)` per GNU `case lo ... hi`.
    ranges: alloc::vec::Vec<(i128, i128, BlockId)>,
    /// The block for `default`, when the switch has one.
    default: Option<BlockId>,
}

/// Where `break` and `continue` go, and the `Walker::scopes` depth each keeps.
#[derive(Clone, Copy)]
struct LoopCtx {
    brk: BlockId,
    cont: BlockId,
    brk_depth: usize,
    cont_depth: usize,
}

/// A jump's label, the ids of the scopes it leaves and its cleanup calls.
type CleanupExit = (LabelId, alloc::vec::Vec<StmtId>, alloc::vec::Vec<StmtId>);

/// A block (`Stmt::Compound`) or VLA scope (`Stmt::VlaScopeEnter`) the walk
/// is inside: the lifetimes leaving it ends (C99 6.2.4p2), the sp it restores.
#[derive(Clone, Copy)]
struct OpenScope<'a> {
    id: StmtId,
    ends: &'a [i64],
    vla_save: Option<i64>,
}

/// Per-walk context. Mutable so the walker can stack break /
/// continue targets across nested loops + switches and intern
/// `LabelId -> BlockId` for cross-stmt gotos.
struct Walker<'a> {
    ast: &'a Ast,
    /// The definition the walk lowers, or whose filter funclet it lowers.
    fun: &'a FinishedFunction,
    /// The filter and `__finally` funclets lowered so far.
    funclets: alloc::vec::Vec<FunctionSsa>,
    /// Per `__try` statement with a `__finally` block, by its index, the
    /// funclet's `ent_pc` and the region.
    finally_calls: alloc::collections::BTreeMap<u32, (usize, u32)>,
    symbols: &'a [Symbol],
    structs: &'a [crate::c5::compiler::StructDef],
    target: Target,
    /// The enclosing loops / switches and open scopes, innermost last.
    loop_ctx: alloc::vec::Vec<LoopCtx>,
    scopes: alloc::vec::Vec<OpenScope<'a>>,
    /// The enclosing `__try` and `__except` bodies, innermost last.
    seh: alloc::vec::Vec<seh::SehCtx>,
    /// The function moves sp at run time (`alloca`, a VLA).
    dynamic_sp: bool,
    /// Per `LabelId`, the ids of the scopes enclosing it; `None` inside a
    /// statement expression.
    label_scopes: alloc::vec::Vec<Option<alloc::vec::Vec<StmtId>>>,
    /// SSA block reserved for each AST label's body, indexed by
    /// `LabelId`. Filled lazily by a Goto's forward reference or by the
    /// matching Labeled stmt, both of which see the same block.
    label_blocks: alloc::vec::Vec<Option<BlockId>>,
    /// The exit block of the jumps alike by [`CleanupExit`].
    cleanup_exits: alloc::collections::BTreeMap<CleanupExit, BlockId>,
    /// Per enclosing `switch`, innermost last: the block reserved for
    /// each `case` value and for `default`, allocated by the
    /// case-collection pass before the dispatcher emits. A marker
    /// reached in the body jumps to its block, so the dispatcher targets
    /// it wherever it sits -- C99 6.8.4.2 admits a case label at any
    /// depth, including inside a nested loop.
    switch_dispatch: alloc::vec::Vec<SwitchLabels>,
    /// [`Self::expected_truth`] of the expressions asked so far: an operand
    /// of a chain is asked for again at each operator after it.
    truths: core::cell::RefCell<crate::hash::HashMap<ExprId, Option<bool>>>,
    /// [`Self::object_align`] and [`Self::expr_is_volatile`] of the member
    /// and element expressions asked so far.
    aligns: core::cell::RefCell<crate::hash::HashMap<ExprId, Option<u32>>>,
    volatiles: core::cell::RefCell<crate::hash::HashMap<ExprId, bool>>,
    /// True when the declared return type is a struct returned through
    /// the c5 out-pointer convention, where `return s;` copies the
    /// struct into the hidden out-pointer from slot 2 and returns it.
    /// False for a host-ABI return.
    returns_struct: bool,
    /// Byte size of the struct return type when the function returns
    /// a struct by any convention. Zero otherwise.
    return_struct_size: i64,
    /// AAPCS64 register return (aggregate <= 16 bytes): `return s;`
    /// yields `s`'s address; the codegen scatters the eightbytes into
    /// x0/x1.
    ret_in_regs: bool,
    /// AAPCS64 indirect return (aggregate > 16 bytes via x8): `return
    /// s;` copies the value through the saved x8 pointer in
    /// `indirect_result_slot`, then returns that pointer.
    ret_indirect: bool,
    /// The function's declared scalar return type (C99 6.8.6.4). A
    /// `char` / `short` return is narrowed to this width before
    /// `Terminator::Return`.
    scalar_return_ty: i64,
    /// True in a `void` function other than `main`, whose returns name no
    /// value (C99 6.8.6.4p1), and in a naked one, whose asm returns.
    returns_no_value: bool,
    /// The function is naked: it keeps no frame record.
    naked: bool,
    /// True when the SSA optimization passes will run on this walk's
    /// output, which defers `__builtin_constant_p` to
    /// `Intrinsic::ConstantP` for the post-inline folds instead of
    /// answering 0 here.
    optimize: bool,
    /// A dense switch may lower to `Terminator::JumpTable`. Clear under
    /// `-fno-jump-tables`, which leaves every switch on the compare
    /// tree so the dispatch takes no indirect branch.
    jump_tables: bool,
    named_refs: NamedRefs,
    /// `-ffreestanding`: the layout of an `_Atomic` object.
    freestanding: bool,
    /// The x86 extensions, which set the widest vector one instruction
    /// takes.
    x86: crate::c5::X86Features,
    /// `-mno-sse` / `-mgeneral-regs-only`: vector operations stay lane by
    /// lane in the integer registers.
    no_fp_regs: bool,
    /// `-msimd128` on WebAssembly targets: lower 16-byte vector ops to `v128`.
    wasm_simd128: bool,
    /// The aggregate result temporaries of the calls walked so far whose
    /// full expression has not ended (C17 6.2.4p8).
    call_temps: alloc::vec::Vec<i64>,
}

/// Which of the unit's definitions a reference names by its symbol, so the
/// link binds it: a weak one, and an interposable one
/// ([`Symbol::is_interposable_definition`]).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NamedRefs {
    pub weak: bool,
    pub interposable: bool,
    /// [`crate::c5::program::Program::no_plt_calls`].
    pub got_calls: bool,
}

impl NamedRefs {
    pub(crate) fn of(program: &crate::c5::program::Program) -> Self {
        Self {
            weak: program.weak_refs_by_name,
            interposable: program.interposable_refs,
            got_calls: program.no_plt_calls,
        }
    }

    fn names(self, s: &Symbol) -> bool {
        (self.weak && s.is_weak_definition())
            || (self.interposable && s.is_interposable_definition())
    }

    /// `-fno-plt`: a call to a library binding or to a function this unit
    /// declares without defining loads the callee from its GOT entry,
    /// unless its visibility binds it within the component.
    pub(crate) fn calls_through_got(self, s: &Symbol) -> bool {
        use crate::c5::program::SymVisibility;
        self.got_calls
            && (s.class == Token::Sys as i64 || (s.is_fun_entity() && !s.defined_here))
            && !matches!(
                s.visibility,
                Some(SymVisibility::Hidden | SymVisibility::Internal)
            )
    }
}

impl<'a> Walker<'a> {
    /// True when the function symbol is a variadic function. A
    /// variadic c5 callee keeps the c5 cdecl stack-push argument
    /// shape, so its floating-point arguments ride the integer
    /// register class as widened doubles rather than the FP bank.
    fn fun_is_variadic(&self, sym: u32) -> bool {
        live_fun_sym(self.symbols, sym).is_some_and(|s| s.is_variadic())
    }

    /// Count of named (pre-ellipsis) parameters the symbol declares,
    /// from `Symbol::fn_type`. A variadic callee's arguments past this
    /// count are the variadic tail, which the macOS arm64 ABI places on
    /// the host stack rather than in the register banks.
    fn fun_fixed_args(&self, sym: u32) -> usize {
        live_fun_sym(self.symbols, sym).map_or(0, |s| s.params().len())
    }

    /// An indirect call's `(is_variadic, fixed_arg_count)`, from the
    /// callee's function type the parse recorded; with none, every
    /// argument is fixed.
    fn indirect_callee_proto(&self, callee: ExprId, arg_count: usize) -> (bool, usize) {
        match self.ast.callee_types.get(&callee) {
            Some(f) if f.params.variadic => (true, f.params.types.len()),
            _ => (false, arg_count),
        }
    }

    /// Calling convention the callee of a call expression follows, directly
    /// or through a pointer: that of the callee expression's function type
    /// the parse recorded (C99 6.5.2.2). Every ABI question the call site
    /// asks is asked of this, not of the target's own convention.
    fn callee_conv(&self, callee: ExprId) -> crate::c5::target::CallConv {
        self.ast
            .callee_types
            .get(&callee)
            .map_or(crate::c5::target::CallConv::Target, |f| f.conv)
    }

    /// [`glo_ident_addr`], a definition [`NamedRefs`] names by name.
    fn glo_addr(&self, id: ExprId, sym: u32, val: i64) -> GloAddr {
        let named = (self.symbols.get(sym as usize)).is_some_and(|s| self.named_refs.names(s));
        if named {
            return GloAddr::Extern;
        }
        glo_ident_addr(self.symbols, self.ast, id, sym, val)
    }

    /// Address class for the `_Thread_local` access `id`: a pure extern
    /// reference resolves by symbol against the merged TLS block at link
    /// time, and a unit-local definition by its offset within this
    /// unit's TLS block; a weak one, under [`NamedRefs::weak`], by symbol.
    /// A block-scope `extern` resolves as [`glo_ident_addr`] resolves it.
    fn live_tls_addr(&self, id: ExprId, sym: u32, fallback_val: i64) -> GloAddr {
        let idx = sym as usize;
        let weak = self
            .symbols
            .get(idx)
            .is_some_and(Symbol::is_weak_definition);
        if self.ast.block_extern_refs.contains(&id) && !(self.named_refs.weak && weak) {
            return block_extern_glo_addr(self.symbols, sym);
        }
        if idx < self.symbols.len() {
            let s = &self.symbols[idx];
            if (s.is_extern_decl && !s.defined_here)
                || (self.named_refs.weak && s.is_weak_definition())
            {
                return GloAddr::Extern;
            }
            if s.defined_here {
                return GloAddr::Resolved(s.val);
            }
        }
        GloAddr::Resolved(fallback_val)
    }
}
