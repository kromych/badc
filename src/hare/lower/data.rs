//! Static data, TLS, relocation, symbol table, and Hare init/fini/test section emission.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::Target;
use crate::c5::program::{CodeReloc, DataReloc, ExternDataReloc, InitFunc, Program};
use crate::c5::symbol::{Linkage, Symbol as C5Symbol};
use crate::c5::token::Token as C5Token;

use super::super::ast::{PrimType, Variadism};
use super::super::error::{ErrorKind, HareError, Loc};
use super::super::hir::{ConstVal, HirUnit, SliceBase, SymId, SymKind};
use super::super::types::{SIZE_UNDEFINED, TyKind, TypeId, TypeStore, align_up};
use super::abi;
use super::dwarf::HareDwarfBuilder;

#[derive(Debug, Clone, Copy)]
pub(crate) enum GlobalLoc {
    Data { offset: u64, c5_sym: u32 },
    Tls { offset: u64 },
    Extern { c5_sym: u32, threadlocal: bool },
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct FuncRefInfo {
    pub ent_pc: usize,
}

pub(crate) struct DataBuilder<'a> {
    pub unit: &'a HirUnit,
    pub program: Program,
    pub dwarf: HareDwarfBuilder,
    pub globals: BTreeMap<SymId, GlobalLoc>,
    pub funcs: BTreeMap<SymId, FuncRefInfo>,
    pub fn_by_link: BTreeMap<String, FuncRefInfo>,
    pub next_extern_pc: usize,
    str_cache: BTreeMap<Vec<u8>, u64>,
    path_str_cache: BTreeMap<usize, u64>,
    pub errors: Vec<HareError>,
}

