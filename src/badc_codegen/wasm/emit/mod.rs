//! WebAssembly SSA emission context and module-level state.

pub(super) mod arith;
pub(super) mod call;
pub(super) mod function;
pub(super) mod inst;
pub(super) mod intrinsic;
pub(super) mod mem;
pub(super) mod simd;

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::abi::{FuncAbi, WasmFuncType};
use super::debug::WasmLineRow;
use super::encode::{BlockType, MemArg, ValType, WasmEncoder, op, simd_op};
use super::locals::LocalLayout;
use super::reloc::{WasmReloc, WasmSym, reloc_type, sym_flag, sym_kind};
use super::{GLOBAL_STACK_POINTER, GLOBAL_TLS_BASE, WasmImport};
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::init_table::InitTable;
use crate::badc_codegen::ir::{BlockId, FunctionSsa, Inst, ValueId};
use crate::badc_codegen::program::{CodeReloc, Program};
use crate::badc_codegen::target::Target;

/// One `setjmp` call site inside a function lowered under `-fwasm-exceptions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SetjmpSite {
    /// 1-based site identifier stored in `jmp_buf` offset 8.
    pub site_id: u32,
    /// SSA `ValueId` of the `setjmp` / `_setjmp` / `sigsetjmp` call instruction.
    pub call_val: ValueId,
    /// Synthetic continuation block immediately following `call_val`.
    pub resume_block: BlockId,
}

/// Non-local jump builtin family lowered via WebAssembly Exception Handling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SjLjKind {
    Setjmp,
    Longjmp,
}

/// Classify an external symbol link name as `setjmp` or `longjmp` family.
pub(crate) fn classify_sjlj_name(name: &str) -> Option<SjLjKind> {
    match name {
        "setjmp" | "_setjmp" | "sigsetjmp" | "__sigsetjmp" => Some(SjLjKind::Setjmp),
        "longjmp" | "_longjmp" | "siglongjmp" => Some(SjLjKind::Longjmp),
        _ => None,
    }
}

/// Relocatable `.o` (`linking` v2) state populated when `ModuleCtx::relocatable` is true.
#[derive(Default)]
pub(crate) struct RelocState {
    pub syms: Vec<WasmSym>,
    /// Wasm function index -> `WASM_SYMBOL_TABLE` index.
    pub fn_sym_by_wasm_idx: BTreeMap<u32, u32>,
    /// Non-local function/alias link name -> `WASM_SYMBOL_TABLE` index.
    pub fn_sym_by_name: BTreeMap<String, u32>,
    /// Data symbol link name -> `WASM_SYMBOL_TABLE` index.
    pub data_sym_by_name: BTreeMap<String, u32>,
    /// Sorted (image offset, local base symbol) for each data and BSS object.
    pub data_objects: Vec<(u32, u32)>,
    pub sym_tdata_base: Option<u32>,
    pub sym_tbss_base: Option<u32>,
    pub tls_init_len: u32,
    /// Linker-supplied `env.__stack_pointer` global symbol index & Wasm global index.
    pub sym_stack_pointer: Option<(u32, u32)>,
    /// Linker-supplied `env.__tls_base` global symbol index & Wasm global index.
    pub sym_tls_base: Option<(u32, u32)>,
    /// Linker-supplied `env.__indirect_function_table` table symbol index.
    pub sym_indirect_table: Option<u32>,
    /// Weakly-defined `__c_longjmp` event/tag symbol index.
    pub sym_longjmp_tag: Option<u32>,
    /// Ordered global imports for relocatable `.o` `(name, val_type, mutable)`.
    pub global_imports: Vec<(String, ValType, bool)>,
    pub uses_stack_pointer: bool,
    pub uses_tls_base: bool,
    pub uses_indirect_table: bool,
    pub uses_longjmp_tag: bool,
    /// Data slots holding a function's table index plus an offset:
    /// `(slot data symbol, slot offset from it, offset to add)`.
    pub table_addends: Vec<(u32, i32, i64)>,
}

impl RelocState {
    pub(crate) fn ensure_stack_pointer_sym(&mut self, ptr_ty: ValType) -> (u32, u32) {
        self.uses_stack_pointer = true;
        if let Some(pair) = self.sym_stack_pointer {
            return pair;
        }
        let gidx = self.global_imports.len() as u32;
        self.global_imports
            .push((String::from("__stack_pointer"), ptr_ty, true));
        let id = self.syms.len() as u32;
        self.syms.push(WasmSym {
            kind: sym_kind::GLOBAL,
            flags: sym_flag::UNDEFINED,
            name: String::from("__stack_pointer"),
            elem_index: gidx,
            data_seg: 0,
            data_off: 0,
            data_size: 0,
        });
        self.sym_stack_pointer = Some((id, gidx));
        (id, gidx)
    }

    pub(crate) fn ensure_tls_base_sym(&mut self, ptr_ty: ValType) -> (u32, u32) {
        self.uses_tls_base = true;
        if let Some(pair) = self.sym_tls_base {
            return pair;
        }
        let gidx = self.global_imports.len() as u32;
        self.global_imports
            .push((String::from("__tls_base"), ptr_ty, true));
        let id = self.syms.len() as u32;
        self.syms.push(WasmSym {
            kind: sym_kind::GLOBAL,
            flags: sym_flag::UNDEFINED,
            name: String::from("__tls_base"),
            elem_index: gidx,
            data_seg: 0,
            data_off: 0,
            data_size: 0,
        });
        self.sym_tls_base = Some((id, gidx));
        (id, gidx)
    }

    pub(crate) fn ensure_longjmp_tag_sym(&mut self) -> u32 {
        self.uses_longjmp_tag = true;
        if let Some(id) = self.sym_longjmp_tag {
            return id;
        }
        let id = self.syms.len() as u32;
        self.syms.push(WasmSym {
            kind: sym_kind::TAG,
            flags: sym_flag::BINDING_WEAK,
            name: String::from("__c_longjmp"),
            elem_index: 0,
            data_seg: 0,
            data_off: 0,
            data_size: 0,
        });
        self.sym_longjmp_tag = Some(id);
        id
    }

