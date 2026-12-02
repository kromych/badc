//! Lowering typed C3 HIR directly onto `badc::c5::program::Program` SSA IR.

mod builtins;
mod expr;
mod stmt;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::codegen::{ArgPlacement, CallConv, Target, plan_param_regs_aggs};
use crate::c5::compiler::types::UNSIGNED_BIT;
use crate::c5::ir::{ArgWidths, BinOp, FpMask, FunctionSsa, LoadKind, StoreKind, ValueId};
use crate::c5::op::Intrinsic;
use crate::c5::preprocessor::{Binding, DylibSpec};
use crate::c5::program::{DataReloc, ExportedFunction, Program};
use crate::c5::symbol::{Linkage, Symbol};
use crate::c5::token::{Token, Ty};

use super::hir::{EntryKind, ExternFnInfo, FnId, GlobalId, GlobalInit, TypedFn, TypedProgram};
use super::types::{TypeId, TypeKind, TypeTable};

/// Options controlling C3 SSA lowering.
#[derive(Debug, Clone, Copy)]
pub struct LowerOptions {
    pub runtime_checks: bool,
}

impl Default for LowerOptions {
    fn default() -> Self {
        Self {
            runtime_checks: true,
        }
    }
}

/// Lower a semantically analyzed C3 program into a `badc::Program`.
pub fn lower_to_program(typed: &TypedProgram, target: Target, opts: LowerOptions) -> Program {
    let mut ctx = ModuleIrGen::new(typed, target, opts);
    ctx.layout_faults();
    ctx.layout_globals();
    ctx.predeclare_symbols();
    ctx.lower_all_fns();
    ctx.emit_entry_wrapper();
    ctx.finish()
}