impl<'a> DataBuilder<'a> {
    pub(crate) fn new(unit: &'a HirUnit, target: Target) -> Self {
        let mut program = empty_program(target);
        let full_files = if unit.full_source_files.is_empty() {
            &unit.source_files
        } else {
            &unit.full_source_files
        };
        if let Some(first) = full_files.first() {
            program.source_path = first.clone();
        }
        // DWARF file #1 is `program.source_path` (`"<source>"` in `source_files[0]`
        // avoids emitting a duplicate file table entry while keeping 0-based `loc.file`
        // indices aligned with DWARF file numbers 1, 2, 3, ...).
        program.source_files = full_files
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if i == 0 {
                    String::from("<source>")
                } else {
                    p.clone()
                }
            })
            .collect();
        // Reserve offset 0..8 so no valid static object aliases NULL (0) in the VM.
        program.data.resize(8, 0);
        program.data_object_starts.push(0);

        let n_defined = unit.funcs.len();
        let next_extern_pc = 2 * n_defined + 2;

        let dwarf = HareDwarfBuilder::from_types(&unit.types);
        let mut db = Self {
            unit,
            program,
            dwarf,
            globals: BTreeMap::new(),
            funcs: BTreeMap::new(),
            fn_by_link: BTreeMap::new(),
            next_extern_pc,
            str_cache: BTreeMap::new(),
            path_str_cache: BTreeMap::new(),
            errors: Vec::new(),
        };
        db.register_functions();
        db.register_typedefs();
        db.register_globals();
        db.populate_global_inits();
        db.emit_hare_sections();
        db
    }

    fn alloc_c5_sym(&mut self, sym: C5Symbol) -> u32 {
        let idx = self.program.symbols.len() as u32;
        self.program.symbols.push(sym);
        idx
    }

    /// The typedef symbols naming the unit's types for the debug info.
    fn register_typedefs(&mut self) {
        for (tid, name, ty) in self.dwarf.typedefs_to_declare(&self.unit.types) {
            let mut c5s = C5Symbol {
                name,
                class: C5Token::Typedef as i64,
                ..C5Symbol::default()
            };
            ty.apply_to_symbol(&mut c5s);
            let idx = self.alloc_c5_sym(c5s);
            self.dwarf.bind_typedef(tid, idx);
        }
    }

    fn register_functions(&mut self) {
        // Assign dense ent_pcs (1, 3, 5, ...) to every defined function.
        let mut next_def_pc: usize = 1;
        let defined_set: BTreeMap<SymId, (usize, super::super::error::Loc)> = self
            .unit
            .funcs
            .iter()
            .map(|hf| {
                let pc = next_def_pc;
                next_def_pc += 2;
                (hf.sym, (pc, hf.body.loc))
            })
            .collect();

        for sym in &self.unit.symbols {
            let SymKind::Func {
                ty,
                flags,
                defined_here,
            } = sym.kind
            else {
                continue;
            };
            let is_c_variadic = matches!(
                self.unit.types.get(self.unit.types.dealias(ty)).kind,
                TyKind::Func(ref sig) if sig.variadism == Variadism::C
            );
            let is_main = self.unit.main_sym == Some(sym.id);
            if defined_here {
                let Some(&(ent_pc, body_loc)) = defined_set.get(&sym.id) else {
                    continue;
                };
                let mut c5s = C5Symbol {
                    name: sym.link_name.clone(),
                    class: C5Token::Fun as i64,
                    val: ent_pc as i64,
                    defined_here: true,
                    linkage: if sym.exported || is_main {
                        Linkage::External
                    } else {
                        Linkage::Internal
                    },
                    is_used: flags.init || flags.fini || flags.test || is_main,
                    ..C5Symbol::default()
                };
                c5s.binding.decl_file = body_loc.file as u32;
                c5s.binding.decl_line = body_loc.line as usize;
                c5s.fn_type.params.variadic = is_c_variadic;
                c5s.fn_type.params.prototyped = true;
                let _ = self.alloc_c5_sym(c5s);
                let info = FuncRefInfo { ent_pc };
                self.funcs.insert(sym.id, info);
                self.fn_by_link.insert(sym.link_name.clone(), info);
                if is_main {
                    self.program.entry_pc = ent_pc;
                    self.program.entry_name = Some(sym.link_name.clone());
                }
            } else {
                let info = self.ensure_extern_fn(&sym.link_name, is_c_variadic);
                self.funcs.insert(sym.id, info);
            }
        }
    }

    pub(crate) fn ensure_extern_fn(&mut self, link_name: &str, is_c_variadic: bool) -> FuncRefInfo {
        if let Some(&existing) = self.fn_by_link.get(link_name) {
            return existing;
        }
        let pc = self.next_extern_pc;
        self.next_extern_pc += 1;
        let mut c5s = C5Symbol {
            name: object_symbol(self.program.target, link_name),
            class: C5Token::Fun as i64,
            val: pc as i64,
            defined_here: false,
            linkage: Linkage::External,
            ..C5Symbol::default()
        };
        c5s.fn_type.params.variadic = is_c_variadic;
        c5s.fn_type.params.prototyped = true;
        let _ = self.alloc_c5_sym(c5s);
        self.program
            .extern_function_imports
            .push((pc, String::from(link_name)));
        let info = FuncRefInfo { ent_pc: pc };
        self.fn_by_link.insert(String::from(link_name), info);
        info
    }

    pub(crate) fn runtime_fn(&mut self, name: &str) -> FuncRefInfo {
        self.ensure_extern_fn(name, false)
    }

    fn register_globals(&mut self) {
        // Compute overall TLS alignment across all defined TLS globals first so
        // `.tdata` is padded to the final `p_align` before `.tbss` begins.
        for sym in &self.unit.symbols {
            if let SymKind::Global {
                ty,
                threadlocal: true,
                defined_here: true,
                ..
            } = sym.kind
            {
                let al = self.unit.types.align_of(ty).max(1) as usize;
                if al > self.program.tls_align {
                    self.program.tls_align = al;
                }
            }
        }
        // Place initialized (non-zero) `@threadlocal` globals before zero-init
        // ones so `.tdata` (`0..tls_init_size`) holds only non-zero TLS bytes
        // and zero-init `@threadlocal` globals live in `.tbss`.
        let mut zero_tls: Vec<usize> = Vec::new();
        for idx in 0..self.unit.symbols.len() {
            let sym = &self.unit.symbols[idx];
            let SymKind::Global {
                ty,
                threadlocal,
                defined_here,
                ref init,
                ..
            } = sym.kind
            else {
                continue;
            };
            if !defined_here {
                let c5s = C5Symbol {
                    name: object_symbol(self.program.target, &sym.link_name),
                    class: C5Token::Glo as i64,
                    val: 0,
                    defined_here: false,
                    linkage: Linkage::External,
                    is_thread_local: threadlocal,
                    // Hare has no const-qualified pointer types: `&g` of a
                    // `const` global is a `*T` a store can go through, so the
                    // global is placed in writable data.
                    storage_is_const: false,
                    ..C5Symbol::default()
                };
                let c5_sym = self.alloc_c5_sym(c5s);
                self.globals.insert(
                    sym.id,
                    GlobalLoc::Extern {
                        c5_sym,
                        threadlocal,
                    },
                );
                continue;
            }
            if threadlocal && init.as_ref().is_none_or(const_is_zero) {
                zero_tls.push(idx);
                continue;
            }
            self.register_defined_global(idx, ty, threadlocal);
        }
        if !self.program.tls_data.is_empty() {
            let pad_align = self.program.tls_align.max(8);
            let padded = self.program.tls_data.len().next_multiple_of(pad_align);
            self.program.tls_data.resize(padded, 0);
            self.program.tls_init_size = padded;
        }
        for idx in zero_tls {
            let sym = &self.unit.symbols[idx];
            let SymKind::Global { ty, .. } = sym.kind else {
                continue;
            };
            self.register_defined_global(idx, ty, true);
        }
    }

    fn register_defined_global(&mut self, idx: usize, ty: TypeId, threadlocal: bool) {
        let sym = &self.unit.symbols[idx];
        let sym_id = sym.id;
        let SymKind::Global {
            owner_fn,
            scope,
            artificial,
            ..
        } = sym.kind
        else {
            return;
        };
        let exported = sym.exported;
        let raw_sz = self.unit.types.size_of(ty);
        let sz = if raw_sz == SIZE_UNDEFINED || raw_sz == 0 {
            1
        } else {
            raw_sz
        };
        let al = self.unit.types.align_of(ty).max(1);
        let offset = if threadlocal {
            self.alloc_tls_bytes(sz, al)
        } else {
            self.alloc_data_bytes(sz, al, false)
        };
        let owner_ent_pc = owner_fn
            .and_then(|f| self.funcs.get(&f))
            .map(|fi| fi.ent_pc as u64);
        let mut c5s = C5Symbol {
            name: sym.ident.unparse(),
            asm_name: Some(sym.link_name.clone()),
            class: C5Token::Glo as i64,
            val: offset as i64,
            defined_here: true,
            linkage: if exported {
                Linkage::External
            } else {
                Linkage::Internal
            },
            data_byte_size: sz as i64,
            data_align: al as i64,
            is_thread_local: threadlocal,
            storage_is_const: false,
            owner_ent_pc,
            // A static local of a function the unit does not lower has no
            // scope in the program.
            artificial: artificial || (owner_fn.is_some() && owner_ent_pc.is_none()),
            ..C5Symbol::default()
        };
        let (ot, typedef) = self.dwarf.object_type(&self.unit.types, ty);
        ot.apply_to_symbol(&mut c5s);
        c5s.binding.decl_spelling.typedef = typedef;
        if let Some(scope) = scope {
            c5s.binding.decl_file = scope.file as u32;
            c5s.binding.decl_line = scope.decl_line as usize;
            c5s.binding.scope_end_line = scope.end_line;
        }
        let c5_sym = self.alloc_c5_sym(c5s);
        self.globals.insert(
            sym_id,
            if threadlocal {
                GlobalLoc::Tls { offset }
            } else {
                GlobalLoc::Data { offset, c5_sym }
            },
        );
    }

    fn populate_global_inits(&mut self) {
        let unit = self.unit;
        for sym in &unit.symbols {
            let SymKind::Global {
                ty,
                threadlocal: tls,
                defined_here: true,
                init: Some(cv),
                ..
            } = &sym.kind
            else {
                continue;
            };
            let off = match self.globals.get(&sym.id) {
                Some(&GlobalLoc::Data { offset, .. }) | Some(&GlobalLoc::Tls { offset, .. }) => {
                    offset
                }
                _ => continue,
            };
            if *tls && const_is_zero(cv) {
                continue;
            }
            self.write_const_val(off, *ty, cv, *tls);
        }
    }

    fn emit_init_fini_entry(
        &mut self,
        i: usize,
        finfo: FuncRefInfo,
        link_name: &str,
        is_fini: bool,
    ) {
        let table = if is_fini { "fini" } else { "init" };
        let prefix = format!(".hare_{table}");
        let section = table_section(self.program.target, table);
        let off = self.alloc_data_bytes(8, 8, false);
        self.program.code_relocs.push(CodeReloc {
            data_offset: off,
            target_ent_pc: finfo.ent_pc as u64,
            addend: 0,
        });
        let c5s = C5Symbol {
            name: format!("{prefix}.{i}"),
            class: C5Token::Glo as i64,
            val: off as i64,
            defined_here: true,
            linkage: Linkage::Internal,
            data_byte_size: 8,
            data_align: 8,
            section_name: Some(section),
            is_used: true,
            artificial: true,
            ..C5Symbol::default()
        };
        self.alloc_c5_sym(c5s);
        if self.unit.emit_native_init_funcs {
            self.program.init_funcs.push(InitFunc {
                name: String::from(link_name),
                ent_pc: finfo.ent_pc,
                priority: None,
                is_destructor: is_fini,
            });
        }
    }

    fn emit_hare_sections(&mut self) {
        let unit = self.unit;
        let mut special_idx = 0usize;
        for sym in &unit.symbols {
            let SymKind::Func {
                flags,
                defined_here: true,
                ..
            } = sym.kind
            else {
                continue;
            };
            if !(flags.init || flags.fini || flags.test) {
                continue;
            }
            let i = special_idx;
            special_idx += 1;
            let Some(&finfo) = self.funcs.get(&sym.id) else {
                continue;
            };
            if flags.init {
                self.emit_init_fini_entry(i, finfo, &sym.link_name, false);
            }
            if flags.fini {
                self.emit_init_fini_entry(i, finfo, &sym.link_name, true);
            }
            if flags.test {
                // struct { name: str, func: *fn() void } (32 bytes on 64-bit).
                let off = self.alloc_data_bytes(32, 8, false);
                let disp_name = sym.ident.unparse();
                self.write_str_at(off, disp_name.as_bytes(), false);
                self.program.code_relocs.push(CodeReloc {
                    data_offset: off + 24,
                    target_ent_pc: finfo.ent_pc as u64,
                    addend: 0,
                });
                let c5s = C5Symbol {
                    name: format!(".hare_test.{i}"),
                    class: C5Token::Glo as i64,
                    val: off as i64,
                    defined_here: true,
                    linkage: Linkage::Internal,
                    data_byte_size: 32,
                    data_align: 8,
                    section_name: Some(table_section(self.program.target, "test")),
                    is_used: true,
                    artificial: true,
                    ..C5Symbol::default()
                };
                self.alloc_c5_sym(c5s);
            }
        }
    }

    pub(crate) fn alloc_data_bytes(&mut self, size: u64, align: u64, is_const_anon: bool) -> u64 {
        let align = align.max(1);
        let cur = self.program.data.len() as u64;
        let aligned = align_up(cur, align);
        if aligned > cur {
            self.program.data.resize(aligned as usize, 0);
            self.program
                .data_pad_ranges
                .push((cur as i64, aligned as i64));
        }
        if align > 8 {
            self.program.data_align = self.program.data_align.max(align as usize);
        }
        self.program
            .data_align_marks
            .push((aligned as i64, align as i64));
        let end = aligned + size;
        self.program.data.resize(end as usize, 0);
        self.program.data_object_starts.push(aligned as i64);
        if is_const_anon && size > 0 {
            self.program
                .const_data_ranges
                .push((aligned as i64, end as i64));
        }
        aligned
    }

    fn alloc_tls_bytes(&mut self, size: u64, align: u64) -> u64 {
        let align = align.max(1);
        let cur = self.program.tls_data.len() as u64;
        let aligned = align_up(cur, align);
        if align > self.program.tls_align as u64 {
            self.program.tls_align = align as usize;
        }
        let end = aligned + size;
        self.program.tls_data.resize(end as usize, 0);
        aligned
    }

    pub(crate) fn intern_string_bytes(&mut self, bytes: &[u8]) -> u64 {
        if let Some(&off) = self.str_cache.get(bytes) {
            return off;
        }
        let size = (bytes.len() as u64).max(1);
        let off = self.alloc_data_bytes(size, 1, true);
        if !bytes.is_empty() {
            let start = off as usize;
            self.program.data[start..start + bytes.len()].copy_from_slice(bytes);
        }
        self.str_cache.insert(bytes.to_vec(), off);
        off
    }

    /// Intern a 24-byte `str` object in static data for a source file path (`*str` for `rt.abort`).
    pub(crate) fn intern_source_path_str(&mut self, file_idx: usize) -> u64 {
        if let Some(&off) = self.path_str_cache.get(&file_idx) {
            return off;
        }
        let path = self
            .unit
            .source_files
            .get(file_idx)
            .map(String::as_str)
            .unwrap_or("<unknown>");
        let off = self.alloc_data_bytes(24, 8, false);
        self.write_str_at(off, path.as_bytes(), false);
        self.path_str_cache.insert(file_idx, off);
        off
    }

    /// Stage an anonymous immutable constant object in `.data` and return its offset.
    pub(crate) fn stage_const_object(&mut self, ty: TypeId, cv: &ConstVal) -> u64 {
        let sz = self.unit.types.size_of(ty);
        let size = if sz == SIZE_UNDEFINED || sz == 0 {
            1
        } else {
            sz
        };
        let align = self.unit.types.align_of(ty).max(1);
        let off = self.alloc_data_bytes(size, align, false);
        self.write_const_val(off, ty, cv, false);
        off
    }

    fn write_bytes(&mut self, off: u64, bytes: &[u8], tls: bool) {
        let dst = if tls {
            &mut self.program.tls_data
        } else {
            &mut self.program.data
        };
        let s = off as usize;
        let e = s + bytes.len();
        if e <= dst.len() {
            dst[s..e].copy_from_slice(bytes);
        }
    }

    fn emit_data_reloc(
        &mut self,
        slot: u64,
        target: u64,
        anchor: u64,
        sym: Option<u32>,
        tls: bool,
    ) {
        self.write_bytes(slot, &target.to_le_bytes(), tls);
        let r = DataReloc {
            data_offset: slot,
            target_offset: target,
            target_anchor: anchor,
            target_sym: sym,
        };
        if tls {
            self.program.tls_data_relocs.push(r);
        } else {
            self.program.data_relocs.push(r);
        }
    }

    fn emit_code_reloc(&mut self, slot: u64, target_ent_pc: u64, addend: i64, tls: bool) {
        let r = CodeReloc {
            data_offset: slot,
            target_ent_pc,
            addend,
        };
        if tls {
            self.program.tls_code_relocs.push(r);
        } else {
            self.program.code_relocs.push(r);
        }
    }

    fn emit_extern_data_reloc(&mut self, slot: u64, name: String, addend: i64, tls: bool) {
        let r = ExternDataReloc {
            data_offset: slot,
            symbol_name: name,
            addend,
        };
        if tls {
            self.program.tls_extern_data_relocs.push(r);
        } else {
            self.program.extern_data_relocs.push(r);
        }
    }

    fn write_str_at(&mut self, off: u64, bytes: &[u8], tls: bool) {
        if bytes.is_empty() {
            self.write_bytes(off, &[0u8; 24], tls);
            return;
        }
        let data_off = self.intern_string_bytes(bytes);
        let len = bytes.len() as u64;
        self.emit_data_reloc(off, data_off, data_off, None, tls);
        self.write_bytes(off + 8, &len.to_le_bytes(), tls);
        self.write_bytes(off + 16, &len.to_le_bytes(), tls);
    }

    fn emit_global_reloc(&mut self, slot: u64, sym: SymId, addend: i64, tls: bool) {
        if let Some(&loc) = self.globals.get(&sym) {
            match loc {
                GlobalLoc::Data {
                    offset: base,
                    c5_sym,
                } => {
                    let target = (base as i64).wrapping_add(addend) as u64;
                    self.emit_data_reloc(slot, target, base, Some(c5_sym), tls);
                }
                GlobalLoc::Tls { .. } => {
                    // TLS symbols have no static address; frontend rejects `&tls_var`.
                    self.write_bytes(slot, &0u64.to_le_bytes(), tls);
                }
                GlobalLoc::Extern {
                    c5_sym,
                    threadlocal: false,
                } => {
                    let name = self.program.symbols[c5_sym as usize].link_name().into();
                    self.emit_extern_data_reloc(slot, name, addend, tls);
                }
                GlobalLoc::Extern {
                    threadlocal: true, ..
                } => {
                    self.write_bytes(slot, &0u64.to_le_bytes(), tls);
                }
            }
        } else if let Some(&finfo) = self.funcs.get(&sym) {
            self.emit_code_reloc(slot, finfo.ent_pc as u64, addend, tls);
        }
    }

    /// Writes the constant `cv` of type `ty` at `off`, by the representation
    /// of `ty`; a constant of another shape is the checker's defect.
    pub(crate) fn write_const_val(&mut self, off: u64, ty: TypeId, cv: &ConstVal, tls: bool) {
        let unit = self.unit;
        let ts = &unit.types;
        if abi::is_zero_sized(ts, ty) || matches!(cv, ConstVal::Undefined) {
            return;
        }
        let d = ts.enum_storage(ty);
        let int_like = ts.is_integer(d) || d == TypeId::RUNE;
        let ptr_like = matches!(ts.get(d).kind, TyKind::Pointer { .. }) || d == TypeId::UINTPTR;
        match (&ts.get(d).kind, cv) {
            (TyKind::Prim(PrimType::Bool), ConstVal::Bool(b)) => {
                self.write_bytes(off, &[*b as u8], tls);
            }
            (_, ConstVal::Int(n)) if int_like => {
                write_int_sized(self, off, *n as u64, ts.size_of(d), tls)
            }
            (_, ConstVal::Uint(n)) if int_like || ptr_like => {
                write_int_sized(self, off, *n, ts.size_of(d), tls);
            }
            (_, ConstVal::Rune(r)) if int_like => {
                write_int_sized(self, off, u64::from(*r), ts.size_of(d), tls);
            }
            (TyKind::Prim(PrimType::F32), ConstVal::Float(f)) => {
                self.write_bytes(off, &(*f as f32).to_bits().to_le_bytes(), tls);
            }
            (TyKind::Prim(PrimType::F64), ConstVal::Float(f)) => {
                self.write_bytes(off, &f.to_bits().to_le_bytes(), tls);
            }
            (_, ConstVal::Null) if ptr_like => self.write_bytes(off, &0u64.to_le_bytes(), tls),
            (_, ConstVal::Addr { sym, offset }) if ptr_like => {
                self.emit_global_reloc(off, *sym, *offset, tls);
            }
            (TyKind::Prim(PrimType::Str), ConstVal::Str(bytes)) => {
                self.write_str_at(off, bytes, tls)
            }
            (TyKind::Array { elem, .. }, ConstVal::Array(arr)) => {
                let esz = ts.size_of(*elem);
                if esz != 0 && esz != SIZE_UNDEFINED {
                    for (i, el) in arr.iter().enumerate() {
                        self.write_const_val(off + (i as u64) * esz, *elem, el, tls);
                    }
                }
            }
            (
                TyKind::Slice(elem),
                ConstVal::Slice {
                    base,
                    start,
                    len,
                    cap,
                },
            ) => {
                self.write_const_slice(off, *elem, base, *start, tls);
                self.write_bytes(off + 8, &len.to_le_bytes(), tls);
                self.write_bytes(off + 16, &cap.to_le_bytes(), tls);
            }
            (TyKind::Struct { .. } | TyKind::Union { .. }, ConstVal::Struct(fields))
            | (TyKind::Tuple(_), ConstVal::Tuple(fields)) => {
                for (foff, fty, fval) in fields {
                    self.write_const_val(off + *foff, *fty, fval, tls);
                }
            }
            (TyKind::Tagged(members), ConstVal::Tagged { tag, val }) if members.contains(tag) => {
                self.write_bytes(off, &ts.hash_of(*tag).to_le_bytes(), tls);
                let poff = ts.tagged_payload_offset(*tag);
                self.write_const_val(off + poff, *tag, val, tls);
            }
            _ => {
                let msg = format!(
                    "{} constant of type '{}'",
                    const_kind(cv),
                    ts.format_type(ty)
                );
                self.internal_error(Loc::default(), msg);
            }
        }
    }

    /// The data pointer of a slice constant: an array of its elements staged
    /// in data, or the address in a global object it slices.
    fn write_const_slice(
        &mut self,
        off: u64,
        elem: TypeId,
        base: &SliceBase,
        start: u64,
        tls: bool,
    ) {
        let ts = &self.unit.types;
        let esz = match ts.size_of(elem) {
            SIZE_UNDEFINED => 0,
            s => s,
        };
        let eal = ts.align_of(elem).max(1);
        match base {
            SliceBase::Inline(elems) if !elems.is_empty() && esz > 0 => {
                let arr_off = self.alloc_data_bytes((elems.len() as u64) * esz, eal, false);
                for (i, el) in elems.iter().enumerate() {
                    self.write_const_val(arr_off + (i as u64) * esz, elem, el, false);
                }
                self.emit_data_reloc(off, arr_off + start * esz, arr_off, None, tls);
            }
            SliceBase::Inline(_) => self.write_bytes(off, &0u64.to_le_bytes(), tls),
            SliceBase::Global { sym, offset } => {
                self.emit_global_reloc(off, *sym, (offset + start * esz) as i64, tls);
            }
        }
    }

    pub(crate) fn types(&self) -> &TypeStore {
        &self.unit.types
    }

    pub(crate) fn internal_error(&mut self, loc: Loc, message: impl Into<String>) {
        let file = self.unit.source_files.get(loc.file).cloned();
        let err = HareError::new(ErrorKind::Internal, loc, message);
        self.errors.push(err.with_file(file.unwrap_or_default()));
    }
}

