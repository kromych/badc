//! Direct construction of [`FunctionSsa`] by language frontends.
//!
//! Ergonomic API:
//!
//! ```text
//! let mut b = SsaBuilder::with_movable_slots(ent_pc, n_params, is_variadic, 0);
//! let v_n = b.load_local(2, LoadKind::I32);
//! let v_test = b.binop_imm(BinOp::Lt, v_n, 2);
//! let then_b = b.new_block();
//! let else_b = b.new_block();
//! b.branch_zero(v_test, else_b, then_b);
//! b.switch_to(then_b);
//! b.return_(v_n);
//! ...
//! let func = b.finish();
//! ```
//!
//! Callers are responsible for the structural invariants the
//! downstream passes rely on: every block has exactly one
//! terminator; a value an inst reads other than through a phi is
//! defined earlier in the same block or in a dominating block
//! ([`super::verify`]); the entry block is block 0.

use crate::badc_codegen::ir::CallOperands;
use alloc::vec::Vec;

use super::super::ir::{
    AsmSeg, AtomicRmwOp, BinOp, BitCountOp, Block, BlockId, FpCastKind, FunctionSsa, Inst,
    LoadKind, MemOrder, NO_VALUE, StoreKind, Terminator, ValueId, quotient_op,
};

/// A C library function a front end calls: through its binding, or, where
/// the target's headers bind none ([`crate::badc_codegen::Target::c_library_binding`]),
/// as the external function at entry `pc`, which the link takes from badc's
/// C library, with `fixed` named arguments when variadic. Either call widens a
/// narrow integer result as a binding's return type states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CCallee {
    Binding(i64),
    External {
        pc: usize,
        fixed: Option<usize>,
        ret: crate::badc_codegen::ReturnExt,
        /// The declared result, including an explicit void tag.
        ret_tag: i64,
        /// The argument widths of a typed call signature (Wasm).
        widths: crate::badc_codegen::ir::ArgWidths,
    },
}

impl CCallee {
    /// The external function at `pc` returning a value of type `ret_tag`.
    pub fn external(
        pc: usize,
        fixed: Option<usize>,
        ret_tag: Option<i64>,
        target: crate::badc_codegen::target::Target,
    ) -> Self {
        let ret = ret_tag.map_or(crate::badc_codegen::ReturnExt::None, |tag| {
            crate::badc_codegen::return_extension(tag, target)
        });
        let ret_tag = ret_tag.unwrap_or_else(crate::badc_codegen::types::void_ty);
        let widths = crate::badc_codegen::ir::ArgWidths::default();
        CCallee::External {
            pc,
            fixed,
            ret,
            ret_tag,
            widths,
        }
    }

    /// The external function at `pc` of the C prototype `params` and `ret_tag`.
    /// A typed call signature (Wasm) takes each argument at its parameter's size.
    pub fn prototyped(
        pc: usize,
        params: &[i64],
        ret_tag: i64,
        variadic: bool,
        target: crate::badc_codegen::target::Target,
    ) -> Self {
        let fixed = variadic.then_some(params.len());
        let mut callee = Self::external(pc, fixed, Some(ret_tag), target);
        if let (true, CCallee::External { widths, .. }) = (target.is_wasm(), &mut callee) {
            *widths = prototype_arg_widths(params, target);
        }
        callee
    }
}

/// A call [`SsaBuilder::c_call`] has made: the call, whose operands can be described further,
/// and its value, which for a narrow integer result is what widens it.
#[derive(Clone, Copy, Debug)]
pub struct CCall {
    pub call: ValueId,
    pub value: ValueId,
}

/// The argument widths of a call of the C prototype whose parameters are `params`.
pub fn prototype_arg_widths(
    params: &[i64],
    target: crate::badc_codegen::target::Target,
) -> crate::badc_codegen::ir::ArgWidths {
    let mut widths = crate::badc_codegen::ir::ArgWidths::default();
    for (i, &tag) in params.iter().enumerate() {
        let size = crate::badc_codegen::types::value_size(tag, &[], target);
        widths.set(i, size as u32);
    }
    widths
}

/// The `Inst::LoadLocal` values a block holds, by slot offset: a
/// `load_local` of a slot and kind it holds returns that value without a
/// new instruction, the in-block common-subexpression elimination for
/// stack slots. A slot's entries go when it is stored to, and all of them
/// on a call, a store through a pointer, an address-of-local or a block
/// transition -- anything that could write a slot through aliasing. A
/// slot is read at a kind or two, so its list is scanned.
type LocalCache = crate::hash::HashMap<i64, alloc::vec::Vec<(LoadKind, ValueId)>>;

/// A funclet's view of the frames enclosing it: the function a filter or
/// `__finally` block belongs to and, for a funclet inside a `__finally`
/// block, that block's funclet first. The slot numbers the walker passes are
/// the outermost function's: past `slot_base` lie the funclet's own
/// temporaries, below it each level's objects, reached through
/// [`Inst::ParentLocalAddr`] from the frame value the handler passes.
pub struct ParentFrame {
    /// Innermost first.
    pub levels: Vec<FrameLevel>,
    pub slot_base: i64,
    /// The slot holding the frame value the handler passes.
    frame_slot: i64,
}

/// An enclosing function: the slots the parser numbered past `slot_base` are
/// its own, as `off + slot_base`; the outermost one, at 0, also owns the
/// parameters.
pub struct FrameLevel {
    pub parent: usize,
    pub slot_base: i64,
    /// Its `funclet_slots`, which the funclet extends.
    pub slots: Vec<i64>,
    /// Its objects reached through a slot holding their address: an entry
    /// of `slots` names the object until the level replaces it with that
    /// slot.
    pub indirect: alloc::collections::BTreeSet<i64>,
    /// The members of `indirect` reached.
    pub reached: alloc::collections::BTreeSet<i64>,
    /// The slot of its frame holding the next level's frame value, none for
    /// the outermost.
    pub frame_slot: Option<i64>,
}

/// `slot`'s index in `slots`, appended where absent.
fn index_of(slots: &mut Vec<i64>, slot: i64) -> u32 {
    (slots.iter().position(|&s| s == slot)).unwrap_or_else(|| {
        slots.push(slot);
        slots.len() - 1
    }) as u32
}

/// Where a slot number the walker passes lies.
#[derive(Clone, Copy)]
enum FrameSlot {
    Own(i64),
    Parent(i64),
}

/// Discriminant for the pure-value CSE cache. Imm / ImmData /
/// ImmCode produce no side effects and read no memory, so the
/// cache only needs `switch_to` invalidation. The intra-block
/// dominance an SSA function requires holds for repeats inside
/// the same block. `LocalAddr` stays out: one address per access
/// is what `index_fold::fold_slot_addresses` folds into the
/// access, and it takes an address a single access consumes.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum PureKey {
    Imm(i64),
    /// `Inst::Imm` holding an f32 bit pattern, tagged f32. Kept apart
    /// from [`PureKey::Imm`]: the f32 mark changes the value's
    /// materialization, so an integer imm with an equal payload must
    /// not unify with it.
    ImmF32(i64),
    ImmData(i64),
    ImmCode(usize),
    TlsAddr(i64),
    Binop {
        op: BinOp,
        lhs: ValueId,
        rhs: ValueId,
    },
    BinopI {
        op: BinOp,
        lhs: ValueId,
        rhs_imm: i64,
    },
    Neg(ValueId),
    Fneg(ValueId),
    FpCast {
        kind: FpCastKind,
        value: ValueId,
        /// Result single-precision marker. An `int -> float` and an
        /// `int -> double` of the same source share a `kind` and
        /// `value` but produce different values (single vs double
        /// rounding), so the CSE key must keep them apart.
        f32: bool,
    },
    Extend {
        value: ValueId,
        kind: LoadKind,
    },
    Bswap {
        value: ValueId,
        width: u8,
    },
    BitCount {
        op: BitCountOp,
        value: ValueId,
        width: u8,
    },
}

/// Builder over a [`FunctionSsa`]. Each method that defines a value
/// returns its [`ValueId`]; terminators close the current block.
pub struct SsaBuilder {
    func: FunctionSsa,
    /// Block currently receiving inst pushes. `None` after a
    /// terminator closes the block until [`Self::switch_to`] picks
    /// another one.
    current: Option<BlockId>,
    /// The `__try` region blocks created now lie in.
    seh_current: Option<u32>,
    /// The truth predicted for the next conditional branch's condition.
    expected: Option<bool>,
    /// In a filter funclet, the frame of the function it filters for.
    parent_frame: Option<ParentFrame>,
    /// Per-block CSE cache for `load_local` / `store_local`.
    local_cache: LocalCache,
    /// Per-block CSE cache for pure values (`Inst::Imm`,
    /// `Inst::ImmData`, `Inst::ImmCode`, the SSA binops, ...). Keyed
    /// by the value's identity so a repeat lands in O(1); resets on
    /// `switch_to`. Every insert is guarded by a prior `lookup_pure`,
    /// so each key maps to exactly one ValueId.
    pure_cache: crate::hash::HashMap<PureKey, ValueId>,
    /// The operand-free keys of `pure_cache`, which a call drops.
    operand_free: Vec<PureKey>,
    /// Per-block start indices in `func.insts`. Index is `BlockId`
    /// as `usize`. Set on [`Self::new_block`] and re-anchored by
    /// [`Self::switch_to`] -- the latter is what guarantees the
    /// start matches the actual first inst of the block when
    /// nested control flow (`if` inside `do { ... } while (0)`)
    /// inserts blocks out of ID order.
    block_starts: Vec<u32>,
    /// Per-block end indices in `func.insts`. Recorded on
    /// [`Self::close`] so `finish()` knows the exact half-open
    /// range `start..end` regardless of the surrounding control
    /// flow's allocation order.
    block_ends: Vec<u32>,
    /// Per-block terminator and the position of the statement that closed
    /// the block. Mirrors [`Block::terminator`] and [`Block::term_src`]
    /// until [`Self::finish`] folds them into the final block list.
    block_terminators: Vec<Option<(Terminator, crate::badc_codegen::ir::InstSrc)>>,
    /// Per block, whether a terminator closed so far names it as a successor,
    /// or its address is taken: a `goto *` closed before may reach it.
    branch_targets: Vec<bool>,
    succ_scratch: Vec<BlockId>,
    /// When set, a modulo with a register divisor is built as a
    /// divide plus `n - q*d` so a division over the same operands
    /// shares the quotient. See [`Self::binop`].
    split_modulo: bool,
    /// When set, a divide by a constant stays one `BinopI` for the
    /// mid-end to fold, bound and expand. See [`Self::divmod_const`].
    defer_divmod: bool,
    /// Current `(line, file_idx)` source position. Stamped onto
    /// every inst pushed into the function so the DWARF emitter
    /// can recover a per-statement line table for walker-produced
    /// SSA. `(0, 0)` means "no source information"; the DWARF
    /// builder skips those rows.
    cur_src: crate::badc_codegen::ir::InstSrc,
    /// The next call pushed ends in `__builtin_va_arg_pack()`.
    pack_next_call: bool,
}

impl SsaBuilder {
    /// A frontend whose frame the slot passes can repack. All objects
    /// with more than one cell, special alignment, volatile access or
    /// implicit uses must be recorded. The CFG must describe all transfers,
    /// including the flags for returns-twice calls and stack-pointer asm.
    /// `declared` counts cells already assigned before lowering the body.
    pub fn with_movable_slots(
        ent_pc: usize,
        n_params: usize,
        is_variadic: bool,
        declared: i64,
    ) -> Self {
        debug_assert!(declared >= 0);
        let mut builder = Self::hand_built(ent_pc, n_params, is_variadic);
        builder.func.locals = declared;
        builder.func.synthetic_base = declared;
        builder
    }

    /// A function whose frame must retain its original slot numbers.
    /// The entry block (block 0) is the builder's initial focus.
    pub fn hand_built(ent_pc: usize, n_params: usize, is_variadic: bool) -> Self {
        let func = FunctionSsa {
            name: alloc::string::String::new(),
            ent_pc,
            end_pc: ent_pc,
            locals: 0,
            ssp: crate::badc_codegen::ir::SspFacts::default(),
            n_params,
            is_variadic,
            seh_scopes: Default::default(),
            block_seh: Default::default(),
            predicted: Default::default(),
            funclet_slots: Default::default(),
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_naked: false,
            on_frames: Default::default(),
            is_noreturn: false,
            conv: crate::badc_codegen::target::CallConv::Target,
            general_regs_only: false,
            tls_dynamic: false,
            is_weak: false,
            is_internal: false,
            section: None,
            patchable_entry: None,
            type_hash: None,
            no_instrument: false,
            no_stack_protector: false,
            const_params: 0,
            restrict_params: 0,
            param_objects: Default::default(),
            insts: Default::default(),
            inst_src: Vec::new(),
            blocks: Default::default(),
            use_counts: Default::default(),
            settled: Default::default(),
            cfg: Default::default(),
            extern_call_refs: Default::default(),
            extern_imm_code_refs: Default::default(),
            extern_imm_data_refs: Default::default(),
            extern_tls_refs: Default::default(),
            f32_values: Default::default(),
            cmp32: Default::default(),
            div32: Default::default(),
            low_word_tests: Default::default(),
            param_fp_mask: crate::badc_codegen::ir::FpMask::EMPTY,
            param_widths: crate::badc_codegen::ir::ArgWidths::default(),
            extra_param_widths: Default::default(),
            agg_descs: alloc::vec::Vec::new(),
            param_aggs: alloc::vec::Vec::new(),
            param_local_slots: alloc::vec::Vec::new(),
            ret_agg: None,
            sve_pcs: None,
            ret_is_fp: false,
            ret_type_tag: None,
            indirect_result_slot: 0,
            computed_goto_targets: Default::default(),
            label_data_relocs: Default::default(),
            jump_tables: Default::default(),
            multi_cell_slots: Vec::new(),
            array_slots: Default::default(),
            vector_objects: Default::default(),
            owned_params: Default::default(),
            synthetic_base: -1,
            unshared: Default::default(),
            result_param: false,
            over_aligned: Default::default(),
            frame_align: 0,
            realign_region_bytes: 0,
            has_returns_twice_call: false,
            did_inline: false,
            frees_rbp: false,
            edges_split: false,
            fenv_access: false,
            ret_low_word: false,
            short_addresses: false,
        };
        let mut b = Self {
            func,
            current: None,
            seh_current: None,
            expected: None,
            parent_frame: None,
            local_cache: LocalCache::default(),
            pure_cache: crate::hash::HashMap::default(),
            operand_free: Vec::new(),
            block_starts: Vec::new(),
            block_ends: Vec::new(),
            block_terminators: Vec::new(),
            branch_targets: Vec::new(),
            succ_scratch: Vec::new(),
            cur_src: Default::default(),
            split_modulo: false,
            defer_divmod: false,
            pack_next_call: false,
        };
        let entry = b.new_block();
        b.switch_to(entry);
        b
    }

