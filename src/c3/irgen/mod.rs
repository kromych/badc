//! Lowering typed C3 HIR directly onto `badc::c5::program::Program` SSA IR.

mod abi;
mod builtins;
mod dce;
mod dwarf;
mod expr;
mod float16;
mod int128;
mod stmt;
mod vec;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::ssa::build::SsaBuilder;
use crate::c5::codegen::{ArgAgg, ArgPlacement, CallConv, Target, plan_param_regs_aggs};
use crate::c5::compiler::types::{UNSIGNED_BIT, void_ty};
use crate::c5::ir::{AggDesc, ArgWidths, BinOp, FpMask, FunctionSsa, LoadKind, StoreKind, ValueId};
use crate::c5::op::Intrinsic;
use crate::c5::preprocessor::{Binding, DylibSpec};
use crate::c5::program::{DataReloc, ExportedFunction, InitFunc, Program, VariableInfo};
use crate::c5::symbol::{Linkage, Symbol};
use crate::c5::token::{Token, Ty};

use self::abi::{C3ReturnAbi, c3_param_agg_desc, c3_return_abi};
use super::hir::{EntryKind, ExternFnInfo, FnId, GlobalId, GlobalInit, TypedFn, TypedProgram};
use super::span::LineMap;
use super::types::{
    TypeId, TypeKind, TypeTable, fnv1a_nonzero_for_target, iface_dispatch_key,
};

/// Options controlling C3 SSA lowering.
#[derive(Debug, Clone)]
pub struct LowerOptions {
    pub runtime_checks: bool,
    pub test_mode: bool,
    pub debug_sources: Vec<(String, LineMap)>,
    pub primary_source_idx: usize,
}

impl Default for LowerOptions {
    fn default() -> Self {
        Self {
            runtime_checks: true,
            test_mode: false,
            debug_sources: Vec::new(),
            primary_source_idx: 0,
        }
    }
}

/// Lower a semantically analyzed C3 program into a `badc::Program`.
pub fn lower_to_program(typed: &TypedProgram, target: Target, opts: LowerOptions) -> Program {
    let mut ctx = ModuleIrGen::new(typed, target, opts);
    ctx.layout_faults();
    ctx.register_typedefs();
    ctx.layout_globals();
    ctx.predeclare_symbols();
    ctx.lower_all_fns();
    ctx.emit_global_init_fn();
    ctx.emit_iface_init_fn();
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
    pub param_agg_descs: Vec<Option<AggDesc>>,
    pub fp_mask: FpMask,
    pub widths: ArgWidths,
    pub extra_widths: Vec<u8>,
    pub ret_abi: C3ReturnAbi,
    pub ret_is_fp: bool,
    pub ret_c5_tag: Option<i64>,
}

pub(crate) struct ModuleIrGen<'a> {
    pub(crate) typed: &'a TypedProgram,
    pub(crate) target: Target,
    pub(crate) runtime_checks: bool,
    pub(crate) test_mode: bool,
    pub(crate) reachable: dce::ReachableSet,
    pub(crate) debug_sources: Vec<(String, LineMap)>,
    pub(crate) primary_source_idx: usize,
    pub(crate) data: Vec<u8>,
    pub(crate) data_object_starts: Vec<i64>,
    pub(crate) const_data_ranges: Vec<(i64, i64)>,
    pub(crate) data_pad_ranges: Vec<(i64, i64)>,
    pub(crate) data_align_marks: Vec<(i64, i64)>,
    pub(crate) data_align: usize,
    pub(crate) data_relocs: Vec<DataReloc>,
    pub(crate) tls_data: Vec<u8>,
    pub(crate) tls_data_relocs: Vec<DataReloc>,
    pub(crate) tls_init_size: usize,
    pub(crate) tls_align: usize,
    pub(crate) global_offsets: Vec<Option<i64>>,
    pub(crate) global_is_tls: Vec<bool>,
    pub(crate) global_sym_indices: Vec<Option<u32>>,
    pub(crate) fault_ids: Vec<u64>,
    pub(crate) string_cache: BTreeMap<Vec<u8>, i64>,
    pub(crate) symbols: Vec<Symbol>,
    pub(crate) fn_ent_pcs: BTreeMap<FnId, usize>,
    pub(crate) fn_abis: BTreeMap<FnId, AbiSig>,
    pub(crate) next_ent_pc: usize,
    pub(crate) ssa_funcs: Vec<FunctionSsa>,
    /// The C library functions the program calls, in flat binding order,
    /// each with the library that exports it on the target.
    pub(crate) bindings: Vec<(CLibrary, Binding)>,
    pub(crate) binding_map: BTreeMap<String, i64>,
    pub(crate) extern_fn_pcs: BTreeMap<FnId, usize>,
    pub(crate) wasm_extern_pcs: BTreeMap<String, usize>,
    pub(crate) extern_function_imports: Vec<(usize, String)>,
    pub(crate) exports: Vec<ExportedFunction>,
    pub(crate) exported_objects: Vec<String>,
    pub(crate) init_funcs: Vec<InitFunc>,
    pub(crate) iface_head_ptr_slot: Option<i64>,
    pub(crate) iface_tramp_pcs: BTreeMap<FnId, usize>,
    pub(crate) type_meta_table: Option<(i64, usize, i64)>,
    pub(crate) fault_desc_table: Option<(i64, usize, i64)>,
    pub(crate) entry_pc: usize,
    pub(crate) dwarf: dwarf::DwarfBuilder,
    pub(crate) variables: Vec<VariableInfo>,
}

impl<'a> ModuleIrGen<'a> {
    fn new(typed: &'a TypedProgram, target: Target, opts: LowerOptions) -> Self {
        let dwarf = dwarf::DwarfBuilder::from_types(&typed.types);
        let reachable = dce::ReachableSet::compute(typed, opts.test_mode);
        Self {
            typed,
            target,
            runtime_checks: opts.runtime_checks,
            test_mode: opts.test_mode,
            reachable,
            debug_sources: opts.debug_sources,
            primary_source_idx: opts.primary_source_idx,
            data: alloc::vec![0u8; crate::c5::layout::DATA_GUARD],
            data_object_starts: Vec::new(),
            const_data_ranges: Vec::new(),
            data_pad_ranges: Vec::new(),
            data_align_marks: Vec::new(),
            data_align: 8,
            data_relocs: Vec::new(),
            tls_data: Vec::new(),
            tls_data_relocs: Vec::new(),
            tls_init_size: 0,
            tls_align: 8,
            global_offsets: alloc::vec![None; typed.globals.len()],
            global_is_tls: alloc::vec![false; typed.globals.len()],
            global_sym_indices: alloc::vec![None; typed.globals.len()],
            fault_ids: Vec::new(),
            string_cache: BTreeMap::new(),
            symbols: Vec::new(),
            fn_ent_pcs: BTreeMap::new(),
            fn_abis: BTreeMap::new(),
            next_ent_pc: 1,
            ssa_funcs: Vec::new(),
            bindings: Vec::new(),
            binding_map: BTreeMap::new(),
            extern_fn_pcs: BTreeMap::new(),
            wasm_extern_pcs: BTreeMap::new(),
            extern_function_imports: Vec::new(),
            exports: Vec::new(),
            exported_objects: Vec::new(),
            init_funcs: Vec::new(),
            iface_head_ptr_slot: None,
            iface_tramp_pcs: BTreeMap::new(),
            type_meta_table: None,
            fault_desc_table: None,
            entry_pc: 0,
            dwarf,
            variables: Vec::new(),
        }
    }

    pub(crate) fn ptr_size(&self) -> usize {
        self.target.ptr_width_bytes()
    }

    pub(crate) fn ptr_load_kind(&self) -> LoadKind {
        if self.target.is_ilp32() {
            LoadKind::U32
        } else {
            LoadKind::I64
        }
    }

    pub(crate) fn ptr_store_kind(&self) -> StoreKind {
        if self.target.is_ilp32() {
            StoreKind::I32
        } else {
            StoreKind::I64
        }
    }

    fn write_ptr_word(&self, buf: &mut [u8], off: usize, val: u64) {
        let psz = self.ptr_size();
        let bytes = val.to_le_bytes();
        buf[off..off + psz].copy_from_slice(&bytes[..psz]);
    }

    fn push_ptr_word(&self, buf: &mut Vec<u8>, val: u64) {
        let psz = self.ptr_size();
        let bytes = val.to_le_bytes();
        buf.extend_from_slice(&bytes[..psz]);
    }