/// The shape of a constant, for diagnostics.
fn const_kind(cv: &ConstVal) -> &'static str {
    match cv {
        ConstVal::Bool(_) => "a bool",
        ConstVal::Int(_) | ConstVal::Uint(_) => "an integer",
        ConstVal::Float(_) => "a float",
        ConstVal::Rune(_) => "a rune",
        ConstVal::Str(_) => "a string",
        ConstVal::Null => "a null",
        ConstVal::Void | ConstVal::Done | ConstVal::Nomem | ConstVal::Undefined => "a zero-sized",
        ConstVal::Array(_) => "an array",
        ConstVal::Slice { .. } => "a slice",
        ConstVal::Struct(_) => "a struct",
        ConstVal::Tuple(_) => "a tuple",
        ConstVal::Tagged { .. } => "a tagged",
        ConstVal::Addr { .. } => "an address",
    }
}

fn write_int_sized(db: &mut DataBuilder<'_>, off: u64, val: u64, sz: u64, tls: bool) {
    match sz {
        1 => db.write_bytes(off, &[val as u8], tls),
        2 => db.write_bytes(off, &(val as u16).to_le_bytes(), tls),
        4 => db.write_bytes(off, &(val as u32).to_le_bytes(), tls),
        _ => db.write_bytes(off, &val.to_le_bytes(), tls),
    }
}