    /// A funclet at `ent_pc` with two parameters, a filter's `long
    /// (EXCEPTION_POINTERS *, void *frame)` or a `__finally` block's `void
    /// (unsigned char abnormal, void *frame)`, whose own slots start with the
    /// `own_slots` the parser numbered past `frame.slot_base`; one that
    /// `allocates` keeps its own alloca arena. Returns the builder and the
    /// slot holding the first argument.
    pub fn new_funclet(
        ent_pc: usize,
        frame: ParentFrame,
        own_slots: i64,
        allocates: bool,
    ) -> (Self, i64) {
        let mut b = Self::with_movable_slots(ent_pc, 2, false, own_slots);
        b.parent_frame = Some(frame);
        let top = allocates.then(|| b.alloc_synthetic_local());
        b.alloca_init(top.and_then(|t| b.own_slot(t)).unwrap_or(0));
        let first = b.alloc_synthetic_local();
        let frame_slot = b.alloc_synthetic_local();
        let p = b.param_ref(0, LoadKind::I64);
        b.store_local(first, p, StoreKind::I64);
        let e = b.param_ref(1, LoadKind::I64);
        b.store_local(frame_slot, e, StoreKind::I64);
        if let Some(f) = b.parent_frame.as_mut() {
            f.frame_slot = frame_slot;
        }
        (b, first)
    }

    /// Where slot `off` lies: in a funclet, a parameter or a slot up to
    /// `slot_base` is an enclosing function's, a later one the funclet's own.
    fn frame_slot(&self, off: i64) -> FrameSlot {
        match &self.parent_frame {
            Some(p) if off >= 0 || -off <= p.slot_base => FrameSlot::Parent(off),
            Some(p) => FrameSlot::Own(off + p.slot_base),
            None => FrameSlot::Own(off),
        }
    }

    /// The function's own slot `off` names, `None` for an enclosing one's.
    pub fn own_slot(&self, off: i64) -> Option<i64> {
        match self.frame_slot(off) {
            FrameSlot::Own(o) => Some(o),
            FrameSlot::Parent(_) => None,
        }
    }

    /// The address of an enclosing function's object at slot `off`: from
    /// the frame value the handler passes, through the frame value each
    /// enclosing funclet holds out to the level that owns the slot, and
    /// loaded from the slot holding it for an object
    /// [`FrameLevel::indirect`] names.
    fn parent_addr(&mut self, off: i64) -> ValueId {
        let p = (self.parent_frame.as_mut()).expect("a parent slot outside a funclet");
        let last = p.levels.len() - 1;
        let k = (p.levels.iter())
            .position(|l| off < 0 && -off > l.slot_base)
            .unwrap_or(last);
        let mut hops = Vec::with_capacity(k);
        for level in &mut p.levels[..k] {
            let held = level
                .frame_slot
                .expect("an enclosing funclet holds its frame value");
            hops.push((level.parent, index_of(&mut level.slots, held)));
        }
        let level = &mut p.levels[k];
        let slot = off + level.slot_base;
        let indirect = level.indirect.contains(&slot);
        if indirect {
            level.reached.insert(slot);
        }
        let (parent, index) = (level.parent, index_of(&mut level.slots, slot));
        let frame_slot = p.frame_slot;
        let mut establisher = self.load_local(frame_slot, LoadKind::I64);
        for (parent, index) in hops {
            let held = self.push(Inst::ParentLocalAddr {
                establisher,
                parent,
                index,
            });
            establisher = self.load(held, LoadKind::I64);
        }
        let addr = self.push(Inst::ParentLocalAddr {
            establisher,
            parent,
            index,
        });
        if indirect {
            self.load(addr, LoadKind::I64)
        } else {
            addr
        }
    }

    /// The frames a funclet of this function encloses in, its own slots
    /// starting past `slot_base`: this function, whose objects `indirect`
    /// names reached through a slot holding their address, then the levels
    /// enclosing it, which the funclet takes until
    /// [`Self::adopt_child_frame`] returns them.
    pub fn child_frame(
        &mut self,
        slot_base: i64,
        indirect: alloc::collections::BTreeSet<i64>,
    ) -> ParentFrame {
        let (base, held, outer) = match self.parent_frame.as_mut() {
            Some(p) => (
                p.slot_base,
                Some(p.frame_slot + p.slot_base),
                core::mem::take(&mut p.levels),
            ),
            None => (0, None, Vec::new()),
        };
        let mut levels = alloc::vec![FrameLevel {
            parent: self.func.ent_pc,
            slot_base: base,
            slots: self.func.funclet_slots.to_vec(),
            indirect,
            reached: alloc::collections::BTreeSet::new(),
            frame_slot: held,
        }];
        levels.extend(outer);
        ParentFrame {
            levels,
            slot_base,
            frame_slot: 0,
        }
    }

    /// Take back what a funclet reached of the frames [`Self::child_frame`]
    /// gave it: this function's slots, each object reached through a slot
    /// holding its address stored there here, ahead of the funclet's
    /// region, and the levels enclosing it.
    pub fn adopt_child_frame(&mut self, mut levels: Vec<FrameLevel>) {
        let own = levels.remove(0);
        let base = self.parent_frame.as_ref().map_or(0, |p| p.slot_base);
        let mut slots = own.slots;
        for slot in &mut slots {
            if own.reached.contains(slot) {
                let object = *slot - base;
                let held = self.alloc_synthetic_local();
                let addr = self.local_addr(object);
                self.store_local(held, addr, StoreKind::I64);
                *slot = held + base;
            }
        }
        self.func.funclet_slots = slots.into();
        if let Some(p) = self.parent_frame.as_mut() {
            p.levels = levels;
        }
    }

    /// The funclet and what it reached of the frames enclosing it.
    pub fn finish_funclet(mut self) -> (FunctionSsa, Vec<FrameLevel>) {
        let frame = (self.parent_frame.take()).expect("a funclet builder");
        (self.finish(), frame.levels)
    }

    /// One-past-the-last ent_pc the source function spans.
    /// Callers driving `walk_function` from the parser-side
    /// `FinishedFunction::end_pc` set this so the SSA tier knows
    /// the function's PC range without consulting a parser-side
    /// counter post-walk.
    pub fn set_end_pc(&mut self, end_pc: usize) {
        self.func.end_pc = end_pc;
    }

    /// Record the definition's calling convention
    /// (`__attribute__((ms_abi))` / `((sysv_abi))`).
    pub fn set_conv(&mut self, conv: crate::badc_codegen::target::CallConv) {
        self.func.conv = conv;
    }

    pub fn set_restrict_params(&mut self, mask: u64) {
        self.func.restrict_params = mask;
    }

    pub fn set_param_objects(&mut self, sizes: Vec<u64>) {
        self.func.param_objects = sizes.into();
    }

    /// Enable the register-divisor modulo split. See [`Self::binop`].
    pub fn set_split_modulo(&mut self, on: bool) {
        self.split_modulo = on;
    }

    /// Leave constant divides to `passes::divmod_const`. See
    /// [`Self::divmod_const`].
    pub fn set_defer_divmod(&mut self, on: bool) {
        self.defer_divmod = on;
    }

    /// Make the `size`-byte automatic object at `slot`, aligned above the
    /// 8-byte frame slot, a member of the over-aligned frame region (C11
    /// 6.7.5). [`Self::place_region_members`] lays the region out.
    pub fn add_region_member(&mut self, slot: i64, align: i64, size: i64) {
        let Some(slot) = self.own_slot(slot) else {
            debug_assert!(false, "a filter funclet's region holds no parent object");
            return;
        };
        self.func
            .over_aligned
            .push(crate::badc_codegen::ir::RegionMember {
                slot,
                off: 0,
                align,
                size,
            });
    }

    /// Record a declared object of `cells` frame slots based at `base`.
    pub fn add_multi_cell(&mut self, base: i64, cells: i64) {
        if let Some(base) = self.own_slot(base) {
            self.func.multi_cell_slots.push((base, cells));
        }
    }

    /// Record a parameter whose entry copy [`crate::badc_codegen::ir::OwnedParam`] describes.
    pub fn add_owned_param(&mut self, p: crate::badc_codegen::ir::OwnedParam) {
        self.func.owned_params.push(p);
    }

    /// Record an object of a vector type based at `slot`, for
    /// `FunctionSsa::vector_objects`.
    pub fn add_vector_object(&mut self, slot: i64) {
        if let Some(slot) = self.own_slot(slot) {
            self.func.vector_objects.push(slot);
        }
    }

    /// Record a declared array based at `slot`.
    pub fn add_array_slot(&mut self, slot: i64) {
        if let Some(slot) = self.own_slot(slot) {
            self.func.array_slots.push(slot);
        }
    }

    /// Lay out the over-aligned region over the members added so far,
    /// recording the placements, the region alignment and its byte size for
    /// the per-arch frame layout and the VM. Returns the region alignment,
    /// 0 when there is no member.
    pub fn place_region_members(&mut self) -> i64 {
        if self.func.over_aligned.is_empty() {
            return 0;
        }
        let blocks = self
            .func
            .over_aligned
            .iter()
            .map(|&m| alloc::vec![m])
            .collect();
        let (placed, align, region_bytes) = crate::badc_codegen::ir::place_region(blocks);
        self.func.over_aligned = placed;
        self.func.frame_align = align;
        self.func.realign_region_bytes = region_bytes;
        align
    }

    /// Record the front end's stack-protector classification of the
    /// function's declared automatic objects.
    pub fn set_ssp(&mut self, ssp: crate::badc_codegen::ir::SspFacts) {
        self.func.ssp = ssp;
    }

    /// Set the source-level function name. Codegen consumers use
    /// it for symbol-table and DWARF emission; the builder's
    /// default is an empty string, which the consumers replace
    /// with a `fn_<ent_pc>` placeholder.
    pub fn set_name(&mut self, name: alloc::string::String) {
        self.func.name = name;
    }

    /// Reserve a new basic block and return its id. The new block
    /// is not made current; the caller drives that via
    /// [`Self::switch_to`].
    pub fn new_block(&mut self) -> BlockId {
        let id = self.block_starts.len() as BlockId;
        self.func.block_seh.push(self.seh_current);
        self.func.predicted.push(None);
        self.block_starts.push(self.func.insts.len() as u32);
        self.block_ends.push(self.func.insts.len() as u32);
        self.block_terminators.push(None);
        self.branch_targets.push(false);
        id
    }

    /// Whether a terminator closed so far branches to `block`.
    pub fn is_branch_target(&self, block: BlockId) -> bool {
        self.branch_targets[block as usize]
    }

    /// Make `block` the current insertion point. Subsequent pushes
    /// land in this block until a terminator closes it.
    pub fn switch_to(&mut self, block: BlockId) {
        // Re-anchor the block's inst-start to the current end of
        // the inst list. This handles the natural construction
        // order where new_block reserves an id before the prior
        // block has finished emitting.
        let idx = block as usize;
        self.block_starts[idx] = self.func.insts.len() as u32;
        self.current = Some(block);
        // Entering a new block starts a fresh CSE region. Stale
        // entries from the prior block don't dominate the new
        // block's first uses (would need phi to merge them).
        self.local_cache.clear();
        self.pure_cache.clear();
        self.operand_free.clear();
    }

    /// Scan the in-block pure-value cache for a previously-built
    /// entry with the same key; return its ValueId on a hit.
    /// Ahead of a call: forget the loads, since the callee may write
    /// through any pointer it receives (an escaped local's address
    /// included), and the operand-free values, which take one or two
    /// instructions to set again after the call and a callee-saved
    /// register, saved and restored on every call of the function, to
    /// keep across it.
    fn cross_call(&mut self) {
        self.local_cache.clear();
        #[cfg(test)]
        super::thread_state::count(|w| w.build_call_cache_visits += self.operand_free.len() as u64);
        for key in self.operand_free.drain(..) {
            self.pure_cache.remove(&key);
        }
    }

    /// Cache an operand-free value, which [`Self::cross_call`] drops.
    fn cache_operand_free(&mut self, key: PureKey, id: ValueId) {
        self.pure_cache.insert(key, id);
        self.operand_free.push(key);
    }

    fn lookup_pure(&self, key: PureKey) -> Option<ValueId> {
        self.pure_cache.get(&key).copied()
    }

    fn push(&mut self, inst: Inst) -> ValueId {
        debug_assert!(
            self.current.is_some(),
            "SsaBuilder: push into a closed block (no current focus)",
        );
        let id = self.func.insts.len() as ValueId;
        self.func.insts.push(inst);
        self.func.inst_src.push(self.cur_src);
        self.func.f32_values.push(false);
        id
    }

    /// Mark value `v` as single-precision (`f32`). See
    /// [`FunctionSsa::f32_values`]. The walker calls this whenever a
    /// value's C type is `float` (C99 6.3.1.8) so the per-arch emit
    /// keeps it in the low 32 bits of an FP register and selects the
    /// single-precision encoder. Idempotent.
    pub fn mark_f32(&mut self, v: ValueId) -> ValueId {
        if let Some(slot) = self.func.f32_values.get_mut(v as usize) {
            *slot = true;
        }
        v
    }

    /// Record that declared parameter `i` is a floating-point scalar
    /// passed in an FP argument register. See
    /// [`FunctionSsa::param_fp_mask`]. The callee emit consumes the
    /// mask to resolve each parameter's incoming register through the
    /// same `plan_call_args` the caller runs.
    pub fn mark_param_fp(&mut self, i: usize) {
        self.func.param_fp_mask.set(i);
    }

    /// Set the incoming argument count, a hidden result pointer included.
    pub fn set_n_params(&mut self, n: usize) {
        self.func.n_params = n;
    }

    /// Record [`FunctionSsa::param_widths`].
    pub fn set_param_widths(&mut self, widths: crate::badc_codegen::ir::ArgWidths) {
        self.func.param_widths = widths;
    }

    /// Record that the function returns a floating-point scalar. See
    /// [`FunctionSsa::ret_is_fp`].
    pub fn set_ret_is_fp(&mut self, is_fp: bool) {
        self.func.ret_is_fp = is_fp;
    }

    /// Record that the function follows the SVE PCS, with each parameter's
    /// SVE kind. See [`FunctionSsa::sve_pcs`].
    pub fn set_sve_pcs(&mut self, kinds: Vec<Option<LoadKind>>) {
        self.func.sve_pcs = Some(kinds);
    }

    /// The SVE value a call left in z0 or p0.
    pub fn sve_result(&mut self, kind: LoadKind) -> ValueId {
        self.push(Inst::RetPart { slot: 0, kind })
    }

    /// Merge whole scalable registers at the start of a join block.
    pub fn sve_phi(&mut self, kind: LoadKind, incoming: Vec<(BlockId, ValueId)>) -> ValueId {
        debug_assert!(kind.is_sve());
        self.push(Inst::Phi { incoming, kind })
    }

    /// Record the declared return type and whether `target` returns it in
    /// the low word. See [`FunctionSsa::ret_type_tag`].
    pub fn set_ret_type_tag(&mut self, tag: i64, target: crate::badc_codegen::Target) {
        self.func.ret_type_tag = Some(tag);
        self.func.ret_low_word = crate::badc_codegen::return_rides_low_word(tag, target);
    }

    /// The accumulated per-parameter FP mask. See
    /// [`FunctionSsa::param_fp_mask`].
    pub fn param_fp_mask(&self) -> &crate::badc_codegen::ir::FpMask {
        &self.func.param_fp_mask
    }

    /// Intern an aggregate layout into the function's `agg_descs`,
    /// returning its index for a call's `arg_aggs` or the function's
    /// `param_aggs`.
    pub fn intern_agg_desc(&mut self, desc: crate::badc_codegen::ir::AggDesc) -> u32 {
        desc.intern(&mut self.func.agg_descs)
    }

    /// Record the per-parameter aggregate map and the matching
    /// body-local slots (host-ABI struct parameters). Both vectors
    /// are parallel to the declared parameter list.
    pub fn set_param_aggs(&mut self, param_aggs: Vec<Option<u32>>, local_slots: Vec<i64>) {
        self.func.param_aggs = param_aggs;
        self.func.param_local_slots = local_slots;
    }

