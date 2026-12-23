use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::ssa::build::{CCallee, SsaBuilder};
use crate::c5::codegen::{ArgAgg, ArgPlacement, CExport, plan_param_regs_aggs};
use crate::c5::compiler::{AggArg, StructReturnAbi};
use crate::c5::ir::{
    ArgWidths, BinOp, BlockId, FpCastKind, FpMask, FunctionSsa, InstSrc, LoadKind, StoreKind,
    ValueId,
};
use crate::c5::op::Intrinsic;
use crate::c5::program::{Binding, DylibSpec};
use crate::c5::program::{Program, VariableInfo};
use crate::c5::symbol::{Linkage, Symbol};
use crate::c5::target::{CallConv, StdStream, Target};
use crate::c5::token::{Token, Ty};
use crate::c5::types::UNSIGNED_BIT;

use super::abi::AbiTypes;
use super::dwarf::M2DwarfBuilder;
use super::hir::{
    Callee, ExternPrim, OpenArraySource, OpenDimLen, ProcId, StaticLinkSource, TypedArg,
    TypedAsmArg, TypedBinaryOp, TypedExpr, TypedExprKind, TypedLValue, TypedLValueKind, TypedProc,
    TypedProgram, TypedSetElem, TypedStmt, TypedStmtKind, TypedUnaryOp, UpvalueTarget,
};
use super::types::{IntWidth, M2TypeId, M2TypeKind, ParamSig, ProcSig, RealWidth, TypeTable};

#[derive(Debug, Clone)]
struct CaptureLayout {
    size: u64,
    align: u64,
    param_offsets: Vec<Option<u64>>,
    local_offsets: Vec<Option<u64>>,
}

#[derive(Clone)]
struct AbiParam {
    is_fp: bool,
    is_f32: bool,
    load: LoadKind,
    store: StoreKind,
    /// How an aggregate value argument is passed; `None` for any other.
    agg: Option<AggArg>,
}

#[derive(Clone)]
struct AbiSig {
    params: Vec<AbiParam>,
    fp_mask: FpMask,
    widths: ArgWidths,
    extra_widths: Vec<u8>,
    low_word_mask: u64,
    ret: StructReturnAbi,
    ret_is_fp: bool,
    ret_is_f32: bool,
    ret_c5_tag: Option<i64>,
}

impl AbiSig {
    /// The result is written through a pointer the caller passes first.
    fn ret_out_ptr(&self) -> bool {
        matches!(self.ret, StructReturnAbi::OutPtr)
    }

    /// Record on `b` a result returned in registers or through the
    /// indirect-result register.
    fn mark_result(&self, b: &mut SsaBuilder) {
        if let Some(desc) = self.ret_agg() {
            let idx = b.intern_agg_desc(desc.clone());
            b.set_ret_agg(idx);
        }
        if matches!(self.ret, StructReturnAbi::Indirect(_)) {
            let slot = b.alloc_synthetic_local();
            b.set_indirect_result_slot(slot);
        }
    }

    /// The layout of a result returned in registers or through the
    /// indirect-result register.
    fn ret_agg(&self) -> Option<&crate::c5::ir::AggDesc> {
        match &self.ret {
            StructReturnAbi::Regs(d) | StructReturnAbi::Indirect(d) => Some(d),
            _ => None,
        }
    }
}

/// The exception sources: M2EXCEPTION's, SYSTEM.THROW's, and the first that
/// EXCEPTIONS.AllocateSource hands out.
const M2_EXC_SOURCE: u32 = 1;
const THROW_EXC_SOURCE: u32 = 2;
const FIRST_ALLOCATED_EXC_SOURCE: u32 = 3;

#[derive(Debug, Clone, Copy)]
struct ExcStateOffsets {
    active: i64,
    handling: i64,
    source: i64,
    number: i64,
    next_src: i64,
    msg: i64,
}

#[derive(Debug, Clone, Copy)]
struct ArgsStateOffsets {
    argc: i64,
    argv: i64,
}

#[derive(Debug, Clone, Copy)]
struct TermStateOffsets {
    terminating: i64,
    halted: i64,
}

pub fn lower_to_program(typed: &TypedProgram, target: Target) -> Program {
    lower_to_program_with_options(typed, target, true)
}

pub fn lower_to_program_with_options(
    typed: &TypedProgram,
    target: Target,
    runtime_checks: bool,
) -> Program {
    lower_to_program_named(typed, target, runtime_checks, true, &[])
}

/// [`lower_to_program_with_options`], with each parse unit's file name, by
/// unit number, for the program's file table and the statements' positions.
/// Without the C library (`hosted` false) a failed check traps.
pub fn lower_to_program_named(
    typed: &TypedProgram,
    target: Target,
    runtime_checks: bool,
    hosted: bool,
    names: &[(u32, String)],
) -> Program {
    let mut ctx = ModuleIrGen::new(typed, target, runtime_checks);
    ctx.hosted = hosted;
    ctx.files = SourceFiles::new(names);
    ctx.layout_globals();
    ctx.layout_runtime_state();
    ctx.layout_capture_frames();
    ctx.lower_all_procs();
    ctx.finish()
}

/// The program's file table for the units' names. The first named file is
/// `source_path`, written `<source>` in the table as the C compiler writes
/// it, so DWARF numbers the files in table order; the library modules, which
/// share one unit, take one entry. With no names, one `<modula2>`.
#[derive(Default)]
struct SourceFiles {
    table: Vec<String>,
    path: String,
    of_unit: BTreeMap<u32, u32>,
}

impl SourceFiles {
    fn new(names: &[(u32, String)]) -> Self {
        let Some(((_, first), rest)) = names.split_first() else {
            let table = alloc::vec![String::from("<modula2>")];
            return Self {
                table,
                ..Default::default()
            };
        };
        let mut table = alloc::vec![String::from("<source>")];
        table.extend(rest.iter().map(|(_, name)| name.clone()));
        table.push(String::from("<stdlib>"));
        let mut of_unit: BTreeMap<u32, u32> = (names.iter().enumerate())
            .map(|(i, (unit, _))| (*unit, i as u32))
            .collect();
        of_unit.insert(crate::m2::STDLIB_UNIT, table.len() as u32 - 1);
        Self {
            table,
            path: first.clone(),
            of_unit,
        }
    }
}

struct ModuleIrGen<'a> {
    typed: &'a TypedProgram,
    files: SourceFiles,
    target: Target,
    runtime_checks: bool,
    /// The image has the C library a failed check reports through.
    hosted: bool,
    data: Vec<u8>,
    data_object_starts: Vec<i64>,
    const_data_ranges: Vec<(i64, i64)>,
    data_pad_ranges: Vec<(i64, i64)>,
    data_align_marks: Vec<(i64, i64)>,
    /// The variables, zero-filled storage whose bytes are never materialized.
    zero: crate::c5::layout::ZeroRegion,
    global_offsets: Vec<Option<i64>>,
    /// The undefined symbol of each variable another unit defines.
    global_externs: Vec<Option<u32>>,
    string_cache: BTreeMap<Vec<u8>, i64>,
    symbols: Vec<Symbol>,
    dwarf: M2DwarfBuilder,
    abi: AbiTypes,
    variables: Vec<VariableInfo>,
    capture_layouts: Vec<CaptureLayout>,
    ssa_funcs: Vec<FunctionSsa>,
    extern_bindings: BTreeMap<String, CCallee>,
    /// Each binding with the `#pragma dylib` name and the path of its library.
    bindings: Vec<((&'static str, &'static str), Binding)>,
    foreign_syms: BTreeMap<String, usize>,
    extern_function_imports: Vec<(usize, String)>,
    exc_state: Option<ExcStateOffsets>,
    args_state: Option<ArgsStateOffsets>,
    prot_level: Option<i64>,
    term_state: Option<TermStateOffsets>,
}

impl<'a> ModuleIrGen<'a> {
    fn new(typed: &'a TypedProgram, target: Target, runtime_checks: bool) -> Self {
        let dwarf = M2DwarfBuilder::from_types(&typed.types);
        let abi = AbiTypes::new(&typed.types, &dwarf, target);
        Self {
            typed,
            files: SourceFiles::new(&[]),
            target,
            runtime_checks,
            hosted: true,
            data: alloc::vec![0u8; crate::c5::layout::DATA_GUARD],
            data_object_starts: Vec::new(),
            const_data_ranges: Vec::new(),
            data_pad_ranges: Vec::new(),
            data_align_marks: Vec::new(),
            zero: Default::default(),
            global_offsets: alloc::vec![None; typed.globals.len()],
            global_externs: alloc::vec![None; typed.globals.len()],
            string_cache: BTreeMap::new(),
            symbols: Vec::new(),
            dwarf,
            abi,
            variables: Vec::new(),
            capture_layouts: Vec::new(),
            ssa_funcs: Vec::new(),
            extern_bindings: BTreeMap::new(),
            bindings: Vec::new(),
            foreign_syms: BTreeMap::new(),
            extern_function_imports: Vec::new(),
            exc_state: None,
            args_state: None,
            prot_level: None,
            term_state: None,
        }
    }

    /// A library routine selected from another unit must see the same
    /// exception state and program arguments as its caller.
    fn runtime_data(&mut self, name: &str, bytes: &[u8]) -> i64 {
        let off = self.alloc_data(bytes, 8, false);
        if !self.target.is_wasm() {
            self.shared_object(alloc::format!("__badc_m2_{name}"), off, bytes.len(), "data");
        }
        off
    }

    fn layout_runtime_state(&mut self) {
        if self.typed.uses_exceptions {
            let active = self.runtime_data("active", &[0u8; 8]);
            let handling = self.runtime_data("handling", &[0u8; 8]);
            let source = self.runtime_data("source", &[0u8; 8]);
            let number = self.runtime_data("number", &[0u8; 8]);
            let mut next_init = [0u8; 8];
            next_init[..4].copy_from_slice(&FIRST_ALLOCATED_EXC_SOURCE.to_le_bytes());
            let next_src = self.runtime_data("next_src", &next_init);
            let msg = self.runtime_data("msg", &[0u8; 256]);
            self.exc_state = Some(ExcStateOffsets {
                active,
                handling,
                source,
                number,
                next_src,
                msg,
            });
        }
        if self.typed.uses_args {
            let argc = self.runtime_data("argc", &[0u8; 8]);
            let argv = self.runtime_data("argv", &[0u8; 8]);
            self.args_state = Some(ArgsStateOffsets { argc, argv });
        }
        if self.typed.uses_protection {
            self.prot_level = Some(self.runtime_data("protection", &[0u8; 8]));
        }
        if self.typed.uses_termination || !self.typed.finally_procs.is_empty() {
            let terminating = self.runtime_data("terminating", &[0u8; 8]);
            let halted = self.runtime_data("halted", &[0u8; 8]);
            self.term_state = Some(TermStateOffsets {
                terminating,
                halted,
            });
        }
    }

    /// The note of an undefined reference to `name`.
    fn undefined_note(&self, name: &str) -> Option<String> {
        self.typed.defined_elsewhere.contains(name).then(|| {
            String::from(
                "it is declared by a definition module whose implementation module is not \
                 linked; a C function needs DEFINITION MODULE FOR \"C\"",
            )
        })
    }

    fn ensure_foreign_symbol(&mut self, name: &str, is_variadic: bool) -> usize {
        if let Some(&pc) = self.foreign_syms.get(name) {
            if is_variadic
                && let Some(sym) = self
                    .symbols
                    .iter_mut()
                    .find(|s| s.val == pc as i64 && s.is_fun_entity() && !s.defined_here)
            {
                sym.fn_type.params.variadic = true;
            }
            return pc;
        }
        let pc = self.typed.procs.len() + 2 + self.extern_function_imports.len();
        let mut sym = Symbol {
            name: String::from(name),
            class: Token::Fun as i64,
            val: pc as i64,
            defined_here: false,
            linkage: Linkage::External,
            undefined_note: self.undefined_note(name),
            ..Default::default()
        };
        sym.fn_type.params.variadic = is_variadic;
        self.symbols.push(sym);
        self.extern_function_imports.push((pc, String::from(name)));
        self.foreign_syms.insert(String::from(name), pc);
        pc
    }

    fn ensure_extern_binding(&mut self, prim: ExternPrim) -> CCallee {
        let ptr_ty = (Ty::Char as i64) + (Ty::Ptr as i64);
        let size_ty = if self.target.ptr_width_bytes() == 4 {
            (Ty::Int as i64) | UNSIGNED_BIT
        } else {
            (Ty::LongLong as i64) | UNSIGNED_BIT
        };
        let ssize_ty = if self.target.ptr_width_bytes() == 4 {
            Ty::Int as i64
        } else {
            Ty::LongLong as i64
        };
        let i64_ty = Ty::LongLong as i64;
        let i32_ty = Ty::Int as i64;
        let long_ty = Ty::Long as i64;
        let (local_name, return_type_tag, param_types) = match prim {
            ExternPrim::Malloc => ("malloc", Some(ptr_ty), alloc::vec![size_ty]),
            ExternPrim::Free => ("free", None, alloc::vec![ptr_ty]),
            ExternPrim::PutChar => ("putchar", Some(i32_ty), alloc::vec![i32_ty]),
            ExternPrim::GetChar => ("getchar", Some(i32_ty), Vec::new()),
            ExternPrim::Fflush | ExternPrim::FflushStream => {
                ("fflush", Some(i32_ty), alloc::vec![ptr_ty])
            }
            ExternPrim::Exit => ("exit", None, alloc::vec![i32_ty]),
            ExternPrim::StrLen => ("strlen", Some(size_ty), alloc::vec![ptr_ty]),
            // The C runtime's unbuffered write: POSIX `write`, msvcrt `_write`.
            ExternPrim::WriteFd => (
                match self.target {
                    Target::WindowsX64 | Target::WindowsAarch64 => "_write",
                    _ => "write",
                },
                Some(if self.target.is_windows() {
                    i32_ty
                } else {
                    ssize_ty
                }),
                alloc::vec![i32_ty, ptr_ty, size_ty],
            ),
            // A stream's descriptor: POSIX `fileno`, msvcrt `_fileno`.
            ExternPrim::FileNo => (
                match self.target {
                    Target::WindowsX64 | Target::WindowsAarch64 => "_fileno",
                    _ => "fileno",
                },
                Some(i32_ty),
                alloc::vec![ptr_ty],
            ),
            ExternPrim::FOpen => ("fopen", Some(ptr_ty), alloc::vec![ptr_ty, ptr_ty]),
            ExternPrim::FClose => ("fclose", Some(i32_ty), alloc::vec![ptr_ty]),
            ExternPrim::FGetC => ("fgetc", Some(i32_ty), alloc::vec![ptr_ty]),
            ExternPrim::FPutC => ("fputc", Some(i32_ty), alloc::vec![i32_ty, ptr_ty]),
            ExternPrim::FRead => (
                "fread",
                Some(size_ty),
                alloc::vec![ptr_ty, size_ty, size_ty, ptr_ty],
            ),
            ExternPrim::FWrite => (
                "fwrite",
                Some(size_ty),
                alloc::vec![ptr_ty, size_ty, size_ty, ptr_ty],
            ),
            ExternPrim::FSeek => ("fseek", Some(i32_ty), alloc::vec![ptr_ty, long_ty, i32_ty]),
            ExternPrim::FTell => ("ftell", Some(long_ty), alloc::vec![ptr_ty]),
            ExternPrim::Time => ("time", Some(i64_ty), alloc::vec![ptr_ty]),
            _ => unreachable!("inline primitive has no libc binding"),
        };
        self.c_binding(local_name, return_type_tag, param_types)
    }

    /// The C library's function `local_name`: its binding where the target's
    /// headers bind it, else an external function the link takes from badc's
    /// C library.
    fn c_binding(
        &mut self,
        local_name: &str,
        return_type_tag: Option<i64>,
        param_types: Vec<i64>,
    ) -> CCallee {
        if let Some(&f) = self.extern_bindings.get(local_name) {
            return f;
        }
        let f = match self.target.c_library_binding(local_name) {
            Some(export) => CCallee::Binding(self.push_binding(
                local_name,
                export,
                return_type_tag,
                param_types,
            )),
            None => {
                let pc = self.ensure_foreign_symbol(local_name, false);
                CCallee::external(pc, None, return_type_tag, self.target)
            }
        };
        self.extern_bindings.insert(String::from(local_name), f);
        f
    }

    fn push_binding(
        &mut self,
        local_name: &str,
        export: CExport,
        return_type_tag: Option<i64>,
        param_types: Vec<i64>,
    ) -> i64 {
        let binding = Binding {
            is_variadic: false,
            prototyped: true,
            fixed_args: param_types.len(),
            return_type_tag,
            param_types,
            local_name: String::from(local_name),
            real_symbol: String::from(export.symbol),
            is_data: export.data,
        };
        self.bindings.push(((export.dylib, export.path), binding));
        self.bindings.len() as i64 - 1
    }

    /// The C library's `stdout` stream, which the console's output reaches.
    fn emit_c_stdout(&mut self, b: &mut SsaBuilder) -> ValueId {
        let ptr_lk = if self.target.ptr_width_bytes() == 4 {
            LoadKind::U32
        } else {
            LoadKind::I64
        };
        match self.target.std_stream(1) {
            StdStream::Data(name) => {
                if !self.extern_bindings.contains_key(name)
                    && let Some(export) = self.target.c_library_binding(name)
                {
                    let idx = self.push_binding(name, export, None, Vec::new());
                    self.extern_bindings
                        .insert(String::from(name), CCallee::Binding(idx));
                }
                let found = (self.symbols.iter()).position(|s| {
                    !s.defined_here && s.class == Token::Glo as i64 && s.name == name
                });
                let sym = found.unwrap_or_else(|| {
                    self.symbols.push(Symbol {
                        name: String::from(name),
                        class: Token::Glo as i64,
                        type_: (Ty::Char as i64) + (Ty::Ptr as i64),
                        defined_here: false,
                        is_extern_decl: true,
                        linkage: Linkage::External,
                        ..Default::default()
                    });
                    self.symbols.len() - 1
                });
                let addr = b.imm_data_extern(sym as u32);
                b.load(addr, ptr_lk)
            }
            StdStream::Array { func, offset } => {
                let ret = Some(Ty::LongLong as i64);
                let bind = self.c_binding(func, ret, Vec::new());
                let base = b.call_c(bind, Vec::new(), FpMask::EMPTY, false);
                b.binop_imm(BinOp::Add, base, offset)
            }
        }
    }

    fn ent_pc_of(pid: ProcId) -> usize {
        pid.index() + 1
    }

