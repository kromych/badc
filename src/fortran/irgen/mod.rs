//! Direct SSA IR lowering from Fortran HIR onto `badc::c5::program::Program`.

pub(crate) mod expr;
pub(crate) mod intrinsics;
pub(crate) mod io;
pub(crate) mod runtime;
pub(crate) mod stmt;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::abi_classify::{FlatField, HomogeneousAggregate, ScalarKind};
use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::codegen::{ArgPlacement, CallConv, StdStream, Target, plan_param_regs_aggs};
use crate::c5::compiler::types::struct_ty_for;
use crate::c5::compiler::{StructDef, StructField};
use crate::c5::debug_info::{ObjectType, Shape, TypeShapes, VOID_PTR, VOID_TAG, int_tag};
use crate::c5::ir::{
    AggDesc, ArgWidths, BinOp, FpMask, FunctionSsa, Inst, LoadKind, StoreKind, ValueId,
};
use crate::c5::preprocessor::{Binding, DylibSpec};
use crate::c5::program::{ExportedFunction, Program, VariableInfo};
use crate::c5::symbol::{Linkage, Symbol};
use crate::c5::token::{Token, Ty};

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
    pub weak_refs_by_name: bool,
}

/// Lower a semantically analyzed Fortran [`HirProgram`] into a [`Program`].
pub fn lower_to_program(hir: &HirProgram, target: Target, opts: LowerOptions) -> Program {
    let mut m = ModuleIrGen::new(hir, target, opts);
    m.layout_commons_and_globals();
    m.predeclare_procs();
    m.lower_all_procs();
    m.emit_entry_main();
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
}

impl RetAbi {
    pub fn agg_desc(&self) -> Option<&AggDesc> {
        match self {
            RetAbi::ComplexRegs { desc, .. } => Some(desc),
            _ => None,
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
}

/// C library selector for libc / libm external calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CLib {
    C,
    Math,
}

impl CLib {
    fn name_and_path(self, target: Target) -> (&'static str, &'static str) {
        match (self, target) {
            (_, Target::MacOSAarch64) => ("libc", "/usr/lib/libSystem.B.dylib"),
            (CLib::C, Target::LinuxX64 | Target::LinuxAarch64) => ("libc", "libc.so.6"),
            (CLib::Math, Target::LinuxX64 | Target::LinuxAarch64) => ("libm", "libm.so.6"),
            (CLib::C, Target::WindowsX64 | Target::WindowsAarch64) => ("libc", "msvcrt.dll"),
            (CLib::Math, Target::WindowsX64 | Target::WindowsAarch64) => {
                ("ucrtbase", "ucrtbase.dll")
            }
            (_, Target::Wasm32 | Target::Wasm64) => ("env", "env"),
            (_, Target::Wasm32Wasi | Target::Wasm64Wasi) => {
                ("wasi_snapshot_preview1", "wasi_snapshot_preview1")
            }
        }
    }
}

pub(crate) fn c_lib_for(target: Target, name: &str) -> (CLib, &str) {
    let is_math = matches!(
        name,
        "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "atan2"
            | "sinh"
            | "cosh"
            | "tanh"
            | "exp"
            | "log"
            | "log10"
            | "pow"
            | "sqrt"
            | "fabs"
            | "floor"
            | "ceil"
            | "round"
            | "trunc"
            | "fmod"
            | "hypot"
            | "erf"
            | "erfc"
            | "tgamma"
            | "lgamma"
            | "frexp"
            | "ldexp"
            | "nextafter"
            | "nextafterf"
    );
    if !is_math {
        if target.is_windows() {
            return match name {
                "snprintf" => (CLib::C, "_snprintf"),
                "strtoll" => (CLib::C, "_strtoi64"),
                "fseek" => (CLib::C, "_fseeki64"),
                _ => (CLib::C, name),
            };
        }
        return (CLib::C, name);
    }
    match target {
        Target::MacOSAarch64
        | Target::Wasm32
        | Target::Wasm32Wasi
        | Target::Wasm64
        | Target::Wasm64Wasi => (CLib::C, name),
        Target::LinuxX64 | Target::LinuxAarch64 => (CLib::Math, name),
        Target::WindowsX64 | Target::WindowsAarch64 => match name {
            "hypot" => (CLib::C, "_hypot"),
            "nextafter" => (CLib::C, "_nextafter"),
            "acos" | "asin" | "atan" | "atan2" | "ceil" | "cos" | "cosh" | "exp" | "fabs"
            | "floor" | "fmod" | "ldexp" | "log" | "log10" | "sin" | "sinh" | "sqrt" | "tan"
            | "tanh" => (CLib::C, name),
            _ => (CLib::Math, name),
        },
    }
}

/// Offset and weak external symbol index for a shared Fortran runtime global.
pub(crate) type RuntimeGlobal = (i64, u32);

/// Default xorshift64* initial PRNG seed when the weak runtime state starts at 0.
pub(crate) const DEFAULT_RNG_SEED: i64 = 0x2545_F491_4F6C_DD1Du64 as i64;

/// Module-level SSA IR generator for Fortran.
pub(crate) struct ModuleIrGen<'a> {
    pub hir: &'a HirProgram,
    pub target: Target,
    pub debug_sources: Vec<(String, LineMap)>,
    pub primary_source_idx: usize,
    pub weak_refs_by_name: bool,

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