    /// Record that this function returns `agg_descs[idx]` by value
    /// through the host ABI (registers or x8).
    pub fn set_ret_agg(&mut self, idx: u32) {
        self.func.ret_agg = Some(idx);
    }

    /// Record the body-local slot holding the incoming x8 indirect-
    /// result pointer for a function returning an aggregate larger
    /// than 16 bytes.
    pub fn set_indirect_result_slot(&mut self, slot: i64) {
        self.func.indirect_result_slot = slot;
    }

    /// Record the slots of the variables, which share no storage without -O.
    pub fn set_unshared(&mut self, slots: Vec<i64>) {
        self.func.unshared = slots.into();
    }

    /// Record the convention of the call `v` of a library function.
    pub fn set_call_conv(&mut self, v: ValueId, conv: crate::badc_codegen::target::CallConv) {
        if let Some(call) = self.func.insts[v as usize].call_operands_mut() {
            call.callee_conv = conv;
        }
    }

    /// Record that the first parameter is the address of the memory for the
    /// result.
    pub fn set_result_param(&mut self) {
        self.func.result_param = true;
    }

    /// Mark the call instruction whose result is `v` as returning the
    /// aggregate `agg_descs[ret_agg]` into the result temporary at
    /// frame slot `ret_slot_local`.
    pub fn set_call_ret_agg(&mut self, v: ValueId, ret_agg: u32, ret_slot_local: i64) {
        let ret_slot_local = self.call_result_slot(ret_slot_local);
        // A vector result's temporary is an object of the vector type. The
        // layout of one wider than 16 bytes is a single field where a register
        // holds it.
        let in_register = |d: &crate::badc_codegen::ir::AggDesc| {
            d.is_vector() && (d.size <= 16 || d.fields.len() == 1)
        };
        let vector = (self.func.agg_descs.get(ret_agg as usize)).is_some_and(in_register);
        if vector && !self.func.vector_objects.contains(&ret_slot_local) {
            self.func.vector_objects.push(ret_slot_local);
        }
        if let Inst::Call { call, .. }
        | Inst::CallIndirect { call, .. }
        | Inst::CallExt { call, .. } = &mut self.func.insts[v as usize]
        {
            let CallOperands {
                ret_agg: ra,
                ret_slot_local: rs,
                ..
            } = &mut **call;
            *ra = Some(ret_agg);
            *rs = ret_slot_local;
        }
    }

    /// Attach the per-argument aggregate map to the call instruction
    /// whose result is `v` (its index in `insts`). The metadata
    /// travels with the instruction through the optimizer.
    /// Record the result object an out-pointer call writes through its
    /// first argument, `ret_agg` left unset.
    pub fn set_call_out_slot(&mut self, v: ValueId, slot: i64) {
        let slot = self.call_result_slot(slot);
        if let Inst::Call { call, .. }
        | Inst::CallIndirect { call, .. }
        | Inst::CallExt { call, .. } = &mut self.func.insts[v as usize]
        {
            let CallOperands {
                ret_slot_local,
                ret_type_tag,
                ..
            } = &mut **call;
            *ret_slot_local = slot;
            *ret_type_tag = Some(crate::badc_codegen::types::void_ty());
        }
    }

    /// A call's result temporary, which the expression that makes the call
    /// reserved and so is never a parent's slot.
    fn call_result_slot(&self, slot: i64) -> i64 {
        debug_assert!(
            self.own_slot(slot).is_some(),
            "a call result in a parent slot"
        );
        self.own_slot(slot).unwrap_or(slot)
    }

