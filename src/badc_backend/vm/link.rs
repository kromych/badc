//! The interpreter's link step: the program and the on-demand sources it
//! pulls join into one function list, data image and binding table, each
//! unit's `ent_pc`s, offsets and binding indices past the previous units'.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::ssa;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::init_table::{InitTable, TableSlot, init_order};
use crate::badc_codegen::ir::{FunctionSsa, Inst, Terminator};
use crate::badc_codegen::program::Program;
use crate::badc_codegen::symbol::Linkage;
use crate::badc_codegen::symbol::SymbolClass;

/// A data offset outside every image. The heap follows the arguments,
/// environment and stack, so its address is known only when the VM loads.
pub(super) const WASM_HEAP_BASE: i64 = i64::MIN;

/// Keep one page below all linked data, including low offsets reached
/// through a null struct pointer. Raw translation-time images are separate.
pub(super) const NULL_PAGE: usize = 4096;

/// A definition's place in its unit: an `ent_pc`, a data or a TLS offset.
#[derive(Clone, Copy)]
enum Def {
    Code(usize),
    Data(u64),
    Tls(u64),
}

/// A program lifted, bound to its aliases and the interpreter's library.
pub(super) struct VmUnit {
    program: Program,
    funcs: Vec<FunctionSsa>,
    binding_names: Vec<String>,
    weak: BTreeSet<String>,
    /// Each extern function's placeholder `ent_pc`, weak ones included.
    imports: BTreeMap<usize, String>,
    /// The bindings of the functions the interpreter or the host supplies
    /// (name -> index in `binding_names`), which static function-pointer
    /// initializers resolve to.
    supplied_bindings: BTreeMap<String, i64>,
    /// The bindings a dllimport declaration names, whose address a PE image's
    /// code reads from the import-address slot.
    dllimport: BTreeSet<i64>,
    /// Whether the unit is the program's own, not a library member.
    is_user: bool,
    /// The unit's place in the link's order, which the constructors run in.
    place: usize,
}

impl VmUnit {
    pub(super) fn lift(
        mut program: Program,
        is_user: bool,
        strict_align: bool,
        host_supplies: &dyn Fn(&str) -> bool,
    ) -> Result<Self, C5Error> {
        use crate::badc_codegen::ssa::shadow;
        let weak: BTreeSet<String> = (program.weak_link_names().into_iter())
            .map(String::from)
            .collect();
        let imports: BTreeMap<usize, String> = (program.extern_function_imports.iter())
            .map(|(pc, name)| (*pc, name.clone()))
            .collect();
        let weak_fn_pcs: BTreeSet<usize> = (imports.iter())
            .filter(|(_, name)| weak.contains(name.as_str()))
            .map(|(&pc, _)| pc)
            .collect();
        let options = crate::badc_codegen::ssa::bodies::BodyOptions {
            target: program.target,
            optimize: false,
            jump_tables: true,
            strict_align,
        };
        let mut funcs = shadow::produce_ssa_funcs_with(&program, options)?;
        // TODO: structured exception handling under the interpreter.
        if let Some(f) = funcs.iter().find(|f| f.has_seh()) {
            return Err(crate::badc_codegen::error::C5Error::hard(
                crate::badc_codegen::diag::Code::UNSUPPORTED,
                alloc::format!(
                    "in function `{}`: SEH under the interpreter not implemented yet",
                    f.name
                ),
            ));
        }
        shadow::bind_alias_imports(&program, &mut funcs);
        let mut code_relocs = core::mem::take(&mut program.code_relocs);
        crate::badc_codegen::bind_code_reloc_aliases(&program, &mut code_relocs);
        program.code_relocs = code_relocs;
        let mut tls_code_relocs = core::mem::take(&mut program.tls_code_relocs);
        crate::badc_codegen::bind_code_reloc_aliases(&program, &mut tls_code_relocs);
        program.tls_code_relocs = tls_code_relocs;
        let format = program.target.binary_format();
        let mut binding_names: Vec<String> = (program.dylibs.iter())
            .flat_map(|d| d.bindings.iter())
            .map(|b| super::bound_name(b, format))
            .collect();
        let supplied_bindings = super::bind_interpreter_library(
            &program,
            &mut funcs,
            &weak_fn_pcs,
            &mut binding_names,
            host_supplies,
        );
        let dllimport = (program.symbols.iter())
            .filter(|s| s.dllimport && !s.defined_here)
            .filter_map(|s| match s.class == SymbolClass::Sys as i64 {
                true => Some(s.val),
                false => supplied_bindings.get(s.link_name()).copied(),
            })
            .collect();
        Ok(Self {
            program,
            funcs,
            binding_names,
            weak,
            imports,
            supplied_bindings,
            dllimport,
            is_user,
            place: 0,
        })
    }

    /// Names no other unit's definition binds (C99 6.2.2p2).
    fn internal(&self) -> BTreeSet<&str> {
        (self.program.symbols.iter())
            .filter(|s| s.linkage == Linkage::Internal)
            .map(|s| s.link_name())
            .collect()
    }

    fn data_bound(&self, name: &str) -> bool {
        (self.program.dylibs.iter())
            .flat_map(|d| d.bindings.iter())
            .any(|b| b.is_data && b.local_name == name)
    }

