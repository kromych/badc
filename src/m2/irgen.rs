mod calls;
mod conversions;
mod expressions;
mod real;
mod sets;
mod statements;

use crate::badc_codegen::softfloat::F128;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::aggregate::{AggArg, StructReturnAbi};
use crate::badc_codegen::ir::{
    ArgWidths, BinOp, BlockId, FpCastKind, FpMask, FunctionSsa, InstSrc, LoadKind, StoreKind,
    ValueId,
};
use crate::badc_codegen::library_fns::LibraryFn;
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::program::{Binding, DylibSpec, SymVisibility};
use crate::badc_codegen::program::{Program, VariableInfo};
use crate::badc_codegen::ssa::build::{CCallee, SsaBuilder};
use crate::badc_codegen::symbol::SymbolClass;
use crate::badc_codegen::symbol::{Linkage, Symbol};
use crate::badc_codegen::target::{CallConv, StdStream, Target};
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::UNSIGNED_BIT;
use crate::badc_codegen::{ArgAgg, ArgPlacement, CExport, plan_param_regs_aggs};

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
    fn ret_agg(&self) -> Option<&crate::badc_codegen::ir::AggDesc> {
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
    zero: crate::badc_codegen::layout::ZeroRegion,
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
        let mut dwarf = M2DwarfBuilder::from_program(typed);
        let abi = AbiTypes::new(&typed.types, &dwarf, target);
        dwarf.describe_sets(&typed.types);
        Self {
            typed,
            files: SourceFiles::new(&[]),
            target,
            runtime_checks,
            hosted: true,
            data: alloc::vec![0u8; crate::badc_codegen::layout::DATA_GUARD],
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
            class: SymbolClass::Fun as i64,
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
                let ret = return_type_tag.unwrap_or_else(crate::badc_codegen::types::void_ty);
                CCallee::prototyped(pc, &param_types, ret, false, self.target)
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
                    !s.defined_here && s.class == SymbolClass::Glo as i64 && s.name == name
                });
                let sym = found.unwrap_or_else(|| {
                    self.symbols.push(Symbol {
                        name: String::from(name),
                        class: SymbolClass::Glo as i64,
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
        // The static link picks a shared copy. Its code addresses its state
        // directly, so another image must not preempt either one.
        sym.linkage = Linkage::External;
        sym.visibility = Some(SymVisibility::Hidden);
        sym.link_once = true;
        sym.discardable = true;
        sym.section_name = Some(alloc::format!(".{section}.{}", sym.link_name()));
    }

    fn shared_object(&mut self, name: String, val: i64, size: usize, section: &str) {
        let mut sym = Symbol {
            name,
            class: SymbolClass::Glo as i64,
            val,
            defined_here: true,
            artificial: true,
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
                    class: SymbolClass::Glo as i64,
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
                class: SymbolClass::Glo as i64,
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
            sym.binding.decl_line = g.decl_line as usize;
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
                class: SymbolClass::Fun as i64,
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
            (sym.type_, sym.binding.decl_spelling.typedef) =
                self.dwarf
                    .result_type(&self.typed.types, p.return_type, &mut self.symbols);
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
        // All locals, including the capture frame, use the builder's
        // allocator. Static links and VAR arguments escape through addresses.
        let mut b = SsaBuilder::with_movable_slots(ent_pc, abi.params.len(), false, 0);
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

        self.dwarf.record_proc_variables(
            &self.typed.types,
            proc,
            ent_pc,
            &self.files.of_unit,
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
                                b.add_owned_param(crate::badc_codegen::ir::OwnedParam {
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
                b.set_call_ret_type_tag(c, Some(crate::badc_codegen::types::void_ty()));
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
                    ifs.push(crate::badc_codegen::program::InitFunc {
                        name: self.typed.procs[pid.index()].name.clone(),
                        ent_pc: Self::ent_pc_of(pid),
                        priority: None,
                        is_destructor: false,
                    });
                }
                for &pid in &self.typed.finally_procs {
                    ifs.push(crate::badc_codegen::program::InitFunc {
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
            dwarf_language: crate::badc_codegen::program::DW_LANG_C99,
            debug_names: (self.typed.procs.iter())
                .filter_map(|p| {
                    let name = p.source_name.as_ref()?;
                    (p.defined && name != &p.name).then(|| (p.name.clone(), name.clone()))
                })
                .collect(),
            source_path: self.files.path,
            variables: self.variables,
            structs: self.dwarf.structs,
            quals: Default::default(),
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
                .set_call_ret_type_tag(c, Some(crate::badc_codegen::types::void_ty()));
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
            let c = this
                .b
                .c_call(write, alloc::vec![fd, at, len], FpMask::EMPTY, false);
            let mut widths = ArgWidths::default();
            widths.set(0, 4);
            widths.set(1, ptr_w);
            widths.set(2, ptr_w);
            this.b.set_call_arg_widths(c.call, widths);
            let low = if ptr_w == 4 { 0b111 } else { 0b001 };
            this.b.set_call_low_word_args(c.call, low);
        };
        let p_off = self.module.intern_string(prefix);
        let p = self.b.imm_data(p_off);
        let p_len = self.b.imm(prefix.len() as i64);
        put(self, p, p_len);
        let len = self
            .b
            .c_call(strlen, alloc::vec![text], FpMask::EMPTY, false);
        let mut sl_w = ArgWidths::default();
        sl_w.set(0, ptr_w);
        self.b.set_call_arg_widths(len.call, sl_w);
        if ptr_w == 4 {
            self.b.set_call_low_word_args(len.call, 1);
        }
        put(self, text, len.value);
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
        let c = self.b.c_call(idx, alloc::vec![code], FpMask::EMPTY, false);
        let mut widths = ArgWidths::default();
        widths.set(0, 4);
        self.b.set_call_arg_widths(c.call, widths);
        self.b.set_call_low_word_args(c.call, 1);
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

    let void = Some(crate::badc_codegen::types::void_ty());
    let (ret_is_fp, ret_is_f32, ret_c5_tag) = match sig.return_type {
        Some(rt) if types.is_aggregate(rt) => (false, false, agg_abi.c_type(types, rt).or(void)),
        Some(rt) => match types.real_width(rt) {
            Some(RealWidth::F32) => (true, true, Some(Ty::Float as i64)),
            Some(RealWidth::F64) => (true, false, Some(Ty::Double as i64)),
            Some(_) => unreachable!("wide result uses the aggregate ABI"),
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
            _ => unreachable!("wide real held by address"),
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
            _ => unreachable!("wide real held by address"),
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
            _ => crate::badc_codegen::types::long_double_ty(),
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