    fn alloc_data(&mut self, bytes: &[u8], align: usize, is_const: bool) -> i64 {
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

    /// The data offset of `s` followed by a 0 byte, one copy per distinct string.
    fn intern_string(&mut self, s: &(impl AsRef<[u8]> + ?Sized)) -> i64 {
        let s = s.as_ref();
        if let Some(&off) = self.string_cache.get(s) {
            return off;
        }
        let mut bytes = Vec::with_capacity(s.len() + 1);
        bytes.extend_from_slice(s);
        bytes.push(0);
        let off = self.alloc_data(&bytes, 1, true);
        self.string_cache.insert(s.to_vec(), off);
        off
    }

    /// Each unit emits just the referenced members of the bundled modules.
    /// Private members have module-qualified names too, so a procedure and
    /// the state it uses can come from different copies.
    fn link_once(sym: &mut Symbol, section: &str) {
        sym.linkage = Linkage::External;
        sym.link_once = true;
        sym.discardable = true;
        sym.section_name = Some(alloc::format!(".{section}.{}", sym.link_name()));
    }

    fn shared_object(&mut self, name: String, val: i64, size: usize, section: &str) {
        let mut sym = Symbol {
            name,
            class: Token::Glo as i64,
            val,
            defined_here: true,
            data_byte_size: size as i64,
            data_align: 8,
            ..Default::default()
        };
        Self::link_once(&mut sym, section);
        self.symbols.push(sym);
    }

    fn is_bundled(&self, unit: u32) -> bool {
        unit == super::stdlib::STDLIB_UNIT && !self.target.is_wasm()
    }

    fn layout_globals(&mut self) {
        for (i, g) in self.typed.globals.iter().enumerate() {
            if g.external && g.address.is_none() {
                let undefined_note = self.undefined_note(&g.name);
                self.global_externs[i] = Some(self.symbols.len() as u32);
                self.symbols.push(Symbol {
                    name: g.qualified_name.clone(),
                    asm_name: Some(g.name.clone()),
                    class: Token::Glo as i64,
                    defined_here: false,
                    is_extern_decl: true,
                    linkage: Linkage::External,
                    undefined_note,
                    ..Default::default()
                });
            }
            if g.address.is_some() || g.external {
                continue;
            }
            let ty = self.typed.types.get(self.typed.types.resolve_opaque(g.ty));
            let size = (ty.size as usize).max(1);
            let align = (self.typed.types.align_of(g.ty) as usize).max(8);
            let off = self.zero.reserve(align, size);
            self.global_offsets[i] = Some(off);
            let mut sym = Symbol {
                name: g.qualified_name.clone(),
                asm_name: Some(g.name.clone()),
                class: Token::Glo as i64,
                val: off,
                defined_here: true,
                data_byte_size: size as i64,
                data_align: align as i64,
                linkage: if g.exported {
                    Linkage::External
                } else {
                    Linkage::Internal
                },
                ..Default::default()
            };
            if self.is_bundled(g.span.unit) {
                Self::link_once(&mut sym, "bss");
            }
            (self.dwarf.object_type(&self.typed.types, g.ty)).apply_to_symbol(&mut sym);
            sym.binding.decl_file = self.files.of_unit.get(&g.span.unit).copied().unwrap_or(0);
            self.symbols.push(sym);
        }
    }

    fn layout_capture_frames(&mut self) {
        self.capture_layouts = Vec::with_capacity(self.typed.procs.len());
        for p in &self.typed.procs {
            if !p.has_capture_frame {
                self.capture_layouts.push(CaptureLayout {
                    size: 0,
                    align: 8,
                    param_offsets: alloc::vec![None; p.params.len()],
                    local_offsets: alloc::vec![None; p.locals.len()],
                });
                continue;
            }
            // Offset 0 always holds the parent's static link (8 bytes).
            let mut cur = 8u64;
            let mut frame_align = 8u64;
            let mut param_offsets = alloc::vec![None; p.params.len()];
            for (i, pv) in p.params.iter().enumerate() {
                if !pv.captured {
                    continue;
                }
                let resolved = self.typed.types.resolve_opaque(pv.ty);
                let (sz, al) = match self.typed.types.get(resolved).kind {
                    M2TypeKind::OpenArray { dims, .. } => (8 * (1 + dims as u64), 8),
                    _ if pv.is_var => (8, 8),
                    _ => {
                        let t = self.typed.types.get(resolved);
                        (t.size.max(1), self.typed.types.align_of(pv.ty))
                    }
                };
                frame_align = frame_align.max(al);
                cur = cur.next_multiple_of(al);
                param_offsets[i] = Some(cur);
                cur += sz;
            }
            let mut local_offsets = alloc::vec![None; p.locals.len()];
            for (i, lv) in p.locals.iter().enumerate() {
                if !lv.captured {
                    continue;
                }
                let resolved = self.typed.types.resolve_opaque(lv.ty);
                let sz = self.typed.types.get(resolved).size.max(1);
                let al = self.typed.types.align_of(lv.ty);
                frame_align = frame_align.max(al);
                cur = cur.next_multiple_of(al);
                local_offsets[i] = Some(cur);
                cur += sz;
            }
            cur = cur.next_multiple_of(8);
            self.capture_layouts.push(CaptureLayout {
                size: cur,
                align: frame_align,
                param_offsets,
                local_offsets,
            });
        }
    }

    fn lower_all_procs(&mut self) {
        for pid_idx in 0..self.typed.procs.len() {
            let p = &self.typed.procs[pid_idx];
            if !p.defined {
                continue;
            }
            let ent_pc = Self::ent_pc_of(p.id);
            let mut sym = Symbol {
                name: p.name.clone(),
                class: Token::Fun as i64,
                val: ent_pc as i64,
                defined_here: true,
                linkage: if p.exported || p.is_main {
                    Linkage::External
                } else {
                    Linkage::Internal
                },
                wasm_export_name: (self.target.is_wasm() && p.exported).then(|| p.name.clone()),
                ..Default::default()
            };
            if self.is_bundled(p.span.unit) {
                Self::link_once(&mut sym, "text");
            }
            self.symbols.push(sym);
            let func = self.lower_proc(p);
            self.ssa_funcs.push(func);
        }
    }

    /// Where each of `proc`'s parameters and locals lives: its offset in the
    /// capture frame when a nested procedure captures it, else stack storage
    /// of its own -- an open array's address and HIGH values, an aggregate's
    /// object, or a scalar's slot.
    fn frame_storage(
        &self,
        b: &mut SsaBuilder,
        proc: &TypedProc,
    ) -> (Vec<ParamStorage>, Vec<LocalStorage>) {
        let mut param_slots: Vec<ParamStorage> = Vec::with_capacity(proc.params.len());
        for (i, pv) in proc.params.iter().enumerate() {
            if pv.captured {
                let off = self.capture_layouts[proc.id.index()].param_offsets[i]
                    .expect("captured param offset");
                param_slots.push(ParamStorage::Captured(off));
                continue;
            }
            let resolved = self.typed.types.resolve_opaque(pv.ty);
            match self.typed.types.get(resolved).kind {
                M2TypeKind::OpenArray { dims, .. } => {
                    let ptr_slot = b.alloc_synthetic_local();
                    let mut high_slots = Vec::with_capacity(dims as usize);
                    for _ in 0..dims {
                        high_slots.push(b.alloc_synthetic_local());
                    }
                    param_slots.push(ParamStorage::OpenArray {
                        ptr_slot,
                        high_slots,
                    });
                }
                _ if pv.is_var => {
                    param_slots.push(ParamStorage::Scalar(b.alloc_synthetic_local()));
                }
                _ if self.typed.types.is_aggregate(resolved) => {
                    let t = self.typed.types.get(resolved);
                    let slot = b.alloc_synthetic_struct(t.size as i64, t.align as i64);
                    param_slots.push(ParamStorage::Aggregate(slot));
                }
                _ => {
                    param_slots.push(ParamStorage::Scalar(b.alloc_synthetic_local()));
                }
            }
        }

        let mut local_slots: Vec<LocalStorage> = Vec::with_capacity(proc.locals.len());
        for (i, lv) in proc.locals.iter().enumerate() {
            if lv.captured {
                let off = self.capture_layouts[proc.id.index()].local_offsets[i]
                    .expect("captured local offset");
                local_slots.push(LocalStorage::Captured(off));
                continue;
            }
            let resolved = self.typed.types.resolve_opaque(lv.ty);
            let align = self.typed.types.align_of(lv.ty) as i64;
            if self.typed.types.is_aggregate(resolved) {
                let t = self.typed.types.get(resolved);
                let slot = b.alloc_synthetic_struct(t.size as i64, align);
                local_slots.push(LocalStorage::Aggregate(slot));
            } else if align > 8 {
                local_slots.push(LocalStorage::Scalar(b.alloc_synthetic_struct(8, align)));
            } else {
                local_slots.push(LocalStorage::Scalar(b.alloc_synthetic_local()));
            }
        }

        (param_slots, local_slots)
    }

    /// Record where each aggregate parameter passed as its bytes lands: its
    /// own slot, or for a captured one a slot copied to the capture frame.
    fn param_landing(
        &self,
        b: &mut SsaBuilder,
        proc: &TypedProc,
        abi: &AbiSig,
        param_slots: &[ParamStorage],
    ) -> Landing {
        let types = &self.typed.types;
        let n = abi.params.len();
        let mut idx = usize::from(abi.ret_out_ptr()) + usize::from(proc.needs_static_link);
        let (mut aggs, mut locals) = (alloc::vec![None; n], alloc::vec![0i64; n]);
        let mut landing = Landing {
            plan: alloc::vec![None; n],
            slots: Vec::new(),
        };
        for (pv, storage) in proc.params.iter().zip(param_slots) {
            let (i, t) = (idx, types.get(types.resolve_opaque(pv.ty)));
            idx += match t.kind {
                M2TypeKind::OpenArray { dims, .. } => 1 + dims as usize,
                _ => 1,
            };
            let Some(AggArg::Bytes(desc)) = &abi.params[i].agg else {
                continue;
            };
            let slot = match *storage {
                ParamStorage::Aggregate(slot) => slot,
                _ => {
                    let slot = b.alloc_synthetic_struct(t.size as i64, t.align as i64);
                    landing.slots.push((i, slot));
                    slot
                }
            };
            landing.plan[i] = Some(ArgAgg::new(desc, self.target.abi()));
            aggs[i] = Some(b.intern_agg_desc(desc.clone()));
            locals[i] = slot;
        }
        if aggs.iter().any(Option::is_some) {
            b.set_param_aggs(aggs, locals);
        }
        landing
    }

    fn lower_proc(&mut self, proc: &'a TypedProc) -> FunctionSsa {
        let ent_pc = Self::ent_pc_of(proc.id);
        let main_takes_args = proc.is_main && self.args_state.is_some();
        let abi = if main_takes_args {
            let sig = ProcSig {
                params: alloc::vec![
                    ParamSig {
                        is_var: false,
                        allow_nil: false,
                        ty: self.typed.types.ty_integer,
                    },
                    ParamSig {
                        is_var: false,
                        allow_nil: false,
                        ty: self.typed.types.ty_address,
                    },
                ],
                return_type: Some(self.typed.types.ty_integer),
                optional_result: false,
            };
            build_sig_abi(&self.typed.types, &self.abi, &sig, false)
        } else {
            build_proc_abi(&self.typed.types, &self.abi, proc)
        };
        let mut b = SsaBuilder::new(ent_pc, abi.params.len(), false);
        b.set_name(proc.name.clone());
        b.set_conv(CallConv::Target);
        b.set_end_pc(ent_pc + 1);
        b.set_ret_is_fp(abi.ret_is_fp);
        if let Some(tag) = abi.ret_c5_tag {
            b.set_ret_type_tag(tag, self.target);
        }
        abi.mark_result(&mut b);
        for (i, ap) in abi.params.iter().enumerate() {
            if ap.is_fp {
                b.mark_param_fp(i);
            }
        }
        b.set_param_widths(abi.widths);
        if !abi.extra_widths.is_empty() {
            b.set_extra_param_widths(abi.extra_widths.clone());
        }

        let needs_alloca = proc.params.iter().any(|p| {
            !p.is_var
                && matches!(
                    self.typed
                        .types
                        .get(self.typed.types.resolve_opaque(p.ty))
                        .kind,
                    M2TypeKind::OpenArray { .. }
                )
        });
        let alloca_slot = if needs_alloca {
            b.alloc_synthetic_local()
        } else {
            0
        };
        b.alloca_init(alloca_slot);

        let static_link_slot = if proc.needs_static_link {
            Some(b.alloc_synthetic_local())
        } else {
            None
        };
        let ret_out_slot = abi.ret_out_ptr().then(|| b.alloc_synthetic_local());
        let ret_slot = abi.ret_agg().map(|d| {
            let t = self
                .typed
                .types
                .get(self.typed.types.resolve_opaque(proc.return_type.unwrap()));
            b.alloc_synthetic_struct(t.size.max(u64::from(d.size)) as i64, t.align as i64)
        });

        let capture_frame_slot = if proc.has_capture_frame {
            let layout = &self.capture_layouts[proc.id.index()];
            Some(b.alloc_synthetic_struct(layout.size as i64, layout.align as i64))
        } else {
            None
        };

        let (param_slots, local_slots) = self.frame_storage(&mut b, proc);

        let proc_file = self
            .files
            .of_unit
            .get(&proc.span.unit)
            .copied()
            .unwrap_or(0);
        self.dwarf.record_proc_variables(
            &self.typed.types,
            proc,
            ent_pc,
            proc_file,
            capture_frame_slot,
            &param_slots,
            &local_slots,
            &mut self.variables,
        );

        // Read all incoming ABI parameters into SSA values before any entry copies.
        b.set_split_modulo(true);
        let landing = self.param_landing(&mut b, proc, &abi, &param_slots);
        let plan = plan_param_regs_aggs(
            abi.params.len(),
            &abi.fp_mask,
            self.target.abi(),
            &landing.plan,
            abi.widths,
        );
        // Emit all register-passed ParamRefs before any stack LoadLocals so
        // entry_read_run stays contiguous and no incoming register is clobbered.
        let is_wasm = self.target.is_wasm();
        let mut incoming: Vec<Option<ValueId>> = alloc::vec![None; abi.params.len()];
        for (i, ap) in abi.params.iter().enumerate() {
            if ap.agg.is_some() {
                continue;
            }
            if is_wasm {
                let v = b.param_ref(i as u32, ap.load);
                incoming[i] = Some(if ap.is_f32 { b.mark_f32(v) } else { v });
                continue;
            }
            match plan.placements.get(i) {
                Some(ArgPlacement::IntReg(_)) => {
                    let ref_kind = match ap.load {
                        k @ (LoadKind::I8 | LoadKind::I16 | LoadKind::I32) => k,
                        _ => LoadKind::I64,
                    };
                    incoming[i] = Some(b.param_ref(i as u32, ref_kind));
                }
                Some(ArgPlacement::FpReg(_)) => {
                    let v = b.param_ref(i as u32, ap.load);
                    incoming[i] = Some(if ap.is_f32 { b.mark_f32(v) } else { v });
                }
                _ => {}
            }
        }
        for (i, ap) in abi.params.iter().enumerate() {
            if incoming[i].is_none() && !matches!(ap.agg, Some(AggArg::Bytes(_))) {
                let v = b.load_local(2 + i as i64, ap.load);
                incoming[i] = Some(if ap.is_f32 { b.mark_f32(v) } else { v });
            }
        }
        for &(i, slot) in &landing.slots {
            incoming[i] = Some(b.local_addr(slot));
        }
        // An aggregate passed as its bytes has no incoming value unless captured.
        let arg = |i: usize| incoming[i].expect("incoming parameter");

        // Home incoming parameters into their stack / capture-frame slots.
        let mut arg_idx = 0usize;
        if let Some(ro_slot) = ret_out_slot {
            let ro = arg(arg_idx);
            arg_idx += 1;
            b.store_local(ro_slot, ro, StoreKind::I64);
        }
        if let Some(sl_slot) = static_link_slot {
            let sl = arg(arg_idx);
            arg_idx += 1;
            b.store_local(sl_slot, sl, StoreKind::I64);
            if let Some(cf_slot) = capture_frame_slot {
                let cf_addr = b.local_addr(cf_slot);
                b.store(cf_addr, sl, StoreKind::I64);
            }
        } else if let Some(cf_slot) = capture_frame_slot {
            let cf_addr = b.local_addr(cf_slot);
            let zero = b.imm(0);
            b.store(cf_addr, zero, StoreKind::I64);
        }

        for (i, pv) in proc.params.iter().enumerate() {
            let resolved = self.typed.types.resolve_opaque(pv.ty);
            match self.typed.types.get(resolved).kind {
                M2TypeKind::OpenArray { dims, elem } => {
                    let mut ptr_val = arg(arg_idx);
                    arg_idx += 1;
                    let mut highs = Vec::with_capacity(dims as usize);
                    for _ in 0..dims {
                        highs.push(arg(arg_idx));
                        arg_idx += 1;
                    }
                    // Copy value open array onto dynamic stack storage.
                    if !pv.is_var {
                        let elem_t = self.typed.types.get(self.typed.types.resolve_opaque(elem));
                        let stride = elem_t.size.next_multiple_of(elem_t.align.max(1));
                        let mut total = b.imm(stride as i64);
                        for &h in &highs {
                            let cnt = b.binop_imm(BinOp::Add, h, 1);
                            total = b.binop(BinOp::Mul, total, cnt);
                        }
                        let dst = b.intrinsic(Intrinsic::Alloca as i64, alloc::vec![total]);
                        emit_runtime_copy(&mut b, dst, ptr_val, total);
                        ptr_val = dst;
                    }
                    match &param_slots[i] {
                        ParamStorage::OpenArray {
                            ptr_slot,
                            high_slots,
                        } => {
                            b.store_local(*ptr_slot, ptr_val, StoreKind::I64);
                            for (&hs, &hv) in high_slots.iter().zip(&highs) {
                                b.store_local(hs, hv, StoreKind::I64);
                            }
                        }
                        ParamStorage::Captured(off) => {
                            let cf = b.local_addr(capture_frame_slot.unwrap());
                            let p_addr = b.binop_imm(BinOp::Add, cf, *off as i64);
                            b.store(p_addr, ptr_val, StoreKind::I64);
                            for (d, &hv) in highs.iter().enumerate() {
                                let h_addr =
                                    b.binop_imm(BinOp::Add, cf, (*off + 8 * (1 + d as u64)) as i64);
                                b.store(h_addr, hv, StoreKind::I64);
                            }
                        }
                        _ => unreachable!(),
                    }
                }
                _ if pv.is_var => {
                    let ptr_val = arg(arg_idx);
                    arg_idx += 1;
                    match param_slots[i] {
                        ParamStorage::Scalar(slot) => {
                            b.store_local(slot, ptr_val, StoreKind::I64);
                        }
                        ParamStorage::Captured(off) => {
                            let cf = b.local_addr(capture_frame_slot.unwrap());
                            let addr = b.binop_imm(BinOp::Add, cf, off as i64);
                            b.store(addr, ptr_val, StoreKind::I64);
                        }
                        _ => unreachable!(),
                    }
                }
                _ if self.typed.types.is_aggregate(resolved) => {
                    let ai = arg_idx;
                    let form = &abi.params[ai].agg;
                    arg_idx += 1;
                    let t = self.typed.types.get(resolved);
                    let dst_addr = match param_slots[i] {
                        ParamStorage::Aggregate(_) if matches!(form, Some(AggArg::Bytes(_))) => {
                            continue;
                        }
                        ParamStorage::Aggregate(slot) => {
                            if matches!(form, Some(AggArg::Copy)) {
                                b.add_owned_param(crate::c5::ir::OwnedParam {
                                    base: slot,
                                    cells: (t.size as i64 + 7) / 8,
                                    cell: 2 + ai as i64,
                                    align: if t.align < 8 { t.align as u8 } else { 0 },
                                });
                            }
                            b.local_addr(slot)
                        }
                        ParamStorage::Captured(off) => {
                            let cf = b.local_addr(capture_frame_slot.unwrap());
                            b.binop_imm(BinOp::Add, cf, off as i64)
                        }
                        _ => unreachable!(),
                    };
                    b.mcpy(dst_addr, arg(ai), t.size as i64, t.align.max(1) as u32);
                }
                _ => {
                    let val = arg(arg_idx);
                    let sk = abi.params[arg_idx].store;
                    arg_idx += 1;
                    match param_slots[i] {
                        ParamStorage::Scalar(slot) => {
                            b.store_local(slot, val, sk);
                        }
                        ParamStorage::Captured(off) => {
                            let cf = b.local_addr(capture_frame_slot.unwrap());
                            let addr = b.binop_imm(BinOp::Add, cf, off as i64);
                            b.store(addr, val, sk);
                        }
                        _ => unreachable!(),
                    }
                }
            }
        }

        if main_takes_args && let Some(args_off) = self.args_state {
            let argc_addr = b.imm_data(args_off.argc);
            b.store(argc_addr, arg(0), StoreKind::I32);
            let argv_addr = b.imm_data(args_off.argv);
            let ptr_sk = if self.target.ptr_width_bytes() == 4 {
                StoreKind::I32
            } else {
                StoreKind::I64
            };
            b.store(argv_addr, arg(1), ptr_sk);
        }

        let exc_state = self.exc_state;
        let (body_start, except_block, raw_unwind) = if exc_state.is_some() {
            let bs = b.new_block();
            let ex = proc.except_body.as_ref().map(|_| b.new_block());
            let uw = b.new_block();
            (Some(bs), ex, Some(uw))
        } else {
            (None, None, None)
        };

        let saved_prot_slot = if proc.module_priority.is_some() && self.prot_level.is_some() {
            let slot = b.alloc_synthetic_local();
            if let Some(off) = self.prot_level {
                let prot_addr = b.imm_data(off);
                let old_prot = b.load(prot_addr, LoadKind::I32);
                b.store_local(slot, old_prot, StoreKind::I32);
            }
            Some(slot)
        } else {
            None
        };

        let main_exit = if proc.is_main {
            let slot = b.alloc_synthetic_local();
            let zero = b.imm(0);
            b.store_local(slot, zero, StoreKind::I32);
            let fini_block = b.new_block();
            for &init_pid in &self.typed.init_procs {
                let pc = Self::ent_pc_of(init_pid);
                let c = b.call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
                b.set_call_ret_type_tag(c, Some(crate::c5::types::void_ty()));
                if let Some(es) = exc_state {
                    let act_addr = b.imm_data(es.active);
                    let act = b.load(act_addr, LoadKind::U8);
                    let next = b.new_block();
                    let target = except_block.unwrap_or_else(|| raw_unwind.unwrap());
                    b.branch_nonzero(act, target, next);
                    b.switch_to(next);
                }
            }
            Some((slot, fini_block))
        } else {
            None
        };

        let saved_exc_slots = if proc.except_body.is_some() && exc_state.is_some() {
            let handling = b.alloc_synthetic_local();
            let source = b.alloc_synthetic_local();
            let number = b.alloc_synthetic_local();
            let msg = b.alloc_synthetic_struct(256, 8);
            Some((handling, source, number, msg))
        } else {
            None
        };

        let mut fgen = FuncIrGen {
            module: self,
            proc,
            b: &mut b,
            static_link_slot,
            ret_out_slot,
            ret_slot,
            capture_frame_slot,
            param_slots,
            local_slots,
            loop_exits: Vec::new(),
            main_exit,
            body_start,
            except_block,
            raw_unwind,
            in_except: false,
            saved_prot_slot,
            saved_exc_slots,
        };

        fgen.guard_module_body();

        if let (Some(prio), Some(slot), Some(off)) = (
            proc.module_priority,
            saved_prot_slot,
            fgen.module.prot_level,
        ) {
            let prot_addr = fgen.b.imm_data(off);
            let old_prot = fgen.b.load(prot_addr, LoadKind::I32);
            fgen.b.store_local(slot, old_prot, StoreKind::I32);
            if fgen.module.runtime_checks {
                let ok = fgen.b.binop_imm(BinOp::Le, old_prot, prio);
                let trap_blk = fgen.b.new_block();
                let ok_blk = fgen.b.new_block();
                fgen.b.branch_zero(ok, trap_blk, ok_blk);
                fgen.b.switch_to(trap_blk);
                fgen.in_except = true;
                fgen.emit_runtime_trap(11, "protection level lowered on module entry");
                fgen.in_except = false;
                fgen.b.switch_to(ok_blk);
            }
            let new_p = fgen.b.imm(prio);
            let prot_addr2 = fgen.b.imm_data(off);
            fgen.b.store(prot_addr2, new_p, StoreKind::I32);
        }

        if fgen.saved_exc_slots.is_some() {
            fgen.emit_save_outer_exc();
        }
        if let Some(bs) = body_start {
            fgen.b.jmp(bs);
            fgen.b.switch_to(bs);
        }

        fgen.emit_stmts(&proc.body);

        if fgen.b.is_block_open()
            && !proc.is_main
            && proc.return_type.is_some()
            && fgen.module.runtime_checks
        {
            fgen.emit_runtime_trap(4, "function returned without value");
        }

        if let Some((exit_slot, fini_block)) = main_exit {
            if fgen.b.is_block_open() {
                fgen.b.jmp(fini_block);
            }
            if let (Some(ex_stmts), Some(ex_blk), Some(uw)) =
                (&proc.except_body, except_block, raw_unwind)
            {
                fgen.emit_except_block(ex_blk, ex_stmts, uw);
            }
            if let Some(uw) = raw_unwind {
                fgen.b.switch_to(uw);
                if !fgen.module.hosted {
                    fgen.emit_trap();
                } else {
                    if let Some(es) = exc_state {
                        let text = fgen.b.imm_data(es.msg);
                        fgen.emit_stderr_note("uncaught exception: ", text);
                        let z = fgen.b.imm(0);
                        let a = fgen.b.imm_data(es.active);
                        fgen.b.store(a, z, StoreKind::I8);
                        let h = fgen.b.imm_data(es.handling);
                        fgen.b.store(h, z, StoreKind::I8);
                    }
                    let one = fgen.b.imm(1);
                    fgen.b.store_local(exit_slot, one, StoreKind::I32);
                    fgen.b.jmp(fini_block);
                }
            }
            fgen.b.switch_to(fini_block);
            fgen.emit_restore_prot();
            fgen.emit_run_finally_procs(Some(exit_slot));
            let code = fgen.b.load_local(exit_slot, LoadKind::I32);
            fgen.b.return_(code);
        } else {
            if fgen.b.is_block_open() {
                fgen.emit_restore_prot();
                fgen.return_default(abi.ret_is_f32);
            }
            if let (Some(ex_stmts), Some(ex_blk), Some(uw)) =
                (&proc.except_body, except_block, raw_unwind)
            {
                fgen.emit_except_block(ex_blk, ex_stmts, uw);
            }
            if let Some(uw) = raw_unwind {
                fgen.b.switch_to(uw);
                fgen.emit_restore_prot();
                fgen.return_default(abi.ret_is_f32);
            }
        }

        b.close_dead_blocks();
        b.place_region_members();
        b.finish()
    }

    fn finish(self) -> Program {
        let (entry_pc, entry_name, init_funcs) = match self.typed.main_proc {
            Some(mp) => (Self::ent_pc_of(mp), Some(String::from("main")), Vec::new()),
            None => {
                let mut ifs = Vec::new();
                for &pid in &self.typed.init_procs {
                    ifs.push(crate::c5::program::InitFunc {
                        name: self.typed.procs[pid.index()].name.clone(),
                        ent_pc: Self::ent_pc_of(pid),
                        priority: None,
                        is_destructor: false,
                    });
                }
                for &pid in &self.typed.finally_procs {
                    ifs.push(crate::c5::program::InitFunc {
                        name: self.typed.procs[pid.index()].name.clone(),
                        ent_pc: Self::ent_pc_of(pid),
                        priority: None,
                        is_destructor: true,
                    });
                }
                (0, None, ifs)
            }
        };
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
        let mut program = Program {
            target: self.target,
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
            data_align: self
                .data_align_marks
                .iter()
                .map(|&(_, a)| a as usize)
                .max()
                .unwrap_or(8)
                .max(8),
            image_align_error: None,
            data_ro_len: 0,
            data_relro_len: 0,
            zero_fill_len: 0,
            data_object_starts: self.data_object_starts,
            const_data_ranges: self.const_data_ranges,
            data_pad_ranges: self.data_pad_ranges,
            data_align_marks: self.data_align_marks,
            entry_pc,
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
            weak_refs_by_name: false,
            interposable_refs: false,
            no_plt_calls: false,
            fp_contract_fast: false,
            tls_data_relocs: Vec::new(),
            tls_extern_data_relocs: Vec::new(),
            tls_code_relocs: Vec::new(),
            exports: Vec::new(),
            exported_objects: Vec::new(),
            dylibs,
            dllmain_pc: None,
            source_files: self.files.table,
            dwarf_language: crate::c5::program::DW_LANG_C99,
            debug_names: alloc::collections::BTreeMap::new(),
            source_path: self.files.path,
            variables: self.variables,
            structs: self.dwarf.structs,
            typedefs: Vec::new(),
            prototypes: Vec::new(),
            zig_translation: String::new(),
            enums: self.dwarf.enums,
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
            bodies: crate::c5::codegen::ssa::bodies::Bodies::new(
                crate::c5::codegen::ssa::bodies::SsaBodies(self.ssa_funcs),
            ),
            symbols: self.symbols,
            extern_function_imports: self.extern_function_imports,
            init_funcs,
            function_aliases: Vec::new(),
        };
        program.place_zero_region(self.zero);
        program
    }
}

#[derive(Debug, Clone)]
pub(super) enum ParamStorage {
    Scalar(i64),
    Aggregate(i64),
    OpenArray { ptr_slot: i64, high_slots: Vec<i64> },
    Captured(u64),
}

#[derive(Debug, Clone)]
pub(super) enum LocalStorage {
    Scalar(i64),
    Aggregate(i64),
    Captured(u64),
}

/// The aggregate parameters passed as their bytes: their placement for the
/// argument planner, and the landing slots of the captured ones.
struct Landing {
    plan: Vec<Option<ArgAgg>>,
    slots: Vec<(usize, i64)>,
}

struct FuncIrGen<'m, 'a, 'b> {
    module: &'m mut ModuleIrGen<'a>,
    proc: &'a TypedProc,
    b: &'b mut SsaBuilder,
    static_link_slot: Option<i64>,
    ret_out_slot: Option<i64>,
    /// The result's storage when it returns in registers or through the
    /// indirect-result register.
    ret_slot: Option<i64>,
    capture_frame_slot: Option<i64>,
    param_slots: Vec<ParamStorage>,
    local_slots: Vec<LocalStorage>,
    loop_exits: Vec<BlockId>,
    main_exit: Option<(i64, BlockId)>,
    body_start: Option<BlockId>,
    except_block: Option<BlockId>,
    raw_unwind: Option<BlockId>,
    in_except: bool,
    saved_prot_slot: Option<i64>,
    saved_exc_slots: Option<(i64, i64, i64, i64)>,
}