    /// `sym`'s name unless the unit defines it: such a reference is to the
    /// function at `ent_pc` 0.
    fn undefined_symbol(&self, sym: u32) -> Option<&str> {
        let s = self.program.symbols.get(sym as usize)?;
        (!s.defined_here).then(|| s.link_name())
    }

    /// The definitions of external linkage, each with whether it is weak.
    fn definitions(&self) -> Vec<(String, Def, bool)> {
        let mut defs = Vec::new();
        for s in &self.program.symbols {
            if !s.defined_here || s.linkage != Linkage::External || s.name.is_empty() {
                continue;
            }
            let def = if s.is_fun_entity() && !s.is_alias {
                Def::Code(super::host_index(s.val))
            } else if s.class == SymbolClass::Glo as i64 && s.is_thread_local {
                Def::Tls(s.val.max(0) as u64)
            } else if s.class == SymbolClass::Glo as i64 {
                Def::Data(s.val.max(0) as u64)
            } else {
                continue;
            };
            defs.push((s.link_name().to_string(), def, s.is_weak));
        }
        // An alias may name a function of internal linkage, or another alias.
        let function = |name: &str| {
            let is = |s: &&crate::badc_codegen::symbol::Symbol| {
                s.defined_here && s.is_fun_entity() && !s.is_alias && s.link_name() == name
            };
            let s = self.program.symbols.iter().find(is)?;
            Some(Def::Code(super::host_index(s.val)))
        };
        for a in &self.program.function_aliases {
            let listed = || {
                defs.iter()
                    .find(|(n, ..)| *n == a.target)
                    .map(|&(_, d, _)| d)
            };
            if let Some(def @ Def::Code(_)) = function(&a.target).or_else(listed) {
                let weak = a.bind == crate::badc_codegen::program::AliasBind::Weak;
                defs.push((a.name.clone(), def, weak));
            }
        }
        if self.program.target.is_windows() {
            use crate::badc_backend::object::crt_defined::program_alias;
            let defines = |n: &str| defs.iter().any(|(d, ..)| d == n);
            let aliases: Vec<_> = (defs.iter())
                .filter_map(|&(ref n, def, weak)| Some((program_alias(n, defines)?, def, weak)))
                .collect();
            defs.extend(aliases);
        }
        defs
    }

    /// The strong external names referenced, neither defined, bound nor supplied.
    pub(super) fn undefined(&self, host_supplies: &dyn Fn(&str) -> bool) -> BTreeSet<String> {
        let mut names: BTreeSet<&str> = BTreeSet::new();
        for f in &self.funcs {
            for inst in &f.insts {
                if let Inst::Call { target_pc: pc, .. } | Inst::ImmCode(pc) = inst
                    && let Some(name) = self.imports.get(pc)
                {
                    names.insert(name);
                }
            }
            let refs = (f.extern_call_refs.iter())
                .chain(&f.extern_imm_code_refs)
                .chain(&f.extern_imm_data_refs)
                .chain(&f.extern_tls_refs);
            for &(_, sym) in refs {
                if let Some(s) = self.program.symbols.get(sym as usize)
                    && !s.defined_here
                {
                    names.insert(s.link_name());
                }
            }
        }
        let code_relocs = self
            .program
            .code_relocs
            .iter()
            .chain(&self.program.tls_code_relocs);
        for r in code_relocs {
            if let Some(name) = self.imports.get(&super::host_index_u64(r.target_ent_pc)) {
                names.insert(name);
            }
        }
        for r in &self.program.extern_data_relocs {
            names.insert(&r.symbol_name);
        }
        let internal = self.internal();
        (names.into_iter())
            .filter(|n| {
                !self.weak.contains(*n)
                    && !internal.contains(n)
                    && !self.data_bound(n)
                    && !(self.program.target.is_wasm() && *n == "__heap_base")
                    && super::supplied_name(n, &|x| ssa::interp_supplies(x) || host_supplies(x))
                        .is_none()
            })
            .map(String::from)
            .collect()
    }

    /// A function pointer carries its entry PC. Leave gaps before aligned
    /// entries, without allocating instructions or data for the gaps.
    fn place_code(&self, next: &mut usize) -> Result<CodeLayout, C5Error> {
        let base = *next;
        let mut shifts = BTreeMap::<usize, usize>::new();
        for s in &self.program.symbols {
            if s.code_align > 1 && s.defined_here && s.is_fun_entity() && !s.is_alias {
                let align = shifts.entry(super::host_index(s.val)).or_default();
                *align = (*align).max(s.code_align as usize);
            }
        }
        let limit = || {
            C5Error::hard(
                crate::badc_codegen::diag::Code::LIMIT,
                "the program's aligned function addresses exceed the interpreter's code address space",
            )
        };
        let mut shift = base;
        for (&pc, align) in &mut shifts {
            let entry = pc
                .checked_add(shift)
                .and_then(|at| at.checked_next_multiple_of(*align))
                .ok_or_else(limit)?;
            shift = entry - pc;
            *align = shift;
        }
        *next = self
            .pc_extent()
            .checked_add(shift)
            .filter(|&end| end as u64 <= ssa::code_addr_limit(self.program.target))
            .ok_or_else(limit)?;
        Ok(CodeLayout { base, shifts })
    }