    /// Record the call's `arg_widths` ([`Inst::Call`]).
    pub fn set_call_arg_widths(&mut self, v: ValueId, widths: crate::badc_codegen::ir::ArgWidths) {
        match &mut self.func.insts[v as usize] {
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                let CallOperands { arg_widths, .. } = &mut **call;
                *arg_widths = widths
            }
            _ => debug_assert!(false, "argument widths of a value that is no call"),
        }
    }

    /// Record overflow argument widths for call arguments at index >= 64.
    pub fn set_call_extra_arg_widths(&mut self, v: ValueId, extra: Vec<u8>) {
        if extra.is_empty() {
            return;
        }
        match &mut self.func.insts[v as usize] {
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                call.extra_arg_widths = extra.into();
            }
            _ => debug_assert!(false, "argument widths of a value that is no call"),
        }
    }

    /// Record the declared C return type tag of a call site.
    pub fn set_call_ret_type_tag(&mut self, v: ValueId, ty: Option<i64>) {
        match &mut self.func.insts[v as usize] {
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                call.ret_type_tag = ty;
            }
            _ => {}
        }
    }

    /// Record overflow parameter widths for parameters at index >= 64.
    pub fn set_extra_param_widths(&mut self, extra: Vec<u8>) {
        self.func.extra_param_widths = extra.into();
    }

    /// Record the call's `low_word_args` ([`Inst::Call`]).
    pub fn set_call_low_word_args(&mut self, v: ValueId, mask: u64) {
        match &mut self.func.insts[v as usize] {
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                let CallOperands { low_word_args, .. } = &mut **call;
                *low_word_args = mask
            }
            _ => debug_assert!(false, "arguments of a value that is no call"),
        }
    }

    pub fn set_call_arg_aggs(&mut self, v: ValueId, arg_aggs: Vec<Option<u32>>) {
        match &mut self.func.insts[v as usize] {
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                let CallOperands { arg_aggs: a, .. } = &mut **call;
                *a = arg_aggs.into();
            }
            _ => {}
        }
    }

    pub fn set_call_variadic(&mut self, v: ValueId, fixed: usize) {
        match &mut self.func.insts[v as usize] {
            Inst::Call { call, .. }
            | Inst::CallExt { call, .. }
            | Inst::CallIndirect { call, .. } => {
                call.callee_variadic = true;
                call.fixed_args = fixed;
            }
            _ => {}
        }
    }

    /// The next call pushed ends in `__builtin_va_arg_pack()`.
    pub fn pack_next_call(&mut self) {
        self.pack_next_call = true;
    }

    pub fn pack_pending(&self) -> bool {
        self.pack_next_call
    }

    /// The caller returns this call directly. Its result uses the caller's
    /// ABI, including any aggregate descriptor, without a temporary slot.
    pub fn set_must_tail(&mut self, v: ValueId) {
        match &mut self.func.insts[v as usize] {
            Inst::Call { call, .. }
            | Inst::CallIndirect { call, .. }
            | Inst::CallExt { call, .. } => {
                call.must_tail = true;
                call.ret_agg = self.func.ret_agg;
            }
            _ => unreachable!("a tail call is a call"),
        }
    }

    /// True when value `v` was previously marked single-precision.
    pub fn is_f32(&self, v: ValueId) -> bool {
        self.func.is_f32(v)
    }

    /// `Intrinsic::BuiltinArg` of `v`, in `v`'s register file.
    pub fn builtin_arg(&mut self, v: ValueId) -> ValueId {
        use crate::badc_codegen::op::Intrinsic;
        let kind = match self.is_fp(v) {
            true => Intrinsic::BuiltinArgFp,
            false => Intrinsic::BuiltinArg,
        };
        let id = self.intrinsic(kind as i64, alloc::vec![v]);
        match self.is_f32(v) {
            true => self.mark_f32(id),
            false => id,
        }
    }

    /// True when value `v` is in the FP register file.
    pub fn is_fp(&self, v: ValueId) -> bool {
        super::reg_alloc::produces_fp_result(&self.func.insts[v as usize])
    }

    /// Set the source position stamped on every subsequent [`Self::push`]
    /// until the next call. Used by the walker to drive per-statement
    /// DWARF rows and to place the lowering's diagnostics.
    pub fn set_src(&mut self, src: crate::badc_codegen::ir::InstSrc) {
        self.cur_src = src;
    }

    /// `Inst::Imm`. In-block CSE: a prior `imm(v)` returns the
    /// same ValueId. Pure value, no aliasing concerns; the
    /// `switch_to` block-boundary clear is the only invalidation.
    /// `Inst::Undef`: a value no store has defined.
    pub fn undef(&mut self) -> ValueId {
        self.push(Inst::Undef)
    }

    pub fn imm(&mut self, v: i64) -> ValueId {
        if let Some(cached) = self.lookup_pure(PureKey::Imm(v)) {
            return cached;
        }
        let id = self.push(Inst::Imm(v));
        self.cache_operand_free(PureKey::Imm(v), id);
        id
    }

    /// `Inst::Imm` carrying an f32 bit pattern, tagged f32 (a `float`
    /// constant, C99 6.4.4.2p4). Cached under its own key so it never
    /// unifies with an integer imm of equal payload.
    pub fn imm_f32(&mut self, f32_bits: u32) -> ValueId {
        let v = f32_bits as i64;
        if let Some(cached) = self.lookup_pure(PureKey::ImmF32(v)) {
            return cached;
        }
        let id = self.push(Inst::Imm(v));
        self.cache_operand_free(PureKey::ImmF32(v), id);
        self.mark_f32(id)
    }

    /// `Inst::ImmData` (data-segment offset). Same CSE shape as
    /// `imm`. Externally-resolved data offsets use
    /// `imm_data_extern`, which records a per-site reloc entry
    /// and must NOT be CSE'd.
    pub fn imm_data(&mut self, off: i64) -> ValueId {
        if let Some(cached) = self.lookup_pure(PureKey::ImmData(off)) {
            return cached;
        }
        let id = self.push(Inst::ImmData(off));
        self.cache_operand_free(PureKey::ImmData(off), id);
        id
    }

    /// `Inst::ImmData(0)` whose target lives in another TU.
    /// Records the parser-symbol index for later linker
    /// resolution.
    pub fn imm_data_extern(&mut self, sym_idx: u32) -> ValueId {
        let v = self.push(Inst::ImmData(0));
        self.func.extern_imm_data_refs.push((v, sym_idx));
        v
    }

    /// `Inst::ImmCode` (function-pointer literal). Same CSE shape
    /// as `imm`; the extern variant `imm_code_extern` skips the
    /// cache for per-site reloc accounting.
    pub fn imm_code(&mut self, target_pc: usize) -> ValueId {
        if let Some(cached) = self.lookup_pure(PureKey::ImmCode(target_pc)) {
            return cached;
        }
        let id = self.push(Inst::ImmCode(target_pc));
        self.cache_operand_free(PureKey::ImmCode(target_pc), id);
        id
    }

    /// `Inst::BlockAddr` -- the code address of a basic block in
    /// this function (GNU C `&&label`). Records `block` as a computed-
    /// goto successor so the CFG treats every `goto *` as branching
    /// to it. Not CSE'd: distinct `&&label` sites must stay separate
    /// defs so the allocator keeps each live as needed.
    pub fn block_addr(&mut self, block: BlockId) -> ValueId {
        if !self.func.computed_goto_targets.contains(&block) {
            self.func.computed_goto_targets.push(block);
        }
        self.branch_targets[block as usize] = true;
        self.push(Inst::BlockAddr(block))
    }

    /// Bind a static-initializer data slot to `block`'s code address
    /// (`&&label` in a static initializer). The block joins the
    /// computed-goto target set: its address escapes into memory, so
    /// every `goto *` may reach it and the block must stay live.
    pub fn label_data_block(&mut self, data_offset: u64, block: BlockId) {
        if !self.func.computed_goto_targets.contains(&block) {
            self.func.computed_goto_targets.push(block);
        }
        self.branch_targets[block as usize] = true;
        self.func
            .label_data_relocs
            .push(crate::badc_codegen::ir::LabelDataReloc { data_offset, block });
    }

    /// Close the current block with `Terminator::GotoIndirect`
    /// (`goto *expr`); `target` holds the destination code
    /// address.
    pub fn goto_indirect(&mut self, target: ValueId) {
        self.close(Terminator::GotoIndirect { target });
    }

    /// Close the current block with `Terminator::JumpTable`:
    /// control transfers to `targets[idx]`. The caller must have
    /// proven `idx` in `0..targets.len()` (an unsigned bounds
    /// check branching to the default block).
    pub fn jump_table(&mut self, idx: ValueId, targets: alloc::vec::Vec<BlockId>) {
        let table = self.func.jump_tables.len() as u32;
        self.func.jump_tables.push(targets);
        self.close(Terminator::JumpTable { idx, table });
    }

    /// `Inst::ImmCode(0)` whose target lives in another TU.
    /// Records the parser-symbol index for later linker
    /// resolution.
    pub fn imm_code_extern(&mut self, sym_idx: u32) -> ValueId {
        let v = self.push(Inst::ImmCode(0));
        self.func.extern_imm_code_refs.push((v, sym_idx));
        v
    }

    /// `Inst::ImmExtCode` -- the address of a dynamically-imported
    /// function (`&strcmp`, `fp = strcmp`). Not CSE'd: every site
    /// materializes its own address with its own PLT-call fixup, the
    /// same way each call to an import records its own call site.
    pub fn imm_ext_code(&mut self, binding_idx: i64) -> ValueId {
        self.push(Inst::ImmExtCode(binding_idx))
    }

    /// `Inst::AllocaInit` -- the frame offset of the per-function alloca
    /// bookkeeping slot. Slot 0 means "no alloca in this function"; a
    /// nonzero slot gives the frame a stack pointer that moves at run
    /// time. It emits no code.
    pub fn alloca_init(&mut self, slot: i64) -> ValueId {
        self.push(Inst::AllocaInit(slot))
    }

    /// `Inst::LifetimeEnd` -- the end of the automatic object at `slot`
    /// (C99 6.2.4p2). No value, no code; `ssa::slot_coalesce` reads it.
    pub fn lifetime_end(&mut self, slot: i64) -> ValueId {
        match self.frame_slot(slot) {
            FrameSlot::Own(slot) => self.push(Inst::LifetimeEnd(slot)),
            FrameSlot::Parent(_) => NO_VALUE,
        }
    }

    /// `Inst::ParamRef`. The value is the i-th declared parameter
    /// as it sits in the host-ABI argument register at function
    /// entry, sign-extended from its declared width to 64 bits.
    /// Walker emits one per non-relocated integer parameter and
    /// pairs it with a `StoreLocal` to the c5 cdecl arg slot so
    /// mem2reg can fold per-use `LoadLocal` reads onto a single
    /// SSA value. `kind` records the parameter's natural load
    /// width so mem2reg's narrow-load rewrite skips the redundant
    /// `Inst::Extend` when the LoadLocal kind matches.
    pub fn param_ref(&mut self, idx: u32, kind: LoadKind) -> ValueId {
        self.push(Inst::ParamRef { idx, kind })
    }

    /// `Inst::LocalAddr`. The address of a local escapes; any
    /// subsequent generic store could write through it, so drop
    /// every load-local CSE entry. The address materialization
    /// itself is pure but is deliberately NOT CSE'd -- see the
    /// `PureKey` comment for why.
    pub fn local_addr(&mut self, off: i64) -> ValueId {
        let off = match self.frame_slot(off) {
            FrameSlot::Own(off) => off,
            FrameSlot::Parent(off) => return self.parent_addr(off),
        };
        self.local_cache.clear();
        self.push(Inst::LocalAddr(off))
    }

    /// `Inst::TlsAddr`. Same alias-escape rationale as
    /// `local_addr` for the load-local cache. TlsAddr itself is
    /// pure (a per-thread block + offset materialization with no
    /// per-arch fusion against subsequent Load / Store), so the
    /// address ValueId is CSE-eligible.
    pub fn tls_addr(&mut self, off: i64) -> ValueId {
        if let Some(cached) = self.lookup_pure(PureKey::TlsAddr(off)) {
            return cached;
        }
        self.local_cache.clear();
        let id = self.push(Inst::TlsAddr(off));
        self.cache_operand_free(PureKey::TlsAddr(off), id);
        id
    }

    /// `Inst::TlsAddr(0)` whose target lives in another TU.
    /// Records the parser-symbol index for later linker
    /// resolution.
    pub fn tls_addr_extern(&mut self, sym_idx: u32) -> ValueId {
        let v = self.push(Inst::TlsAddr(0));
        self.func.extern_tls_refs.push((v, sym_idx));
        v
    }

    /// `Inst::Load` through a precomputed address. A `float`-typed
    /// load (`LoadKind::F32`) yields a single-precision value (C99
    /// 6.3.1.8); tag it f32 so the codegen keeps it in the s-view of an
    /// FP register without a widening conversion.
    pub fn load(&mut self, addr: ValueId, kind: LoadKind) -> ValueId {
        self.load_vol(addr, kind, false)
    }

    /// [`Self::load`] with an explicit volatile mark (C99 6.7.3p6).
    pub fn load_vol(&mut self, addr: ValueId, kind: LoadKind, volatile: bool) -> ValueId {
        self.load_at(addr, kind, volatile, 0)
    }

    /// Whether code built now lies in a `__try` region, where every memory
    /// access may raise and so is volatile: kept, in order, as cl keeps it.
    fn in_seh_region(&self) -> bool {
        self.seh_current.is_some()
    }

    /// Open a `__try` region inside the current one, handled by `handler`
    /// and, for an `__except`, entering `target`: the blocks created from
    /// here on lie in it.
    pub fn open_seh_scope(
        &mut self,
        target: Option<BlockId>,
        handler: crate::badc_codegen::ir::ScopeHandler,
    ) -> u32 {
        let id = self.func.seh_scopes.len() as u32;
        (self.func.seh_scopes).push(crate::badc_codegen::ir::SehScope {
            parent: self.seh_current,
            target,
            handler,
        });
        self.seh_current = Some(id);
        id
    }

    /// Close region `id`; the blocks created from here on lie in its parent.
    pub fn close_seh_scope(&mut self, id: u32) {
        self.seh_current = self.func.seh_scopes[id as usize].parent;
    }

    /// A new block outside region `id`, in its parent.
    pub fn new_block_outside(&mut self, id: u32) -> BlockId {
        let current = self.seh_current;
        self.seh_current = self.func.seh_scopes[id as usize].parent;
        let block = self.new_block();
        self.seh_current = current;
        block
    }

    /// Place `block`, created ahead of its statement, in the current region.
    pub fn place_in_current_seh_scope(&mut self, block: BlockId) {
        if let Some(scope) = self.func.block_seh.get_mut(block as usize) {
            *scope = self.seh_current;
        }
    }

    /// The exception code a region's handler entry receives.
    pub fn exception_code(&mut self) -> ValueId {
        self.push(Inst::ExceptionCode)
    }

    /// [`Self::load_vol`] with the address's proven alignment; see
    /// [`Inst::Load`]. Zero means naturally aligned for the width.
    pub fn load_at(&mut self, addr: ValueId, kind: LoadKind, volatile: bool, align: u8) -> ValueId {
        let volatile = volatile || self.in_seh_region();
        let v = self.push(Inst::Load {
            addr,
            disp: 0,
            kind,
            volatile,
            align,
            pc_rel: false,
        });
        if matches!(kind, LoadKind::F32) {
            self.mark_f32(v);
        }
        v
    }

    /// The `size` bytes, at most eight, of the aggregate at `addr` as an
    /// integer, the first byte least significant: accesses that stay inside
    /// the object, each carrying the alignment its offset has from `align`.
    pub fn aggregate_bits(
        &mut self,
        addr: ValueId,
        size: u32,
        align: u32,
        volatile: bool,
    ) -> ValueId {
        let mut bits: Option<ValueId> = None;
        for (off, width) in crate::badc_codegen::access_pieces(0, size, align, false) {
            let kind = match width {
                8 => LoadKind::I64,
                4 => LoadKind::U32,
                2 => LoadKind::U16,
                _ => LoadKind::U8,
            };
            let at = if off == 0 {
                addr
            } else {
                self.binop_imm(BinOp::Add, addr, i64::from(off))
            };
            let bound = crate::badc_codegen::offset_align(align, i64::from(off));
            let proven = if bound < width { bound as u8 } else { 0 };
            let piece = self.load_at(at, kind, volatile, proven);
            let piece = if off == 0 {
                piece
            } else {
                self.binop_imm(BinOp::Shl, piece, i64::from(off * 8))
            };
            bits = Some(bits.map_or(piece, |acc| self.binop(BinOp::Or, acc, piece)));
        }
        bits.unwrap_or_else(|| self.imm(0))
    }

    /// `Inst::Store` through a precomputed address. Returns the
    /// stored value's id (matches c5 semantics: a scalar store
    /// leaves the stored value in the accumulator). The address
    /// may
    /// alias a local whose address escaped earlier; drop every
    /// CSE entry so a later `load_local` re-reads the slot.
    pub fn store(&mut self, addr: ValueId, value: ValueId, kind: StoreKind) -> ValueId {
        self.store_vol(addr, value, kind, false)
    }

    /// [`Self::store`] with an explicit volatile mark (C99 6.7.3p6).
    pub fn store_vol(
        &mut self,
        addr: ValueId,
        value: ValueId,
        kind: StoreKind,
        volatile: bool,
    ) -> ValueId {
        self.store_at(addr, value, kind, volatile, 0)
    }

    /// [`Self::store_vol`] with the address's proven alignment; see
    /// [`Inst::Load`].
    pub fn store_at(
        &mut self,
        addr: ValueId,
        value: ValueId,
        kind: StoreKind,
        volatile: bool,
        align: u8,
    ) -> ValueId {
        let volatile = volatile || self.in_seh_region();
        self.local_cache.clear();
        self.push(Inst::Store {
            addr,
            disp: 0,
            value,
            kind,
            volatile,
            align,
            pc_rel: false,
        })
    }

    /// `Inst::SegLoad` -- a load through an x86 `__seg_gs` / `__seg_fs`
    /// pointer, riding a segment-override prefix. `seg` is `Gs` or `Fs`.
    pub fn seg_load(
        &mut self,
        addr: ValueId,
        kind: LoadKind,
        seg: AsmSeg,
        volatile: bool,
    ) -> ValueId {
        let v = self.push(Inst::SegLoad {
            addr,
            kind,
            volatile,
            seg,
            pc_rel: false,
        });
        if matches!(kind, LoadKind::F32) {
            self.mark_f32(v);
        }
        v
    }

    /// `Inst::SegStore` -- the store companion to [`Self::seg_load`]. A
    /// segment store names memory disjoint from any local slot, but the
    /// local-load cache is cleared conservatively as for [`Self::store_vol`].
    pub fn seg_store(
        &mut self,
        addr: ValueId,
        value: ValueId,
        kind: StoreKind,
        seg: AsmSeg,
        volatile: bool,
    ) -> ValueId {
        self.local_cache.clear();
        self.push(Inst::SegStore {
            addr,
            value,
            kind,
            volatile,
            seg,
            pc_rel: false,
        })
    }

    /// `Inst::LoadLocal` -- fused [`Inst::LocalAddr`] + [`Inst::Load`].
    /// In-block CSE: a prior `load_local` / `store_local` of the
    /// same `(off, kind)` whose cache entry hasn't been invalidated
    /// returns its `ValueId` directly. The downstream passes
    /// (allocator, per-arch emit) see fewer redundant load
    /// instructions; the codegen drops one local-slot load per
    /// match.
    pub fn load_local(&mut self, off: i64, kind: LoadKind) -> ValueId {
        self.load_local_vol(off, kind, false)
    }

    /// [`Self::load_local`] with an explicit volatile mark. A volatile
    /// load bypasses the CSE cache both ways: it never reuses a cached
    /// value and never seeds one, so every source-level read performs
    /// a memory access (C99 5.1.2.3p2).
    pub fn load_local_vol(&mut self, off: i64, kind: LoadKind, volatile: bool) -> ValueId {
        let off = match self.frame_slot(off) {
            FrameSlot::Own(off) => off,
            FrameSlot::Parent(off) => {
                let addr = self.parent_addr(off);
                return self.load_at(addr, kind, volatile, 0);
            }
        };
        let volatile = volatile || self.in_seh_region();
        if !volatile
            && let Some(held) = self.local_cache.get(&off)
            && let Some(&(_, value)) = held.iter().find(|(k, _)| *k == kind)
        {
            return value;
        }
        let v = self.push(Inst::LoadLocal {
            off,
            disp: 0,
            kind,
            volatile,
        });
        // A `float`-typed local load is single precision (C99 6.3.1.8);
        // tag it f32 so the codegen keeps it in the s-view of an FP
        // register without a widening conversion.
        if matches!(kind, LoadKind::F32) {
            self.mark_f32(v);
        }
        if !volatile {
            self.local_cache.entry(off).or_default().push((kind, v));
        }
        v
    }

    /// `Inst::StoreLocal` -- fused [`Inst::LocalAddr`] + [`Inst::Store`].
    /// Invalidates every CSE entry for the same slot. Does NOT
    /// re-seed the cache with the just-stored value: narrowing
    /// stores (I8 / I16 / I32 / F32) followed by a widening load
    /// of the same width truncate-then-extend the value, so the
    /// load result is not bit-identical to the source register
    /// for inputs outside the narrow range. I64-store-then-I64-
    /// load would be safe, but special-casing it isn't worth the
    /// surface area; the next `load_local` simply re-emits.
    pub fn store_local(&mut self, off: i64, value: ValueId, kind: StoreKind) -> ValueId {
        self.store_local_vol(off, value, kind, false)
    }

    /// [`Self::store_local`] with an explicit volatile mark.
    pub fn store_local_vol(
        &mut self,
        off: i64,
        value: ValueId,
        kind: StoreKind,
        volatile: bool,
    ) -> ValueId {
        self.store_local_marked(off, value, kind, volatile, false)
    }

    /// [`Self::store_local_vol`] carrying the `nsw` mark of
    /// [`Inst::StoreLocal`].
    pub fn store_local_marked(
        &mut self,
        off: i64,
        value: ValueId,
        kind: StoreKind,
        volatile: bool,
        nsw: bool,
    ) -> ValueId {
        let off = match self.frame_slot(off) {
            FrameSlot::Own(off) => off,
            FrameSlot::Parent(off) => {
                let addr = self.parent_addr(off);
                return self.store_at(addr, value, kind, volatile, 0);
            }
        };
        let volatile = volatile || self.in_seh_region();
        self.local_cache.remove(&off);
        self.push(Inst::StoreLocal {
            off,
            disp: 0,
            value,
            kind,
            volatile,
            nsw,
        })
    }

    /// `Inst::Binop`. In-block CSE: a prior `binop(op, lhs, rhs)`
    /// with the same operands returns the same ValueId. Inputs are
    /// already SSA values whose definitions dominate this site, so
    /// the cached result is bit-identical (including IEEE-754 NaN
    /// payloads: same inputs to same FP op produce the same NaN).
    ///
    /// With [`Self::set_split_modulo`], `n % d` over a register
    /// divisor is built as `q = n / d; n - q*d` instead of one `Mod`,
    /// so a division over the same operands reaches the same quotient
    /// through the cache above (in either source order) and the value
    /// numbering sees it across blocks. The quotient traps exactly
    /// where the modulo did; `passes::divmod_pair` rebuilds the single
    /// `Mod` when nothing else consumes it. An immediate divisor stays
    /// whole: `divmod_const` strength-reduces it, and a zero one is
    /// left to the hardware divide.
    pub fn binop(&mut self, op: BinOp, lhs: ValueId, rhs: ValueId) -> ValueId {
        let key = PureKey::Binop { op, lhs, rhs };
        if let Some(cached) = self.lookup_pure(key) {
            return cached;
        }
        if self.split_modulo
            && let Some(quot) = quotient_op(op)
            && self.peek_imm(rhs).is_none()
        {
            let q = self.binop(quot, lhs, rhs);
            let qd = self.binop(BinOp::Mul, q, rhs);
            let rem = self.binop(BinOp::Sub, lhs, qd);
            self.pure_cache.insert(key, rem);
            return rem;
        }
        let id = self.push(Inst::Binop { op, lhs, rhs });
        self.pure_cache.insert(key, id);
        id
    }

    /// Strength-reduce `Div` / `Divu` / `Mod` / `Modu` by a constant
    /// divisor to shifts, masks and reciprocal multiplies. Returns
    /// `None` when `op` is not a divide / modulo, `rhs` is not an
    /// immediate, or the divisor is zero, leaving the caller on the
    /// register-rhs divide path. `width_bits` is the operand width after
    /// the usual arithmetic conversions; narrower types are already
    /// sign- / zero-extended into the 64-bit SSA value.
    ///
    /// With [`Self::set_defer_divmod`] the result is one `BinopI`, which
    /// no emitter lowers: `passes::divmod_const` expands it once the
    /// constant folder and the range analysis have read it, sizing the
    /// operation from the operand's range instead of `width_bits`. An
    /// expansion of at most one instruction is not deferred: the operand
    /// itself, a constant, a shift, a mask or a comparison bounds the
    /// result as tightly, and keeps its shape for the passes in between.
    pub fn divmod_const(
        &mut self,
        op: BinOp,
        lhs: ValueId,
        rhs: ValueId,
        width_bits: u32,
    ) -> Option<ValueId> {
        let d = self.peek_imm(rhs)?;
        use super::super::magic::{lower_divmod, step_count};
        if self.defer_divmod && step_count(op, d, width_bits).is_some_and(|n| n > 1) {
            return Some(self.binop_imm(op, lhs, d));
        }
        lower_divmod(self, op, lhs, d, width_bits)
    }

    /// If `v` names an `Inst::Imm` in the current function, return
    /// its constant value. Callers in the walker use this to fold
    /// `Binop(op, X, Imm_value)` into `BinopI` when the rhs walked
    /// out to a constant -- which catches recursive constant
    /// expressions (e.g. `arr[K]` lowers to `arr + (K * sizeof)`,
    /// and the inner `K * sizeof` walks down to an `Imm`).
    pub fn peek_imm(&self, v: ValueId) -> Option<i64> {
        match self.func.insts.get(v as usize) {
            Some(Inst::Imm(k)) => Some(*k),
            _ => None,
        }
    }

    /// The value of `v` where it reads only integer constants: an `Imm`,
    /// or a `Binop`, `BinopI` or `Extend` over such values, at most `depth`
    /// operations deep. The fold is [`fold_int_binop_imm`]'s, so an
    /// operation it leaves to run time has no value here.
    pub fn peek_const(&self, v: ValueId, depth: u32) -> Option<i64> {
        if self.func.f32_values.get(v as usize) == Some(&true) {
            return None;
        }
        let next = depth.checked_sub(1);
        match *self.func.insts.get(v as usize)? {
            Inst::Imm(k) => Some(k),
            Inst::Binop { op, lhs, rhs } => {
                let (l, r) = (self.peek_const(lhs, next?)?, self.peek_const(rhs, next?)?);
                fold_int_binop_imm(op, l, r)
            }
            Inst::BinopI { op, lhs, rhs_imm } => {
                fold_int_binop_imm(op, self.peek_const(lhs, next?)?, rhs_imm)
            }
            Inst::Extend { value, kind, .. } => Some(crate::badc_codegen::ir::eval::eval_extend(
                self.peek_const(value, next?)?,
                kind,
            )),
            _ => None,
        }
    }

    /// `Inst::BinopI` with on-the-fly algebraic peepholes.
    ///
    /// * Identity rhs (no-op on `lhs`, returns the lhs unchanged):
    ///   `Add/Sub/Or/Xor/Shl/Shr/Shru` with 0, `Mul` with 1,
    ///   `And` with -1.
    /// * Zero-collapse rhs (the result is the constant 0
    ///   regardless of `lhs`): `Mul/And` with 0. C99 6.5
    ///   requires no side effects from the elided `lhs`
    ///   evaluation, but `lhs` is already an SSA value at this
    ///   point so the evaluation is complete and its discardable.
    /// * Chained-imm reassociation when `lhs` is itself a
    ///   `BinopI` whose op is compatible:
    ///     `(x + K1) + K2  ->  x + (K1+K2)`
    ///     `(x + K1) - K2  ->  x + (K1-K2)`
    ///     `(x - K1) + K2  ->  x + (K2-K1)`
    ///     `(x - K1) - K2  ->  x - (K1+K2)`
    ///     `(x & K1) & K2  ->  x & (K1&K2)`
    ///     `(x | K1) | K2  ->  x | (K1|K2)`
    ///     `(x ^ K1) ^ K2  ->  x ^ (K1^K2)`
    ///   The folds use `wrapping_add` / `wrapping_sub` to mirror
    ///   the SSA value model (a 64-bit bit pattern; per-type
    ///   narrowing happens at materialization). The original
    ///   `lhs` BinopI may become dead and the existing DCE pass
    ///   skips it.
    pub fn binop_imm(&mut self, op: BinOp, lhs: ValueId, rhs_imm: i64) -> ValueId {
        // Constant-fold `(Imm k1) op k2` directly to `Imm(k1 op k2)`.
        // The 64-bit SSA value model uses wrapping arithmetic for
        // Add/Sub/Mul and discards out-of-range Imm operands for
        // Div / Mod (lhs's runtime evaluation can't be skipped, but
        // for a known constant lhs the operation has a value too).
        // Comparison ops collapse to the 0 / 1 boolean.
        if let Some(k1) = self.peek_imm(lhs)
            && let Some(folded) = fold_int_binop_imm(op, k1, rhs_imm)
        {
            return self.imm(folded);
        }
        // The emitters take a division or remainder in the register form
        // only: a constant divisor is strength-reduced here, unless
        // `passes::divmod_const` expands it later (`set_defer_divmod`).
        if matches!(op, BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu) && !self.defer_divmod {
            if let Some(v) = super::super::magic::lower_divmod(self, op, lhs, rhs_imm, 64) {
                return v;
            }
            let rhs = self.imm(rhs_imm);
            return self.binop(op, lhs, rhs);
        }
        let identity = match op {
            BinOp::Add | BinOp::Sub | BinOp::Or | BinOp::Xor => rhs_imm == 0,
            BinOp::Shl | BinOp::Shr | BinOp::Shru => rhs_imm == 0,
            BinOp::Mul => rhs_imm == 1,
            BinOp::And => rhs_imm == -1,
            _ => false,
        };
        if identity {
            return lhs;
        }
        let zero_collapses = matches!(op, BinOp::Mul | BinOp::And) && rhs_imm == 0;
        if zero_collapses {
            return self.imm(0);
        }
        // Canonicalize the signed sign-narrow idiom `Shl K; Shr K`
        // (arithmetic right shift) into one `Inst::Extend`. The pair
        // truncates to `64 - K` bits and sign-extends back; for the
        // load-kind widths it is exactly `sxtw`/`sxth`/`sxtb`. A typed
        // node lets the redundant-extend pass and the per-arch emit
        // reason about width directly instead of pattern-matching the
        // shift pair at allocation time.
        if op == BinOp::Shr
            && let Some(kind) = sign_narrow_kind(rhs_imm)
            && let Some(&Inst::BinopI {
                op: BinOp::Shl,
                lhs: inner,
                rhs_imm: shl_k,
            }) = self.func.insts.get(lhs as usize)
            && shl_k == rhs_imm
        {
            return self.extend(inner, kind);
        }
        // Mul by a positive power of two collapses to a left shift.
        // Two's-complement arithmetic makes `x * 2^K` and `x << K`
        // produce the same 64-bit bit pattern for signed and
        // unsigned operands alike. The shift form lowers to a
        // single-cycle instruction on every target (`lsl` on
        // AArch64, `shl` on x86_64) instead of the multi-cycle
        // `mul` / `imul`. K is bounded by 62 so the i64 stays
        // positive and the shift amount stays inside the 6-bit
        // encoding the per-arch BinopI emit accepts.
        if op == BinOp::Mul && rhs_imm > 0 && (rhs_imm as u64).is_power_of_two() {
            let k = rhs_imm.trailing_zeros() as i64;
            if k < 64 {
                return self.binop_imm(BinOp::Shl, lhs, k);
            }
        }
        // `And` with a mask whose low N bits are all set is a
        // no-op when the lhs is an unsigned-narrow load that
        // already zero-extended to 64 bits: a U8/U16/U32 load
        // clears the top 64-N bits, so ANDing back through a
        // mask that covers those low bits preserves the value.
        // Surfaces from `(u8/u16/u32) == 0` after the C99
        // 6.3.1.1 integer promotion's implicit cast.
        if op == BinOp::And {
            let load_width = match self.func.insts.get(lhs as usize) {
                Some(Inst::Load {
                    kind: LoadKind::U8, ..
                })
                | Some(Inst::LoadLocal {
                    disp: 0,
                    kind: LoadKind::U8,
                    ..
                })
                | Some(Inst::LoadIndexed {
                    kind: LoadKind::U8, ..
                }) => Some(8u32),
                Some(Inst::Load {
                    kind: LoadKind::U16,
                    ..
                })
                | Some(Inst::LoadLocal {
                    disp: 0,
                    kind: LoadKind::U16,
                    ..
                })
                | Some(Inst::LoadIndexed {
                    kind: LoadKind::U16,
                    ..
                }) => Some(16u32),
                Some(Inst::Load {
                    kind: LoadKind::U32,
                    ..
                })
                | Some(Inst::LoadLocal {
                    disp: 0,
                    kind: LoadKind::U32,
                    ..
                })
                | Some(Inst::LoadIndexed {
                    kind: LoadKind::U32,
                    ..
                }) => Some(32u32),
                _ => None,
            };
            if let Some(width) = load_width {
                let coverage_mask: u64 = if width >= 64 { !0 } else { (1u64 << width) - 1 };
                if (rhs_imm as u64) & coverage_mask == coverage_mask {
                    return lhs;
                }
            }
        }
        if let Some(&Inst::BinopI {
            op: inner_op,
            lhs: inner_lhs,
            rhs_imm: inner_imm,
        }) = self.func.insts.get(lhs as usize)
        {
            let folded: Option<(BinOp, i64)> = match (inner_op, op) {
                (BinOp::Add, BinOp::Add) => Some((BinOp::Add, inner_imm.wrapping_add(rhs_imm))),
                (BinOp::Add, BinOp::Sub) => Some((BinOp::Add, inner_imm.wrapping_sub(rhs_imm))),
                (BinOp::Sub, BinOp::Add) => Some((BinOp::Add, rhs_imm.wrapping_sub(inner_imm))),
                (BinOp::Sub, BinOp::Sub) => Some((BinOp::Sub, inner_imm.wrapping_add(rhs_imm))),
                (BinOp::And, BinOp::And) => Some((BinOp::And, inner_imm & rhs_imm)),
                (BinOp::Or, BinOp::Or) => Some((BinOp::Or, inner_imm | rhs_imm)),
                (BinOp::Xor, BinOp::Xor) => Some((BinOp::Xor, inner_imm ^ rhs_imm)),
                _ => None,
            };
            if let Some((folded_op, folded_imm)) = folded {
                return self.binop_imm(folded_op, inner_lhs, folded_imm);
            }
        }
        let key = PureKey::BinopI { op, lhs, rhs_imm };
        if let Some(cached) = self.lookup_pure(key) {
            return cached;
        }
        let id = self.push(Inst::BinopI { op, lhs, rhs_imm });
        self.pure_cache.insert(key, id);
        id
    }

    /// `Inst::Fma` -- fused multiply-add `(neg_product ? -(a*b) : a*b)
    /// + (neg_addend ? -c : c)`, rounded once. Emitted for an explicit
    /// `fma` / `fmaf` intrinsic call; the optimizer's contraction pass
    /// produces the same node directly from a multiply feeding an
    /// add/sub. The caller marks the result f32 for `fmaf`.
    pub fn fma(
        &mut self,
        a: ValueId,
        b: ValueId,
        c: ValueId,
        neg_product: bool,
        neg_addend: bool,
    ) -> ValueId {
        self.push(Inst::Fma {
            a,
            b,
            c,
            neg_product,
            neg_addend,
        })
    }

    /// `v` as a value that the source language guarantees not to be zero
    /// from here on ([`Inst::NonZero`]).
    pub fn nonzero(&mut self, v: ValueId) -> ValueId {
        match self.func.insts[v as usize] {
            Inst::NonZero(_) | Inst::LocalAddr(_) => v,
            _ => self.push(Inst::NonZero(v)),
        }
    }

    /// `Inst::Neg` -- two's-complement negation of the full 64-bit
    /// value, wrapping. A constant operand folds the same way.
    /// CSE-eligible.
    pub fn neg(&mut self, v: ValueId) -> ValueId {
        if let Some(k) = self.peek_imm(v)
            && !self.is_f32(v)
        {
            return self.imm(k.wrapping_neg());
        }
        let key = PureKey::Neg(v);
        if let Some(cached) = self.lookup_pure(key) {
            return cached;
        }
        let id = self.push(Inst::Neg(v));
        self.pure_cache.insert(key, id);
        id
    }

    /// `Inst::Fneg`. Pure value; same input -> same output bit
    /// pattern. CSE-eligible. A constant operand folds: IEEE 754
    /// negation flips the sign bit, exactly for every value.
    pub fn fneg(&mut self, v: ValueId) -> ValueId {
        if let Some(&Inst::Imm(k)) = self.func.insts.get(v as usize) {
            return if self.is_f32(v) {
                self.imm_f32(k as u32 ^ 0x8000_0000)
            } else {
                self.imm(k ^ i64::MIN)
            };
        }
        let key = PureKey::Fneg(v);
        if let Some(cached) = self.lookup_pure(key) {
            return cached;
        }
        let id = self.push(Inst::Fneg(v));
        self.pure_cache.insert(key, id);
        id
    }

    /// `Inst::Extend` -- sign-extend the low `kind`-width bits of
    /// `value` to 64 bits. `kind` is a signed narrow load kind
    /// (`I8`, `I16`, `I32`). A constant operand folds to the
    /// sign-extended constant. See [`Inst::Extend`].
    pub fn extend(&mut self, value: ValueId, kind: LoadKind) -> ValueId {
        self.extend_marked(value, kind, false)
    }

    /// [`Self::extend`] carrying the `nsw` mark of [`Inst::Extend`]. A
    /// cached copy keeps the conjunction of the two marks.
    pub fn extend_marked(&mut self, value: ValueId, kind: LoadKind, nsw: bool) -> ValueId {
        let bits = match kind {
            LoadKind::I8 => 8,
            LoadKind::I16 => 16,
            LoadKind::I32 => 32,
            _ => 64,
        };
        if bits < 64
            && let Some(k) = self.peek_imm(value)
        {
            let shift = 64 - bits;
            return self.imm((k << shift) >> shift);
        }
        let key = PureKey::Extend { value, kind };
        if let Some(cached) = self.lookup_pure(key) {
            if let Some(Inst::Extend { nsw: mark, .. }) = self.func.insts.get_mut(cached as usize) {
                *mark &= nsw;
            }
            return cached;
        }
        let id = self.push(Inst::Extend { value, kind, nsw });
        self.pure_cache.insert(key, id);
        id
    }

    /// `Inst::Bswap` -- reverse the low `width` bytes of `value`,
    /// zero-extended. A constant operand folds. CSE-eligible.
    pub fn bswap(&mut self, value: ValueId, width: u8) -> ValueId {
        if let Some(k) = self.peek_imm(value) {
            return self.imm(crate::badc_codegen::ir::eval::eval_bswap(k, width));
        }
        let key = PureKey::Bswap { value, width };
        if let Some(cached) = self.lookup_pure(key) {
            return cached;
        }
        let id = self.push(Inst::Bswap { value, width });
        self.pure_cache.insert(key, id);
        id
    }

    /// `Inst::BitCount` -- the `op` count over the low `width` bytes of
    /// `value`. A constant operand folds. CSE-eligible.
    pub fn bit_count(&mut self, op: BitCountOp, value: ValueId, width: u8) -> ValueId {
        if let Some(k) = self.peek_imm(value) {
            return self.imm(crate::badc_codegen::ir::eval::eval_bit_count(op, k, width));
        }
        let key = PureKey::BitCount { op, value, width };
        if let Some(cached) = self.lookup_pure(key) {
            return cached;
        }
        let id = self.push(Inst::BitCount { op, value, width });
        self.pure_cache.insert(key, id);
        id
    }

    /// `Inst::FpCast`. Pure value; same input + same kind ->
    /// same output. CSE-eligible. The f32-ness of the result is set
    /// from `kind`: `F64ToF32` and `IntToFp`-to-float callers mark via
    /// the dedicated [`Self::fp_narrow_to_f32`] / [`Self::mark_f32`] helpers;
    /// `F32ToF64` clears it.
    pub fn fp_cast(&mut self, kind: FpCastKind, value: ValueId) -> ValueId {
        let key = PureKey::FpCast {
            kind,
            value,
            f32: false,
        };
        if let Some(cached) = self.lookup_pure(key) {
            return cached;
        }
        let id = self.push(Inst::FpCast { kind, value });
        self.pure_cache.insert(key, id);
        id
    }

    /// A float truncated to `int`, in a language that defines the conversion
    /// only where the value fits (C17 6.3.1.4p1), as the mark of the extension
    /// states. A conversion to a wider type and from there to `int` drops the
    /// upper bits, and takes [`Self::extend`].
    pub fn fp_to_fitting_int(&mut self, value: ValueId) -> ValueId {
        let v = self.fp_cast(FpCastKind::FpToInt, value);
        self.extend_marked(v, LoadKind::I32, true)
    }

    /// `Inst::FpCast` producing a single-precision result. Used for the
    /// direct `int -> float` conversion (C99 6.3.1.4): the per-arch emit
    /// picks the single-precision converter (`scvtf s` / `cvtsi2ss`) from
    /// the value's f32 marker, so no `double`-then-narrow pair is built.
    /// Keyed apart from the f64-producing [`Self::fp_cast`].
    pub fn fp_cast_to_f32(&mut self, kind: FpCastKind, value: ValueId) -> ValueId {
        let key = PureKey::FpCast {
            kind,
            value,
            f32: true,
        };
        if let Some(cached) = self.lookup_pure(key) {
            return cached;
        }
        let id = self.push(Inst::FpCast { kind, value });
        self.pure_cache.insert(key, id);
        self.mark_f32(id)
    }

    /// Widen a single-precision value to double (C99 6.3.1.5). If
    /// `value` is not actually f32 (already double), returns it
    /// unchanged. The result is double (not f32-marked).
    pub fn fp_widen_to_f64(&mut self, value: ValueId) -> ValueId {
        if !self.is_f32(value) {
            return value;
        }
        self.fp_cast(FpCastKind::F32ToF64, value)
    }

    /// Narrow a double-precision value to single (C99 6.3.1.5). If
    /// `value` is already f32, returns it unchanged. The result is
    /// f32-marked.
    pub fn fp_narrow_to_f32(&mut self, value: ValueId) -> ValueId {
        if self.is_f32(value) {
            return value;
        }
        let id = self.fp_cast(FpCastKind::F64ToF32, value);
        self.mark_f32(id)
    }

    /// `Inst::Call` -- direct user-function call (see `cross_call`).
    pub fn call(
        &mut self,
        target_pc: usize,
        args: Vec<ValueId>,
        fixed_args: usize,
        fp_return: bool,
        fp_arg_mask: crate::badc_codegen::ir::FpMask,
        callee_conv: crate::badc_codegen::target::CallConv,
    ) -> ValueId {
        self.cross_call();
        let pack = core::mem::take(&mut self.pack_next_call);
        self.push(Inst::Call {
            target_pc,
            call: CallOperands {
                args,
                fixed_args,
                callee_variadic: false,
                fp_return,
                fp_arg_mask,
                low_word_args: 0,
                arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                extra_arg_widths: Default::default(),
                ret_type_tag: None,
                callee_conv,
                arg_aggs: Default::default(),
                ret_agg: None,
                ret_slot_local: 0,
                parts: Vec::new(),
                pack,
                must_tail: false,
                on_panic: Default::default(),
                cells_around: 0,
            }
            .into(),
        })
    }

    /// `Inst::Call` whose `target_pc` is 0 because the callee
    /// lives in another translation unit. Records the parser-
    /// symbol index in `extern_call_refs` so the linker can
    /// resolve to the merged ent_pc after symbol unification.
    pub fn call_extern(
        &mut self,
        sym_idx: u32,
        args: Vec<ValueId>,
        fixed_args: usize,
        fp_return: bool,
        fp_arg_mask: crate::badc_codegen::ir::FpMask,
        callee_conv: crate::badc_codegen::target::CallConv,
    ) -> ValueId {
        self.cross_call();
        let pack = core::mem::take(&mut self.pack_next_call);
        let v = self.push(Inst::Call {
            target_pc: 0,
            call: CallOperands {
                args,
                fixed_args,
                callee_variadic: false,
                fp_return,
                fp_arg_mask,
                low_word_args: 0,
                arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                extra_arg_widths: Default::default(),
                ret_type_tag: None,
                callee_conv,
                arg_aggs: Default::default(),
                ret_agg: None,
                ret_slot_local: 0,
                parts: Vec::new(),
                pack,
                must_tail: false,
                on_panic: Default::default(),
                cells_around: 0,
            }
            .into(),
        });
        self.func.extern_call_refs.push((v, sym_idx));
        v
    }

    /// `Inst::CallIndirect` -- function-pointer call.
    #[allow(clippy::too_many_arguments)]
    pub fn call_indirect(
        &mut self,
        target: ValueId,
        args: Vec<ValueId>,
        callee_variadic: bool,
        fixed_args: usize,
        fp_return: bool,
        fp_arg_mask: crate::badc_codegen::ir::FpMask,
        callee_conv: crate::badc_codegen::target::CallConv,
    ) -> ValueId {
        self.cross_call();
        let pack = core::mem::take(&mut self.pack_next_call);
        self.push(Inst::CallIndirect {
            target,
            call: CallOperands {
                args,
                fixed_args,
                callee_variadic,
                fp_return,
                fp_arg_mask,
                low_word_args: 0,
                arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                extra_arg_widths: Default::default(),
                ret_type_tag: None,
                callee_conv,
                arg_aggs: Default::default(),
                ret_agg: None,
                ret_slot_local: 0,
                parts: Vec::new(),
                pack,
                must_tail: false,
                on_panic: Default::default(),
                cells_around: 0,
            }
            .into(),
        })
    }

    /// `Inst::Mcpy` -- whole-struct / aggregate memory copy of
    /// `size` bytes from `src` to `dst`. Used by the AST walker's
    /// `LocalInit::Aggregate` lowering when a brace-list
    /// initializer's bytes were staged in `.data`. `align` is the
    /// alignment both endpoints satisfy. dst may alias any escaped
    /// local; invalidate the CSE cache.
    pub fn mcpy(&mut self, dst: ValueId, src: ValueId, size: i64, align: u32) -> ValueId {
        self.local_cache.clear();
        self.push(Inst::Mcpy {
            dst,
            src,
            size,
            align,
        })
    }

    /// `Inst::Mzero` -- zero `size` bytes at `dst`.
    pub fn mzero(&mut self, dst: ValueId, size: i64, align: u32) -> ValueId {
        self.local_cache.clear();
        self.push(Inst::Mzero { dst, size, align })
    }

    /// `Inst::Udiv128`, folded when all three operands are constants.
    pub fn udiv128(&mut self, hi: ValueId, lo: ValueId, divisor: ValueId) -> ValueId {
        if let (Some(h), Some(l), Some(d)) =
            (self.peek_imm(hi), self.peek_imm(lo), self.peek_imm(divisor))
            && let Some(q) = crate::badc_codegen::ir::eval::udiv128(h, l, d)
        {
            return self.imm(q);
        }
        self.push(Inst::Udiv128 { hi, lo, divisor })
    }

    /// `Inst::AtomicRmw` -- atomic read-modify-write on the `width`-byte
    /// object at `addr` (C11 7.17.7) carrying `order`. Returns the inst's
    /// id; its value is the object's prior contents. Atomics are not pure
    /// and must not be CSE'd, and they write through `addr` (which may
    /// alias an escaped local), so the CSE cache is invalidated.
    pub fn atomic_rmw(
        &mut self,
        op: AtomicRmwOp,
        addr: ValueId,
        value: ValueId,
        width: u8,
        order: MemOrder,
    ) -> ValueId {
        self.local_cache.clear();
        self.push(Inst::AtomicRmw {
            op,
            addr,
            value,
            width,
            order,
        })
    }

    /// `Inst::AtomicLoad` -- atomic load of the `width`-byte object at
    /// `addr` (C11 7.17.7.2), zero-extended. Not pure and, for an order
    /// above relaxed, an ordering point later loads may not move above,
    /// so the CSE cache is invalidated.
    pub fn atomic_load(&mut self, addr: ValueId, width: u8, order: MemOrder) -> ValueId {
        self.local_cache.clear();
        self.push(Inst::AtomicLoad { addr, width, order })
    }

    /// `Inst::AtomicStore` -- atomic store of the low `width` bytes of
    /// `value` to `addr` (C11 7.17.7.1). Writes through `addr`, so the
    /// CSE cache is invalidated.
    pub fn atomic_store(
        &mut self,
        addr: ValueId,
        value: ValueId,
        width: u8,
        order: MemOrder,
    ) -> ValueId {
        self.local_cache.clear();
        self.push(Inst::AtomicStore {
            addr,
            value,
            width,
            order,
        })
    }

    /// `Inst::AtomicCas` -- atomic compare-and-exchange on the
    /// `width`-byte object at `addr` (C11 7.17.7.4) carrying `order`.
    /// Returns the inst's id; its value is the prior contents,
    /// zero-extended. Writes through `addr`, so the CSE cache is
    /// invalidated.
    pub fn atomic_cas(
        &mut self,
        addr: ValueId,
        expected: ValueId,
        desired: ValueId,
        width: u8,
        order: MemOrder,
    ) -> ValueId {
        self.local_cache.clear();
        self.push(Inst::AtomicCas {
            addr,
            expected,
            desired,
            width,
            order,
        })
    }

    /// `Inst::AtomicCas16` on the 16-byte object at `addr`, comparand and
    /// replacement at the addresses `expected` and `desired`. Its value is
    /// whether it matched. Writes through `addr` and `expected`, so the CSE
    /// cache is invalidated.
    pub fn atomic_cas16(
        &mut self,
        addr: ValueId,
        expected: ValueId,
        desired: ValueId,
        order: MemOrder,
    ) -> ValueId {
        self.local_cache.clear();
        self.push(Inst::AtomicCas16 {
            addr,
            expected,
            desired,
            order,
        })
    }

    /// `Inst::Intrinsic` -- compiler-builtin (alloca / setjmp /
    /// longjmp / va_*). The `kind` is the discriminant from
    /// `crate::badc_codegen::op::Intrinsic`; the per-arch SSA emit reads it
    /// to pick the right lowering. Conservative: invalidate the
    /// CSE cache -- setjmp / longjmp move control across the
    /// block, va_start / va_arg may write through caller buffers.
    /// `Inst::Simd` -- one x86 SIMD instruction. Writes through the
    /// destination address in `args[0]`, so the local caches are cleared.
    pub fn vec_binop(
        &mut self,
        (op, lane, bytes): (BinOp, crate::badc_codegen::ir::VecLane, u8),
        lhs: ValueId,
        rhs: ValueId,
    ) -> ValueId {
        self.push(Inst::VecBinop {
            op,
            lane,
            bytes,
            lhs,
            rhs,
        })
    }

    /// `Inst::SimdVal` of row `op`, which reads and writes no memory.
    pub fn simd_val(&mut self, op: u32, imm: Option<u8>, args: Vec<ValueId>) -> ValueId {
        self.push(Inst::SimdVal { op, imm, args })
    }

    pub fn simd(&mut self, op: u32, imm: Option<u8>, args: Vec<ValueId>) -> ValueId {
        self.local_cache.clear();
        self.push(Inst::Simd { op, imm, args })
    }

    pub fn intrinsic(&mut self, kind: i64, args: Vec<ValueId>) -> ValueId {
        self.local_cache.clear();
        let id = self.push(Inst::Intrinsic { kind, args });
        if super::reg_alloc::is_setjmp_barrier(&self.func.insts[id as usize]) {
            self.func.has_returns_twice_call = true;
        }
        id
    }

    /// `Inst::InlineAsm` -- GNU C extended asm with operands. The block
    /// carries the template and constraints; `args` is parallel to its
    /// operands (an output's destination address, an input's value).
    /// Conservative like a call: clear the CSE cache, since the asm may
    /// write through the output addresses or (with a `"memory"` clobber)
    /// order surrounding accesses.
    pub fn inline_asm(
        &mut self,
        asm: alloc::boxed::Box<crate::badc_codegen::ir::AsmBlock>,
        args: Vec<ValueId>,
    ) -> ValueId {
        self.local_cache.clear();
        self.push(Inst::InlineAsm { asm, args })
    }

    /// `asm goto`: push the `Inst::InlineAsm` as the block's last
    /// instruction and close the block with `Terminator::AsmGoto`.
    /// `targets[0]` is the fall-through block; entries 1.. are the
    /// label targets in label-list order.
    pub fn asm_goto(
        &mut self,
        asm: alloc::boxed::Box<crate::badc_codegen::ir::AsmBlock>,
        args: Vec<ValueId>,
        targets: alloc::vec::Vec<BlockId>,
    ) {
        self.local_cache.clear();
        let _ = self.push(Inst::InlineAsm { asm, args });
        let table = self.func.jump_tables.len() as u32;
        self.func.jump_tables.push(targets);
        self.close(Terminator::AsmGoto { table });
    }

    /// Says what a panic does at the call just pushed.
    pub fn set_on_panic(&mut self, on_panic: crate::badc_codegen::ir::OnPanic) {
        if let Some(call) = self
            .func
            .insts
            .last_mut()
            .and_then(|i| i.call_operands_mut())
        {
            call.on_panic = on_panic;
        }
    }

    /// Gives the call just pushed, the last instruction of the block, a cleanup, and goes on
    /// where the call returns.
    pub fn clean_up(&mut self, cleanup: BlockId) {
        self.set_on_panic(crate::badc_codegen::ir::OnPanic::CleansUp);
        let normal = self.new_block();
        self.close(Terminator::Invoke { normal, cleanup });
        self.switch_to(normal);
    }

    /// Record that the function calls a returns-twice function (the
    /// setjmp family / vfork). See
    /// [`FunctionSsa::has_returns_twice_call`].
    pub fn mark_returns_twice(&mut self) {
        self.func.has_returns_twice_call = true;
    }

    /// Reserve a fresh per-function 8-byte stack slot for the
    /// walker (short-circuit merge, ternary spill, etc.) and
    /// return its c5-style negative offset (`-N` for the Nth
    /// slot). Used as a phi substitute since the SSA model
    /// carries values through a single accumulator + block-
    /// exit-acc rather than explicit phi instructions.
    pub fn alloc_synthetic_local(&mut self) -> i64 {
        self.func.locals += 1;
        -self.func.locals - self.parent_frame.as_ref().map_or(0, |p| p.slot_base)
    }

    /// Reserve `ceil(size/8)` contiguous 8-byte slots, at least one, and
    /// return the base (most-negative) slot, whose address is the lowest of
    /// the group. A whole-struct `Mcpy` from that address covers the
    /// reserved bytes. Used for an aggregate temporary; an `align` above
    /// the slot's 8 bytes places it in the over-aligned region.
    pub fn alloc_synthetic_struct(&mut self, size: i64, align: i64) -> i64 {
        let nslots = (size / 8 + i64::from(size % 8 != 0)).max(1);
        self.func.locals += nslots - 1;
        let base = self.alloc_synthetic_local();
        // Record the multi-cell range so slot coalescing reserves the
        // interior cells, which carry no instruction reference.
        self.add_multi_cell(base, nslots);
        if align > 8 {
            self.add_region_member(base, align, nslots * 8);
        }
        base
    }

    /// The value of a call of `callee`, with the operands [`Self::call_ext`] takes.
    pub fn call_c(
        &mut self,
        callee: CCallee,
        args: Vec<ValueId>,
        fp_arg_mask: crate::badc_codegen::ir::FpMask,
        fp_return: bool,
    ) -> ValueId {
        self.c_call(callee, args, fp_arg_mask, fp_return).value
    }

    /// [`Self::call_c`] for a caller that describes the call further.
    pub fn c_call(
        &mut self,
        callee: CCallee,
        args: Vec<ValueId>,
        fp_arg_mask: crate::badc_codegen::ir::FpMask,
        fp_return: bool,
    ) -> CCall {
        use crate::badc_codegen::ReturnExt;
        let (pc, fixed, ret, ret_tag, widths) = match callee {
            CCallee::Binding(idx) => {
                let call = self.call_ext(idx, args, fp_arg_mask, fp_return);
                return CCall { call, value: call };
            }
            CCallee::External {
                pc,
                fixed,
                ret,
                ret_tag,
                widths,
            } => (pc, fixed, ret, ret_tag, widths),
        };
        let n = args.len();
        let conv = crate::badc_codegen::target::CallConv::Target;
        let call = self.call(pc, args, n, fp_return, fp_arg_mask, conv);
        if widths != crate::badc_codegen::ir::ArgWidths::default() {
            self.set_call_arg_widths(call, widths);
        }
        if let Some(fixed) = fixed {
            self.set_call_variadic(call, fixed);
        }
        self.set_call_ret_type_tag(call, Some(ret_tag));
        let value = match ret {
            ReturnExt::None => call,
            ReturnExt::Sign8 => self.extend(call, LoadKind::I8),
            ReturnExt::Sign16 => self.extend(call, LoadKind::I16),
            ReturnExt::Sign32 => self.extend(call, LoadKind::I32),
            ReturnExt::Zero8 => self.binop_imm(BinOp::And, call, 0xff),
            ReturnExt::Zero16 => self.binop_imm(BinOp::And, call, 0xffff),
            ReturnExt::Zero32 => self.binop_imm(BinOp::And, call, 0xffff_ffff),
        };
        CCall { call, value }
    }

    /// `Inst::CallExt` -- libc / external call (see `cross_call`).
    pub fn call_ext(
        &mut self,
        binding_idx: i64,
        args: Vec<ValueId>,
        fp_arg_mask: crate::badc_codegen::ir::FpMask,
        fp_return: bool,
    ) -> ValueId {
        self.cross_call();
        let pack = core::mem::take(&mut self.pack_next_call);
        self.push(Inst::CallExt {
            binding_idx,
            call: CallOperands {
                args,
                fp_arg_mask,
                low_word_args: 0,
                arg_widths: crate::badc_codegen::ir::ArgWidths::default(),
                fp_return,
                arg_aggs: Default::default(),
                ret_agg: None,
                ret_slot_local: 0,
                pack,
                must_tail: false,
                on_panic: Default::default(),
                ..Default::default()
            }
            .into(),
        })
    }

    /// Close the current block with `Terminator::Jmp`.
    pub fn jmp(&mut self, target: BlockId) {
        self.close(Terminator::Jmp(target));
    }

    /// Close the current block with `Terminator::Bz`. `cond` is the
    /// value tested; control transfers to `target` when zero, else
    /// falls through to `fall_through`.
    pub fn branch_zero(&mut self, cond: ValueId, target: BlockId, fall_through: BlockId) {
        self.predict(false);
        self.close(Terminator::Bz {
            cond,
            target,
            fall_through,
        });
    }

    /// Close the current block with `Terminator::Bnz`.
    pub fn branch_nonzero(&mut self, cond: ValueId, target: BlockId, fall_through: BlockId) {
        self.predict(true);
        self.close(Terminator::Bnz {
            cond,
            target,
            fall_through,
        });
    }

    /// Close the current block with a `Terminator::Return` of `value`.
    pub fn return_(&mut self, value: ValueId) {
        self.close(Terminator::Return(Some(value)));
    }

    /// Close the current block with a `Terminator::Return` of no value.
    pub fn return_none(&mut self) {
        self.close(Terminator::Return(None));
    }

    /// Close the current block with `Terminator::Unreachable`: the
    /// block's last real instruction diverges (a `_Noreturn` call), so
    /// control cannot fall off its end (C11 6.7.4p8). Unlike a sealing
    /// `return`, this is not counted as a return path by the inliner and
    /// lowers to a trap.
    pub fn unreachable(&mut self) {
        self.close(Terminator::Unreachable);
    }

    /// Close the current block with `Terminator::TailExt`. Used
    /// by parser-emitted sys-trampolines whose body is a single
    /// `jmp [iat]` host instruction. The caller's own argument
    /// setup owns the host ABI; the trampoline itself doesn't
    /// touch the stack.
    pub fn tail_ext(&mut self, binding_idx: i64) {
        self.close(Terminator::TailExt(binding_idx));
    }

    /// True if a block is currently open (the caller can still
    /// emit instructions or close it). False between a
    /// terminator and the next `switch_to`. Used by the AST
    /// walker to decide whether to synthesize a fallthrough
    /// terminator at function-end.
    pub fn is_block_open(&self) -> bool {
        self.current.is_some()
    }

    pub fn current_block(&self) -> Option<BlockId> {
        self.current
    }

    /// Close every block that's still open with a synthetic
    /// `return 0` terminator. Called by the AST walker at
    /// function-end to absorb dead blocks left behind by
    /// pre-allocated branch / loop targets that no flow ever
    /// reached. Without this, `finish()` would panic on an open
    /// block; the synthetic return is unreachable in practice
    /// but keeps the SSA well-formed. It has no value in a function
    /// that returns none.
    pub fn close_dead_blocks(&mut self) {
        let mut ends = self.block_terminators.iter();
        let is_void = ends.any(|t| matches!(t, Some((Terminator::Return(None), _))));
        let n = self.block_terminators.len();
        for i in 0..n {
            if self.block_terminators[i].is_none() {
                self.switch_to(i as BlockId);
                if is_void {
                    self.return_none();
                } else {
                    let zero = self.imm(0);
                    self.return_(zero);
                }
            }
        }
    }

    /// The truth `__builtin_expect` predicts for the condition of the
    /// conditional branch closing the current block.
    pub fn expect(&mut self, truthy: Option<bool>) {
        self.expected = truthy;
    }

    fn predict(&mut self, nonzero: bool) {
        if let (Some(truthy), Some(b)) = (self.expected, self.current)
            && let Some(arm) = self.func.predicted.get_mut(b as usize)
        {
            *arm = Some(crate::badc_codegen::ir::Arm::taken(nonzero, truthy));
        }
    }

    fn close(&mut self, term: Terminator) {
        self.expected = None;
        let id = self
            .current
            .expect("SsaBuilder: close called with no active block");
        let idx = id as usize;
        debug_assert!(
            self.block_terminators[idx].is_none(),
            "SsaBuilder: block {idx} already terminated",
        );
        let mut succ = core::mem::take(&mut self.succ_scratch);
        let f = &self.func;
        super::mem2reg::successors_into(&term, &f.computed_goto_targets, &f.jump_tables, &mut succ);
        for s in succ.drain(..) {
            self.branch_targets[s as usize] = true;
        }
        self.succ_scratch = succ;
        self.block_terminators[idx] = Some((term, self.cur_src));
        self.block_ends[idx] = self.func.insts.len() as u32;
        self.current = None;
    }

    /// Finalize the builder and return the populated [`FunctionSsa`].
    /// Panics if any block was opened but not terminated.
    ///
    /// Block ranges come from the `block_starts` / `block_ends`
    /// pair recorded by `switch_to` / `close` respectively. The
    /// previous derived-from-next-start scheme produced overlapping
    /// or negative ranges when a nested control structure (`if`
    /// inside `do { ... } while (0)`) caused blocks to be filled
    /// out of ID order: an early-allocated block id finishes
    /// after a later-allocated block's `switch_to` re-anchors its
    /// own start, so the ID-pair-walk loses track of where each
    /// block actually lives in the flat inst vector.
    pub fn finish(mut self) -> FunctionSsa {
        let n = self.block_starts.len();
        let mut blocks: Vec<Block> = Vec::with_capacity(n);
        for i in 0..n {
            let start = self.block_starts[i];
            let end = self.block_ends[i];
            debug_assert!(
                end >= start,
                "SsaBuilder: block {i} has end {end} < start {start}",
            );
            let (terminator, term_src) = self.block_terminators[i]
                .unwrap_or_else(|| panic!("SsaBuilder: block {i} finished without a terminator"));
            blocks.push(Block {
                start_pc: 0,
                term_src,
                inst_range: start..end,
                terminator,
            });
        }
        self.func.blocks = blocks.into();
        #[cfg(debug_assertions)]
        for b in self.func.blocks.iter() {
            let f = &self.func;
            for s in
                super::mem2reg::successors(&b.terminator, &f.computed_goto_targets, &f.jump_tables)
            {
                debug_assert!(
                    self.branch_targets[s as usize],
                    "SsaBuilder: block {s} branched to unrecorded"
                );
            }
        }
        crate::badc_codegen::asm::resolve_any_operands(&mut self.func);
        if self.func.seh_scopes.is_empty() {
            self.func.block_seh.clear();
        } else {
            // A handler is a second entry into the frame, as a setjmp return
            // is: the passes that gate on one keep out of the regions.
            self.func.has_returns_twice_call = true;
        }
        self.func
    }
}