    pub(crate) fn ensure_indirect_table_sym(&mut self) -> u32 {
        self.uses_indirect_table = true;
        if let Some(id) = self.sym_indirect_table {
            return id;
        }
        let id = self.syms.len() as u32;
        self.syms.push(WasmSym {
            kind: sym_kind::TABLE,
            flags: sym_flag::UNDEFINED,
            name: String::from("__indirect_function_table"),
            elem_index: 0,
            data_seg: 0,
            data_off: 0,
            data_size: 0,
        });
        self.sym_indirect_table = Some(id);
        id
    }

    pub(crate) fn ensure_undef_data_sym(&mut self, name: &str, is_weak: bool, is_tls: bool) -> u32 {
        if let Some(&id) = self.data_sym_by_name.get(name) {
            return id;
        }
        let mut flags = sym_flag::UNDEFINED;
        if is_weak {
            flags |= sym_flag::BINDING_WEAK;
        }
        if is_tls {
            flags |= sym_flag::TLS;
        }
        let id = self.syms.len() as u32;
        self.syms.push(WasmSym {
            kind: sym_kind::DATA,
            flags,
            name: String::from(name),
            elem_index: 0,
            data_seg: 0,
            data_off: 0,
            data_size: 0,
        });
        self.data_sym_by_name.insert(String::from(name), id);
        id
    }

    pub(crate) fn local_data_target(&self, off: u32, is_tls: bool) -> Option<(u32, i32)> {
        self.local_data_target_anchored(off, i64::from(off), is_tls)
    }

    pub(super) fn data_object(&self, anchor: u32) -> Option<(u32, u32)> {
        let i = self
            .data_objects
            .partition_point(|&(base, _)| base <= anchor);
        Some(self.data_objects[i.checked_sub(1)?])
    }

    pub(crate) fn local_data_target_anchored(
        &self,
        anchor: u32,
        off: i64,
        is_tls: bool,
    ) -> Option<(u32, i32)> {
        if is_tls {
            if anchor < self.tls_init_len || self.sym_tbss_base.is_none() {
                self.sym_tdata_base.map(|s| (s, off as i32))
            } else {
                self.sym_tbss_base
                    .map(|s| (s, (off - i64::from(self.tls_init_len)) as i32))
            }
        } else {
            let (base, symbol) = self.data_object(anchor)?;
            Some((symbol, (off - i64::from(base)) as i32))
        }
    }
}

/// Shared module state threaded across every lowered function in a build.
pub(crate) struct ModuleCtx<'a> {
    pub target: Target,
    /// Enable `-mtail-call` (`return_call` / `return_call_indirect`).
    pub wasm_tail_call: bool,
    /// Enable `-fwasm-exceptions` (`setjmp` / `longjmp` via `try_table` / `throw`).
    pub wasm_exceptions: bool,
    /// Enable `-matomics` (`0xFE` atomic ops, shared memory, `$__tls_base`).
    pub wasm_atomics: bool,
    /// True when lowering a relocatable `.o` (`linking` v2) instead of a standalone `.wasm`.
    pub relocatable: bool,
    pub reloc: RelocState,
    /// Active unit index (`0` = user program, `1..` = pulled compiler-rt units).
    pub unit_idx: usize,
    pub program: &'a Program,
    pub types: Vec<WasmFuncType>,
    pub type_map: BTreeMap<WasmFuncType, u32>,
    pub imports: Vec<WasmImport>,
    /// Defined function Wasm index (`imports.len() + defined_idx`) by `(unit_idx, ent_pc)`.
    pub func_by_ent_pc: BTreeMap<(usize, usize), u32>,
    /// Defined function ABI by `(unit_idx, ent_pc)`.
    pub func_abis: BTreeMap<(usize, usize), FuncAbi>,
    /// Defined function `(wasm_idx, FuncAbi)` by link name.
    pub func_by_name: BTreeMap<String, (u32, FuncAbi)>,
    /// Imported function Wasm index by `(unit_idx, binding_idx)` (`CallExt` / `ImmExtCode`).
    pub import_by_binding: BTreeMap<(usize, i64), (u32, WasmFuncType)>,
    /// Imported function Wasm index by `(unit_idx, extern placeholder ent_pc)`.
    pub import_by_ent_pc: BTreeMap<(usize, usize), (u32, WasmFuncType)>,
    /// Imported function Wasm index by link name.
    pub import_by_name: BTreeMap<String, (u32, WasmFuncType)>,
    /// External data/TLS definitions across all units: link name -> linear address.
    pub data_by_name: BTreeMap<String, u32>,
    /// `table 0` slot (`1..=K`, slot `0` reserved null) per Wasm function index.
    pub table_slots: BTreeMap<u32, u32>,
    pub table_elems: Vec<u32>,
    /// True whenever any function emits `call_indirect`, so `table 0` is
    /// emitted even if no function address was taken.
    pub has_indirect_call: bool,
    /// Linear memory base address of active unit's static data.
    pub data_base: u32,
    /// Linear memory base address of active unit's single-threaded TLS data
    /// (or unit's TLS-relative offset within the TLS template under `-matomics`).
    pub tls_base: u32,
    /// True if any function in this unit uses the `__c_longjmp` EH tag.
    pub uses_longjmp_tag: bool,
    /// Type index of `__c_longjmp` tag `(param ptr_ty i32)` when used.
    pub longjmp_tag_type: Option<u32>,
    /// Dense `1..=K` block IDs recorded for functions with `LabelDataReloc`.
    pub label_ids: BTreeMap<(usize, usize, BlockId), i32>,
}

impl<'a> ModuleCtx<'a> {
    pub(crate) fn is_wasm64(&self) -> bool {
        self.target.is_wasm64()
    }

    pub(crate) fn ptr_ty(&self) -> ValType {
        if self.target.is_wasm64() {
            ValType::I64
        } else {
            ValType::I32
        }
    }

    pub(crate) fn ensure_longjmp_tag(&mut self) -> u32 {
        self.uses_longjmp_tag = true;
        if self.longjmp_tag_type.is_none() {
            let sig = WasmFuncType {
                params: alloc::vec![self.ptr_ty(), ValType::I32],
                results: Vec::new(),
            };
            self.longjmp_tag_type = Some(self.intern_type(sig));
        }
        if self.relocatable {
            self.reloc.ensure_longjmp_tag_sym()
        } else {
            0
        }
    }
    pub(crate) fn intern_type(&mut self, sig: WasmFuncType) -> u32 {
        if let Some(&idx) = self.type_map.get(&sig) {
            return idx;
        }
        let idx = self.types.len() as u32;
        self.type_map.insert(sig.clone(), idx);
        self.types.push(sig);
        idx
    }