    /// One past the highest `ent_pc` the unit uses.
    fn pc_extent(&self) -> usize {
        let funcs = self.funcs.iter().map(|f| f.end_pc.max(f.ent_pc + 1));
        let imports = self.imports.keys().map(|&pc| pc + 1);
        funcs.chain(imports).max().unwrap_or(0)
    }
}

pub(super) use crate::badc_backend::RunSources as Sources;

/// The run's units: the program's own, then the on-demand sources a native
/// link would join to them, offered once they leave a name undefined.
pub(super) fn units(
    program: Program,
    sources: Sources<'_>,
    host_supplies: &dyn Fn(&str) -> bool,
) -> Result<Vec<VmUnit>, C5Error> {
    let strict_align = program.strict_align;
    #[cfg(feature = "linker")]
    if let Some(sources) = sources {
        let joined = sources.joined_units(&program)?;
        let units = (joined.unwrap_or_else(|| alloc::vec![program]).into_iter())
            .enumerate()
            .map(|(i, p)| {
                let mut unit = VmUnit::lift(p, true, strict_align, host_supplies)?;
                unit.place = crate::badc_backend::joined::link_position(i, sources.ahead());
                Ok(unit)
            })
            .collect::<Result<_, C5Error>>()?;
        return pull_members(units, sources, strict_align, host_supplies);
    }
    let _ = sources;
    Ok(alloc::vec![VmUnit::lift(
        program,
        true,
        strict_align,
        host_supplies
    )?])
}

#[cfg(feature = "linker")]
fn pull_members(
    mut units: Vec<VmUnit>,
    sources: &dyn crate::badc_backend::linker::on_demand::RuntimeSources,
    strict_align: bool,
    host_supplies: &dyn Fn(&str) -> bool,
) -> Result<Vec<VmUnit>, C5Error> {
    let mut defined: BTreeSet<String> = BTreeSet::new();
    let mut undefined: BTreeSet<String> = sources.required().iter().cloned().collect();
    for unit in &units {
        let (strong, weak) = unit.program.link_definitions();
        defined.extend(strong.into_iter().chain(weak));
        undefined.extend(unit.undefined(host_supplies));
    }
    undefined.retain(|n| !defined.contains(n));
    if undefined.is_empty() {
        return Ok(units);
    }
    let members = sources.interp_members()?;
    crate::badc_backend::linker::on_demand::select(members, &mut defined, &mut undefined, |m| {
        let mut unit = VmUnit::lift(m.program.clone(), false, strict_align, host_supplies)?;
        unit.place = units.len();
        let refs = unit.undefined(host_supplies).into_iter().collect();
        units.push(unit);
        Ok(refs)
    })?;
    Ok(units)
}

/// The run's units joined.
#[derive(Default)]
pub(super) struct Linked {
    pub(super) funcs: Vec<FunctionSsa>,
    pub(super) data: Vec<u8>,
    /// Present when the program uses the linker-defined heap. Contains
    /// the data slots to relocate to its address, with their addends.
    pub(super) wasm_heap: Option<Vec<(usize, i64)>>,
    /// The interpreter's stdio block in `data`.
    pub(super) stdio: usize,
    pub(super) tls_base: usize,
    pub(super) binding_names: Vec<String>,
    pub(super) entry_pc: usize,
    pub(super) init_pcs: Vec<usize>,
    pub(super) fini_pcs: Vec<usize>,
    pub(super) debug: Option<super::debug::VmDebugInfo>,
}

struct CodeLayout {
    base: usize,
    /// The displacement from each aligned entry up to the next one.
    shifts: BTreeMap<usize, usize>,
}

impl CodeLayout {
    fn at(&self, pc: usize) -> usize {
        let shift = self
            .shifts
            .range(..=pc)
            .next_back()
            .map_or(self.base, |(_, &s)| s);
        pc + shift
    }
}

/// Where each unit starts in the joined program.
struct Bases {
    code: CodeLayout,
    data: u64,
    tls: u64,
    /// Each of the unit's bindings in the joined program, which holds a
    /// name once, so that a function's address is the same in every unit.
    bindings: Vec<i64>,
}

impl Bases {
    /// The joined program's binding for the unit's binding `i`; -1, which
    /// names none, for an index past the unit's.
    fn binding(&self, i: i64) -> i64 {
        (usize::try_from(i).ok())
            .and_then(|i| self.bindings.get(i).copied())
            .unwrap_or(-1)
    }
}

/// Each external name's defining unit, definition and weakness.
type Table = BTreeMap<String, (usize, Def, bool)>;

/// The library bindings of unit `k`'s functions that another unit defines,
/// each with the definition's `entry` and named parameters: the definition
/// outranks the binding, as in an image. A header binding yields to any
/// unit's definition, a function the interpreter supplies to a user unit's
/// (`users`), and a dllimport binding to none.
fn outranked_bindings(
    u: &VmUnit,
    k: usize,
    table: &Table,
    internal: &BTreeSet<String>,
    users: &[bool],
    entry: &dyn Fn(usize, Def) -> (usize, usize),
) -> BTreeMap<i64, (usize, usize)> {
    let header = (u.program.dylibs.iter()).map(|d| d.bindings.len()).sum();
    let headers = (u.binding_names.iter().enumerate()).take(header);
    let headers = headers.map(|(i, name)| (i as i64, name.as_str(), false));
    let supplied = (u.supplied_bindings.iter()).map(|(link, &i)| (i, link.as_str(), true));
    (headers.chain(supplied))
        .filter(|&(i, name, _)| !u.dllimport.contains(&i) && !internal.contains(name))
        .filter_map(|(i, name, supplied)| match table.get(name) {
            Some(&(unit, def @ Def::Code(_), _)) if unit != k && (users[unit] || !supplied) => {
                Some((i, entry(unit, def)))
            }
            _ => None,
        })
        .collect()
}

