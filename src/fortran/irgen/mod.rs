//! Direct SSA IR lowering from Fortran HIR onto `badc::badc_codegen::Program`.

mod entry;
pub(crate) mod expr;
pub(crate) mod intrinsics;
pub(crate) mod io;
pub(crate) mod runtime;
pub(crate) mod stmt;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_backend::debug_info::{ObjectType, Shape, TypeShapes, VOID_PTR, VOID_TAG, int_tag};
use crate::badc_codegen::abi_classify::{FlatField, HomogeneousAggregate, ScalarKind};
use crate::badc_codegen::aggregate::{
    AggArg, StructReturnAbi, aggregate_arg, struct_return_abi_conv,
};
use crate::badc_codegen::ir::{
    AggDesc, ArgWidths, BinOp, FpMask, FunctionSsa, LoadKind, StoreKind, ValueId,
};
use crate::badc_codegen::library_fns::LibraryFn;
use crate::badc_codegen::program::{Binding, DylibSpec};
use crate::badc_codegen::program::{ExportedFunction, Program, VariableInfo};
use crate::badc_codegen::ssa::build::{CCallee, SsaBuilder, prototype_arg_widths};
use crate::badc_codegen::symbol::SymbolClass;
use crate::badc_codegen::symbol::{Linkage, Symbol};
use crate::badc_codegen::target::{CallConv, StdStream, Target};
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::struct_ty_for;
use crate::badc_codegen::types::{StructDef, StructField};
use crate::badc_codegen::{ArgAgg, ArgPlacement, plan_param_regs_aggs};

use super::ast::SubprogramKind;
use super::hir::*;
use super::span::LineMap;
use super::types::*;

pub(crate) const USER_UNIT_SLOTS: i64 = 256;
pub(crate) const NEWUNIT_SLOTS: i64 = 256;
pub(crate) const TOTAL_UNIT_SLOTS: i64 = USER_UNIT_SLOTS + NEWUNIT_SLOTS;
pub(crate) const NEWUNIT_BASE: i64 = -10;

/// Options controlling Fortran SSA lowering.
#[derive(Debug, Clone, Default)]
pub struct LowerOptions {
    pub debug_sources: Vec<(String, LineMap)>,
    pub primary_source_idx: usize,
}

/// Lower a semantically analyzed Fortran [`HirProgram`] into a [`Program`].
pub fn lower_to_program(hir: &HirProgram, target: Target, opts: LowerOptions) -> Program {
    // HIR supplied directly carries no declaration-level VOLATILE information.
    lower_with_frame_model(hir, target, opts, false)
}

pub(super) fn lower_with_frame_model(
    hir: &HirProgram,
    target: Target,
    opts: LowerOptions,
    movable_slots: bool,
) -> Program {
    let mut m = ModuleIrGen::new(hir, target, opts, movable_slots);
    m.layout_commons_and_globals();
    m.predeclare_procs();
    m.lower_all_procs();
    m.emit_entry_main();
    if !movable_slots {
        // An inlined procedure would inherit its caller's slot model.
        for f in &mut m.ssa_funcs {
            f.is_noinline = true;
        }
    }
    m.finish()
}

/// How a Fortran function returns its value under the host C / gfortran ABI.
#[derive(Debug, Clone)]
pub(crate) enum RetAbi {
    /// Void (`SUBROUTINE` without alternate returns).
    Void,
    /// Scalar integer, logical, f32, f64, or CPtr in normal return register.
    Scalar(BaseType),
    /// `COMPLEX(4)` or `COMPLEX(8)` returned in FP/GP registers via `AggDesc`.
    ComplexRegs { kind: u8, desc: AggDesc },
    /// `COMPLEX(8)` on Windows x64 returned via hidden leading out-pointer.
    ComplexOutPtr { kind: u8 },
    /// `CHARACTER` function: leading `(res_ptr: i64, res_len: i64)` parameters (gfortran ABI).
    CharHidden,
    /// Derived type or array-valued function: leading `res_ptr: i64` parameter.
    HiddenPtr,
    /// `SUBROUTINE` with `*` alternate returns: returns `i32` (0 = normal, k = `RETURN k`).
    AltReturnI32,
    /// A scalar of interoperable derived type a BIND(C) function returns as C returns the
    /// structure of type tag `ty`.
    CStruct { ty: i64, how: StructReturnAbi },
}

impl RetAbi {
    /// The layout of a result returned in registers or through the indirect-result register.
    pub fn agg_desc(&self) -> Option<&AggDesc> {
        match self {
            RetAbi::ComplexRegs { desc, .. } => Some(desc),
            RetAbi::CStruct {
                how: StructReturnAbi::Regs(desc) | StructReturnAbi::Indirect(desc),
                ..
            } => Some(desc),
            _ => None,
        }
    }

    /// The result is written through a pointer the caller passes first.
    pub fn takes_out_ptr(&self) -> bool {
        match self {
            RetAbi::ComplexOutPtr { .. } | RetAbi::HiddenPtr => true,
            RetAbi::CStruct { how, .. } => {
                matches!(how, StructReturnAbi::OutPtr | StructReturnAbi::NotStruct)
            }
            _ => false,
        }
    }
}

/// One lowered ABI parameter slot in a Fortran procedure signature.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AbiSlot {
    pub is_fp: bool,
    pub is_f32: bool,
    pub load: LoadKind,
    pub bytes: u32,
}

/// Complete lowered ABI signature for a Fortran procedure.
#[derive(Debug, Clone)]
pub(crate) struct ProcAbi {
    pub ret: RetAbi,
    pub slots: Vec<AbiSlot>,
    pub fp_mask: FpMask,
    pub widths: ArgWidths,
    pub extra_widths: Vec<u8>,
    /// Indices of non-alt-return user parameters and their slot index in `slots`.
    pub user_param_slots: Vec<usize>,
    /// `(param_index_in_hir_params, hidden_len_slot_idx)` for CHARACTER dummy parameters.
    pub char_len_slots: Vec<(usize, usize)>,
    /// Slot index for hidden static link pointer (internal `CONTAINS` procs only).
    pub static_link_slot: Option<usize>,
    /// Per slot, how a dummy passed as C passes a structure crosses the call.
    pub aggs: Vec<Option<AggArg>>,
}

/// A library a binding names: its `#pragma dylib` name and its path.
pub(crate) type Library = (&'static str, &'static str);

/// The C library function the runtime calls for `name`: on Windows msvcrt's
/// `_snprintf` in place of the C99 `snprintf` badc's C library defines there,
/// and `_fseeki64`, whose offset is 64 bits wide.
fn c_function_name(target: Target, name: &str) -> &str {
    match name {
        "snprintf" if target.is_windows() => "_snprintf",
        "fseek" if target.is_windows() => "_fseeki64",
        _ => name,
    }
}

/// The C runtime functions the frontend calls (libc/lib/fortran_*.c): their
/// parameters and results, `p` a pointer, `i` an `i64`, `d` a `double`, and
/// `v` no result.
const RUNTIME_C_FNS: &[(&str, &str, char)] = &[
    ("__badc_f90_end_unit", "pi", 'v'),
    ("__badc_f90_fmt_begin", "ppiii", 'i'),
    ("__badc_f90_fmt_begin_list", "piii", 'i'),
    ("__badc_f90_fmt_begin_read", "ppi", 'i'),
    ("__badc_f90_fmt_check", "pi", 'i'),
    ("__badc_f90_fmt_end", "p", 'i'),
    ("__badc_f90_fmt_finish", "pi", 'i'),
    ("__badc_f90_fmt_get", "ppii", 'i'),
    ("__badc_f90_fmt_modes", "ppii", 'i'),
    ("__badc_f90_fmt_put_char", "ppi", 'i'),
    ("__badc_f90_fmt_put_complex", "pddi", 'i'),
    ("__badc_f90_fmt_put_int", "pii", 'i'),
    ("__badc_f90_fmt_put_logical", "pi", 'i'),
    ("__badc_f90_fmt_put_real", "pdi", 'i'),
    ("__badc_f90_fmt_record", "ppi", 'v'),
    ("__badc_f90_fmt_value", "ppiip", 'i'),
    ("__badc_f90_io_check", "pipi", 'v'),
    ("__badc_f90_io_fail", "ip", 'v'),
    ("__badc_f90_iomsg", "piip", 'v'),
    ("__badc_f90_nml_name", "ppii", 'i'),
    ("__badc_f90_nml_put", "ppii", 'i'),
    ("__badc_f90_nml_subscript", "piii", 'i'),
    ("__badc_f90_open_fail", "pip", 'v'),
    ("__badc_f90_open_held", "pppii", 'i'),
    ("__badc_f90_rec_back", "p", 'v'),
    ("__badc_f90_rec_in", "ppp", 'i'),
    ("__badc_f90_rec_out", "pppi", 'i'),
    ("__badc_f90_rec_put", "pppip", 'i'),
    ("__badc_f90_trunc", "pip", 'v'),
    ("__badc_f90_unit_file", "pi", 'p'),
];