    /// Assign or retrieve the unique `table 0` slot (`>= 1`) for `wasm_func_idx`.
    pub(crate) fn table_slot_for(&mut self, wasm_func_idx: u32) -> u32 {
        if let Some(&slot) = self.table_slots.get(&wasm_func_idx) {
            return slot;
        }
        let slot = (self.table_elems.len() + 1) as u32;
        self.table_elems.push(wasm_func_idx);
        self.table_slots.insert(wasm_func_idx, slot);
        slot
    }

    /// The function whose address `r` puts into the active unit's data.
    pub(crate) fn function_of(&self, r: &CodeReloc) -> Option<u32> {
        let mut trampolines = self.program.sys_trampolines.iter();
        let Some(&(_, binding)) = trampolines.find(|t| t.0 == r.target_ent_pc) else {
            return self.resolve_code_pc(r.target_ent_pc as usize);
        };
        let import = self.import_by_binding.get(&(self.unit_idx, binding));
        import.map(|&(idx, _)| idx)
    }

    /// The functions that the active unit lists to run at the start and at
    /// the end: those in its data, then its constructors and destructors.
    pub(crate) fn init_entries(&self) -> Vec<(InitTable, u32)> {
        let named = |name: &String| {
            let own = self.func_by_name.get(name).map(|f| f.0);
            own.or_else(|| self.import_by_name.get(name).map(|f| f.0))
        };
        let program = self.program;
        let listed = program.table_slots().into_iter().filter_map(|slot| {
            let is_here = |at: u64| at == slot.offset as u64;
            let own = program.code_relocs.iter().find(|r| is_here(r.data_offset));
            let mut others = program.extern_data_relocs.iter();
            let function = match own {
                Some(r) => self.function_of(r),
                None => {
                    (others.find(|r| is_here(r.data_offset))).and_then(|r| named(&r.symbol_name))
                }
            };
            Some((slot.table, function?))
        });
        let marked = program.init_funcs.iter().filter_map(|f| {
            let idx = self.func_by_ent_pc.get(&(self.unit_idx, f.ent_pc))?;
            Some((f.table(), *idx))
        });
        listed.chain(marked).collect()
    }

    /// Resolve a defined `ent_pc` or extern placeholder `ent_pc` in the active
    /// unit to its Wasm function index.
    pub(crate) fn resolve_code_pc(&self, ent_pc: usize) -> Option<u32> {
        let key = (self.unit_idx, ent_pc);
        if let Some(&idx) = self.func_by_ent_pc.get(&key) {
            return Some(idx);
        }
        if let Some((_, name)) = self
            .program
            .extern_function_imports
            .iter()
            .find(|(pc, _)| *pc == ent_pc)
        {
            if let Some(&(idx, _)) = self.func_by_name.get(name) {
                return Some(idx);
            }
            if let Some(&(idx, _)) = self.import_by_name.get(name) {
                return Some(idx);
            }
        }
        if let Some(&(idx, _)) = self.import_by_ent_pc.get(&key) {
            return Some(idx);
        }
        None
    }

    /// The object's symbol for the function name the placeholder `ent_pc`
    /// stands for, whose index alone would name an alias's target.
    pub(crate) fn code_pc_symbol(&self, ent_pc: usize) -> Option<u32> {
        let imports = &self.program.extern_function_imports;
        let (_, name) = imports.iter().find(|(pc, _)| *pc == ent_pc)?;
        self.reloc.fn_sym_by_name.get(name).copied()
    }

    /// Resolve an `extern_imm_data_refs` / `extern_tls_refs` symbol index to a
    /// linear memory address when defined locally or in another lowered unit,
    /// or `0` for an unresolved weak reference; returns `Code::UNDEFINED_SYMBOL`
    /// for an unresolved strong ref.
    pub(crate) fn resolve_extern_data(&self, sym_idx: u32, is_tls: bool) -> Result<u32, C5Error> {
        let sym = &self.program.symbols[sym_idx as usize];
        let name = sym.link_name();
        if let Some(def) = self.program.symbols.iter().find(|s| {
            s.defined_here
                && !s.is_extern_decl
                && s.class == crate::badc_codegen::symbol::SymbolClass::Glo as i64
                && s.is_thread_local == is_tls
                && s.link_name() == name
        }) {
            let base = if is_tls {
                self.tls_base
            } else {
                self.data_base
            };
            return Ok(base.wrapping_add(def.val as u32));
        }
        if let Some(&addr) = self.data_by_name.get(name) {
            return Ok(addr);
        }
        if sym.is_weak {
            return Ok(0);
        }
        Err(C5Error::hard(
            Code::UNDEFINED_SYMBOL,
            alloc::format!("undefined reference to `{name}`"),
        ))
    }
}

/// Per-function SSA-to-Wasm emitter.
pub(crate) struct FuncEmitter<'p, 'a, 'm> {
    pub ctx: &'m mut ModuleCtx<'p>,
    pub func: &'a FunctionSsa,
    pub abi: &'a FuncAbi,
    pub layout: &'a LocalLayout,
    pub enc: WasmEncoder,
    /// Declared non-parameter locals, extended lazily as scratch locals are used.
    pub decl_locals: Vec<(u32, ValType)>,
    next_local: u32,
    scratch_i32: [Option<u32>; 3],
    scratch_i64: [Option<u32>; 6],
    scratch_f32: [Option<u32>; 2],
    scratch_f64: [Option<u32>; 2],
    scratch_v128: [Option<u32>; 2],
    /// Value currently being evaluated inline onto the Wasm operand stack.
    pub stack_target: Option<ValueId>,
    /// Deferred error from recursive inline expression emission.
    pub deferred_err: Option<C5Error>,
    /// Function-body-relative relocations (non-empty only when `ctx.relocatable`).
    pub relocs: Vec<WasmReloc>,
    /// True when recording per-instruction line rows for `-g` DWARF emission.
    pub emit_debug: bool,
    /// Byte offset in `enc` immediately after the function prologue.
    pub prologue_end: u32,
    /// Recorded line-number rows `(body_offset, file, line, col)` under `-g`.
    pub line_rows: Vec<WasmLineRow>,
    /// Active enclosing Wasm control labels (outermost at index 0; top = depth 0).
    pub labels: Vec<BlockId>,
    /// Block-to-ID map when emitting a `StructuredCfg::Dispatch` loop.
    pub block_to_id: Option<&'a BTreeMap<BlockId, i32>>,
    /// `setjmp` sites inside `func` (non-empty only under `-fwasm-exceptions`).
    pub setjmp_sites: &'a [SetjmpSite],
    /// Maps `Inst` index -> `extern_imm_data_refs` symbol index.
    pub extern_data_map: BTreeMap<u32, u32>,
    /// Maps `Inst` index -> `extern_tls_refs` symbol index.
    pub extern_tls_map: BTreeMap<u32, u32>,
    /// Maps `Inst` index -> `extern_call_refs` symbol index.
    pub extern_call_map: BTreeMap<u32, u32>,
    /// Maps `Inst` index -> `extern_imm_code_refs` symbol index.
    pub extern_code_map: BTreeMap<u32, u32>,
}