/// True when `cv` has an all-zero runtime representation and therefore needs
/// no initialized bytes in `.tdata` (so it can live in `.tbss`).
fn const_is_zero(cv: &ConstVal) -> bool {
    match cv {
        ConstVal::Bool(false)
        | ConstVal::Int(0)
        | ConstVal::Uint(0)
        | ConstVal::Rune(0)
        | ConstVal::Null
        | ConstVal::Void
        | ConstVal::Done
        | ConstVal::Nomem
        | ConstVal::Undefined => true,
        ConstVal::Float(f) => f.to_bits() == 0,
        ConstVal::Array(arr) => arr.elems.iter().all(const_is_zero),
        ConstVal::Struct(fields) | ConstVal::Tuple(fields) => {
            fields.iter().all(|(_, _, v)| const_is_zero(v))
        }
        ConstVal::Str(bytes) => bytes.is_empty(),
        ConstVal::Slice { base, len, cap, .. } => {
            *len == 0 && *cap == 0 && matches!(base, SliceBase::Inline(e) if e.is_empty())
        }
        ConstVal::Bool(true)
        | ConstVal::Int(_)
        | ConstVal::Uint(_)
        | ConstVal::Rune(_)
        | ConstVal::Tagged { .. }
        | ConstVal::Addr { .. } => false,
    }
}