/// Map the right-shift amount `K` of a signed sign-narrow `Shl K;
/// Shr K` pair to the equivalent `Inst::Extend` kind: `K = 64 -
/// width_bits`, so 32 -> I32, 48 -> I16, 56 -> I8. Other amounts are
/// genuine shifts (or sub-word bitfield extractions) and are left
/// alone.
pub fn sign_narrow_kind(k: i64) -> Option<LoadKind> {
    match k {
        32 => Some(LoadKind::I32),
        48 => Some(LoadKind::I16),
        56 => Some(LoadKind::I8),
        _ => None,
    }
}

/// Evaluate `(k1 op k2)` for two known constants; `None` keeps the
/// runtime instruction. The arithmetic and the undefined /
/// floating-point refusals are `crate::badc_codegen::ir::eval::fold_binop`'s. Refused on top
/// of those, for want of a `BinopI` form: `Mulh` / `Mulhu`, built only
/// register-register by the constant-divide lowering, and a rotate
/// count outside 0..64.
pub(crate) fn fold_int_binop_imm(op: BinOp, k1: i64, k2: i64) -> Option<i64> {
    match op {
        BinOp::Mulh | BinOp::Mulhu => None,
        BinOp::Ror if !(0..64).contains(&k2) => None,
        BinOp::Ror32 if !(0..32).contains(&k2) => None,
        _ => crate::badc_codegen::ir::eval::fold_binop(op, k1, k2),
    }
}