impl<'p, 'a, 'm> FuncEmitter<'p, 'a, 'm> {
    pub(crate) fn new(
        ctx: &'m mut ModuleCtx<'p>,
        func: &'a FunctionSsa,
        abi: &'a FuncAbi,
        layout: &'a LocalLayout,
        block_to_id: Option<&'a BTreeMap<BlockId, i32>>,
        setjmp_sites: &'a [SetjmpSite],
        emit_debug: bool,
    ) -> Self {
        let extern_data_map = func.extern_imm_data_refs.iter().copied().collect();
        let extern_tls_map = func.extern_tls_refs.iter().copied().collect();
        let extern_call_map = func.extern_call_refs.iter().copied().collect();
        let extern_code_map = func.extern_imm_code_refs.iter().copied().collect();
        Self {
            ctx,
            func,
            abi,
            layout,
            enc: WasmEncoder::new(),
            decl_locals: layout.decl_locals.clone(),
            next_local: layout.next_local,
            scratch_i32: [None; 3],
            scratch_i64: [None; 6],
            scratch_f32: [None; 2],
            scratch_f64: [None; 2],
            scratch_v128: [None; 2],
            stack_target: None,
            deferred_err: None,
            relocs: Vec::new(),
            emit_debug,
            prologue_end: 0,
            line_rows: Vec::new(),
            labels: Vec::new(),
            block_to_id,
            setjmp_sites,
            extern_data_map,
            extern_tls_map,
            extern_call_map,
            extern_code_map,
        }
    }

    fn alloc_local(&mut self, ty: ValType) -> u32 {
        let idx = self.next_local;
        self.next_local += 1;
        if let Some(last) = self.decl_locals.last_mut()
            && last.1 == ty
        {
            last.0 += 1;
        } else {
            self.decl_locals.push((1, ty));
        }
        idx
    }

    pub(crate) fn scratch_i32(&mut self, slot: usize) -> u32 {
        if let Some(idx) = self.scratch_i32[slot] {
            return idx;
        }
        let idx = self.alloc_local(ValType::I32);
        self.scratch_i32[slot] = Some(idx);
        idx
    }

    pub(crate) fn scratch_i64(&mut self, slot: usize) -> u32 {
        if let Some(idx) = self.scratch_i64[slot] {
            return idx;
        }
        let idx = self.alloc_local(ValType::I64);
        self.scratch_i64[slot] = Some(idx);
        idx
    }

    pub(crate) fn scratch_f32(&mut self) -> u32 {
        self.scratch_f32_slot(0)
    }

    fn scratch_f32_slot(&mut self, slot: usize) -> u32 {
        if let Some(idx) = self.scratch_f32[slot] {
            return idx;
        }
        let idx = self.alloc_local(ValType::F32);
        self.scratch_f32[slot] = Some(idx);
        idx
    }

    pub(crate) fn scratch_f64(&mut self) -> u32 {
        self.scratch_f64_slot(0)
    }

    fn scratch_f64_slot(&mut self, slot: usize) -> u32 {
        if let Some(idx) = self.scratch_f64[slot] {
            return idx;
        }
        let idx = self.alloc_local(ValType::F64);
        self.scratch_f64[slot] = Some(idx);
        idx
    }

    pub(crate) fn scratch_v128(&mut self, slot: usize) -> u32 {
        if let Some(idx) = self.scratch_v128[slot] {
            return idx;
        }
        let idx = self.alloc_local(ValType::V128);
        self.scratch_v128[slot] = Some(idx);
        idx
    }

    pub(crate) fn phi_scratch(&mut self, ty: ValType) -> u32 {
        match ty {
            ValType::I32 => self.scratch_i32(0),
            ValType::I64 => self.scratch_i64(0),
            ValType::F32 => self.scratch_f32(),
            ValType::F64 => self.scratch_f64(),
            ValType::V128 => self.scratch_v128(0),
            ValType::FuncRef => self.scratch_i64(0),
        }
    }

    pub(crate) fn take_deferred_err(&mut self) -> Result<(), C5Error> {
        if let Some(err) = self.deferred_err.take() {
            return Err(err);
        }
        Ok(())
    }

    pub(crate) fn unsupported(&self, what: &str) -> C5Error {
        C5Error::hard(
            Code::UNSUPPORTED,
            alloc::format!("{what} is not supported on WebAssembly"),
        )
    }

    pub(crate) fn ptr_ty(&self) -> ValType {
        self.ctx.ptr_ty()
    }

    pub(crate) fn scratch_ptr(&mut self, slot: usize) -> u32 {
        if self.ctx.is_wasm64() {
            self.scratch_i64(slot)
        } else {
            self.scratch_i32(slot)
        }
    }

    pub(crate) fn emit_ptr_const(&mut self, val: u64) {
        if self.ctx.is_wasm64() {
            self.enc.i64_const(val as i64);
        } else {
            self.enc.i32_const(val as i32);
        }
    }

    pub(crate) fn emit_ptr_add(&mut self) {
        self.enc.op(if self.ctx.is_wasm64() {
            op::I64_ADD
        } else {
            op::I32_ADD
        });
    }