/// The type tag of [`RUNTIME_C_FNS`]'s letter `c`.
fn runtime_c_tag(c: char) -> i64 {
    match c {
        'p' => VOID_PTR,
        'd' => Ty::Double as i64,
        'v' => VOID_TAG,
        _ => Ty::LongLong as i64,
    }
}

/// The parameter and result tags of the runtime's C function `name`.
fn runtime_c_prototype(name: &str) -> (Vec<i64>, i64) {
    let &(_, params, ret) = (RUNTIME_C_FNS.iter())
        .find(|(n, _, _)| *n == name)
        .expect("a runtime function RUNTIME_C_FNS declares");
    (
        params.chars().map(runtime_c_tag).collect(),
        runtime_c_tag(ret),
    )
}

/// The weak external symbol of a shared Fortran runtime global.
pub(crate) type RuntimeGlobal = u32;

/// Default xorshift64* initial PRNG seed when the weak runtime state starts at 0.
pub(crate) const DEFAULT_RNG_SEED: i64 = 0x2545_F491_4F6C_DD1Du64 as i64;

/// Module-level SSA IR generator for Fortran.
pub(crate) struct ModuleIrGen<'a> {
    pub hir: &'a HirProgram,
    pub target: Target,
    movable_slots: bool,
    pub debug_sources: Vec<(String, LineMap)>,
    pub primary_source_idx: usize,

    pub data: Vec<u8>,
    pub data_object_starts: Vec<i64>,
    pub const_data_ranges: Vec<(i64, i64)>,
    pub data_pad_ranges: Vec<(i64, i64)>,
    pub data_align_marks: Vec<(i64, i64)>,
    pub data_align: usize,

    pub symbols: Vec<Symbol>,
    pub common_offsets: Vec<i64>,
    pub common_syms: Vec<u32>,
    pub global_offsets: Vec<Option<i64>>,
    pub global_syms: Vec<Option<u32>>,

    pub proc_pcs: BTreeMap<ProcId, usize>,
    pub proc_abis: BTreeMap<ProcId, ProcAbi>,
    pub static_link_thunks: BTreeMap<ProcId, (usize, i64)>,
    pub extern_pcs: BTreeMap<ExternProcId, usize>,
    pub extern_function_imports: Vec<(usize, String)>,

    pub bindings: Vec<(Library, Binding)>,
    pub binding_map: BTreeMap<String, CCallee>,
    /// The extern symbols bound to the C library's `stdin`, `stdout`, and `stderr`
    /// objects, once referenced.
    pub std_syms: [Option<u32>; 3],
    /// The places of the constants, by alignment and contents.
    const_cache: BTreeMap<(usize, Vec<u8>), i64>,

    pub ssa_funcs: Vec<FunctionSsa>,
    pub exports: Vec<ExportedFunction>,
    pub exported_objects: Vec<String>,
    pub variables: Vec<VariableInfo>,
    pub structs: Vec<StructDef>,
    pub derived_struct_ids: BTreeMap<DerivedId, usize>,
    pub complex4_sid: usize,
    pub complex8_sid: usize,
    pub next_ent_pc: usize,
    pub entry_pc: usize,

    // On-demand synthesized Fortran runtime helpers (keyed by helper name -> ent_pc).
    pub runtime_pcs: BTreeMap<&'static str, usize>,
    pub units_table: Option<RuntimeGlobal>,
    pub unit_names_table: Option<RuntimeGlobal>,
    pub unit_modes_table: Option<RuntimeGlobal>,
    pub unit_recl_table: Option<RuntimeGlobal>,
    pub unit_conn_table: Option<RuntimeGlobal>,
    pub unit_trunc: Option<RuntimeGlobal>,
    pub argc_global: Option<RuntimeGlobal>,
    pub argv_global: Option<RuntimeGlobal>,
    pub rng_state: Option<RuntimeGlobal>,
}

/// A Fortran type as the debug-info writer derives it: each dimension,
/// outermost first, then a constant-length `CHARACTER`'s bytes, then the base
/// type. The `usize` counts the dimensions already taken.
struct DebugShapes<'g, 'a>(&'g ModuleIrGen<'a>);

impl<'g> TypeShapes for DebugShapes<'g, '_> {
    type Id = (&'g FType, usize);

    fn shape(&self, (ty, taken): Self::Id) -> Shape<Self::Id> {
        let dims = ty.array.as_ref().map_or(&[][..], |a| &a.dims[..]);
        if let Some(d) = dims.iter().rev().nth(taken) {
            let len = d.const_extent().and_then(|n| u64::try_from(n).ok());
            return Shape::Array((ty, taken + 1), len);
        }
        match ty.base {
            BaseType::Character(CharLen::Const(n)) => Shape::TagArray(Ty::Char as i64, n as u64),
            base => Shape::Leaf(self.0.debug_base_tag(base)),
        }
    }
}

impl<'a> ModuleIrGen<'a> {
    /// Procedures and generated helpers use the builder's allocator.
    /// EQUIVALENCE groups occupy one object, and addresses passed by
    /// reference or captured in a static link escape through the SSA.
    fn builder(&self, pc: usize, n_params: usize) -> SsaBuilder {
        if self.movable_slots {
            SsaBuilder::with_movable_slots(pc, n_params, false, 0)
        } else {
            SsaBuilder::hand_built(pc, n_params, false)
        }
    }

    fn new(hir: &'a HirProgram, target: Target, opts: LowerOptions, movable_slots: bool) -> Self {
        let mut structs = Vec::new();
        let complex4_sid = structs.len();
        let mut c4 = StructDef::empty(String::from("complex(4)"), 8, 4, false);
        c4.spelled_name = true;
        c4.fields = alloc::vec![
            StructField::plain(String::from("re"), 0, Ty::Float as i64),
            StructField::plain(String::from("im"), 4, Ty::Float as i64),
        ];
        structs.push(c4);

        let complex8_sid = structs.len();
        let mut c8 = StructDef::empty(String::from("complex(8)"), 16, 8, false);
        c8.spelled_name = true;
        c8.fields = alloc::vec![
            StructField::plain(String::from("re"), 0, Ty::Double as i64),
            StructField::plain(String::from("im"), 8, Ty::Double as i64),
        ];
        structs.push(c8);

        let mut derived_struct_ids = BTreeMap::new();
        for dt in &hir.types.derived {
            let sid = structs.len();
            derived_struct_ids.insert(dt.id, sid);
            let mut sd = StructDef::empty(
                dt.name.clone(),
                dt.size.max(1) as usize,
                dt.align.clamp(1, 8) as usize,
                false,
            );
            sd.spelled_name = true;
            structs.push(sd);
        }

        let mut me = Self {
            hir,
            target,
            movable_slots,
            debug_sources: opts.debug_sources,
            primary_source_idx: opts.primary_source_idx,
            data: alloc::vec![0u8; crate::badc_codegen::layout::DATA_GUARD],
            data_object_starts: Vec::new(),
            const_data_ranges: Vec::new(),
            data_pad_ranges: Vec::new(),
            data_align_marks: Vec::new(),
            data_align: 8,
            symbols: Vec::new(),
            common_offsets: Vec::new(),
            common_syms: Vec::new(),
            global_offsets: alloc::vec![None; hir.globals.len()],
            global_syms: alloc::vec![None; hir.globals.len()],
            proc_pcs: BTreeMap::new(),
            proc_abis: BTreeMap::new(),
            static_link_thunks: BTreeMap::new(),
            extern_pcs: BTreeMap::new(),
            extern_function_imports: Vec::new(),
            bindings: Vec::new(),
            binding_map: BTreeMap::new(),
            std_syms: [None; 3],
            const_cache: BTreeMap::new(),
            ssa_funcs: Vec::new(),
            exports: Vec::new(),
            exported_objects: Vec::new(),
            variables: Vec::new(),
            structs,
            derived_struct_ids,
            complex4_sid,
            complex8_sid,
            next_ent_pc: 1,
            entry_pc: 0,
            runtime_pcs: BTreeMap::new(),
            units_table: None,
            unit_names_table: None,
            unit_modes_table: None,
            unit_recl_table: None,
            unit_conn_table: None,
            unit_trunc: None,
            argc_global: None,
            argv_global: None,
            rng_state: None,
        };
        for dt in &hir.types.derived {
            let sid = me.derived_struct_ids[&dt.id];
            let fields = dt
                .fields
                .iter()
                .map(|f| {
                    let mut sf = StructField::plain(f.name.clone(), f.offset as usize, 0);
                    let ot = if f.is_allocatable || f.is_pointer {
                        ObjectType {
                            tag: VOID_PTR,
                            ..Default::default()
                        }
                    } else {
                        me.debug_object_type(&f.ty, false)
                    };
                    ot.apply_to_field(&mut sf);
                    sf.align = hir
                        .types
                        .storage_align_of(&f.ty, f.is_allocatable || f.is_pointer)
                        .clamp(1, 8) as u32;
                    sf
                })
                .collect();
            me.structs[sid].fields = fields;
        }
        me
    }