    pub bindings: Vec<(CLib, Binding)>,
    pub binding_map: BTreeMap<String, i64>,
    /// The extern symbol bound to the C library's `stdout` object, once referenced.
    pub stdout_sym: Option<u32>,
    pub string_cache: BTreeMap<Vec<u8>, i64>,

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
    fn new(hir: &'a HirProgram, target: Target, opts: LowerOptions) -> Self {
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
            debug_sources: opts.debug_sources,
            primary_source_idx: opts.primary_source_idx,
            weak_refs_by_name: opts.weak_refs_by_name,
            data: alloc::vec![0u8; crate::c5::layout::DATA_GUARD],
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
            stdout_sym: None,
            string_cache: BTreeMap::new(),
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
        if let Some(&off) = self.string_cache.get(&key) {
            return off;
        }
        let off = self.alloc_data(&key, 1, true);
        self.string_cache.insert(key, off);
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

        let mut b = SsaBuilder::new(thunk_pc, thunk_slots.len(), false);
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
        let mut call_args = unpack_abi_params(
            &mut b,
            thunk_slots,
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
        if matches!(orig_abi.ret, RetAbi::Scalar(BaseType::Real(4))) {
            b.mark_f32(res);
        }

        match &orig_abi.ret {
            RetAbi::ComplexRegs { kind, .. } => {
                let rs = b.alloc_synthetic_struct(i64::from(*kind) * 2, i64::from(*kind));
                if let Some(aidx) = ret_agg_idx {
                    b.set_call_ret_agg(res, aidx, rs);
                }
                let addr = b.local_addr(rs);
                b.return_(addr);
            }
            RetAbi::ComplexOutPtr { .. } if self.target == Target::WindowsX64 => {
                b.return_(out_ptr_arg.unwrap_or(res));
            }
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

        let mut sym = make_symbol(thunk_name, Token::Id as i64);
        sym.class = Token::Fun as i64;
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
        let mut sym = make_symbol(String::from(name), Token::Id as i64);
        sym.class = Token::Glo as i64;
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
        (off, sym_idx)
    }

    pub fn emit_runtime_global(&self, b: &mut SsaBuilder, g: RuntimeGlobal) -> ValueId {
        if self.weak_refs_by_name {
            b.imm_data_extern(g.1)
        } else {
            b.imm_data(g.0)
        }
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
            let mut sym = make_symbol(cb.link_name.clone(), Token::Id as i64);
            sym.class = Token::Glo as i64;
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
                let mut sym = make_symbol(g.link_name.clone(), Token::Id as i64);
                sym.class = Token::Glo as i64;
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
            let mut sym = make_symbol(g.name.clone(), Token::Id as i64);
            if g.name != g.link_name {
                sym.asm_name = Some(g.link_name.clone());
            }
            sym.artificial = g.name.starts_with("__");
            sym.class = Token::Glo as i64;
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
            let abi = compute_proc_abi(self.target, p);
            self.proc_abis.insert(p.id, abi);

            let mut sym = make_symbol(p.link_name.clone(), Token::Id as i64);
            sym.class = Token::Fun as i64;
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
            let mut sym = make_symbol(ep.link_name.clone(), Token::Id as i64);
            sym.class = Token::Fun as i64;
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

        let mut b = SsaBuilder::new(ent_pc, 2, false);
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
        let close_res = b.call(
            close_pc,
            Vec::new(),
            0,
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

        let mut sym = make_symbol(String::from("main"), Token::Id as i64);
        sym.class = Token::Fun as i64;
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

    /// The C library's `stdout` stream, which output to a unit with no file reaches.
    pub fn emit_stdout_stream(&mut self, b: &mut SsaBuilder) -> ValueId {
        let name = match self.target.std_stream(1) {
            StdStream::Data(name) => name,
            StdStream::Array { func, offset } => {
                let iob_b = self.ensure_libc_fn(func, &[], Ty::LongLong as i64, false);
                let iob = b.call_ext(iob_b, Vec::new(), FpMask::EMPTY, false);
                return b.binop_imm(BinOp::Add, iob, offset);
            }
        };
        let sym_idx = match self.stdout_sym {
            Some(s) => s,
            None => {
                if !self.target.is_wasm() {
                    let (lib, _) = c_lib_for(self.target, name);
                    let real_symbol = if self.target == Target::MacOSAarch64 {
                        format!("_{name}")
                    } else {
                        String::from(name)
                    };
                    let binding = Binding {
                        is_variadic: false,
                        prototyped: false,
                        fixed_args: 0,
                        return_type_tag: None,
                        param_types: Vec::new(),
                        local_name: String::from(name),
                        real_symbol,
                        is_data: true,
                    };
                    self.bindings.push((lib, binding));
                }
                let s = self.symbols.len() as u32;
                let mut sym = make_symbol(String::from(name), Token::Id as i64);
                sym.class = Token::Glo as i64;
                sym.type_ = VOID_PTR;
                sym.linkage = Linkage::External;
                sym.is_extern_decl = true;
                self.symbols.push(sym);
                self.stdout_sym = Some(s);
                s
            }
        };
        let addr = b.imm_data_extern(sym_idx);
        b.load(addr, self.ptr_load_kind())
    }

    pub fn ensure_libc_fn(
        &mut self,
        name: &str,
        param_types: &[i64],
        ret_tag: i64,
        is_variadic: bool,
    ) -> i64 {
        if let Some(&idx) = self.binding_map.get(name) {
            return idx;
        }
        let (lib, sym_name) = c_lib_for(self.target, name);
        let real_symbol = if self.target == Target::MacOSAarch64 {
            format!("_{sym_name}")
        } else {
            String::from(sym_name)
        };
        let return_type_tag = if ret_tag == 0 { None } else { Some(ret_tag) };
        let binding = Binding {
            is_variadic,
            prototyped: true,
            fixed_args: param_types.len(),
            return_type_tag,
            param_types: param_types.to_vec(),
            local_name: String::from(name),
            real_symbol,
            is_data: false,
        };
        let idx = self.bindings.len() as i64;
        self.bindings.push((lib, binding));
        self.binding_map.insert(String::from(name), idx);
        idx
    }

    fn rewrite_wasm_libc_calls(&mut self) {
        struct ResolvedLibc {
            target_pc: usize,
            fixed_widths: Vec<u8>,
            ret_tag: i64,
            is_variadic: bool,
        }
        let old_bindings = core::mem::take(&mut self.bindings);
        let mut resolved: Vec<Option<ResolvedLibc>> = Vec::with_capacity(old_bindings.len());
        let mut pc_by_name: BTreeMap<String, usize> = BTreeMap::new();
        for (_, binding) in old_bindings {
            if binding.is_data {
                resolved.push(None);
                continue;
            }
            let (fixed_widths, ret_tag, is_variadic) =
                wasm_libc_sig(&binding.real_symbol, self.target);
            let pc = if let Some(&existing) = pc_by_name.get(&binding.real_symbol) {
                existing
            } else {
                let pc = self.alloc_ent_pc();
                let mut sym = make_symbol(binding.real_symbol.clone(), Token::Id as i64);
                sym.class = Token::Fun as i64;
                sym.val = pc as i64;
                sym.defined_here = false;
                sym.linkage = Linkage::External;
                sym.type_ = ret_tag;
                sym.fn_type.params.prototyped = true;
                sym.fn_type.params.variadic = is_variadic;
                self.symbols.push(sym);
                self.extern_function_imports
                    .push((pc, binding.real_symbol.clone()));
                pc_by_name.insert(binding.real_symbol.clone(), pc);
                pc
            };
            resolved.push(Some(ResolvedLibc {
                target_pc: pc,
                fixed_widths,
                ret_tag,
                is_variadic,
            }));
        }

        for func in &mut self.ssa_funcs {
            for inst in &mut func.insts {
                let bidx = match inst {
                    Inst::CallExt { binding_idx, .. } => *binding_idx as usize,
                    _ => continue,
                };
                let Some(ResolvedLibc {
                    target_pc,
                    fixed_widths,
                    ret_tag,
                    is_variadic,
                }) = resolved.get(bidx).and_then(Option::as_ref)
                else {
                    continue;
                };
                let prev = core::mem::replace(inst, Inst::Undef);
                let Inst::CallExt { mut call, .. } = prev else {
                    unreachable!();
                };
                let mut widths = ArgWidths::default();
                let mut extra_widths = Vec::new();
                let mut low_word_args = 0u64;
                for i in 0..call.args.len() {
                    let w = fixed_widths.get(i).copied().unwrap_or(8);
                    if i < 64 {
                        widths.set(i, u32::from(w));
                        if !call.fp_arg_mask.has(i) && w <= 4 {
                            low_word_args |= 1u64 << i;
                        }
                    } else {
                        extra_widths.push(w);
                    }
                }
                call.arg_widths = widths;
                call.extra_arg_widths = extra_widths;
                call.low_word_args = low_word_args;
                call.fixed_args = fixed_widths.len();
                call.callee_variadic = *is_variadic;
                call.ret_type_tag = Some(*ret_tag);
                *inst = Inst::Call {
                    target_pc: *target_pc,
                    call,
                };
            }
        }
    }

    fn finish(mut self) -> Program {
        if self.target.is_wasm() {
            self.rewrite_wasm_libc_calls();
        }
        let mut dylibs: Vec<DylibSpec> = Vec::new();
        for (lib, binding) in self.bindings {
            let (name, path) = lib.name_and_path(self.target);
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
            data: self.data,
            file_asm: Vec::new(),
            asm_weak_names: Vec::new(),
            asm_global_names: Vec::new(),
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
            weak_refs_by_name: self.weak_refs_by_name,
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
            dwarf_language: crate::c5::program::DW_LANG_C99,
            debug_names: alloc::collections::BTreeMap::new(),
            source_path,
            variables: self.variables,
            structs: self.structs,
            typedefs: Vec::new(),
            prototypes: Vec::new(),
            enums: Vec::new(),
            entry_name,
            entry_pragma: None,
            default_libs: Vec::new(),
            linker_directives: Vec::new(),
            auto_includes: Vec::new(),
            freestanding: false,
            x86_features: crate::c5::X86Features::NONE,
            no_fp_regs: false,
            wasm_simd128: false,
            strlen_folds: false,
            subsystem: None,
            finished_functions: Vec::new(),
            symbols: self.symbols,
            synthetic_ssa_funcs: Vec::new(),
            user_ssa_funcs: self.ssa_funcs,
            extern_function_imports: self.extern_function_imports,
            init_funcs: Vec::new(),
            function_aliases: Vec::new(),
        }
    }
}

pub(crate) fn make_symbol(name: String, token: i64) -> Symbol {
    Symbol {
        name,
        token,
        ..Symbol::default()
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
        RetAbi::ComplexOutPtr { .. } if target == Target::WindowsX64 => Ty::LongLong as i64,
        RetAbi::ComplexRegs { .. } => Ty::LongLong as i64,
        RetAbi::Void | RetAbi::CharHidden | RetAbi::HiddenPtr | RetAbi::ComplexOutPtr { .. } => {
            VOID_TAG
        }
    }
}

fn wasm_libc_sig(name: &str, target: Target) -> (Vec<u8>, i64, bool) {
    let pw = target.ptr_width_bytes() as u8;
    let lw = target.long_width_bytes() as u8;
    match name {
        "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "exp"
        | "log" | "log10" | "sqrt" | "fabs" | "floor" | "ceil" | "round" | "trunc" | "erf"
        | "erfc" | "tgamma" | "lgamma" => (alloc::vec![8], Ty::Double as i64, false),
        "pow" | "atan2" | "fmod" | "hypot" | "nextafter" => {
            (alloc::vec![8, 8], Ty::Double as i64, false)
        }
        "nextafterf" => (alloc::vec![4, 4], Ty::Float as i64, false),
        "frexp" => (alloc::vec![8, pw], Ty::Double as i64, false),
        "ldexp" => (alloc::vec![8, 4], Ty::Double as i64, false),
        "malloc" | "strlen" | "getenv" => (alloc::vec![pw], VOID_PTR, false),
        "calloc" | "realloc" | "fopen" => (alloc::vec![pw, pw], VOID_PTR, false),
        "free" | "rewind" => (alloc::vec![pw], VOID_TAG, false),
        "memcpy" | "memmove" => (alloc::vec![pw, pw, pw], VOID_PTR, false),
        "memset" => (alloc::vec![pw, 4, pw], VOID_PTR, false),
        "memcmp" => (alloc::vec![pw, pw, pw], Ty::Int as i64, false),
        "strcmp" => (alloc::vec![pw, pw], Ty::Int as i64, false),
        "strchr" => (alloc::vec![pw, 4], VOID_PTR, false),
        "strtoll" => (alloc::vec![pw, pw, 4], Ty::LongLong as i64, false),
        "strtod" => (alloc::vec![pw, pw], Ty::Double as i64, false),
        "exit" => (alloc::vec![4], VOID_TAG, false),
        "putchar" => (alloc::vec![4], Ty::Int as i64, false),
        "getchar" => (Vec::new(), Ty::Int as i64, false),
        "tmpfile" => (Vec::new(), VOID_PTR, false),
        "clock" => (Vec::new(), Ty::LongLong as i64, false),
        "time" => (alloc::vec![pw], Ty::LongLong as i64, false),
        "fgetc" | "fclose" | "fflush" | "remove" | "system" => {
            (alloc::vec![pw], Ty::Int as i64, false)
        }
        "fseek" => (alloc::vec![pw, lw, 4], Ty::Int as i64, false),
        "ftell" => (alloc::vec![pw], Ty::Long as i64, false),
        "fwrite" | "fread" => (alloc::vec![pw, pw, pw, pw], VOID_PTR, false),
        "snprintf" => (alloc::vec![pw, pw, pw], Ty::Int as i64, true),
        _ => (Vec::new(), Ty::Int as i64, false),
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
                    single_fp_vector: false,
                },
                FlatField {
                    offset: 4,
                    size: 4,
                    kind: ScalarKind::F32,
                    align: 4,
                    single_fp_vector: false,
                },
            ],
            homogeneous: HomogeneousAggregate::new(ScalarKind::F32, 4, 2),
            vector: false,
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
                    single_fp_vector: false,
                },
                FlatField {
                    offset: 8,
                    size: 8,
                    kind: ScalarKind::F64,
                    align: 8,
                    single_fp_vector: false,
                },
            ],
            homogeneous: HomogeneousAggregate::new(ScalarKind::F64, 8, 2),
            vector: false,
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
        RetAbi::ComplexOutPtr { .. } if target == Target::WindowsX64 => {
            b.set_ret_is_fp(false);
            b.set_ret_type_tag(Ty::LongLong as i64, target);
            false
        }
        RetAbi::ComplexRegs { .. } => {
            b.set_ret_is_fp(false);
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
pub(crate) fn unpack_abi_params(
    b: &mut SsaBuilder,
    slots: &[AbiSlot],
    fp_mask: &FpMask,
    widths: ArgWidths,
    target: Target,
) -> Vec<ValueId> {
    if target.is_wasm() {
        return slots
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let r = b.param_ref(i as u32, s.load);
                if s.is_f32 { b.mark_f32(r) } else { r }
            })
            .collect();
    }
    let plan = plan_param_regs_aggs(slots.len(), fp_mask, target.abi(), &[], widths);
    let mut incoming = Vec::with_capacity(slots.len());
    for (i, s) in slots.iter().enumerate() {
        let v = match plan.placements.get(i) {
            Some(ArgPlacement::IntReg(_)) => {
                let rk = match s.load {
                    k @ (LoadKind::I8 | LoadKind::I16 | LoadKind::I32) => k,
                    _ => LoadKind::I64,
                };
                b.param_ref(i as u32, rk)
            }
            Some(ArgPlacement::FpReg(_)) => {
                let r = b.param_ref(i as u32, s.load);
                if s.is_f32 { b.mark_f32(r) } else { r }
            }
            _ => {
                let r = b.load_local(2 + i as i64, s.load);
                if s.is_f32 { b.mark_f32(r) } else { r }
            }
        };
        incoming.push(v);
    }
    incoming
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
            if target.is_wasm() || (target == Target::WindowsX64 && k >= 8) {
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

fn compute_proc_abi(target: Target, proc: &HirProc) -> ProcAbi {
    let has_alt = proc.params.iter().any(|p| p.is_alt_return);
    let ret = classify_ret_abi(
        target,
        proc.kind,
        &proc.ret_type,
        has_alt,
        proc.ret_is_pointer,
        proc.ret_is_allocatable,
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
        RetAbi::ComplexOutPtr { .. } | RetAbi::HiddenPtr => {
            push_slot(ptr_slot); // res_ptr
        }
        _ => {}
    }

    let mut user_param_slots = Vec::new();
    let mut char_param_indices = Vec::new();
    for (p_idx, p) in proc.params.iter().enumerate() {
        if p.is_alt_return {
            continue;
        }
        let s_idx = if param_passed_by_value(&p.ty, p.is_value, p.is_optional) {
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

    ProcAbi {
        ret,
        slots,
        fp_mask,
        widths,
        extra_widths,
        user_param_slots,
        char_len_slots,
        static_link_slot,
    }
}