/// The error for `program`'s reference to `name`, with its note.
fn undefined(program: &Program, name: &str) -> C5Error {
    let notes = program.undefined_notes();
    let note = notes
        .get(name)
        .map_or_else(String::new, |n| format!(": {n}"));
    let name = crate::badc_codegen::mach_o_name::shown(name);
    C5Error::Runtime(format!("undefined reference to `{name}`{note}"))
}

/// The interpreter's object for a C library object the unit binds as data:
/// a standard stream's `FILE *`.
fn bound_object(unit: &VmUnit, stdio: usize, name: &str) -> Option<i64> {
    (unit.data_bound(name))
        .then(|| ssa::std_stream_object(stdio, name))
        .flatten()
        .map(|at| at as i64)
}

/// An object nothing in the unit defines: host data the interpreter
/// cannot reach, or an undefined reference.
fn unreachable_object(unit: &VmUnit, name: &str) -> C5Error {
    if unit.data_bound(name) {
        return C5Error::Runtime(format!(
            "`{name}` is bound to host data; the interpreter cannot \
             reach host memory (use --jit or compile natively)"
        ));
    }
    undefined(&unit.program, name)
}

/// Join `units`, the program first; a reference nothing defines is refused
/// unless the name is weak, then the null address.
pub(super) fn link(units: Vec<VmUnit>) -> Result<Linked, C5Error> {
    link_with_debug(units, false)
}