    /// How a value of `base` crosses a call as C passes the structure it is.
    pub(crate) fn c_struct_arg(&self, base: BaseType) -> AggArg {
        let ty = self.debug_base_tag(base);
        aggregate_arg(&self.structs, self.target, CallConv::Target, ty, false)
    }

    /// [`classify_ret_abi`], with the scalar derived-type result of a BIND(C) function,
    /// `bind_c`, returned as C returns the structure it is (F2018 18.3.6p2 (2)).
    pub(crate) fn ret_abi(
        &self,
        kind: SubprogramKind,
        ret_type: &FType,
        has_alt_returns: bool,
        ret_is_pointer: bool,
        ret_is_allocatable: bool,
        bind_c: bool,
    ) -> RetAbi {
        let target = self.target;
        if bind_c
            && kind == SubprogramKind::Function
            && ret_type.is_scalar()
            && matches!(ret_type.base, BaseType::Derived(_))
            && !ret_is_pointer
            && !ret_is_allocatable
        {
            let ty = self.debug_base_tag(ret_type.base);
            let how = struct_return_abi_conv(&self.structs, target, CallConv::Target, ty);
            return RetAbi::CStruct { ty, how };
        }
        classify_ret_abi(
            target,
            kind,
            ret_type,
            has_alt_returns,
            ret_is_pointer,
            ret_is_allocatable,
        )
    }

    pub(crate) fn debug_base_tag(&self, base: BaseType) -> i64 {
        match base {
            BaseType::Void => VOID_TAG,
            BaseType::Integer(k) => int_tag(u64::from(k), true),
            BaseType::Logical(1) => Ty::Bool as i64,
            BaseType::Logical(k) => int_tag(u64::from(k), true),
            BaseType::Real(4) => Ty::Float as i64,
            BaseType::Real(_) => Ty::Double as i64,
            BaseType::Complex(k) if k <= 4 => struct_ty_for(self.complex4_sid),
            BaseType::Complex(_) => struct_ty_for(self.complex8_sid),
            BaseType::Character(_) => Ty::Char as i64,
            BaseType::Derived(did) => self
                .derived_struct_ids
                .get(&did)
                .map_or(Ty::LongLong as i64, |&sid| struct_ty_for(sid)),
            BaseType::CPtr | BaseType::Procedure => VOID_PTR,
        }
    }

    pub(crate) fn debug_object_type(&self, ty: &FType, by_ref_ptr: bool) -> ObjectType {
        let shapes = DebugShapes(self);
        if by_ref_ptr {
            ObjectType::pointer_to(&shapes, (ty, 0))
        } else {
            ObjectType::of(&shapes, (ty, 0))
        }
    }

    pub fn alloc_ent_pc(&mut self) -> usize {
        let pc = self.next_ent_pc;
        self.next_ent_pc += 2;
        pc
    }

    pub fn alloc_data(&mut self, bytes: &[u8], align: usize, is_const: bool) -> i64 {
        let align = align.max(1);
        let cur = self.data.len();
        let aligned = cur.next_multiple_of(align);
        if aligned > cur {
            self.data_pad_ranges.push((cur as i64, aligned as i64));
            self.data.resize(aligned, 0);
        }
        let start = self.data.len() as i64;
        self.data_object_starts.push(start);
        if align > 1 {
            self.data_align_marks.push((start, align as i64));
            if align > self.data_align {
                self.data_align = align;
            }
        }
        self.data.extend_from_slice(bytes);
        if bytes.is_empty() {
            self.data.push(0);
        }
        let end = self.data.len() as i64;
        if is_const {
            self.const_data_ranges.push((start, end));
        }
        start
    }

    pub fn intern_cstr(&mut self, s: &str) -> i64 {
        self.intern_bytes(s.as_bytes(), true)
    }

    pub fn intern_bytes(&mut self, bytes: &[u8], nul_terminate: bool) -> i64 {
        let mut key = bytes.to_vec();
        if nul_terminate {
            key.push(0);
        }
        self.intern_const(key, 1)
    }

    /// The place of read-only `bytes`, which every use of the same constant shares.
    pub(crate) fn intern_const(&mut self, bytes: Vec<u8>, align: usize) -> i64 {
        let key = (align, bytes);
        if let Some(&off) = self.const_cache.get(&key) {
            return off;
        }
        let off = self.alloc_data(&key.1, align, true);
        self.const_cache.insert(key, off);
        off
    }

    /// Synthesize a W^X-safe static-link wrapper thunk for an internal `CONTAINS` procedure
    /// passed as an actual procedure argument or assigned to a procedure pointer.
    /// Returns `(thunk_pc, sl_global_data_offset)`.
    pub fn ensure_static_link_thunk(&mut self, pid: ProcId) -> (usize, i64) {
        if let Some(&entry) = self.static_link_thunks.get(&pid) {
            return entry;
        }
        let orig_pc = self.proc_pcs[&pid];
        let orig_abi = self.proc_abis[&pid].clone();
        let sl_idx = orig_abi
            .static_link_slot
            .expect("static link thunk requires static_link_slot");
        let sl_off = self.alloc_data(&[0u8; 8], 8, false);
        let thunk_pc = self.alloc_ent_pc();
        let thunk_name = format!("__sl_thunk_{}", self.hir.procs[pid.0 as usize].link_name);

        let thunk_slots = &orig_abi.slots[..sl_idx];
        let mut thunk_fp_mask = FpMask::EMPTY;
        let mut thunk_widths = ArgWidths::default();
        let mut thunk_extra_widths = Vec::new();
        for (i, s) in thunk_slots.iter().enumerate() {
            if s.is_fp {
                thunk_fp_mask.set(i);
            }
            if i < 64 {
                thunk_widths.set(i, s.bytes);
            } else {
                thunk_extra_widths.push(s.bytes as u8);
            }
        }

        let mut b = self.builder(thunk_pc, thunk_slots.len());
        b.set_name(thunk_name.clone());
        b.set_param_widths(thunk_widths);
        if !thunk_extra_widths.is_empty() {
            b.set_extra_param_widths(thunk_extra_widths);
        }
        for (i, s) in thunk_slots.iter().enumerate() {
            if s.is_fp {
                b.mark_param_fp(i);
            }
        }
        let (ret_agg_idx, ret_is_fp) =
            configure_builder_ret_abi(&mut b, &orig_abi.ret, self.target, false);
        let (mut call_args, mut call_aggs) = unpack_abi_params(
            &mut b,
            thunk_slots,
            &orig_abi.aggs[..sl_idx],
            &thunk_fp_mask,
            thunk_widths,
            self.target,
        );
        let mut low_word_mask = 0u64;
        for (i, s) in thunk_slots.iter().enumerate() {
            if !s.is_fp && s.bytes <= 4 && i < 64 {
                low_word_mask |= 1u64 << i;
            }
        }
        let sl_ptr = b.imm_data(sl_off);
        let sl_val = b.load(sl_ptr, LoadKind::I64);
        call_args.push(sl_val);

        let out_ptr_arg = call_args.first().copied();
        let res = b.call(
            orig_pc,
            call_args,
            orig_abi.slots.len(),
            ret_is_fp,
            orig_abi.fp_mask.clone(),
            CallConv::Target,
        );
        b.set_call_arg_widths(res, orig_abi.widths);
        if !orig_abi.extra_widths.is_empty() {
            b.set_call_extra_arg_widths(res, orig_abi.extra_widths.clone());
        }
        b.set_call_ret_type_tag(res, Some(ret_tag_for_abi(&orig_abi.ret, self.target)));
        if low_word_mask != 0 {
            b.set_call_low_word_args(res, low_word_mask);
        }
        if call_aggs.iter().any(Option::is_some) {
            call_aggs.push(None);
            b.set_call_arg_aggs(res, call_aggs);
        }
        if matches!(orig_abi.ret, RetAbi::Scalar(BaseType::Real(4))) {
            b.mark_f32(res);
        }

        match &orig_abi.ret {
            r @ (RetAbi::ComplexRegs { .. } | RetAbi::CStruct { .. }) if r.agg_desc().is_some() => {
                let d = r.agg_desc().expect("a result in registers");
                let rs = b.alloc_synthetic_struct(i64::from(d.size), i64::from(d.align.max(1)));
                if let Some(aidx) = ret_agg_idx {
                    b.set_call_ret_agg(res, aidx, rs);
                }
                let addr = b.local_addr(rs);
                b.return_(addr);
            }
            RetAbi::ComplexOutPtr { .. } if matches!(self.target, Target::PeX64(_)) => {
                b.return_(out_ptr_arg.unwrap_or(res));
            }
            RetAbi::CStruct { .. } => b.return_(out_ptr_arg.unwrap_or(res)),
            RetAbi::Scalar(_) | RetAbi::AltReturnI32 => {
                b.return_(res);
            }
            _ => {
                b.return_none();
            }
        }
        b.place_region_members();
        let mut func = b.finish();
        func.end_pc = thunk_pc + 1;
        self.ssa_funcs.push(func);

        let mut sym = Symbol::named(thunk_name);
        sym.class = SymbolClass::Fun as i64;
        sym.val = thunk_pc as i64;
        sym.defined_here = true;
        sym.type_ = ret_tag_for_abi(&orig_abi.ret, self.target);
        sym.linkage = Linkage::Internal;
        self.symbols.push(sym);

        self.static_link_thunks.insert(pid, (thunk_pc, sl_off));
        (thunk_pc, sl_off)
    }