    pub(crate) fn ensure_extern_c_fn_pc(
        &mut self,
        name: &str,
        params: &[TypeId],
        ret: TypeId,
        is_variadic: bool,
        is_noreturn: bool,
    ) -> usize {
        if let Some(&pc) = self.wasm_extern_pcs.get(name) {
            return pc;
        }
        let placeholder_pc = self.alloc_ent_pc();
        let abi = compute_abi_sig(&self.typed.types, self.target, params, ret);
        let mut sym = make_symbol(String::from(name), Token::Id as i64);
        sym.class = Token::Fun as i64;
        sym.val = placeholder_pc as i64;
        sym.defined_here = false;
        sym.linkage = Linkage::External;
        sym.type_ = if ret == TypeId::VOID || abi.ret_abi.is_out_ptr() {
            void_ty()
        } else {
            c5_type_tag(&self.typed.types, ret).unwrap_or(Ty::Int as i64)
        };
        sym.is_noreturn = is_noreturn;
        let mut param_tags = Vec::with_capacity(params.len() + usize::from(abi.ret_abi.is_out_ptr()));
        if abi.ret_abi.is_out_ptr() {
            param_tags.push((Ty::Char as i64) + (Ty::Ptr as i64));
        }
        for &p in params {
            let tag = if self.typed.types.is_aggregate(p) {
                (Ty::Char as i64) + (Ty::Ptr as i64)
            } else {
                c5_type_tag(&self.typed.types, p).unwrap_or(Ty::LongLong as i64)
            };
            param_tags.push(tag);
        }
        sym.fn_type.params.types = param_tags;
        sym.fn_type.params.variadic = is_variadic;
        sym.fn_type.params.prototyped = true;
        self.symbols.push(sym);
        self.wasm_extern_pcs.insert(String::from(name), placeholder_pc);
        self.extern_function_imports
            .push((placeholder_pc, String::from(name)));
        placeholder_pc
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_named_c_call(
        &mut self,
        b: &mut SsaBuilder,
        name: &str,
        params: &[TypeId],
        ret: TypeId,
        is_variadic: bool,
        args: Vec<ValueId>,
        fp_mask: FpMask,
        widths_override: Option<ArgWidths>,
    ) -> ValueId {
        let ret_is_fp = self
            .typed
            .types
            .float_bits(ret)
            .is_some_and(|bits| bits >= 32);
        if !self.target.is_wasm() {
            let bidx = self.ensure_named_libc_binding(name, params, ret, is_variadic);
            let call = b.call_ext(bidx, args, fp_mask, ret_is_fp);
            if let Some(w) = widths_override {
                b.set_call_arg_widths(call, w);
            }
            return call;
        }
        let pc = self.ensure_extern_c_fn_pc(
            name,
            params,
            ret,
            is_variadic,
            matches!(name, "exit" | "abort"),
        );
        let fixed = params.len();
        let nargs = args.len();
        let call = b.call(pc, args, fixed, ret_is_fp, fp_mask, CallConv::Target);
        let widths = widths_override.unwrap_or_else(|| {
            let mut w = ArgWidths::default();
            for i in 0..nargs {
                let bytes = params
                    .get(i)
                    .map(|&t| self.typed.types.size_of(t).clamp(1, 8) as u32)
                    .unwrap_or(self.ptr_size() as u32);
                w.set(i, bytes);
            }
            w
        });
        b.set_call_arg_widths(call, widths);
        let ret_tag = if ret == TypeId::VOID {
            void_ty()
        } else {
            c5_type_tag(&self.typed.types, ret).unwrap_or(Ty::Int as i64)
        };
        b.set_call_ret_type_tag(call, Some(ret_tag));
        if is_variadic {
            b.set_call_variadic(call, fixed);
        }
        call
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
        // Each faultdef gets a deterministic, cross-TU ABI-stable non-zero tag.
        for f in &self.typed.faults {
            let tag = fnv1a_nonzero_for_target(
                self.target,
                format!("fault:{}", f.qualified).as_bytes(),
            );
            self.fault_ids.push(tag);
        }
    }

    /// Return the `.data` offset of a pointer cell holding the address of the
    /// linker-merged weak `__c3_iface_head` linked-list head.
    pub(crate) fn ensure_iface_head_ptr_slot(&mut self) -> i64 {
        if let Some(slot) = self.iface_head_ptr_slot {
            return slot;
        }
        let psz = self.ptr_size();
        let head_off = self.alloc_data(&alloc::vec![0u8; psz], psz, false);
        let sym_idx = self.symbols.len() as u32;
        let mut sym = make_symbol(String::from("__c3_iface_head"), Token::Id as i64);
        sym.class = Token::Glo as i64;
        sym.type_ = (Ty::Char as i64) + (Ty::Ptr as i64);
        sym.val = head_off;
        sym.data_byte_size = psz as i64;
        sym.data_align = psz as i64;
        sym.defined_here = true;
        sym.has_initializer = true;
        sym.linkage = Linkage::External;
        sym.is_weak = true;
        self.symbols.push(sym);

        let mut ptr_buf = alloc::vec![0u8; psz];
        self.write_ptr_word(&mut ptr_buf, 0, head_off as u64);
        let ptr_slot = self.alloc_data(&ptr_buf, psz, false);
        self.data_relocs.push(DataReloc {
            data_offset: ptr_slot as u64,
            target_offset: head_off as u64,
            target_anchor: head_off as u64,
            target_sym: Some(sym_idx),
        });
        self.iface_head_ptr_slot = Some(ptr_slot);
        ptr_slot
    }

    pub(crate) fn ensure_type_meta_table(&mut self) -> (i64, usize, i64) {
        if let Some(info) = self.type_meta_table {
            return info;
        }
        let psz = self.ptr_size();
        let void_tid = self.typed.types.stable_typeid(TypeId::VOID);
        let count = self.typed.type_meta.len();
        let mut table_buf = Vec::with_capacity((count + 1) * 64);
        let mut name_relocs: Vec<(usize, i64)> = Vec::new();
        for i in 0..count {
            let entry = self.typed.type_meta[i].clone();
            let (names_off, names_len) = if entry.names.is_empty() {
                (0i64, 0u64)
            } else {
                let mut str_offs = Vec::with_capacity(entry.names.len());
                for n in &entry.names {
                    str_offs.push((self.intern_bytes(n.as_bytes(), true), n.len() as u64));
                }
                let mut arr_buf = Vec::with_capacity(str_offs.len() * (2 * psz));
                for &(soff, slen) in &str_offs {
                    self.push_ptr_word(&mut arr_buf, soff as u64);
                    self.push_ptr_word(&mut arr_buf, slen);
                }
                let arr_off = self.alloc_data(&arr_buf, psz, false);
                for (j, &(soff, _)) in str_offs.iter().enumerate() {
                    self.data_relocs.push(DataReloc {
                        data_offset: (arr_off + (j * 2 * psz) as i64) as u64,
                        target_offset: soff as u64,
                        target_anchor: soff as u64,
                        target_sym: None,
                    });
                }
                name_relocs.push((i, arr_off));
                (arr_off, str_offs.len() as u64)
            };
            table_buf.extend_from_slice(&entry.stable_id.to_le_bytes());
            table_buf.extend_from_slice(&entry.size.to_le_bytes());
            table_buf.extend_from_slice(&u64::from(entry.kind).to_le_bytes());
            table_buf.extend_from_slice(&entry.len.to_le_bytes());
            table_buf.extend_from_slice(&entry.inner_id.to_le_bytes());
            table_buf.extend_from_slice(&entry.parent_id.to_le_bytes());
            table_buf.extend_from_slice(&(names_off as u64).to_le_bytes());
            table_buf.extend_from_slice(&names_len.to_le_bytes());
        }
        // Default/fallback record at `table_off + count * 64`.
        table_buf.extend_from_slice(&0u64.to_le_bytes());
        table_buf.extend_from_slice(&0u64.to_le_bytes());
        table_buf.extend_from_slice(&0u64.to_le_bytes());
        table_buf.extend_from_slice(&0u64.to_le_bytes());
        table_buf.extend_from_slice(&void_tid.to_le_bytes());
        table_buf.extend_from_slice(&void_tid.to_le_bytes());
        table_buf.extend_from_slice(&0u64.to_le_bytes());
        table_buf.extend_from_slice(&0u64.to_le_bytes());

        let table_off = self.alloc_data(&table_buf, 8, false);
        for (idx, arr_off) in name_relocs {
            self.data_relocs.push(DataReloc {
                data_offset: (table_off + (idx * 64) as i64 + 48) as u64,
                target_offset: arr_off as u64,
                target_anchor: arr_off as u64,
                target_sym: None,
            });
        }
        let default_off = table_off + (count * 64) as i64;
        let info = (table_off, count, default_off);
        self.type_meta_table = Some(info);
        info
    }

    pub(crate) fn ensure_fault_desc_table(&mut self) -> (i64, usize, i64) {
        if let Some(info) = self.fault_desc_table {
            return info;
        }
        let count = self.typed.faults.len();
        let mut table_buf = Vec::with_capacity((count + 1) * 24);
        let mut str_relocs: Vec<(usize, i64)> = Vec::with_capacity(count + 1);
        for i in 0..count {
            let tag = self.fault_ids[i];
            let q = self.typed.faults[i].description();
            let soff = self.intern_bytes(q.as_bytes(), true);
            table_buf.extend_from_slice(&tag.to_le_bytes());
            table_buf.extend_from_slice(&(soff as u64).to_le_bytes());
            table_buf.extend_from_slice(&(q.len() as u64).to_le_bytes());
            str_relocs.push((i, soff));
        }
        let fallback_str = b"<fault>";
        let foff = self.intern_bytes(fallback_str, true);
        table_buf.extend_from_slice(&0u64.to_le_bytes());
        table_buf.extend_from_slice(&(foff as u64).to_le_bytes());
        table_buf.extend_from_slice(&(fallback_str.len() as u64).to_le_bytes());
        str_relocs.push((count, foff));

        let table_off = self.alloc_data(&table_buf, 8, false);
        for (idx, soff) in str_relocs {
            self.data_relocs.push(DataReloc {
                data_offset: (table_off + (idx * 24) as i64 + 8) as u64,
                target_offset: soff as u64,
                target_anchor: soff as u64,
                target_sym: None,
            });
        }
        let default_off = table_off + (count * 24) as i64;
        let info = (table_off, count, default_off);
        self.fault_desc_table = Some(info);
        info
    }

    fn register_defined_global_symbol(
        &mut self,
        g_idx: usize,
        off: i64,
        sz: usize,
        al: usize,
        is_tls: bool,
    ) {
        let g = &self.typed.globals[g_idx];
        let sym_idx = self.symbols.len() as u32;
        let mut sym = if g.artificial {
            make_symbol(g.link_name.clone(), Token::Id as i64)
        } else {
            let mut sym = make_symbol(g.qualified_name.clone(), Token::Id as i64);
            sym.asm_name = Some(g.link_name.clone());
            sym
        };
        sym.artificial = g.artificial;
        sym.class = Token::Glo as i64;
        let types = &self.typed.types;
        self.dwarf
            .object_type(types, g.ty)
            .apply_to_symbol(&mut sym);
        sym.binding.decl_spelling.typedef = self.dwarf.spelling_typedef(types, g.ty);
        sym.binding.decl_file = g.source_file;
        if let Some(local) = g.local {
            sym.binding.decl_line = self.source_line(g.source_file, local.decl) as usize;
            sym.binding.scope_end_line = self.scope_end_line(g.source_file, local.scope_end);
        }
        sym.val = off;
        sym.data_byte_size = sz as i64;
        sym.data_align = al as i64;
        sym.defined_here = true;
        sym.has_initializer = true;
        sym.is_thread_local = is_tls;
        sym.linkage = if g.is_exported || g.is_external_linkage {
            Linkage::External
        } else {
            Linkage::Internal
        };
        let exported = if g.is_exported {
            Some(g.link_name.clone())
        } else {
            None
        };
        self.symbols.push(sym);
        self.global_sym_indices[g_idx] = Some(sym_idx);
        if let Some(name) = exported {
            self.exported_objects.push(name);
        }
    }

    fn layout_globals(&mut self) {
        let mut pending_relocs: Vec<(bool, i64, GlobalId, i64)> = Vec::new();
        let mut tls_init_indices: Vec<usize> = Vec::new();
        let mut tls_zero_indices: Vec<usize> = Vec::new();
        let mut max_tbss_align = 1usize;

        for idx in 0..self.typed.globals.len() {
            let g = &self.typed.globals[idx];
            if !self.reachable.globals.contains(&g.id) {
                continue;
            }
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
                if !self.target.is_wasm() && self.target.names_std_stream(&g.link_name) {
                    let name = g.link_name.clone();
                    self.ensure_libc_data_binding(&name);
                }
                continue;
            }
            if g.is_tlocal {
                let has_static_init = matches!(
                    &g.init,
                    Some(
                        GlobalInit::Bytes(_)
                            | GlobalInit::StringSlice(_)
                            | GlobalInit::GlobalAddr { .. }
                            | GlobalInit::AnyGlobal { .. }
                    )
                );
                if has_static_init {
                    tls_init_indices.push(idx);
                } else {
                    max_tbss_align =
                        max_tbss_align.max(self.typed.types.align_of(g.ty).max(1) as usize);
                    tls_zero_indices.push(idx);
                }
                continue;
            }

            let psz = self.ptr_size();
            let sz = self.typed.types.size_of(g.ty).max(1) as usize;
            let al = self.typed.types.align_of(g.ty).max(1) as usize;
            let is_const = g.is_const;
            let off = match g.init.clone() {
                Some(GlobalInit::Bytes(b)) => {
                    let mut buf = alloc::vec![0u8; sz];
                    let n = b.len().min(sz);
                    buf[..n].copy_from_slice(&b[..n]);
                    self.alloc_data(&buf, al, is_const)
                }
                Some(GlobalInit::StringSlice(sbytes)) => {
                    let str_off = self.intern_bytes(&sbytes, true);
                    let mut buf = alloc::vec![0u8; sz.max(2 * psz)];
                    self.write_ptr_word(&mut buf, 0, str_off as u64);
                    self.write_ptr_word(&mut buf, psz, sbytes.len() as u64);
                    let slice_off = self.alloc_data(&buf, al.max(psz), is_const);
                    self.data_relocs.push(DataReloc {
                        data_offset: slice_off as u64,
                        target_offset: str_off as u64,
                        target_anchor: str_off as u64,
                        target_sym: None,
                    });
                    slice_off
                }
                Some(GlobalInit::GlobalAddr { target, offset }) => {
                    let buf = alloc::vec![0u8; sz.max(psz)];
                    let slot = self.alloc_data(&buf, al.max(psz), is_const);
                    pending_relocs.push((false, slot, target, offset));
                    slot
                }
                Some(GlobalInit::AnyGlobal { target, typeid }) => {
                    let mut buf = alloc::vec![0u8; sz.max(2 * psz)];
                    self.write_ptr_word(&mut buf, psz, typeid);
                    let slot = self.alloc_data(&buf, al.max(psz), is_const);
                    pending_relocs.push((false, slot, target, 0));
                    slot
                }
                _ => {
                    let buf = alloc::vec![0u8; sz];
                    self.alloc_data(&buf, al, false)
                }
            };
            self.global_offsets[i] = Some(off);
            self.register_defined_global_symbol(idx, off, sz, al, false);
        }

        // Emit initialized TLS globals (`.tdata`) before zero/runtime TLS globals (`.tbss`)
        // so `off - tls_init_size` preserves alignment for every `.tbss` symbol.
        let psz = self.ptr_size();
        for idx in tls_init_indices {
            let g = &self.typed.globals[idx];
            let i = g.id.0 as usize;
            let sz = self.typed.types.size_of(g.ty).max(1) as usize;
            let al = self.typed.types.align_of(g.ty).max(1) as usize;
            self.tls_align = self.tls_align.max(al);
            let aligned = self.tls_data.len().next_multiple_of(al);
            self.tls_data.resize(aligned, 0);
            let off = self.tls_data.len() as i64;
            match g.init.clone() {
                Some(GlobalInit::Bytes(b)) => {
                    let mut buf = alloc::vec![0u8; sz];
                    let n = b.len().min(sz);
                    buf[..n].copy_from_slice(&b[..n]);
                    self.tls_data.extend_from_slice(&buf);
                }
                Some(GlobalInit::StringSlice(sbytes)) => {
                    let str_off = self.intern_bytes(&sbytes, true);
                    let mut buf = alloc::vec![0u8; sz.max(2 * psz)];
                    self.write_ptr_word(&mut buf, 0, str_off as u64);
                    self.write_ptr_word(&mut buf, psz, sbytes.len() as u64);
                    self.tls_data.extend_from_slice(&buf);
                    self.tls_data_relocs.push(DataReloc {
                        data_offset: off as u64,
                        target_offset: str_off as u64,
                        target_anchor: str_off as u64,
                        target_sym: None,
                    });
                }
                Some(GlobalInit::GlobalAddr { target, offset }) => {
                    self.tls_data.resize(self.tls_data.len() + sz.max(psz), 0);
                    pending_relocs.push((true, off, target, offset));
                }
                Some(GlobalInit::AnyGlobal { target, typeid }) => {
                    let mut buf = alloc::vec![0u8; sz.max(2 * psz)];
                    self.write_ptr_word(&mut buf, psz, typeid);
                    self.tls_data.extend_from_slice(&buf);
                    pending_relocs.push((true, off, target, 0));
                }
                _ => unreachable!(),
            }
            self.tls_init_size = self.tls_data.len();
            self.global_offsets[i] = Some(off);
            self.global_is_tls[i] = true;
            self.register_defined_global_symbol(idx, off, sz, al, true);
        }

        if !tls_zero_indices.is_empty() && self.tls_init_size > 0 {
            let aligned = self.tls_data.len().next_multiple_of(max_tbss_align);
            self.tls_data.resize(aligned, 0);
            self.tls_init_size = self.tls_data.len();
        }
        for idx in tls_zero_indices {
            let g = &self.typed.globals[idx];
            let i = g.id.0 as usize;
            let sz = self.typed.types.size_of(g.ty).max(1) as usize;
            let al = self.typed.types.align_of(g.ty).max(1) as usize;
            self.tls_align = self.tls_align.max(al);
            let aligned = self.tls_data.len().next_multiple_of(al);
            self.tls_data.resize(aligned, 0);
            let off = self.tls_data.len() as i64;
            self.tls_data.resize(self.tls_data.len() + sz, 0);
            self.global_offsets[i] = Some(off);
            self.global_is_tls[i] = true;
            self.register_defined_global_symbol(idx, off, sz, al, true);
        }

        for (is_tls, slot_off, target, addend) in pending_relocs {
            let Some(target_off) = self.global_offsets[target.0 as usize] else {
                continue;
            };
            let abs_target = (target_off + addend) as u64;
            let reloc = DataReloc {
                data_offset: slot_off as u64,
                target_offset: abs_target,
                target_anchor: target_off as u64,
                target_sym: None,
            };
            let s = slot_off as usize;
            let target_bytes = abs_target.to_le_bytes();
            if is_tls {
                self.tls_data[s..s + psz].copy_from_slice(&target_bytes[..psz]);
                self.tls_data_relocs.push(reloc);
            } else {
                self.data[s..s + psz].copy_from_slice(&target_bytes[..psz]);
                self.data_relocs.push(reloc);
            }
        }
    }