/// Emitting side of the shared constant-divide lowering.
impl super::super::magic::DivSink for SsaBuilder {
    type Val = ValueId;

    fn imm(&mut self, k: i64) -> ValueId {
        SsaBuilder::imm(self, k)
    }

    fn binop(&mut self, op: BinOp, lhs: ValueId, rhs: ValueId) -> ValueId {
        SsaBuilder::binop(self, op, lhs, rhs)
    }

    fn binop_imm(&mut self, op: BinOp, lhs: ValueId, rhs: i64) -> ValueId {
        SsaBuilder::binop_imm(self, op, lhs, rhs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_c_calls_keep_the_declared_return_type_on_every_target() {
        use crate::badc_codegen::{Target, ir::FpMask, types};
        for target in Target::ALL {
            for tag in [
                None,
                Some(types::size_t_ty(target)),
                Some(types::void_ptr_ty()),
            ] {
                let mut b = SsaBuilder::hand_built(0, 0, false);
                let callee = CCallee::external(1, None, tag, target);
                let value = b.call_c(callee, Vec::new(), FpMask::EMPTY, false);
                b.return_(value);
                let f = b.finish();
                let Inst::Call { call, .. } = &f.insts[0] else {
                    panic!("expected direct C call");
                };
                assert_eq!(
                    call.ret_type_tag,
                    Some(tag.unwrap_or_else(types::void_ty)),
                    "{target:?}"
                );
            }
        }
    }

    /// The value of a call with a narrow result is what widens it. The operands are the call's.
    #[test]
    fn a_c_call_with_a_narrow_result_has_the_widths_of_the_prototype() {
        use crate::badc_codegen::{Target, ir::FpMask, types};
        let (int, ptr) = (types::Ty::Int as i64, types::void_ptr_ty());
        for (target, width) in [(Target::Wasm32, 4), (Target::Wasm64, 8)] {
            let mut b = SsaBuilder::hand_built(0, 0, false);
            let args = alloc::vec![b.imm(1), b.imm(2), b.imm(3)];
            let callee = CCallee::prototyped(1, &[ptr, int], int, true, target);
            let c = b.c_call(callee, args, FpMask::EMPTY, false);
            assert_ne!(c.call, c.value);
            let widths = |b: &SsaBuilder| {
                let call = b.func.insts[c.call as usize].call_operands();
                [0, 1, 2].map(|i| call.expect("a call").arg_width_bytes(i))
            };
            assert_eq!(widths(&b), [width, 4, 8]);
            let mut own = crate::badc_codegen::ir::ArgWidths::default();
            own.set(2, 4);
            b.set_call_arg_widths(c.call, own);
            assert_eq!(widths(&b), [8, 8, 4]);
        }
    }

    /// The `BinopI` divisions and remainders of `func`.
    fn divmod_imms(func: &FunctionSsa) -> usize {
        let divmod = |op| matches!(op, BinOp::Div | BinOp::Divu | BinOp::Mod | BinOp::Modu);
        (func.insts.iter())
            .filter(|i| matches!(i, Inst::BinopI { op, .. } if divmod(*op)))
            .count()
    }

    /// The returns of a function are of one kind, those of its dead blocks included.
    #[test]
    fn a_dead_block_returns_as_the_function_does() {
        for is_void in [false, true] {
            let mut b = SsaBuilder::hand_built(0, 0, false);
            b.new_block();
            match is_void {
                true => b.return_none(),
                false => {
                    let v = b.imm(1);
                    b.return_(v);
                }
            }
            b.close_dead_blocks();
            let func = b.finish();
            let mut returns = func.blocks.iter().map(|block| &block.terminator);
            assert_eq!(returns.len(), 2);
            assert!(returns.all(|t| matches!(t, Terminator::Return(v) if v.is_none() == is_void)));
            assert_eq!(crate::badc_codegen::ssa::verify::check(&func), Ok(()));
        }
    }

    #[test]
    fn a_function_holds_each_aggregate_layout_once() {
        let desc = |size| crate::badc_codegen::ir::AggDesc {
            size,
            align: 8,
            member_align: 8,
            fields: alloc::vec::Vec::new(),
            homogeneous: None,
            kind: crate::badc_codegen::ir::AggKind::Composite,
        };
        let mut b = SsaBuilder::hand_built(0, 0, false);
        let indices = [16, 24, 16, 24, 32].map(|size| b.intern_agg_desc(desc(size)));
        assert_eq!(indices, [0, 1, 0, 1, 2]);
        assert_eq!(b.func.agg_descs.len(), 3);
    }

    /// A division or remainder by a constant is strength-reduced, or by
    /// zero left to the hardware divide: the emitters lower neither in the
    /// `BinopI` form, which only `passes::divmod_const` expands.
    #[test]
    fn binop_imm_divisions_take_a_form_the_emitters_lower() {
        let ops = [
            (BinOp::Divu, 2),
            (BinOp::Divu, 3),
            (BinOp::Div, -7),
            (BinOp::Mod, 8),
            (BinOp::Modu, 10),
            (BinOp::Divu, 0),
        ];
        for defer in [false, true] {
            let mut b = SsaBuilder::hand_built(0, 1, false);
            b.set_defer_divmod(defer);
            let n = b.load_local(2, LoadKind::I64);
            let mut acc = n;
            for (op, d) in ops {
                let v = b.binop_imm(op, n, d);
                acc = b.binop(BinOp::Add, acc, v);
            }
            b.return_(acc);
            let deferred = if defer { ops.len() } else { 0 };
            assert_eq!(divmod_imms(&b.finish()), deferred, "defer {defer}");
        }
    }

    /// Hand-build the SSA shape for:
    ///
    /// ```c
    /// static long fib(int n) {
    ///     if (n < 2) return (long)n;
    ///     return fib(n - 1) + fib(n - 2);
    /// }
    /// ```
    ///
    /// Verifies (a) the builder produces a well-formed
    /// [`FunctionSsa`] -- block list contiguous, every block
    /// terminated, every value id well-defined -- and (b) the
    /// existing allocator accepts the result without panicking.
    #[test]
    fn fib_round_trip() {
        // c5 ABI: declared int parameter `n` sits at param-slot 2
        // (caller pushed 8 bytes at [fp + 16]); a sign-extending
        // `LoadLocal(2, I32)` reads the low 4 bytes.
        let fake_ent_pc = 0;
        let mut b = SsaBuilder::hand_built(fake_ent_pc, 1, false);

        // Block 0 (entry): n_test = (n < 2).
        let v_n = b.load_local(2, LoadKind::I32);
        let v_test = b.binop_imm(BinOp::Lt, v_n, 2);
        let base = b.new_block();
        let recurse = b.new_block();
        // Bz: jump to `recurse` when the test is false, fall
        // through to `base` when true.
        b.branch_zero(v_test, recurse, base);

        // Base case: return n widened to long. Lt/etc produce 0/1;
        // the test result is discarded -- the return value is the
        // loaded n.
        b.switch_to(base);
        let v_n_again = b.load_local(2, LoadKind::I32);
        b.return_(v_n_again);

        // Recursive case: fib(n-1) + fib(n-2).
        b.switch_to(recurse);
        let v_n1 = b.load_local(2, LoadKind::I32);
        let v_n_minus_1 = b.binop_imm(BinOp::Sub, v_n1, 1);
        let v_call1 = b.call(
            fake_ent_pc,
            alloc::vec![v_n_minus_1],
            1,
            false,
            crate::badc_codegen::ir::FpMask::EMPTY,
            crate::badc_codegen::target::CallConv::Target,
        );
        let v_n2 = b.load_local(2, LoadKind::I32);
        let v_n_minus_2 = b.binop_imm(BinOp::Sub, v_n2, 2);
        let v_call2 = b.call(
            fake_ent_pc,
            alloc::vec![v_n_minus_2],
            1,
            false,
            crate::badc_codegen::ir::FpMask::EMPTY,
            crate::badc_codegen::target::CallConv::Target,
        );
        let v_sum = b.binop(BinOp::Add, v_call1, v_call2);
        b.return_(v_sum);

        let func = b.finish();

        // Structural assertions.
        assert_eq!(func.blocks.len(), 3, "fib has three blocks");
        assert_eq!(func.blocks[0].inst_range, 0..2);
        // Each subsequent inst_range starts where the prior ended.
        for i in 1..func.blocks.len() {
            assert_eq!(
                func.blocks[i - 1].inst_range.end,
                func.blocks[i].inst_range.start,
                "blocks must cover insts contiguously",
            );
        }
        assert_eq!(
            func.blocks.last().unwrap().inst_range.end as usize,
            func.insts.len(),
            "last block runs to end of inst list",
        );
        assert!(matches!(func.blocks[0].terminator, Terminator::Bz { .. },));
        assert!(matches!(func.blocks[1].terminator, Terminator::Return(_),));
        assert!(matches!(func.blocks[2].terminator, Terminator::Return(_),));

        // Verify the recursive block's calls reference the same
        // ent_pc (self-recursion). target_pc check is a sanity guard
        // against a future builder refactor that drops the field.
        let mut calls = 0;
        for inst in &func.insts {
            if let Inst::Call { target_pc, .. } = inst {
                assert_eq!(*target_pc, fake_ent_pc);
                calls += 1;
            }
        }
        assert_eq!(calls, 2, "fib has two recursive calls");

        // Allocator acceptance: the linear-scan pass walks the
        // FunctionSsa shape; a malformed CFG would panic. Run it on
        // both supported targets so any per-arch divergence in the
        // bank pools surfaces here.
        for target in [
            crate::badc_codegen::target::Target::LinuxX64,
            crate::badc_codegen::target::Target::LinuxAarch64,
        ] {
            let alloc = super::super::reg_alloc::allocate(
                &func,
                target,
                crate::badc_codegen::FixedRegs::NONE,
            );
            assert_eq!(
                alloc.places.len(),
                func.insts.len(),
                "allocator placed every value (target {target:?})",
            );
        }
    }

    /// Hand-build a counted loop with a back-edge into the loop
    /// header:
    ///
    /// ```c
    /// long count_to(long limit) {
    ///     long i = 0;
    ///     while (i < limit) i += 1;
    ///     return i;
    /// }
    /// ```
    ///
    /// Validates that the builder produces a CFG with a back-edge
    /// (loop-body -> loop-header) and that the linear-scan
    /// allocator computes live ranges across the back-edge
    /// without diagnostics. Loop-header reads of `i` reach via
    /// the local slot rather than a phi for `address_escaped`-
    /// style locals; mem2reg promotion is tracked separately
    /// (TODO).
    #[test]
    fn loop_back_edge_round_trip() {
        // Local layout: `i` is the only true local; reserve one
        // 8-byte slot. c5 ABI: `limit` is the declared parameter
        // at slot 2 (caller pushed an 8-byte value).
        let mut b = SsaBuilder::with_movable_slots(0, 1, false, 1);
        let i_off: i64 = -1; // c5 slot index; codegen multiplies by 8.

        let header = b.new_block();
        let body = b.new_block();
        let exit = b.new_block();

        // Entry: i = 0; jmp header.
        let v_zero = b.imm(0);
        let _ = b.store_local(i_off, v_zero, StoreKind::I64);
        b.jmp(header);

        // Header: cond = i < limit; if zero (false) -> exit, else
        // fall through to body.
        b.switch_to(header);
        let v_i = b.load_local(i_off, LoadKind::I64);
        let v_limit = b.load_local(2, LoadKind::I64);
        let v_cond = b.binop(BinOp::Lt, v_i, v_limit);
        b.branch_zero(v_cond, exit, body);

        // Body: i = i + 1; jmp header (back-edge).
        b.switch_to(body);
        let v_i_body = b.load_local(i_off, LoadKind::I64);
        let v_i_plus_1 = b.binop_imm(BinOp::Add, v_i_body, 1);
        let _ = b.store_local(i_off, v_i_plus_1, StoreKind::I64);
        b.jmp(header);

        // Exit: return i.
        b.switch_to(exit);
        let v_i_exit = b.load_local(i_off, LoadKind::I64);
        b.return_(v_i_exit);

        let func = b.finish();

        // Structural assertions.
        assert_eq!(func.blocks.len(), 4);
        for i in 1..func.blocks.len() {
            assert_eq!(
                func.blocks[i - 1].inst_range.end,
                func.blocks[i].inst_range.start,
            );
        }
        // Header terminator targets exit (zero branch) and body
        // (fall-through); body terminator jumps back to header.
        match func.blocks[1].terminator {
            Terminator::Bz {
                target,
                fall_through,
                ..
            } => {
                assert_eq!(target, exit);
                assert_eq!(fall_through, body);
            }
            t => panic!("header terminator must be Bz, got {t:?}"),
        }
        match func.blocks[2].terminator {
            Terminator::Jmp(t) => assert_eq!(t, header),
            t => panic!("body terminator must be Jmp(header), got {t:?}"),
        }

        // Allocator: the back-edge extends the live range of `v_i`
        // and `v_limit` across the loop body. Linear scan must
        // place every value.
        for target in [
            crate::badc_codegen::target::Target::LinuxX64,
            crate::badc_codegen::target::Target::LinuxAarch64,
        ] {
            let alloc = super::super::reg_alloc::allocate(
                &func,
                target,
                crate::badc_codegen::FixedRegs::NONE,
            );
            assert_eq!(alloc.places.len(), func.insts.len());
        }
    }

    /// Back-to-back `load_local` of the same slot inside a block
    /// returns the same ValueId without emitting a second
    /// `Inst::LoadLocal`. Implements the in-block CSE described in
    /// `load_local`'s doc-comment.
    #[test]
    fn load_local_cse_collapses_repeats() {
        let mut b = SsaBuilder::hand_built(0, 1, false);
        let v_first = b.load_local(2, LoadKind::I32);
        let v_second = b.load_local(2, LoadKind::I32);
        assert_eq!(v_first, v_second, "repeat load_local must reuse ValueId");
        // Different kind on same slot is a fresh load -- the byte
        // pattern read differs (sign / zero extension width).
        let v_third = b.load_local(2, LoadKind::I64);
        assert_ne!(v_first, v_third, "different kind must emit a new load");
        b.return_(v_first);
        let func = b.finish();
        let load_count = func
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::LoadLocal { disp: 0, .. }))
            .count();
        assert_eq!(load_count, 2, "two distinct LoadLocal insts (I32 + I64)");
    }