    fn alloc_weak_runtime_global(&mut self, name: &str, size: usize) -> RuntimeGlobal {
        let buf = alloc::vec![0u8; size.max(8)];
        let off = self.alloc_data(&buf, 8, false);
        let sym_idx = self.symbols.len() as u32;
        let mut sym = Symbol::named(String::from(name));
        sym.class = SymbolClass::Glo as i64;
        sym.val = off;
        sym.data_byte_size = buf.len() as i64;
        sym.data_align = 8;
        sym.defined_here = true;
        sym.artificial = true;
        sym.type_ = Ty::Char as i64;
        sym.linkage = Linkage::External;
        sym.is_weak = true;
        self.symbols.push(sym);
        self.exported_objects.push(String::from(name));
        sym_idx
    }

    pub fn emit_runtime_global(&self, b: &mut SsaBuilder, g: RuntimeGlobal) -> ValueId {
        b.imm_data_extern(g)
    }

    pub fn ensure_argc_argv_globals(&mut self) -> (RuntimeGlobal, RuntimeGlobal) {
        if let (Some(a), Some(v)) = (self.argc_global, self.argv_global) {
            return (a, v);
        }
        let a = self.alloc_weak_runtime_global("__badc_f90_argc", 8);
        let v = self.alloc_weak_runtime_global("__badc_f90_argv", 8);
        self.argc_global = Some(a);
        self.argv_global = Some(v);
        (a, v)
    }

    pub fn ensure_units_table(&mut self) -> RuntimeGlobal {
        if let Some(g) = self.units_table {
            return g;
        }
        // 512 FILE* slots: 0..256 user units, 256..512 NEWUNIT (-10..-265).
        let g = self.alloc_weak_runtime_global("__badc_f90_units", (TOTAL_UNIT_SLOTS as usize) * 8);
        self.units_table = Some(g);
        g
    }

    pub fn ensure_unit_names_table(&mut self) -> RuntimeGlobal {
        if let Some(g) = self.unit_names_table {
            return g;
        }
        // 512 heap-owned NUL-terminated path pointers matching units_table.
        let g = self
            .alloc_weak_runtime_global("__badc_f90_unit_names", (TOTAL_UNIT_SLOTS as usize) * 8);
        self.unit_names_table = Some(g);
        g
    }

    pub fn ensure_unit_modes_table(&mut self) -> RuntimeGlobal {
        if let Some(g) = self.unit_modes_table {
            return g;
        }
        // Per-unit last stdio direction (0 = neutral, 1 = read, 2 = write).
        let g = self.alloc_weak_runtime_global("__badc_f90_unit_modes", TOTAL_UNIT_SLOTS as usize);
        self.unit_modes_table = Some(g);
        g
    }

    /// Per unit, the connection `__badc_f90_open_held` records (libc/lib/fortran_unit.c):
    /// the OPEN's codes with the modes from bit 32, and RECL=.
    pub fn ensure_unit_conn_table(&mut self) -> RuntimeGlobal {
        if let Some(g) = self.unit_conn_table {
            return g;
        }
        let g = self
            .alloc_weak_runtime_global("__badc_f90_unit_conn", (TOTAL_UNIT_SLOTS as usize) * 16);
        self.unit_conn_table = Some(g);
        g
    }

    /// The address of `__badc_f90_trunc` (libc/lib/fortran_unit.c), which an OPEN sets:
    /// a program without OPEN links no truncation.
    pub fn ensure_unit_trunc(&mut self) -> RuntimeGlobal {
        if let Some(g) = self.unit_trunc {
            return g;
        }
        let g = self.alloc_weak_runtime_global("__badc_f90_unit_trunc", 8);
        self.unit_trunc = Some(g);
        g
    }

    pub fn ensure_unit_recl_table(&mut self) -> RuntimeGlobal {
        if let Some(g) = self.unit_recl_table {
            return g;
        }
        // Per-unit record length of a direct-access connection; 0 for any other.
        let g =
            self.alloc_weak_runtime_global("__badc_f90_unit_recl", (TOTAL_UNIT_SLOTS as usize) * 8);
        self.unit_recl_table = Some(g);
        g
    }

    pub fn ensure_rng_state(&mut self) -> RuntimeGlobal {
        if let Some(g) = self.rng_state {
            return g;
        }
        let g = self.alloc_weak_runtime_global("__badc_f90_rng_state", 8);
        self.rng_state = Some(g);
        g
    }

    fn layout_commons_and_globals(&mut self) {
        // Lay out COMMON blocks. Uninitialized COMMON blocks use `is_weak = true`
        // so separately compiled `.o` files merge them; initialized BLOCK DATA
        // COMMON blocks use strong external linkage.
        for cb in &self.hir.commons {
            let sz = cb.size.max(8) as usize;
            let al = cb.align.max(8) as usize;
            let mut buf = alloc::vec![0u8; sz];
            let has_init = if let Some(init) = &cb.init_bytes {
                let n = init.len().min(sz);
                buf[..n].copy_from_slice(&init[..n]);
                true
            } else {
                false
            };
            let off = self.alloc_data(&buf, al, false);
            self.common_offsets.push(off);

            let sym_idx = self.symbols.len() as u32;
            let is_internal_eqv = cb.link_name.starts_with("__eqv_");
            let mut sym = Symbol::named(cb.link_name.clone());
            sym.class = SymbolClass::Glo as i64;
            sym.val = off;
            sym.data_byte_size = sz as i64;
            sym.data_align = al as i64;
            sym.defined_here = true;
            sym.type_ = Ty::Char as i64;
            sym.linkage = if is_internal_eqv {
                Linkage::Internal
            } else {
                Linkage::External
            };
            sym.is_weak = !has_init && !is_internal_eqv;
            self.symbols.push(sym);
            self.common_syms.push(sym_idx);
            if !is_internal_eqv {
                self.exported_objects.push(cb.link_name.clone());
            }
        }

        // Lay out module variables and SAVE'd static locals.
        for (i, g) in self.hir.globals.iter().enumerate() {
            if let Some((cid, off_in_cb)) = g.common_alias
                && !self.hir.commons[cid.0 as usize]
                    .link_name
                    .starts_with("__eqv_")
            {
                let off = self.common_offsets[cid.0 as usize] + off_in_cb as i64;
                if !g.is_external_only
                    && let Some(init) = &g.init_bytes
                {
                    let sz = self
                        .hir
                        .types
                        .storage_size_of(&g.ty, g.is_allocatable || g.is_pointer)
                        .max(1) as usize;
                    let start = off as usize;
                    let n = init.len().min(sz);
                    if start + n <= self.data.len() {
                        self.data[start..start + n].copy_from_slice(&init[..n]);
                    }
                }
                self.global_offsets[i] = Some(off);
                continue;
            }
            if g.is_external_only {
                let sym_idx = self.symbols.len() as u32;
                let mut sym = Symbol::named(g.link_name.clone());
                sym.class = SymbolClass::Glo as i64;
                sym.type_ = Ty::LongLong as i64;
                sym.linkage = Linkage::External;
                sym.is_extern_decl = true;
                self.symbols.push(sym);
                self.global_syms[i] = Some(sym_idx);
                continue;
            }
            let sz = self
                .hir
                .types
                .storage_size_of(&g.ty, g.is_allocatable || g.is_pointer)
                .max(1) as usize;
            let al = self
                .hir
                .types
                .storage_align_of(&g.ty, g.is_allocatable || g.is_pointer)
                .max(1) as usize;
            // Align independent static arrays for full-width vector transfers.
            // COMMON and EQUIVALENCE keep their specified offsets.
            let al = if sz >= 64
                && g.ty.array.is_some()
                && !g.is_allocatable
                && !g.is_pointer
                && g.common_alias.is_none()
            {
                al.max(if self.target.is_x86_64() { 32 } else { 16 })
            } else {
                al
            };
            let off = if let Some((cid, off_in_cb)) = g.common_alias {
                let off = self.common_offsets[cid.0 as usize] + off_in_cb as i64;
                if let Some(init) = &g.init_bytes {
                    let start = off as usize;
                    let n = init.len().min(sz);
                    if start + n <= self.data.len() {
                        self.data[start..start + n].copy_from_slice(&init[..n]);
                    }
                }
                off
            } else {
                let mut buf = alloc::vec![0u8; sz];
                if let Some(init) = &g.init_bytes {
                    let n = init.len().min(sz);
                    buf[..n].copy_from_slice(&init[..n]);
                }
                self.alloc_data(&buf, al, false)
            };
            self.global_offsets[i] = Some(off);

            let sym_idx = self.symbols.len() as u32;
            let mut sym = Symbol::named(g.name.clone());
            if g.name != g.link_name {
                sym.asm_name = Some(g.link_name.clone());
            }
            sym.artificial = g.name.starts_with("__");
            sym.class = SymbolClass::Glo as i64;
            sym.val = off;
            sym.data_byte_size = sz as i64;
            sym.data_align = al as i64;
            sym.defined_here = true;
            if g.is_allocatable || g.is_pointer {
                sym.type_ = VOID_PTR;
            } else {
                self.debug_object_type(&g.ty, false)
                    .apply_to_symbol(&mut sym);
            }
            sym.linkage = if g.is_exported {
                Linkage::External
            } else {
                Linkage::Internal
            };
            self.symbols.push(sym);
            self.global_syms[i] = Some(sym_idx);
            if g.is_exported {
                self.exported_objects.push(g.link_name.clone());
            }
        }
    }