impl<'m, 'a, 'b> FuncIrGen<'m, 'a, 'b> {
    fn types(&self) -> &'a TypeTable {
        &self.module.typed.types
    }

    /// Several objects may put the same module body into their startup
    /// lists. Its shared flag makes the first importer run it exactly once.
    fn guard_module_body(&mut self) {
        let finalizer = self.module.typed.finally_procs.contains(&self.proc.id);
        let bundled = self.module.is_bundled(self.proc.span.unit);
        if finalizer || (bundled && self.module.typed.init_procs.contains(&self.proc.id)) {
            let ran_off = if bundled {
                let off = self.module.zero.reserve(8, 1);
                self.module
                    .shared_object(alloc::format!("{}ed", self.proc.name), off, 1, "bss");
                off
            } else {
                self.module.alloc_data(&[0u8], 1, false)
            };
            let r_addr = self.b.imm_data(ran_off);
            let already = self.b.load(r_addr, LoadKind::U8);
            let skip_blk = self.b.new_block();
            let run_blk = self.b.new_block();
            self.b.branch_nonzero(already, skip_blk, run_blk);
            self.b.switch_to(skip_blk);
            self.b.return_none();
            self.b.switch_to(run_blk);
            let one = self.b.imm(1);
            let r_addr2 = self.b.imm_data(ran_off);
            self.b.store(r_addr2, one, StoreKind::I8);
        }
        if finalizer {
            let one = self.b.imm(1);
            if let Some(ts) = self.module.term_state {
                let t_addr = self.b.imm_data(ts.terminating);
                self.b.store(t_addr, one, StoreKind::I8);
            }
            if let Some(off) = self.module.prot_level {
                let z = self.b.imm(0);
                let paddr = self.b.imm_data(off);
                self.b.store(paddr, z, StoreKind::I32);
            }
        }
    }

    /// Leave without a computed value: an aggregate result returns its
    /// address, a scalar one zero.
    fn return_default(&mut self, ret_is_f32: bool) {
        if let Some(addr) = self.aggregate_result() {
            self.b.return_(addr);
        } else if self.proc.return_type.is_some() {
            let zero = if ret_is_f32 {
                self.b.imm_f32(0)
            } else {
                self.b.imm(0)
            };
            self.b.return_(zero);
        } else {
            self.b.return_none();
        }
    }

    /// The address an aggregate result is built at, which the procedure
    /// returns: the caller's result pointer or the result's own storage.
    fn aggregate_result(&mut self) -> Option<ValueId> {
        if let Some(slot) = self.ret_slot {
            return Some(self.b.local_addr(slot));
        }
        let ro_slot = self.ret_out_slot?;
        Some(self.b.load_local(ro_slot, LoadKind::I64))
    }

    fn emit_restore_prot(&mut self) {
        if let (Some(slot), Some(off)) = (self.saved_prot_slot, self.module.prot_level) {
            let old = self.b.load_local(slot, LoadKind::I32);
            let addr = self.b.imm_data(off);
            self.b.store(addr, old, StoreKind::I32);
        }
    }

    fn emit_save_outer_exc(&mut self) {
        let (Some(es), Some((sh, ss, sn, sm))) = (self.module.exc_state, self.saved_exc_slots)
        else {
            return;
        };
        let h_addr = self.b.imm_data(es.handling);
        let h = self.b.load(h_addr, LoadKind::U8);
        self.b.store_local(sh, h, StoreKind::I8);
        let s_addr = self.b.imm_data(es.source);
        let s = self.b.load(s_addr, LoadKind::I32);
        self.b.store_local(ss, s, StoreKind::I32);
        let n_addr = self.b.imm_data(es.number);
        let n = self.b.load(n_addr, LoadKind::I32);
        self.b.store_local(sn, n, StoreKind::I32);
        let msg_src = self.b.imm_data(es.msg);
        let msg_dst = self.b.local_addr(sm);
        self.b.mcpy(msg_dst, msg_src, 256, 8);
    }

    fn emit_restore_outer_exc(&mut self) {
        let Some(es) = self.module.exc_state else {
            return;
        };
        if let Some((sh, ss, sn, sm)) = self.saved_exc_slots {
            let h = self.b.load_local(sh, LoadKind::U8);
            let h_addr = self.b.imm_data(es.handling);
            self.b.store(h_addr, h, StoreKind::I8);
            let restore_blk = self.b.new_block();
            let done_blk = self.b.new_block();
            self.b.branch_zero(h, done_blk, restore_blk);
            self.b.switch_to(restore_blk);
            let s = self.b.load_local(ss, LoadKind::I32);
            let s_addr = self.b.imm_data(es.source);
            self.b.store(s_addr, s, StoreKind::I32);
            let n = self.b.load_local(sn, LoadKind::I32);
            let n_addr = self.b.imm_data(es.number);
            self.b.store(n_addr, n, StoreKind::I32);
            let msg_src = self.b.local_addr(sm);
            let msg_dst = self.b.imm_data(es.msg);
            self.b.mcpy(msg_dst, msg_src, 256, 8);
            self.b.jmp(done_blk);
            self.b.switch_to(done_blk);
        } else {
            let z = self.b.imm(0);
            let h = self.b.imm_data(es.handling);
            self.b.store(h, z, StoreKind::I8);
        }
    }

    fn emit_except_block(&mut self, ex_blk: BlockId, ex_stmts: &[TypedStmt], uw: BlockId) {
        let Some(es) = self.module.exc_state else {
            return;
        };
        self.b.switch_to(ex_blk);
        let z = self.b.imm(0);
        let act_addr = self.b.imm_data(es.active);
        self.b.store(act_addr, z, StoreKind::I8);
        let one = self.b.imm(1);
        let h_addr = self.b.imm_data(es.handling);
        self.b.store(h_addr, one, StoreKind::I8);
        self.in_except = true;
        self.emit_stmts(ex_stmts);
        self.in_except = false;
        if self.b.is_block_open() {
            let z2 = self.b.imm(0);
            let h2 = self.b.imm_data(es.handling);
            self.b.store(h2, z2, StoreKind::I8);
            let o2 = self.b.imm(1);
            let a2 = self.b.imm_data(es.active);
            self.b.store(a2, o2, StoreKind::I8);
            self.b.jmp(uw);
        }
    }

    fn emit_run_finally_procs(&mut self, exit_slot: Option<i64>) {
        if let Some(off) = self.module.prot_level {
            let z = self.b.imm(0);
            let paddr = self.b.imm_data(off);
            self.b.store(paddr, z, StoreKind::I32);
        }
        let Some(ts) = self.module.term_state else {
            return;
        };
        let t_addr = self.b.imm_data(ts.terminating);
        let already = self.b.load(t_addr, LoadKind::U8);
        let run_blk = self.b.new_block();
        let done_blk = self.b.new_block();
        self.b.branch_nonzero(already, done_blk, run_blk);
        self.b.switch_to(run_blk);
        let one = self.b.imm(1);
        let t_addr2 = self.b.imm_data(ts.terminating);
        self.b.store(t_addr2, one, StoreKind::I8);
        for &fin_pid in self.module.typed.finally_procs.iter().rev() {
            let pc = ModuleIrGen::ent_pc_of(fin_pid);
            let c = self
                .b
                .call(pc, Vec::new(), 0, false, FpMask::EMPTY, CallConv::Target);
            self.b
                .set_call_ret_type_tag(c, Some(crate::c5::types::void_ty()));
            if let Some(es) = self.module.exc_state {
                let a_addr = self.b.imm_data(es.active);
                let act = self.b.load(a_addr, LoadKind::U8);
                let clear_blk = self.b.new_block();
                let next_blk = self.b.new_block();
                self.b.branch_zero(act, next_blk, clear_blk);
                self.b.switch_to(clear_blk);
                let z = self.b.imm(0);
                let a_addr2 = self.b.imm_data(es.active);
                self.b.store(a_addr2, z, StoreKind::I8);
                let h_addr = self.b.imm_data(es.handling);
                self.b.store(h_addr, z, StoreKind::I8);
                if let Some(slot) = exit_slot {
                    let err_code = self.b.imm(1);
                    self.b.store_local(slot, err_code, StoreKind::I32);
                }
                self.b.jmp(next_blk);
                self.b.switch_to(next_blk);
            }
        }
        self.b.jmp(done_blk);
        self.b.switch_to(done_blk);
    }

    /// Write `prefix`, the NUL-terminated text at `text` and a newline to
    /// the standard error stream.
    fn emit_stderr_note(&mut self, prefix: &str, text: ValueId) {
        let write = self.module.ensure_extern_binding(ExternPrim::WriteFd);
        let strlen = self.module.ensure_extern_binding(ExternPrim::StrLen);
        let ptr_w = self.module.target.ptr_width_bytes() as u32;
        let put = |this: &mut Self, at: ValueId, len: ValueId| {
            let fd = this.b.imm(2);
            let call = this
                .b
                .call_c(write, alloc::vec![fd, at, len], FpMask::EMPTY, false);
            let mut widths = ArgWidths::default();
            widths.set(0, 4);
            widths.set(1, ptr_w);
            widths.set(2, ptr_w);
            this.b.set_call_arg_widths(call, widths);
            let low = if ptr_w == 4 { 0b111 } else { 0b001 };
            this.b.set_call_low_word_args(call, low);
        };
        let p_off = self.module.intern_string(prefix);
        let p = self.b.imm_data(p_off);
        let p_len = self.b.imm(prefix.len() as i64);
        put(self, p, p_len);
        let len = self
            .b
            .call_c(strlen, alloc::vec![text], FpMask::EMPTY, false);
        let mut sl_w = ArgWidths::default();
        sl_w.set(0, ptr_w);
        self.b.set_call_arg_widths(len, sl_w);
        if ptr_w == 4 {
            self.b.set_call_low_word_args(len, 1);
        }
        put(self, text, len);
        let nl_off = self.module.intern_string("\n");
        let nl = self.b.imm_data(nl_off);
        let one = self.b.imm(1);
        put(self, nl, one);
    }

    /// End the program where no C library reports or exits: the target's
    /// trap instruction (`ud2`, `brk`).
    fn emit_trap(&mut self) {
        self.b.intrinsic(Intrinsic::Trap as i64, Vec::new());
        self.b.unreachable();
    }

    /// `exit(code)` through the C library, or a trap in an image without one.
    fn emit_libc_exit(&mut self, code: ValueId) {
        if !self.module.hosted {
            return self.emit_trap();
        }
        let idx = self.module.ensure_extern_binding(ExternPrim::Exit);
        let call = self.b.call_c(idx, alloc::vec![code], FpMask::EMPTY, false);
        let mut widths = ArgWidths::default();
        widths.set(0, 4);
        self.b.set_call_arg_widths(call, widths);
        self.b.set_call_low_word_args(call, 1);
        self.b.unreachable();
    }

    fn unwind_target(&self) -> Option<BlockId> {
        if self.in_except {
            self.raw_unwind
        } else {
            self.except_block.or(self.raw_unwind)
        }
    }

    fn emit_exc_check(&mut self) {
        if let (Some(es), Some(target)) = (self.module.exc_state, self.unwind_target()) {
            let act_addr = self.b.imm_data(es.active);
            let act = self.b.load(act_addr, LoadKind::U8);
            let cont = self.b.new_block();
            self.b.branch_nonzero(act, target, cont);
            self.b.switch_to(cont);
        }
    }

    /// Raises exception `num` of source `src` with the message of `msg_len`
    /// bytes at `msg_ptr`, as EXCEPTIONS.RAISE does.
    fn emit_exc_raise(
        &mut self,
        src: ValueId,
        num: ValueId,
        msg_ptr: ValueId,
        msg_len: ValueId,
    ) -> ValueId {
        let es = self.module.exc_state.expect("exc state");
        let one = self.b.imm(1);
        let zero = self.b.imm(0);
        let act_addr = self.b.imm_data(es.active);
        self.b.store(act_addr, one, StoreKind::I8);
        let h_addr = self.b.imm_data(es.handling);
        self.b.store(h_addr, zero, StoreKind::I8);
        let s_addr = self.b.imm_data(es.source);
        self.b.store(s_addr, src, StoreKind::I32);
        let n_addr = self.b.imm_data(es.number);
        self.b.store(n_addr, num, StoreKind::I32);
        let dst_msg = self.b.imm_data(es.msg);
        self.emit_copy_cstr_bounded(dst_msg, msg_ptr, msg_len, 256);
        self.emit_exc_check();
        self.b.imm(0)
    }

    fn emit_runtime_trap(&mut self, m2_exc_num: u32, msg: &str) {
        if let (Some(es), Some(target)) = (self.module.exc_state, self.unwind_target()) {
            let one = self.b.imm(1);
            let zero = self.b.imm(0);
            let act_addr = self.b.imm_data(es.active);
            self.b.store(act_addr, one, StoreKind::I8);
            let h_addr = self.b.imm_data(es.handling);
            self.b.store(h_addr, zero, StoreKind::I8);
            let src_addr = self.b.imm_data(es.source);
            let src = self.b.imm(M2_EXC_SOURCE as i64);
            self.b.store(src_addr, src, StoreKind::I32);
            let num_val = self.b.imm(m2_exc_num as i64);
            let num_addr = self.b.imm_data(es.number);
            self.b.store(num_addr, num_val, StoreKind::I32);
            let msg_src_off = self.module.intern_string(msg);
            let msg_src = self.b.imm_data(msg_src_off);
            let msg_dst = self.b.imm_data(es.msg);
            let copy_len = (msg.len() + 1).min(256) as i64;
            self.b.mcpy(msg_dst, msg_src, copy_len, 1);
            if msg.len() >= 256 {
                let end_addr = self.b.binop_imm(BinOp::Add, msg_dst, 255);
                let nul = self.b.imm(0);
                self.b.store(end_addr, nul, StoreKind::I8);
            }
            self.b.jmp(target);
        } else if !self.module.hosted {
            self.emit_trap();
        } else {
            let msg_off = self.module.intern_string(msg);
            let text = self.b.imm_data(msg_off);
            self.emit_stderr_note("uncaught exception: ", text);
            if let Some((exit_slot, fini_block)) = self.main_exit {
                let one = self.b.imm(1);
                self.b.store_local(exit_slot, one, StoreKind::I32);
                self.b.jmp(fini_block);
            } else {
                self.emit_run_finally_procs(None);
                let one = self.b.imm(1);
                self.emit_libc_exit(one);
            }
        }
    }

    fn emit_guard(&mut self, ok_cond: ValueId, m2_exc_num: u32, msg: &str) {
        let trap_blk = self.b.new_block();
        let ok_blk = self.b.new_block();
        self.b.branch_zero(ok_cond, trap_blk, ok_blk);
        self.b.switch_to(trap_blk);
        self.emit_runtime_trap(m2_exc_num, msg);
        self.b.switch_to(ok_blk);
    }

    fn set_line(&mut self, line: u32, span: super::span::Span) {
        let file = self
            .module
            .files
            .of_unit
            .get(&span.unit)
            .copied()
            .unwrap_or(0);
        self.b.set_src(InstSrc {
            line,
            col: 0,
            file,
            offset: span.start,
        });
    }

    fn emit_stmts(&mut self, stmts: &[TypedStmt]) {
        for s in stmts {
            if !self.b.is_block_open() {
                break;
            }
            self.emit_stmt(s);
        }
    }

    fn emit_stmt(&mut self, stmt: &TypedStmt) {
        self.set_line(stmt.line, stmt.span);
        match &stmt.kind {
            TypedStmtKind::Assign { target, value } => {
                self.emit_assign(target, value);
            }
            TypedStmtKind::Call {
                callee,
                args,
                return_ty,
            } => {
                let _ = self.emit_call(callee, args, *return_ty);
            }
            TypedStmtKind::If {
                cond,
                then_body,
                elsifs,
                else_body,
            } => {
                let merge = self.b.new_block();
                let mut cur_cond = self.emit_expr(cond);
                let mut then_blk = self.b.new_block();
                let mut next_blk = self.b.new_block();
                self.b.branch_zero(cur_cond, next_blk, then_blk);
                self.b.switch_to(then_blk);
                self.emit_stmts(then_body);
                if self.b.is_block_open() {
                    self.b.jmp(merge);
                }
                for (ec, eb) in elsifs {
                    self.b.switch_to(next_blk);
                    cur_cond = self.emit_expr(ec);
                    then_blk = self.b.new_block();
                    next_blk = self.b.new_block();
                    self.b.branch_zero(cur_cond, next_blk, then_blk);
                    self.b.switch_to(then_blk);
                    self.emit_stmts(eb);
                    if self.b.is_block_open() {
                        self.b.jmp(merge);
                    }
                }
                self.b.switch_to(next_blk);
                if let Some(eb) = else_body {
                    self.emit_stmts(eb);
                }
                if self.b.is_block_open() {
                    self.b.jmp(merge);
                }
                self.b.switch_to(merge);
            }
            TypedStmtKind::Case {
                expr,
                branches,
                else_body,
            } => {
                let sel = self.emit_expr(expr);
                let signed = self.types().is_signed_int(expr.ty);
                let merge = self.b.new_block();
                let mut arm_blocks = Vec::with_capacity(branches.len());
                for _ in branches {
                    arm_blocks.push(self.b.new_block());
                }
                let else_blk = self.b.new_block();

                for (i, br) in branches.iter().enumerate() {
                    let mut cond: Option<ValueId> = None;
                    for &(lo, hi) in &br.labels {
                        let c = if lo == hi {
                            self.b.binop_imm(BinOp::Eq, sel, lo as i64)
                        } else {
                            let ge_op = if signed { BinOp::Ge } else { BinOp::Uge };
                            let le_op = if signed { BinOp::Le } else { BinOp::Ule };
                            let c1 = self.b.binop_imm(ge_op, sel, lo as i64);
                            let c2 = self.b.binop_imm(le_op, sel, hi as i64);
                            self.b.binop(BinOp::And, c1, c2)
                        };
                        cond = Some(match cond {
                            Some(prev) => self.b.binop(BinOp::Or, prev, c),
                            None => c,
                        });
                    }
                    if let Some(c) = cond {
                        let next_test = self.b.new_block();
                        self.b.branch_nonzero(c, arm_blocks[i], next_test);
                        self.b.switch_to(next_test);
                    }
                }
                self.b.jmp(else_blk);

                for (i, br) in branches.iter().enumerate() {
                    self.b.switch_to(arm_blocks[i]);
                    self.emit_stmts(&br.body);
                    if self.b.is_block_open() {
                        self.b.jmp(merge);
                    }
                }
                self.b.switch_to(else_blk);
                if let Some(eb) = else_body {
                    self.emit_stmts(eb);
                } else if self.module.runtime_checks {
                    self.emit_runtime_trap(2, "unmatched CASE selector");
                }
                if self.b.is_block_open() {
                    self.b.jmp(merge);
                }
                self.b.switch_to(merge);
            }
            TypedStmtKind::While { cond, body } => {
                let head = self.b.new_block();
                let body_blk = self.b.new_block();
                let exit = self.b.new_block();
                self.b.jmp(head);
                self.b.switch_to(head);
                let c = self.emit_expr(cond);
                self.b.branch_zero(c, exit, body_blk);
                self.b.switch_to(body_blk);
                self.emit_stmts(body);
                if self.b.is_block_open() {
                    self.b.jmp(head);
                }
                self.b.switch_to(exit);
            }
            TypedStmtKind::Repeat { body, until } => {
                let body_blk = self.b.new_block();
                let exit = self.b.new_block();
                self.b.jmp(body_blk);
                self.b.switch_to(body_blk);
                self.emit_stmts(body);
                if self.b.is_block_open() {
                    let c = self.emit_expr(until);
                    self.b.branch_nonzero(c, exit, body_blk);
                }
                self.b.switch_to(exit);
            }
            TypedStmtKind::Loop { body } => {
                let head = self.b.new_block();
                let exit = self.b.new_block();
                self.b.jmp(head);
                self.b.switch_to(head);
                self.loop_exits.push(exit);
                self.emit_stmts(body);
                self.loop_exits.pop();
                if self.b.is_block_open() {
                    self.b.jmp(head);
                }
                self.b.switch_to(exit);
            }
            TypedStmtKind::For {
                var,
                var_ty,
                start,
                end,
                step,
                body,
            } => {
                let start_v = self.emit_expr(start);
                let end_v = self.emit_expr(end);
                let limit_slot = self.b.alloc_synthetic_local();
                let cur_slot = self.b.alloc_synthetic_local();
                self.b.store_local(limit_slot, end_v, StoreKind::I64);
                self.b.store_local(cur_slot, start_v, StoreKind::I64);

                let signed = self.types().is_signed_int(*var_ty);
                let enter_op = match (*step > 0, signed) {
                    (true, true) => BinOp::Le,
                    (true, false) => BinOp::Ule,
                    (false, true) => BinOp::Ge,
                    (false, false) => BinOp::Uge,
                };
                let body_blk = self.b.new_block();
                let exit = self.b.new_block();
                let can_enter = self.b.binop(enter_op, start_v, end_v);
                self.b.branch_zero(can_enter, exit, body_blk);

                self.b.switch_to(body_blk);
                let cur = self.b.load_local(cur_slot, LoadKind::I64);
                self.store_lvalue_scalar(var, cur);
                self.emit_stmts(body);
                if self.b.is_block_open() {
                    if step.unsigned_abs() > u64::MAX as u128 {
                        self.b.jmp(exit);
                    } else {
                        let cur = self.b.load_local(cur_slot, LoadKind::I64);
                        let lim = self.b.load_local(limit_slot, LoadKind::I64);
                        // Unsigned remaining distance prevents wrap at MAX(T) / MIN(T).
                        let (rem, abs_step) = if *step > 0 {
                            (self.b.binop(BinOp::Sub, lim, cur), *step as i64)
                        } else {
                            (self.b.binop(BinOp::Sub, cur, lim), (-*step) as i64)
                        };
                        let more = self.b.binop_imm(BinOp::Uge, rem, abs_step);
                        let step_blk = self.b.new_block();
                        self.b.branch_zero(more, exit, step_blk);
                        self.b.switch_to(step_blk);
                        let next = self.b.binop_imm(BinOp::Add, cur, *step as i64);
                        self.b.store_local(cur_slot, next, StoreKind::I64);
                        self.b.jmp(body_blk);
                    }
                }
                self.b.switch_to(exit);
            }
            TypedStmtKind::With {
                target,
                base_local,
                body,
            } => {
                let addr = self.emit_lvalue_addr(target);
                match self.local_slots[base_local.index()] {
                    LocalStorage::Scalar(slot) => {
                        self.b.store_local(slot, addr, StoreKind::I64);
                    }
                    LocalStorage::Captured(off) => {
                        let cf = self.b.local_addr(self.capture_frame_slot.unwrap());
                        let dst = self.b.binop_imm(BinOp::Add, cf, off as i64);
                        self.b.store(dst, addr, StoreKind::I64);
                    }
                    LocalStorage::Aggregate(_) => unreachable!(),
                }
                self.emit_stmts(body);
            }
            TypedStmtKind::Exit => {
                if let Some(&exit) = self.loop_exits.last() {
                    self.b.jmp(exit);
                }
            }
            TypedStmtKind::Return(opt) => {
                if let Some((_, fini_block)) = self.main_exit {
                    if self.in_except {
                        self.emit_restore_outer_exc();
                    }
                    self.b.jmp(fini_block);
                } else if let Some(expr) = opt {
                    if let Some(dst) = self.aggregate_result() {
                        self.emit_assign_aggregate(dst, expr);
                        if self.in_except {
                            self.emit_restore_outer_exc();
                        }
                        self.emit_restore_prot();
                        self.b.return_(dst);
                    } else {
                        let val = self.emit_expr(expr);
                        if let Some(rty) = self.proc.return_type {
                            self.emit_subrange_check(val, rty);
                        }
                        if self.in_except {
                            self.emit_restore_outer_exc();
                        }
                        self.emit_restore_prot();
                        self.b.return_(val);
                    }
                } else {
                    if self.in_except {
                        self.emit_restore_outer_exc();
                    }
                    self.emit_restore_prot();
                    self.b.return_none();
                }
            }
            TypedStmtKind::Retry => {
                self.emit_restore_outer_exc();
                if let Some(bs) = self.body_start {
                    self.b.jmp(bs);
                }
            }
            TypedStmtKind::Inc { target, amount } | TypedStmtKind::Dec { target, amount } => {
                let is_inc = matches!(stmt.kind, TypedStmtKind::Inc { .. });
                let delta = match amount {
                    Some(a) => self.emit_expr(a),
                    None => self.b.imm(1),
                };
                let target_ty = target.ty;
                self.emit_lvalue_rmw(target, |this, cur| {
                    this.emit_checked_inc_dec(cur, delta, target_ty, is_inc)
                });
            }
            TypedStmtKind::Incl { target, elem, low }
            | TypedStmtKind::Excl { target, elem, low } => {
                let is_incl = matches!(stmt.kind, TypedStmtKind::Incl { .. });
                let ev = self.emit_expr(elem);
                let shift = if *low == 0 {
                    ev
                } else {
                    self.b.binop_imm(BinOp::Sub, ev, *low as i64)
                };
                let (slo, shi, _words) =
                    self.types()
                        .set_info(target.ty)
                        .unwrap_or((*low, *low + 63, 1));
                let max_idx = (shi - slo) as i64;
                if self.types().is_wide_set(target.ty) {
                    let base = self.emit_lvalue_addr(target);
                    let in_range = self.b.binop_imm(BinOp::Ule, shift, max_idx);
                    if self.module.runtime_checks {
                        self.emit_guard(in_range, 1, "set element out of range");
                        self.emit_wide_set_rmw_bit(base, shift, is_incl);
                    } else {
                        let do_blk = self.b.new_block();
                        let merge = self.b.new_block();
                        self.b.branch_zero(in_range, merge, do_blk);
                        self.b.switch_to(do_blk);
                        self.emit_wide_set_rmw_bit(base, shift, is_incl);
                        self.b.jmp(merge);
                        self.b.switch_to(merge);
                    }
                } else {
                    let in_range = self.b.binop_imm(BinOp::Ule, shift, max_idx);
                    if self.module.runtime_checks {
                        self.emit_guard(in_range, 1, "set element out of range");
                        let one = self.b.imm(1);
                        let bit = self.b.binop(BinOp::Shl, one, shift);
                        self.emit_lvalue_rmw(target, |this, cur| {
                            if is_incl {
                                this.b.binop(BinOp::Or, cur, bit)
                            } else {
                                let mask = this.b.binop_imm(BinOp::Xor, bit, -1);
                                this.b.binop(BinOp::And, cur, mask)
                            }
                        });
                    } else {
                        let do_blk = self.b.new_block();
                        let merge = self.b.new_block();
                        self.b.branch_zero(in_range, merge, do_blk);
                        self.b.switch_to(do_blk);
                        let one = self.b.imm(1);
                        let bit = self.b.binop(BinOp::Shl, one, shift);
                        self.emit_lvalue_rmw(target, |this, cur| {
                            if is_incl {
                                this.b.binop(BinOp::Or, cur, bit)
                            } else {
                                let mask = this.b.binop_imm(BinOp::Xor, bit, -1);
                                this.b.binop(BinOp::And, cur, mask)
                            }
                        });
                        self.b.jmp(merge);
                        self.b.switch_to(merge);
                    }
                }
            }
            TypedStmtKind::Halt(opt_code) => {
                let code = match opt_code {
                    Some(e) => self.emit_expr(e),
                    None => self.b.imm(1),
                };
                if let Some(es) = self.module.exc_state {
                    let z = self.b.imm(0);
                    let a = self.b.imm_data(es.active);
                    self.b.store(a, z, StoreKind::I8);
                    let h = self.b.imm_data(es.handling);
                    self.b.store(h, z, StoreKind::I8);
                }
                if let Some(ts) = self.module.term_state {
                    let one = self.b.imm(1);
                    let h_addr = self.b.imm_data(ts.halted);
                    self.b.store(h_addr, one, StoreKind::I8);
                }
                if let Some((exit_slot, fini_block)) = self.main_exit {
                    self.b.store_local(exit_slot, code, StoreKind::I32);
                    self.b.jmp(fini_block);
                } else {
                    self.emit_run_finally_procs(None);
                    self.emit_libc_exit(code);
                }
            }
            TypedStmtKind::MemFill { addr, val, len } => {
                let base = self.emit_expr(addr);
                let byte = self.emit_expr(val);
                let count = self.emit_expr(len);
                let ptr_slot = self.b.alloc_synthetic_local();
                let rem_slot = self.b.alloc_synthetic_local();
                self.b.store_local(ptr_slot, base, StoreKind::I64);
                self.b.store_local(rem_slot, count, StoreKind::I64);
                let head = self.b.new_block();
                let body = self.b.new_block();
                let done = self.b.new_block();
                self.b.jmp(head);
                self.b.switch_to(head);
                let rem = self.b.load_local(rem_slot, LoadKind::I64);
                let has_more = self.b.binop_imm(BinOp::Ne, rem, 0);
                self.b.branch_zero(has_more, done, body);
                self.b.switch_to(body);
                let cur = self.b.load_local(ptr_slot, LoadKind::I64);
                self.b.store(cur, byte, StoreKind::I8);
                let next_ptr = self.b.binop_imm(BinOp::Add, cur, 1);
                self.b.store_local(ptr_slot, next_ptr, StoreKind::I64);
                let next_rem = self.b.binop_imm(BinOp::Sub, rem, 1);
                self.b.store_local(rem_slot, next_rem, StoreKind::I64);
                self.b.jmp(head);
                self.b.switch_to(done);
            }
            TypedStmtKind::Seq(stmts) => {
                self.emit_stmts(stmts);
            }
            TypedStmtKind::Asm { code, args } => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(match a {
                        TypedAsmArg::Address(lv) => self.emit_lvalue_addr(lv),
                        TypedAsmArg::Value(e) => self.emit_expr(e),
                    });
                }
                self.b.inline_asm(code.0.clone(), vals);
            }
        }
    }

    fn emit_subrange_check(&mut self, v: ValueId, dst_ty: M2TypeId) {
        if !self.module.runtime_checks {
            return;
        }
        let resolved = self.types().resolve_opaque(dst_ty);
        if let M2TypeKind::Subrange { base, low, high } = self.types().get(resolved).kind {
            let signed = self.types().is_signed_int(base);
            let (ge_op, le_op) = if signed {
                (BinOp::Ge, BinOp::Le)
            } else {
                (BinOp::Uge, BinOp::Ule)
            };
            let c1 = self.b.binop_imm(ge_op, v, low as i64);
            let c2 = self.b.binop_imm(le_op, v, high as i64);
            let ok = self.b.binop(BinOp::And, c1, c2);
            self.emit_guard(ok, 1, "value out of subrange bounds");
        }
    }

    fn emit_lvalue_rmw<F>(&mut self, target: &TypedLValue, update: F)
    where
        F: FnOnce(&mut Self, ValueId) -> ValueId,
    {
        match &target.kind {
            TypedLValueKind::Local(lid)
                if matches!(self.local_slots[lid.index()], LocalStorage::Scalar(_)) =>
            {
                let cur = self.load_lvalue_scalar(target);
                let next = update(self, cur);
                self.store_lvalue_scalar(target, next);
            }
            TypedLValueKind::Param {
                id: pid,
                is_var: false,
            } if matches!(self.param_slots[pid.index()], ParamStorage::Scalar(_)) => {
                let cur = self.load_lvalue_scalar(target);
                let next = update(self, cur);
                self.store_lvalue_scalar(target, next);
            }
            _ => {
                let addr = self.emit_lvalue_addr(target);
                let lk = load_kind_for(self.types(), target.ty);
                let cur = self.b.load(addr, lk);
                let next = update(self, cur);
                let sk = store_kind_for(self.types(), target.ty);
                let next = if matches!(sk, StoreKind::F32) && !self.b.is_f32(next) {
                    self.b.fp_narrow_to_f32(next)
                } else {
                    next
                };
                self.b.store(addr, next, sk);
            }
        }
    }

    fn emit_wide_set_rmw_bit(&mut self, base: ValueId, shift: ValueId, is_incl: bool) {
        let word_idx = self.b.binop_imm(BinOp::Shru, shift, 6);
        let byte_off = self.b.binop_imm(BinOp::Shl, word_idx, 3);
        let waddr = self.b.binop(BinOp::Add, base, byte_off);
        let bit_idx = self.b.binop_imm(BinOp::And, shift, 63);
        let one = self.b.imm(1);
        let bit = self.b.binop(BinOp::Shl, one, bit_idx);
        let cur = self.b.load(waddr, LoadKind::I64);
        let updated = if is_incl {
            self.b.binop(BinOp::Or, cur, bit)
        } else {
            let mask = self.b.binop_imm(BinOp::Xor, bit, -1);
            self.b.binop(BinOp::And, cur, mask)
        };
        self.b.store(waddr, updated, StoreKind::I64);
    }

    /// Store an aggregate expression into `dst_addr`, staging aliasing RHS
    /// constructors/calls through a temporary slot so reads from `dst_addr`
    /// observe pre-assignment values.
    fn emit_assign_aggregate(&mut self, dst_addr: ValueId, value: &TypedExpr) {
        let may_alias = matches!(
            &value.kind,
            TypedExprKind::RecordCtor { .. }
                | TypedExprKind::ArrayCtor { .. }
                | TypedExprKind::SetCtor { .. }
                | TypedExprKind::Call { .. }
        );
        if may_alias {
            let tmp_addr = self.emit_temp_aggregate(value);
            let resolved = self.types().resolve_opaque(value.ty);
            let t = self.types().get(resolved);
            self.b
                .mcpy(dst_addr, tmp_addr, t.size as i64, t.align.max(1) as u32);
        } else {
            self.emit_store_aggregate(dst_addr, value);
        }
    }

    fn emit_assign(&mut self, target: &TypedLValue, value: &TypedExpr) {
        let dst_ty = self.types().resolve_opaque(target.ty);
        if self.types().is_aggregate(dst_ty) {
            let dst_addr = self.emit_lvalue_addr(target);
            self.emit_assign_aggregate(dst_addr, value);
        } else {
            let v = self.emit_expr(value);
            self.emit_subrange_check(v, dst_ty);
            self.store_lvalue_scalar(target, v);
        }
    }

    fn emit_store_aggregate(&mut self, dst_addr: ValueId, value: &TypedExpr) {
        let resolved = self.types().resolve_opaque(value.ty);
        match &value.kind {
            TypedExprKind::Char(c) => {
                let dst_len = match self.types().get(resolved).kind {
                    M2TypeKind::Array { len, .. } => len as usize,
                    _ => 1,
                };
                let b0 = self.b.imm(*c as i64);
                self.b.store(dst_addr, b0, StoreKind::I8);
                if dst_len > 1 {
                    let next = self.b.binop_imm(BinOp::Add, dst_addr, 1);
                    self.b.mzero(next, (dst_len - 1) as i64, 1);
                }
            }
            TypedExprKind::String(s) => {
                let src = self.module.intern_string(s);
                let src_addr = self.b.imm_data(src);
                let dst_len = match self.types().get(resolved).kind {
                    M2TypeKind::Array { len, .. } => len as usize,
                    _ => s.len(),
                };
                let copy_len = if s.len() < dst_len {
                    s.len() + 1
                } else {
                    dst_len
                };
                if copy_len > 0 {
                    self.b.mcpy(dst_addr, src_addr, copy_len as i64, 1);
                }
                if dst_len > copy_len {
                    let tail = self.b.binop_imm(BinOp::Add, dst_addr, copy_len as i64);
                    self.b.mzero(tail, (dst_len - copy_len) as i64, 1);
                }
            }
            TypedExprKind::ConstAggregate(bytes) => {
                let t = self.types().get(resolved);
                let off = self
                    .module
                    .alloc_data(bytes, (t.align as usize).max(8), true);
                let src_addr = self.b.imm_data(off);
                self.b
                    .mcpy(dst_addr, src_addr, t.size as i64, t.align.max(1) as u32);
            }
            TypedExprKind::Load(src_lv) => {
                let src_addr = self.emit_lvalue_addr(src_lv);
                let t = self.types().get(resolved);
                self.b
                    .mcpy(dst_addr, src_addr, t.size as i64, t.align.max(1) as u32);
            }
            TypedExprKind::Call { callee, args } => {
                let _ = self.emit_call_raw(callee, args, value.ty, Some(dst_addr));
            }
            TypedExprKind::Convert {
                expr: inner,
                from,
                to,
            } if self.types().complex_width(*from).is_some()
                && self.types().complex_width(*to).is_some() =>
            {
                let from_rw = self.types().complex_width(*from).unwrap();
                let to_rw = self.types().complex_width(*to).unwrap();
                let src_addr = self.emit_expr(inner);
                let (lk, src_step) = if from_rw == RealWidth::F32 {
                    (LoadKind::F32, 4i64)
                } else {
                    (LoadKind::F64, 8i64)
                };
                let (sk, dst_step) = if to_rw == RealWidth::F32 {
                    (StoreKind::F32, 4i64)
                } else {
                    (StoreKind::F64, 8i64)
                };
                let re_raw = self.b.load(src_addr, lk);
                let im_src = self.b.binop_imm(BinOp::Add, src_addr, src_step);
                let im_raw = self.b.load(im_src, lk);
                let conv = |this: &mut Self, v: ValueId| match (from_rw, to_rw) {
                    (RealWidth::F32, RealWidth::F64) => this.b.fp_widen_to_f64(v),
                    (RealWidth::F64, RealWidth::F32) => {
                        let r = this.b.fp_narrow_to_f32(v);
                        if this.module.runtime_checks {
                            this.emit_fp_finite_check(r, true, 9, "complex narrowing overflow");
                        }
                        r
                    }
                    _ => v,
                };
                let re_c = conv(self, re_raw);
                let im_c = conv(self, im_raw);
                self.b.store(dst_addr, re_c, sk);
                let dst_im = self.b.binop_imm(BinOp::Add, dst_addr, dst_step);
                self.b.store(dst_im, im_c, sk);
            }
            TypedExprKind::Convert {
                expr: inner,
                from,
                to,
            } if self.types().base_type(*from) == self.types().ty_char
                && matches!(
                    self.types().get(self.types().resolve_opaque(*to)).kind,
                    M2TypeKind::Array { elem, .. } if self.types().base_type(elem) == self.types().ty_char
                ) =>
            {
                let dst_len = match self.types().get(self.types().resolve_opaque(*to)).kind {
                    M2TypeKind::Array { len, .. } => len as usize,
                    _ => 1,
                };
                let b0 = self.emit_expr(inner);
                self.b.store(dst_addr, b0, StoreKind::I8);
                if dst_len > 1 {
                    let next = self.b.binop_imm(BinOp::Add, dst_addr, 1);
                    self.b.mzero(next, (dst_len - 1) as i64, 1);
                }
            }
            TypedExprKind::BitCast {
                expr: inner,
                from,
                to,
            } => {
                let dst_t = self.types().get(self.types().resolve_opaque(*to));
                let dst_sz = dst_t.size;
                let dst_al = dst_t.align.max(1) as u32;
                let src_res = self.types().resolve_opaque(*from);
                let src_t = self.types().get(src_res);
                let src_sz = src_t.size;
                let tmp_sz = dst_sz.max(src_sz).max(8);
                let tmp_al = dst_t.align.max(src_t.align).max(8);
                let slot = self.b.alloc_synthetic_struct(tmp_sz as i64, tmp_al as i64);
                let tmp = self.b.local_addr(slot);
                self.b.mzero(tmp, tmp_sz as i64, tmp_al as u32);
                if self.types().is_aggregate(src_res) {
                    self.emit_store_aggregate(tmp, inner);
                } else {
                    let v = self.emit_expr(inner);
                    let sk = store_kind_for(self.types(), src_res);
                    let v = if matches!(sk, StoreKind::F32) && !self.b.is_f32(v) {
                        self.b.fp_narrow_to_f32(v)
                    } else {
                        v
                    };
                    self.b.store(tmp, v, sk);
                }
                self.b.mcpy(dst_addr, tmp, dst_sz as i64, dst_al);
            }
            TypedExprKind::ComplexCtor { re, im } => {
                let rw = self
                    .types()
                    .complex_width(resolved)
                    .unwrap_or(RealWidth::F64);
                let (sk, step) = match rw {
                    RealWidth::F32 => (StoreKind::F32, 4i64),
                    RealWidth::F64 => (StoreKind::F64, 8i64),
                };
                let rv = self.emit_expr(re);
                let iv = self.emit_expr(im);
                let rv = if rw == RealWidth::F32 && !self.b.is_f32(rv) {
                    let narrowed = self.b.fp_narrow_to_f32(rv);
                    if self.module.runtime_checks {
                        self.emit_fp_finite_check(narrowed, true, 9, "complex arithmetic overflow");
                    }
                    narrowed
                } else {
                    rv
                };
                let iv = if rw == RealWidth::F32 && !self.b.is_f32(iv) {
                    let narrowed = self.b.fp_narrow_to_f32(iv);
                    if self.module.runtime_checks {
                        self.emit_fp_finite_check(narrowed, true, 9, "complex arithmetic overflow");
                    }
                    narrowed
                } else {
                    iv
                };
                self.b.store(dst_addr, rv, sk);
                let im_addr = self.b.binop_imm(BinOp::Add, dst_addr, step);
                self.b.store(im_addr, iv, sk);
            }
            TypedExprKind::Unary {
                op: TypedUnaryOp::ComplexNeg,
                operand,
            } => {
                let rw = self
                    .types()
                    .complex_width(resolved)
                    .unwrap_or(RealWidth::F64);
                let (lk, sk, step) = match rw {
                    RealWidth::F32 => (LoadKind::F32, StoreKind::F32, 4i64),
                    RealWidth::F64 => (LoadKind::F64, StoreKind::F64, 8i64),
                };
                let src = self.emit_expr(operand);
                let ar = self.b.load(src, lk);
                let src_im = self.b.binop_imm(BinOp::Add, src, step);
                let ai = self.b.load(src_im, lk);
                let mut nr = self.b.fneg(ar);
                let mut ni = self.b.fneg(ai);
                if rw == RealWidth::F32 {
                    nr = self.b.mark_f32(nr);
                    ni = self.b.mark_f32(ni);
                }
                self.b.store(dst_addr, nr, sk);
                let dst_im = self.b.binop_imm(BinOp::Add, dst_addr, step);
                self.b.store(dst_im, ni, sk);
            }
            TypedExprKind::Binary {
                op:
                    op @ (TypedBinaryOp::ComplexAdd
                    | TypedBinaryOp::ComplexSub
                    | TypedBinaryOp::ComplexMul
                    | TypedBinaryOp::ComplexDiv),
                lhs,
                rhs,
            } => {
                self.emit_complex_binop_into(*op, lhs, rhs, resolved, dst_addr);
            }
            TypedExprKind::SetCtor { low, elements } if self.types().is_wide_set(resolved) => {
                self.emit_wide_set_ctor_into(*low, elements, resolved, dst_addr);
            }
            TypedExprKind::Binary {
                op:
                    op @ (TypedBinaryOp::SetUnion
                    | TypedBinaryOp::SetDiff
                    | TypedBinaryOp::SetInter
                    | TypedBinaryOp::SetSymDiff),
                lhs,
                rhs,
            } if self.types().is_wide_set(resolved) => {
                self.emit_wide_set_binop_into(*op, lhs, rhs, resolved, dst_addr);
            }
            TypedExprKind::Unary {
                op: TypedUnaryOp::SetComplement,
                operand,
            } if self.types().is_wide_set(resolved) => {
                self.emit_wide_set_complement_into(operand, resolved, dst_addr);
            }
            TypedExprKind::SetShift {
                set,
                shift,
                bits,
                rotate,
            } if self.types().is_wide_set(resolved) => {
                self.emit_wide_set_shift_into(set, shift, *bits, *rotate, resolved, dst_addr);
            }
            TypedExprKind::RecordCtor { fields } => {
                let t = self.types().get(resolved);
                self.b.mzero(dst_addr, t.size as i64, t.align.max(1) as u32);
                for (off, fty, fexpr) in fields {
                    let faddr = if *off == 0 {
                        dst_addr
                    } else {
                        self.b.binop_imm(BinOp::Add, dst_addr, *off as i64)
                    };
                    if self.types().is_aggregate(*fty) {
                        self.emit_store_aggregate(faddr, fexpr);
                    } else {
                        let v = self.emit_expr(fexpr);
                        self.emit_subrange_check(v, *fty);
                        let sk = store_kind_for(self.types(), *fty);
                        let v = if matches!(sk, StoreKind::F32) && !self.b.is_f32(v) {
                            self.b.fp_narrow_to_f32(v)
                        } else {
                            v
                        };
                        self.b.store(faddr, v, sk);
                    }
                }
            }
            TypedExprKind::ArrayCtor {
                elem_ty,
                elem_stride,
                elements,
            } => {
                let mut idx = 0u64;
                for (val_expr, count) in elements {
                    if *count == 0 {
                        continue;
                    }
                    let is_agg = self.types().is_aggregate(*elem_ty);
                    if !is_agg {
                        let v = self.emit_expr(val_expr);
                        self.emit_subrange_check(v, *elem_ty);
                        let sk = store_kind_for(self.types(), *elem_ty);
                        let v = if matches!(sk, StoreKind::F32) && !self.b.is_f32(v) {
                            self.b.fp_narrow_to_f32(v)
                        } else {
                            v
                        };
                        for _ in 0..*count {
                            let off = (idx * *elem_stride) as i64;
                            let eaddr = if off == 0 {
                                dst_addr
                            } else {
                                self.b.binop_imm(BinOp::Add, dst_addr, off)
                            };
                            self.b.store(eaddr, v, sk);
                            idx += 1;
                        }
                    } else {
                        let first_off = (idx * *elem_stride) as i64;
                        let first_addr = if first_off == 0 {
                            dst_addr
                        } else {
                            self.b.binop_imm(BinOp::Add, dst_addr, first_off)
                        };
                        self.emit_store_aggregate(first_addr, val_expr);
                        idx += 1;
                        let et = self.types().get(self.types().resolve_opaque(*elem_ty));
                        let esz = et.size as i64;
                        let eal = et.align.max(1) as u32;
                        for _ in 1..*count {
                            let off = (idx * *elem_stride) as i64;
                            let eaddr = self.b.binop_imm(BinOp::Add, dst_addr, off);
                            self.b.mcpy(eaddr, first_addr, esz, eal);
                            idx += 1;
                        }
                    }
                }
            }
            _ => {
                let src_addr = self.emit_expr(value);
                let t = self.types().get(resolved);
                self.b
                    .mcpy(dst_addr, src_addr, t.size as i64, t.align.max(1) as u32);
            }
        }
    }

    fn emit_lvalue_addr(&mut self, lv: &TypedLValue) -> ValueId {
        match &lv.kind {
            TypedLValueKind::Global(gid) => {
                let g = &self.module.typed.globals[gid.index()];
                if let Some(hw_addr) = g.address {
                    self.b.imm(hw_addr as i64)
                } else if let Some(sym) = self.module.global_externs[gid.index()] {
                    self.b.imm_data_extern(sym)
                } else {
                    let off = self.module.global_offsets[gid.index()].expect("global offset");
                    self.b.imm_data(off)
                }
            }
            TypedLValueKind::Local(lid) => match self.local_slots[lid.index()] {
                LocalStorage::Scalar(slot) | LocalStorage::Aggregate(slot) => {
                    self.b.local_addr(slot)
                }
                LocalStorage::Captured(off) => {
                    let cf = self.b.local_addr(self.capture_frame_slot.unwrap());
                    self.b.binop_imm(BinOp::Add, cf, off as i64)
                }
            },
            TypedLValueKind::Param { id, is_var } => match &self.param_slots[id.index()] {
                ParamStorage::Scalar(slot) => {
                    if *is_var {
                        self.b.load_local(*slot, LoadKind::I64)
                    } else {
                        self.b.local_addr(*slot)
                    }
                }
                ParamStorage::Aggregate(slot) => self.b.local_addr(*slot),
                ParamStorage::OpenArray { ptr_slot, .. } => {
                    self.b.load_local(*ptr_slot, LoadKind::I64)
                }
                ParamStorage::Captured(off) => {
                    let cf = self.b.local_addr(self.capture_frame_slot.unwrap());
                    let addr = self.b.binop_imm(BinOp::Add, cf, *off as i64);
                    let is_open = matches!(
                        self.types()
                            .get(self.types().resolve_opaque(self.proc.params[id.index()].ty))
                            .kind,
                        M2TypeKind::OpenArray { .. }
                    );
                    if *is_var || is_open {
                        self.b.load(addr, LoadKind::I64)
                    } else {
                        addr
                    }
                }
            },
            TypedLValueKind::Upvalue {
                hops,
                owner,
                target,
            } => {
                let frame_ptr = self.walk_static_link(*hops);
                let layout = &self.module.capture_layouts[owner.index()];
                match target {
                    UpvalueTarget::Local(lid) => {
                        let off = layout.local_offsets[lid.index()].expect("captured local");
                        self.b.binop_imm(BinOp::Add, frame_ptr, off as i64)
                    }
                    UpvalueTarget::Param { id, is_var } => {
                        let off = layout.param_offsets[id.index()].expect("captured param");
                        let addr = self.b.binop_imm(BinOp::Add, frame_ptr, off as i64);
                        let pty = self.module.typed.procs[owner.index()].params[id.index()].ty;
                        let is_open = matches!(
                            self.types().get(self.types().resolve_opaque(pty)).kind,
                            M2TypeKind::OpenArray { .. }
                        );
                        if *is_var || is_open {
                            self.b.load(addr, LoadKind::I64)
                        } else {
                            addr
                        }
                    }
                }
            }
            TypedLValueKind::ConstData(bytes) => {
                let resolved = self.types().resolve_opaque(lv.ty);
                let al = (self.types().get(resolved).align as usize).max(8);
                let off = self.module.alloc_data(bytes, al, true);
                self.b.imm_data(off)
            }
            TypedLValueKind::WithBase(lid) => match self.local_slots[lid.index()] {
                LocalStorage::Scalar(slot) => self.b.load_local(slot, LoadKind::I64),
                LocalStorage::Captured(off) => {
                    let cf = self.b.local_addr(self.capture_frame_slot.unwrap());
                    let addr = self.b.binop_imm(BinOp::Add, cf, off as i64);
                    self.b.load(addr, LoadKind::I64)
                }
                LocalStorage::Aggregate(_) => unreachable!(),
            },
            TypedLValueKind::Field { base, offset } => {
                let base_addr = self.emit_lvalue_addr(base);
                if *offset == 0 {
                    base_addr
                } else {
                    self.b.binop_imm(BinOp::Add, base_addr, *offset as i64)
                }
            }
            TypedLValueKind::Index {
                base,
                index,
                low,
                len,
                elem_stride,
            } => {
                let base_addr = self.emit_lvalue_addr(base);
                let mut idx = self.emit_expr(index);
                if *low != 0 {
                    idx = self.b.binop_imm(BinOp::Sub, idx, *low as i64);
                }
                if self.module.runtime_checks {
                    let ok = self.b.binop_imm(BinOp::Ult, idx, *len as i64);
                    self.emit_guard(ok, 0, "array index out of bounds");
                }
                let off = self.b.binop_imm(BinOp::Mul, idx, *elem_stride as i64);
                self.b.binop(BinOp::Add, base_addr, off)
            }
            TypedLValueKind::OpenIndex {
                base,
                index,
                elem_stride,
                bound,
                inner_dims,
            } => {
                let base_addr = self.emit_lvalue_addr(base);
                let idx = self.emit_expr(index);
                if self.module.runtime_checks {
                    let hi = self.emit_open_dim(bound);
                    let ok = self.b.binop(BinOp::Ule, idx, hi);
                    self.emit_guard(ok, 0, "open array index out of bounds");
                }
                let mut stride = self.b.imm(*elem_stride as i64);
                for dim in inner_dims {
                    let h = self.emit_open_dim(dim);
                    let cnt = self.b.binop_imm(BinOp::Add, h, 1);
                    stride = self.b.binop(BinOp::Mul, stride, cnt);
                }
                let off = self.b.binop(BinOp::Mul, idx, stride);
                self.b.binop(BinOp::Add, base_addr, off)
            }
            TypedLValueKind::Deref(ptr_expr) => {
                let ptr = self.emit_expr(ptr_expr);
                if self.module.runtime_checks {
                    let ok = self.b.binop_imm(BinOp::Ne, ptr, 0);
                    self.emit_guard(ok, 3, "NIL pointer dereference");
                }
                ptr
            }
        }
    }

    fn load_lvalue_scalar(&mut self, lv: &TypedLValue) -> ValueId {
        let lk = load_kind_for(self.types(), lv.ty);
        match &lv.kind {
            TypedLValueKind::Local(lid) => {
                if let LocalStorage::Scalar(slot) = self.local_slots[lid.index()] {
                    return self.b.load_local(slot, lk);
                }
            }
            TypedLValueKind::Param { id, is_var: false } => {
                if let ParamStorage::Scalar(slot) = self.param_slots[id.index()] {
                    return self.b.load_local(slot, lk);
                }
            }
            _ => {}
        }
        let addr = self.emit_lvalue_addr(lv);
        self.b.load(addr, lk)
    }

    fn store_lvalue_scalar(&mut self, lv: &TypedLValue, mut val: ValueId) {
        let sk = store_kind_for(self.types(), lv.ty);
        if matches!(sk, StoreKind::F32) && !self.b.is_f32(val) {
            val = self.b.fp_narrow_to_f32(val);
        }
        match &lv.kind {
            TypedLValueKind::Local(lid) => {
                if let LocalStorage::Scalar(slot) = self.local_slots[lid.index()] {
                    self.b.store_local(slot, val, sk);
                    return;
                }
            }
            TypedLValueKind::Param { id, is_var: false } => {
                if let ParamStorage::Scalar(slot) = self.param_slots[id.index()] {
                    self.b.store_local(slot, val, sk);
                    return;
                }
            }
            _ => {}
        }
        let addr = self.emit_lvalue_addr(lv);
        self.b.store(addr, val, sk);
    }

    fn walk_static_link(&mut self, hops: u32) -> ValueId {
        let mut fp = self.b.load_local(
            self.static_link_slot.expect("static link slot"),
            LoadKind::I64,
        );
        for _ in 1..hops {
            fp = self.b.load(fp, LoadKind::I64);
        }
        fp
    }

    fn emit_open_dim(&mut self, dim: &OpenDimLen) -> ValueId {
        match dim {
            OpenDimLen::Const(n) => self.b.imm(*n as i64),
            OpenDimLen::ParamHigh { param, dim } => match &self.param_slots[param.index()] {
                ParamStorage::OpenArray { high_slots, .. } => {
                    self.b.load_local(high_slots[*dim as usize], LoadKind::I64)
                }
                ParamStorage::Captured(off) => {
                    let cf = self.b.local_addr(self.capture_frame_slot.unwrap());
                    let addr =
                        self.b
                            .binop_imm(BinOp::Add, cf, (*off + 8 * (1 + *dim as u64)) as i64);
                    self.b.load(addr, LoadKind::I64)
                }
                _ => unreachable!(),
            },
            OpenDimLen::UpvalueHigh {
                hops,
                owner,
                param,
                dim,
            } => {
                let fp = self.walk_static_link(*hops);
                let off = self.module.capture_layouts[owner.index()].param_offsets[param.index()]
                    .expect("captured open array");
                let addr = self
                    .b
                    .binop_imm(BinOp::Add, fp, (off + 8 * (1 + *dim as u64)) as i64);
                self.b.load(addr, LoadKind::I64)
            }
            OpenDimLen::ByteHigh(info) => {
                let mut total = self.b.imm(info.elem_stride as i64);
                for d in &info.dims {
                    let hi = self.emit_open_dim(d);
                    let len = self.b.binop_imm(BinOp::Add, hi, 1);
                    total = self.b.binop(BinOp::Mul, total, len);
                }
                let count = if info.unit_size > 1 {
                    // Not subject to runtime_checks: an element past the actual is memory.
                    let ok = self.b.binop_imm(BinOp::Uge, total, info.unit_size as i64);
                    self.emit_guard(ok, 1, "open array smaller than target element size");
                    let u = self.b.imm(info.unit_size as i64);
                    self.b.binop(BinOp::Divu, total, u)
                } else {
                    total
                };
                self.b.binop_imm(BinOp::Sub, count, 1)
            }
        }
    }

    fn emit_open_source_ptr(&mut self, src: &OpenArraySource) -> ValueId {
        match src {
            OpenArraySource::LValue(lv) | OpenArraySource::OpenParam(lv) => {
                self.emit_lvalue_addr(lv)
            }
            OpenArraySource::StringLit(s) => {
                let off = self.module.intern_string(s);
                self.b.imm_data(off)
            }
            OpenArraySource::TempExpr(expr) => {
                let resolved = self.types().resolve_opaque(expr.ty);
                let t = self.types().get(resolved);
                let slot = self
                    .b
                    .alloc_synthetic_struct(t.size.max(1) as i64, t.align.max(1) as i64);
                let addr = self.b.local_addr(slot);
                if self.types().is_aggregate(resolved) {
                    self.emit_store_aggregate(addr, expr);
                } else {
                    let v = self.emit_expr(expr);
                    let sk = store_kind_for(self.types(), resolved);
                    let v = if matches!(sk, StoreKind::F32) && !self.b.is_f32(v) {
                        self.b.fp_narrow_to_f32(v)
                    } else {
                        v
                    };
                    self.b.store(addr, v, sk);
                }
                addr
            }
        }
    }

    fn emit_expr(&mut self, expr: &TypedExpr) -> ValueId {
        self.set_line(expr.line, expr.span);
        match &expr.kind {
            TypedExprKind::Int(n) => self.b.imm(*n as i64),
            TypedExprKind::Real(r) => match self.types().real_width(expr.ty) {
                Some(RealWidth::F32) => self.b.imm_f32((*r as f32).to_bits()),
                _ => self.b.imm(r.to_bits() as i64),
            },
            TypedExprKind::Char(c) => self.b.imm(*c as i64),
            TypedExprKind::Bool(v) => self.b.imm(i64::from(*v)),
            TypedExprKind::Nil => self.b.imm(0),
            TypedExprKind::String(s) => {
                // As a value, a string constant is only the address of its data.
                if !self.types().is_pointer(expr.ty) {
                    unreachable!("a string constant in a scalar context");
                }
                let off = self.module.intern_string(s);
                self.b.imm_data(off)
            }
            TypedExprKind::ConstAggregate(bytes) => {
                let resolved = self.types().resolve_opaque(expr.ty);
                let al = (self.types().get(resolved).align as usize).max(8);
                let off = self.module.alloc_data(bytes, al, true);
                self.b.imm_data(off)
            }
            TypedExprKind::ProcAddr(pid) => self.b.imm_code(ModuleIrGen::ent_pc_of(*pid)),
            TypedExprKind::ForeignProcAddr(symbol) => {
                let pc = self.module.ensure_foreign_symbol(symbol, false);
                self.b.imm_code(pc)
            }
            TypedExprKind::Load(lv) => {
                if self.types().is_aggregate(lv.ty) {
                    self.emit_lvalue_addr(lv)
                } else {
                    self.load_lvalue_scalar(lv)
                }
            }
            TypedExprKind::Call { callee, args } => self.emit_call(callee, args, expr.ty),
            TypedExprKind::Unary { op, operand } => {
                if *op == TypedUnaryOp::ComplexNeg
                    || (*op == TypedUnaryOp::SetComplement && self.types().is_wide_set(expr.ty))
                {
                    return self.emit_temp_aggregate(expr);
                }
                let v = self.emit_expr(operand);
                match op {
                    TypedUnaryOp::IntNeg => {
                        if self.module.runtime_checks
                            && let Some((width, signed)) = self.int_kind(expr.ty)
                        {
                            if signed {
                                let (min, _, _) = Self::int_min_max(width, true);
                                let ok = self.b.binop_imm(BinOp::Ne, v, min);
                                self.emit_guard(ok, 5, "integer negation overflow");
                            } else {
                                let ok = self.b.binop_imm(BinOp::Eq, v, 0);
                                self.emit_guard(ok, 5, "unsigned negation overflow");
                            }
                        }
                        let neg = self.b.neg(v);
                        self.renormalize(neg, expr.ty)
                    }
                    TypedUnaryOp::RealNeg => {
                        let neg = self.b.fneg(v);
                        if self.types().real_width(expr.ty) == Some(RealWidth::F32) {
                            self.b.mark_f32(neg)
                        } else {
                            neg
                        }
                    }
                    TypedUnaryOp::SetComplement => {
                        let inv = self.b.binop_imm(BinOp::Xor, v, -1);
                        if let Some((lo, hi, 1)) = self.types().set_info(expr.ty)
                            && (hi - lo + 1) < 64
                        {
                            let mask = ((1u64 << ((hi - lo + 1) as u32)) - 1) as i64;
                            self.b.binop_imm(BinOp::And, inv, mask)
                        } else {
                            inv
                        }
                    }
                    TypedUnaryOp::BoolNot => self.b.binop_imm(BinOp::Eq, v, 0),
                    TypedUnaryOp::BitNot => {
                        let inv = self.b.binop_imm(BinOp::Xor, v, -1);
                        self.renormalize(inv, expr.ty)
                    }
                    TypedUnaryOp::ComplexNeg => unreachable!(),
                }
            }
            TypedExprKind::Binary { op, lhs, rhs } => {
                if matches!(
                    op,
                    TypedBinaryOp::ComplexAdd
                        | TypedBinaryOp::ComplexSub
                        | TypedBinaryOp::ComplexMul
                        | TypedBinaryOp::ComplexDiv
                ) || (matches!(
                    op,
                    TypedBinaryOp::SetUnion
                        | TypedBinaryOp::SetDiff
                        | TypedBinaryOp::SetInter
                        | TypedBinaryOp::SetSymDiff
                ) && self.types().is_wide_set(expr.ty))
                {
                    return self.emit_temp_aggregate(expr);
                }
                self.emit_binary(*op, lhs, rhs, expr.ty)
            }
            TypedExprKind::Convert {
                expr: inner,
                from,
                to,
            } => {
                if self.types().is_aggregate(*to) {
                    self.emit_temp_aggregate(expr)
                } else {
                    self.emit_convert(inner, *from, *to)
                }
            }
            TypedExprKind::BitCast {
                expr: inner,
                from,
                to,
            } => {
                if self.types().is_aggregate(*to) {
                    self.emit_temp_aggregate(expr)
                } else {
                    self.emit_bitcast(inner, *from, *to)
                }
            }
            TypedExprKind::AddrOf(lv) => self.emit_lvalue_addr(lv),
            TypedExprKind::SetCtor { low, elements } => {
                if self.types().is_wide_set(expr.ty) {
                    self.emit_temp_aggregate(expr)
                } else {
                    self.emit_set_ctor(*low, elements, expr.ty)
                }
            }
            TypedExprKind::ComplexCtor { .. }
            | TypedExprKind::RecordCtor { .. }
            | TypedExprKind::ArrayCtor { .. } => self.emit_temp_aggregate(expr),
            TypedExprKind::ComplexRe(inner) => {
                let addr = self.emit_expr(inner);
                let lk = match self.types().complex_width(inner.ty) {
                    Some(RealWidth::F32) => LoadKind::F32,
                    _ => LoadKind::F64,
                };
                self.b.load(addr, lk)
            }
            TypedExprKind::ComplexIm(inner) => {
                let addr = self.emit_expr(inner);
                let (lk, step) = match self.types().complex_width(inner.ty) {
                    Some(RealWidth::F32) => (LoadKind::F32, 4i64),
                    _ => (LoadKind::F64, 8i64),
                };
                let im_addr = self.b.binop_imm(BinOp::Add, addr, step);
                self.b.load(im_addr, lk)
            }
            TypedExprKind::SetShift {
                set,
                shift,
                bits,
                rotate,
            } => {
                if self.types().is_wide_set(expr.ty) {
                    return self.emit_temp_aggregate(expr);
                }
                let sv = self.emit_expr(set);
                let nv = self.emit_expr(shift);
                let nbits = (*bits).clamp(1, 64) as i64;
                let mask: i64 = if nbits >= 64 {
                    -1i64
                } else {
                    ((1u64 << (nbits as u32)) - 1) as i64
                };
                let masked = self.b.binop_imm(BinOp::And, sv, mask);
                let res_slot = self.b.alloc_synthetic_local();
                let zero = self.b.imm(0);
                self.b.store_local(res_slot, zero, StoreKind::I64);
                if *rotate {
                    // Floored modulo: r = ((nv % nbits) + nbits) % nbits in 0..nbits-1.
                    let nb_v = self.b.imm(nbits);
                    let rem = self.b.binop(BinOp::Mod, nv, nb_v);
                    let adj = self.b.binop(BinOp::Add, rem, nb_v);
                    let m = self.b.binop(BinOp::Mod, adj, nb_v);
                    let is_zero = self.b.binop_imm(BinOp::Eq, m, 0);
                    let zero_blk = self.b.new_block();
                    let rot_blk = self.b.new_block();
                    let merge = self.b.new_block();
                    self.b.branch_zero(is_zero, rot_blk, zero_blk);
                    self.b.switch_to(zero_blk);
                    self.b.store_local(res_slot, masked, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(rot_blk);
                    let lo_part = self.b.binop(BinOp::Shl, masked, m);
                    let nbits_v = self.b.imm(nbits);
                    let inv_m = self.b.binop(BinOp::Sub, nbits_v, m);
                    let hi_part = self.b.binop(BinOp::Shru, masked, inv_m);
                    let comb = self.b.binop(BinOp::Or, lo_part, hi_part);
                    let final_v = self.b.binop_imm(BinOp::And, comb, mask);
                    self.b.store_local(res_slot, final_v, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(merge);
                } else {
                    let is_neg = self.b.binop_imm(BinOp::Lt, nv, 0);
                    let pos_blk = self.b.new_block();
                    let neg_blk = self.b.new_block();
                    let pos_ok = self.b.new_block();
                    let neg_ok = self.b.new_block();
                    let merge = self.b.new_block();
                    self.b.branch_zero(is_neg, pos_blk, neg_blk);
                    self.b.switch_to(pos_blk);
                    let in_pos = self.b.binop_imm(BinOp::Lt, nv, nbits);
                    self.b.branch_zero(in_pos, merge, pos_ok);
                    self.b.switch_to(pos_ok);
                    let shl = self.b.binop(BinOp::Shl, masked, nv);
                    let shl_m = self.b.binop_imm(BinOp::And, shl, mask);
                    self.b.store_local(res_slot, shl_m, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(neg_blk);
                    let k = self.b.neg(nv);
                    let in_neg = self.b.binop_imm(BinOp::Ult, k, nbits);
                    self.b.branch_zero(in_neg, merge, neg_ok);
                    self.b.switch_to(neg_ok);
                    let shr = self.b.binop(BinOp::Shru, masked, k);
                    self.b.store_local(res_slot, shr, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(merge);
                }
                self.b.load_local(res_slot, LoadKind::I64)
            }
            TypedExprKind::Abs(inner) => {
                if let Some(rw) = self.types().complex_width(inner.ty) {
                    let addr = self.emit_expr(inner);
                    let is_f32 = rw == RealWidth::F32;
                    let (lk, sk, step, sqrt_intr, fabs_intr) = if is_f32 {
                        (
                            LoadKind::F32,
                            StoreKind::F32,
                            4i64,
                            Intrinsic::Sqrtf as i64,
                            Intrinsic::Fabsf as i64,
                        )
                    } else {
                        (
                            LoadKind::F64,
                            StoreKind::F64,
                            8i64,
                            Intrinsic::Sqrt as i64,
                            Intrinsic::Fabs as i64,
                        )
                    };
                    let fop = |b: &mut SsaBuilder, bop: BinOp, x: ValueId, y: ValueId| {
                        let v = b.binop(bop, x, y);
                        if is_f32 { b.mark_f32(v) } else { v }
                    };
                    let re = self.b.load(addr, lk);
                    let im_addr = self.b.binop_imm(BinOp::Add, addr, step);
                    let im = self.b.load(im_addr, lk);
                    let mut are = self.b.intrinsic(fabs_intr, alloc::vec![re]);
                    let mut aim = self.b.intrinsic(fabs_intr, alloc::vec![im]);
                    if is_f32 {
                        are = self.b.mark_f32(are);
                        aim = self.b.mark_f32(aim);
                    }
                    // Scaled hypot: max(|re|,|im|) * sqrt(1 + (min/max)^2).
                    let max_slot = self.b.alloc_synthetic_local();
                    let min_slot = self.b.alloc_synthetic_local();
                    let res_slot = self.b.alloc_synthetic_local();
                    let zero = if is_f32 {
                        self.b.imm_f32(0)
                    } else {
                        self.b.imm(0)
                    };
                    self.b.store_local(res_slot, zero, sk);
                    let re_ge = self.b.binop(BinOp::Fge, are, aim);
                    let re_blk = self.b.new_block();
                    let im_blk = self.b.new_block();
                    let calc_blk = self.b.new_block();
                    let nz_blk = self.b.new_block();
                    let done_blk = self.b.new_block();
                    self.b.branch_zero(re_ge, im_blk, re_blk);
                    self.b.switch_to(re_blk);
                    self.b.store_local(max_slot, are, sk);
                    self.b.store_local(min_slot, aim, sk);
                    self.b.jmp(calc_blk);
                    self.b.switch_to(im_blk);
                    self.b.store_local(max_slot, aim, sk);
                    self.b.store_local(min_slot, are, sk);
                    self.b.jmp(calc_blk);
                    self.b.switch_to(calc_blk);
                    let mx = self.b.load_local(max_slot, lk);
                    let mn = self.b.load_local(min_slot, lk);
                    let nz = self.b.binop(BinOp::Fne, mx, zero);
                    self.b.branch_zero(nz, done_blk, nz_blk);
                    self.b.switch_to(nz_blk);
                    let ratio = fop(self.b, BinOp::Fdiv, mn, mx);
                    let r2 = fop(self.b, BinOp::Fmul, ratio, ratio);
                    let one = if is_f32 {
                        self.b.imm_f32(1.0f32.to_bits())
                    } else {
                        self.b.imm(1.0f64.to_bits() as i64)
                    };
                    let sum = fop(self.b, BinOp::Fadd, one, r2);
                    let mut sq = self.b.intrinsic(sqrt_intr, alloc::vec![sum]);
                    if is_f32 {
                        sq = self.b.mark_f32(sq);
                    }
                    let hyp = fop(self.b, BinOp::Fmul, mx, sq);
                    self.b.store_local(res_slot, hyp, sk);
                    self.b.jmp(done_blk);
                    self.b.switch_to(done_blk);
                    let res = self.b.load_local(res_slot, lk);
                    if self.module.runtime_checks {
                        self.emit_fp_finite_check(res, is_f32, 7, "complex ABS overflow");
                    }
                    return res;
                }
                let v = self.emit_expr(inner);
                if let Some(rw) = self.types().real_width(expr.ty) {
                    let intr = if rw == RealWidth::F32 {
                        Intrinsic::Fabsf as i64
                    } else {
                        Intrinsic::Fabs as i64
                    };
                    let res = self.b.intrinsic(intr, alloc::vec![v]);
                    if rw == RealWidth::F32 {
                        self.b.mark_f32(res)
                    } else {
                        res
                    }
                } else if self.types().is_signed_int(expr.ty) {
                    if self.module.runtime_checks
                        && let Some((width, true)) = self.int_kind(expr.ty)
                    {
                        let (min, _, _) = Self::int_min_max(width, true);
                        let ok = self.b.binop_imm(BinOp::Ne, v, min);
                        self.emit_guard(ok, 5, "integer ABS overflow");
                    }
                    let mask = self.b.binop_imm(BinOp::Shr, v, 63);
                    let x = self.b.binop(BinOp::Xor, v, mask);
                    let res = self.b.binop(BinOp::Sub, x, mask);
                    self.renormalize(res, expr.ty)
                } else {
                    v
                }
            }
            TypedExprKind::Cap(inner) => {
                let ch = self.emit_expr(inner);
                let ge_a = self.b.binop_imm(BinOp::Uge, ch, b'a' as i64);
                let le_z = self.b.binop_imm(BinOp::Ule, ch, b'z' as i64);
                let is_lo = self.b.binop(BinOp::And, ge_a, le_z);
                let delta = self.b.binop_imm(BinOp::Shl, is_lo, 5);
                self.b.binop(BinOp::Sub, ch, delta)
            }
            TypedExprKind::Odd(inner) => {
                let v = self.emit_expr(inner);
                self.b.binop_imm(BinOp::And, v, 1)
            }
            TypedExprKind::OpenHigh(dim) => self.emit_open_dim(dim),
            TypedExprKind::Length { source, high } => {
                let ptr = self.emit_open_source_ptr(source);
                let hi = self.emit_open_dim(high);
                let max_len = self.b.binop_imm(BinOp::Add, hi, 1);
                let idx_slot = self.b.alloc_synthetic_local();
                let zero = self.b.imm(0);
                self.b.store_local(idx_slot, zero, StoreKind::I64);
                let head = self.b.new_block();
                let check_ch = self.b.new_block();
                let step = self.b.new_block();
                let exit = self.b.new_block();
                self.b.jmp(head);
                self.b.switch_to(head);
                let i = self.b.load_local(idx_slot, LoadKind::I64);
                let in_bounds = self.b.binop(BinOp::Ult, i, max_len);
                self.b.branch_zero(in_bounds, exit, check_ch);
                self.b.switch_to(check_ch);
                let p = self.b.binop(BinOp::Add, ptr, i);
                let ch = self.b.load(p, LoadKind::U8);
                self.b.branch_zero(ch, exit, step);
                self.b.switch_to(step);
                let next = self.b.binop_imm(BinOp::Add, i, 1);
                self.b.store_local(idx_slot, next, StoreKind::I64);
                self.b.jmp(head);
                self.b.switch_to(exit);
                self.b.load_local(idx_slot, LoadKind::U32)
            }
        }
    }

    fn emit_binary(
        &mut self,
        op: TypedBinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        res_ty: M2TypeId,
    ) -> ValueId {
        if matches!(op, TypedBinaryOp::BoolAnd | TypedBinaryOp::BoolOr) {
            let slot = self.b.alloc_synthetic_local();
            let lv = self.emit_expr(lhs);
            let eval_rhs = self.b.new_block();
            let merge = self.b.new_block();
            if op == TypedBinaryOp::BoolAnd {
                let zero = self.b.imm(0);
                self.b.store_local(slot, zero, StoreKind::I8);
                self.b.branch_zero(lv, merge, eval_rhs);
            } else {
                let one = self.b.imm(1);
                self.b.store_local(slot, one, StoreKind::I8);
                self.b.branch_nonzero(lv, merge, eval_rhs);
            }
            self.b.switch_to(eval_rhs);
            let rv = self.emit_expr(rhs);
            let rb = self.b.binop_imm(BinOp::Ne, rv, 0);
            self.b.store_local(slot, rb, StoreKind::I8);
            self.b.jmp(merge);
            self.b.switch_to(merge);
            return self.b.load_local(slot, LoadKind::U8);
        }

        let lv = self.emit_expr(lhs);
        let rv = self.emit_expr(rhs);
        let is_f32 = self.types().real_width(res_ty) == Some(RealWidth::F32);
        match op {
            TypedBinaryOp::IntAdd | TypedBinaryOp::IntSub | TypedBinaryOp::IntMul => {
                self.emit_checked_int_binop(op, lv, rv, res_ty)
            }
            TypedBinaryOp::BitAnd => {
                let r = self.b.binop(BinOp::And, lv, rv);
                self.renormalize(r, res_ty)
            }
            TypedBinaryOp::BitOr => {
                let r = self.b.binop(BinOp::Or, lv, rv);
                self.renormalize(r, res_ty)
            }
            TypedBinaryOp::BitXor => {
                let r = self.b.binop(BinOp::Xor, lv, rv);
                self.renormalize(r, res_ty)
            }
            TypedBinaryOp::IntDivFloor => {
                if self.module.runtime_checks {
                    let nz = self.b.binop_imm(BinOp::Ne, rv, 0);
                    self.emit_guard(nz, 6, "integer division by zero");
                    if let Some((width, true)) = self.int_kind(res_ty) {
                        let (min, _, _) = Self::int_min_max(width, true);
                        let is_min = self.b.binop_imm(BinOp::Eq, lv, min);
                        let is_neg1 = self.b.binop_imm(BinOp::Eq, rv, -1);
                        let ovf = self.b.binop(BinOp::And, is_min, is_neg1);
                        let ok = self.b.binop_imm(BinOp::Eq, ovf, 0);
                        self.emit_guard(ok, 5, "integer division overflow");
                    }
                }
                let q = self.b.binop(BinOp::Div, lv, rv);
                let r = self.b.binop(BinOp::Mod, lv, rv);
                let r_nz = self.b.binop_imm(BinOp::Ne, r, 0);
                let xr = self.b.binop(BinOp::Xor, r, rv);
                let diff_sign = self.b.binop_imm(BinOp::Lt, xr, 0);
                let adj = self.b.binop(BinOp::And, r_nz, diff_sign);
                let res = self.b.binop(BinOp::Sub, q, adj);
                self.renormalize(res, res_ty)
            }
            TypedBinaryOp::IntDivTrunc => {
                if self.module.runtime_checks {
                    let nz = self.b.binop_imm(BinOp::Ne, rv, 0);
                    self.emit_guard(nz, 6, "integer division by zero");
                    if let Some((width, true)) = self.int_kind(res_ty) {
                        let (min, _, _) = Self::int_min_max(width, true);
                        let is_min = self.b.binop_imm(BinOp::Eq, lv, min);
                        let is_neg1 = self.b.binop_imm(BinOp::Eq, rv, -1);
                        let ovf = self.b.binop(BinOp::And, is_min, is_neg1);
                        let ok = self.b.binop_imm(BinOp::Eq, ovf, 0);
                        self.emit_guard(ok, 5, "integer division overflow");
                    }
                }
                let q = self.b.binop(BinOp::Div, lv, rv);
                self.renormalize(q, res_ty)
            }
            TypedBinaryOp::IntModFloor => {
                if self.module.runtime_checks {
                    let nz = self.b.binop_imm(BinOp::Ne, rv, 0);
                    self.emit_guard(nz, 6, "integer modulo by zero");
                }
                if self.int_kind(res_ty) == Some((IntWidth::I64, true)) {
                    let res_slot = self.b.alloc_synthetic_local();
                    let zero = self.b.imm(0);
                    self.b.store_local(res_slot, zero, StoreKind::I64);
                    let is_neg1 = self.b.binop_imm(BinOp::Eq, rv, -1);
                    let do_blk = self.b.new_block();
                    let merge = self.b.new_block();
                    self.b.branch_nonzero(is_neg1, merge, do_blk);
                    self.b.switch_to(do_blk);
                    let r = self.b.binop(BinOp::Mod, lv, rv);
                    let r_nz = self.b.binop_imm(BinOp::Ne, r, 0);
                    let xr = self.b.binop(BinOp::Xor, r, rv);
                    let diff_sign = self.b.binop_imm(BinOp::Lt, xr, 0);
                    let adj = self.b.binop(BinOp::And, r_nz, diff_sign);
                    let mask = self.b.neg(adj);
                    let add_b = self.b.binop(BinOp::And, rv, mask);
                    let res = self.b.binop(BinOp::Add, r, add_b);
                    self.b.store_local(res_slot, res, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(merge);
                    self.b.load_local(res_slot, LoadKind::I64)
                } else {
                    let r = self.b.binop(BinOp::Mod, lv, rv);
                    let r_nz = self.b.binop_imm(BinOp::Ne, r, 0);
                    let xr = self.b.binop(BinOp::Xor, r, rv);
                    let diff_sign = self.b.binop_imm(BinOp::Lt, xr, 0);
                    let adj = self.b.binop(BinOp::And, r_nz, diff_sign);
                    let mask = self.b.neg(adj);
                    let add_b = self.b.binop(BinOp::And, rv, mask);
                    let res = self.b.binop(BinOp::Add, r, add_b);
                    self.renormalize(res, res_ty)
                }
            }
            TypedBinaryOp::IntRem => {
                if self.module.runtime_checks {
                    let nz = self.b.binop_imm(BinOp::Ne, rv, 0);
                    self.emit_guard(nz, 6, "integer remainder by zero");
                }
                if self.int_kind(res_ty) == Some((IntWidth::I64, true)) {
                    let res_slot = self.b.alloc_synthetic_local();
                    let zero = self.b.imm(0);
                    self.b.store_local(res_slot, zero, StoreKind::I64);
                    let is_neg1 = self.b.binop_imm(BinOp::Eq, rv, -1);
                    let do_blk = self.b.new_block();
                    let merge = self.b.new_block();
                    self.b.branch_nonzero(is_neg1, merge, do_blk);
                    self.b.switch_to(do_blk);
                    let r = self.b.binop(BinOp::Mod, lv, rv);
                    self.b.store_local(res_slot, r, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(merge);
                    self.b.load_local(res_slot, LoadKind::I64)
                } else {
                    let r = self.b.binop(BinOp::Mod, lv, rv);
                    self.renormalize(r, res_ty)
                }
            }
            TypedBinaryOp::UIntDiv => {
                if self.module.runtime_checks {
                    let nz = self.b.binop_imm(BinOp::Ne, rv, 0);
                    self.emit_guard(nz, 6, "unsigned division by zero");
                }
                let r = self.b.binop(BinOp::Divu, lv, rv);
                self.renormalize(r, res_ty)
            }
            TypedBinaryOp::UIntMod => {
                if self.module.runtime_checks {
                    let nz = self.b.binop_imm(BinOp::Ne, rv, 0);
                    self.emit_guard(nz, 6, "unsigned modulo by zero");
                }
                let r = self.b.binop(BinOp::Modu, lv, rv);
                self.renormalize(r, res_ty)
            }
            TypedBinaryOp::RealAdd => {
                let r = self.b.binop(BinOp::Fadd, lv, rv);
                let r = if is_f32 { self.b.mark_f32(r) } else { r };
                if self.module.runtime_checks {
                    self.emit_fp_finite_check(r, is_f32, 7, "real addition overflow");
                }
                r
            }
            TypedBinaryOp::RealSub => {
                let r = self.b.binop(BinOp::Fsub, lv, rv);
                let r = if is_f32 { self.b.mark_f32(r) } else { r };
                if self.module.runtime_checks {
                    self.emit_fp_finite_check(r, is_f32, 7, "real subtraction overflow");
                }
                r
            }
            TypedBinaryOp::RealMul => {
                let r = self.b.binop(BinOp::Fmul, lv, rv);
                let r = if is_f32 { self.b.mark_f32(r) } else { r };
                if self.module.runtime_checks {
                    self.emit_fp_finite_check(r, is_f32, 7, "real multiplication overflow");
                }
                r
            }
            TypedBinaryOp::RealDiv => {
                if self.module.runtime_checks {
                    let zero = if is_f32 {
                        self.b.imm_f32(0.0f32.to_bits())
                    } else {
                        self.b.imm(0.0f64.to_bits() as i64)
                    };
                    let nz = self.b.binop(BinOp::Fne, rv, zero);
                    self.emit_guard(nz, 8, "real division by zero");
                }
                let r = self.b.binop(BinOp::Fdiv, lv, rv);
                let r = if is_f32 { self.b.mark_f32(r) } else { r };
                if self.module.runtime_checks {
                    self.emit_fp_finite_check(r, is_f32, 7, "real division overflow");
                }
                r
            }
            TypedBinaryOp::SetUnion => self.b.binop(BinOp::Or, lv, rv),
            TypedBinaryOp::SetDiff => {
                let inv = self.b.binop_imm(BinOp::Xor, rv, -1);
                self.b.binop(BinOp::And, lv, inv)
            }
            TypedBinaryOp::SetInter => self.b.binop(BinOp::And, lv, rv),
            TypedBinaryOp::SetSymDiff => self.b.binop(BinOp::Xor, lv, rv),
            TypedBinaryOp::SetEq => {
                if let Some((_, _, words)) = self.types().set_info(lhs.ty)
                    && words > 1
                {
                    self.emit_wide_set_cmp(TypedBinaryOp::SetEq, lv, rv, words)
                } else {
                    self.b.binop(BinOp::Eq, lv, rv)
                }
            }
            TypedBinaryOp::SetNe => {
                if let Some((_, _, words)) = self.types().set_info(lhs.ty)
                    && words > 1
                {
                    self.emit_wide_set_cmp(TypedBinaryOp::SetNe, lv, rv, words)
                } else {
                    self.b.binop(BinOp::Ne, lv, rv)
                }
            }
            TypedBinaryOp::SetSubset => {
                if let Some((_, _, words)) = self.types().set_info(lhs.ty)
                    && words > 1
                {
                    self.emit_wide_set_cmp(TypedBinaryOp::SetSubset, lv, rv, words)
                } else {
                    let inv = self.b.binop_imm(BinOp::Xor, rv, -1);
                    let rem = self.b.binop(BinOp::And, lv, inv);
                    self.b.binop_imm(BinOp::Eq, rem, 0)
                }
            }
            TypedBinaryOp::SetSuperset => {
                if let Some((_, _, words)) = self.types().set_info(lhs.ty)
                    && words > 1
                {
                    self.emit_wide_set_cmp(TypedBinaryOp::SetSuperset, lv, rv, words)
                } else {
                    let inv = self.b.binop_imm(BinOp::Xor, lv, -1);
                    let rem = self.b.binop(BinOp::And, rv, inv);
                    self.b.binop_imm(BinOp::Eq, rem, 0)
                }
            }
            TypedBinaryOp::SetStrictSubset => {
                if let Some((_, _, words)) = self.types().set_info(lhs.ty)
                    && words > 1
                {
                    let sub = self.emit_wide_set_cmp(TypedBinaryOp::SetSubset, lv, rv, words);
                    let neq = self.emit_wide_set_cmp(TypedBinaryOp::SetNe, lv, rv, words);
                    self.b.binop(BinOp::And, sub, neq)
                } else {
                    let inv = self.b.binop_imm(BinOp::Xor, rv, -1);
                    let rem = self.b.binop(BinOp::And, lv, inv);
                    let sub = self.b.binop_imm(BinOp::Eq, rem, 0);
                    let neq = self.b.binop(BinOp::Ne, lv, rv);
                    self.b.binop(BinOp::And, sub, neq)
                }
            }
            TypedBinaryOp::SetStrictSuperset => {
                if let Some((_, _, words)) = self.types().set_info(lhs.ty)
                    && words > 1
                {
                    let sup = self.emit_wide_set_cmp(TypedBinaryOp::SetSuperset, lv, rv, words);
                    let neq = self.emit_wide_set_cmp(TypedBinaryOp::SetNe, lv, rv, words);
                    self.b.binop(BinOp::And, sup, neq)
                } else {
                    let inv = self.b.binop_imm(BinOp::Xor, lv, -1);
                    let rem = self.b.binop(BinOp::And, rv, inv);
                    let sup = self.b.binop_imm(BinOp::Eq, rem, 0);
                    let neq = self.b.binop(BinOp::Ne, lv, rv);
                    self.b.binop(BinOp::And, sup, neq)
                }
            }
            TypedBinaryOp::SetIn { low, high } => {
                if self.types().is_wide_set(rhs.ty) {
                    self.emit_wide_set_in(lv, rv, low, high)
                } else {
                    let idx = if low == 0 {
                        lv
                    } else {
                        self.b.binop_imm(BinOp::Sub, lv, low as i64)
                    };
                    let in_range = self.b.binop_imm(BinOp::Ule, idx, (high - low) as i64);
                    let shifted = self.b.binop(BinOp::Shru, rv, idx);
                    let bit = self.b.binop_imm(BinOp::And, shifted, 1);
                    self.b.binop(BinOp::And, in_range, bit)
                }
            }
            TypedBinaryOp::ComplexEq | TypedBinaryOp::ComplexNe => {
                let rw = self.types().complex_width(lhs.ty).unwrap_or(RealWidth::F64);
                let (lk, step) = match rw {
                    RealWidth::F32 => (LoadKind::F32, 4i64),
                    RealWidth::F64 => (LoadKind::F64, 8i64),
                };
                let ar = self.b.load(lv, lk);
                let l_im = self.b.binop_imm(BinOp::Add, lv, step);
                let ai = self.b.load(l_im, lk);
                let br = self.b.load(rv, lk);
                let r_im = self.b.binop_imm(BinOp::Add, rv, step);
                let bi = self.b.load(r_im, lk);
                if op == TypedBinaryOp::ComplexEq {
                    let eq_r = self.b.binop(BinOp::Feq, ar, br);
                    let eq_i = self.b.binop(BinOp::Feq, ai, bi);
                    self.b.binop(BinOp::And, eq_r, eq_i)
                } else {
                    let ne_r = self.b.binop(BinOp::Fne, ar, br);
                    let ne_i = self.b.binop(BinOp::Fne, ai, bi);
                    self.b.binop(BinOp::Or, ne_r, ne_i)
                }
            }
            TypedBinaryOp::ComplexAdd
            | TypedBinaryOp::ComplexSub
            | TypedBinaryOp::ComplexMul
            | TypedBinaryOp::ComplexDiv => unreachable!(),
            TypedBinaryOp::IntEq => self.b.binop(BinOp::Eq, lv, rv),
            TypedBinaryOp::IntNe => self.b.binop(BinOp::Ne, lv, rv),
            TypedBinaryOp::IntLt => self.b.binop(BinOp::Lt, lv, rv),
            TypedBinaryOp::IntLe => self.b.binop(BinOp::Le, lv, rv),
            TypedBinaryOp::IntGt => self.b.binop(BinOp::Gt, lv, rv),
            TypedBinaryOp::IntGe => self.b.binop(BinOp::Ge, lv, rv),
            TypedBinaryOp::UIntLt => self.b.binop(BinOp::Ult, lv, rv),
            TypedBinaryOp::UIntLe => self.b.binop(BinOp::Ule, lv, rv),
            TypedBinaryOp::UIntGt => self.b.binop(BinOp::Ugt, lv, rv),
            TypedBinaryOp::UIntGe => self.b.binop(BinOp::Uge, lv, rv),
            TypedBinaryOp::RealEq => self.b.binop(BinOp::Feq, lv, rv),
            TypedBinaryOp::RealNe => self.b.binop(BinOp::Fne, lv, rv),
            TypedBinaryOp::RealLt => self.b.binop(BinOp::Flt, lv, rv),
            TypedBinaryOp::RealLe => self.b.binop(BinOp::Fle, lv, rv),
            TypedBinaryOp::RealGt => self.b.binop(BinOp::Fgt, lv, rv),
            TypedBinaryOp::RealGe => self.b.binop(BinOp::Fge, lv, rv),
            TypedBinaryOp::BoolAnd | TypedBinaryOp::BoolOr => unreachable!(),
        }
    }

    fn emit_set_ctor(&mut self, low: i128, elements: &[TypedSetElem], ty: M2TypeId) -> ValueId {
        let (slo, shi, _) = self.types().set_info(ty).unwrap_or((low, low + 63, 1));
        let max_idx = (shi - slo) as i64;
        let full_mask: i64 = if max_idx >= 63 {
            -1i64
        } else {
            ((1u64 << ((max_idx + 1) as u32)) - 1) as i64
        };
        let slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(slot, zero, StoreKind::I64);
        for el in elements {
            match el {
                TypedSetElem::Single(e) => {
                    let ev = self.emit_expr(e);
                    let shift = if low == 0 {
                        ev
                    } else {
                        self.b.binop_imm(BinOp::Sub, ev, low as i64)
                    };
                    let in_range = self.b.binop_imm(BinOp::Ule, shift, max_idx);
                    if self.module.runtime_checks {
                        self.emit_guard(in_range, 1, "set element out of range");
                        let one = self.b.imm(1);
                        let bit = self.b.binop(BinOp::Shl, one, shift);
                        let cur = self.b.load_local(slot, LoadKind::I64);
                        let merged = self.b.binop(BinOp::Or, cur, bit);
                        self.b.store_local(slot, merged, StoreKind::I64);
                    } else {
                        let do_blk = self.b.new_block();
                        let merge = self.b.new_block();
                        self.b.branch_zero(in_range, merge, do_blk);
                        self.b.switch_to(do_blk);
                        let one = self.b.imm(1);
                        let bit = self.b.binop(BinOp::Shl, one, shift);
                        let cur = self.b.load_local(slot, LoadKind::I64);
                        let merged = self.b.binop(BinOp::Or, cur, bit);
                        self.b.store_local(slot, merged, StoreKind::I64);
                        self.b.jmp(merge);
                        self.b.switch_to(merge);
                    }
                }
                TypedSetElem::Range(lo_e, hi_e) => {
                    let lo = self.emit_expr(lo_e);
                    let hi = self.emit_expr(hi_e);
                    let valid = self.b.binop(BinOp::Le, lo, hi);
                    let do_blk = self.b.new_block();
                    let merge = self.b.new_block();
                    self.b.branch_zero(valid, merge, do_blk);
                    self.b.switch_to(do_blk);
                    let lo_off = if low == 0 {
                        lo
                    } else {
                        self.b.binop_imm(BinOp::Sub, lo, low as i64)
                    };
                    let hi_off = if low == 0 {
                        hi
                    } else {
                        self.b.binop_imm(BinOp::Sub, hi, low as i64)
                    };
                    let ok_lo = self.b.binop_imm(BinOp::Ule, lo_off, max_idx);
                    let ok_hi = self.b.binop_imm(BinOp::Ule, hi_off, max_idx);
                    let in_range = self.b.binop(BinOp::And, ok_lo, ok_hi);
                    if self.module.runtime_checks {
                        self.emit_guard(in_range, 1, "set range out of bounds");
                    }
                    let apply_blk = self.b.new_block();
                    self.b.branch_zero(in_range, merge, apply_blk);
                    self.b.switch_to(apply_blk);
                    let diff = self.b.binop(BinOp::Sub, hi_off, lo_off);
                    let width = self.b.binop_imm(BinOp::Add, diff, 1);
                    let sixty_four = self.b.imm(64);
                    let rsh = self.b.binop(BinOp::Sub, sixty_four, width);
                    let all_ones = self.b.imm(-1);
                    let mask = self.b.binop(BinOp::Shru, all_ones, rsh);
                    let placed = self.b.binop(BinOp::Shl, mask, lo_off);
                    let cur = self.b.load_local(slot, LoadKind::I64);
                    let merged = self.b.binop(BinOp::Or, cur, placed);
                    self.b.store_local(slot, merged, StoreKind::I64);
                    self.b.jmp(merge);
                    self.b.switch_to(merge);
                }
            }
        }
        let acc = self.b.load_local(slot, LoadKind::I64);
        if full_mask != -1 {
            self.b.binop_imm(BinOp::And, acc, full_mask)
        } else {
            acc
        }
    }

    fn emit_temp_aggregate(&mut self, expr: &TypedExpr) -> ValueId {
        let resolved = self.types().resolve_opaque(expr.ty);
        let t = self.types().get(resolved);
        let slot = self.b.alloc_synthetic_struct(t.size as i64, t.align as i64);
        let addr = self.b.local_addr(slot);
        self.emit_store_aggregate(addr, expr);
        addr
    }

    fn emit_complex_binop_into(
        &mut self,
        op: TypedBinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        ty: M2TypeId,
        dst_addr: ValueId,
    ) {
        let rw = self.types().complex_width(ty).unwrap_or(RealWidth::F64);
        let is_f32 = rw == RealWidth::F32;
        let (lk, sk, step) = if is_f32 {
            (LoadKind::F32, StoreKind::F32, 4i64)
        } else {
            (LoadKind::F64, StoreKind::F64, 8i64)
        };
        let laddr = self.emit_expr(lhs);
        let raddr = self.emit_expr(rhs);
        let ar = self.b.load(laddr, lk);
        let l_im = self.b.binop_imm(BinOp::Add, laddr, step);
        let ai = self.b.load(l_im, lk);
        let br = self.b.load(raddr, lk);
        let r_im = self.b.binop_imm(BinOp::Add, raddr, step);
        let bi = self.b.load(r_im, lk);
        let fop = |b: &mut SsaBuilder, bop: BinOp, x: ValueId, y: ValueId| {
            let v = b.binop(bop, x, y);
            if is_f32 { b.mark_f32(v) } else { v }
        };
        let (rr, ri) = match op {
            TypedBinaryOp::ComplexAdd => (
                fop(self.b, BinOp::Fadd, ar, br),
                fop(self.b, BinOp::Fadd, ai, bi),
            ),
            TypedBinaryOp::ComplexSub => (
                fop(self.b, BinOp::Fsub, ar, br),
                fop(self.b, BinOp::Fsub, ai, bi),
            ),
            TypedBinaryOp::ComplexMul => {
                let p1 = fop(self.b, BinOp::Fmul, ar, br);
                let p2 = fop(self.b, BinOp::Fmul, ai, bi);
                let p3 = fop(self.b, BinOp::Fmul, ar, bi);
                let p4 = fop(self.b, BinOp::Fmul, ai, br);
                (
                    fop(self.b, BinOp::Fsub, p1, p2),
                    fop(self.b, BinOp::Fadd, p3, p4),
                )
            }
            TypedBinaryOp::ComplexDiv => {
                // Smith's scaled complex division prevents spurious overflow/underflow
                // in `br*br + bi*bi` for large/small operands.
                let zero = if is_f32 {
                    self.b.imm_f32(0.0f32.to_bits())
                } else {
                    self.b.imm(0.0f64.to_bits() as i64)
                };
                if self.module.runtime_checks {
                    let nz_r = self.b.binop(BinOp::Fne, br, zero);
                    let nz_i = self.b.binop(BinOp::Fne, bi, zero);
                    let nz = self.b.binop(BinOp::Or, nz_r, nz_i);
                    self.emit_guard(nz, 10, "complex division by zero");
                }
                let fabs_intr = if is_f32 {
                    Intrinsic::Fabsf as i64
                } else {
                    Intrinsic::Fabs as i64
                };
                let mut abr = self.b.intrinsic(fabs_intr, alloc::vec![br]);
                let mut abi_v = self.b.intrinsic(fabs_intr, alloc::vec![bi]);
                if is_f32 {
                    abr = self.b.mark_f32(abr);
                    abi_v = self.b.mark_f32(abi_v);
                }
                let rr_slot = self.b.alloc_synthetic_local();
                let ri_slot = self.b.alloc_synthetic_local();
                let ge = self.b.binop(BinOp::Fge, abr, abi_v);
                let ge_blk = self.b.new_block();
                let lt_blk = self.b.new_block();
                let merge_blk = self.b.new_block();
                self.b.branch_zero(ge, lt_blk, ge_blk);
                self.b.switch_to(ge_blk);
                let r1 = fop(self.b, BinOp::Fdiv, bi, br);
                let bi_r1 = fop(self.b, BinOp::Fmul, bi, r1);
                let d1 = fop(self.b, BinOp::Fadd, br, bi_r1);
                let ai_r1 = fop(self.b, BinOp::Fmul, ai, r1);
                let nr1 = fop(self.b, BinOp::Fadd, ar, ai_r1);
                let ar_r1 = fop(self.b, BinOp::Fmul, ar, r1);
                let ni1 = fop(self.b, BinOp::Fsub, ai, ar_r1);
                let qr1 = fop(self.b, BinOp::Fdiv, nr1, d1);
                let qi1 = fop(self.b, BinOp::Fdiv, ni1, d1);
                self.b.store_local(rr_slot, qr1, sk);
                self.b.store_local(ri_slot, qi1, sk);
                self.b.jmp(merge_blk);
                self.b.switch_to(lt_blk);
                let r2 = fop(self.b, BinOp::Fdiv, br, bi);
                let br_r2 = fop(self.b, BinOp::Fmul, br, r2);
                let d2 = fop(self.b, BinOp::Fadd, bi, br_r2);
                let ar_r2 = fop(self.b, BinOp::Fmul, ar, r2);
                let nr2 = fop(self.b, BinOp::Fadd, ar_r2, ai);
                let ai_r2 = fop(self.b, BinOp::Fmul, ai, r2);
                let ni2 = fop(self.b, BinOp::Fsub, ai_r2, ar);
                let qr2 = fop(self.b, BinOp::Fdiv, nr2, d2);
                let qi2 = fop(self.b, BinOp::Fdiv, ni2, d2);
                self.b.store_local(rr_slot, qr2, sk);
                self.b.store_local(ri_slot, qi2, sk);
                self.b.jmp(merge_blk);
                self.b.switch_to(merge_blk);
                (
                    self.b.load_local(rr_slot, lk),
                    self.b.load_local(ri_slot, lk),
                )
            }
            _ => unreachable!(),
        };
        if self.module.runtime_checks {
            self.emit_fp_finite_check(rr, is_f32, 9, "complex arithmetic overflow");
            self.emit_fp_finite_check(ri, is_f32, 9, "complex arithmetic overflow");
        }
        self.b.store(dst_addr, rr, sk);
        let dst_im = self.b.binop_imm(BinOp::Add, dst_addr, step);
        self.b.store(dst_im, ri, sk);
    }

    fn emit_wide_set_set_bit(&mut self, base: ValueId, idx: ValueId, max_idx: i64) {
        let in_range = self.b.binop_imm(BinOp::Ule, idx, max_idx);
        let do_blk = self.b.new_block();
        let merge = self.b.new_block();
        self.b.branch_zero(in_range, merge, do_blk);
        self.b.switch_to(do_blk);
        let word_idx = self.b.binop_imm(BinOp::Shru, idx, 6);
        let byte_off = self.b.binop_imm(BinOp::Shl, word_idx, 3);
        let waddr = self.b.binop(BinOp::Add, base, byte_off);
        let bit_idx = self.b.binop_imm(BinOp::And, idx, 63);
        let one = self.b.imm(1);
        let bit = self.b.binop(BinOp::Shl, one, bit_idx);
        let cur = self.b.load(waddr, LoadKind::I64);
        let updated = self.b.binop(BinOp::Or, cur, bit);
        self.b.store(waddr, updated, StoreKind::I64);
        self.b.jmp(merge);
        self.b.switch_to(merge);
    }

    fn emit_wide_set_ctor_into(
        &mut self,
        low: i128,
        elements: &[TypedSetElem],
        ty: M2TypeId,
        dst_addr: ValueId,
    ) {
        let (slo, shi, words) = self.types().set_info(ty).unwrap_or((low, low + 63, 1));
        let max_idx = (shi - slo) as i64;
        self.b.mzero(dst_addr, words as i64 * 8, 8);
        for el in elements {
            match el {
                TypedSetElem::Single(e) => {
                    let ev = self.emit_expr(e);
                    let idx = if low == 0 {
                        ev
                    } else {
                        self.b.binop_imm(BinOp::Sub, ev, low as i64)
                    };
                    if self.module.runtime_checks {
                        let ok = self.b.binop_imm(BinOp::Ule, idx, max_idx);
                        self.emit_guard(ok, 1, "set element out of range");
                    }
                    self.emit_wide_set_set_bit(dst_addr, idx, max_idx);
                }
                TypedSetElem::Range(lo_e, hi_e) => {
                    let lo = self.emit_expr(lo_e);
                    let hi = self.emit_expr(hi_e);
                    let valid = self.b.binop(BinOp::Le, lo, hi);
                    let do_blk = self.b.new_block();
                    let exit = self.b.new_block();
                    self.b.branch_zero(valid, exit, do_blk);
                    self.b.switch_to(do_blk);
                    let lo_off = if low == 0 {
                        lo
                    } else {
                        self.b.binop_imm(BinOp::Sub, lo, low as i64)
                    };
                    let hi_off = if low == 0 {
                        hi
                    } else {
                        self.b.binop_imm(BinOp::Sub, hi, low as i64)
                    };
                    let ok_lo = self.b.binop_imm(BinOp::Ule, lo_off, max_idx);
                    let ok_hi = self.b.binop_imm(BinOp::Ule, hi_off, max_idx);
                    let in_range = self.b.binop(BinOp::And, ok_lo, ok_hi);
                    if self.module.runtime_checks {
                        self.emit_guard(in_range, 1, "set range out of bounds");
                    }
                    let loop_init = self.b.new_block();
                    self.b.branch_zero(in_range, exit, loop_init);
                    self.b.switch_to(loop_init);
                    let cur_slot = self.b.alloc_synthetic_local();
                    self.b.store_local(cur_slot, lo_off, StoreKind::I64);
                    let head = self.b.new_block();
                    let body = self.b.new_block();
                    self.b.jmp(head);
                    self.b.switch_to(head);
                    let cur = self.b.load_local(cur_slot, LoadKind::I64);
                    let cond = self.b.binop(BinOp::Ule, cur, hi_off);
                    self.b.branch_zero(cond, exit, body);
                    self.b.switch_to(body);
                    self.emit_wide_set_rmw_bit(dst_addr, cur, true);
                    let cur2 = self.b.load_local(cur_slot, LoadKind::I64);
                    let next = self.b.binop_imm(BinOp::Add, cur2, 1);
                    self.b.store_local(cur_slot, next, StoreKind::I64);
                    self.b.jmp(head);
                    self.b.switch_to(exit);
                }
            }
        }
    }

    fn emit_wide_set_binop_into(
        &mut self,
        op: TypedBinaryOp,
        lhs: &TypedExpr,
        rhs: &TypedExpr,
        ty: M2TypeId,
        dst_addr: ValueId,
    ) {
        let (_, _, words) = self.types().set_info(ty).unwrap_or((0, 63, 1));
        let laddr = self.emit_expr(lhs);
        let raddr = self.emit_expr(rhs);
        let idx_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(idx_slot, zero, StoreKind::I64);
        let head = self.b.new_block();
        let body = self.b.new_block();
        let exit = self.b.new_block();
        self.b.jmp(head);
        self.b.switch_to(head);
        let i = self.b.load_local(idx_slot, LoadKind::I64);
        let cond = self.b.binop_imm(BinOp::Ult, i, words as i64);
        self.b.branch_zero(cond, exit, body);
        self.b.switch_to(body);
        let off = self.b.binop_imm(BinOp::Shl, i, 3);
        let lp = self.b.binop(BinOp::Add, laddr, off);
        let rp = self.b.binop(BinOp::Add, raddr, off);
        let dp = self.b.binop(BinOp::Add, dst_addr, off);
        let lw = self.b.load(lp, LoadKind::I64);
        let rw = self.b.load(rp, LoadKind::I64);
        let res = match op {
            TypedBinaryOp::SetUnion => self.b.binop(BinOp::Or, lw, rw),
            TypedBinaryOp::SetDiff => {
                let inv = self.b.binop_imm(BinOp::Xor, rw, -1);
                self.b.binop(BinOp::And, lw, inv)
            }
            TypedBinaryOp::SetInter => self.b.binop(BinOp::And, lw, rw),
            TypedBinaryOp::SetSymDiff => self.b.binop(BinOp::Xor, lw, rw),
            _ => unreachable!(),
        };
        self.b.store(dp, res, StoreKind::I64);
        let next = self.b.binop_imm(BinOp::Add, i, 1);
        self.b.store_local(idx_slot, next, StoreKind::I64);
        self.b.jmp(head);
        self.b.switch_to(exit);
    }

    fn emit_wide_set_complement_into(
        &mut self,
        operand: &TypedExpr,
        ty: M2TypeId,
        dst_addr: ValueId,
    ) {
        let (lo, hi, words) = self.types().set_info(ty).unwrap_or((0, 63, 1));
        let nbits = (hi - lo + 1).max(1) as u64;
        let saddr = self.emit_expr(operand);
        let idx_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(idx_slot, zero, StoreKind::I64);
        let head = self.b.new_block();
        let body = self.b.new_block();
        let exit = self.b.new_block();
        self.b.jmp(head);
        self.b.switch_to(head);
        let i = self.b.load_local(idx_slot, LoadKind::I64);
        let cond = self.b.binop_imm(BinOp::Ult, i, words as i64);
        self.b.branch_zero(cond, exit, body);
        self.b.switch_to(body);
        let off = self.b.binop_imm(BinOp::Shl, i, 3);
        let sp = self.b.binop(BinOp::Add, saddr, off);
        let dp = self.b.binop(BinOp::Add, dst_addr, off);
        let sw = self.b.load(sp, LoadKind::I64);
        let inv = self.b.binop_imm(BinOp::Xor, sw, -1);
        self.b.store(dp, inv, StoreKind::I64);
        let next = self.b.binop_imm(BinOp::Add, i, 1);
        self.b.store_local(idx_slot, next, StoreKind::I64);
        self.b.jmp(head);
        self.b.switch_to(exit);
        let rem_bits = (nbits % 64) as u32;
        if rem_bits != 0 {
            let last_off = ((words - 1) as i64) * 8;
            let lp = self.b.binop_imm(BinOp::Add, dst_addr, last_off);
            let lw = self.b.load(lp, LoadKind::I64);
            let mask = ((1u64 << rem_bits) - 1) as i64;
            let masked = self.b.binop_imm(BinOp::And, lw, mask);
            self.b.store(lp, masked, StoreKind::I64);
        }
    }

    fn emit_wide_set_shift_into(
        &mut self,
        set: &TypedExpr,
        shift: &TypedExpr,
        bits: u32,
        rotate: bool,
        ty: M2TypeId,
        dst_addr: ValueId,
    ) {
        let nbits = (bits as i64).max(1);
        let (_, _, words) = self.types().set_info(ty).unwrap_or((
            0,
            nbits as i128 - 1,
            (nbits as u32).div_ceil(64),
        ));
        let bytes = (words as i64) * 8;
        let src_addr = self.emit_expr(set);
        let nv = self.emit_expr(shift);
        let tmp_slot = self.b.alloc_synthetic_struct(bytes, 8);
        let tmp_addr = self.b.local_addr(tmp_slot);
        self.b.mzero(tmp_addr, bytes, 8);
        if rotate {
            let nb_v = self.b.imm(nbits);
            let rem = self.b.binop(BinOp::Mod, nv, nb_v);
            let adj = self.b.binop(BinOp::Add, rem, nb_v);
            let m = self.b.binop(BinOp::Mod, adj, nb_v);
            self.emit_wide_set_shl_or(tmp_addr, src_addr, nbits, words, m);
            let do_hi = self.b.new_block();
            let done = self.b.new_block();
            self.b.branch_zero(m, done, do_hi);
            self.b.switch_to(do_hi);
            let inv_m = self.b.binop(BinOp::Sub, nb_v, m);
            self.emit_wide_set_shr_or(tmp_addr, src_addr, nbits, words, inv_m);
            self.b.jmp(done);
            self.b.switch_to(done);
        } else {
            let is_neg = self.b.binop_imm(BinOp::Lt, nv, 0);
            let pos_blk = self.b.new_block();
            let neg_blk = self.b.new_block();
            let pos_ok = self.b.new_block();
            let neg_ok = self.b.new_block();
            let done = self.b.new_block();
            self.b.branch_zero(is_neg, pos_blk, neg_blk);
            self.b.switch_to(pos_blk);
            let in_pos = self.b.binop_imm(BinOp::Lt, nv, nbits);
            self.b.branch_zero(in_pos, done, pos_ok);
            self.b.switch_to(pos_ok);
            self.emit_wide_set_shl_or(tmp_addr, src_addr, nbits, words, nv);
            self.b.jmp(done);
            self.b.switch_to(neg_blk);
            let k = self.b.neg(nv);
            let in_neg = self.b.binop_imm(BinOp::Ult, k, nbits);
            self.b.branch_zero(in_neg, done, neg_ok);
            self.b.switch_to(neg_ok);
            self.emit_wide_set_shr_or(tmp_addr, src_addr, nbits, words, k);
            self.b.jmp(done);
            self.b.switch_to(done);
        }
        self.b.mcpy(dst_addr, tmp_addr, bytes, 8);
    }

    fn emit_wide_set_shl_or(
        &mut self,
        tmp_addr: ValueId,
        src_addr: ValueId,
        nbits: i64,
        words: u32,
        k: ValueId,
    ) {
        let ws = self.b.binop_imm(BinOp::Shru, k, 6);
        let bs = self.b.binop_imm(BinOp::And, k, 63);
        let w_total = self.b.imm(words as i64);
        let limit = self.b.binop(BinOp::Sub, w_total, ws);
        let idx_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(idx_slot, zero, StoreKind::I64);
        let bs_zero = self.b.new_block();
        let bs_nz = self.b.new_block();
        let done = self.b.new_block();
        self.b.branch_zero(bs, bs_zero, bs_nz);

        // bs == 0: tmp[i + ws] |= src[i]
        self.b.switch_to(bs_zero);
        let h0 = self.b.new_block();
        let b0 = self.b.new_block();
        self.b.jmp(h0);
        self.b.switch_to(h0);
        let i0 = self.b.load_local(idx_slot, LoadKind::I64);
        let c0 = self.b.binop(BinOp::Ult, i0, limit);
        self.b.branch_zero(c0, done, b0);
        self.b.switch_to(b0);
        let off_s0 = self.b.binop_imm(BinOp::Shl, i0, 3);
        let sp0 = self.b.binop(BinOp::Add, src_addr, off_s0);
        let sw0 = self.b.load(sp0, LoadKind::I64);
        let di0 = self.b.binop(BinOp::Add, i0, ws);
        let off_d0 = self.b.binop_imm(BinOp::Shl, di0, 3);
        let dp0 = self.b.binop(BinOp::Add, tmp_addr, off_d0);
        let cur0 = self.b.load(dp0, LoadKind::I64);
        let or0 = self.b.binop(BinOp::Or, cur0, sw0);
        self.b.store(dp0, or0, StoreKind::I64);
        let next0 = self.b.binop_imm(BinOp::Add, i0, 1);
        self.b.store_local(idx_slot, next0, StoreKind::I64);
        self.b.jmp(h0);

        // bs != 0: inv_bs = 64 - bs in 1..63
        self.b.switch_to(bs_nz);
        let sixty4 = self.b.imm(64);
        let inv_bs = self.b.binop(BinOp::Sub, sixty4, bs);
        let h1 = self.b.new_block();
        let b1 = self.b.new_block();
        let hi_blk = self.b.new_block();
        let step1 = self.b.new_block();
        self.b.jmp(h1);
        self.b.switch_to(h1);
        let i1 = self.b.load_local(idx_slot, LoadKind::I64);
        let c1 = self.b.binop(BinOp::Ult, i1, limit);
        self.b.branch_zero(c1, done, b1);
        self.b.switch_to(b1);
        let off_s1 = self.b.binop_imm(BinOp::Shl, i1, 3);
        let sp1 = self.b.binop(BinOp::Add, src_addr, off_s1);
        let sw1 = self.b.load(sp1, LoadKind::I64);
        let di1 = self.b.binop(BinOp::Add, i1, ws);
        let off_d1 = self.b.binop_imm(BinOp::Shl, di1, 3);
        let dp1 = self.b.binop(BinOp::Add, tmp_addr, off_d1);
        let cur1 = self.b.load(dp1, LoadKind::I64);
        let lo_bits = self.b.binop(BinOp::Shl, sw1, bs);
        let or1 = self.b.binop(BinOp::Or, cur1, lo_bits);
        self.b.store(dp1, or1, StoreKind::I64);
        let next_di = self.b.binop_imm(BinOp::Add, di1, 1);
        let has_hi = self.b.binop_imm(BinOp::Ult, next_di, words as i64);
        self.b.branch_zero(has_hi, step1, hi_blk);
        self.b.switch_to(hi_blk);
        let off_hi = self.b.binop_imm(BinOp::Shl, next_di, 3);
        let dp_hi = self.b.binop(BinOp::Add, tmp_addr, off_hi);
        let cur_hi = self.b.load(dp_hi, LoadKind::I64);
        let hi_bits = self.b.binop(BinOp::Shru, sw1, inv_bs);
        let or_hi = self.b.binop(BinOp::Or, cur_hi, hi_bits);
        self.b.store(dp_hi, or_hi, StoreKind::I64);
        self.b.jmp(step1);
        self.b.switch_to(step1);
        let next1 = self.b.binop_imm(BinOp::Add, i1, 1);
        self.b.store_local(idx_slot, next1, StoreKind::I64);
        self.b.jmp(h1);

        self.b.switch_to(done);
        let rem_bits = (nbits % 64) as u32;
        if rem_bits != 0 {
            let last_off = ((words - 1) as i64) * 8;
            let lp = self.b.binop_imm(BinOp::Add, tmp_addr, last_off);
            let lw = self.b.load(lp, LoadKind::I64);
            let mask = ((1u64 << rem_bits) - 1) as i64;
            let masked = self.b.binop_imm(BinOp::And, lw, mask);
            self.b.store(lp, masked, StoreKind::I64);
        }
    }

    fn emit_wide_set_shr_or(
        &mut self,
        tmp_addr: ValueId,
        src_addr: ValueId,
        nbits: i64,
        words: u32,
        k: ValueId,
    ) {
        let ws = self.b.binop_imm(BinOp::Shru, k, 6);
        let bs = self.b.binop_imm(BinOp::And, k, 63);
        let rem_bits = (nbits % 64) as u32;
        let mask_top = |b: &mut SsaBuilder, i: ValueId, w: ValueId| -> ValueId {
            if rem_bits == 0 {
                return w;
            }
            let is_last = b.binop_imm(BinOp::Eq, i, (words - 1) as i64);
            let neg_last = b.neg(is_last);
            let clear_bits = !((1u64 << rem_bits) - 1) as i64;
            let clear_mask = b.binop_imm(BinOp::And, neg_last, clear_bits);
            let keep_mask = b.binop_imm(BinOp::Xor, clear_mask, -1);
            b.binop(BinOp::And, w, keep_mask)
        };
        let idx_slot = self.b.alloc_synthetic_local();
        self.b.store_local(idx_slot, ws, StoreKind::I64);
        let bs_zero = self.b.new_block();
        let bs_nz = self.b.new_block();
        let done = self.b.new_block();
        self.b.branch_zero(bs, bs_zero, bs_nz);

        // bs == 0: tmp[i - ws] |= src_masked[i]
        self.b.switch_to(bs_zero);
        let h0 = self.b.new_block();
        let b0 = self.b.new_block();
        self.b.jmp(h0);
        self.b.switch_to(h0);
        let i0 = self.b.load_local(idx_slot, LoadKind::I64);
        let c0 = self.b.binop_imm(BinOp::Ult, i0, words as i64);
        self.b.branch_zero(c0, done, b0);
        self.b.switch_to(b0);
        let off_s0 = self.b.binop_imm(BinOp::Shl, i0, 3);
        let sp0 = self.b.binop(BinOp::Add, src_addr, off_s0);
        let sw0 = self.b.load(sp0, LoadKind::I64);
        let sw0 = mask_top(self.b, i0, sw0);
        let di0 = self.b.binop(BinOp::Sub, i0, ws);
        let off_d0 = self.b.binop_imm(BinOp::Shl, di0, 3);
        let dp0 = self.b.binop(BinOp::Add, tmp_addr, off_d0);
        let cur0 = self.b.load(dp0, LoadKind::I64);
        let or0 = self.b.binop(BinOp::Or, cur0, sw0);
        self.b.store(dp0, or0, StoreKind::I64);
        let next0 = self.b.binop_imm(BinOp::Add, i0, 1);
        self.b.store_local(idx_slot, next0, StoreKind::I64);
        self.b.jmp(h0);

        // bs != 0: inv_bs = 64 - bs in 1..63
        self.b.switch_to(bs_nz);
        let sixty4 = self.b.imm(64);
        let inv_bs = self.b.binop(BinOp::Sub, sixty4, bs);
        let h1 = self.b.new_block();
        let b1 = self.b.new_block();
        let lo_blk = self.b.new_block();
        let step1 = self.b.new_block();
        self.b.jmp(h1);
        self.b.switch_to(h1);
        let i1 = self.b.load_local(idx_slot, LoadKind::I64);
        let c1 = self.b.binop_imm(BinOp::Ult, i1, words as i64);
        self.b.branch_zero(c1, done, b1);
        self.b.switch_to(b1);
        let off_s1 = self.b.binop_imm(BinOp::Shl, i1, 3);
        let sp1 = self.b.binop(BinOp::Add, src_addr, off_s1);
        let sw1 = self.b.load(sp1, LoadKind::I64);
        let sw1 = mask_top(self.b, i1, sw1);
        let di1 = self.b.binop(BinOp::Sub, i1, ws);
        let off_d1 = self.b.binop_imm(BinOp::Shl, di1, 3);
        let dp1 = self.b.binop(BinOp::Add, tmp_addr, off_d1);
        let cur1 = self.b.load(dp1, LoadKind::I64);
        let hi_bits = self.b.binop(BinOp::Shru, sw1, bs);
        let or1 = self.b.binop(BinOp::Or, cur1, hi_bits);
        self.b.store(dp1, or1, StoreKind::I64);
        let has_lo = self.b.binop(BinOp::Ugt, i1, ws);
        self.b.branch_zero(has_lo, step1, lo_blk);
        self.b.switch_to(lo_blk);
        let prev_di = self.b.binop_imm(BinOp::Sub, di1, 1);
        let off_lo = self.b.binop_imm(BinOp::Shl, prev_di, 3);
        let dp_lo = self.b.binop(BinOp::Add, tmp_addr, off_lo);
        let cur_lo = self.b.load(dp_lo, LoadKind::I64);
        let lo_bits = self.b.binop(BinOp::Shl, sw1, inv_bs);
        let or_lo = self.b.binop(BinOp::Or, cur_lo, lo_bits);
        self.b.store(dp_lo, or_lo, StoreKind::I64);
        self.b.jmp(step1);
        self.b.switch_to(step1);
        let next1 = self.b.binop_imm(BinOp::Add, i1, 1);
        self.b.store_local(idx_slot, next1, StoreKind::I64);
        self.b.jmp(h1);

        self.b.switch_to(done);
    }

    fn emit_wide_set_cmp(
        &mut self,
        op: TypedBinaryOp,
        laddr: ValueId,
        raddr: ValueId,
        words: u32,
    ) -> ValueId {
        let idx_slot = self.b.alloc_synthetic_local();
        let res_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        let one = self.b.imm(1);
        self.b.store_local(idx_slot, zero, StoreKind::I64);
        let init_val = if op == TypedBinaryOp::SetNe {
            zero
        } else {
            one
        };
        self.b.store_local(res_slot, init_val, StoreKind::I8);
        let head = self.b.new_block();
        let body = self.b.new_block();
        let fail = self.b.new_block();
        let step = self.b.new_block();
        let exit = self.b.new_block();
        self.b.jmp(head);
        self.b.switch_to(head);
        let i = self.b.load_local(idx_slot, LoadKind::I64);
        let cond = self.b.binop_imm(BinOp::Ult, i, words as i64);
        self.b.branch_zero(cond, exit, body);
        self.b.switch_to(body);
        let off = self.b.binop_imm(BinOp::Shl, i, 3);
        let lp = self.b.binop(BinOp::Add, laddr, off);
        let rp = self.b.binop(BinOp::Add, raddr, off);
        let lw = self.b.load(lp, LoadKind::I64);
        let rw = self.b.load(rp, LoadKind::I64);
        let ok = match op {
            TypedBinaryOp::SetEq => self.b.binop(BinOp::Eq, lw, rw),
            TypedBinaryOp::SetNe => self.b.binop(BinOp::Eq, lw, rw),
            TypedBinaryOp::SetSubset => {
                let inv = self.b.binop_imm(BinOp::Xor, rw, -1);
                let rem = self.b.binop(BinOp::And, lw, inv);
                self.b.binop_imm(BinOp::Eq, rem, 0)
            }
            TypedBinaryOp::SetSuperset => {
                let inv = self.b.binop_imm(BinOp::Xor, lw, -1);
                let rem = self.b.binop(BinOp::And, rw, inv);
                self.b.binop_imm(BinOp::Eq, rem, 0)
            }
            _ => unreachable!(),
        };
        self.b.branch_zero(ok, fail, step);
        self.b.switch_to(fail);
        let fail_val = if op == TypedBinaryOp::SetNe {
            one
        } else {
            zero
        };
        self.b.store_local(res_slot, fail_val, StoreKind::I8);
        self.b.jmp(exit);
        self.b.switch_to(step);
        let next = self.b.binop_imm(BinOp::Add, i, 1);
        self.b.store_local(idx_slot, next, StoreKind::I64);
        self.b.jmp(head);
        self.b.switch_to(exit);
        self.b.load_local(res_slot, LoadKind::U8)
    }

    fn emit_wide_set_in(&mut self, elem: ValueId, base: ValueId, low: i128, high: i128) -> ValueId {
        let res_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(res_slot, zero, StoreKind::I8);
        let idx = if low == 0 {
            elem
        } else {
            self.b.binop_imm(BinOp::Sub, elem, low as i64)
        };
        let in_range = self.b.binop_imm(BinOp::Ule, idx, (high - low) as i64);
        let do_blk = self.b.new_block();
        let merge = self.b.new_block();
        self.b.branch_zero(in_range, merge, do_blk);
        self.b.switch_to(do_blk);
        let word_idx = self.b.binop_imm(BinOp::Shru, idx, 6);
        let byte_off = self.b.binop_imm(BinOp::Shl, word_idx, 3);
        let waddr = self.b.binop(BinOp::Add, base, byte_off);
        let bit_idx = self.b.binop_imm(BinOp::And, idx, 63);
        let w = self.b.load(waddr, LoadKind::I64);
        let shifted = self.b.binop(BinOp::Shru, w, bit_idx);
        let bit = self.b.binop_imm(BinOp::And, shifted, 1);
        self.b.store_local(res_slot, bit, StoreKind::I8);
        self.b.jmp(merge);
        self.b.switch_to(merge);
        self.b.load_local(res_slot, LoadKind::U8)
    }

    fn emit_convert(&mut self, inner: &TypedExpr, from: M2TypeId, to: M2TypeId) -> ValueId {
        let v = self.emit_expr(inner);
        let from_real = self.types().real_width(from);
        let to_real = self.types().real_width(to);
        match (from_real, to_real) {
            (Some(RealWidth::F32), Some(RealWidth::F64)) => self.b.fp_widen_to_f64(v),
            (Some(RealWidth::F64), Some(RealWidth::F32)) => {
                let r = self.b.fp_narrow_to_f32(v);
                if self.module.runtime_checks {
                    self.emit_fp_finite_check(r, true, 7, "real narrowing overflow");
                }
                r
            }
            (Some(_), Some(_)) => v,
            (Some(rw), None) => {
                let wide = if rw == RealWidth::F32 {
                    self.b.fp_widen_to_f64(v)
                } else {
                    v
                };
                if self.module.runtime_checks {
                    self.emit_fp_finite_check(wide, false, 7, "non-finite real conversion");
                    let bounds = if let Some((width, signed)) = self.int_kind(to) {
                        Some(match (width, signed) {
                            (IntWidth::I8, true) => (true, -129.0f64, 128.0f64),
                            (IntWidth::I8, false) => (true, -1.0f64, 256.0f64),
                            (IntWidth::I16, true) => (true, -32769.0f64, 32768.0f64),
                            (IntWidth::I16, false) => (true, -1.0f64, 65536.0f64),
                            (IntWidth::I32, true) => (true, -2147483649.0f64, 2147483648.0f64),
                            (IntWidth::I32, false) => (true, -1.0f64, 4294967296.0f64),
                            (IntWidth::I64, true) => {
                                (false, -9223372036854775808.0f64, 9223372036854775808.0f64)
                            }
                            (IntWidth::I64, false) => (true, -1.0f64, 18446744073709551616.0f64),
                        })
                    } else if let Some((lo, hi)) = self.types().ordinal_bounds(to) {
                        Some((true, (lo - 1) as f64, (hi + 1) as f64))
                    } else {
                        None
                    };
                    if let Some((lo_gt, lo_val, hi_lt)) = bounds {
                        let lo_c = self.b.imm(lo_val.to_bits() as i64);
                        let hi_c = self.b.imm(hi_lt.to_bits() as i64);
                        let c_lo =
                            self.b
                                .binop(if lo_gt { BinOp::Fgt } else { BinOp::Fge }, wide, lo_c);
                        let c_hi = self.b.binop(BinOp::Flt, wide, hi_c);
                        let ok = self.b.binop(BinOp::And, c_lo, c_hi);
                        self.emit_guard(ok, 7, "real-to-integer conversion out of range");
                    }
                }
                let kind = if self.types().is_signed_int(to) {
                    FpCastKind::FpToInt
                } else {
                    FpCastKind::UFpToInt
                };
                let i = self.b.fp_cast(kind, wide);
                let res = self.renormalize(i, to);
                self.emit_subrange_check(res, to);
                res
            }
            (None, Some(to_rw)) => {
                let kind = if self.types().is_signed_int(from) {
                    FpCastKind::IntToFp
                } else {
                    FpCastKind::UIntToFp
                };
                if to_rw == RealWidth::F32 {
                    self.b.fp_cast_to_f32(kind, v)
                } else {
                    self.b.fp_cast(kind, v)
                }
            }
            (None, None) => {
                if self.types().base_type(to) == self.types().ty_boolean {
                    if self.module.runtime_checks
                        && self.types().base_type(from) != self.types().ty_boolean
                    {
                        self.emit_ordinal_bounds_check(
                            v,
                            from,
                            0,
                            1,
                            1,
                            "ordinal conversion out of BOOLEAN range",
                        );
                    }
                    self.b.binop_imm(BinOp::Ne, v, 0)
                } else {
                    let to_resolved = self.types().resolve_opaque(to);
                    if self.module.runtime_checks {
                        if let M2TypeKind::Subrange { low, high, .. } =
                            self.types().get(to_resolved).kind
                        {
                            self.emit_ordinal_bounds_check(
                                v,
                                from,
                                low,
                                high,
                                1,
                                "value out of subrange bounds",
                            );
                        } else if let (Some((fw, fs)), Some((tw, ts))) =
                            (self.int_kind(from), self.int_kind(to))
                        {
                            self.emit_checked_int_convert(v, fw, fs, tw, ts);
                        } else if let Some((lo, hi)) = self.types().ordinal_bounds(to_resolved)
                            && self.types().is_ordinal(from)
                            && !self.types().same_type(
                                self.types().base_type(from),
                                self.types().base_type(to_resolved),
                            )
                        {
                            self.emit_ordinal_bounds_check(
                                v,
                                from,
                                lo,
                                hi,
                                1,
                                "ordinal conversion out of range",
                            );
                        }
                    }
                    self.renormalize(v, to)
                }
            }
        }
    }

    fn emit_ordinal_bounds_check(
        &mut self,
        v: ValueId,
        from: M2TypeId,
        lo: i128,
        hi: i128,
        trap_code: u32,
        msg: &'static str,
    ) {
        let from_signed = self.types().is_signed_int(from);
        if !from_signed {
            if hi < 0 {
                let fail = self.b.imm(0);
                self.emit_guard(fail, trap_code, msg);
                return;
            }
            let lo_u = lo.max(0) as u64;
            let hi_u = hi.min(u64::MAX as i128) as u64;
            if lo_u == 0 && hi_u == u64::MAX {
                return;
            }
            let ok = if lo_u == 0 {
                self.b.binop_imm(BinOp::Ule, v, hi_u as i64)
            } else if hi_u == u64::MAX {
                self.b.binop_imm(BinOp::Uge, v, lo_u as i64)
            } else {
                let c1 = self.b.binop_imm(BinOp::Uge, v, lo_u as i64);
                let c2 = self.b.binop_imm(BinOp::Ule, v, hi_u as i64);
                self.b.binop(BinOp::And, c1, c2)
            };
            self.emit_guard(ok, trap_code, msg);
        } else {
            if hi < i64::MIN as i128 || lo > i64::MAX as i128 {
                let fail = self.b.imm(0);
                self.emit_guard(fail, trap_code, msg);
                return;
            }
            let lo_i = lo.max(i64::MIN as i128) as i64;
            let hi_i = hi.min(i64::MAX as i128) as i64;
            if lo_i == i64::MIN && hi_i == i64::MAX {
                return;
            }
            let ok = if lo_i == i64::MIN {
                self.b.binop_imm(BinOp::Le, v, hi_i)
            } else if hi_i == i64::MAX {
                self.b.binop_imm(BinOp::Ge, v, lo_i)
            } else {
                let c1 = self.b.binop_imm(BinOp::Ge, v, lo_i);
                let c2 = self.b.binop_imm(BinOp::Le, v, hi_i);
                self.b.binop(BinOp::And, c1, c2)
            };
            self.emit_guard(ok, trap_code, msg);
        }
    }

    fn emit_fp_finite_check(
        &mut self,
        val: ValueId,
        is_f32: bool,
        trap_code: u32,
        msg: &'static str,
    ) {
        let diff = self.b.binop(BinOp::Fsub, val, val);
        let diff = if is_f32 { self.b.mark_f32(diff) } else { diff };
        let ok = self.b.binop(BinOp::Feq, diff, diff);
        self.emit_guard(ok, trap_code, msg);
    }

    fn int_kind(&self, ty: M2TypeId) -> Option<(IntWidth, bool)> {
        let base = self.types().base_type(ty);
        match self.types().get(base).kind {
            M2TypeKind::Int { width, signed } => Some((width, signed)),
            _ => None,
        }
    }

    fn int_min_max(width: IntWidth, signed: bool) -> (i64, i64, u64) {
        match (width, signed) {
            (IntWidth::I8, true) => (i8::MIN as i64, i8::MAX as i64, u8::MAX as u64),
            (IntWidth::I8, false) => (0, u8::MAX as i64, u8::MAX as u64),
            (IntWidth::I16, true) => (i16::MIN as i64, i16::MAX as i64, u16::MAX as u64),
            (IntWidth::I16, false) => (0, u16::MAX as i64, u16::MAX as u64),
            (IntWidth::I32, true) => (i32::MIN as i64, i32::MAX as i64, u32::MAX as u64),
            (IntWidth::I32, false) => (0, u32::MAX as i64, u32::MAX as u64),
            (IntWidth::I64, true) => (i64::MIN, i64::MAX, u64::MAX),
            (IntWidth::I64, false) => (0, -1i64, u64::MAX),
        }
    }

    fn emit_checked_narrow_bounds(&mut self, v: ValueId, width: IntWidth, signed: bool, msg: &str) {
        let (min, _, span) = Self::int_min_max(width, signed);
        let ok = if signed {
            let diff = self.b.binop_imm(BinOp::Sub, v, min);
            self.b.binop_imm(BinOp::Ule, diff, span as i64)
        } else {
            self.b.binop_imm(BinOp::Ule, v, span as i64)
        };
        self.emit_guard(ok, 5, msg);
    }

    fn emit_checked_int_binop(
        &mut self,
        op: TypedBinaryOp,
        lv: ValueId,
        rv: ValueId,
        res_ty: M2TypeId,
    ) -> ValueId {
        let binop = match op {
            TypedBinaryOp::IntAdd => BinOp::Add,
            TypedBinaryOp::IntSub => BinOp::Sub,
            TypedBinaryOp::IntMul => BinOp::Mul,
            _ => unreachable!(),
        };
        let r = self.b.binop(binop, lv, rv);
        if !self.module.runtime_checks {
            return self.renormalize(r, res_ty);
        }
        let Some((width, signed)) = self.int_kind(res_ty) else {
            return self.renormalize(r, res_ty);
        };
        if width != IntWidth::I64 {
            let msg = match op {
                TypedBinaryOp::IntAdd => "integer addition overflow",
                TypedBinaryOp::IntSub => "integer subtraction overflow",
                TypedBinaryOp::IntMul => "integer multiplication overflow",
                _ => "integer overflow",
            };
            self.emit_checked_narrow_bounds(r, width, signed, msg);
            return self.renormalize(r, res_ty);
        }
        match (op, signed) {
            (TypedBinaryOp::IntAdd, true) => {
                let t1 = self.b.binop(BinOp::Xor, r, lv);
                let t2 = self.b.binop(BinOp::Xor, r, rv);
                let ovf = self.b.binop(BinOp::And, t1, t2);
                let ok = self.b.binop_imm(BinOp::Ge, ovf, 0);
                self.emit_guard(ok, 5, "integer addition overflow");
            }
            (TypedBinaryOp::IntAdd, false) => {
                let ok = self.b.binop(BinOp::Uge, r, lv);
                self.emit_guard(ok, 5, "unsigned addition overflow");
            }
            (TypedBinaryOp::IntSub, true) => {
                let t1 = self.b.binop(BinOp::Xor, lv, rv);
                let t2 = self.b.binop(BinOp::Xor, lv, r);
                let ovf = self.b.binop(BinOp::And, t1, t2);
                let ok = self.b.binop_imm(BinOp::Ge, ovf, 0);
                self.emit_guard(ok, 5, "integer subtraction overflow");
            }
            (TypedBinaryOp::IntSub, false) => {
                let ok = self.b.binop(BinOp::Uge, lv, rv);
                self.emit_guard(ok, 5, "unsigned subtraction underflow");
            }
            (TypedBinaryOp::IntMul, true) => {
                let lv_nz = self.b.binop_imm(BinOp::Ne, lv, 0);
                let chk_blk = self.b.new_block();
                let neg1_blk = self.b.new_block();
                let div_blk = self.b.new_block();
                let ok_blk = self.b.new_block();
                self.b.branch_zero(lv_nz, ok_blk, chk_blk);
                self.b.switch_to(chk_blk);
                let is_neg1 = self.b.binop_imm(BinOp::Eq, lv, -1);
                self.b.branch_zero(is_neg1, div_blk, neg1_blk);
                self.b.switch_to(neg1_blk);
                let not_min = self.b.binop_imm(BinOp::Ne, rv, i64::MIN);
                self.emit_guard(not_min, 5, "integer multiplication overflow");
                self.b.jmp(ok_blk);
                self.b.switch_to(div_blk);
                let q = self.b.binop(BinOp::Div, r, lv);
                let eq = self.b.binop(BinOp::Eq, q, rv);
                self.emit_guard(eq, 5, "integer multiplication overflow");
                self.b.jmp(ok_blk);
                self.b.switch_to(ok_blk);
            }
            (TypedBinaryOp::IntMul, false) => {
                let lv_nz = self.b.binop_imm(BinOp::Ne, lv, 0);
                let chk_blk = self.b.new_block();
                let ok_blk = self.b.new_block();
                self.b.branch_zero(lv_nz, ok_blk, chk_blk);
                self.b.switch_to(chk_blk);
                let umax = self.b.imm(-1i64);
                let lim = self.b.binop(BinOp::Divu, umax, lv);
                let ok = self.b.binop(BinOp::Ule, rv, lim);
                self.emit_guard(ok, 5, "unsigned multiplication overflow");
                self.b.jmp(ok_blk);
                self.b.switch_to(ok_blk);
            }
            _ => unreachable!(),
        }
        r
    }

    fn emit_checked_inc_dec(
        &mut self,
        cur: ValueId,
        delta: ValueId,
        target_ty: M2TypeId,
        is_inc: bool,
    ) -> ValueId {
        let op = if is_inc { BinOp::Add } else { BinOp::Sub };
        let updated = self.b.binop(op, cur, delta);
        if self.module.runtime_checks {
            let signed_ok64 = |b: &mut SsaBuilder| {
                let (t1, t2) = if is_inc {
                    (
                        b.binop(BinOp::Xor, updated, cur),
                        b.binop(BinOp::Xor, updated, delta),
                    )
                } else {
                    (
                        b.binop(BinOp::Xor, cur, delta),
                        b.binop(BinOp::Xor, cur, updated),
                    )
                };
                let ovf = b.binop(BinOp::And, t1, t2);
                b.binop_imm(BinOp::Ge, ovf, 0)
            };
            match self.int_kind(target_ty) {
                Some((IntWidth::I64, true)) => {
                    let ok = signed_ok64(self.b);
                    self.emit_guard(ok, 5, "integer INC/DEC overflow");
                }
                Some((IntWidth::I64, false)) => {
                    let d_neg = self.b.binop_imm(BinOp::Lt, delta, 0);
                    let cmp = if is_inc {
                        self.b.binop(BinOp::Ult, updated, cur)
                    } else {
                        self.b.binop(BinOp::Ugt, updated, cur)
                    };
                    let ok = self.b.binop(BinOp::Eq, d_neg, cmp);
                    self.emit_guard(ok, 5, "unsigned INC/DEC overflow");
                }
                Some((w, signed)) => {
                    let ok64 = signed_ok64(self.b);
                    self.emit_guard(ok64, 5, "integer INC/DEC overflow");
                    self.emit_checked_narrow_bounds(updated, w, signed, "integer INC/DEC overflow");
                }
                None => {
                    if let Some((lo, hi)) = self.types().ordinal_bounds(target_ty) {
                        let ok64 = signed_ok64(self.b);
                        self.emit_guard(ok64, 1, "ordinal INC/DEC out of range");
                        let diff = self.b.binop_imm(BinOp::Sub, updated, lo as i64);
                        let ok = self.b.binop_imm(BinOp::Ule, diff, (hi - lo) as i64);
                        self.emit_guard(ok, 1, "ordinal INC/DEC out of range");
                    }
                }
            }
            let dst_ty = self.types().resolve_opaque(target_ty);
            if let M2TypeKind::Subrange { base, low, high } = self.types().get(dst_ty).kind {
                let signed = self.types().is_signed_int(base);
                let (ge_op, le_op) = if signed {
                    (BinOp::Ge, BinOp::Le)
                } else {
                    (BinOp::Uge, BinOp::Ule)
                };
                let c1 = self.b.binop_imm(ge_op, updated, low as i64);
                let c2 = self.b.binop_imm(le_op, updated, high as i64);
                let ok = self.b.binop(BinOp::And, c1, c2);
                self.emit_guard(ok, 1, "value out of subrange bounds");
            }
        }
        self.renormalize(updated, target_ty)
    }

    fn emit_checked_int_convert(
        &mut self,
        v: ValueId,
        fw: IntWidth,
        fs: bool,
        tw: IntWidth,
        ts: bool,
    ) {
        match (fs, ts) {
            (true, true) if tw.bytes() < fw.bytes() => {
                self.emit_checked_narrow_bounds(v, tw, true, "integer conversion overflow");
            }
            (false, false) if tw.bytes() < fw.bytes() => {
                self.emit_checked_narrow_bounds(v, tw, false, "unsigned conversion overflow");
            }
            (true, false) => {
                if tw.bytes() >= fw.bytes() {
                    let ok = self.b.binop_imm(BinOp::Ge, v, 0);
                    self.emit_guard(ok, 5, "negative value converted to unsigned integer");
                } else {
                    let (_, _, max) = Self::int_min_max(tw, false);
                    let ok = self.b.binop_imm(BinOp::Ule, v, max as i64);
                    self.emit_guard(ok, 5, "integer conversion overflow");
                }
            }
            (false, true) if tw.bytes() <= fw.bytes() => {
                let (_, max, _) = Self::int_min_max(tw, true);
                let ok = self.b.binop_imm(BinOp::Ule, v, max);
                self.emit_guard(ok, 5, "unsigned value overflows signed integer");
            }
            _ => {}
        }
    }

    fn emit_bitcast(&mut self, inner: &TypedExpr, from: M2TypeId, to: M2TypeId) -> ValueId {
        let from_res = self.types().resolve_opaque(from);
        let to_res = self.types().resolve_opaque(to);
        let from_t = self.types().get(from_res);
        let to_t = self.types().get(to_res);
        let slot_sz = from_t.size.max(to_t.size).max(8);
        let slot_al = from_t.align.max(to_t.align).max(8);
        let slot = self
            .b
            .alloc_synthetic_struct(slot_sz as i64, slot_al as i64);
        let addr = self.b.local_addr(slot);
        self.b.mzero(addr, slot_sz as i64, slot_al as u32);
        if self.types().is_aggregate(from_res) || self.types().is_string_lit(from_res) {
            self.emit_store_aggregate(addr, inner);
        } else {
            let v = self.emit_expr(inner);
            let sk = store_kind_for(self.types(), from_res);
            let v = if matches!(sk, StoreKind::F32) && !self.b.is_f32(v) {
                self.b.fp_narrow_to_f32(v)
            } else {
                v
            };
            self.b.store(addr, v, sk);
        }
        let lk = load_kind_for(self.types(), to_res);
        self.b.load(addr, lk)
    }

    fn renormalize(&mut self, v: ValueId, ty: M2TypeId) -> ValueId {
        match self.types().load_width(ty) {
            Some((IntWidth::I8, true)) => self.b.extend(v, LoadKind::I8),
            Some((IntWidth::I8, false)) => self.b.binop_imm(BinOp::And, v, 0xFF),
            Some((IntWidth::I16, true)) => self.b.extend(v, LoadKind::I16),
            Some((IntWidth::I16, false)) => self.b.binop_imm(BinOp::And, v, 0xFFFF),
            Some((IntWidth::I32, true)) => self.b.extend(v, LoadKind::I32),
            Some((IntWidth::I32, false)) => self.b.binop_imm(BinOp::And, v, 0xFFFF_FFFF),
            _ => v,
        }
    }

    fn emit_call(&mut self, callee: &Callee, args: &[TypedArg], ret_ty: M2TypeId) -> ValueId {
        if self.types().is_aggregate(ret_ty) {
            let resolved = self.types().resolve_opaque(ret_ty);
            let t = self.types().get(resolved);
            let slot = self.b.alloc_synthetic_struct(t.size as i64, t.align as i64);
            let addr = self.b.local_addr(slot);
            let _ = self.emit_call_raw(callee, args, ret_ty, Some(addr));
            addr
        } else {
            self.emit_call_raw(callee, args, ret_ty, None)
        }
    }

    fn emit_extern_call(&mut self, prim: ExternPrim, args: &[TypedArg]) -> ValueId {
        let mut arg_vals = Vec::with_capacity(args.len() + 1);
        for arg in args {
            match arg {
                TypedArg::Value(expr) => arg_vals.push(self.emit_expr(expr)),
                TypedArg::Var(lv) => arg_vals.push(self.emit_lvalue_addr(lv)),
                TypedArg::OpenArray { source, .. } => {
                    arg_vals.push(self.emit_open_source_ptr(source));
                }
            }
        }

        match prim {
            ExternPrim::Sqrt => {
                return self
                    .b
                    .intrinsic(Intrinsic::Sqrt as i64, alloc::vec![arg_vals[0]]);
            }
            ExternPrim::ExcAllocSource => {
                let es = self.module.exc_state.expect("exc state");
                let addr = self.b.imm_data(es.next_src);
                let cur = self.b.load(addr, LoadKind::U32);
                let next = self.b.binop_imm(BinOp::Add, cur, 1);
                self.b.store(addr, next, StoreKind::I32);
                return cur;
            }
            ExternPrim::ExcCurrentNumber => {
                let es = self.module.exc_state.expect("exc state");
                let addr = self.b.imm_data(es.number);
                return self.b.load(addr, LoadKind::U32);
            }
            ExternPrim::ExcCurrentSource => {
                let es = self.module.exc_state.expect("exc state");
                let addr = self.b.imm_data(es.source);
                return self.b.load(addr, LoadKind::U32);
            }
            ExternPrim::ExcIsHandling => {
                let es = self.module.exc_state.expect("exc state");
                let addr = self.b.imm_data(es.handling);
                return self.b.load(addr, LoadKind::U8);
            }
            ExternPrim::ExcThrow => {
                let src = self.b.imm(THROW_EXC_SOURCE as i64);
                let text = "SYSTEM.THROW";
                let msg_ptr = self.module.intern_string(text);
                let msg_ptr = self.b.imm_data(msg_ptr);
                let msg_len = self.b.imm(text.len() as i64 + 1);
                return self.emit_exc_raise(src, arg_vals[0], msg_ptr, msg_len);
            }
            ExternPrim::ExcRaise => {
                return self.emit_exc_raise(arg_vals[0], arg_vals[1], arg_vals[2], arg_vals[3]);
            }
            ExternPrim::ExcGetMessage => {
                let es = self.module.exc_state.expect("exc state");
                let dst = arg_vals[0];
                let cap = arg_vals[1];
                let src_msg = self.b.imm_data(es.msg);
                let max256 = self.b.imm(256);
                let _ = self.emit_copy_cstr_cap(dst, src_msg, max256, cap);
                return self.b.imm(0);
            }
            ExternPrim::ArgCount => {
                let args_off = self.module.args_state.expect("args state");
                let addr = self.b.imm_data(args_off.argc);
                let c = self.b.load(addr, LoadKind::I32);
                let ok = self.b.binop_imm(BinOp::Gt, c, 0);
                let slot = self.b.alloc_synthetic_local();
                let zero = self.b.imm(0);
                self.b.store_local(slot, zero, StoreKind::I32);
                let pos_blk = self.b.new_block();
                let merge = self.b.new_block();
                self.b.branch_zero(ok, merge, pos_blk);
                self.b.switch_to(pos_blk);
                self.b.store_local(slot, c, StoreKind::I32);
                self.b.jmp(merge);
                self.b.switch_to(merge);
                return self.b.load_local(slot, LoadKind::U32);
            }
            ExternPrim::ArgGet => {
                let args_off = self.module.args_state.expect("args state");
                let idx = arg_vals[0];
                let dst = arg_vals[1];
                let cap = arg_vals[2];
                let res_slot = self.b.alloc_synthetic_local();
                let zero = self.b.imm(0);
                self.b.store_local(res_slot, zero, StoreKind::I32);
                let ptr_w = self.module.target.ptr_width_bytes();
                let ptr_lk = if ptr_w == 4 {
                    LoadKind::U32
                } else {
                    LoadKind::I64
                };
                let argc_addr = self.b.imm_data(args_off.argc);
                let argc = self.b.load(argc_addr, LoadKind::I32);
                let argv_addr = self.b.imm_data(args_off.argv);
                let argv = self.b.load(argv_addr, ptr_lk);
                let argc_pos = self.b.binop_imm(BinOp::Gt, argc, 0);
                let in_b = self.b.binop(BinOp::Ult, idx, argc);
                let in_b = self.b.binop(BinOp::And, argc_pos, in_b);
                let nz_argv = self.b.binop_imm(BinOp::Ne, argv, 0);
                let ok = self.b.binop(BinOp::And, in_b, nz_argv);
                let do_blk = self.b.new_block();
                let merge = self.b.new_block();
                self.b.branch_zero(ok, merge, do_blk);
                self.b.switch_to(do_blk);
                let off = self
                    .b
                    .binop_imm(BinOp::Shl, idx, ptr_w.trailing_zeros() as i64);
                let elem_ptr = self.b.binop(BinOp::Add, argv, off);
                let str_ptr = self.b.load(elem_ptr, ptr_lk);
                let nz_str = self.b.binop_imm(BinOp::Ne, str_ptr, 0);
                let copy_blk = self.b.new_block();
                self.b.branch_zero(nz_str, merge, copy_blk);
                self.b.switch_to(copy_blk);
                let big = self.b.imm(0x7FFF_FFFF);
                let copied = self.emit_copy_cstr_cap(dst, str_ptr, big, cap);
                self.b.store_local(res_slot, copied, StoreKind::I32);
                self.b.jmp(merge);
                self.b.switch_to(merge);
                return self.b.load_local(res_slot, LoadKind::U32);
            }
            ExternPrim::CoroInit => {
                let _ = self.b.intrinsic(Intrinsic::CoroInit as i64, arg_vals);
                return self.b.imm(0);
            }
            ExternPrim::CoroSwitch => {
                let _ = self.b.intrinsic(Intrinsic::CoroSwitch as i64, arg_vals);
                return self.b.imm(0);
            }
            ExternPrim::ProtGet => {
                let off = self.module.prot_level.expect("prot level");
                let addr = self.b.imm_data(off);
                return self.b.load(addr, LoadKind::I32);
            }
            ExternPrim::ProtSet => {
                let off = self.module.prot_level.expect("prot level");
                let addr = self.b.imm_data(off);
                self.b.store(addr, arg_vals[0], StoreKind::I32);
                return self.b.imm(0);
            }
            ExternPrim::M2Trap => {
                let num = arg_vals[0];
                if let (Some(es), Some(target)) = (self.module.exc_state, self.unwind_target()) {
                    let one = self.b.imm(1);
                    let zero = self.b.imm(0);
                    let act_addr = self.b.imm_data(es.active);
                    self.b.store(act_addr, one, StoreKind::I8);
                    let h_addr = self.b.imm_data(es.handling);
                    self.b.store(h_addr, zero, StoreKind::I8);
                    let src_addr = self.b.imm_data(es.source);
                    self.b.store(src_addr, one, StoreKind::I32);
                    let num_addr = self.b.imm_data(es.number);
                    self.b.store(num_addr, num, StoreKind::I32);
                    let msg_src_off = self.module.intern_string("coroutine runtime exception");
                    let msg_src = self.b.imm_data(msg_src_off);
                    let msg_dst = self.b.imm_data(es.msg);
                    self.b.mcpy(msg_dst, msg_src, 28, 1);
                    self.b.jmp(target);
                    let dead = self.b.new_block();
                    self.b.switch_to(dead);
                } else {
                    self.emit_runtime_trap(13, "coroutine runtime exception");
                    let dead = self.b.new_block();
                    self.b.switch_to(dead);
                }
                return self.b.imm(0);
            }
            ExternPrim::TermIsTerminating => {
                let ts = self.module.term_state.expect("term state");
                let addr = self.b.imm_data(ts.terminating);
                return self.b.load(addr, LoadKind::U8);
            }
            ExternPrim::TermHasHalted => {
                let ts = self.module.term_state.expect("term state");
                let addr = self.b.imm_data(ts.halted);
                return self.b.load(addr, LoadKind::U8);
            }
            _ => {}
        }

        let idx = self.module.ensure_extern_binding(prim);
        // `Flush` flushes the console's stream: a walk of every stream would
        // contend with the other programs a JIT process runs.
        if prim == ExternPrim::Fflush && arg_vals.is_empty() {
            let out = self.module.emit_c_stdout(self.b);
            arg_vals.push(out);
        }
        if prim == ExternPrim::Time && arg_vals.is_empty() {
            arg_vals.push(self.b.imm(0));
        }
        let call = self.b.call_c(idx, arg_vals, FpMask::EMPTY, false);
        let ptr_w = self.module.target.ptr_width_bytes() as u32;
        let long_w = self.module.target.long_width_bytes() as u32;
        let mut widths = ArgWidths::default();
        let mut low_mask = 0u64;
        let mut set_arg = |i: usize, w: u32| {
            widths.set(i, w);
            if w <= 4 {
                low_mask |= 1u64 << i;
            }
        };
        match prim {
            ExternPrim::Malloc
            | ExternPrim::Free
            | ExternPrim::Fflush
            | ExternPrim::FflushStream
            | ExternPrim::FClose
            | ExternPrim::FGetC
            | ExternPrim::FTell
            | ExternPrim::FileNo
            | ExternPrim::Time => {
                set_arg(0, ptr_w);
            }
            ExternPrim::WriteFd => {
                set_arg(0, 4);
                set_arg(1, ptr_w);
                set_arg(2, ptr_w);
            }
            ExternPrim::PutChar | ExternPrim::Exit => {
                set_arg(0, 4);
            }
            ExternPrim::FOpen => {
                set_arg(0, ptr_w);
                set_arg(1, ptr_w);
            }
            ExternPrim::FPutC => {
                set_arg(0, 4);
                set_arg(1, ptr_w);
            }
            ExternPrim::FRead | ExternPrim::FWrite => {
                set_arg(0, ptr_w);
                set_arg(1, ptr_w);
                set_arg(2, ptr_w);
                set_arg(3, ptr_w);
            }
            ExternPrim::FSeek => {
                set_arg(0, ptr_w);
                set_arg(1, long_w);
                set_arg(2, 4);
            }
            ExternPrim::GetChar => {}
            _ => unreachable!(),
        }
        self.b.set_call_arg_widths(call, widths);
        self.b.set_call_low_word_args(call, low_mask);
        call
    }

    fn emit_copy_cstr_bounded(
        &mut self,
        dst: ValueId,
        src: ValueId,
        src_len: ValueId,
        dst_cap: i64,
    ) {
        let cap_v = self.b.imm(dst_cap);
        let _ = self.emit_copy_cstr_cap(dst, src, src_len, cap_v);
        let last = self.b.binop_imm(BinOp::Add, dst, dst_cap - 1);
        let zero = self.b.imm(0);
        self.b.store(last, zero, StoreKind::I8);
    }

    fn emit_copy_cstr_cap(
        &mut self,
        dst: ValueId,
        src: ValueId,
        src_max: ValueId,
        dst_cap: ValueId,
    ) -> ValueId {
        let idx_slot = self.b.alloc_synthetic_local();
        let zero = self.b.imm(0);
        self.b.store_local(idx_slot, zero, StoreKind::I64);
        let head = self.b.new_block();
        let check_src = self.b.new_block();
        let check_ch = self.b.new_block();
        let copy_blk = self.b.new_block();
        let done = self.b.new_block();
        let nul_blk = self.b.new_block();
        let exit = self.b.new_block();
        self.b.jmp(head);
        self.b.switch_to(head);
        let i = self.b.load_local(idx_slot, LoadKind::I64);
        let lt_cap = self.b.binop(BinOp::Ult, i, dst_cap);
        self.b.branch_zero(lt_cap, done, check_src);
        self.b.switch_to(check_src);
        let lt_src = self.b.binop(BinOp::Ult, i, src_max);
        self.b.branch_zero(lt_src, done, check_ch);
        self.b.switch_to(check_ch);
        let sp = self.b.binop(BinOp::Add, src, i);
        let ch = self.b.load(sp, LoadKind::U8);
        self.b.branch_zero(ch, done, copy_blk);
        self.b.switch_to(copy_blk);
        let dp = self.b.binop(BinOp::Add, dst, i);
        self.b.store(dp, ch, StoreKind::I8);
        let next = self.b.binop_imm(BinOp::Add, i, 1);
        self.b.store_local(idx_slot, next, StoreKind::I64);
        self.b.jmp(head);
        self.b.switch_to(done);
        let fin_i = self.b.load_local(idx_slot, LoadKind::I64);
        let has_room = self.b.binop(BinOp::Ult, fin_i, dst_cap);
        self.b.branch_zero(has_room, exit, nul_blk);
        self.b.switch_to(nul_blk);
        let np = self.b.binop(BinOp::Add, dst, fin_i);
        let z = self.b.imm(0);
        self.b.store(np, z, StoreKind::I8);
        self.b.jmp(exit);
        self.b.switch_to(exit);
        self.b.load_local(idx_slot, LoadKind::U32)
    }

    fn emit_call_raw(
        &mut self,
        callee: &Callee,
        args: &[TypedArg],
        ret_ty: M2TypeId,
        out_addr: Option<ValueId>,
    ) -> ValueId {
        if let Callee::Extern(prim) = callee {
            return self.emit_extern_call(*prim, args);
        }
        enum CallKind {
            Direct(usize, Option<ValueId>),
            Indirect(ValueId),
            Foreign(usize, bool, usize, bool),
        }
        let (abi, kind) = match callee {
            Callee::Extern(_) => unreachable!(),
            Callee::Direct { proc, static_link } => {
                let p = &self.module.typed.procs[proc.index()];
                let abi = build_proc_abi(&self.module.typed.types, &self.module.abi, p);
                let sl_val = if p.needs_static_link {
                    Some(match static_link {
                        StaticLinkSource::CurrentFrame => self
                            .b
                            .local_addr(self.capture_frame_slot.expect("capture frame")),
                        StaticLinkSource::Walk(0) => self
                            .b
                            .load_local(self.static_link_slot.expect("static link"), LoadKind::I64),
                        StaticLinkSource::Walk(hops) => self.walk_static_link(*hops + 1),
                        StaticLinkSource::None => self.b.imm(0),
                    })
                } else {
                    None
                };
                (abi, CallKind::Direct(ModuleIrGen::ent_pc_of(*proc), sl_val))
            }
            Callee::Indirect(fn_expr) => {
                let fn_val = self.emit_expr(fn_expr);
                let ty = self.types().resolve_opaque(fn_expr.ty);
                let sig = match &self.types().get(ty).kind {
                    M2TypeKind::Procedure(sig) => sig.clone(),
                    _ => ProcSig {
                        params: Vec::new(),
                        return_type: None,
                        optional_result: false,
                    },
                };
                let abi = build_sig_abi(&self.module.typed.types, &self.module.abi, &sig, false);
                (abi, CallKind::Indirect(fn_val))
            }
            Callee::Foreign {
                symbol,
                sig,
                is_variadic,
                c_abi,
                ..
            } => {
                let mut abi = build_sig_abi_ex(
                    &self.module.typed.types,
                    &self.module.abi,
                    sig,
                    false,
                    *c_abi,
                );
                let fixed_len = abi.params.len();
                if *is_variadic && args.len() > sig.params.len() {
                    let ptr_w = self.module.target.ptr_width_bytes() as u32;
                    for arg in &args[sig.params.len()..] {
                        let idx = abi.params.len();
                        let mut agg = None;
                        let (is_fp, width) = match arg {
                            TypedArg::Value(e)
                                if self.module.typed.types.real_width(e.ty).is_some() =>
                            {
                                (true, 8)
                            }
                            TypedArg::Value(e) => {
                                let resolved = self.module.typed.types.resolve_opaque(e.ty);
                                if self.module.typed.types.is_aggregate(resolved) {
                                    let types = &self.module.typed.types;
                                    let form = self.module.abi.arg(types, resolved, true);
                                    let w = if matches!(form, AggArg::Bits) {
                                        8
                                    } else {
                                        ptr_w
                                    };
                                    agg = Some(form);
                                    (false, w)
                                } else if let Some((iw, _)) =
                                    self.module.typed.types.load_width(resolved)
                                {
                                    let b = match iw {
                                        IntWidth::I64 => 8,
                                        _ => 4,
                                    };
                                    (false, b)
                                } else {
                                    (false, ptr_w)
                                }
                            }
                            TypedArg::Var(_) | TypedArg::OpenArray { .. } => (false, ptr_w),
                        };
                        if idx < 64 {
                            abi.widths.set(idx, width);
                        } else {
                            let pos = idx - 64;
                            if abi.extra_widths.len() <= pos {
                                abi.extra_widths.resize(pos + 1, 8);
                            }
                            abi.extra_widths[pos] = width as u8;
                        }
                        let sign_extended = matches!(
                            arg,
                            TypedArg::Value(TypedExpr {
                                kind: TypedExprKind::Int(_),
                                ..
                            })
                        );
                        if is_fp {
                            abi.fp_mask.set(idx);
                        } else if width <= 4 && idx < 64 && !sign_extended {
                            abi.low_word_mask |= 1u64 << idx;
                        }
                        abi.params.push(AbiParam {
                            is_fp,
                            is_f32: false,
                            load: if is_fp {
                                LoadKind::F64
                            } else if width <= 4 {
                                LoadKind::U32
                            } else {
                                LoadKind::I64
                            },
                            store: if is_fp {
                                StoreKind::F64
                            } else if width <= 4 {
                                StoreKind::I32
                            } else {
                                StoreKind::I64
                            },
                            agg,
                        });
                    }
                }
                let sym_idx = self.module.ensure_foreign_symbol(symbol, *is_variadic);
                (
                    abi,
                    CallKind::Foreign(sym_idx, *is_variadic, fixed_len, *c_abi),
                )
            }
        };

        let is_c_foreign = matches!(kind, CallKind::Foreign(_, _, _, true));
        let ret_t = self.types().get(self.types().resolve_opaque(ret_ty));
        let ret_temp = abi.ret_agg().map(|d| {
            let ridx = self.b.intern_agg_desc(d.clone());
            let size = ret_t.size.max(u64::from(d.size));
            (
                ridx,
                self.b
                    .alloc_synthetic_struct(size as i64, ret_t.align as i64),
            )
        });
        let mut arg_vals = Vec::with_capacity(abi.params.len());
        if abi.ret_out_ptr() {
            let out = out_addr.unwrap_or_else(|| {
                let slot = self
                    .b
                    .alloc_synthetic_struct(ret_t.size as i64, ret_t.align as i64);
                self.b.local_addr(slot)
            });
            arg_vals.push(out);
        }
        if let CallKind::Direct(_, Some(sl)) = kind {
            arg_vals.push(sl);
        }

        let mut arg_aggs: Vec<Option<u32>> = Vec::new();
        for arg in args {
            match arg {
                TypedArg::Value(expr) => {
                    let resolved = self.types().resolve_opaque(expr.ty);
                    if self.types().is_aggregate(resolved) {
                        let form = abi.params.get(arg_vals.len()).and_then(|p| p.agg.clone());
                        let t = self.types().get(resolved);
                        // Microsoft x64 aligns the copy passed by reference to 16.
                        let win64_copy = matches!(form, Some(AggArg::Copy))
                            && self.module.target == Target::WindowsX64;
                        let align = if win64_copy { t.align.max(16) } else { t.align };
                        let slot = self.b.alloc_synthetic_struct(t.size as i64, align as i64);
                        let addr = self.b.local_addr(slot);
                        self.emit_store_aggregate(addr, expr);
                        match form {
                            Some(AggArg::Bytes(desc)) => {
                                arg_aggs.resize(abi.params.len(), None);
                                arg_aggs[arg_vals.len()] = Some(self.b.intern_agg_desc(desc));
                                arg_vals.push(addr);
                            }
                            Some(AggArg::Bits) => {
                                let (size, align) = (t.size as u32, t.align as u32);
                                arg_vals.push(self.b.aggregate_bits(addr, size, align, false));
                            }
                            _ => arg_vals.push(addr),
                        }
                    } else {
                        let v = self.emit_expr(expr);
                        if self.module.runtime_checks
                            && !matches!(expr.kind, TypedExprKind::Convert { .. })
                        {
                            self.emit_subrange_check(v, expr.ty);
                        }
                        arg_vals.push(v);
                    }
                }
                TypedArg::Var(lv) => {
                    let addr = self.emit_lvalue_addr(lv);
                    arg_vals.push(addr);
                }
                TypedArg::OpenArray { source, dims, .. } => {
                    let ptr = self.emit_open_source_ptr(source);
                    arg_vals.push(ptr);
                    if !is_c_foreign {
                        for dim in dims {
                            let h = self.emit_open_dim(dim);
                            arg_vals.push(h);
                        }
                    }
                }
            }
        }

        let n_args = arg_vals.len();
        let is_user_call = !matches!(kind, CallKind::Foreign(..));
        let call = match kind {
            CallKind::Direct(pc, _) => self.b.call(
                pc,
                arg_vals,
                n_args,
                abi.ret_is_fp,
                abi.fp_mask,
                CallConv::Target,
            ),
            CallKind::Indirect(fn_val) => self.b.call_indirect(
                fn_val,
                arg_vals,
                false,
                n_args,
                abi.ret_is_fp,
                abi.fp_mask,
                CallConv::Target,
            ),
            CallKind::Foreign(pc, is_variadic, fixed_len, _) => {
                let c = self.b.call(
                    pc,
                    arg_vals,
                    if is_variadic { fixed_len } else { n_args },
                    abi.ret_is_fp,
                    abi.fp_mask,
                    CallConv::Target,
                );
                if is_variadic {
                    self.b.set_call_variadic(c, fixed_len);
                }
                c
            }
        };
        self.b.set_call_arg_widths(call, abi.widths);
        if !abi.extra_widths.is_empty() {
            self.b.set_call_extra_arg_widths(call, abi.extra_widths);
        }
        if !arg_aggs.is_empty() {
            self.b.set_call_arg_aggs(call, arg_aggs);
        }
        if let Some((ridx, slot)) = ret_temp {
            self.b.set_call_ret_agg(call, ridx, slot);
        }
        self.b.set_call_low_word_args(call, abi.low_word_mask);
        if let Some(tag) = abi.ret_c5_tag {
            self.b.set_call_ret_type_tag(call, Some(tag));
        }
        let res = if abi.ret_is_f32 {
            self.b.mark_f32(call)
        } else if out_addr.is_none() && !abi.ret_is_fp {
            self.renormalize(call, ret_ty)
        } else {
            call
        };
        if is_user_call {
            self.emit_exc_check();
        }
        if let (Some((_, slot)), Some(out)) = (ret_temp, out_addr) {
            let src = self.b.local_addr(slot);
            let t = self.types().get(self.types().resolve_opaque(ret_ty));
            self.b.mcpy(out, src, t.size as i64, t.align.max(1) as u32);
        }
        res
    }
}

fn emit_runtime_copy(b: &mut SsaBuilder, dst: ValueId, src: ValueId, bytes: ValueId) {
    let idx_slot = b.alloc_synthetic_local();
    let zero = b.imm(0);
    b.store_local(idx_slot, zero, StoreKind::I64);
    let head = b.new_block();
    let body = b.new_block();
    let exit = b.new_block();
    b.jmp(head);
    b.switch_to(head);
    let i = b.load_local(idx_slot, LoadKind::I64);
    let cond = b.binop(BinOp::Ult, i, bytes);
    b.branch_zero(cond, exit, body);
    b.switch_to(body);
    let sp = b.binop(BinOp::Add, src, i);
    let dp = b.binop(BinOp::Add, dst, i);
    let byte = b.load(sp, LoadKind::U8);
    b.store(dp, byte, StoreKind::I8);
    let next = b.binop_imm(BinOp::Add, i, 1);
    b.store_local(idx_slot, next, StoreKind::I64);
    b.jmp(head);
    b.switch_to(exit);
}

fn build_proc_abi(types: &TypeTable, agg_abi: &AbiTypes, proc: &TypedProc) -> AbiSig {
    let sig = ProcSig {
        params: proc
            .params
            .iter()
            .map(|p| ParamSig {
                is_var: p.is_var,
                allow_nil: p.allow_nil,
                ty: p.ty,
            })
            .collect(),
        return_type: proc.return_type,
        optional_result: false,
    };
    build_sig_abi(types, agg_abi, &sig, proc.needs_static_link)
}

fn build_sig_abi(
    types: &TypeTable,
    agg_abi: &AbiTypes,
    sig: &ProcSig,
    needs_static_link: bool,
) -> AbiSig {
    build_sig_abi_ex(types, agg_abi, sig, needs_static_link, false)
}

fn build_sig_abi_ex(
    types: &TypeTable,
    agg_abi: &AbiTypes,
    sig: &ProcSig,
    needs_static_link: bool,
    is_foreign: bool,
) -> AbiSig {
    let mut params = Vec::new();
    let mut fp_mask = FpMask::EMPTY;
    let mut widths = ArgWidths::default();
    let mut extra_widths: Vec<u8> = Vec::new();
    let mut low_word_mask = 0u64;

    let ptr_w = types.ptr_width as u32;
    let ptr_load = if ptr_w == 4 {
        LoadKind::U32
    } else {
        LoadKind::I64
    };
    let ptr_store = if ptr_w == 4 {
        StoreKind::I32
    } else {
        StoreKind::I64
    };

    let mut push_param =
        |is_fp: bool, is_f32: bool, load: LoadKind, store: StoreKind, width: u32, agg| {
            let idx = params.len();
            if idx < 64 {
                widths.set(idx, width);
            } else {
                let pos = idx - 64;
                if extra_widths.len() <= pos {
                    extra_widths.resize(pos + 1, 8);
                }
                extra_widths[pos] = width as u8;
            }
            if is_fp {
                fp_mask.set(idx);
            } else if width <= 4 && idx < 64 {
                low_word_mask |= 1u64 << idx;
            }
            params.push(AbiParam {
                is_fp,
                is_f32,
                load,
                store,
                agg,
            });
        };

    let ret = match sig.return_type {
        Some(rt) if types.is_aggregate(rt) => agg_abi.ret(types, rt),
        _ => StructReturnAbi::NotStruct,
    };
    // The result pointer is argument 0, as C passes it (System V AMD64
    // 3.2.3, Win64, Wasm); a static link follows.
    if matches!(ret, StructReturnAbi::OutPtr) {
        push_param(false, false, ptr_load, ptr_store, ptr_w, None);
    }
    if needs_static_link {
        push_param(false, false, ptr_load, ptr_store, ptr_w, None);
    }

    for ps in &sig.params {
        let resolved = types.resolve_opaque(ps.ty);
        match types.get(resolved).kind {
            M2TypeKind::OpenArray { dims, .. } => {
                push_param(false, false, ptr_load, ptr_store, ptr_w, None);
                if !is_foreign {
                    for _ in 0..dims {
                        push_param(false, false, LoadKind::I64, StoreKind::I64, 8, None);
                    }
                }
            }
            _ if ps.is_var => {
                push_param(false, false, ptr_load, ptr_store, ptr_w, None);
            }
            _ if types.is_aggregate(resolved) => {
                let agg = Some(agg_abi.arg(types, resolved, false));
                push_param(false, false, ptr_load, ptr_store, ptr_w, agg);
            }
            _ => {
                if let Some(rw) = types.real_width(resolved) {
                    let is_f32 = rw == RealWidth::F32;
                    let load = if is_f32 { LoadKind::F32 } else { LoadKind::F64 };
                    let store = if is_f32 {
                        StoreKind::F32
                    } else {
                        StoreKind::F64
                    };
                    push_param(true, is_f32, load, store, rw.bytes() as u32, None);
                } else {
                    let lk = load_kind_for(types, resolved);
                    let sk = store_kind_for(types, resolved);
                    push_param(false, false, lk, sk, lk.bytes() as u32, None);
                }
            }
        }
    }

    let void = Some(crate::c5::types::void_ty());
    let (ret_is_fp, ret_is_f32, ret_c5_tag) = match sig.return_type {
        Some(rt) if types.is_aggregate(rt) => (false, false, agg_abi.c_type(types, rt).or(void)),
        Some(rt) => match types.real_width(rt) {
            Some(RealWidth::F32) => (true, true, Some(Ty::Float as i64)),
            Some(RealWidth::F64) => (true, false, Some(Ty::Double as i64)),
            None => (false, false, c5_type_tag(types, rt)),
        },
        None => (false, false, void),
    };

    AbiSig {
        params,
        fp_mask,
        widths,
        extra_widths,
        low_word_mask,
        ret,
        ret_is_fp,
        ret_is_f32,
        ret_c5_tag,
    }
}

fn load_kind_for(types: &TypeTable, ty: M2TypeId) -> LoadKind {
    if let Some(rw) = types.real_width(ty) {
        return match rw {
            RealWidth::F32 => LoadKind::F32,
            RealWidth::F64 => LoadKind::F64,
        };
    }
    match types.load_width(ty) {
        Some((IntWidth::I8, true)) => LoadKind::I8,
        Some((IntWidth::I8, false)) => LoadKind::U8,
        Some((IntWidth::I16, true)) => LoadKind::I16,
        Some((IntWidth::I16, false)) => LoadKind::U16,
        Some((IntWidth::I32, true)) => LoadKind::I32,
        Some((IntWidth::I32, false)) => LoadKind::U32,
        Some((IntWidth::I64, _)) => LoadKind::I64,
        None => unreachable!("a scalar load of a type with no scalar width"),
    }
}

fn store_kind_for(types: &TypeTable, ty: M2TypeId) -> StoreKind {
    if let Some(rw) = types.real_width(ty) {
        return match rw {
            RealWidth::F32 => StoreKind::F32,
            RealWidth::F64 => StoreKind::F64,
        };
    }
    match types.load_width(ty) {
        Some((IntWidth::I8, _)) => StoreKind::I8,
        Some((IntWidth::I16, _)) => StoreKind::I16,
        Some((IntWidth::I32, _)) => StoreKind::I32,
        Some((IntWidth::I64, _)) => StoreKind::I64,
        None => unreachable!("a scalar store of a type with no scalar width"),
    }
}

fn c5_type_tag(types: &TypeTable, ty: M2TypeId) -> Option<i64> {
    if let Some(rw) = types.real_width(ty) {
        return Some(match rw {
            RealWidth::F32 => Ty::Float as i64,
            RealWidth::F64 => Ty::Double as i64,
        });
    }
    let base = types.base_type(ty);
    if matches!(
        types.get(base).kind,
        M2TypeKind::Pointer { .. }
            | M2TypeKind::Procedure(_)
            | M2TypeKind::Address
            | M2TypeKind::Nil
            | M2TypeKind::Opaque { concrete: None, .. }
    ) {
        return Some((Ty::Char as i64) + (Ty::Ptr as i64));
    }
    match types.load_width(ty) {
        Some((IntWidth::I8, true)) => Some(Ty::Char as i64),
        Some((IntWidth::I8, false)) => Some((Ty::Char as i64) | UNSIGNED_BIT),
        Some((IntWidth::I16, true)) => Some(Ty::Short as i64),
        Some((IntWidth::I16, false)) => Some((Ty::Short as i64) | UNSIGNED_BIT),
        Some((IntWidth::I32, true)) => Some(Ty::Int as i64),
        Some((IntWidth::I32, false)) => Some((Ty::Int as i64) | UNSIGNED_BIT),
        Some((IntWidth::I64, true)) => Some(Ty::LongLong as i64),
        Some((IntWidth::I64, false)) => Some((Ty::LongLong as i64) | UNSIGNED_BIT),
        None => None,
    }
}