    pub(crate) fn emit_ptr_sub(&mut self) {
        self.enc.op(if self.ctx.is_wasm64() {
            op::I64_SUB
        } else {
            op::I32_SUB
        });
    }

    pub(crate) fn emit_ptr_and(&mut self) {
        self.enc.op(if self.ctx.is_wasm64() {
            op::I64_AND
        } else {
            op::I32_AND
        });
    }

    pub(crate) fn emit_ptr_ne(&mut self) {
        self.enc.op(if self.ctx.is_wasm64() {
            op::I64_NE
        } else {
            op::I32_NE
        });
    }

    pub(crate) fn emit_ptr_load(&mut self, offset: u32) {
        if self.ctx.is_wasm64() {
            self.enc.i64_load(MemArg::new(3, offset));
        } else {
            self.enc.i32_load(MemArg::new(2, offset));
        }
    }

    pub(crate) fn emit_ptr_store(&mut self, offset: u32) {
        if self.ctx.is_wasm64() {
            self.enc.i64_store(MemArg::new(3, offset));
        } else {
            self.enc.i32_store(MemArg::new(2, offset));
        }
    }

    pub(crate) fn emit_block_type_idx(&mut self, type_idx: u32) {
        if self.ctx.relocatable {
            let off = self.enc.block_type_padded5(type_idx);
            self.relocs.push(WasmReloc {
                kind: reloc_type::TYPE_INDEX_LEB,
                offset: off,
                index: type_idx,
                addend: 0,
            });
        } else {
            self.enc.block(BlockType::TypeIdx(type_idx));
        }
    }

    pub(crate) fn emit_throw_longjmp(&mut self) {
        let tag_idx = self.ctx.ensure_longjmp_tag();
        if self.ctx.relocatable {
            let sym = self.ctx.reloc.ensure_longjmp_tag_sym();
            let off = self.enc.throw_padded5(tag_idx);
            self.relocs.push(WasmReloc {
                kind: reloc_type::TAG_INDEX_LEB,
                offset: off,
                index: sym,
                addend: 0,
            });
        } else {
            self.enc.throw(tag_idx);
        }
    }

    pub(crate) fn emit_try_table_longjmp(&mut self, label_depth: u32) {
        let tag_idx = self.ctx.ensure_longjmp_tag();
        if self.ctx.relocatable {
            let sym = self.ctx.reloc.ensure_longjmp_tag_sym();
            if let Some(off) =
                self.enc
                    .try_table_catch(BlockType::Empty, tag_idx, label_depth, true)
            {
                self.relocs.push(WasmReloc {
                    kind: reloc_type::TAG_INDEX_LEB,
                    offset: off,
                    index: sym,
                    addend: 0,
                });
            }
        } else {
            let _ = self
                .enc
                .try_table_catch(BlockType::Empty, tag_idx, label_depth, false);
        }
    }

    pub(crate) fn emit_sp_get(&mut self) {
        if self.ctx.relocatable {
            let ptr_ty = self.ptr_ty();
            let (sym, gidx) = self.ctx.reloc.ensure_stack_pointer_sym(ptr_ty);
            let off = self.enc.global_get_padded5(gidx);
            self.relocs.push(WasmReloc {
                kind: reloc_type::GLOBAL_INDEX_LEB,
                offset: off,
                index: sym,
                addend: 0,
            });
        } else {
            self.enc.global_get(GLOBAL_STACK_POINTER);
        }
    }

    pub(crate) fn emit_sp_set(&mut self) {
        if self.ctx.relocatable {
            let ptr_ty = self.ptr_ty();
            let (sym, gidx) = self.ctx.reloc.ensure_stack_pointer_sym(ptr_ty);
            let off = self.enc.global_set_padded5(gidx);
            self.relocs.push(WasmReloc {
                kind: reloc_type::GLOBAL_INDEX_LEB,
                offset: off,
                index: sym,
                addend: 0,
            });
        } else {
            self.enc.global_set(GLOBAL_STACK_POINTER);
        }
    }

    pub(crate) fn emit_tls_base_get(&mut self) {
        if self.ctx.relocatable {
            let ptr_ty = self.ptr_ty();
            let (sym, gidx) = self.ctx.reloc.ensure_tls_base_sym(ptr_ty);
            let off = self.enc.global_get_padded5(gidx);
            self.relocs.push(WasmReloc {
                kind: reloc_type::GLOBAL_INDEX_LEB,
                offset: off,
                index: sym,
                addend: 0,
            });
        } else {
            self.enc.global_get(GLOBAL_TLS_BASE);
        }
    }

    pub(crate) fn emit_call_idx(&mut self, wasm_idx: u32) {
        self.emit_call_idx_sym(wasm_idx, None);
    }

    pub(crate) fn emit_call_idx_sym(&mut self, wasm_idx: u32, sym_override: Option<u32>) {
        if self.ctx.relocatable {
            let sym = sym_override.unwrap_or_else(|| self.ctx.reloc.fn_sym_by_wasm_idx[&wasm_idx]);
            let off = self.enc.call_padded5(wasm_idx);
            self.relocs.push(WasmReloc {
                kind: reloc_type::FUNCTION_INDEX_LEB,
                offset: off,
                index: sym,
                addend: 0,
            });
        } else {
            self.enc.call(wasm_idx);
        }
    }

    pub(crate) fn emit_return_call_idx_sym(&mut self, wasm_idx: u32, sym_override: Option<u32>) {
        if self.ctx.relocatable {
            let sym = sym_override.unwrap_or_else(|| self.ctx.reloc.fn_sym_by_wasm_idx[&wasm_idx]);
            let off = self.enc.return_call_padded5(wasm_idx);
            self.relocs.push(WasmReloc {
                kind: reloc_type::FUNCTION_INDEX_LEB,
                offset: off,
                index: sym,
                addend: 0,
            });
        } else {
            self.enc.return_call(wasm_idx);
        }
    }

    pub(crate) fn emit_call_indirect_idx(&mut self, type_idx: u32) {
        self.ctx.has_indirect_call = true;
        if self.ctx.relocatable {
            let tbl_sym = self.ctx.reloc.ensure_indirect_table_sym();
            let (ty_off, tbl_off) = self.enc.call_indirect_padded5(type_idx, 0);
            self.relocs.push(WasmReloc {
                kind: reloc_type::TYPE_INDEX_LEB,
                offset: ty_off,
                index: type_idx,
                addend: 0,
            });
            self.relocs.push(WasmReloc {
                kind: reloc_type::TABLE_NUMBER_LEB,
                offset: tbl_off,
                index: tbl_sym,
                addend: 0,
            });
        } else {
            self.enc.call_indirect(type_idx, 0);
        }
    }