    fn predeclare_procs(&mut self) {
        for p in &self.hir.procs {
            if p.is_external_only {
                continue;
            }
            let pc = self.alloc_ent_pc();
            self.proc_pcs.insert(p.id, pc);
            let abi = compute_proc_abi(self, p);
            self.proc_abis.insert(p.id, abi);

            let mut sym = Symbol::named(p.link_name.clone());
            sym.class = SymbolClass::Fun as i64;
            sym.val = pc as i64;
            sym.defined_here = true;
            sym.type_ = if self.hir.main_proc == Some(p.id) {
                Ty::Int as i64
            } else {
                ret_tag_for_abi(&self.proc_abis[&p.id].ret, self.target)
            };
            sym.linkage = if p.is_exported {
                Linkage::External
            } else {
                Linkage::Internal
            };
            self.symbols.push(sym);
            if p.is_exported {
                self.exports.push(ExportedFunction {
                    name: p.link_name.clone(),
                    ent_pc: pc,
                });
            }
        }

        for ep in &self.hir.extern_procs {
            let pc = self.alloc_ent_pc();
            let ret_abi = classify_ret_abi(
                self.target,
                if ep.ret_type.base == BaseType::Void {
                    SubprogramKind::Subroutine
                } else {
                    SubprogramKind::Function
                },
                &ep.ret_type,
                false,
                ep.ret_is_pointer,
                ep.ret_is_allocatable,
            );
            let mut sym = Symbol::named(ep.link_name.clone());
            sym.class = SymbolClass::Fun as i64;
            sym.val = pc as i64;
            sym.defined_here = false;
            sym.linkage = Linkage::External;
            sym.type_ = ret_tag_for_abi(&ret_abi, self.target);
            self.symbols.push(sym);
            self.extern_pcs.insert(ep.id, pc);
            self.extern_function_imports
                .push((pc, ep.link_name.clone()));
        }
    }

    fn lower_all_procs(&mut self) {
        let proc_ids: Vec<ProcId> = self
            .hir
            .procs
            .iter()
            .filter(|p| !p.is_external_only)
            .map(|p| p.id)
            .collect();
        for pid in proc_ids {
            stmt::lower_proc(self, pid);
        }
    }