    fn predeclare_symbols(&mut self) {
        // Assign ent_pcs and ABIs to every reachable C3 function.
        for f in &self.typed.fns {
            if !self.reachable.fns.contains(&f.id) {
                continue;
            }
            let pc = self.alloc_ent_pc();
            self.fn_ent_pcs.insert(f.id, pc);
            let params: Vec<TypeId> = f
                .params
                .iter()
                .map(|lid| f.locals[lid.0 as usize].ty)
                .collect();
            let abi = compute_abi_sig(&self.typed.types, self.target, &params, f.ret);
            self.fn_abis.insert(f.id, abi);

            let mut sym = make_symbol(f.link_name.clone(), Token::Id as i64);
            sym.class = Token::Fun as i64;
            sym.val = pc as i64;
            sym.defined_here = true;
            sym.type_ = self.dwarf.object_type(&self.typed.types, f.ret).tag;
            sym.linkage = if f.is_exported || f.is_external_linkage {
                Linkage::External
            } else {
                Linkage::Internal
            };
            sym.is_noreturn = f.is_noreturn;
            sym.is_constructor = f.init_priority.is_some();
            sym.is_destructor = f.is_finalizer;
            self.symbols.push(sym);
            if f.is_exported {
                self.exports.push(ExportedFunction {
                    name: f.link_name.clone(),
                    ent_pc: pc,
                });
            }
            if let Some(prio) = f.init_priority {
                self.init_funcs.push(InitFunc {
                    name: f.link_name.clone(),
                    ent_pc: pc,
                    is_destructor: false,
                    priority: prio,
                });
            }
            if f.is_finalizer {
                self.init_funcs.push(InitFunc {
                    name: f.link_name.clone(),
                    ent_pc: pc,
                    is_destructor: true,
                    priority: None,
                });
            }
        }

        // Predeclare reachable extern functions (known libc/libm binding or external object symbol).
        for ef in &self.typed.extern_fns {
            if !self.reachable.extern_fns.contains(&ef.id) {
                continue;
            }
            let abi = compute_abi_sig(&self.typed.types, self.target, &ef.params, ef.ret);
            self.fn_abis.insert(ef.id, abi);
            if !self.target.is_wasm()
                && (is_known_libc_fn(self.target, &ef.link_name)
                    || is_known_libm_fn(&ef.link_name))
            {
                self.ensure_libc_binding(ef);
            } else {
                let placeholder_pc = self.ensure_extern_c_fn_pc(
                    &ef.link_name,
                    &ef.params,
                    ef.ret,
                    ef.is_variadic,
                    ef.is_noreturn,
                );
                self.extern_fn_pcs.insert(ef.id, placeholder_pc);
            }
        }
        for (g_idx, g) in self.typed.globals.iter().enumerate() {
            if let Some(local) = g.local
                && let Some(sym_idx) = self.global_sym_indices[g_idx]
            {
                let sym = &mut self.symbols[sym_idx as usize];
                sym.owner_ent_pc = self.fn_ent_pcs.get(&local.owner).map(|&pc| pc as u64);
                // A static local of a function the program does not lower has
                // no scope in it.
                sym.artificial |= sym.owner_ent_pc.is_none();
            }
        }
    }

    /// The typedef symbols naming the program's types for the debug info.
    fn register_typedefs(&mut self) {
        for (tid, name, ty) in self.dwarf.typedefs_to_declare(&self.typed.types) {
            let mut sym = make_symbol(name, Token::Id as i64);
            sym.class = Token::Typedef as i64;
            ty.apply_to_symbol(&mut sym);
            self.dwarf.bind_typedef(tid, self.symbols.len() as u32);
            self.symbols.push(sym);
        }
    }

    /// The line of source offset `offset` in file `file`, 0 when the file
    /// has no line table.
    fn source_line(&self, file: u32, offset: u32) -> u32 {
        (self.debug_sources.get(file as usize)).map_or(0, |(_, lm)| lm.line_col(offset).line)
    }