    pub(crate) fn emit_return_call_indirect_idx(&mut self, type_idx: u32) {
        self.ctx.has_indirect_call = true;
        if self.ctx.relocatable {
            let tbl_sym = self.ctx.reloc.ensure_indirect_table_sym();
            let (ty_off, tbl_off) = self.enc.return_call_indirect_padded5(type_idx, 0);
            self.relocs.push(WasmReloc {
                kind: reloc_type::TYPE_INDEX_LEB,
                offset: ty_off,
                index: type_idx,
                addend: 0,
            });
            self.relocs.push(WasmReloc {
                kind: reloc_type::TABLE_NUMBER_LEB,
                offset: tbl_off,
                index: tbl_sym,
                addend: 0,
            });
        } else {
            self.enc.return_call_indirect(type_idx, 0);
        }
    }

    pub(crate) fn emit_code_addr_from_wasm_idx(&mut self, wasm_idx: u32, dst_ty: ValType) {
        self.emit_code_addr_sym(wasm_idx, None, dst_ty);
    }

    pub(crate) fn emit_code_addr_sym(
        &mut self,
        wasm_idx: u32,
        sym_override: Option<u32>,
        dst_ty: ValType,
    ) {
        if self.ctx.relocatable {
            let _ = self.ctx.reloc.ensure_indirect_table_sym();
            let sym = sym_override.unwrap_or_else(|| self.ctx.reloc.fn_sym_by_wasm_idx[&wasm_idx]);
            let ptr_ty = self.ptr_ty();
            let (off, kind) = if self.ctx.is_wasm64() {
                (
                    self.enc.i64_const_padded10(0),
                    reloc_type::TABLE_INDEX_SLEB64,
                )
            } else {
                (self.enc.i32_const_padded5(0), reloc_type::TABLE_INDEX_SLEB)
            };
            self.relocs.push(WasmReloc {
                kind,
                offset: off,
                index: sym,
                addend: 0,
            });
            self.emit_convert(ptr_ty, dst_ty);
        } else {
            let slot = self.ctx.table_slot_for(wasm_idx);
            if dst_ty == ValType::I32 {
                self.enc.i32_const(slot as i32);
            } else {
                self.enc.i64_const(i64::from(slot));
            }
        }
    }

    pub(crate) fn emit_local_data_addr(&mut self, off: u32, is_tls: bool, dst_ty: ValType) {
        let is_64 = self.ctx.is_wasm64();
        let ptr_ty = self.ptr_ty();
        if is_tls && self.ctx.wasm_atomics {
            self.emit_tls_base_get();
            if self.ctx.relocatable {
                if let Some((sym, addend)) = self.ctx.reloc.local_data_target(off, true) {
                    let (patch_off, kind) = if is_64 {
                        (
                            self.enc.i64_const_padded10(0),
                            reloc_type::MEMORY_ADDR_TLS_SLEB64,
                        )
                    } else {
                        (
                            self.enc.i32_const_padded5(0),
                            reloc_type::MEMORY_ADDR_TLS_SLEB,
                        )
                    };
                    self.relocs.push(WasmReloc {
                        kind,
                        offset: patch_off,
                        index: sym,
                        addend,
                    });
                } else {
                    self.emit_ptr_const(u64::from(off));
                }
            } else {
                let tls_off = self.ctx.tls_base.wrapping_add(off);
                self.emit_ptr_const(u64::from(tls_off));
            }
            self.emit_ptr_add();
            self.emit_convert(ptr_ty, dst_ty);
            return;
        }
        if self.ctx.relocatable {
            if let Some((sym, addend)) = self.ctx.reloc.local_data_target(off, is_tls) {
                let (patch_off, kind) = if is_64 {
                    (
                        self.enc.i64_const_padded10(0),
                        reloc_type::MEMORY_ADDR_SLEB64,
                    )
                } else {
                    (self.enc.i32_const_padded5(0), reloc_type::MEMORY_ADDR_SLEB)
                };
                self.relocs.push(WasmReloc {
                    kind,
                    offset: patch_off,
                    index: sym,
                    addend,
                });
                self.emit_convert(ptr_ty, dst_ty);
            } else if dst_ty == ValType::I32 {
                self.enc.i32_const(off as i32);
            } else {
                self.enc.i64_const(i64::from(off));
            }
        } else {
            let base = if is_tls {
                self.ctx.tls_base
            } else {
                self.ctx.data_base
            };
            let addr = base.wrapping_add(off);
            if dst_ty == ValType::I32 {
                self.enc.i32_const(addr as i32);
            } else {
                self.enc.i64_const(i64::from(addr));
            }
        }
    }