    fn emit_entry_main(&mut self) {
        let Some(main_pid) = self.hir.main_proc else {
            return;
        };
        let user_pc = self.proc_pcs[&main_pid];
        let ent_pc = self.alloc_ent_pc();
        self.entry_pc = ent_pc;

        let (argc_g, argv_g) = self.ensure_argc_argv_globals();

        let mut b = self.builder(ent_pc, 2);
        b.set_name(String::from("main"));
        let ptr_w = self.ptr_size();
        let ptr_lk = self.ptr_load_kind();
        let mut widths = ArgWidths::default();
        widths.set(0, 4);
        widths.set(1, ptr_w);
        b.set_param_widths(widths);
        b.set_ret_type_tag(Ty::Int as i64, self.target);
        let _alloca = b.alloca_init(0);

        let (argc, argv) = if self.target.is_wasm() {
            (b.param_ref(0, LoadKind::I32), b.param_ref(1, ptr_lk))
        } else {
            let plan = plan_param_regs_aggs(2, &FpMask::EMPTY, self.target.abi(), &[], widths);
            let argc = match plan.placements.first() {
                Some(ArgPlacement::IntReg(_)) => b.param_ref(0, LoadKind::I32),
                _ => b.load_local(2, LoadKind::I32),
            };
            let argv = match plan.placements.get(1) {
                Some(ArgPlacement::IntReg(_)) => b.param_ref(1, LoadKind::I64),
                _ => b.load_local(3, LoadKind::I64),
            };
            (argc, argv)
        };
        let argc64 = b.extend(argc, LoadKind::I32);
        let p_argc = self.emit_runtime_global(&mut b, argc_g);
        b.store(p_argc, argc64, StoreKind::I64);
        let p_argv = self.emit_runtime_global(&mut b, argv_g);
        b.store(p_argv, argv, StoreKind::I64);

        let rc = b.call(
            user_pc,
            Vec::new(),
            0,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        b.set_call_ret_type_tag(rc, Some(Ty::Int as i64));
        let close_pc = runtime::ensure_io_close_units(self);
        let normal = b.imm(0);
        let close_res = b.call(
            close_pc,
            alloc::vec![normal],
            1,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        b.set_call_ret_type_tag(close_res, Some(VOID_TAG));
        b.return_(rc);
        b.place_region_members();
        let mut func = b.finish();
        func.end_pc = ent_pc + 1;
        self.ssa_funcs.push(func);

        let mut sym = Symbol::named(String::from("main"));
        sym.class = SymbolClass::Fun as i64;
        sym.val = ent_pc as i64;
        sym.defined_here = true;
        sym.type_ = Ty::Int as i64;
        sym.linkage = Linkage::External;
        self.symbols.push(sym);
    }

    pub fn ptr_size(&self) -> u32 {
        self.target.ptr_width_bytes() as u32
    }

    pub fn ptr_load_kind(&self) -> LoadKind {
        if self.target.ptr_width_bytes() == 4 {
            LoadKind::U32
        } else {
            LoadKind::I64
        }
    }

    /// The C library's standard stream `n`: 1 for `stdout`, which output to unit 6 with
    /// no file reaches, and 2 for `stderr`, which unit 0 reaches.
    pub fn emit_std_stream(&mut self, b: &mut SsaBuilder, n: usize) -> ValueId {
        let name = match self.target.std_stream(n) {
            StdStream::Data(name) => name,
            StdStream::Array { func, offset } => {
                let iob_b = self.ensure_libc_fn(func, &[], VOID_PTR, false);
                let iob = b.call_c(iob_b, Vec::new(), FpMask::EMPTY, false);
                return b.binop_imm(BinOp::Add, iob, offset);
            }
        };
        let sym_idx = match self.std_syms[n] {
            Some(s) => s,
            None => {
                if let Some(export) = self.target.c_library_binding(name) {
                    let binding = Binding {
                        is_variadic: false,
                        prototyped: false,
                        fixed_args: 0,
                        return_type_tag: None,
                        param_types: Vec::new(),
                        local_name: String::from(name),
                        real_symbol: String::from(export.symbol),
                        is_data: true,
                    };
                    self.bindings.push(((export.dylib, export.path), binding));
                }
                let s = self.symbols.len() as u32;
                let mut sym = Symbol::named(String::from(name));
                sym.class = SymbolClass::Glo as i64;
                sym.type_ = VOID_PTR;
                sym.linkage = Linkage::External;
                sym.is_extern_decl = true;
                self.symbols.push(sym);
                self.std_syms[n] = Some(s);
                s
            }
        };
        let addr = b.imm_data_extern(sym_idx);
        b.load(addr, self.ptr_load_kind())
    }

    /// The `size_t` type tag of the target.
    pub fn size_tag(&self) -> i64 {
        crate::badc_codegen::types::size_t_ty(self.target)
    }

    /// The prototype of `fseek`, or on Windows of `_fseeki64`, whose offset
    /// is 64 bits wide.
    pub fn ensure_fseek(&mut self) -> CCallee {
        let offset = match self.target.is_windows() {
            true => Ty::LongLong as i64,
            false => Ty::Long as i64,
        };
        let params = [VOID_PTR, offset, Ty::Int as i64];
        self.ensure_libc_fn("fseek", &params, Ty::Int as i64, false)
    }

    /// The entry of the runtime's C function `name`, which the link takes from the
    /// C library sources it offers, as it does an external procedure.
    pub fn ensure_runtime_c_fn(&mut self, name: &'static str) -> usize {
        self.runtime_c_fn(name).0
    }

    /// A call of the runtime's C function `name` through the pointer `fptr`, of
    /// [`RUNTIME_C_FNS`]'s prototype, which a typed call signature (Wasm) states.
    pub fn call_runtime_c_through(
        &self,
        b: &mut SsaBuilder,
        name: &str,
        fptr: ValueId,
        args: Vec<ValueId>,
    ) -> ValueId {
        let (params, ret) = runtime_c_prototype(name);
        let (n, conv) = (args.len(), CallConv::Target);
        let v = b.call_indirect(fptr, args, false, n, false, FpMask::EMPTY, conv);
        if self.target.is_wasm() {
            b.set_call_arg_widths(v, prototype_arg_widths(&params, self.target));
            b.set_call_ret_type_tag(v, Some(ret));
        }
        v
    }

    /// The runtime's C function `name` and its callee of [`RUNTIME_C_FNS`]'s prototype.
    pub fn runtime_c_fn(&mut self, name: &'static str) -> (usize, CCallee) {
        let (params, ret) = runtime_c_prototype(name);
        if let Some(&pc) = self.runtime_pcs.get(name) {
            let callee = CCallee::prototyped(pc, &params, ret, false, self.target);
            return (pc, callee);
        }
        let pc = self.push_extern_c_fn(name);
        let sym = self.symbols.last_mut().expect("the function's symbol");
        sym.type_ = ret;
        sym.fn_type.params.types = params.clone();
        sym.fn_type.params.prototyped = true;
        self.runtime_pcs.insert(name, pc);
        (
            pc,
            CCallee::prototyped(pc, &params, ret, false, self.target),
        )
    }

    fn push_extern_c_fn(&mut self, name: &str) -> usize {
        let pc = self.alloc_ent_pc();
        let mut sym = Symbol::named(String::from(name));
        sym.class = SymbolClass::Fun as i64;
        sym.val = pc as i64;
        sym.defined_here = false;
        sym.linkage = Linkage::External;
        sym.type_ = Ty::LongLong as i64;
        self.symbols.push(sym);
        self.extern_function_imports.push((pc, String::from(name)));
        pc
    }

    /// The C library function `name`: its binding where the target's headers
    /// bind it, else an external function the link takes from badc's C library.
    pub fn ensure_libc_fn(
        &mut self,
        name: &str,
        param_types: &[i64],
        ret_tag: i64,
        is_variadic: bool,
    ) -> CCallee {
        if let Some(&f) = self.binding_map.get(name) {
            return f;
        }
        let Some(export) = self
            .target
            .c_library_binding(c_function_name(self.target, name))
        else {
            let ret_tag = if ret_tag == 0 { VOID_TAG } else { ret_tag };
            let pc = self.push_extern_c_fn(name);
            let sym = self.symbols.last_mut().expect("the function's symbol");
            sym.type_ = ret_tag;
            sym.fn_type.params.types = param_types.to_vec();
            sym.fn_type.params.variadic = is_variadic;
            sym.fn_type.params.prototyped = true;
            let f = CCallee::prototyped(pc, param_types, ret_tag, is_variadic, self.target);
            self.binding_map.insert(String::from(name), f);
            return f;
        };
        let f = self.push_binding(
            name,
            (export.dylib, export.path),
            export.symbol,
            param_types,
            ret_tag,
            is_variadic,
        );
        self.binding_map.insert(String::from(name), f);
        f
    }

    /// Kernel32's function `name`, on Windows.
    pub fn ensure_kernel32_fn(&mut self, name: &str, param_types: &[i64], ret_tag: i64) -> CCallee {
        if let Some(&f) = self.binding_map.get(name) {
            return f;
        }
        let f = self.push_binding(
            name,
            ("kernel32", "kernel32.dll"),
            name,
            param_types,
            ret_tag,
            false,
        );
        self.binding_map.insert(String::from(name), f);
        f
    }

    fn push_binding(
        &mut self,
        name: &str,
        library: Library,
        symbol: &str,
        param_types: &[i64],
        ret_tag: i64,
        is_variadic: bool,
    ) -> CCallee {
        let binding = Binding {
            is_variadic,
            prototyped: true,
            fixed_args: param_types.len(),
            return_type_tag: (ret_tag != 0).then_some(ret_tag),
            param_types: param_types.to_vec(),
            local_name: String::from(name),
            real_symbol: String::from(symbol),
            is_data: false,
        };
        self.bindings.push((library, binding));
        CCallee::Binding(self.bindings.len() as i64 - 1)
    }

    fn finish(self) -> Program {
        let mut dylibs: Vec<DylibSpec> = Vec::new();
        for ((name, path), binding) in self.bindings {
            match dylibs.last_mut() {
                Some(last) if last.path == path => last.bindings.push(binding),
                _ => dylibs.push(DylibSpec {
                    name: String::from(name),
                    path: String::from(path),
                    bindings: alloc::vec![binding],
                    own_header: true,
                }),
            }
        }

        let source_files: Vec<String> = if self.debug_sources.is_empty() {
            alloc::vec![String::from("<fortran>")]
        } else {
            self.debug_sources.iter().map(|(n, _)| n.clone()).collect()
        };
        let source_path = source_files
            .get(self.primary_source_idx)
            .or_else(|| source_files.first())
            .cloned()
            .unwrap_or_default();
        let entry_name = if self.entry_pc != 0 {
            Some(String::from("main"))
        } else {
            None
        };

        Program {
            target: self.target,
            strict_align: false,
            data: self.data,
            file_asm: Vec::new(),
            asm_weak_names: Vec::new(),
            asm_global_names: Vec::new(),
            asm_definitions: Default::default(),
            asm_visibility: Vec::new(),
            variant_pcs: Vec::new(),
            asm_unit: false,
            asm_file_names: Vec::new(),
            asm_idents: Vec::new(),
            data_align: self.data_align,
            image_align_error: None,
            data_ro_len: 0,
            data_relro_len: 0,
            zero_fill_len: 0,
            data_object_starts: self.data_object_starts,
            const_data_ranges: self.const_data_ranges,
            data_pad_ranges: self.data_pad_ranges,
            data_align_marks: self.data_align_marks,
            entry_pc: self.entry_pc,
            frames: Default::default(),
            warnings: Vec::new(),
            diag_control: Default::default(),
            notes: Vec::new(),
            tls_data: Vec::new(),
            tls_init_size: 0,
            tls_zero_fill_len: 0,
            tls_align: 8,
            data_relocs: Vec::new(),
            extern_data_relocs: Vec::new(),
            code_relocs: Vec::new(),
            sys_trampolines: Vec::new(),
            bind_trampoline_slots: false,
            weak_refs_by_name: true,
            interposable_refs: false,
            no_plt_calls: false,
            fp_contract_fast: false,
            tls_data_relocs: Vec::new(),
            tls_extern_data_relocs: Vec::new(),
            tls_code_relocs: Vec::new(),
            exports: self.exports,
            exported_objects: self.exported_objects,
            dylibs,
            dllmain_pc: None,
            source_files,
            dwarf_language: crate::badc_codegen::program::DW_LANG_C99,
            debug_names: entry::debug_names(self.hir),
            source_path,
            variables: self.variables,
            structs: self.structs,
            quals: Default::default(),
            typedefs: Vec::new(),
            prototypes: Vec::new(),
            zig_translation: String::new(),
            enums: Vec::new(),
            entry_name,
            entry_pragma: None,
            default_libs: Vec::new(),
            linker_directives: Vec::new(),
            auto_includes: Vec::new(),
            freestanding: false,
            library_fns: LibraryFn::ALL.to_vec(),
            x86_features: crate::badc_codegen::X86Features::NONE,
            no_fp_regs: false,
            wasm_simd128: false,
            subsystem: None,
            bodies: crate::badc_codegen::ssa::bodies::Bodies::new(
                crate::badc_codegen::ssa::bodies::SsaBodies(self.ssa_funcs),
            ),
            symbols: self.symbols,
            extern_function_imports: self.extern_function_imports,
            init_funcs: Vec::new(),
            function_aliases: Vec::new(),
        }
    }
}

pub(crate) fn c5_base_tag(base: BaseType) -> i64 {
    match base {
        BaseType::Void => VOID_TAG,
        BaseType::Integer(1) | BaseType::Logical(1) => Ty::Char as i64,
        BaseType::Integer(2) | BaseType::Logical(2) => Ty::Short as i64,
        BaseType::Integer(4) | BaseType::Logical(4) => Ty::Int as i64,
        BaseType::Integer(8) | BaseType::Logical(8) => Ty::LongLong as i64,
        BaseType::Real(4) => Ty::Float as i64,
        BaseType::Real(8) => Ty::Double as i64,
        BaseType::CPtr | BaseType::Procedure => VOID_PTR,
        _ => Ty::LongLong as i64,
    }
}

pub(crate) fn ret_tag_for_abi(ret: &RetAbi, target: Target) -> i64 {
    match ret {
        RetAbi::Scalar(bt) => c5_base_tag(*bt),
        RetAbi::AltReturnI32 => Ty::Int as i64,
        RetAbi::ComplexOutPtr { .. } if matches!(target, Target::PeX64(_)) => Ty::LongLong as i64,
        RetAbi::ComplexRegs { .. } => Ty::LongLong as i64,
        RetAbi::CStruct { ty, .. } => *ty,
        RetAbi::Void | RetAbi::CharHidden | RetAbi::HiddenPtr | RetAbi::ComplexOutPtr { .. } => {
            VOID_TAG
        }
    }
}

pub(crate) fn load_store_for_scalar_on(
    base: BaseType,
    target: Target,
) -> (LoadKind, StoreKind, bool, bool, u32) {
    if base == BaseType::CPtr && target.ptr_width_bytes() == 4 {
        return (LoadKind::U32, StoreKind::I32, false, false, 4);
    }
    load_store_for_scalar(base)
}

pub(crate) fn load_store_for_scalar(base: BaseType) -> (LoadKind, StoreKind, bool, bool, u32) {
    match base {
        BaseType::Integer(1) | BaseType::Logical(1) => {
            (LoadKind::I8, StoreKind::I8, false, false, 1)
        }
        BaseType::Integer(2) | BaseType::Logical(2) => {
            (LoadKind::I16, StoreKind::I16, false, false, 2)
        }
        BaseType::Integer(4) | BaseType::Logical(4) => {
            (LoadKind::I32, StoreKind::I32, false, false, 4)
        }
        BaseType::Integer(8) | BaseType::Logical(8) => {
            (LoadKind::I64, StoreKind::I64, false, false, 8)
        }
        BaseType::Real(4) => (LoadKind::F32, StoreKind::F32, true, true, 4),
        BaseType::Real(8) => (LoadKind::F64, StoreKind::F64, true, false, 8),
        _ => (LoadKind::I64, StoreKind::I64, false, false, 8),
    }
}

/// Build the host-ABI [`AggDesc`] for `COMPLEX(4)` (`{f32, f32}`) or `COMPLEX(8)` (`{f64, f64}`).
pub(crate) fn complex_agg_desc(kind: u8) -> AggDesc {
    if kind <= 4 {
        AggDesc {
            size: 8,
            align: 4,
            member_align: 4,
            fields: alloc::vec![
                FlatField {
                    offset: 0,
                    size: 4,
                    kind: ScalarKind::F32,
                    align: 4,
                    no_class: false,
                },
                FlatField {
                    offset: 4,
                    size: 4,
                    kind: ScalarKind::F32,
                    align: 4,
                    no_class: false,
                },
            ],
            homogeneous: HomogeneousAggregate::new(ScalarKind::F32, 4, 2),
            kind: crate::badc_codegen::ir::AggKind::Composite,
        }
    } else {
        AggDesc {
            size: 16,
            align: 8,
            member_align: 8,
            fields: alloc::vec![
                FlatField {
                    offset: 0,
                    size: 8,
                    kind: ScalarKind::F64,
                    align: 8,
                    no_class: false,
                },
                FlatField {
                    offset: 8,
                    size: 8,
                    kind: ScalarKind::F64,
                    align: 8,
                    no_class: false,
                },
            ],
            homogeneous: HomogeneousAggregate::new(ScalarKind::F64, 8, 2),
            kind: crate::badc_codegen::ir::AggKind::Composite,
        }
    }
}

/// Whether an array-valued function returns a runtime descriptor via `RetAbi::HiddenPtr`
/// (true for `ALLOCATABLE`/`POINTER`/assumed-shape AND automatic dynamic-size array returns).
pub(crate) fn ret_uses_descriptor(ret_ty: &FType) -> bool {
    ret_ty.is_array()
        && (ret_ty.uses_descriptor()
            || ret_ty
                .array
                .as_ref()
                .is_some_and(|a| a.const_len().is_none())
            || matches!(
                ret_ty.base,
                BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
            ))
}

/// Configure return aggregate descriptor, FP return flag, and C5 return type tag on `b`.
/// Returns `(ret_agg_idx, ret_is_fp)`.
pub(crate) fn configure_builder_ret_abi(
    b: &mut SsaBuilder,
    ret: &RetAbi,
    target: Target,
    is_main: bool,
) -> (Option<u32>, bool) {
    let ret_agg_idx = ret.agg_desc().map(|desc| {
        let idx = b.intern_agg_desc(desc.clone());
        b.set_ret_agg(idx);
        idx
    });
    let ret_is_fp = match ret {
        RetAbi::Scalar(bt) => {
            b.set_ret_is_fp(bt.is_real());
            b.set_ret_type_tag(c5_base_tag(*bt), target);
            bt.is_real()
        }
        RetAbi::AltReturnI32 => {
            b.set_ret_is_fp(false);
            b.set_ret_type_tag(Ty::Int as i64, target);
            false
        }
        RetAbi::ComplexOutPtr { .. } if matches!(target, Target::PeX64(_)) => {
            b.set_ret_is_fp(false);
            b.set_ret_type_tag(Ty::LongLong as i64, target);
            false
        }
        RetAbi::ComplexRegs { .. } => {
            b.set_ret_is_fp(false);
            false
        }
        RetAbi::CStruct { ty, how } => {
            b.set_ret_is_fp(false);
            b.set_ret_type_tag(*ty, target);
            if matches!(how, StructReturnAbi::Indirect(_)) {
                let slot = b.alloc_synthetic_local();
                b.set_indirect_result_slot(slot);
            }
            false
        }
        _ => {
            b.set_ret_is_fp(false);
            if is_main {
                b.set_ret_type_tag(Ty::Int as i64, target);
            } else {
                b.set_ret_type_tag(VOID_TAG, target);
            }
            false
        }
    };
    (ret_agg_idx, ret_is_fp)
}

/// Unpack all incoming ABI parameters in entry block 0 according to `target` calling convention.
/// A structure passed as its bytes lands in a frame slot and reads as the slot's address;
/// the second result holds the interned layouts of those, by slot.
pub(crate) fn unpack_abi_params(
    b: &mut SsaBuilder,
    slots: &[AbiSlot],
    aggs: &[Option<AggArg>],
    fp_mask: &FpMask,
    widths: ArgWidths,
    target: Target,
) -> (Vec<ValueId>, Vec<Option<u32>>) {
    let n = slots.len();
    let (mut plan, mut descs, mut locals) = (
        alloc::vec![None; n],
        alloc::vec![None; n],
        alloc::vec![0i64; n],
    );
    for (i, agg) in aggs.iter().enumerate() {
        if let Some(AggArg::Bytes(desc)) = agg {
            locals[i] =
                b.alloc_synthetic_struct(i64::from(desc.size.max(1)), i64::from(desc.align.max(1)));
            plan[i] = Some(ArgAgg::new(desc, target.abi()));
            descs[i] = Some(b.intern_agg_desc(desc.clone()));
        }
    }
    if descs.iter().any(Option::is_some) {
        b.set_param_aggs(descs.clone(), locals.clone());
    }
    let plan = plan_param_regs_aggs(n, fp_mask, target.abi(), &plan, widths);
    let mut incoming = alloc::vec![None; n];
    for (i, s) in slots.iter().enumerate() {
        if descs[i].is_some() {
            continue;
        }
        let mark = |b: &mut SsaBuilder, r| if s.is_f32 { b.mark_f32(r) } else { r };
        incoming[i] = Some(match plan.placements.get(i) {
            _ if target.is_wasm() => {
                let r = b.param_ref(i as u32, s.load);
                mark(b, r)
            }
            Some(ArgPlacement::IntReg(_)) => {
                let rk = match s.load {
                    k @ (LoadKind::I8 | LoadKind::I16 | LoadKind::I32) => k,
                    _ => LoadKind::I64,
                };
                b.param_ref(i as u32, rk)
            }
            Some(ArgPlacement::FpReg(_)) => {
                let r = b.param_ref(i as u32, s.load);
                mark(b, r)
            }
            _ => {
                let r = b.load_local(2 + i as i64, s.load);
                mark(b, r)
            }
        });
    }
    let vals = (incoming.into_iter().zip(locals))
        .map(|(v, slot)| v.unwrap_or_else(|| b.local_addr(slot)))
        .collect();
    (vals, descs)
}

/// Classify a Fortran procedure's return ABI under `target`.
pub(crate) fn classify_ret_abi(
    target: Target,
    kind: SubprogramKind,
    ret_type: &FType,
    has_alt_returns: bool,
    ret_is_pointer: bool,
    ret_is_allocatable: bool,
) -> RetAbi {
    if kind == SubprogramKind::Subroutine {
        return if has_alt_returns {
            RetAbi::AltReturnI32
        } else {
            RetAbi::Void
        };
    }
    if ret_type.is_array() {
        return RetAbi::HiddenPtr;
    }
    if (ret_is_pointer || ret_is_allocatable)
        && !matches!(
            ret_type.base,
            BaseType::Character(CharLen::Deferred | CharLen::Dynamic)
        )
    {
        return RetAbi::Scalar(BaseType::CPtr);
    }
    match ret_type.base {
        BaseType::Void => RetAbi::Void,
        BaseType::Character(CharLen::Deferred | CharLen::Dynamic) => RetAbi::HiddenPtr,
        BaseType::Character(_) => RetAbi::CharHidden,
        BaseType::Derived(_) => RetAbi::HiddenPtr,
        BaseType::Complex(k) => {
            if target.is_wasm() || (matches!(target, Target::PeX64(_)) && k >= 8) {
                RetAbi::ComplexOutPtr { kind: k }
            } else {
                RetAbi::ComplexRegs {
                    kind: k,
                    desc: complex_agg_desc(k),
                }
            }
        }
        scalar => RetAbi::Scalar(scalar),
    }
}

fn compute_proc_abi(m: &ModuleIrGen<'_>, proc: &HirProc) -> ProcAbi {
    let target = m.target;
    let has_alt = proc.params.iter().any(|p| p.is_alt_return);
    let ret = m.ret_abi(
        proc.kind,
        &proc.ret_type,
        has_alt,
        proc.ret_is_pointer,
        proc.ret_is_allocatable,
        proc.bind_c,
    );
    let mut slots = Vec::new();
    let mut fp_mask = FpMask::EMPTY;
    let mut widths = ArgWidths::default();
    let mut extra_widths = Vec::new();

    let mut push_slot = |slot: AbiSlot| -> usize {
        let idx = slots.len();
        if slot.is_fp {
            fp_mask.set(idx);
        }
        if idx < 64 {
            widths.set(idx, slot.bytes);
        } else {
            extra_widths.push(slot.bytes as u8);
        }
        slots.push(slot);
        idx
    };

    let ptr_w = target.ptr_width_bytes() as u32;
    let ptr_slot = AbiSlot {
        is_fp: false,
        is_f32: false,
        load: if ptr_w == 4 {
            LoadKind::U32
        } else {
            LoadKind::I64
        },
        bytes: ptr_w,
    };
    let i64_slot = AbiSlot {
        is_fp: false,
        is_f32: false,
        load: LoadKind::I64,
        bytes: 8,
    };

    // Leading hidden return parameters.
    match &ret {
        RetAbi::CharHidden => {
            push_slot(ptr_slot); // res_ptr
            push_slot(i64_slot); // res_len (i64)
        }
        r if r.takes_out_ptr() => {
            push_slot(ptr_slot); // res_ptr
        }
        _ => {}
    }

    let mut user_param_slots = Vec::new();
    let mut char_param_indices = Vec::new();
    let mut c_structs = Vec::new();
    for (p_idx, p) in proc.params.iter().enumerate() {
        if p.is_alt_return {
            continue;
        }
        let s_idx = if param_passed_as_c_struct(&p.ty, p.is_value, p.is_optional, proc.bind_c) {
            let agg = m.c_struct_arg(p.ty.base);
            let idx = push_slot(AbiSlot {
                bytes: agg_arg_width(&agg, target),
                ..ptr_slot
            });
            c_structs.push((idx, agg));
            idx
        } else if param_passed_by_value(&p.ty, p.is_value, p.is_optional) {
            let (load, _, is_fp, is_f32, bytes) = load_store_for_scalar_on(p.ty.base, target);
            push_slot(AbiSlot {
                is_fp,
                is_f32,
                load,
                bytes,
            })
        } else {
            push_slot(ptr_slot)
        };
        user_param_slots.push(s_idx);
        if param_has_hidden_char_len(&p.ty, p.is_allocatable, p.is_pointer) {
            char_param_indices.push(p_idx);
        }
    }

    // Trailing hidden character lengths (gfortran ABI).
    let mut char_len_slots = Vec::new();
    for p_idx in char_param_indices {
        let len_slot = push_slot(i64_slot);
        char_len_slots.push((p_idx, len_slot));
    }

    // Trailing hidden static link for internal `CONTAINS` procedures.
    let static_link_slot = if proc.host_proc.is_some() {
        Some(push_slot(ptr_slot))
    } else {
        None
    };
    let mut aggs = alloc::vec![None; slots.len()];
    for (idx, agg) in c_structs {
        aggs[idx] = Some(agg);
    }

    ProcAbi {
        ret,
        slots,
        fp_mask,
        widths,
        extra_widths,
        user_param_slots,
        char_len_slots,
        static_link_slot,
        aggs,
    }
}

/// The width of the argument word a structure passed as `agg` takes: its size on
/// wasm up to four bytes, else eight, as C's calls record it.
pub(crate) fn agg_arg_width(agg: &AggArg, target: Target) -> u32 {
    match agg {
        AggArg::Bytes(d) if target.is_wasm() && d.size <= 4 => 4,
        AggArg::Bytes(_) => 8,
        _ => target.ptr_width_bytes() as u32,
    }
}

#[cfg(test)]
mod runtime_c_tests {
    /// Each prototype of [`super::RUNTIME_C_FNS`] is that of the function's definition.
    #[test]
    fn the_runtime_prototypes_match_the_c_definitions() {
        let sources = [
            include_str!("../../../libc/lib/fortran_cond.c"),
            include_str!("../../../libc/lib/fortran_fmt.c"),
            include_str!("../../../libc/lib/fortran_fmtcheck.c"),
            include_str!("../../../libc/lib/fortran_ioerr.c"),
            include_str!("../../../libc/lib/fortran_iomsg.c"),
            include_str!("../../../libc/lib/fortran_rec.c"),
            include_str!("../../../libc/lib/fortran_unit.c"),
        ];
        let letter = |c: &str| match c.trim() {
            t if t.contains('*') => 'p',
            "void" => 'v',
            t if t.starts_with("double") => 'd',
            _ => 'i',
        };
        for &(name, params, ret) in super::RUNTIME_C_FNS {
            let defines = |l: &&str| {
                let head = l.split('(').next().unwrap_or("");
                let before = head.strip_suffix(name).and_then(|h| h.chars().last());
                l.ends_with('{') && matches!(before, Some(' ' | '*'))
            };
            let def = (sources.iter().flat_map(|s| s.lines()))
                .find(defines)
                .unwrap_or_else(|| panic!("no definition of {name}"));
            let (head, args) = def.split_once('(').unwrap();
            let ret_ty = head.trim_end_matches(name).trim();
            let args = args.trim_end_matches(") {");
            let got: alloc::string::String = args.split(',').map(letter).collect();
            assert_eq!((got.as_str(), letter(ret_ty)), (params, ret), "{def}");
        }
    }
}