fn make_symbol(name: String, token: i64) -> Symbol {
    Symbol {
        name,
        token,
        ..Symbol::default()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct AbiParam {
    pub is_fp: bool,
    pub is_f32: bool,
    pub load: LoadKind,
    pub store: StoreKind,
}

#[derive(Debug, Clone)]
pub(crate) struct AbiSig {
    pub params: Vec<AbiParam>,
    pub fp_mask: FpMask,
    pub widths: ArgWidths,
    pub low_word_mask: u64,
    pub ret_out_ptr: bool,
    pub ret_is_fp: bool,
    pub ret_is_f32: bool,
    pub ret_c5_tag: Option<i64>,
}

pub(crate) struct ModuleIrGen<'a> {
    pub(crate) typed: &'a TypedProgram,
    pub(crate) target: Target,
    pub(crate) runtime_checks: bool,
    pub(crate) data: Vec<u8>,
    pub(crate) data_object_starts: Vec<i64>,
    pub(crate) const_data_ranges: Vec<(i64, i64)>,
    pub(crate) data_pad_ranges: Vec<(i64, i64)>,
    pub(crate) data_relocs: Vec<DataReloc>,
    pub(crate) tls_data: Vec<u8>,
    pub(crate) tls_init_size: usize,
    pub(crate) global_offsets: Vec<Option<i64>>,
    pub(crate) global_is_tls: Vec<bool>,
    pub(crate) global_sym_indices: Vec<Option<u32>>,
    pub(crate) fault_offsets: Vec<i64>,
    pub(crate) string_cache: BTreeMap<Vec<u8>, i64>,
    pub(crate) symbols: Vec<Symbol>,
    pub(crate) fn_ent_pcs: BTreeMap<FnId, usize>,
    pub(crate) fn_abis: BTreeMap<FnId, AbiSig>,
    pub(crate) next_ent_pc: usize,
    pub(crate) ssa_funcs: Vec<FunctionSsa>,
    pub(crate) libc_bindings: Vec<Binding>,
    pub(crate) libm_bindings: Vec<Binding>,
    pub(crate) binding_map: BTreeMap<String, i64>,
    pub(crate) extern_fn_pcs: BTreeMap<FnId, usize>,
    pub(crate) extern_function_imports: Vec<(usize, String)>,
    pub(crate) exports: Vec<ExportedFunction>,
    pub(crate) entry_pc: usize,
}

impl<'a> ModuleIrGen<'a> {
    fn new(typed: &'a TypedProgram, target: Target, opts: LowerOptions) -> Self {
        Self {
            typed,
            target,
            runtime_checks: opts.runtime_checks,
            data: alloc::vec![0u8; crate::c5::layout::DATA_GUARD],
            data_object_starts: Vec::new(),
            const_data_ranges: Vec::new(),
            data_pad_ranges: Vec::new(),
            data_relocs: Vec::new(),
            tls_data: Vec::new(),
            tls_init_size: 0,
            global_offsets: alloc::vec![None; typed.globals.len()],
            global_is_tls: alloc::vec![false; typed.globals.len()],
            global_sym_indices: alloc::vec![None; typed.globals.len()],
            fault_offsets: Vec::new(),
            string_cache: BTreeMap::new(),
            symbols: Vec::new(),
            fn_ent_pcs: BTreeMap::new(),
            fn_abis: BTreeMap::new(),
            next_ent_pc: 1,
            ssa_funcs: Vec::new(),
            libc_bindings: Vec::new(),
            libm_bindings: Vec::new(),
            binding_map: BTreeMap::new(),
            extern_fn_pcs: BTreeMap::new(),
            extern_function_imports: Vec::new(),
            exports: Vec::new(),
            entry_pc: 0,
        }
    }

    pub(crate) fn alloc_ent_pc(&mut self) -> usize {
        // Reserve [pc, pc+1] so every defined function has end_pc > ent_pc
        // and pc_to_native[pc_extent] never collides with the last function's ent_pc.
        let pc = self.next_ent_pc;
        self.next_ent_pc += 2;
        pc
    }

    pub(crate) fn alloc_data(&mut self, bytes: &[u8], align: usize, is_const: bool) -> i64 {
        let align = align.max(1);
        let cur = self.data.len();
        let aligned = cur.next_multiple_of(align);
        if aligned > cur {
            self.data_pad_ranges.push((cur as i64, aligned as i64));
            self.data.resize(aligned, 0);
        }
        let start = self.data.len() as i64;
        self.data_object_starts.push(start);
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

    pub(crate) fn intern_bytes(&mut self, bytes: &[u8], nul_terminate: bool) -> i64 {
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

    fn layout_faults(&mut self) {
        // Each faultdef gets a unique non-zero address pointing to its name string.
        for f in &self.typed.faults {
            let off = self.intern_bytes(f.qualified.as_bytes(), true);
            self.fault_offsets.push(off);
        }
    }

    fn layout_globals(&mut self) {
        for g in &self.typed.globals {
            let i = g.id.0 as usize;
            if g.is_extern {
                let sym_idx = self.symbols.len() as u32;
                let mut sym = make_symbol(g.link_name.clone(), Token::Id as i64);
                sym.class = Token::Glo as i64;
                sym.type_ = c5_type_tag(&self.typed.types, g.ty).unwrap_or(Ty::LongLong as i64);
                sym.linkage = Linkage::External;
                sym.is_extern_decl = true;
                sym.is_thread_local = g.is_tlocal;
                self.symbols.push(sym);
                self.global_sym_indices[i] = Some(sym_idx);
                self.global_is_tls[i] = g.is_tlocal;
                continue;
            }
            let sz = self.typed.types.size_of(g.ty).max(1) as usize;
            let al = self.typed.types.align_of(g.ty).max(1) as usize;
            if g.is_tlocal {
                let cur = self.tls_data.len();
                let aligned = cur.next_multiple_of(al);
                self.tls_data.resize(aligned, 0);
                let off = self.tls_data.len() as i64;
                let mut init_bytes = alloc::vec![0u8; sz];
                if let Some(GlobalInit::Bytes(ref b)) = g.init {
                    let n = b.len().min(sz);
                    init_bytes[..n].copy_from_slice(&b[..n]);
                    self.tls_data.extend_from_slice(&init_bytes);
                    self.tls_init_size = self.tls_data.len();
                } else {
                    self.tls_data.extend_from_slice(&init_bytes);
                }
                self.global_offsets[i] = Some(off);
                self.global_is_tls[i] = true;
                continue;
            }

            let off = match &g.init {
                Some(GlobalInit::Bytes(b)) => {
                    let mut buf = alloc::vec![0u8; sz];
                    let n = b.len().min(sz);
                    buf[..n].copy_from_slice(&b[..n]);
                    self.alloc_data(&buf, al, g.is_const)
                }
                Some(GlobalInit::StringSlice(sbytes)) => {
                    let str_off = self.intern_bytes(sbytes, true);
                    let mut buf = alloc::vec![0u8; 16];
                    buf[8..16].copy_from_slice(&(sbytes.len() as u64).to_le_bytes());
                    let slice_off = self.alloc_data(&buf, 8, g.is_const);
                    self.data_relocs.push(DataReloc {
                        data_offset: slice_off as u64,
                        target_offset: str_off as u64,
                        target_anchor: str_off as u64,
                        target_sym: None,
                    });
                    slice_off
                }
                _ => {
                    let buf = alloc::vec![0u8; sz];
                    self.alloc_data(&buf, al, false)
                }
            };
            self.global_offsets[i] = Some(off);
            let sym_idx = self.symbols.len() as u32;
            let mut sym = make_symbol(g.link_name.clone(), Token::Id as i64);
            sym.class = Token::Glo as i64;
            sym.type_ = c5_type_tag(&self.typed.types, g.ty).unwrap_or(Ty::LongLong as i64);
            sym.val = off;
            sym.data_byte_size = sz as i64;
            sym.data_align = al as i64;
            sym.defined_here = true;
            sym.has_initializer = true;
            sym.linkage = if g.is_exported {
                Linkage::External
            } else {
                Linkage::Internal
            };
            self.symbols.push(sym);
            self.global_sym_indices[i] = Some(sym_idx);
        }
    }

    fn predeclare_symbols(&mut self) {
        // Assign ent_pcs and ABIs to every C3 function.
        for f in &self.typed.fns {
            let pc = self.alloc_ent_pc();
            self.fn_ent_pcs.insert(f.id, pc);
            let params: Vec<TypeId> = f
                .params
                .iter()
                .map(|lid| f.locals[lid.0 as usize].ty)
                .collect();
            let abi = compute_abi_sig(&self.typed.types, &params, f.ret);
            self.fn_abis.insert(f.id, abi);

            let mut sym = make_symbol(f.link_name.clone(), Token::Id as i64);
            sym.class = Token::Fun as i64;
            sym.val = pc as i64;
            sym.defined_here = true;
            sym.type_ = c5_type_tag(&self.typed.types, f.ret).unwrap_or(Ty::Int as i64);
            sym.linkage = if f.is_exported {
                Linkage::External
            } else {
                Linkage::Internal
            };
            sym.is_noreturn = f.is_noreturn;
            self.symbols.push(sym);
            if f.is_exported {
                self.exports.push(ExportedFunction {
                    name: f.link_name.clone(),
                    ent_pc: pc,
                });
            }
        }

        // Predeclare extern functions (either known libc/libm binding or external object symbol).
        for ef in &self.typed.extern_fns {
            let abi = compute_abi_sig(&self.typed.types, &ef.params, ef.ret);
            self.fn_abis.insert(ef.id, abi);
            if is_known_libc_fn(&ef.link_name) || is_known_libm_fn(&ef.link_name) {
                self.ensure_libc_binding(ef);
            } else {
                let placeholder_pc = self.alloc_ent_pc();
                let mut sym = make_symbol(ef.link_name.clone(), Token::Id as i64);
                sym.class = Token::Fun as i64;
                sym.val = placeholder_pc as i64;
                sym.defined_here = false;
                sym.linkage = Linkage::External;
                sym.type_ = c5_type_tag(&self.typed.types, ef.ret).unwrap_or(Ty::Int as i64);
                sym.is_noreturn = ef.is_noreturn;
                self.symbols.push(sym);
                self.extern_fn_pcs.insert(ef.id, placeholder_pc);
                self.extern_function_imports
                    .push((placeholder_pc, ef.link_name.clone()));
            }
        }
    }

    pub(crate) fn ensure_named_libc_binding(
        &mut self,
        name: &str,
        params: &[TypeId],
        ret: TypeId,
        is_variadic: bool,
    ) -> i64 {
        if let Some(&idx) = self.binding_map.get(name) {
            return idx;
        }
        let info = ExternFnInfo {
            id: FnId(u32::MAX),
            name: String::from(name),
            link_name: String::from(name),
            params: params.to_vec(),
            ret,
            is_variadic,
            is_noreturn: matches!(name, "exit" | "abort"),
        };
        self.ensure_libc_binding(&info)
    }

    pub(crate) fn ensure_libc_binding(&mut self, ef: &ExternFnInfo) -> i64 {
        if let Some(&idx) = self.binding_map.get(&ef.link_name) {
            return idx;
        }
        let real_symbol = if self.target == Target::MacOSAarch64 {
            format!("_{}", ef.link_name)
        } else {
            ef.link_name.clone()
        };
        let param_types: Vec<i64> = ef
            .params
            .iter()
            .map(|&t| c5_type_tag(&self.typed.types, t).unwrap_or(Ty::LongLong as i64))
            .collect();
        let return_type_tag = if ef.ret == TypeId::VOID {
            None
        } else {
            c5_type_tag(&self.typed.types, ef.ret)
        };
        let binding = Binding {
            is_variadic: ef.is_variadic,
            prototyped: true,
            fixed_args: param_types.len(),
            return_type_tag,
            param_types,
            local_name: ef.link_name.clone(),
            real_symbol,
            is_data: false,
        };
        let is_linux_math = matches!(self.target, Target::LinuxX64 | Target::LinuxAarch64)
            && is_known_libm_fn(&ef.link_name);
        // Flat binding indices are laid out as `[libc_bindings..., libm_bindings...]`.
        // Keep one unified list during lowering and split in `finish()` only by tracking
        // a single contiguous index space.
        let idx = if is_linux_math {
            // Reserve index in libm pool (remapped at finish via offset? Simpler:
            // keep `libc_bindings` and `libm_bindings` disjoint by emitting `libm` only
            // after `libc`? No -- indices cannot shift once emitted into CallExt!
            // So store a single list of `(is_libm, Binding)` and emit 1-binding or
            // grouped DylibSpecs preserving exact flat index order!)
            let flat = (self.libc_bindings.len() + self.libm_bindings.len()) as i64;
            self.libm_bindings.push(binding);
            flat
        } else {
            let flat = (self.libc_bindings.len() + self.libm_bindings.len()) as i64;
            self.libc_bindings.push(binding);
            flat
        };
        self.binding_map.insert(ef.link_name.clone(), idx);
        idx
    }

    fn lower_all_fns(&mut self) {
        for f in self.typed.fns.clone() {
            self.lower_fn(&f);
        }
    }

    fn lower_fn(&mut self, f: &TypedFn) {
        let ent_pc = self.fn_ent_pcs[&f.id];
        let abi = self.fn_abis[&f.id].clone();
        let mut b = SsaBuilder::new(ent_pc, abi.params.len(), false);
        b.set_name(f.link_name.clone());
        b.set_param_widths(abi.widths);
        for (i, ap) in abi.params.iter().enumerate() {
            if ap.is_fp {
                b.mark_param_fp(i);
            }
        }
        b.set_ret_is_fp(abi.ret_is_fp);
        if let Some(tag) = abi.ret_c5_tag {
            b.set_ret_type_tag(tag, self.target);
        }
        let _alloca = b.alloca_init(0);

        // Allocate stack slots for every local (including parameters).
        let mut local_slots: Vec<i64> = Vec::with_capacity(f.locals.len());
        for loc in &f.locals {
            if self.typed.types.is_aggregate(loc.ty) {
                let sz = self.typed.types.size_of(loc.ty).max(1) as i64;
                let al = self.typed.types.align_of(loc.ty).max(1) as i64;
                local_slots.push(b.alloc_synthetic_struct(sz, al));
            } else {
                local_slots.push(b.alloc_synthetic_local());
            }
        }
        let ret_out_slot = if abi.ret_out_ptr {
            Some(b.alloc_synthetic_local())
        } else {
            None
        };

        // Pick up incoming parameters per target ABI.
        let plan = plan_param_regs_aggs(
            abi.params.len(),
            &abi.fp_mask,
            self.target.abi(),
            &[],
            abi.widths,
        );
        let mut incoming: Vec<ValueId> = Vec::with_capacity(abi.params.len());
        for (i, ap) in abi.params.iter().enumerate() {
            let val = match plan.placements.get(i) {
                Some(ArgPlacement::IntReg(_)) => {
                    let rk = match ap.load {
                        k @ (LoadKind::I8 | LoadKind::I16 | LoadKind::I32) => k,
                        _ => LoadKind::I64,
                    };
                    b.param_ref(i as u32, rk)
                }
                Some(ArgPlacement::FpReg(_)) => {
                    let v = b.param_ref(i as u32, ap.load);
                    if ap.is_f32 { b.mark_f32(v) } else { v }
                }
                _ => b.load_local(2 + i as i64, ap.load),
            };
            incoming.push(val);
        }

        let mut arg_idx = 0usize;
        if let Some(ro_slot) = ret_out_slot {
            b.store_local(ro_slot, incoming[arg_idx], StoreKind::I64);
            arg_idx += 1;
        }
        for &pid in &f.params {
            let pty = f.locals[pid.0 as usize].ty;
            let slot = local_slots[pid.0 as usize];
            if self.typed.types.is_aggregate(pty) {
                let src_ptr = incoming[arg_idx];
                arg_idx += 1;
                let dst = b.local_addr(slot);
                let sz = self.typed.types.size_of(pty) as i64;
                let al = self.typed.types.align_of(pty).max(1) as u32;
                b.mcpy(dst, src_ptr, sz, al);
            } else {
                let sk = abi.params[arg_idx].store;
                b.store_local(slot, incoming[arg_idx], sk);
                arg_idx += 1;
            }
        }

        let mut fg = stmt::FuncIrGen {
            m: self,
            f,
            b,
            local_slots,
            ret_out_slot,
            ret_ty: f.ret,
            defer_scopes: alloc::vec![Vec::new()],
            loop_targets: Vec::new(),
            terminated: false,
        };
        fg.emit_stmt_list(&f.body);
        if !fg.terminated {
            fg.emit_default_return();
        }
        fg.b.place_region_members();
        let mut func = fg.b.finish();
        func.end_pc = ent_pc + 1;
        func.is_noreturn = f.is_noreturn;
        self.ssa_funcs.push(func);
    }

    fn emit_entry_wrapper(&mut self) {
        let Some(user_main) = self.typed.entry_fn else {
            return;
        };
        let ent_pc = self.alloc_ent_pc();
        self.entry_pc = ent_pc;

        let takes_c_args = matches!(
            self.typed.entry_kind,
            EntryKind::IntSliceArgs
                | EntryKind::VoidSliceArgs
                | EntryKind::IntCArgs
                | EntryKind::VoidCArgs
        );
        let nparams = if takes_c_args { 2 } else { 0 };
        let mut b = SsaBuilder::new(ent_pc, nparams, false);
        b.set_name(String::from("main"));
        let mut widths = ArgWidths::default();
        if takes_c_args {
            widths.set(0, 4);
            widths.set(1, 8);
        }
        b.set_param_widths(widths);
        b.set_ret_type_tag(Ty::Int as i64, self.target);
        let uses_alloca = matches!(
            self.typed.entry_kind,
            EntryKind::IntSliceArgs | EntryKind::VoidSliceArgs
        );
        let _alloca = if uses_alloca {
            let slot = b.alloc_synthetic_local();
            b.alloca_init(slot)
        } else {
            b.alloca_init(0)
        };

        let (argc_val, argv_val) = if takes_c_args {
            let plan = plan_param_regs_aggs(2, &FpMask::EMPTY, self.target.abi(), &[], widths);
            let a0 = match plan.placements.first() {
                Some(ArgPlacement::IntReg(_)) => b.param_ref(0, LoadKind::I32),
                _ => b.load_local(2, LoadKind::I32),
            };
            let a1 = match plan.placements.get(1) {
                Some(ArgPlacement::IntReg(_)) => b.param_ref(1, LoadKind::I64),
                _ => b.load_local(3, LoadKind::I64),
            };
            (Some(a0), Some(a1))
        } else {
            (None, None)
        };

        // 1. Run runtime global initializers.
        let runtime_inits: Vec<(GlobalId, TypeId, super::hir::TypedExpr)> = self
            .typed
            .globals
            .iter()
            .filter_map(|g| match &g.init {
                Some(GlobalInit::RuntimeExpr(e)) => Some((g.id, g.ty, e.clone())),
                _ => None,
            })
            .collect();
        if !runtime_inits.is_empty() {
            let dummy_fn = TypedFn {
                id: FnId(u32::MAX),
                name: String::from("__init"),
                link_name: String::from("__init"),
                params: Vec::new(),
                locals: Vec::new(),
                ret: TypeId::VOID,
                is_exported: false,
                is_noreturn: false,
                init_priority: None,
                is_finalizer: false,
                body: Vec::new(),
                span: super::span::Span::DUMMY,
            };
            let mut fg = stmt::FuncIrGen {
                m: self,
                f: &dummy_fn,
                b,
                local_slots: Vec::new(),
                ret_out_slot: None,
                ret_ty: TypeId::VOID,
                defer_scopes: alloc::vec![Vec::new()],
                loop_targets: Vec::new(),
                terminated: false,
            };
            for (gid, gty, expr) in &runtime_inits {
                let off = fg.m.global_offsets[gid.0 as usize].unwrap_or(0);
                let dst = if fg.m.global_is_tls[gid.0 as usize] {
                    fg.b.tls_addr(off)
                } else {
                    fg.b.imm_data(off)
                };
                fg.emit_store_expr_to_addr(expr, dst, *gty);
            }
            b = fg.b;
        }

        // 2. Run `@init` constructors in ascending priority order.
        let mut inits: Vec<(u32, usize)> = self
            .typed
            .fns
            .iter()
            .filter_map(|f| f.init_priority.map(|p| (p, self.fn_ent_pcs[&f.id])))
            .collect();
        inits.sort_by_key(|&(p, _)| p);
        for (_, pc) in inits {
            b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
        }

        // 3. Call user's `main`.
        let user_pc = self.fn_ent_pcs[&user_main];
        let rc = match self.typed.entry_kind {
            EntryKind::IntNoArgs => b.call(
                user_pc,
                Vec::new(),
                0,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            ),
            EntryKind::VoidNoArgs => {
                b.call(
                    user_pc,
                    Vec::new(),
                    0,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                b.imm(0)
            }
            EntryKind::IntCArgs | EntryKind::VoidCArgs => {
                let args = alloc::vec![argc_val.unwrap(), argv_val.unwrap()];
                let r = b.call(user_pc, args, 2, false, FpMask::EMPTY, CallConv::Target);
                if self.typed.entry_kind == EntryKind::VoidCArgs {
                    b.imm(0)
                } else {
                    r
                }
            }
            EntryKind::IntSliceArgs | EntryKind::VoidSliceArgs => {
                let argc = argc_val.unwrap();
                let argv = argv_val.unwrap();
                let argc64 = b.extend(argc, LoadKind::I32);
                let bytes = b.binop_imm(BinOp::Mul, argc64, 16);
                let arr_ptr = b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![bytes]);
                let strlen_bind = self.ensure_named_libc_binding(
                    "strlen",
                    &[TypeId::CHAR_PTR],
                    TypeId::USZ,
                    false,
                );
                let i_slot = b.alloc_synthetic_local();
                let zero = b.imm(0);
                b.store_local(i_slot, zero, StoreKind::I64);
                let cond_bb = b.new_block();
                let body_bb = b.new_block();
                let done_bb = b.new_block();
                b.jmp(cond_bb);
                b.switch_to(cond_bb);
                let iv = b.load_local(i_slot, LoadKind::I64);
                let cmp = b.binop(BinOp::Lt, iv, argc64);
                b.branch_nonzero(cmp, body_bb, done_bb);
                b.switch_to(body_bb);
                let iv2 = b.load_local(i_slot, LoadKind::I64);
                let argv_off = b.binop_imm(BinOp::Mul, iv2, 8);
                let p_cstr = b.binop(BinOp::Add, argv, argv_off);
                let cstr = b.load(p_cstr, LoadKind::I64);
                let slen = b.call_ext(strlen_bind, alloc::vec![cstr], FpMask::EMPTY, false);
                let elem_off = b.binop_imm(BinOp::Mul, iv2, 16);
                let elem_ptr = b.binop(BinOp::Add, arr_ptr, elem_off);
                b.store(elem_ptr, cstr, StoreKind::I64);
                let elem_len = b.binop_imm(BinOp::Add, elem_ptr, 8);
                b.store(elem_len, slen, StoreKind::I64);
                let next_i = b.binop_imm(BinOp::Add, iv2, 1);
                b.store_local(i_slot, next_i, StoreKind::I64);
                b.jmp(cond_bb);
                b.switch_to(done_bb);

                let slice_slot = b.alloc_synthetic_struct(16, 8);
                let s_addr = b.local_addr(slice_slot);
                b.store(s_addr, arr_ptr, StoreKind::I64);
                let s_len = b.binop_imm(BinOp::Add, s_addr, 8);
                b.store(s_len, argc64, StoreKind::I64);
                let r = b.call(
                    user_pc,
                    alloc::vec![s_addr],
                    1,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                if self.typed.entry_kind == EntryKind::VoidSliceArgs {
                    b.imm(0)
                } else {
                    r
                }
            }
            EntryKind::None => b.imm(0),
        };

        // 4. Run `@finalizer` destructors in reverse order.
        let finis: Vec<usize> = self
            .typed
            .fns
            .iter()
            .rev()
            .filter(|f| f.is_finalizer)
            .map(|f| self.fn_ent_pcs[&f.id])
            .collect();
        for pc in finis {
            b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
        }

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

    fn finish(self) -> Program {
        let mut dylibs = Vec::new();
        // Preserve exact flat binding indices across libc and libm:
        // Since libc_bindings and libm_bindings may be interleaved when both are used
        // on Linux, construct per-binding DylibSpec entries only if libm is non-empty,
        // or a single libc DylibSpec when only libc is used.
        let libc_path = match self.target {
            Target::MacOSAarch64 => "/usr/lib/libSystem.B.dylib",
            Target::LinuxX64 | Target::LinuxAarch64 => "libc.so.6",
            Target::WindowsX64 | Target::WindowsAarch64 => "msvcrt.dll",
        };
        if self.libm_bindings.is_empty() {
            if !self.libc_bindings.is_empty() {
                dylibs.push(DylibSpec {
                    name: String::from("libc"),
                    path: String::from(libc_path),
                    bindings: self.libc_bindings,
                    own_header: true,
                });
            }
        } else {
            // Rebuild exact flat-index ordering from `binding_map`.
            let total = self.libc_bindings.len() + self.libm_bindings.len();
            let mut by_idx: Vec<Option<(bool, Binding)>> = alloc::vec![None; total];
            for b in self.libc_bindings {
                let idx = self.binding_map[&b.local_name] as usize;
                by_idx[idx] = Some((false, b));
            }
            for b in self.libm_bindings {
                let idx = self.binding_map[&b.local_name] as usize;
                by_idx[idx] = Some((true, b));
            }
            for item in by_idx.into_iter().flatten() {
                let (is_m, binding) = item;
                let (name, path) = if is_m {
                    ("libm", "libm.so.6")
                } else {
                    ("libc", libc_path)
                };
                if let Some(last) = dylibs.last_mut()
                    && last.path == path
                {
                    last.bindings.push(binding);
                } else {
                    dylibs.push(DylibSpec {
                        name: String::from(name),
                        path: String::from(path),
                        bindings: alloc::vec![binding],
                        own_header: true,
                    });
                }
            }
        }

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
            data_align: 8,
            image_align_error: None,
            data_ro_len: 0,
            data_relro_len: 0,
            zero_fill_len: 0,
            data_object_starts: self.data_object_starts,
            const_data_ranges: self.const_data_ranges,
            data_pad_ranges: self.data_pad_ranges,
            data_align_marks: Vec::new(),
            entry_pc: self.entry_pc,
            warnings: Vec::new(),
            diag_control: Default::default(),
            notes: Vec::new(),
            tls_data: self.tls_data,
            tls_init_size: self.tls_init_size,
            tls_zero_fill_len: 0,
            tls_align: 8,
            data_relocs: self.data_relocs,
            extern_data_relocs: Vec::new(),
            code_relocs: Vec::new(),
            sys_trampolines: Vec::new(),
            bind_trampoline_slots: false,
            weak_refs_by_name: false,
            interposable_refs: false,
            no_plt_calls: false,
            fp_contract_fast: false,
            tls_data_relocs: Vec::new(),
            tls_extern_data_relocs: Vec::new(),
            tls_code_relocs: Vec::new(),
            exports: self.exports,
            exported_objects: Vec::new(),
            dylibs,
            dllmain_pc: None,
            source_files: alloc::vec![String::from("<c3>")],
            source_path: String::new(),
            variables: Vec::new(),
            structs: Vec::new(),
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

pub(crate) fn compute_abi_sig(types: &TypeTable, param_tys: &[TypeId], ret_ty: TypeId) -> AbiSig {
    let mut params = Vec::new();
    let mut fp_mask = FpMask::EMPTY;
    let mut widths = ArgWidths::default();
    let mut low_word_mask = 0u64;

    let mut push = |is_fp: bool, is_f32: bool, load: LoadKind, store: StoreKind, bytes: u32| {
        let idx = params.len();
        if is_fp {
            fp_mask.set(idx);
        }
        widths.set(idx, bytes);
        if !is_fp && bytes <= 4 && idx < 64 {
            low_word_mask |= 1u64 << idx;
        }
        params.push(AbiParam {
            is_fp,
            is_f32,
            load,
            store,
        });
    };

    let ret_out_ptr = ret_ty != TypeId::VOID && types.is_aggregate(ret_ty);
    if ret_out_ptr {
        push(false, false, LoadKind::I64, StoreKind::I64, 8);
    }
    for &pty in param_tys {
        if types.is_aggregate(pty) {
            push(false, false, LoadKind::I64, StoreKind::I64, 8);
        } else if let Some(fb) = types.float_bits(pty) {
            let is_f32 = fb == 32;
            let load = if is_f32 { LoadKind::F32 } else { LoadKind::F64 };
            let store = if is_f32 {
                StoreKind::F32
            } else {
                StoreKind::F64
            };
            push(true, is_f32, load, store, u32::from(fb / 8));
        } else {
            let lk = load_kind_for(types, pty);
            let sk = store_kind_for(types, pty);
            push(false, false, lk, sk, lk.bytes() as u32);
        }
    }

    let (ret_is_fp, ret_is_f32, ret_c5_tag) = if ret_ty == TypeId::VOID || ret_out_ptr {
        (false, false, None)
    } else if let Some(fb) = types.float_bits(ret_ty) {
        if fb == 32 {
            (true, true, Some(Ty::Float as i64))
        } else {
            (true, false, Some(Ty::Double as i64))
        }
    } else {
        (false, false, c5_type_tag(types, ret_ty))
    };

    AbiSig {
        params,
        fp_mask,
        widths,
        low_word_mask,
        ret_out_ptr,
        ret_is_fp,
        ret_is_f32,
        ret_c5_tag,
    }
}

pub(crate) fn load_kind_for(types: &TypeTable, ty: TypeId) -> LoadKind {
    let ut = types.underlying_repr(ty);
    match types.get(ut).kind {
        TypeKind::Bool => LoadKind::U8,
        TypeKind::Int {
            bits: 8,
            signed: true,
        } => LoadKind::I8,
        TypeKind::Int {
            bits: 8,
            signed: false,
        } => LoadKind::U8,
        TypeKind::Int {
            bits: 16,
            signed: true,
        } => LoadKind::I16,
        TypeKind::Int {
            bits: 16,
            signed: false,
        } => LoadKind::U16,
        TypeKind::Int {
            bits: 32,
            signed: true,
        } => LoadKind::I32,
        TypeKind::Int {
            bits: 32,
            signed: false,
        } => LoadKind::U32,
        TypeKind::Float { bits: 32 } => LoadKind::F32,
        TypeKind::Float { bits: 64 } => LoadKind::F64,
        _ => LoadKind::I64,
    }
}

pub(crate) fn store_kind_for(types: &TypeTable, ty: TypeId) -> StoreKind {
    let ut = types.underlying_repr(ty);
    match types.get(ut).kind {
        TypeKind::Bool | TypeKind::Int { bits: 8, .. } => StoreKind::I8,
        TypeKind::Int { bits: 16, .. } => StoreKind::I16,
        TypeKind::Int { bits: 32, .. } => StoreKind::I32,
        TypeKind::Float { bits: 32 } => StoreKind::F32,
        TypeKind::Float { bits: 64 } => StoreKind::F64,
        _ => StoreKind::I64,
    }
}

pub(crate) fn c5_type_tag(types: &TypeTable, ty: TypeId) -> Option<i64> {
    let ut = types.underlying_repr(ty);
    match types.get(ut).kind {
        TypeKind::Void => None,
        TypeKind::Bool => Some((Ty::Char as i64) | UNSIGNED_BIT),
        TypeKind::Int {
            bits: 8,
            signed: true,
        } => Some(Ty::Char as i64),
        TypeKind::Int {
            bits: 8,
            signed: false,
        } => Some((Ty::Char as i64) | UNSIGNED_BIT),
        TypeKind::Int {
            bits: 16,
            signed: true,
        } => Some(Ty::Short as i64),
        TypeKind::Int {
            bits: 16,
            signed: false,
        } => Some((Ty::Short as i64) | UNSIGNED_BIT),
        TypeKind::Int {
            bits: 32,
            signed: true,
        } => Some(Ty::Int as i64),
        TypeKind::Int {
            bits: 32,
            signed: false,
        } => Some((Ty::Int as i64) | UNSIGNED_BIT),
        TypeKind::Int {
            bits: 64,
            signed: true,
        } => Some(Ty::LongLong as i64),
        TypeKind::Int {
            bits: 64,
            signed: false,
        } => Some((Ty::LongLong as i64) | UNSIGNED_BIT),
        TypeKind::Float { bits: 32 } => Some(Ty::Float as i64),
        TypeKind::Float { bits: 64 } => Some(Ty::Double as i64),
        TypeKind::Ptr(_) | TypeKind::FnPtr { .. } | TypeKind::Fault | TypeKind::Typeid => {
            Some((Ty::LongLong as i64) | UNSIGNED_BIT)
        }
        _ => None,
    }
}

pub(crate) fn is_known_libc_fn(name: &str) -> bool {
    matches!(
        name,
        "printf"
            | "fprintf"
            | "snprintf"
            | "sprintf"
            | "puts"
            | "putchar"
            | "getchar"
            | "fflush"
            | "fopen"
            | "fclose"
            | "fread"
            | "fwrite"
            | "fseek"
            | "ftell"
            | "fputs"
            | "malloc"
            | "calloc"
            | "realloc"
            | "free"
            | "exit"
            | "abort"
            | "getenv"
            | "memcpy"
            | "memmove"
            | "memset"
            | "memcmp"
            | "strlen"
            | "strcmp"
            | "strncmp"
            | "strcpy"
            | "strncpy"
            | "strchr"
            | "atoi"
            | "atof"
            | "strtol"
            | "strtod"
            | "qsort"
            | "abs"
            | "labs"
    )
}

pub(crate) fn is_known_libm_fn(name: &str) -> bool {
    matches!(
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
            | "exp2"
            | "log"
            | "log2"
            | "log10"
            | "pow"
            | "sqrt"
            | "cbrt"
            | "fabs"
            | "floor"
            | "ceil"
            | "round"
            | "trunc"
            | "fmod"
            | "hypot"
            | "sinf"
            | "cosf"
            | "tanf"
            | "expf"
            | "logf"
            | "log2f"
            | "powf"
            | "sqrtf"
            | "fabsf"
            | "floorf"
            | "ceilf"
            | "roundf"
            | "truncf"
            | "fmodf"
    )
}