/// [`link`], optionally preserving per-unit source file tables, local
/// variable records, globals, and type definitions for [`super::VmDebugger`].
pub(super) fn link_with_debug(units: Vec<VmUnit>, collect_debug: bool) -> Result<Linked, C5Error> {
    let target = units[0].program.target;
    let pw = target.ptr_width_bytes();
    let static_limit_err = |bytes: u64| {
        C5Error::hard(
            crate::badc_codegen::diag::Code::LIMIT,
            alloc::format!(
                "the program's static storage is {bytes} bytes, more than this run can hold"
            ),
        )
    };
    let mut bases = Vec::with_capacity(units.len());
    let (mut pc, mut data, mut tls) = (0usize, NULL_PAGE as u64, 0u64);
    let mut binding_names: Vec<String> = Vec::new();
    let mut binding_of: BTreeMap<&str, i64> = BTreeMap::new();
    let mut tls_align = 16usize;
    for u in &units {
        let align = u.program.data_align.max(16) as u64;
        let unit_tls_align = crate::badc_codegen::layout::tls_image_align(u.program.tls_align);
        tls_align = tls_align.max(unit_tls_align);
        data = data
            .checked_next_multiple_of(align)
            .ok_or_else(|| static_limit_err(u64::MAX))?;
        tls = tls
            .checked_next_multiple_of(unit_tls_align as u64)
            .ok_or_else(|| static_limit_err(u64::MAX))?;
        let bindings = (u.binding_names.iter())
            .map(|name| {
                *binding_of.entry(name).or_insert_with(|| {
                    binding_names.push(name.clone());
                    binding_names.len() as i64 - 1
                })
            })
            .collect();
        bases.push(Bases {
            code: u.place_code(&mut pc)?,
            data,
            tls,
            bindings,
        });
        data = data
            .checked_add(u.program.image_len() as u64)
            .ok_or_else(|| static_limit_err(u64::MAX))?;
        tls = tls
            .checked_add(u.program.tls_len() as u64)
            .ok_or_else(|| static_limit_err(u64::MAX))?;
    }
    let mut table = Table::new();
    for (k, u) in units.iter().enumerate() {
        for (name, def, weak) in u.definitions() {
            let replace = match table.get(&name) {
                None => true,
                Some(&(held, _, held_weak)) => {
                    crate::badc_backend::joined::replaces(units[held].is_user, held_weak, weak)
                }
            };
            if replace {
                table.insert(name, (k, def, weak));
            }
        }
    }
    let address = |unit: usize, def: Def| -> i64 {
        let b = &bases[unit];
        match def {
            Def::Code(pc) => b.code.at(pc) as i64,
            Def::Data(off) => (off + b.data) as i64,
            Def::Tls(off) => (off + b.tls) as i64,
        }
    };
    let named: Vec<BTreeMap<usize, usize>> = (units.iter())
        .map(|u| u.funcs.iter().map(|f| (f.ent_pc, f.n_params)).collect())
        .collect();
    let users: Vec<bool> = units.iter().map(|u| u.is_user).collect();
    let tls_block_u64 = data
        .checked_next_multiple_of(tls_align as u64)
        .ok_or_else(|| static_limit_err(data))?;
    let image_len_u64 = tls_block_u64
        .checked_add(tls)
        .ok_or_else(|| static_limit_err(u64::MAX))?;
    let tls_block = usize::try_from(tls_block_u64).map_err(|_| static_limit_err(image_len_u64))?;
    let image_len = usize::try_from(image_len_u64).map_err(|_| static_limit_err(image_len_u64))?;
    let mut image = crate::badc_codegen::zeroed_bytes(image_len)
        .ok_or_else(|| static_limit_err(image_len_u64))?;
    let stdio = ssa::reserve_stdio(&mut image);
    let mut out = Linked {
        funcs: Vec::new(),
        data: Vec::new(),
        wasm_heap: None,
        stdio,
        tls_base: tls_block,
        binding_names,
        entry_pc: bases[0].code.at(units[0].program.entry_pc),
        init_pcs: Vec::new(),
        fini_pcs: Vec::new(),
        debug: None,
    };
    let mut debug_info = collect_debug.then(super::debug::VmDebugInfo::default);
    let mut file_indices: BTreeMap<String, u32> = BTreeMap::new();
    let mut seen_ext_globals: BTreeSet<String> = BTreeSet::new();
    let mut inits: Vec<(usize, InitTable, usize)> = Vec::new();
    for (k, mut u) in units.into_iter().enumerate() {
        let b = &bases[k];
        let internal: BTreeSet<String> = u.internal().into_iter().map(String::from).collect();
        let resolve = |name: &str| -> Option<(usize, Def)> {
            let &(unit, def, _) = table.get(name)?;
            (!internal.contains(name)).then_some((unit, def))
        };
        let code = |name: &str| match resolve(name) {
            Some((unit, def @ Def::Code(_))) => Some(super::host_index(address(unit, def))),
            _ => None,
        };
        // A PE image gives an imported function its import thunk's address in
        // data, and in code but where a dllimport declaration reads the slot.
        let thunk = match u.program.target.binary_format() {
            crate::badc_codegen::target::BinaryFormat::Pe => ssa::IMPORT_THUNK_TAG,
            _ => 0,
        };
        let outranked = outranked_bindings(&u, k, &table, &internal, &users, &|unit, def| {
            let at = super::host_index(address(unit, def));
            let Def::Code(pc) = def else { return (at, 0) };
            (at, named[unit].get(&pc).copied().unwrap_or(0))
        });
        // Own references move with the unit; the others bind by name.
        let mut funcs = core::mem::take(&mut u.funcs);
        for f in &mut funcs {
            let mut named: BTreeSet<u32> = BTreeSet::new();
            for (v, sym) in core::mem::take(&mut f.extern_call_refs) {
                let Some(name) = u.undefined_symbol(sym) else {
                    continue;
                };
                let target = match code(name) {
                    Some(pc) => pc,
                    None if u.weak.contains(name) => usize::MAX,
                    None => return Err(undefined(&u.program, name)),
                };
                if let Inst::Call { target_pc, .. } = &mut f.insts[v as usize] {
                    *target_pc = target;
                }
                named.insert(v);
            }
            for (v, sym) in core::mem::take(&mut f.extern_imm_code_refs) {
                let Some(name) = u.undefined_symbol(sym) else {
                    continue;
                };
                f.insts[v as usize] = match code(name) {
                    Some(pc) => Inst::ImmCode(pc),
                    None if u.weak.contains(name) => Inst::Imm(0),
                    None => return Err(undefined(&u.program, name)),
                };
                named.insert(v);
            }
            let objects = (core::mem::take(&mut f.extern_imm_data_refs).into_iter())
                .map(|r| (r, false))
                .chain(
                    core::mem::take(&mut f.extern_tls_refs)
                        .into_iter()
                        .map(|r| (r, true)),
                );
            for ((v, sym), tls) in objects {
                let Some(name) = u.undefined_symbol(sym) else {
                    // The unit's own, which `settle` left it.
                    let at = u.program.symbols.get(sym as usize).map_or(0, |s| s.val);
                    f.insts[v as usize] = match tls {
                        true => Inst::TlsAddr(at),
                        false => Inst::ImmData(at),
                    };
                    continue;
                };
                f.insts[v as usize] = match resolve(name) {
                    Some((unit, def @ Def::Data(_))) if !tls => Inst::ImmData(address(unit, def)),
                    Some((unit, def @ Def::Tls(_))) if tls => Inst::TlsAddr(address(unit, def)),
                    Some((unit, def @ Def::Code(_))) if !tls => {
                        Inst::ImmCode(super::host_index(address(unit, def)))
                    }
                    _ => match bound_object(&u, stdio, name) {
                        Some(at) if !tls => Inst::ImmData(at),
                        None if !tls && target.is_wasm() && name == "__heap_base" => {
                            out.wasm_heap.get_or_insert_default();
                            Inst::ImmData(WASM_HEAP_BASE)
                        }
                        _ if u.weak.contains(name) => Inst::Imm(0),
                        _ => return Err(unreachable_object(&u, name)),
                    },
                };
                named.insert(v);
            }
            for (i, inst) in f.insts.iter_mut().enumerate() {
                if named.contains(&(i as u32)) {
                    continue;
                }
                // A weak function no unit defines is the null address, as a
                // link resolves it; only a call to it, when made, fails.
                let null = |name: &String| u.weak.contains(name) && code(name).is_none();
                match inst {
                    Inst::ImmCode(pc) if u.imports.get(pc).is_some_and(null) => {
                        *inst = Inst::Imm(0);
                    }
                    Inst::Call { target_pc: pc, .. } | Inst::ImmCode(pc) => {
                        *pc = match u.imports.get(pc) {
                            Some(name) => match code(name) {
                                Some(at) => at,
                                None if u.weak.contains(name.as_str()) => usize::MAX,
                                None => return Err(undefined(&u.program, name)),
                            },
                            None => b.code.at(*pc),
                        };
                    }
                    Inst::ImmData(off) => *off += b.data as i64,
                    Inst::TlsAddr(off) => *off += b.tls as i64,
                    Inst::ParentLocalAddr { parent, .. } => *parent = b.code.at(*parent),
                    Inst::CallExt { binding_idx, call } => match outranked.get(binding_idx) {
                        Some(&(at, named)) => {
                            let mut call = core::mem::take(call);
                            call.fixed_args = named.min(call.args.len());
                            *inst = Inst::Call {
                                target_pc: at,
                                call,
                            };
                        }
                        None => *binding_idx = b.binding(*binding_idx),
                    },
                    Inst::ImmExtCode(idx) => match outranked.get(idx) {
                        Some(&(at, _)) => *inst = Inst::ImmCode(at),
                        None => {
                            let tag = if u.dllimport.contains(idx) { 0 } else { thunk };
                            *idx = b.binding(*idx) | tag;
                        }
                    },
                    _ => {}
                }
            }
            for block in &mut f.blocks {
                block.start_pc = b.code.at(block.start_pc);
                if let Terminator::TailExt(idx) = &mut block.terminator {
                    *idx = b.binding(*idx);
                }
            }
            f.ent_pc = b.code.at(f.ent_pc);
            f.end_pc = b.code.at(f.end_pc);
            for s in &mut f.seh_scopes {
                use crate::badc_codegen::ir::ScopeHandler;
                if let ScopeHandler::Filter(pc) | ScopeHandler::Finally(pc) = &mut s.handler {
                    *pc = b.code.at(*pc);
                }
            }
            for r in &mut f.label_data_relocs {
                r.data_offset += b.data;
            }
        }
        // A slot naming a C-library binding holds `Inst::ImmExtCode`'s value.
        let program = &u.program;
        let slot_value = |r: &crate::badc_codegen::program::CodeReloc| -> Result<u64, C5Error> {
            let pc = super::host_index_u64(r.target_ent_pc);
            let binding = program
                .sys_trampolines
                .iter()
                .find(|t| t.0 == r.target_ent_pc);
            let raw = match (binding, u.imports.get(&pc)) {
                (Some(&(_, idx)), _) => match outranked.get(&idx) {
                    Some(&(at, _)) => ssa::tag_code_addr(target, at) as u64,
                    None => ssa::tag_import_addr(target, thunk | b.binding(idx)) as u64,
                },
                (None, Some(name)) => match code(name) {
                    Some(at) => ssa::tag_code_addr(target, at) as u64,
                    None => match u.supplied_bindings.get(name.as_str()) {
                        Some(&idx) => ssa::tag_import_addr(target, thunk | b.binding(idx)) as u64,
                        None if u.weak.contains(name.as_str()) => 0,
                        None => return Err(undefined(&u.program, name)),
                    },
                },
                (None, None) => ssa::tag_code_addr(target, b.code.at(pc)) as u64,
            };
            Ok(raw.wrapping_add_signed(r.addend))
        };
        let at = super::host_index_u64(b.data);
        image[at..at + program.data.len()].copy_from_slice(&program.data);
        let put = |image: &mut [u8], off: usize, v: u64| {
            image[off..off + pw].copy_from_slice(&v.to_le_bytes()[..pw]);
        };
        // A pointer-to-object slot holds the object's offset in the image.
        for r in &program.data_relocs {
            put(
                &mut image,
                at + super::host_index_u64(r.data_offset),
                r.target_offset.wrapping_add(b.data),
            );
        }
        for r in &program.code_relocs {
            put(
                &mut image,
                at + super::host_index_u64(r.data_offset),
                slot_value(r)?,
            );
        }
        // A slot naming a weak object nothing defines holds the null
        // address plus its offset, as a link fills it.
        for r in &program.extern_data_relocs {
            let value = match resolve(&r.symbol_name) {
                Some((unit, def @ (Def::Data(_) | Def::Tls(_)))) => address(unit, def) as u64,
                Some((unit, def @ Def::Code(_))) => {
                    ssa::tag_code_addr(target, super::host_index(address(unit, def))) as u64
                }
                None => match bound_object(&u, stdio, &r.symbol_name) {
                    Some(at) => at as u64,
                    None if target.is_wasm() && r.symbol_name == "__heap_base" => {
                        out.wasm_heap
                            .get_or_insert_default()
                            .push((at + super::host_index_u64(r.data_offset), r.addend));
                        continue;
                    }
                    None if u.weak.contains(r.symbol_name.as_str()) => 0,
                    None => return Err(unreachable_object(&u, &r.symbol_name)),
                },
            };
            put(
                &mut image,
                at + super::host_index_u64(r.data_offset),
                value.wrapping_add_signed(r.addend),
            );
        }
        // The unit's thread-local template, at its offset in the block.
        let tls_at = tls_block + super::host_index_u64(b.tls);
        image[tls_at..tls_at + program.tls_data.len()].copy_from_slice(&program.tls_data);
        for r in &program.tls_data_relocs {
            put(
                &mut image,
                tls_at + super::host_index_u64(r.data_offset),
                r.target_offset.wrapping_add(b.data),
            );
        }
        for r in &program.tls_code_relocs {
            put(
                &mut image,
                tls_at + super::host_index_u64(r.data_offset),
                slot_value(r)?,
            );
        }
        for TableSlot { table, offset } in program.table_slots() {
            let is_here = |at: u64| at == offset as u64;
            let own = program.code_relocs.iter().find(|r| is_here(r.data_offset));
            let mut others = program.extern_data_relocs.iter();
            let pc = match own.map(|r| super::host_index_u64(r.target_ent_pc)) {
                Some(pc) => match u.imports.get(&pc) {
                    Some(name) => code(name),
                    None => Some(b.code.at(pc)),
                },
                None => {
                    (others.find(|r| is_here(r.data_offset))).and_then(|r| code(&r.symbol_name))
                }
            };
            inits.extend(pc.map(|pc| (u.place, table, pc)));
        }
        for f in &program.init_funcs {
            inits.push((u.place, f.table(), b.code.at(f.ent_pc)));
        }
        if let Some(dbg) = debug_info.as_mut() {
            let file_map = merge_source_files(dbg, &mut file_indices, &u.program, &mut funcs);
            let default_file = file_map[0];
            let typedefs = spelled_typedefs(&u.program);
            merge_debug_functions(dbg, &mut u, k, &funcs, &b.code, &file_map);
            if u.is_user {
                let mut seen_unit_globals: BTreeSet<(Option<u64>, String)> = BTreeSet::new();
                for sym in &u.program.symbols {
                    if sym.class != SymbolClass::Glo as i64
                        || !sym.defined_here
                        || sym.name.is_empty()
                        || sym.is_alias
                        || sym.artificial
                        || !matches!(sym.linkage, Linkage::External | Linkage::Internal)
                    {
                        continue;
                    }
                    let owner_ent_pc = sym
                        .owner_ent_pc
                        .map(|pc| b.code.at(super::host_index_u64(pc)) as u64);
                    let link_name = sym.link_name().to_string();
                    let addr = if sym.linkage == Linkage::External && owner_ent_pc.is_none() {
                        match table.get(&link_name) {
                            Some(&(winner_k, def, _)) if winner_k == k => {
                                if !seen_ext_globals.insert(link_name) {
                                    continue;
                                }
                                match def {
                                    Def::Tls(off) => {
                                        tls_block + super::host_index_u64(bases[winner_k].tls + off)
                                    }
                                    Def::Data(off) => {
                                        super::host_index_u64(bases[winner_k].data + off)
                                    }
                                    Def::Code(_) => continue,
                                }
                            }
                            _ => continue,
                        }
                    } else {
                        if !seen_unit_globals.insert((owner_ent_pc, link_name)) {
                            continue;
                        }
                        if sym.is_thread_local {
                            tls_block + super::host_index_u64(b.tls + sym.val.max(0) as u64)
                        } else {
                            super::host_index_u64(b.data + sym.val.max(0) as u64)
                        }
                    };
                    let display_name = if owner_ent_pc.is_some() {
                        sym.name
                            .rsplit_once('.')
                            .filter(|(_, suffix)| {
                                !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
                            })
                            .map_or(sym.name.as_str(), |(base, _)| base)
                            .to_string()
                    } else {
                        sym.name.clone()
                    };
                    dbg.globals.push(super::debug::DebugGlobal {
                        name: display_name,
                        unit_idx: k,
                        addr,
                        type_tag: sym.type_,
                        array_size: sym.debug_array_size(),
                        array_dims: sym.array_dims.clone(),
                        fn_ptr_indirection: sym.fn_ptr_indirection,
                        is_thread_local: sym.is_thread_local,
                        owner_ent_pc,
                        decl_file: (file_map.get(sym.binding.decl_file as usize).copied())
                            .unwrap_or(default_file),
                        decl_line: sym.binding.decl_line as u32,
                        scope_end_line: sym.binding.scope_end_line,
                        typedef: sym.binding.decl_spelling.typedef,
                    });
                }
            }
            dbg.units.push(super::debug::DebugUnit {
                structs: core::mem::take(&mut u.program.structs),
                quals: core::mem::take(&mut u.program.quals),
                enums: core::mem::take(&mut u.program.enums),
                typedefs,
            });
        }
        out.funcs.append(&mut funcs);
    }
    // A `&&label` initializer slot holds the value a runtime label
    // address has: the code position `Inst::BlockAddr` materializes for
    // the label's block, which `GotoIndirect` decodes.
    for (func_idx, f) in out.funcs.iter().enumerate() {
        for r in &f.label_data_relocs {
            let off = super::host_index_u64(r.data_offset);
            let runtime = ssa::code_position_for(target, func_idx, r.block as usize, 0) as u64;
            image[off..off + pw].copy_from_slice(&runtime.to_le_bytes()[..pw]);
        }
    }
    // A stable sort keeps a unit's source order.
    inits.sort_by_key(|e| e.0);
    let order = init_order(inits.into_iter().map(|(_, table, pc)| (table, pc)));
    (out.init_pcs, out.fini_pcs) = (order.init, order.fini);
    out.data = image;
    out.debug = debug_info;
    Ok(out)
}