    /// `store_local` to the same slot invalidates the CSE cache:
    /// the next `load_local` re-emits rather than returning the
    /// stale pre-store value.
    #[test]
    fn store_local_invalidates_cse_entry() {
        let mut b = SsaBuilder::hand_built(0, 1, false);
        let v_first = b.load_local(2, LoadKind::I64);
        let v_imm = b.imm(7);
        let _ = b.store_local(2, v_imm, StoreKind::I64);
        let v_second = b.load_local(2, LoadKind::I64);
        assert_ne!(
            v_first, v_second,
            "load after store must re-emit, not reuse pre-store value",
        );
        b.return_(v_second);
        let func = b.finish();
        let load_count = func
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::LoadLocal { disp: 0, .. }))
            .count();
        assert_eq!(load_count, 2, "two loads of slot 2 separated by a store");
    }

    /// Block transitions clear the CSE cache: a `load_local` in
    /// the entry block doesn't reach into the body. Without this,
    /// a value defined in the entry block would surface as a use
    /// in another block with no phi node to merge it.
    #[test]
    fn block_transition_clears_cse() {
        let mut b = SsaBuilder::hand_built(0, 1, false);
        let v_entry = b.load_local(2, LoadKind::I32);
        let body = b.new_block();
        b.jmp(body);
        b.switch_to(body);
        let v_body = b.load_local(2, LoadKind::I32);
        assert_ne!(
            v_entry, v_body,
            "load across block boundary must emit a fresh inst",
        );
        b.return_(v_body);
        let func = b.finish();
        let load_count = func
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::LoadLocal { disp: 0, .. }))
            .count();
        assert_eq!(
            load_count, 2,
            "entry-block load + body-block load are distinct"
        );
    }

    /// `call` invalidates the CSE cache: a callee may write
    /// through any pointer derived from an escaped local address,
    /// so the next `load_local` re-reads even when no local
    /// escaped in this caller. The pessimisation is intentional
    /// -- escape analysis would shrink it.
    #[test]
    fn call_invalidates_cse() {
        let mut b = SsaBuilder::hand_built(0, 1, false);
        let v_pre = b.load_local(2, LoadKind::I32);
        let _ = b.call(
            0,
            alloc::vec![],
            0,
            false,
            crate::badc_codegen::ir::FpMask::EMPTY,
            crate::badc_codegen::target::CallConv::Target,
        );
        let v_post = b.load_local(2, LoadKind::I32);
        assert_ne!(
            v_pre, v_post,
            "load across a call must re-emit (conservative alias model)",
        );
        b.return_(v_post);
    }

    /// Repeat `imm(v)` of the same value returns the same
    /// ValueId. Pure value, no side effects.
    #[test]
    fn imm_cse_collapses_repeats() {
        let mut b = SsaBuilder::hand_built(0, 0, false);
        let v_a = b.imm(7);
        let v_b = b.imm(7);
        let v_c = b.imm(7);
        assert_eq!(v_a, v_b);
        assert_eq!(v_a, v_c);
        b.return_(v_a);
        let func = b.finish();
        let imm_count = func
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Imm(7)))
            .count();
        assert_eq!(imm_count, 1, "three `imm(7)` calls collapse to one Inst");
    }

    /// Different Imm values stay distinct.
    #[test]
    fn imm_cse_keeps_distinct_values_apart() {
        let mut b = SsaBuilder::hand_built(0, 0, false);
        let v_a = b.imm(7);
        let v_b = b.imm(8);
        assert_ne!(v_a, v_b);
        b.return_(v_a);
    }

    /// Repeat `binop_imm(op, lhs, k)` returns the cached ValueId.
    #[test]
    fn binop_imm_cse_collapses_repeats() {
        let mut b = SsaBuilder::hand_built(0, 1, false);
        let v_x = b.load_local(2, LoadKind::I32);
        let v_a = b.binop_imm(BinOp::Mul, v_x, 4);
        let v_b = b.binop_imm(BinOp::Mul, v_x, 4);
        assert_eq!(v_a, v_b);
        b.return_(v_a);
    }

    /// Repeat `binop(op, lhs, rhs)` returns the cached ValueId.
    #[test]
    fn binop_cse_collapses_repeats() {
        let mut b = SsaBuilder::hand_built(0, 2, false);
        let v_x = b.load_local(2, LoadKind::I32);
        let v_y = b.load_local(3, LoadKind::I32);
        let v_a = b.binop(BinOp::Add, v_x, v_y);
        let v_b = b.binop(BinOp::Add, v_x, v_y);
        assert_eq!(v_a, v_b);
        b.return_(v_a);
        let func = b.finish();
        let add_count = func
            .insts
            .iter()
            .filter(|i| matches!(i, Inst::Binop { op: BinOp::Add, .. }))
            .count();
        assert_eq!(add_count, 1, "two identical Binop adds collapse to one");
    }

    /// Block transitions clear the pure cache: an `imm(v)` in the
    /// entry block doesn't reach into the body. SSA dominance
    /// would need a phi to bridge the value across blocks.
    #[test]
    fn imm_cse_clears_across_blocks() {
        let mut b = SsaBuilder::hand_built(0, 0, false);
        let v_entry = b.imm(7);
        let body = b.new_block();
        b.jmp(body);
        b.switch_to(body);
        let v_body = b.imm(7);
        assert_ne!(v_entry, v_body, "imm across block boundary must emit fresh",);
        b.return_(v_body);
    }

    /// The signed sign-narrow idiom `Shl K; Shr K` (arithmetic right
    /// shift) canonicalizes to one `Inst::Extend` for the load-kind
    /// widths (K = 32 / 48 / 56). The inner `Shl` survives as a dead
    /// pure inst the allocator's DCE drops.
    #[test]
    fn shl_shr_pair_canonicalizes_to_extend() {
        for (k, kind) in [(32, LoadKind::I32), (48, LoadKind::I16), (56, LoadKind::I8)] {
            let mut b = SsaBuilder::hand_built(0, 1, false);
            let v = b.load_local(2, LoadKind::I64);
            let shl = b.binop_imm(BinOp::Shl, v, k);
            let res = b.binop_imm(BinOp::Shr, shl, k);
            b.return_(res);
            let func = b.finish();
            assert!(
                matches!(func.insts[res as usize], Inst::Extend { value, kind: rk, .. }
                    if value == v && rk == kind),
                "Shr(Shl(v,{k}),{k}) must become Extend{{v, {kind:?}}}, got {:?}",
                func.insts[res as usize],
            );
        }
    }

    /// A logical right shift (`Shru`) is a zero-extend, not the signed
    /// sign-narrow, and stays a shift; an unequal shift amount (a
    /// sub-word bitfield extraction) also stays a shift.
    #[test]
    fn non_signed_narrow_shifts_stay_shifts() {
        let mut b = SsaBuilder::hand_built(0, 1, false);
        let v = b.load_local(2, LoadKind::I64);
        let shl32 = b.binop_imm(BinOp::Shl, v, 32);
        let shru = b.binop_imm(BinOp::Shru, shl32, 32);
        let shl40 = b.binop_imm(BinOp::Shl, v, 40);
        let uneven = b.binop_imm(BinOp::Shr, shl40, 40);
        let both = b.binop(BinOp::Add, shru, uneven);
        b.return_(both);
        let func = b.finish();
        assert!(matches!(
            func.insts[shru as usize],
            Inst::BinopI {
                op: BinOp::Shru,
                ..
            }
        ));
        assert!(matches!(
            func.insts[uneven as usize],
            Inst::BinopI { op: BinOp::Shr, .. }
        ));
    }
}