/// The object's name of `link_name`: ld64's `section$` and `segment$` bounds
/// have no C underscore.
fn object_symbol(target: Target, link_name: &str) -> String {
    let ld64_bound = link_name.starts_with("section$") || link_name.starts_with("segment$");
    if target == Target::MacOSAarch64 && ld64_bound {
        return crate::c5::mach_o_symbol_name(link_name).into_owned();
    }
    String::from(link_name)
}

/// The section of the `@init`, `@fini` or `@test` table on `target`.
fn table_section(target: Target, table: &str) -> String {
    match target {
        Target::MacOSAarch64 => format!("__DATA,__hare_{table}"),
        Target::WindowsX64 | Target::WindowsAarch64 => format!("hare_{table}"),
        Target::LinuxX64 | Target::LinuxAarch64 => format!(".data.hare_{table}_array"),
    }
}

fn empty_program(target: Target) -> Program {
    Program {
        target,
        data: Vec::new(),
        file_asm: Vec::new(),
        asm_weak_names: Vec::new(),
        asm_global_names: Vec::new(),
        asm_definitions: Default::default(),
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
        data_object_starts: Vec::new(),
        const_data_ranges: Vec::new(),
        data_pad_ranges: Vec::new(),
        data_align_marks: Vec::new(),
        entry_pc: 0,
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
        dylibs: Vec::new(),
        dllmain_pc: None,
        source_files: Vec::new(),
        dwarf_language: crate::c5::program::DW_LANG_C99,
        debug_names: alloc::collections::BTreeMap::new(),
        source_path: String::new(),
        variables: Vec::new(),
        structs: Vec::new(),
        typedefs: Vec::new(),
        prototypes: Vec::new(),
        zig_translation: String::new(),
        enums: Vec::new(),
        entry_name: None,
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
        symbols: Vec::new(),
        synthetic_ssa_funcs: Vec::new(),
        user_ssa_funcs: Vec::new(),
        extern_function_imports: Vec::new(),
        init_funcs: Vec::new(),
        function_aliases: Vec::new(),
    }
}