/// Keep source names and locals attached to each linked function by its
/// relocated entry PC, including private functions with identical names.
fn merge_debug_functions(
    dbg: &mut super::debug::VmDebugInfo,
    u: &mut VmUnit,
    unit_idx: usize,
    funcs: &[FunctionSsa],
    code: &CodeLayout,
    file_map: &[u32],
) {
    let default_file = file_map[0];
    let mut vars_by_pc: BTreeMap<u64, Vec<super::debug::DebugLocal>> = BTreeMap::new();
    for v in core::mem::take(&mut u.program.variables) {
        let decl_file = file_map
            .get(v.decl_file as usize)
            .copied()
            .unwrap_or(default_file);
        vars_by_pc
            .entry(code.at(super::host_index_u64(v.function_bc_pc)) as u64)
            .or_default()
            .push(super::debug::DebugLocal {
                name: v.name,
                type_tag: v.type_tag,
                fp_slot: v.fp_slot,
                is_parameter: v.is_parameter,
                decl_line: v.decl_line,
                decl_file,
                scope_end_line: v.scope_end_line,
                vla_slots: v.vla_slots,
                vla_high: v.vla_high,
                vla_extra_high_slots: v.vla_extra_high_slots,
                slot_offset: v.slot_offset,
                array_size: v.array_size,
                array_dims: v.array_dims,
                fn_ptr_indirection: v.fn_ptr_indirection,
                typedef: v.decl_spelling.typedef,
            });
    }
    // C keeps the identifier on the symbol for asm labels and private
    // inline bodies. Other frontends record it in the unit's debug map.
    for s in &u.program.symbols {
        if s.class == SymbolClass::Fun as i64
            && s.defined_here
            && !s.name.is_empty()
            && s.def_link_name() != s.name
        {
            u.program
                .debug_names
                .entry(s.def_link_name().into())
                .or_insert_with(|| s.name.clone());
        }
    }
    for f in funcs {
        let locals = vars_by_pc.remove(&(f.ent_pc as u64)).unwrap_or_default();
        dbg.funcs.push(super::debug::DebugFuncInfo {
            unit_idx,
            source_name: u.program.debug_names.remove(&f.name),
            is_user: u.is_user,
            locals,
        });
    }
}