    pub(crate) fn emit_extern_data_addr(
        &mut self,
        sym_idx: u32,
        is_tls: bool,
        dst_ty: ValType,
    ) -> Result<(), C5Error> {
        let is_64 = self.ctx.is_wasm64();
        let ptr_ty = self.ptr_ty();
        if self.ctx.relocatable {
            let sym = &self.ctx.program.symbols[sym_idx as usize];
            let name = String::from(sym.link_name());
            let is_weak = sym.is_weak;
            if !is_tls {
                if let Some(&(wasm_idx, _)) = self.ctx.func_by_name.get(&name) {
                    let sym_ov = self.ctx.reloc.fn_sym_by_name.get(&name).copied();
                    self.emit_code_addr_sym(wasm_idx, sym_ov, dst_ty);
                    return Ok(());
                }
                if let Some(&(wasm_idx, _)) = self.ctx.import_by_name.get(&name) {
                    let sym_ov = self.ctx.reloc.fn_sym_by_name.get(&name).copied();
                    self.emit_code_addr_sym(wasm_idx, sym_ov, dst_ty);
                    return Ok(());
                }
            }
            let target_sym = self.ctx.reloc.ensure_undef_data_sym(&name, is_weak, is_tls);
            if is_tls && self.ctx.wasm_atomics {
                self.emit_tls_base_get();
                let (patch_off, kind) = if is_64 {
                    (
                        self.enc.i64_const_padded10(0),
                        reloc_type::MEMORY_ADDR_TLS_SLEB64,
                    )
                } else {
                    (
                        self.enc.i32_const_padded5(0),
                        reloc_type::MEMORY_ADDR_TLS_SLEB,
                    )
                };
                self.relocs.push(WasmReloc {
                    kind,
                    offset: patch_off,
                    index: target_sym,
                    addend: 0,
                });
                self.emit_ptr_add();
                self.emit_convert(ptr_ty, dst_ty);
                return Ok(());
            }
            let (patch_off, kind) = if is_64 {
                (
                    self.enc.i64_const_padded10(0),
                    reloc_type::MEMORY_ADDR_SLEB64,
                )
            } else {
                (self.enc.i32_const_padded5(0), reloc_type::MEMORY_ADDR_SLEB)
            };
            self.relocs.push(WasmReloc {
                kind,
                offset: patch_off,
                index: target_sym,
                addend: 0,
            });
            self.emit_convert(ptr_ty, dst_ty);
            Ok(())
        } else {
            let addr = self.ctx.resolve_extern_data(sym_idx, is_tls)?;
            if is_tls && self.ctx.wasm_atomics {
                self.emit_tls_base_get();
                self.emit_ptr_const(u64::from(addr));
                self.emit_ptr_add();
                self.emit_convert(ptr_ty, dst_ty);
            } else if dst_ty == ValType::I32 {
                self.enc.i32_const(addr as i32);
            } else {
                self.enc.i64_const(i64::from(addr));
            }
            Ok(())
        }
    }

    pub(crate) fn is_f32(&self, v: ValueId) -> bool {
        self.func
            .f32_values
            .get(v as usize)
            .copied()
            .unwrap_or(false)
    }

    pub(crate) fn val_type(&self, v: ValueId) -> ValType {
        self.layout.val_types[v as usize]
    }

    /// Push zero of `ty` onto the Wasm operand stack.
    pub(crate) fn emit_zero(&mut self, ty: ValType) {
        match ty {
            ValType::I32 => self.enc.i32_const(0),
            ValType::I64 => self.enc.i64_const(0),
            ValType::F32 => self.enc.f32_const_bits(0),
            ValType::F64 => self.enc.f64_const_bits(0),
            ValType::V128 => self.enc.v128_const_zero(),
            ValType::FuncRef => self.enc.i64_const(0),
        }
    }

    /// Push SSA value `v` converted or reinterpreted to `target_ty`.
    pub(crate) fn emit_val_as(&mut self, v: ValueId, target_ty: ValType) {
        match self.func.insts[v as usize] {
            Inst::Imm(bits) => {
                let src_f32 = self.is_f32(v);
                match target_ty {
                    ValType::I64 => {
                        let imm = if src_f32 {
                            u64::from(bits as u32) as i64
                        } else {
                            bits
                        };
                        self.enc.i64_const(imm);
                    }
                    ValType::I32 => self.enc.i32_const(bits as i32),
                    ValType::F32 => {
                        let fbits = if src_f32 {
                            bits as u32
                        } else {
                            (f64::from_bits(bits as u64) as f32).to_bits()
                        };
                        self.enc.f32_const_bits(fbits);
                    }
                    ValType::F64 => {
                        let dbits = if src_f32 {
                            f64::from(f32::from_bits(bits as u32)).to_bits()
                        } else {
                            bits as u64
                        };
                        self.enc.f64_const_bits(dbits);
                    }
                    ValType::V128 => {
                        let mut raw = [0u8; 16];
                        raw[..8].copy_from_slice(&(bits as u64).to_le_bytes());
                        self.enc.v128_const(raw);
                    }
                    ValType::FuncRef => self.enc.i64_const(bits),
                }
                return;
            }
            Inst::Undef => {
                self.emit_zero(target_ty);
                return;
            }
            _ => {}
        }
        if self.layout.tree_inline[v as usize] {
            if self.emit_debug
                && let Some(&src) = self.func.inst_src.get(v as usize)
            {
                self.record_src(src);
            }
            let prev = self.stack_target.replace(v);
            if let Err(err) = self.emit_inst_body(v)
                && self.deferred_err.is_none()
            {
                self.deferred_err = Some(err);
            }
            self.stack_target = prev;
            let actual = self.layout.val_types[v as usize];
            self.emit_convert(actual, target_ty);
            return;
        }
        let loc = self.layout.val_locals[v as usize];
        if loc == u32::MAX {
            self.emit_zero(target_ty);
            return;
        }
        let actual = self.layout.val_types[v as usize];
        self.enc.local_get(loc);
        self.emit_convert(actual, target_ty);
    }