    /// The line a scope ending at offset `end`, past its last character,
    /// closes on; 0 for a scope that ends with its function.
    fn scope_end_line(&self, file: u32, end: u32) -> u32 {
        if end == 0 {
            0
        } else {
            self.source_line(file, end - 1)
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

    /// A binding of the C library's data object `name`: the VM resolves a
    /// reference to it as the program's link does.
    fn ensure_libc_data_binding(&mut self, name: &str) {
        if self.binding_map.contains_key(name) {
            return;
        }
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
        self.binding_map
            .insert(String::from(name), self.bindings.len() as i64);
        self.bindings.push((CLibrary::C, binding));
    }

    pub(crate) fn ensure_libc_binding(&mut self, ef: &ExternFnInfo) -> i64 {
        if let Some(&idx) = self.binding_map.get(&ef.link_name) {
            return idx;
        }
        let (library, symbol) = c_library_binding(self.target, &ef.link_name);
        let real_symbol = if self.target == Target::MacOSAarch64 {
            format!("_{symbol}")
        } else {
            String::from(symbol)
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
        let idx = self.bindings.len() as i64;
        self.bindings.push((library, binding));
        self.binding_map.insert(ef.link_name.clone(), idx);
        idx
    }

    fn lower_all_fns(&mut self) {
        for f in self.typed.fns.clone() {
            if !self.reachable.fns.contains(&f.id) {
                continue;
            }
            self.lower_fn(&f);
        }
    }

    fn lower_fn(&mut self, f: &TypedFn) {
        let ent_pc = self.fn_ent_pcs[&f.id];
        let abi = self.fn_abis[&f.id].clone();
        let param_tys: Vec<TypeId> = f
            .params
            .iter()
            .map(|&pid| f.locals[pid.0 as usize].ty)
            .collect();
        let (mut b, param_slots, ret_out_slot) =
            self.begin_fn_with_params(ent_pc, &f.link_name, &param_tys, f.ret, &abi);

        let mut local_slots: Vec<i64> = alloc::vec![0; f.locals.len()];
        for (&pid, &pslot) in f.params.iter().zip(param_slots.iter()) {
            local_slots[pid.0 as usize] = pslot;
        }
        for loc in &f.locals {
            if !loc.is_param {
                let slot = if self.typed.types.is_aggregate(loc.ty) {
                    let sz = self.typed.types.size_of(loc.ty).max(1) as i64;
                    let al = self.typed.types.align_of(loc.ty).max(1) as i64;
                    b.alloc_synthetic_struct(sz, al)
                } else {
                    b.alloc_synthetic_local()
                };
                local_slots[loc.id.0 as usize] = slot;
            }
        }

        let mut fg = stmt::FuncIrGen {
            m: self,
            f,
            b,
            local_slots,
            ret_out_slot,
            ret_abi: abi.ret_abi,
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
        let recorded_slots = fg.local_slots;
        let mut func = fg.b.finish();
        func.end_pc = ent_pc + 1;
        func.is_noreturn = f.is_noreturn;
        // A parameter is in scope throughout the body.
        let lines = |loc: &crate::c3::hir::LocalInfo| dwarf::LocalLines {
            decl_line: match loc.is_param {
                true => 0,
                false => self.source_line(f.source_file, loc.decl),
            },
            scope_end_line: self.scope_end_line(f.source_file, loc.scope_end),
        };
        let mut variables = Vec::new();
        (self.dwarf).record_fn_variables(
            &self.typed.types,
            f,
            ent_pc,
            &recorded_slots,
            &lines,
            &mut variables,
        );
        self.variables.append(&mut variables);
        self.ssa_funcs.push(func);
    }

    fn emit_global_init_fn(&mut self) {
        let runtime_inits: Vec<(
            GlobalId,
            TypeId,
            super::hir::TypedExpr,
            Vec<super::hir::LocalInfo>,
        )> = self
            .typed
            .globals
            .iter()
            .filter(|g| self.reachable.globals.contains(&g.id))
            .filter_map(|g| match &g.init {
                Some(GlobalInit::RuntimeExpr { expr, locals }) => {
                    Some((g.id, g.ty, expr.clone(), locals.clone()))
                }
                _ => None,
            })
            .collect();
        if runtime_inits.is_empty() {
            return;
        }
        let ent_pc = self.alloc_ent_pc();
        let name = String::from("__c3_global_init");
        let mut b = SsaBuilder::new(ent_pc, 0, false);
        b.set_name(name.clone());
        b.set_ret_type_tag(void_ty(), self.target);
        let _alloca = b.alloca_init(0);

        let mut global_init_terminated = false;
        for (gid, gty, expr, locals) in &runtime_inits {
            if global_init_terminated {
                break;
            }
            let mut local_slots = Vec::with_capacity(locals.len());
            for loc in locals {
                let slot = if self.typed.types.is_aggregate(loc.ty) {
                    let sz = self.typed.types.size_of(loc.ty).max(1) as i64;
                    let al = self.typed.types.align_of(loc.ty).max(1) as i64;
                    b.alloc_synthetic_struct(sz, al)
                } else {
                    b.alloc_synthetic_local()
                };
                local_slots.push(slot);
            }
            let dummy_fn = TypedFn {
                id: FnId(u32::MAX),
                name: name.clone(),
                link_name: name.clone(),
                params: Vec::new(),
                locals: locals.clone(),
                ret: TypeId::VOID,
                is_exported: false,
                is_external_linkage: false,
                is_stdlib: false,
                is_noreturn: false,
                is_test: false,
                source_file: 0,
                init_priority: None,
                is_finalizer: false,
                body: Vec::new(),
                span: super::span::Span::DUMMY,
            };
            let mut fg = stmt::FuncIrGen {
                m: self,
                f: &dummy_fn,
                b,
                local_slots,
                ret_out_slot: None,
                ret_abi: C3ReturnAbi::Scalar,
                ret_ty: TypeId::VOID,
                defer_scopes: alloc::vec![Vec::new()],
                loop_targets: Vec::new(),
                terminated: false,
            };
            let off = fg.m.global_offsets[gid.0 as usize].unwrap_or(0);
            let dst = if fg.m.global_is_tls[gid.0 as usize] {
                fg.b.tls_addr(off)
            } else {
                fg.b.imm_data(off)
            };
            fg.emit_store_expr_to_addr(expr, dst, *gty);
            global_init_terminated = fg.terminated;
            b = fg.b;
        }

        if !global_init_terminated {
            b.return_none();
        }
        b.place_region_members();
        let mut func = b.finish();
        func.end_pc = ent_pc + 1;
        self.ssa_funcs.push(func);

        let mut sym = make_symbol(name.clone(), Token::Id as i64);
        sym.class = Token::Fun as i64;
        sym.val = ent_pc as i64;
        sym.defined_here = true;
        sym.type_ = void_ty();
        sym.linkage = Linkage::Internal;
        sym.is_constructor = true;
        self.symbols.push(sym);
        self.init_funcs.push(InitFunc {
            name,
            ent_pc,
            is_destructor: false,
            priority: Some(1),
        });
    }

    fn emit_iface_init_fn(&mut self) {
        if self.typed.iface_impls.is_empty() {
            return;
        }
        let head_ptr_slot = self.ensure_iface_head_ptr_slot();
        let impls = self.typed.iface_impls.clone();
        // Prepare target PCs (synthesizing a uniform `void* self` trampoline when a method
        // takes `self` by value) and static 32-byte registry nodes `[key, fn_ptr, off, next]`.
        let mut nodes: Vec<(i64, u64, usize, u64)> = Vec::with_capacity(impls.len());
        for entry in &impls {
            let Some(&orig_pc) = self.fn_ent_pcs.get(&entry.fn_id) else {
                continue;
            };
            let target_pc = self.iface_dispatch_pc_for(entry.fn_id, orig_pc);
            let node_off = self.alloc_data(&[0u8; 32], 8, false);
            let key = iface_dispatch_key(entry.concrete_tid, entry.method_hash);
            nodes.push((node_off, key, target_pc, entry.offset));
        }
        if nodes.is_empty() {
            return;
        }
        let ent_pc = self.alloc_ent_pc();
        let name = String::from("__c3_iface_init");
        let mut b = SsaBuilder::new(ent_pc, 0, false);
        b.set_name(name.clone());
        b.set_ret_type_tag(void_ty(), self.target);
        let _alloca = b.alloca_init(0);

        let ptr_lk = self.ptr_load_kind();
        let ptr_sk = self.ptr_store_kind();
        let ptr_cell = b.imm_data(head_ptr_slot);
        let head_addr = b.load(ptr_cell, ptr_lk);
        for (node_off, key, target_pc, offset) in nodes {
            let node = b.imm_data(node_off);
            let kv = b.imm(key as i64);
            b.store(node, kv, StoreKind::I64);
            let fptr = b.imm_code(target_pc);
            let fptr_addr = b.binop_imm(BinOp::Add, node, 8);
            b.store(fptr_addr, fptr, StoreKind::I64);
            let off_val = b.imm(offset as i64);
            let off_addr = b.binop_imm(BinOp::Add, node, 16);
            b.store(off_addr, off_val, StoreKind::I64);
            let old_head = b.load(head_addr, ptr_lk);
            let next_addr = b.binop_imm(BinOp::Add, node, 24);
            b.store(next_addr, old_head, StoreKind::I64);
            b.store(head_addr, node, ptr_sk);
        }
        b.return_none();
        b.place_region_members();
        let mut func = b.finish();
        func.end_pc = ent_pc + 1;
        self.ssa_funcs.push(func);

        let mut sym = make_symbol(name.clone(), Token::Id as i64);
        sym.class = Token::Fun as i64;
        sym.val = ent_pc as i64;
        sym.defined_here = true;
        sym.type_ = void_ty();
        sym.linkage = Linkage::Internal;
        sym.is_constructor = true;
        self.symbols.push(sym);
        self.init_funcs.push(InitFunc {
            name,
            ent_pc,
            is_destructor: false,
            priority: Some(0),
        });
    }

    /// Return the entry PC of a `(void* self, args...) -> ret` callable wrapper for `fid`.
    /// When `fid` already takes `&self` (pointer param 0), returns `orig_pc` directly.
    fn iface_dispatch_pc_for(&mut self, fid: FnId, orig_pc: usize) -> usize {
        if let Some(&cached) = self.iface_tramp_pcs.get(&fid) {
            return cached;
        }
        let Some(f) = self.typed.fns.iter().find(|f| f.id == fid).cloned() else {
            return orig_pc;
        };
        let Some(&p0_lid) = f.params.first() else {
            return orig_pc;
        };
        let p0_ty = f.locals[p0_lid.0 as usize].ty;
        if self.typed.types.is_ptr(p0_ty) {
            return orig_pc;
        }
        // Synthesize a uniform `(void* self, extra_params...) -> ret` trampoline.
        let mut tramp_param_tys = alloc::vec![TypeId::VOID_PTR];
        for &lid in f.params.iter().skip(1) {
            tramp_param_tys.push(f.locals[lid.0 as usize].ty);
        }
        let abi = compute_abi_sig(&self.typed.types, self.target, &tramp_param_tys, f.ret);
        let ent_pc = self.alloc_ent_pc();
        let tramp_name = format!("__c3_iface_tramp_{}", f.link_name);
        let (mut b, param_slots_raw, ret_out_slot) =
            self.begin_fn_with_params(ent_pc, &tramp_name, &tramp_param_tys, f.ret, &abi);
        let self_ptr_slot = param_slots_raw[0];
        let param_slots: Vec<(i64, TypeId, bool)> = tramp_param_tys
            .iter()
            .enumerate()
            .skip(1)
            .map(|(i, &pty)| (param_slots_raw[i], pty, self.typed.types.is_aggregate(pty)))
            .collect();
        let dummy_fn = TypedFn {
            id: FnId(u32::MAX),
            name: tramp_name.clone(),
            link_name: tramp_name.clone(),
            params: Vec::new(),
            locals: Vec::new(),
            ret: f.ret,
            is_exported: false,
            is_external_linkage: false,
            is_stdlib: false,
            is_noreturn: false,
            is_test: false,
            source_file: 0,
            init_priority: None,
            is_finalizer: false,
            body: Vec::new(),
            span: super::span::Span::DUMMY,
        };
        let ptr_lk = self.ptr_load_kind();
        let ret_is_agg = f.ret != TypeId::VOID && self.typed.types.is_aggregate(f.ret);
        let agg_dst = if ret_is_agg {
            if let Some(ro) = ret_out_slot {
                Some(b.load_local(ro, ptr_lk))
            } else {
                let sz = self.typed.types.size_of(f.ret).max(1) as i64;
                let al = self.typed.types.align_of(f.ret).max(1) as i64;
                let s = b.alloc_synthetic_struct(sz, al);
                Some(b.local_addr(s))
            }
        } else {
            None
        };
        let mut fg = stmt::FuncIrGen {
            m: self,
            f: &dummy_fn,
            b,
            local_slots: Vec::new(),
            ret_out_slot,
            ret_abi: abi.ret_abi.clone(),
            ret_ty: f.ret,
            defer_scopes: alloc::vec![Vec::new()],
            loop_targets: Vec::new(),
            terminated: false,
        };
        let sp = fg.b.load_local(self_ptr_slot, ptr_lk);
        let r = fg.emit_direct_interface_target(fid, sp, &param_slots, f.ret, agg_dst);
        if f.ret == TypeId::VOID {
            fg.b.return_none();
        } else if let Some(d) = agg_dst {
            fg.b.return_(d);
        } else {
            fg.b.return_(r);
        }
        fg.b.place_region_members();
        let mut func = fg.b.finish();
        func.end_pc = ent_pc + 1;
        self.ssa_funcs.push(func);

        let mut sym = make_symbol(tramp_name, Token::Id as i64);
        sym.class = Token::Fun as i64;
        sym.val = ent_pc as i64;
        sym.defined_here = true;
        sym.type_ = if f.ret == TypeId::VOID || abi.ret_abi.is_out_ptr() {
            void_ty()
        } else {
            c5_type_tag(&self.typed.types, f.ret).unwrap_or(Ty::Int as i64)
        };
        sym.linkage = Linkage::Internal;
        self.symbols.push(sym);
        self.iface_tramp_pcs.insert(fid, ent_pc);
        ent_pc
    }

    fn begin_fn_with_params(
        &self,
        ent_pc: usize,
        name: &str,
        param_tys: &[TypeId],
        _ret_ty: TypeId,
        abi: &AbiSig,
    ) -> (SsaBuilder, Vec<i64>, Option<i64>) {
        let mut b = SsaBuilder::new(ent_pc, abi.params.len(), false);
        b.set_name(String::from(name));
        b.set_param_widths(abi.widths);
        if !abi.extra_widths.is_empty() {
            b.set_extra_param_widths(abi.extra_widths.clone());
        }
        for (i, ap) in abi.params.iter().enumerate() {
            if ap.is_fp {
                b.mark_param_fp(i);
            }
        }
        if let Some(desc) = abi.ret_abi.agg_desc() {
            let idx = b.intern_agg_desc(desc.clone());
            b.set_ret_agg(idx);
        }
        if abi.ret_abi.is_indirect() {
            let slot = b.alloc_synthetic_local();
            b.set_indirect_result_slot(slot);
        }
        b.set_ret_is_fp(abi.ret_is_fp);
        if let Some(tag) = abi.ret_c5_tag {
            b.set_ret_type_tag(tag, self.target);
        }
        let _alloca = b.alloca_init(0);

        let mut param_slots: Vec<i64> = Vec::with_capacity(param_tys.len());
        for &pty in param_tys {
            if self.typed.types.is_aggregate(pty) {
                let sz = self.typed.types.size_of(pty).max(1) as i64;
                let al = self.typed.types.align_of(pty).max(1) as i64;
                param_slots.push(b.alloc_synthetic_struct(sz, al));
            } else {
                param_slots.push(b.alloc_synthetic_local());
            }
        }
        let shift = usize::from(abi.ret_abi.is_out_ptr());
        let ret_out_slot = if abi.ret_abi.is_out_ptr() {
            Some(b.alloc_synthetic_local())
        } else {
            None
        };
        let mut param_agg_indices: Vec<Option<u32>> = alloc::vec![None; abi.params.len()];
        let mut param_local_slots: Vec<i64> = alloc::vec![0; abi.params.len()];
        let mut arg_aggs_for_plan: Vec<Option<ArgAgg>> = alloc::vec![None; abi.params.len()];
        for (p_idx, &pslot) in param_slots.iter().enumerate() {
            let abi_idx = shift + p_idx;
            if let Some(desc) = &abi.param_agg_descs[abi_idx] {
                arg_aggs_for_plan[abi_idx] = Some(ArgAgg::new(desc, self.target.abi()));
                param_agg_indices[abi_idx] = Some(b.intern_agg_desc(desc.clone()));
                param_local_slots[abi_idx] = pslot;
            }
        }
        if param_agg_indices.iter().any(Option::is_some) {
            b.set_param_aggs(param_agg_indices.clone(), param_local_slots);
        }
        let plan = plan_param_regs_aggs(
            abi.params.len(),
            &abi.fp_mask,
            self.target.abi(),
            &arg_aggs_for_plan,
            abi.widths,
        );
        let mut incoming: Vec<Option<ValueId>> = Vec::with_capacity(abi.params.len());
        for (i, ap) in abi.params.iter().enumerate() {
            if param_agg_indices[i].is_some() {
                incoming.push(None);
                continue;
            }
            let val = if self.target.is_wasm() {
                let v = b.param_ref(i as u32, ap.load);
                if ap.is_f32 { b.mark_f32(v) } else { v }
            } else {
                match plan.placements.get(i) {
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
                }
            };
            incoming.push(Some(val));
        }
        if let Some(ro_slot) = ret_out_slot
            && let Some(val) = incoming[0]
        {
            b.store_local(ro_slot, val, self.ptr_store_kind());
        }
        for (p_idx, &pty) in param_tys.iter().enumerate() {
            let abi_idx = shift + p_idx;
            if param_agg_indices[abi_idx].is_some() {
                continue;
            }
            let val = incoming[abi_idx].expect("incoming param");
            let slot = param_slots[p_idx];
            if self.typed.types.is_aggregate(pty) {
                let dst = b.local_addr(slot);
                let sz = self.typed.types.size_of(pty) as i64;
                let al = self.typed.types.align_of(pty).max(1) as u32;
                if sz > 0 {
                    b.mcpy(dst, val, sz, al);
                }
            } else {
                b.store_local(slot, val, abi.params[abi_idx].store);
            }
        }
        (b, param_slots, ret_out_slot)
    }

    fn emit_entry_wrapper(&mut self) {
        if self.test_mode {
            self.emit_test_runner();
            return;
        }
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
        let ptr_w = self.ptr_size() as u32;
        let ptr_w_i64 = self.ptr_size() as i64;
        let ptr_lk = self.ptr_load_kind();
        let ptr_sk = self.ptr_store_kind();
        let nparams = if takes_c_args { 2 } else { 0 };
        let mut b = SsaBuilder::new(ent_pc, nparams, false);
        b.set_name(String::from("main"));
        let mut widths = ArgWidths::default();
        if takes_c_args {
            widths.set(0, 4);
            widths.set(1, ptr_w);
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
            if self.target.is_wasm() {
                let a0 = b.param_ref(0, LoadKind::I32);
                let a1 = b.param_ref(1, ptr_lk);
                (Some(a0), Some(a1))
            } else {
                let plan =
                    plan_param_regs_aggs(2, &FpMask::EMPTY, self.target.abi(), &[], widths);
                let a0 = match plan.placements.first() {
                    Some(ArgPlacement::IntReg(_)) => b.param_ref(0, LoadKind::I32),
                    _ => b.load_local(2, LoadKind::I32),
                };
                let a1 = match plan.placements.get(1) {
                    Some(ArgPlacement::IntReg(_)) => b.param_ref(1, ptr_lk),
                    _ => b.load_local(3, ptr_lk),
                };
                (Some(a0), Some(a1))
            }
        } else {
            (None, None)
        };

        // Runtime global initializers and `@init` constructors run via `Program::init_funcs`.
        // Call user's `main`.
        let user_pc = self.fn_ent_pcs[&user_main];
        let rc = match self.typed.entry_kind {
            EntryKind::IntNoArgs => {
                let r = b.call(
                    user_pc,
                    Vec::new(),
                    0,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                b.set_call_ret_type_tag(r, Some(Ty::Int as i64));
                r
            }
            EntryKind::VoidNoArgs => {
                let r = b.call(
                    user_pc,
                    Vec::new(),
                    0,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                b.set_call_ret_type_tag(r, Some(void_ty()));
                b.imm(0)
            }
            EntryKind::IntCArgs | EntryKind::VoidCArgs => {
                let args = alloc::vec![argc_val.unwrap(), argv_val.unwrap()];
                let r = b.call(user_pc, args, 2, false, FpMask::EMPTY, CallConv::Target);
                let mut widths = ArgWidths::default();
                widths.set(0, 4);
                widths.set(1, ptr_w);
                b.set_call_arg_widths(r, widths);
                let lw = if ptr_w <= 4 { 3 } else { 1 };
                b.set_call_low_word_args(r, lw);
                if self.typed.entry_kind == EntryKind::VoidCArgs {
                    b.set_call_ret_type_tag(r, Some(void_ty()));
                    b.imm(0)
                } else {
                    b.set_call_ret_type_tag(r, Some(Ty::Int as i64));
                    r
                }
            }
            EntryKind::IntSliceArgs | EntryKind::VoidSliceArgs => {
                let slice_sz = 2 * ptr_w_i64;
                let argc = argc_val.unwrap();
                let argv = argv_val.unwrap();
                let argc64 = b.extend(argc, LoadKind::I32);
                let bytes = b.binop_imm(BinOp::Mul, argc64, slice_sz);
                let arr_ptr = b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![bytes]);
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
                let argv_off = b.binop_imm(BinOp::Mul, iv2, ptr_w_i64);
                let p_cstr = b.binop(BinOp::Add, argv, argv_off);
                let cstr = b.load(p_cstr, ptr_lk);
                let slen = self.emit_named_c_call(
                    &mut b,
                    "strlen",
                    &[TypeId::CHAR_PTR],
                    TypeId::USZ,
                    false,
                    alloc::vec![cstr],
                    FpMask::EMPTY,
                    None,
                );
                let elem_off = b.binop_imm(BinOp::Mul, iv2, slice_sz);
                let elem_ptr = b.binop(BinOp::Add, arr_ptr, elem_off);
                b.store(elem_ptr, cstr, ptr_sk);
                let elem_len = b.binop_imm(BinOp::Add, elem_ptr, ptr_w_i64);
                b.store(elem_len, slen, ptr_sk);
                let next_i = b.binop_imm(BinOp::Add, iv2, 1);
                b.store_local(i_slot, next_i, StoreKind::I64);
                b.jmp(cond_bb);
                b.switch_to(done_bb);

                let slice_align = if self.target == Target::WindowsX64 {
                    16
                } else {
                    ptr_w_i64
                };
                let slice_slot = b.alloc_synthetic_struct(slice_sz, slice_align);
                let s_addr = b.local_addr(slice_slot);
                b.store(s_addr, arr_ptr, ptr_sk);
                let s_len = b.binop_imm(BinOp::Add, s_addr, ptr_w_i64);
                b.store(s_len, argc64, ptr_sk);
                let r = b.call(
                    user_pc,
                    alloc::vec![s_addr],
                    1,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let mut sw = ArgWidths::default();
                sw.set(0, ptr_w);
                b.set_call_arg_widths(r, sw);
                if let Some(desc) = self
                    .fn_abis
                    .get(&user_main)
                    .and_then(|a| a.param_agg_descs.first())
                    .and_then(|d| d.as_ref())
                {
                    let agg_idx = b.intern_agg_desc(desc.clone());
                    b.set_call_arg_aggs(r, alloc::vec![Some(agg_idx)]);
                }
                if self.typed.entry_kind == EntryKind::VoidSliceArgs {
                    b.set_call_ret_type_tag(r, Some(void_ty()));
                    b.imm(0)
                } else {
                    b.set_call_ret_type_tag(r, Some(Ty::Int as i64));
                    r
                }
            }
            EntryKind::None => b.imm(0),
        };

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

    fn emit_test_runner(&mut self) {
        let ptr_w = self.ptr_size() as u32;
        let ptr_lk = self.ptr_load_kind();
        let ptr_sk = self.ptr_store_kind();
        let ent_pc = self.alloc_ent_pc();
        self.entry_pc = ent_pc;
        let mut b = SsaBuilder::new(ent_pc, 0, false);
        b.set_name(String::from("main"));
        b.set_ret_type_tag(Ty::Int as i64, self.target);
        let _alloca = b.alloca_init(0);

        // If `std::core::runtime::test_context` is linked, point it to a `TestContext`
        // so `std::core::test` macros (`test::eq`, `test::@check`, `test::@setup`, etc.) work.
        let test_ctx = if let Some(tc_g) = self
            .typed
            .globals
            .iter()
            .find(|g| g.link_name == "__c3_std_core_runtime_test_context")
            && let Some(tc_ptr_off) = self
                .global_offsets
                .get(tc_g.id.0 as usize)
                .copied()
                .flatten()
        {
            let ctx_ty = self
                .typed
                .types
                .ptr_elem(tc_g.ty)
                .unwrap_or(TypeId::VOID_PTR);
            let ctx_sz = self.typed.types.size_of(ctx_ty).max(256) as usize;
            let ctx_al = self.typed.types.align_of(ctx_ty).max(8) as usize;
            let ctx_off = self.alloc_data(&alloc::vec![0u8; ctx_sz], ctx_al, false);
            let ctx_addr = b.imm_data(ctx_off);
            let tc_global_addr = b.imm_data(tc_ptr_off);
            b.store(tc_global_addr, ctx_addr, ptr_sk);
            let bt_off = self
                .typed
                .types
                .lookup_field(ctx_ty, "assert_print_backtrace")
                .map(|(o, _, _)| o as i64);
            let setup_off = self
                .typed
                .types
                .lookup_field(ctx_ty, "setup_fn")
                .map(|(o, _, _)| o as i64);
            let td_off = self
                .typed
                .types
                .lookup_field(ctx_ty, "teardown_fn")
                .map(|(o, _, _)| o as i64);
            Some((ctx_off, bt_off, setup_off, td_off))
        } else {
            None
        };

        // Run every `@test` function (`@init` / `@finalizer` / global inits run via `Program::init_funcs`).
        let passed_slot = b.alloc_synthetic_local();
        let failed_slot = b.alloc_synthetic_local();
        let z = b.imm(0);
        b.store_local(passed_slot, z, StoreKind::I64);
        b.store_local(failed_slot, z, StoreKind::I64);
        let tests: Vec<(FnId, String, TypeId)> = self
            .typed
            .fns
            .iter()
            .filter(|f| f.is_test && f.params.is_empty() && self.reachable.fns.contains(&f.id))
            .map(|f| (f.id, f.name.clone(), f.ret))
            .collect();

        for (fid, name, ret_ty) in tests {
            if let Some((ctx_off, bt_off, setup_off, td_off)) = test_ctx {
                let ctx_addr = b.imm_data(ctx_off);
                if let Some(off) = bt_off {
                    let faddr = b.binop_imm(BinOp::Add, ctx_addr, off);
                    let one = b.imm(1);
                    b.store(faddr, one, StoreKind::I8);
                }
                let zero = b.imm(0);
                if let Some(off) = setup_off {
                    let faddr = b.binop_imm(BinOp::Add, ctx_addr, off);
                    b.store(faddr, zero, ptr_sk);
                }
                if let Some(off) = td_off {
                    let faddr = b.binop_imm(BinOp::Add, ctx_addr, off);
                    b.store(faddr, zero, ptr_sk);
                }
            }
            let pc = self.fn_ent_pcs[&fid];
            let ret_abi = c3_return_abi(&self.typed.types, self.target, ret_ty);
            let fault_val = if self.typed.types.is_optional(ret_ty) {
                if self.typed.types.is_aggregate(ret_ty) {
                    let sz = self.typed.types.size_of(ret_ty).max(1) as i64;
                    let al = self.typed.types.align_of(ret_ty).max(1) as i64;
                    let rslot = b.alloc_synthetic_struct(sz, al);
                    let raddr = b.local_addr(rslot);
                    if ret_abi.is_out_ptr() {
                        let c = b.call(
                            pc,
                            alloc::vec![raddr],
                            1,
                            false,
                            FpMask::EMPTY,
                            CallConv::Target,
                        );
                        let mut ow = ArgWidths::default();
                        ow.set(0, ptr_w);
                        b.set_call_arg_widths(c, ow);
                        b.set_call_ret_type_tag(c, Some(void_ty()));
                        b.set_call_out_slot(c, rslot);
                    } else if let Some(desc) = ret_abi.agg_desc() {
                        let ridx = b.intern_agg_desc(desc.clone());
                        let c = b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
                        b.set_call_ret_agg(c, ridx, rslot);
                    }
                    let foff = self.typed.types.optional_fault_offset(ret_ty) as i64;
                    let faddr = b.binop_imm(BinOp::Add, raddr, foff);
                    Some(b.load(faddr, ptr_lk))
                } else {
                    let c = b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
                    if let Some(tag) = c5_type_tag(&self.typed.types, ret_ty) {
                        b.set_call_ret_type_tag(c, Some(tag));
                    }
                    Some(c)
                }
            } else if ret_abi.is_out_ptr() {
                let sz = self.typed.types.size_of(ret_ty).max(1) as i64;
                let al = self.typed.types.align_of(ret_ty).max(1) as i64;
                let rslot = b.alloc_synthetic_struct(sz, al);
                let raddr = b.local_addr(rslot);
                let c = b.call(
                    pc,
                    alloc::vec![raddr],
                    1,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let mut ow = ArgWidths::default();
                ow.set(0, ptr_w);
                b.set_call_arg_widths(c, ow);
                b.set_call_ret_type_tag(c, Some(void_ty()));
                b.set_call_out_slot(c, rslot);
                None
            } else if let Some(desc) = ret_abi.agg_desc() {
                let rslot = b.alloc_synthetic_struct(
                    i64::from(desc.size.max(1)),
                    i64::from(desc.align.max(1)),
                );
                let ridx = b.intern_agg_desc(desc.clone());
                let c = b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
                b.set_call_ret_agg(c, ridx, rslot);
                None
            } else {
                let ret_is_fp = self
                    .typed
                    .types
                    .float_bits(ret_ty)
                    .is_some_and(|bits| bits >= 32);
                let c = b.call(
                    pc,
                    Vec::new(),
                    0,
                    ret_is_fp,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let tag = if ret_ty == TypeId::VOID {
                    Some(void_ty())
                } else {
                    c5_type_tag(&self.typed.types, ret_ty)
                };
                if let Some(t) = tag {
                    b.set_call_ret_type_tag(c, Some(t));
                }
                None
            };

            if let Some((ctx_off, _, _, Some(td_off))) = test_ctx {
                let ctx_addr = b.imm_data(ctx_off);
                let faddr = b.binop_imm(BinOp::Add, ctx_addr, td_off);
                let td_fn = b.load(faddr, ptr_lk);
                let run_td_bb = b.new_block();
                let after_td_bb = b.new_block();
                b.branch_nonzero(td_fn, run_td_bb, after_td_bb);
                b.switch_to(run_td_bb);
                let td_call = b.call_indirect(
                    td_fn,
                    Vec::new(),
                    false,
                    0,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                b.set_call_ret_type_tag(td_call, Some(void_ty()));
                b.jmp(after_td_bb);
                b.switch_to(after_td_bb);
            }

            let pass_msg = format!("PASS {name}\n");
            let pass_off = self.intern_bytes(pass_msg.as_bytes(), true);
            if let Some(fv) = fault_val {
                let fail_msg = format!("FAIL {name}\n");
                let fail_off = self.intern_bytes(fail_msg.as_bytes(), true);
                let ok_bb = b.new_block();
                let fail_bb = b.new_block();
                let next_bb = b.new_block();
                b.branch_nonzero(fv, fail_bb, ok_bb);

                b.switch_to(ok_bb);
                let p = b.load_local(passed_slot, LoadKind::I64);
                let p1 = b.binop_imm(BinOp::Add, p, 1);
                b.store_local(passed_slot, p1, StoreKind::I64);
                let pstr = b.imm_data(pass_off);
                let _ = self.emit_named_c_call(
                    &mut b,
                    "printf",
                    &[TypeId::CHAR_PTR],
                    TypeId::INT,
                    true,
                    alloc::vec![pstr],
                    FpMask::EMPTY,
                    None,
                );
                b.jmp(next_bb);

                b.switch_to(fail_bb);
                let fl = b.load_local(failed_slot, LoadKind::I64);
                let fl1 = b.binop_imm(BinOp::Add, fl, 1);
                b.store_local(failed_slot, fl1, StoreKind::I64);
                let fstr = b.imm_data(fail_off);
                let _ = self.emit_named_c_call(
                    &mut b,
                    "printf",
                    &[TypeId::CHAR_PTR],
                    TypeId::INT,
                    true,
                    alloc::vec![fstr],
                    FpMask::EMPTY,
                    None,
                );
                b.jmp(next_bb);

                b.switch_to(next_bb);
            } else {
                let p = b.load_local(passed_slot, LoadKind::I64);
                let p1 = b.binop_imm(BinOp::Add, p, 1);
                b.store_local(passed_slot, p1, StoreKind::I64);
                let pstr = b.imm_data(pass_off);
                let _ = self.emit_named_c_call(
                    &mut b,
                    "printf",
                    &[TypeId::CHAR_PTR],
                    TypeId::INT,
                    true,
                    alloc::vec![pstr],
                    FpMask::EMPTY,
                    None,
                );
            }
        }

        let summary_off = self.intern_bytes(b"c3 test: %lld passed, %lld failed\n", true);
        let sfmt = b.imm_data(summary_off);
        let p_tot = b.load_local(passed_slot, LoadKind::I64);
        let f_tot = b.load_local(failed_slot, LoadKind::I64);
        let mut sw = ArgWidths::default();
        sw.set(0, ptr_w);
        sw.set(1, 8);
        sw.set(2, 8);
        let _ = self.emit_named_c_call(
            &mut b,
            "printf",
            &[TypeId::CHAR_PTR],
            TypeId::INT,
            true,
            alloc::vec![sfmt, p_tot, f_tot],
            FpMask::EMPTY,
            Some(sw),
        );

        let f_final = b.load_local(failed_slot, LoadKind::I64);
        let rc = b.binop_imm(BinOp::Ne, f_final, 0);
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

    /// The libraries the emitted functions and globals name by `@link`.
    fn default_libs(&self) -> Vec<String> {
        let r = &self.reachable;
        let fns = (self.typed.fn_links.iter())
            .filter(|(id, _)| r.fns.contains(id) || r.extern_fns.contains(id));
        let globals = (self.typed.global_links.iter()).filter(|(id, _)| r.globals.contains(id));
        let mut out: Vec<String> = Vec::new();
        for name in fns.map(|(_, l)| l).chain(globals.map(|(_, l)| l)).flatten() {
            if !out.contains(name) {
                out.push(name.clone());
            }
        }
        out
    }

    fn finish(self) -> Program {
        let default_libs = self.default_libs();
        // A binding's flat index is its position across the DylibSpecs, so
        // each run of bindings into one library is a spec of its own.
        let mut dylibs: Vec<DylibSpec> = Vec::new();
        for (library, binding) in self.bindings {
            let (name, path) = library.name_and_path(self.target);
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
            alloc::vec![String::from("<c3>")]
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
            tls_data: self.tls_data,
            tls_init_size: self.tls_init_size,
            tls_zero_fill_len: 0,
            tls_align: self.tls_align,
            data_relocs: self.data_relocs,
            extern_data_relocs: Vec::new(),
            code_relocs: Vec::new(),
            sys_trampolines: Vec::new(),
            bind_trampoline_slots: false,
            weak_refs_by_name: false,
            interposable_refs: false,
            no_plt_calls: false,
            fp_contract_fast: false,
            tls_data_relocs: self.tls_data_relocs,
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
            structs: self.dwarf.structs,
            typedefs: self.dwarf.typedefs,
            prototypes: Vec::new(),
            enums: self.dwarf.enums,
            entry_name,
            entry_pragma: None,
            default_libs,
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
            init_funcs: self.init_funcs,
            function_aliases: Vec::new(),
        }
    }
}

pub(crate) fn compute_abi_sig(
    types: &TypeTable,
    target: Target,
    param_tys: &[TypeId],
    ret_ty: TypeId,
) -> AbiSig {
    let ptr_w = target.ptr_width_bytes() as u32;
    let ptr_lk = if target.is_ilp32() {
        LoadKind::U32
    } else {
        LoadKind::I64
    };
    let ptr_sk = if target.is_ilp32() {
        StoreKind::I32
    } else {
        StoreKind::I64
    };
    let mut params = Vec::new();
    let mut param_agg_descs = Vec::new();
    let mut fp_mask = FpMask::EMPTY;
    let mut widths = ArgWidths::default();
    let mut extra_widths = Vec::new();

    let mut push = |is_fp: bool,
                    is_f32: bool,
                    load: LoadKind,
                    store: StoreKind,
                    bytes: u32,
                    agg_desc: Option<AggDesc>| {
        let idx = params.len();
        if is_fp {
            fp_mask.set(idx);
        }
        if idx < 64 {
            widths.set(idx, bytes);
        } else {
            extra_widths.push(bytes as u8);
        }
        params.push(AbiParam {
            is_fp,
            is_f32,
            load,
            store,
        });
        param_agg_descs.push(agg_desc);
    };

    let ret_abi = c3_return_abi(types, target, ret_ty);
    if ret_abi.is_out_ptr() {
        push(false, false, ptr_lk, ptr_sk, ptr_w, None);
    }
    for &pty in param_tys {
        if types.is_aggregate(pty) {
            let desc = c3_param_agg_desc(types, target, pty);
            push(false, false, ptr_lk, ptr_sk, ptr_w, desc);
        } else if let Some(fb) = types.float_bits(pty)
            && fb >= 32
        {
            let is_f32 = fb == 32;
            let load = if is_f32 { LoadKind::F32 } else { LoadKind::F64 };
            let store = if is_f32 {
                StoreKind::F32
            } else {
                StoreKind::F64
            };
            push(true, is_f32, load, store, u32::from(fb / 8), None);
        } else {
            let lk = load_kind_for(types, pty);
            let sk = store_kind_for(types, pty);
            push(false, false, lk, sk, lk.bytes() as u32, None);
        }
    }

    let (ret_is_fp, ret_c5_tag) = if ret_ty == TypeId::VOID || ret_abi.is_out_ptr() {
        (false, Some(void_ty()))
    } else if !matches!(ret_abi, C3ReturnAbi::Scalar) {
        (false, None)
    } else if let Some(fb) = types.float_bits(ret_ty)
        && fb >= 32
    {
        if fb == 32 {
            (true, Some(Ty::Float as i64))
        } else {
            (true, Some(Ty::Double as i64))
        }
    } else {
        (false, c5_type_tag(types, ret_ty))
    };

    AbiSig {
        params,
        param_agg_descs,
        fp_mask,
        widths,
        extra_widths,
        ret_abi,
        ret_is_fp,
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
        TypeKind::Float { bits: 16, .. } => LoadKind::U16,
        TypeKind::Float { bits: 32, .. } => LoadKind::F32,
        TypeKind::Float { bits: 64, .. } => LoadKind::F64,
        TypeKind::Ptr(_) | TypeKind::FnPtr { .. } | TypeKind::Fault | TypeKind::Typeid => {
            if types.target.is_ilp32() {
                LoadKind::U32
            } else {
                LoadKind::I64
            }
        }
        _ => LoadKind::I64,
    }
}

pub(crate) fn store_kind_for(types: &TypeTable, ty: TypeId) -> StoreKind {
    let ut = types.underlying_repr(ty);
    match types.get(ut).kind {
        TypeKind::Bool | TypeKind::Int { bits: 8, .. } => StoreKind::I8,
        TypeKind::Int { bits: 16, .. } | TypeKind::Float { bits: 16, .. } => StoreKind::I16,
        TypeKind::Int { bits: 32, .. } => StoreKind::I32,
        TypeKind::Float { bits: 32, .. } => StoreKind::F32,
        TypeKind::Float { bits: 64, .. } => StoreKind::F64,
        TypeKind::Ptr(_) | TypeKind::FnPtr { .. } | TypeKind::Fault | TypeKind::Typeid => {
            if types.target.is_ilp32() {
                StoreKind::I32
            } else {
                StoreKind::I64
            }
        }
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
        TypeKind::Float { bits: 16, .. } => Some((Ty::Short as i64) | UNSIGNED_BIT),
        TypeKind::Float { bits: 32, .. } => Some(Ty::Float as i64),
        TypeKind::Float { bits: 64, .. } => Some(Ty::Double as i64),
        TypeKind::Ptr(_) | TypeKind::FnPtr { .. } => Some((Ty::Char as i64) + (Ty::Ptr as i64)),
        TypeKind::Fault | TypeKind::Typeid => {
            if types.target.is_ilp32() {
                Some((Ty::Int as i64) | UNSIGNED_BIT)
            } else {
                Some((Ty::LongLong as i64) | UNSIGNED_BIT)
            }
        }
        _ => None,
    }
}

pub(crate) fn is_known_libc_fn(target: Target, name: &str) -> bool {
    if target.libc_defines(name) {
        return false;
    }
    // The GNU C library exports no `atexit`: libc_nonshared.a defines it over
    // `__cxa_atexit`, and so does the runtime badc links, as for C.
    if name == "atexit" && matches!(target, Target::LinuxX64 | Target::LinuxAarch64) {
        return false;
    }
    let is_c_std = matches!(
        name,
        "printf"
            | "fprintf"
            | "snprintf"
            | "sprintf"
            | "vprintf"
            | "vfprintf"
            | "vsnprintf"
            | "sscanf"
            | "fscanf"
            | "scanf"
            | "puts"
            | "putchar"
            | "getchar"
            | "fgetc"
            | "fputc"
            | "fgets"
            | "fputs"
            | "ungetc"
            | "fflush"
            | "fopen"
            | "freopen"
            | "fclose"
            | "fread"
            | "fwrite"
            | "fseek"
            | "ftell"
            | "rewind"
            | "feof"
            | "ferror"
            | "clearerr"
            | "remove"
            | "rename"
            | "tmpfile"
            | "perror"
            | "setvbuf"
            | "malloc"
            | "calloc"
            | "realloc"
            | "free"
            | "exit"
            | "_exit"
            | "abort"
            | "atexit"
            | "system"
            | "getenv"
            | "memcpy"
            | "memmove"
            | "memset"
            | "memcmp"
            | "memchr"
            | "strlen"
            | "strnlen"
            | "strcmp"
            | "strncmp"
            | "strcpy"
            | "strncpy"
            | "strcat"
            | "strncat"
            | "strchr"
            | "strrchr"
            | "strstr"
            | "strspn"
            | "strcspn"
            | "strpbrk"
            | "strtok"
            | "strdup"
            | "strerror"
            | "atoi"
            | "atol"
            | "atoll"
            | "atof"
            | "strtol"
            | "strtoul"
            | "strtoll"
            | "strtoull"
            | "strtod"
            | "strtof"
            | "qsort"
            | "bsearch"
            | "abs"
            | "labs"
            | "llabs"
            | "div"
            | "ldiv"
            | "lldiv"
            | "imaxdiv"
            | "rand"
            | "srand"
            | "time"
            | "clock"
            | "difftime"
            | "mktime"
            | "gmtime"
            | "localtime"
            | "strftime"
            | "isalpha"
            | "isdigit"
            | "isalnum"
            | "isspace"
            | "isupper"
            | "islower"
            | "isxdigit"
            | "isprint"
            | "ispunct"
            | "iscntrl"
            | "toupper"
            | "tolower"
            | "signal"
            | "raise"
            | "setlocale"
    );
    if is_c_std {
        return true;
    }
    // POSIX / Unix system functions live in `libSystem` (macOS) and `libc.so.6` (Linux).
    if !matches!(target, Target::WindowsX64 | Target::WindowsAarch64) {
        return matches!(
            name,
            "open"
                | "close"
                | "read"
                | "write"
                | "pread"
                | "pwrite"
                | "lseek"
                | "fsync"
                | "ftruncate"
                | "truncate"
                | "stat"
                | "fstat"
                | "lstat"
                | "access"
                | "chmod"
                | "mkdir"
                | "rmdir"
                | "unlink"
                | "getcwd"
                | "chdir"
                | "isatty"
                | "dup"
                | "dup2"
                | "pipe"
                | "fork"
                | "execv"
                | "execvp"
                | "waitpid"
                | "kill"
                | "getpid"
                | "getppid"
                | "getuid"
                | "geteuid"
                | "sleep"
                | "usleep"
                | "nanosleep"
                | "clock_gettime"
                | "gettimeofday"
                | "mmap"
                | "munmap"
                | "mprotect"
                | "sysconf"
                | "dlopen"
                | "dlsym"
                | "dlclose"
                | "dlerror"
                | "socket"
                | "bind"
                | "listen"
                | "accept"
                | "connect"
                | "send"
                | "recv"
                | "sendto"
                | "recvfrom"
                | "setsockopt"
                | "getsockopt"
                | "shutdown"
                | "poll"
                | "select"
                | "fcntl"
                | "ioctl"
                | "setenv"
                | "unsetenv"
                | "posix_memalign"
                | "aligned_alloc"
                | "pthread_create"
                | "pthread_join"
                | "pthread_detach"
                | "pthread_self"
                | "pthread_mutex_init"
                | "pthread_mutex_destroy"
                | "pthread_mutex_lock"
                | "pthread_mutex_trylock"
                | "pthread_mutex_unlock"
                | "pthread_cond_init"
                | "pthread_cond_destroy"
                | "pthread_cond_wait"
                | "pthread_cond_signal"
                | "pthread_cond_broadcast"
                | "opendir"
                | "readdir"
                | "closedir"
                | "realpath"
                | "fileno"
                | "fdopen"
                | "stat64"
                | "fstat64"
                | "lstat64"
                | "timegm"
                | "gmtime_r"
                | "localtime_r"
                | "tzset"
                | "arc4random"
                | "arc4random_buf"
                | "getentropy"
                | "__error"
                | "__errno_location"
                | "posix_spawn"
                | "posix_spawnp"
                | "posix_spawn_file_actions_init"
                | "posix_spawn_file_actions_destroy"
                | "posix_spawn_file_actions_addclose"
                | "posix_spawn_file_actions_adddup2"
                | "posix_spawn_file_actions_addopen"
                | "posix_spawnattr_init"
                | "posix_spawnattr_destroy"
                | "posix_spawnattr_setflags"
                | "sched_yield"
                | "getaddrinfo"
                | "freeaddrinfo"
                | "gai_strerror"
                | "getnameinfo"
                | "getsockname"
                | "getpeername"
                | "inet_ntop"
                | "inet_pton"
                | "htons"
                | "htonl"
                | "ntohs"
                | "ntohl"
                | "backtrace"
                | "backtrace_symbols"
                | "backtrace_symbols_fd"
                | "sysctl"
                | "sysctlbyname"
                | "_dyld_image_count"
                | "_dyld_get_image_name"
                | "_dyld_get_image_header"
                | "_dyld_get_image_vmaddr_slide"
                | "getsegbyname"
                | "getsectiondata"
                | "pthread_attr_init"
                | "pthread_attr_destroy"
                | "pthread_attr_setstacksize"
                | "pthread_attr_setdetachstate"
                | "pthread_mutexattr_init"
                | "pthread_mutexattr_destroy"
                | "pthread_mutexattr_settype"
                | "pthread_condattr_init"
                | "pthread_condattr_destroy"
                | "pthread_cond_timedwait"
                | "pthread_equal"
                | "pthread_exit"
                | "pthread_once"
                | "pthread_key_create"
                | "pthread_key_delete"
                | "pthread_getspecific"
                | "pthread_setspecific"
                | "pthread_rwlock_init"
                | "pthread_rwlock_destroy"
                | "pthread_rwlock_rdlock"
                | "pthread_rwlock_tryrdlock"
                | "pthread_rwlock_wrlock"
                | "pthread_rwlock_trywrlock"
                | "pthread_rwlock_unlock"
                | "sem_open"
                | "sem_close"
                | "sem_unlink"
                | "sem_wait"
                | "sem_trywait"
                | "sem_post"
                | "mach_absolute_time"
                | "mach_timebase_info"
                | "kevent"
                | "kqueue"
                | "sigaction"
                | "sigemptyset"
                | "sigaddset"
                | "sigprocmask"
                | "popen"
                | "pclose"
                | "symlink"
                | "readlink"
                | "mkstemp"
                | "mkdtemp"
                | "strndup"
                | "strcasecmp"
                | "strncasecmp"
                | "tcgetattr"
                | "tcsetattr"
                | "cfmakeraw"
                | "uname"
                | "gethostname"
                | "fseeko"
                | "ftello"
                | "getline"
                | "getdelim"
                | "flock"
                | "fchmod"
                | "chown"
                | "fchown"
                | "umask"
                | "utime"
                | "utimes"
                | "futimens"
                | "utimensat"
                | "openat"
                | "unlinkat"
                | "renameat"
                | "mkdirat"
                | "fstatat"
                | "statvfs"
                | "fstatvfs"
                | "getrlimit"
                | "setrlimit"
                | "getrusage"
                | "getpagesize"
                | "madvise"
                | "msync"
                | "shm_open"
                | "shm_unlink"
                | "killpg"
                | "getpgid"
                | "setpgid"
                | "setsid"
                | "getgid"
                | "getegid"
                | "getpwuid"
                | "getpwuid_r"
                | "getpwnam"
                | "getpwnam_r"
                | "dladdr"
                | "_NSGetExecutablePath"
                | "proc_pidpath"
        );
    }
    target.names_std_stream(name)
}

/// The library a C library function binds to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CLibrary {
    /// The C library: libSystem, libc.so.6, msvcrt.dll.
    C,
    /// The math library the bundled `<math.h>` binds beside it: libm.so.6
    /// on Linux, ucrtbase.dll on Windows for what msvcrt.dll does not
    /// export.
    Math,
}

impl CLibrary {
    pub(crate) fn name_and_path(self, target: Target) -> (&'static str, &'static str) {
        match (self, target) {
            (_, Target::MacOSAarch64) => ("libc", "/usr/lib/libSystem.B.dylib"),
            (CLibrary::C, Target::LinuxX64 | Target::LinuxAarch64) => ("libc", "libc.so.6"),
            (CLibrary::Math, Target::LinuxX64 | Target::LinuxAarch64) => ("libm", "libm.so.6"),
            (CLibrary::C, Target::WindowsX64 | Target::WindowsAarch64) => ("libc", "msvcrt.dll"),
            (CLibrary::Math, Target::WindowsX64 | Target::WindowsAarch64) => {
                ("ucrtbase", "ucrtbase.dll")
            }
            (_, Target::Wasm32 | Target::Wasm64) => ("env", "env"),
            (_, Target::Wasm32Wasi | Target::Wasm64Wasi) => {
                ("wasi_snapshot_preview1", "wasi_snapshot_preview1")
            }
        }
    }
}

/// The library and the exported symbol of C library function `name` on
/// `target`, as the bundled headers bind it. msvcrt.dll exports the C89
/// math functions; the C99 ones are the Universal CRT's (ucrtbase.dll),
/// which also takes `pow` and `frexp` for their IEEE 754 edge cases, and
/// `hypot`, `hypotf` and `nextafter` are exported under their legacy
/// underscored names.
pub(crate) fn c_library_binding(target: Target, name: &str) -> (CLibrary, &str) {
    if !is_known_libm_fn(name) {
        return (CLibrary::C, name);
    }
    match target {
        Target::MacOSAarch64
        | Target::Wasm32
        | Target::Wasm32Wasi
        | Target::Wasm64
        | Target::Wasm64Wasi => (CLibrary::C, name),
        Target::LinuxX64 | Target::LinuxAarch64 => (CLibrary::Math, name),
        Target::WindowsX64 | Target::WindowsAarch64 => match name {
            "hypot" => (CLibrary::C, "_hypot"),
            "nextafter" => (CLibrary::C, "_nextafter"),
            "hypotf" => (CLibrary::Math, "_hypotf"),
            "acos" | "asin" | "atan" | "atan2" | "ceil" | "cos" | "cosh" | "exp" | "fabs"
            | "floor" | "fmod" | "ldexp" | "log" | "log10" | "modf" | "sin" | "sinh" | "sqrt"
            | "tan" | "tanh" => (CLibrary::C, name),
            _ => (CLibrary::Math, name),
        },
    }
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
            | "asinh"
            | "acosh"
            | "atanh"
            | "exp"
            | "exp2"
            | "expm1"
            | "log"
            | "log2"
            | "log10"
            | "log1p"
            | "pow"
            | "sqrt"
            | "cbrt"
            | "fabs"
            | "floor"
            | "ceil"
            | "round"
            | "trunc"
            | "fmod"
            | "remainder"
            | "remquo"
            | "hypot"
            | "erf"
            | "erfc"
            | "tgamma"
            | "lgamma"
            | "scalbn"
            | "ldexp"
            | "frexp"
            | "modf"
            | "nextafter"
            | "fdim"
            | "fmax"
            | "fmin"
            | "ilogb"
            | "logb"
            | "lrint"
            | "llrint"
            | "lround"
            | "llround"
            | "sincos"
            | "__sincos"
            | "sinf"
            | "cosf"
            | "tanf"
            | "expf"
            | "expm1f"
            | "logf"
            | "log2f"
            | "log1pf"
            | "powf"
            | "sqrtf"
            | "fabsf"
            | "floorf"
            | "ceilf"
            | "roundf"
            | "truncf"
            | "fmodf"
            | "remainderf"
            | "remquof"
            | "asinf"
            | "acosf"
            | "atanf"
            | "atan2f"
            | "sinhf"
            | "coshf"
            | "tanhf"
            | "asinhf"
            | "acoshf"
            | "atanhf"
            | "exp2f"
            | "log10f"
            | "cbrtf"
            | "hypotf"
            | "erff"
            | "erfcf"
            | "tgammaf"
            | "lgammaf"
            | "scalbnf"
            | "ldexpf"
            | "frexpf"
            | "modff"
            | "nextafterf"
            | "fdimf"
            | "fmaxf"
            | "fminf"
            | "ilogbf"
            | "logbf"
            | "lrintf"
            | "llrintf"
            | "lroundf"
            | "llroundf"
            | "sincosf"
            | "__sincosf"
            | "rint"
            | "rintf"
            | "nearbyint"
            | "nearbyintf"
            | "roundeven"
            | "roundevenf"
            | "copysign"
            | "copysignf"
            | "fma"
            | "fmaf"
            | "fegetround"
            | "fesetround"
    )
}