/// Adds the source files of `program` to the run's table and points the
/// positions in its functions at them. Returns the run's index of each file
/// of the unit, the first being the unit's own.
fn merge_source_files(
    dbg: &mut super::debug::VmDebugInfo,
    file_indices: &mut BTreeMap<String, u32>,
    program: &Program,
    funcs: &mut [FunctionSsa],
) -> Vec<u32> {
    let n_files = program.source_files.len().max(1);
    let mut file_map: Vec<u32> = Vec::with_capacity(n_files);
    for i in 0..n_files {
        let raw = program.source_file_name(i);
        let name = if !raw.is_empty() {
            raw
        } else {
            program.source_path.as_str()
        };
        let idx = if let Some(&existing) = file_indices.get(name) {
            existing
        } else {
            let next = dbg.source_files.len() as u32;
            dbg.source_files.push(name.to_string());
            file_indices.insert(name.to_string(), next);
            next
        };
        file_map.push(idx);
    }
    let default_file = file_map[0];
    for f in funcs {
        for src in &mut f.inst_src {
            if src.line > 0 {
                src.file = file_map
                    .get(src.file as usize)
                    .copied()
                    .unwrap_or(default_file);
            }
        }
        for block in &mut f.blocks {
            if block.term_src.line > 0 {
                block.term_src.file = file_map
                    .get(block.term_src.file as usize)
                    .copied()
                    .unwrap_or(default_file);
            }
        }
    }
    file_map
}

/// The name and type of each typedef an object or member of `program`
/// spells its type with, by symbol index. A typedef of an array or of a
/// function type names more than the base type a tag spells, so it is
/// left out.
fn spelled_typedefs(program: &Program) -> BTreeMap<u32, (String, i64)> {
    let objects = (program.symbols.iter()).map(|s| s.binding.decl_spelling.typedef);
    let locals = (program.variables.iter()).map(|v| v.decl_spelling.typedef);
    let members = (program.structs.iter())
        .flat_map(|sd| sd.fields.iter())
        .map(|f| f.decl_spelling.typedef);
    let mut out = BTreeMap::new();
    for i in objects.chain(locals).chain(members).flatten() {
        let Some(sym) = program.symbols.get(i as usize) else {
            continue;
        };
        if sym.class == SymbolClass::Typedef as i64
            && !sym.name.is_empty()
            && sym.array_size == 0
            && sym.fn_ptr_indirection == 0
            && !sym.is_function_type
        {
            out.entry(i)
                .or_insert_with(|| (sym.name.clone(), sym.type_));
        }
    }
    out
}