    /// Convert the value on top of the stack from `from` to `to`.
    pub(crate) fn emit_convert(&mut self, from: ValType, to: ValType) {
        if from == to {
            return;
        }
        match (from, to) {
            (ValType::I64, ValType::I32) => self.enc.op(op::I32_WRAP_I64),
            (ValType::I32, ValType::I64) => self.enc.op(op::I64_EXTEND_I32_U),
            (ValType::I64, ValType::F64) => self.enc.op(op::F64_REINTERPRET_I64),
            (ValType::I64, ValType::F32) => {
                self.enc.op(op::I32_WRAP_I64);
                self.enc.op(op::F32_REINTERPRET_I32);
            }
            (ValType::F64, ValType::I64) => self.enc.op(op::I64_REINTERPRET_F64),
            (ValType::F32, ValType::I64) => {
                self.enc.op(op::I32_REINTERPRET_F32);
                self.enc.op(op::I64_EXTEND_I32_U);
            }
            (ValType::F32, ValType::I32) => self.enc.op(op::I32_REINTERPRET_F32),
            (ValType::F64, ValType::I32) => {
                self.enc.op(op::I64_REINTERPRET_F64);
                self.enc.op(op::I32_WRAP_I64);
            }
            (ValType::I32, ValType::F32) => self.enc.op(op::F32_REINTERPRET_I32),
            (ValType::I32, ValType::F64) => {
                self.enc.op(op::I64_EXTEND_I32_U);
                self.enc.op(op::F64_REINTERPRET_I64);
            }
            (ValType::F32, ValType::F64) => self.enc.op(op::F64_PROMOTE_F32),
            (ValType::F64, ValType::F32) => self.enc.op(op::F32_DEMOTE_F64),
            (ValType::F64, ValType::V128) => {
                let s = self.scratch_f64_slot(1);
                self.enc.local_set(s);
                self.enc.v128_const_zero();
                self.enc.local_get(s);
                self.enc.op_fd_lane(simd_op::F64X2_REPLACE_LANE, 0);
            }
            (ValType::I64, ValType::V128) => {
                let s = self.scratch_i64(5);
                self.enc.local_set(s);
                self.enc.v128_const_zero();
                self.enc.local_get(s);
                self.enc.op_fd_lane(simd_op::I64X2_REPLACE_LANE, 0);
            }
            (ValType::F32, ValType::V128) => {
                let s = self.scratch_f32_slot(1);
                self.enc.local_set(s);
                self.enc.v128_const_zero();
                self.enc.local_get(s);
                self.enc.op_fd_lane(simd_op::F32X4_REPLACE_LANE, 0);
            }
            (ValType::I32, ValType::V128) => {
                let s = self.scratch_i32(2);
                self.enc.local_set(s);
                self.enc.v128_const_zero();
                self.enc.local_get(s);
                self.enc.op_fd_lane(simd_op::I32X4_REPLACE_LANE, 0);
            }
            (ValType::V128, ValType::F64) => self.enc.op_fd_lane(simd_op::F64X2_EXTRACT_LANE, 0),
            (ValType::V128, ValType::I64) => self.enc.op_fd_lane(simd_op::I64X2_EXTRACT_LANE, 0),
            (ValType::V128, ValType::F32) => self.enc.op_fd_lane(simd_op::F32X4_EXTRACT_LANE, 0),
            (ValType::V128, ValType::I32) => self.enc.op_fd_lane(simd_op::I32X4_EXTRACT_LANE, 0),
            _ => {}
        }
    }

    pub(crate) fn emit_i64(&mut self, v: ValueId) {
        self.emit_val_as(v, ValType::I64);
    }

    pub(crate) fn emit_i32(&mut self, v: ValueId) {
        self.emit_val_as(v, ValType::I32);
    }

    pub(crate) fn emit_addr(&mut self, v: ValueId) {
        let ptr_ty = self.ptr_ty();
        self.emit_val_as(v, ptr_ty);
    }

    pub(crate) fn emit_v128(&mut self, v: ValueId) {
        self.emit_val_as(v, ValType::V128);
    }

    /// Store the top-of-stack value (already of `val_types[v]`) into `v`'s local,
    /// or leave it on the operand stack when `v` is being evaluated inline.
    pub(crate) fn store_dst(&mut self, v: ValueId) {
        if self.stack_target == Some(v) {
            self.stack_target = None;
            return;
        }
        let loc = self.layout.val_locals[v as usize];
        if loc != u32::MAX {
            self.enc.local_set(loc);
        } else {
            self.enc.drop_();
        }
    }

    /// Look up the relative Wasm branch depth of enclosing label `target`.
    pub(crate) fn label_depth(&self, target: BlockId) -> u32 {
        for (i, &lbl) in self.labels.iter().rev().enumerate() {
            if lbl == target {
                return i as u32;
            }
        }
        panic!("wasm cfg: missing enclosing label for block {target}");
    }

    /// Emit parallel phi-copy moves for `(pred -> succ)`, breaking any cycles
    /// with per-type scratch locals.
    pub(crate) fn emit_phi_moves(&mut self, pred: BlockId, succ: BlockId) {
        let moves = super::cfg::phi_edge_moves(self.func, pred, succ);
        self.emit_parallel_phi_moves(&moves);
    }

    /// Emit a general parallel copy list `[(dst_phi_val, src_val)]`.
    pub(crate) fn emit_parallel_phi_moves(&mut self, moves: &[(ValueId, ValueId)]) {
        if moves.is_empty() {
            return;
        }
        #[derive(Clone, Copy)]
        enum Src {
            Val(ValueId),
            Local(u32, ValType),
        }
        let mut pending: Vec<(u32, ValType, Src)> = Vec::with_capacity(moves.len());
        for &(dst_v, src_v) in moves {
            let dst_loc = self.layout.val_locals[dst_v as usize];
            if dst_loc == u32::MAX {
                continue;
            }
            let dst_ty = self.layout.val_types[dst_v as usize];
            let src_loc = self.layout.val_locals[src_v as usize];
            if src_loc == dst_loc
                && !matches!(self.func.insts[src_v as usize], Inst::Imm(_) | Inst::Undef)
            {
                continue;
            }
            pending.push((dst_loc, dst_ty, Src::Val(src_v)));
        }

        let src_reads_local =
            |src: Src, target_loc: u32, func: &FunctionSsa, layout: &LocalLayout| -> bool {
                match src {
                    Src::Local(l, _) => l == target_loc,
                    Src::Val(v) => {
                        !matches!(func.insts[v as usize], Inst::Imm(_) | Inst::Undef)
                            && layout.val_locals[v as usize] == target_loc
                    }
                }
            };

        while !pending.is_empty() {
            let ready = pending.iter().position(|&(dst_loc, _, _)| {
                !pending
                    .iter()
                    .any(|&(_, _, s)| src_reads_local(s, dst_loc, self.func, self.layout))
            });
            if let Some(idx) = ready {
                let (dst_loc, dst_ty, src) = pending.swap_remove(idx);
                match src {
                    Src::Val(sv) => self.emit_val_as(sv, dst_ty),
                    Src::Local(sl, sty) => {
                        self.enc.local_get(sl);
                        self.emit_convert(sty, dst_ty);
                    }
                }
                self.enc.local_set(dst_loc);
            } else {
                // Break one cycle by spilling `pending[0]`'s destination into scratch.
                let (cycle_loc, cycle_ty, _) = pending[0];
                let scratch = self.phi_scratch(cycle_ty);
                self.enc.local_get(cycle_loc);
                self.enc.local_set(scratch);
                for item in &mut pending {
                    if src_reads_local(item.2, cycle_loc, self.func, self.layout) {
                        item.2 = Src::Local(scratch, cycle_ty);
                    }
                }
            }
        }
    }
}
