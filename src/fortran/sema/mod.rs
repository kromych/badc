//! Multi-module Fortran 90/77 semantic analyzer.
//!
//! Orders modules topologically by `USE` dependencies, provides built-in
//! `ISO_FORTRAN_ENV` and `ISO_C_BINDING` modules, resolves types, constants,
//! `COMMON` / `EQUIVALENCE` / `DATA` storage, generic `INTERFACE` overloads,
//! statement functions, and produces [`HirProgram`] plus exported [`ModuleInterface`]s.

pub(crate) mod body;
pub(crate) mod const_eval;
pub(crate) mod intrinsics;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::*;
use super::diag::{FortranError, Phase};
use super::hir::*;
use super::types::*;

use self::body::ProcAnalyzer;
use self::const_eval::{
    ConstEnv, ConstProcScope, MAX_CONST_BYTES, const_val_mem_cost, eval_const_expr,
    resolve_type_spec_in_env, write_const_to_bytes,
};

/// Maximum size in bytes permitted for any single static/stack Fortran object or COMMON block.
pub(crate) const MAX_STATIC_OBJECT_BYTES: u64 = 256 * 1024 * 1024;
pub(crate) const MAX_CONST_CHAR_LEN: usize = 1_048_576;
pub(crate) const ASSIGN_ACCESS_KEY: &str = "\0assign";

pub(crate) fn op_access_key(op: &str) -> String {
    format!("\0op:{op}")
}

/// One parsed Fortran source unit fed to semantic analysis.
#[derive(Debug, Clone)]
pub struct SourceUnit {
    pub file_name: String,
    /// When true (separate `-c` compilation), definitions in this unit are imported as
    /// external symbols rather than emitted locally.
    pub external_only: bool,
    pub file: SourceFile,
}

/// Semantic analysis options.
#[derive(Debug, Clone)]
pub struct SemaOptions {
    pub default_int_kind: u8,
    pub default_real_kind: u8,
    pub implicit_none: bool,
    /// External module interfaces loaded from `.mod` files on disk (for separate `-c` builds).
    pub external_modules: Vec<ModuleInterface>,
}

impl Default for SemaOptions {
    fn default() -> Self {
        Self {
            default_int_kind: 4,
            default_real_kind: 4,
            implicit_none: false,
            external_modules: Vec::new(),
        }
    }
}

/// Exported procedure signature stored in a [`ModuleInterface`].
#[derive(Debug, Clone)]
pub struct ModuleProcSig {
    pub name: String,
    pub link_name: String,
    pub kind: SubprogramKind,
    pub result_name: Option<String>,
    pub ret_type: FType,
    pub params: Vec<ParamSig>,
    pub is_elemental: bool,
    pub bind_c: bool,
    pub has_explicit_interface: bool,
    pub is_same_file_implicit: bool,
    pub is_abstract: bool,
    pub is_separate_iface: bool,
    pub ret_is_pointer: bool,
    pub ret_is_allocatable: bool,
    pub proc_id: Option<ProcId>,
    pub param_dim_specs: BTreeMap<String, Vec<DimSpec>>,
    pub param_char_lens: BTreeMap<String, CharLenSpec>,
}

/// Exported module variable metadata stored in a [`ModuleInterface`].
#[derive(Debug, Clone)]
pub struct ModuleVarSig {
    pub name: String,
    pub link_name: String,
    pub ty: FType,
    pub is_allocatable: bool,
    pub is_pointer: bool,
    pub global_id: Option<GlobalId>,
    pub common_alias: Option<(Option<String>, u64)>,
}

/// Metadata for an `EXTERNAL` or bare `PROCEDURE()` name in a module or procedure scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalNameInfo {
    /// Canonical external target name (preserved across `USE` renaming chains).
    pub target: String,
    /// Implicit return type fixed by the defining scope's `IMPLICIT` rules (when untyped).
    pub implicit_ret: Option<BaseType>,
    /// True when `implicit_ret` is fixed by an enclosing/imported scope rather than local `IMPLICIT` rules.
    pub fixed_implicit: bool,
}

impl ExternalNameInfo {
    pub fn local(target: String) -> Self {
        Self {
            target,
            implicit_ret: None,
            fixed_implicit: false,
        }
    }

    pub fn fixed(target: String, implicit_ret: Option<BaseType>) -> Self {
        Self {
            target,
            implicit_ret,
            fixed_implicit: true,
        }
    }
}

/// Exported interface of one Fortran `MODULE` (used both in-memory and for `.mod` files).
#[derive(Debug, Clone, Default)]
pub struct ModuleInterface {
    pub name: String,
    pub constants: BTreeMap<String, ConstVal>,
    pub derived_types: BTreeMap<String, DerivedType>,
    pub vars: BTreeMap<String, ModuleVarSig>,
    pub procs: BTreeMap<String, ModuleProcSig>,
    /// Generic interface name -> list of specific procedure names (in this module or imported).
    pub generics: BTreeMap<String, Vec<ModuleProcSig>>,
    /// Defined operator (`+`, `.cross.`, ...) -> specific procedures.
    pub operators: BTreeMap<String, Vec<ModuleProcSig>>,
    /// Defined assignment (`=`) -> specific subroutines.
    pub assignments: Vec<ModuleProcSig>,
    /// Public visibility defaults / explicit visibility.
    pub private_names: BTreeSet<String>,
    /// Standalone `EXTERNAL` or bare `PROCEDURE()` names (local -> target & implicit type).
    pub external_names: BTreeMap<String, ExternalNameInfo>,
    /// Standalone `INTRINSIC` names (local -> canonical intrinsic name).
    pub intrinsic_names: BTreeMap<String, String>,
    /// Enclosing module `IMPLICIT` rules inherited by module procedures (empty = `IMPLICIT NONE`).
    pub implicit_rules: BTreeMap<u8, BaseType>,
}

fn iface_proc_scope<'a>(
    iface: &'a ModuleInterface,
    non_intr_names: Option<&'a BTreeSet<String>>,
    extra_non_intr: Option<&'a BTreeSet<String>>,
    extra_intr: Option<&'a BTreeSet<String>>,
    non_var_names: Option<&'a BTreeSet<String>>,
) -> ConstProcScope<'a> {
    ConstProcScope {
        external_names: Some(&iface.external_names),
        intrinsic_names: Some(&iface.intrinsic_names),
        procs: Some(&iface.procs),
        vars: Some(&iface.vars),
        non_intr_names,
        extra_non_intr,
        extra_intr,
        generics: Some(&iface.generics),
        stmt_funcs: None,
        non_var_names,
        ptr_vars: None,
    }
}

/// Complete semantic analysis state shared across all program units.
pub(crate) struct SemaCtx {
    pub opts: SemaOptions,
    pub types: TypeTable,
    pub commons: Vec<HirCommonBlock>,
    pub common_map: BTreeMap<String, CommonId>,
    pub globals: Vec<HirGlobal>,
    pub procs: Vec<HirProc>,
    pub extern_procs: Vec<HirExternProc>,
    pub extern_proc_map: BTreeMap<String, ExternProcId>,
    /// Top-level external procedure signatures defined in this compilation (keyed by lowercase name).
    pub defined_ext_procs: BTreeMap<String, ModuleProcSig>,
    /// All known module interfaces (built-in + external `.mod` + compiled in this invocation).
    pub modules: BTreeMap<String, ModuleInterface>,
    /// Modules defined locally in this compilation (to emit `.mod` files for).
    pub emitted_modules: Vec<String>,
    pub main_proc: Option<ProcId>,
    pub errors: Vec<FortranError>,
    pub next_anon_id: u32,
}

pub(crate) enum StaticWriteMode<'a> {
    Whole(&'a FType),
    Scalar {
        base: BaseType,
        width: Option<usize>,
    },
}

fn write_const_mode_bytes(
    types: &TypeTable,
    buf: &mut [u8],
    byte_off: usize,
    val: &ConstVal,
    mode: StaticWriteMode<'_>,
) {
    match mode {
        StaticWriteMode::Whole(ty) => {
            let sz = types.storage_size_of(ty, false) as usize;
            let end = byte_off.saturating_add(sz).min(buf.len());
            if byte_off < end {
                write_const_to_bytes(val, ty, types, &mut buf[byte_off..end]);
            }
        }
        StaticWriteMode::Scalar { base, width } => {
            let eff_base = if let Some(w) = width
                && base.is_character()
            {
                BaseType::Character(CharLen::Const(w))
            } else {
                base
            };
            let esz = width.unwrap_or_else(|| types.base_size_of(base) as usize);
            let end = byte_off.saturating_add(esz).min(buf.len());
            if byte_off < end {
                const_eval::write_const_scalar_bytes(val, eff_base, types, &mut buf[byte_off..end]);
            }
        }
    }
}

impl SemaCtx {
    fn new(opts: SemaOptions) -> Self {
        let mut ctx = Self {
            opts,
            types: TypeTable::new(),
            commons: Vec::new(),
            common_map: BTreeMap::new(),
            globals: Vec::new(),
            procs: Vec::new(),
            extern_procs: Vec::new(),
            extern_proc_map: BTreeMap::new(),
            defined_ext_procs: BTreeMap::new(),
            modules: BTreeMap::new(),
            emitted_modules: Vec::new(),
            main_proc: None,
            errors: Vec::new(),
            next_anon_id: 0,
        };
        ctx.register_builtin_modules();
        let ext_mods = ctx.opts.external_modules.clone();
        for m in ext_mods {
            ctx.import_external_module(m);
        }
        ctx
    }

    pub fn const_env<'a>(
        &'a self,
        constants: &'a BTreeMap<String, ConstVal>,
        var_types: &'a BTreeMap<String, FType>,
        derived_map: &'a BTreeMap<String, DerivedId>,
    ) -> ConstEnv<'a> {
        ConstEnv {
            constants,
            loop_vars: None,
            var_types,
            derived_map,
            implicit: None,
            proc_scope: ConstProcScope::default(),
            types: &self.types,
            default_int_kind: self.opts.default_int_kind,
            default_real_kind: self.opts.default_real_kind,
            step_budget: None,
            require_const: false,
        }
    }

    fn import_external_module(&mut self, mut m: ModuleInterface) {
        // Pass 1: allocate or deduplicate derived types by canonical `(origin_module, origin_name)`.
        let existing_len = self.types.derived.len();
        let mut id_map: BTreeMap<DerivedId, DerivedId> = BTreeMap::new();
        let mut reused_ids: BTreeSet<DerivedId> = BTreeSet::new();
        let mut seen_origins: BTreeMap<(String, String), DerivedId> = BTreeMap::new();
        for dt in m.derived_types.values_mut() {
            if let Some(&existing) = id_map.get(&dt.id) {
                dt.id = existing;
                continue;
            }
            if let Some(ref orig_mod) = dt.module
                && seen_origins.contains_key(&(orig_mod.clone(), dt.name.clone()))
            {
                self.errors.push(FortranError::new(
                    Phase::Sema,
                    super::span::Span::DUMMY,
                    format!(
                        "imported module `{}` has conflicting definitions for derived type `{}`",
                        m.name, dt.name
                    ),
                ));
            }
            let canonical = if dt.module.is_some() {
                self.types.derived[..existing_len]
                    .iter()
                    .find(|ex| ex.module == dt.module && ex.name == dt.name)
                    .map(|ex| ex.id)
            } else {
                None
            };
            let new_id = if let Some(ex_id) = canonical {
                reused_ids.insert(ex_id);
                ex_id
            } else {
                self.types.alloc_derived(
                    dt.name.clone(),
                    dt.module.clone(),
                    dt.is_sequence,
                    dt.bind_c,
                )
            };
            if let Some(ref orig_mod) = dt.module {
                seen_origins.insert((orig_mod.clone(), dt.name.clone()), new_id);
            }
            id_map.insert(dt.id, new_id);
            dt.id = new_id;
        }
        // Pass 2: remap field types/defaults for newly allocated types, and verify reused types match.
        for dt in m.derived_types.values_mut() {
            if reused_ids.contains(&dt.id) {
                let mut remapped_fields = dt.fields.clone();
                for f in &mut remapped_fields {
                    remap_ftype(&mut f.ty, &id_map);
                }
                let ex = self.types.get_derived(dt.id);
                let matches_ex = ex.is_sequence == dt.is_sequence
                    && ex.bind_c == dt.bind_c
                    && ex.fields.len() == remapped_fields.len()
                    && ex.fields.iter().zip(remapped_fields.iter()).all(|(a, b)| {
                        a.name == b.name
                            && a.ty == b.ty
                            && a.is_allocatable == b.is_allocatable
                            && a.is_pointer == b.is_pointer
                    });
                if !matches_ex {
                    self.errors.push(FortranError::new(
                        Phase::Sema,
                        super::span::Span::DUMMY,
                        format!(
                            "imported derived type `{}` from module `{}` conflicts with previous definition",
                            dt.name, m.name
                        ),
                    ));
                }
                continue;
            }
            for f in &mut dt.fields {
                remap_ftype(&mut f.ty, &id_map);
                if let Some(def) = &mut f.default_init {
                    remap_const_val(def, &id_map);
                }
            }
            self.types.get_derived_mut(dt.id).fields = dt.fields.clone();
        }
        // Pass 3: detect cycles in O(V + E), topologically lay out types, and sync sizes/offsets.
        let dt_ids: Vec<DerivedId> = m.derived_types.values().map(|dt| dt.id).collect();
        let cyclic = self.types.value_cycle_nodes(&dt_ids);
        for dt in m.derived_types.values_mut() {
            if cyclic.contains(&dt.id) {
                self.errors.push(FortranError::new(
                    Phase::Sema,
                    super::span::Span::DUMMY,
                    format!(
                        "imported derived type `{}` contains a cyclic value component",
                        dt.name
                    ),
                ));
                continue;
            }
            if !reused_ids.contains(&dt.id) && self.types.get_derived(dt.id).size == 0 {
                self.types.layout_derived(dt.id);
            }
            let laid = self.types.get_derived(dt.id);
            dt.size = laid.size;
            dt.align = laid.align;
            dt.fields = laid.fields.clone();
            if dt.size > MAX_STATIC_OBJECT_BYTES {
                self.errors.push(FortranError::new(
                    Phase::Sema,
                    super::span::Span::DUMMY,
                    format!(
                        "imported derived type `{}` size ({} bytes) exceeds limit",
                        dt.name, dt.size
                    ),
                ));
            }
        }
        // Pass 4: validate imported field default initializers now that all derived sizes are known.
        for dt in m.derived_types.values_mut() {
            for (fidx, f) in dt.fields.iter_mut().enumerate() {
                let bad = if let Some(def) = &f.default_init {
                    let array_shape_bad = match (def, &f.ty.array) {
                        (ConstVal::Array { dims, .. }, Some(arr)) => {
                            dims.len() != arr.dims.len()
                                || dims.iter().zip(arr.dims.iter()).any(|(&(lo, hi), sd)| {
                                    sd.const_extent()
                                        .is_some_and(|e| const_eval::dim_extent(lo, hi) != e)
                                })
                        }
                        (ConstVal::Array { .. }, None) => true,
                        _ => false,
                    };
                    const_val_storage_bytes(def, &self.types) > MAX_STATIC_OBJECT_BYTES
                        || ((f.is_allocatable || f.is_pointer) && !matches!(def, ConstVal::Null))
                        || (!f.is_allocatable
                            && !f.is_pointer
                            && (!const_base_assignable(def.base_type(), f.ty.base, &self.types)
                                || array_shape_bad))
                } else {
                    false
                };
                if bad {
                    self.errors.push(FortranError::new(
                        Phase::Sema,
                        super::span::Span::DUMMY,
                        format!(
                            "invalid or oversized default initializer on imported component `{}.{}`",
                            dt.name, f.name
                        ),
                    ));
                    f.default_init = None;
                    if let Some(tf) = self.types.get_derived_mut(dt.id).fields.get_mut(fidx) {
                        tf.default_init = None;
                    }
                }
            }
        }
        for bt in m.implicit_rules.values_mut() {
            if let BaseType::Derived(id) = bt
                && let Some(&new_id) = id_map.get(id)
            {
                *id = new_id;
            }
        }
        for info in m.external_names.values_mut() {
            if let Some(BaseType::Derived(id)) = info.implicit_ret.as_mut()
                && let Some(&new_id) = id_map.get(id)
            {
                *id = new_id;
            }
        }
        let mut oversized_consts = Vec::new();
        for (cname, cv) in &mut m.constants {
            remap_const_val(cv, &id_map);
            if const_val_storage_bytes(cv, &self.types) > MAX_STATIC_OBJECT_BYTES {
                self.errors.push(FortranError::new(
                    Phase::Sema,
                    super::span::Span::DUMMY,
                    format!("imported PARAMETER `{cname}` size exceeds limit"),
                ));
                oversized_consts.push(cname.clone());
            }
        }
        for cname in oversized_consts {
            m.constants.remove(&cname);
        }
        for v in m.vars.values_mut() {
            remap_ftype(&mut v.ty, &id_map);
            let sz = self
                .types
                .storage_size_of(&v.ty, v.is_allocatable || v.is_pointer);
            if sz > MAX_STATIC_OBJECT_BYTES {
                self.errors.push(FortranError::new(
                    Phase::Sema,
                    super::span::Span::DUMMY,
                    format!("imported variable `{}` size exceeds limit", v.name),
                ));
            }
            let common_alias = v.common_alias.as_ref().map(|(blk_name, off)| {
                let cid = self.get_or_create_common(blk_name.as_deref());
                let end = off.saturating_add(sz.max(1));
                let cb = &mut self.commons[cid.0 as usize];
                if end > cb.size {
                    cb.size = end;
                }
                (cid, *off)
            });
            let gid = GlobalId(self.globals.len() as u32);
            self.globals.push(HirGlobal {
                id: gid,
                name: v.name.clone(),
                link_name: v.link_name.clone(),
                is_exported: false,
                is_external_only: true,
                ty: v.ty.clone(),
                is_allocatable: v.is_allocatable,
                is_pointer: v.is_pointer,
                init_bytes: None,
                common_alias,
            });
            v.global_id = Some(gid);
        }
        for p in m.procs.values_mut() {
            remap_proc_sig(p, &id_map);
        }
        for list in m.generics.values_mut() {
            for p in list {
                remap_proc_sig(p, &id_map);
            }
        }
        for list in m.operators.values_mut() {
            for p in list {
                remap_proc_sig(p, &id_map);
            }
        }
        for p in &mut m.assignments {
            remap_proc_sig(p, &id_map);
        }
        self.modules.insert(m.name.clone(), m);
    }

    fn register_builtin_modules(&mut self) {
        // ISO_FORTRAN_ENV
        let mut env = ModuleInterface {
            name: String::from("iso_fortran_env"),
            ..ModuleInterface::default()
        };
        let int_consts = [
            ("int8", 1i64),
            ("int16", 2),
            ("int32", 4),
            ("int64", 8),
            ("real32", 4),
            ("real64", 8),
            ("real128", 8),
            ("input_unit", 5),
            ("output_unit", 6),
            ("error_unit", 0),
            ("iostat_end", -1),
            ("iostat_eor", -2),
            ("character_storage_size", 8),
            ("numeric_storage_size", 32),
            ("file_storage_size", 8),
        ];
        for (k, v) in int_consts {
            env.constants.insert(String::from(k), ConstVal::Int(v, 4));
        }
        for pname in ["compiler_version", "compiler_options"] {
            env.intrinsic_names
                .insert(String::from(pname), String::from(pname));
        }
        self.modules.insert(env.name.clone(), env);

        // ISO_C_BINDING
        let mut cb = ModuleInterface {
            name: String::from("iso_c_binding"),
            ..ModuleInterface::default()
        };
        let c_kinds = [
            ("c_int", 4i64),
            ("c_short", 2),
            ("c_long", 8),
            ("c_long_long", 8),
            ("c_signed_char", 1),
            ("c_size_t", 8),
            ("c_int8_t", 1),
            ("c_int16_t", 2),
            ("c_int32_t", 4),
            ("c_int64_t", 8),
            ("c_int_least8_t", 1),
            ("c_int_least16_t", 2),
            ("c_int_least32_t", 4),
            ("c_int_least64_t", 8),
            ("c_int_fast8_t", 1),
            ("c_int_fast16_t", 2),
            ("c_int_fast32_t", 4),
            ("c_int_fast64_t", 8),
            ("c_intmax_t", 8),
            ("c_intptr_t", 8),
            ("c_ptrdiff_t", 8),
            ("c_float", 4),
            ("c_double", 8),
            ("c_long_double", 8),
            ("c_float_complex", 4),
            ("c_double_complex", 8),
            ("c_long_double_complex", 8),
            ("c_bool", 1),
            ("c_char", 1),
        ];
        for (k, v) in c_kinds {
            cb.constants.insert(String::from(k), ConstVal::Int(v, 4));
        }
        cb.constants.insert(
            String::from("c_null_char"),
            ConstVal::Char(alloc::vec![b'\0']),
        );
        cb.constants.insert(
            String::from("c_new_line"),
            ConstVal::Char(alloc::vec![b'\n']),
        );
        cb.constants.insert(
            String::from("c_carriage_return"),
            ConstVal::Char(alloc::vec![b'\r']),
        );
        cb.constants.insert(
            String::from("c_horizontal_tab"),
            ConstVal::Char(alloc::vec![b'\t']),
        );
        cb.constants
            .insert(String::from("c_null_ptr"), ConstVal::Null);
        cb.constants
            .insert(String::from("c_null_funptr"), ConstVal::Null);
        for pname in ["c_loc", "c_associated", "c_f_pointer"] {
            cb.intrinsic_names
                .insert(String::from(pname), String::from(pname));
        }
        self.modules.insert(cb.name.clone(), cb);

        // IEEE_ARITHMETIC (standard inquiry constants and procedures)
        let mut ieee = ModuleInterface {
            name: String::from("ieee_arithmetic"),
            ..ModuleInterface::default()
        };
        for (cname, cval) in [
            ("ieee_signaling_nan", 0i64),
            ("ieee_quiet_nan", 1),
            ("ieee_positive_inf", 2),
            ("ieee_negative_inf", 3),
            ("ieee_positive_zero", 4),
            ("ieee_negative_zero", 5),
            ("ieee_positive_normal", 6),
            ("ieee_negative_normal", 7),
            ("ieee_positive_denormal", 8),
            ("ieee_negative_denormal", 9),
            ("ieee_other_value", 10),
        ] {
            ieee.constants
                .insert(String::from(cname), ConstVal::Int(cval, 4));
        }
        for pname in [
            "ieee_is_nan",
            "ieee_is_finite",
            "ieee_value",
            "ieee_copy_sign",
            "ieee_support_datatype",
            "ieee_support_denormal",
            "ieee_support_divide",
            "ieee_support_inf",
            "ieee_support_io",
            "ieee_support_nan",
            "ieee_support_sqrt",
            "ieee_support_standard",
            "ieee_support_underflow_control",
        ] {
            ieee.intrinsic_names
                .insert(String::from(pname), String::from(pname));
        }
        self.modules.insert(ieee.name.clone(), ieee);

        // IEEE_EXCEPTIONS (standard flag constants)
        let mut ieee_exc = ModuleInterface {
            name: String::from("ieee_exceptions"),
            ..ModuleInterface::default()
        };
        for (name, val) in [
            ("ieee_invalid", 1i64),
            ("ieee_overflow", 2),
            ("ieee_divide_by_zero", 3),
            ("ieee_underflow", 4),
            ("ieee_inexact", 5),
            ("ieee_usual", 6),
            ("ieee_all", 7),
        ] {
            ieee_exc
                .constants
                .insert(String::from(name), ConstVal::Int(val, 4));
        }
        self.modules.insert(ieee_exc.name.clone(), ieee_exc);
    }

    pub fn get_or_create_common(&mut self, name: Option<&str>) -> CommonId {
        let key = name.map(String::from).unwrap_or_default();
        if let Some(&id) = self.common_map.get(&key) {
            return id;
        }
        let id = CommonId(self.commons.len() as u32);
        let link_name = match name {
            Some(n) => format!("{n}_"),
            None => String::from("__BLNK__"),
        };
        self.commons.push(HirCommonBlock {
            id,
            name: name.map(String::from),
            link_name,
            size: 0,
            align: 8,
            init_bytes: None,
        });
        self.common_map.insert(key, id);
        id
    }

    pub fn get_or_create_extern_proc(
        &mut self,
        link_name: &str,
        ret_type: FType,
        has_explicit_interface: bool,
        ret_is_pointer: bool,
        ret_is_allocatable: bool,
    ) -> ExternProcId {
        if let Some(&id) = self.extern_proc_map.get(link_name) {
            let ep = &mut self.extern_procs[id.0 as usize];
            if has_explicit_interface && !ep.has_explicit_interface {
                ep.has_explicit_interface = true;
                ep.ret_type = ret_type;
                ep.ret_is_pointer = ret_is_pointer;
                ep.ret_is_allocatable = ret_is_allocatable;
            }
            return id;
        }
        let id = ExternProcId(self.extern_procs.len() as u32);
        self.extern_procs.push(HirExternProc {
            id,
            link_name: String::from(link_name),
            ret_type,
            has_explicit_interface,
            ret_is_pointer,
            ret_is_allocatable,
        });
        self.extern_proc_map.insert(String::from(link_name), id);
        id
    }

    pub fn alloc_proc_id(&mut self, proc: HirProc) -> ProcId {
        let id = ProcId(self.procs.len() as u32);
        self.procs.push(proc);
        self.procs[id.0 as usize].id = id;
        id
    }

    /// Resolve an AST [`TypeSpec`] to a scalar [`BaseType`].
    pub fn resolve_type_spec(
        &self,
        ts: &TypeSpec,
        env: &ConstEnv<'_>,
        span: super::span::Span,
    ) -> Result<BaseType, FortranError> {
        resolve_type_spec_in_env(ts, env, false, span)
    }

    /// Resolve AST [`DimSpec`]s to static [`ArrayType`].
    pub fn resolve_dims(
        &self,
        dims: &[DimSpec],
        is_alloc_or_ptr: bool,
        env: &ConstEnv<'_>,
    ) -> Option<ArrayType> {
        if dims.is_empty() {
            return None;
        }
        if dims.iter().any(|d| matches!(d, DimSpec::AssumedRank)) {
            return Some(ArrayType {
                kind: ArrayKind::AssumedRank,
                dims: Vec::new(),
            });
        }
        if is_alloc_or_ptr {
            return Some(ArrayType {
                kind: ArrayKind::Deferred,
                dims: alloc::vec![StaticDim::Deferred { lower_const: None }; dims.len()],
            });
        }
        let mut sdims = Vec::with_capacity(dims.len());
        let mut has_assumed_size = false;
        let mut has_deferred = false;
        for d in dims {
            match d {
                DimSpec::Explicit { lower, upper } => {
                    let lo = match lower {
                        Some(le) => eval_const_expr(le, env).and_then(|v| v.as_i64()),
                        None => Some(1),
                    };
                    let hi = eval_const_expr(upper, env).and_then(|v| v.as_i64());
                    match (lo, hi) {
                        (Some(l), Some(h)) => sdims.push(StaticDim::Const { lower: l, upper: h }),
                        _ => sdims.push(StaticDim::Dynamic { lower_const: lo }),
                    }
                }
                DimSpec::AssumedSize { lower } => {
                    has_assumed_size = true;
                    let lo = match lower {
                        Some(le) => eval_const_expr(le, env).and_then(|v| v.as_i64()),
                        None => Some(1),
                    };
                    sdims.push(StaticDim::AssumedSize { lower_const: lo });
                }
                DimSpec::Deferred { lower } => {
                    has_deferred = true;
                    let lo = match lower {
                        Some(le) => eval_const_expr(le, env).and_then(|v| v.as_i64()),
                        None => Some(1),
                    };
                    sdims.push(StaticDim::Deferred { lower_const: lo });
                }
                DimSpec::AssumedRank => {}
            }
        }
        let kind = if has_deferred {
            ArrayKind::AssumedShape
        } else if has_assumed_size {
            ArrayKind::AssumedSize
        } else {
            ArrayKind::Explicit
        };
        Some(ArrayType { kind, dims: sdims })
    }

    /// Re-resolve standalone attribute dimensions (`DIMENSION`/`COMMON`/`TARGET`) for an
    /// entity whose existing type had no array dims or explicit non-constant (`Dynamic`) dims.
    pub fn try_refine_attr_type(
        &self,
        cur_ty: &FType,
        ds: &[DimSpec],
        is_alloc_or_ptr: bool,
        env: &ConstEnv<'_>,
    ) -> Option<FType> {
        if ds.is_empty()
            || !cur_ty
                .array
                .as_ref()
                .is_none_or(|a| !a.uses_descriptor() && a.const_len().is_none())
        {
            return None;
        }
        let new_arr = self.resolve_dims(ds, is_alloc_or_ptr, env)?;
        if new_arr.const_len().is_some() || cur_ty.array.is_none() {
            Some(FType {
                base: cur_ty.base,
                array: Some(new_arr),
            })
        } else {
            None
        }
    }
}

fn remap_ftype(ty: &mut FType, id_map: &BTreeMap<DerivedId, DerivedId>) {
    if let BaseType::Derived(id) = &mut ty.base
        && let Some(&new_id) = id_map.get(id)
    {
        *id = new_id;
    }
}

fn remap_const_val(cv: &mut ConstVal, id_map: &BTreeMap<DerivedId, DerivedId>) {
    match cv {
        ConstVal::Struct { id, fields } => {
            if let Some(&new_id) = id_map.get(id) {
                *id = new_id;
            }
            for f in fields {
                remap_const_val(f, id_map);
            }
        }
        ConstVal::Array {
            elem_base, elems, ..
        } => {
            if let BaseType::Derived(id) = elem_base
                && let Some(&new_id) = id_map.get(id)
            {
                *id = new_id;
            }
            for e in elems {
                remap_const_val(e, id_map);
            }
        }
        _ => {}
    }
}

pub(crate) fn const_array_byte_offset(
    ty: &FType,
    args: &[CallArg],
    env: &ConstEnv<'_>,
    types: &TypeTable,
) -> Option<i64> {
    let arr = ty.array.as_ref()?;
    if args.len() != arr.dims.len() {
        return None;
    }
    let esz = i64::try_from(types.base_size_of(ty.base)).ok()?;
    let mut flat = 0i64;
    let mut stride = 1i64;
    for (arg, sdim) in args.iter().zip(arr.dims.iter()) {
        let CallArg::Value {
            keyword: None,
            expr: ie,
        } = arg
        else {
            return None;
        };
        let idx = eval_const_expr(ie, env)?.as_i64()?;
        let StaticDim::Const { lower, upper } = *sdim else {
            return None;
        };
        if idx < lower || idx > upper {
            return None;
        }
        let ext = upper.checked_sub(lower)?.checked_add(1)?;
        let rel = idx.checked_sub(lower)?;
        flat = flat.checked_add(rel.checked_mul(stride)?)?;
        stride = stride.checked_mul(ext)?;
    }
    flat.checked_mul(esz)
}

fn const_char_substring_range(
    ty: &FType,
    args: &[CallArg],
    env: &ConstEnv<'_>,
) -> Option<(usize, usize)> {
    if ty.array.is_some() || args.len() != 1 {
        return None;
    }
    let BaseType::Character(CharLen::Const(total_len)) = ty.base else {
        return None;
    };
    let CallArg::Triplet {
        start,
        end,
        stride: None,
    } = &args[0]
    else {
        return None;
    };
    let lo = match start {
        Some(e) => eval_const_expr(e, env)?.as_i64()?,
        None => 1,
    };
    let hi = match end {
        Some(e) => eval_const_expr(e, env)?.as_i64()?,
        None => total_len as i64,
    };
    if hi < lo {
        return Some((0, 0));
    }
    if lo < 1 || hi > total_len as i64 {
        return None;
    }
    let start_off = (lo - 1) as usize;
    let end_off = hi as usize;
    Some((start_off, end_off - start_off))
}

pub(crate) fn solve_equiv_components<K: Ord + Clone>(
    groups: &[Vec<(K, i64)>],
) -> (Vec<Vec<(K, i64)>>, bool) {
    let mut adj: BTreeMap<K, Vec<(K, i64)>> = BTreeMap::new();
    for grp in groups {
        if grp.len() < 2 {
            continue;
        }
        let (ref a, off_a) = grp[0];
        for (b, off_b) in &grp[1..] {
            let delta = off_a.saturating_sub(*off_b);
            adj.entry(a.clone()).or_default().push((b.clone(), delta));
            adj.entry(b.clone())
                .or_default()
                .push((a.clone(), delta.saturating_neg()));
        }
    }
    let mut offsets: BTreeMap<K, i64> = BTreeMap::new();
    let mut has_conflict = false;
    let mut comps = Vec::new();
    let all_nodes: Vec<K> = adj.keys().cloned().collect();
    for start in all_nodes {
        if offsets.contains_key(&start) {
            continue;
        }
        let mut comp: Vec<(K, i64)> = Vec::new();
        offsets.insert(start.clone(), 0);
        let mut stack = alloc::vec![(start, 0i64)];
        while let Some((u, rel)) = stack.pop() {
            comp.push((u.clone(), rel));
            if let Some(nbrs) = adj.get(&u) {
                for (v, d) in nbrs {
                    let expected = rel.saturating_add(*d);
                    if let Some(&prev) = offsets.get(v) {
                        if prev != expected {
                            has_conflict = true;
                        }
                    } else {
                        offsets.insert(v.clone(), expected);
                        stack.push((v.clone(), expected));
                    }
                }
            }
        }
        comps.push(comp);
    }
    (comps, has_conflict)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeclRole {
    ModuleVar,
    DerivedField,
    LocalVar,
    DummyParam,
    FuncResult,
    Parameter,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn validate_decl_storage_type(
    name: &str,
    ty: &FType,
    raw_dims: &[DimSpec],
    is_alloc: bool,
    is_ptr: bool,
    is_value: bool,
    role: DeclRole,
    span: super::span::Span,
    errors: &mut Vec<FortranError>,
) {
    if ty.rank() > 15 {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!(
                "array `{name}` rank ({}) exceeds maximum rank 15",
                ty.rank()
            ),
        ));
    }
    if is_alloc && is_ptr {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("`{name}` cannot have both ALLOCATABLE and POINTER attributes"),
        ));
    }
    if ty.base == BaseType::Procedure && (!raw_dims.is_empty() || ty.is_array() || is_alloc) {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("PROCEDURE `{name}` cannot be an array or ALLOCATABLE"),
        ));
    }
    if is_value {
        if is_alloc || is_ptr {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("VALUE dummy `{name}` cannot be ALLOCATABLE or POINTER"),
            ));
        }
        if ty.base == BaseType::Procedure {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("VALUE dummy `{name}` cannot be a PROCEDURE"),
            ));
        }
        if ty.is_assumed_size() || ty.is_assumed_rank() {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("VALUE dummy `{name}` cannot be an assumed-size or assumed-rank array"),
            ));
        }
    }
    if ty.is_assumed_rank() && raw_dims.len() != 1 {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("assumed-rank specification `..` on `{name}` cannot be combined with other dimensions"),
        ));
    }
    if is_alloc || is_ptr {
        if role == DeclRole::Parameter {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("PARAMETER `{name}` cannot be ALLOCATABLE or POINTER"),
            ));
        }
        if !raw_dims.is_empty()
            && !(ty.is_assumed_rank() && role == DeclRole::DummyParam)
            && raw_dims
                .iter()
                .any(|d| !matches!(d, DimSpec::Deferred { lower: None }))
        {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("ALLOCATABLE or POINTER array `{name}` must have deferred shape `(:)`"),
            ));
        }
        if matches!(ty.base, BaseType::Character(CharLen::Assumed)) && role != DeclRole::DummyParam
        {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("assumed-length CHARACTER(LEN=*) is not allowed for `{name}`"),
            ));
        }
        if matches!(ty.base, BaseType::Character(CharLen::Dynamic))
            && matches!(role, DeclRole::ModuleVar | DeclRole::DerivedField)
        {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("CHARACTER length for `{name}` must be constant or deferred"),
            ));
        }
        return;
    }
    if matches!(ty.base, BaseType::Character(CharLen::Deferred)) {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("CHARACTER(LEN=:) entity `{name}` must be ALLOCATABLE or POINTER"),
        ));
    }
    if matches!(ty.base, BaseType::Character(CharLen::Assumed))
        && !matches!(
            role,
            DeclRole::DummyParam | DeclRole::Parameter | DeclRole::FuncResult
        )
    {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("assumed-length CHARACTER(LEN=*) is not allowed for `{name}`"),
        ));
    }
    if role == DeclRole::Parameter && matches!(ty.base, BaseType::Character(CharLen::Dynamic)) {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("PARAMETER `{name}` CHARACTER length must be constant or assumed"),
        ));
    }
    if matches!(role, DeclRole::ModuleVar | DeclRole::DerivedField) {
        if matches!(ty.base, BaseType::Character(CharLen::Dynamic)) {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("CHARACTER length for `{name}` must be constant"),
            ));
        }
        if let Some(ref arr) = ty.array
            && (arr.kind != ArrayKind::Explicit
                || !arr
                    .dims
                    .iter()
                    .all(|d| matches!(d, StaticDim::Const { .. })))
        {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("array `{name}` must have explicit constant bounds"),
            ));
        }
    } else if !matches!(role, DeclRole::DummyParam | DeclRole::Parameter)
        && let Some(ref arr) = ty.array
        && matches!(
            arr.kind,
            ArrayKind::AssumedShape | ArrayKind::AssumedSize | ArrayKind::AssumedRank
        )
    {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("assumed-shape, assumed-size, or assumed-rank array `{name}` must be a dummy argument"),
        ));
    } else if role != DeclRole::Parameter
        && let Some(ref arr) = ty.array
    {
        if arr.kind == ArrayKind::AssumedShape
            && !arr
                .dims
                .iter()
                .all(|d| matches!(d, StaticDim::Deferred { .. }))
        {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("assumed-shape array `{name}` cannot mix explicit and deferred dimensions"),
            ));
        } else if arr.kind == ArrayKind::AssumedSize
            && !(matches!(arr.dims.last(), Some(StaticDim::AssumedSize { .. }))
                && arr.dims[..arr.dims.len() - 1]
                    .iter()
                    .all(|d| matches!(d, StaticDim::Const { .. } | StaticDim::Dynamic { .. })))
        {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("assumed-size array `{name}` may only use `*` in its last dimension"),
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn validate_storage_assoc_var(
    what: &str,
    name: &str,
    ty: &FType,
    is_alloc: bool,
    is_ptr: bool,
    allow_ptr: bool,
    span: super::span::Span,
    errors: &mut Vec<FortranError>,
) -> bool {
    if is_alloc {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("ALLOCATABLE variable `{name}` cannot appear in {what}"),
        ));
        return false;
    }
    if is_ptr {
        if !allow_ptr {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("POINTER variable `{name}` cannot appear in {what}"),
            ));
            return false;
        }
        return true;
    }
    if ty.base == BaseType::Procedure {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("PROCEDURE `{name}` cannot appear in {what}"),
        ));
        return false;
    }
    if matches!(ty.base, BaseType::Character(cl) if !matches!(cl, CharLen::Const(_))) {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("variable `{name}` with non-constant CHARACTER length cannot appear in {what}"),
        ));
        return false;
    }
    if let Some(ref arr) = ty.array
        && (arr.kind != ArrayKind::Explicit
            || !arr
                .dims
                .iter()
                .all(|d| matches!(d, StaticDim::Const { .. })))
    {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("variable `{name}` with non-constant array bounds cannot appear in {what}"),
        ));
        return false;
    }
    true
}

pub(crate) fn operator_sig_valid(op: &str, sig: &ModuleProcSig) -> bool {
    if sig.kind != SubprogramKind::Function
        || matches!(sig.ret_type.base, BaseType::Character(CharLen::Assumed))
        || sig.params.iter().any(|p| {
            p.is_alt_return
                || p.is_optional
                || p.ty.base == BaseType::Procedure
                || !(p.intent == Some(IntentKind::In) || (p.is_value && p.intent.is_none()))
        })
    {
        return false;
    }
    let n = sig.params.len();
    match op {
        ".not." => n == 1,
        "*" | "/" | "**" | "//" | "==" | "/=" | "<" | "<=" | ">" | ">=" | ".and." | ".or."
        | ".eqv." | ".neqv." => n == 2,
        _ => n == 1 || n == 2,
    }
}

pub(crate) fn assignment_sig_valid(sig: &ModuleProcSig) -> bool {
    sig.kind == SubprogramKind::Subroutine
        && sig.params.len() == 2
        && !sig
            .params
            .iter()
            .any(|p| p.is_alt_return || p.ty.base == BaseType::Procedure)
        && matches!(
            sig.params[0].intent,
            Some(IntentKind::Out | IntentKind::InOut)
        )
        && !sig.params[0].is_value
        && (sig.params[1].intent == Some(IntentKind::In)
            || (sig.params[1].is_value && sig.params[1].intent.is_none()))
}

fn remap_proc_sig(sig: &mut ModuleProcSig, id_map: &BTreeMap<DerivedId, DerivedId>) {
    sig.proc_id = None;
    remap_ftype(&mut sig.ret_type, id_map);
    for p in &mut sig.params {
        remap_ftype(&mut p.ty, id_map);
    }
}

/// Validate and normalize a `BIND(C, NAME="...")` binding label per ISO Fortran 2003 15.5.2.
/// Leading and trailing ASCII blanks are stripped; an all-blank `NAME=""` clears the C binding
/// label (keeping `bind_c` active while falling back to default Fortran mangling).
pub(crate) fn validate_bind_c_name(
    bind_c: &Option<Option<String>>,
    span: super::span::Span,
    errors: &mut Vec<FortranError>,
) -> Option<Option<String>> {
    match bind_c {
        None => None,
        Some(None) => Some(None),
        Some(Some(raw)) => {
            let trimmed = raw.trim_matches(' ');
            if trimmed.is_empty() {
                Some(Some(String::new()))
            } else {
                let valid = trimmed.bytes().enumerate().all(|(i, b)| {
                    b.is_ascii_alphabetic() || b == b'_' || (i > 0 && b.is_ascii_digit())
                });
                if !valid {
                    errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("invalid BIND(C) binding label `{raw}`"),
                    ));
                    Some(Some(String::new()))
                } else {
                    Some(Some(String::from(trimmed)))
                }
            }
        }
    }
}

/// External symbol name for an external Fortran procedure (`foo_` or `BIND(C)` name).
pub(crate) fn external_link_name(name: &str, bind_c: &Option<Option<String>>) -> String {
    match bind_c {
        Some(Some(explicit)) => {
            let trimmed = explicit.trim_matches(' ');
            if trimmed.is_empty() {
                format!("{name}_")
            } else {
                String::from(trimmed)
            }
        }
        Some(None) => String::from(name),
        None => format!("{name}_"),
    }
}

/// Module procedure / variable symbol name matching gfortran (`__<mod>_MOD_<name>`).
pub(crate) fn module_link_name(
    mod_name: &str,
    item_name: &str,
    bind_c: &Option<Option<String>>,
) -> String {
    match bind_c {
        Some(Some(explicit)) => {
            let trimmed = explicit.trim_matches(' ');
            if trimmed.is_empty() {
                format!("__{mod_name}_MOD_{item_name}")
            } else {
                String::from(trimmed)
            }
        }
        Some(None) => String::from(item_name),
        None => format!("__{mod_name}_MOD_{item_name}"),
    }
}

fn visit_decls_uses(decls: &[DeclStmt], f: &mut impl FnMut(&str)) {
    for d in decls {
        if let DeclStmt::Interface(ib) = d {
            for b in &ib.bodies {
                visit_subprogram_uses(b, f);
            }
        }
    }
}

fn visit_stmts_uses(stmts: &[Stmt], f: &mut impl FnMut(&str)) {
    for st in stmts {
        match &st.kind {
            StmtKind::Block { decls, body, .. } => {
                visit_decls_uses(decls, f);
                visit_stmts_uses(body, f);
            }
            StmtKind::If {
                then_body,
                else_ifs,
                else_body,
                ..
            } => {
                visit_stmts_uses(then_body, f);
                for (_, b) in else_ifs {
                    visit_stmts_uses(b, f);
                }
                visit_stmts_uses(else_body, f);
            }
            StmtKind::SelectCase { cases, .. } => {
                for c in cases {
                    visit_stmts_uses(&c.body, f);
                }
            }
            StmtKind::Do { body, .. } | StmtKind::Forall { body, .. } => {
                visit_stmts_uses(body, f);
            }
            StmtKind::Where {
                then_body,
                else_wheres,
                ..
            } => {
                visit_stmts_uses(then_body, f);
                for (_, b) in else_wheres {
                    visit_stmts_uses(b, f);
                }
            }
            _ => {}
        }
    }
}

fn visit_subprogram_uses(sub: &Subprogram, f: &mut impl FnMut(&str)) {
    for u in &sub.uses {
        f(&u.module_name);
    }
    visit_decls_uses(&sub.decls, f);
    visit_stmts_uses(&sub.body, f);
    for c in &sub.contains {
        visit_subprogram_uses(c, f);
    }
}

fn visit_module_uses(m: &ModuleUnit, f: &mut impl FnMut(&str)) {
    if let Some(ref p) = m.parent_module {
        f(p);
    }
    for u in &m.uses {
        f(&u.module_name);
    }
    visit_decls_uses(&m.decls, f);
    for c in &m.contains {
        visit_subprogram_uses(c, f);
    }
}

/// Collect all module names referenced by `USE` statements in a [`SourceFile`].
pub fn collect_unit_uses(file: &SourceFile) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut record = |name: &str| {
        if seen.insert(String::from(name)) {
            out.push(String::from(name));
        }
    };
    for unit in &file.units {
        match unit {
            ProgramUnit::MainProgram(p) => {
                for u in &p.uses {
                    record(&u.module_name);
                }
                visit_decls_uses(&p.decls, &mut record);
                visit_stmts_uses(&p.body, &mut record);
                for c in &p.contains {
                    visit_subprogram_uses(c, &mut record);
                }
            }
            ProgramUnit::Module(m) => visit_module_uses(m, &mut record),
            ProgramUnit::Subprogram(s) => visit_subprogram_uses(s, &mut record),
            ProgramUnit::BlockData(b) => {
                for u in &b.uses {
                    record(&u.module_name);
                }
                visit_decls_uses(&b.decls, &mut record);
            }
        }
    }
    out
}

/// Collect all `MODULE` names defined in a [`SourceFile`].
pub fn collect_defined_modules(file: &SourceFile) -> Vec<String> {
    let mut out = Vec::new();
    for u in &file.units {
        if let ProgramUnit::Module(m) = u
            && m.parent_module.is_none()
        {
            out.push(m.name.clone());
        }
    }
    out
}

/// Check whether a module name is a built-in intrinsic module.
pub fn is_intrinsic_module(name: &str) -> bool {
    matches!(
        name,
        "iso_fortran_env" | "iso_c_binding" | "ieee_arithmetic" | "ieee_exceptions"
    )
}

/// Analyze one or more parsed Fortran source units into a typed [`HirProgram`]
/// and the list of [`ModuleInterface`]s defined by non-external units.
pub fn analyze_units(
    units: &[SourceUnit],
    opts: SemaOptions,
) -> Result<(HirProgram, Vec<ModuleInterface>), Vec<FortranError>> {
    let mut ctx = SemaCtx::new(opts);

    // Collect references to all modules, external subprograms, block data, and main programs.
    let mut mod_list: Vec<(usize, bool, &ModuleUnit)> = Vec::new();
    let mut ext_subs: Vec<(usize, bool, &Subprogram)> = Vec::new();
    let mut block_datas: Vec<(usize, bool, &BlockDataUnit)> = Vec::new();
    let mut mains: Vec<(usize, bool, &MainProgram)> = Vec::new();

    for (u_idx, su) in units.iter().enumerate() {
        for pu in &su.file.units {
            match pu {
                ProgramUnit::Module(m) => mod_list.push((u_idx, su.external_only, m)),
                ProgramUnit::Subprogram(s) => ext_subs.push((u_idx, su.external_only, s)),
                ProgramUnit::BlockData(b) => block_datas.push((u_idx, su.external_only, b)),
                ProgramUnit::MainProgram(p) => mains.push((u_idx, su.external_only, p)),
            }
        }
    }

    // Topologically order modules by `USE` dependencies.
    let ordered_mods = topo_sort_modules(&mod_list);

    fn tag_errors(errors: &mut [FortranError], start: usize, file: &str) {
        for err in &mut errors[start..] {
            if err.file.is_none() {
                err.file = Some(String::from(file));
            }
        }
    }

    // Pass 1: Process each MODULE specification part and register module procedure signatures.
    let mut mod_proc_jobs: Vec<(usize, bool, String, &Subprogram, ProcId)> = Vec::new();
    for idx in ordered_mods {
        let (u_idx, ext_only, m) = mod_list[idx];
        let err_start = ctx.errors.len();
        analyze_module_spec(&mut ctx, u_idx, ext_only, m, &mut mod_proc_jobs);
        tag_errors(&mut ctx.errors, err_start, &units[u_idx].file_name);
    }

    // Pass 2: Pre-register all external SUBROUTINE / FUNCTION signatures.
    let mut ext_proc_jobs: Vec<(usize, bool, &Subprogram, ProcId)> = Vec::new();
    for &(u_idx, ext_only, sub) in &ext_subs {
        let err_start = ctx.errors.len();
        if sub.is_module_proc || sub.is_separate_module_proc {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                sub.span,
                format!(
                    "MODULE subprogram `{}` is only allowed inside a MODULE or SUBMODULE",
                    sub.name
                ),
            ));
            tag_errors(&mut ctx.errors, err_start, &units[u_idx].file_name);
            continue;
        }
        let norm_bind_c = validate_bind_c_name(&sub.bind_c, sub.span, &mut ctx.errors);
        let link = external_link_name(&sub.name, &norm_bind_c);
        let sig = body::compute_subprogram_sig(&mut ctx, sub, None, &link);
        tag_errors(&mut ctx.errors, err_start, &units[u_idx].file_name);
        let mut stub = HirProc::new_stub(
            sub.name.clone(),
            link.clone(),
            sub.kind,
            sig.ret_type.clone(),
            !ext_only,
            ext_only,
            sub.span,
        );
        stub.end_label = sub.end_label;
        stub.source_file = u_idx as u32;
        let pid = ctx.alloc_proc_id(stub);
        let mut reg_sig = sig;
        reg_sig.proc_id = Some(pid);
        reg_sig.is_same_file_implicit = !reg_sig.is_elemental
            && !reg_sig.bind_c
            && !reg_sig.ret_is_pointer
            && !reg_sig.ret_is_allocatable
            && !reg_sig.ret_type.uses_descriptor()
            && reg_sig.params.iter().all(|p| {
                !p.is_optional
                    && !p.is_value
                    && !p.is_allocatable
                    && !p.is_pointer
                    && !p.ty.uses_descriptor()
                    && p.intent.is_none()
            });
        ctx.defined_ext_procs.insert(sub.name.clone(), reg_sig);
        if !ext_only {
            ext_proc_jobs.push((u_idx, ext_only, sub, pid));
        }
    }

    // Pass 3: Analyze BLOCK DATA units (initializes COMMON blocks).
    for &(u_idx, ext_only, bd) in &block_datas {
        if !ext_only {
            let err_start = ctx.errors.len();
            analyze_block_data(&mut ctx, bd);
            tag_errors(&mut ctx.errors, err_start, &units[u_idx].file_name);
        }
    }

    // Pass 4: Analyze bodies of module procedures, external procedures, and PROGRAM.
    for (u_idx, ext_only, mod_name, sub, pid) in mod_proc_jobs {
        if !ext_only {
            let err_start = ctx.errors.len();
            ProcAnalyzer::analyze_subprogram(&mut ctx, sub, Some(&mod_name), None, pid);
            tag_errors(&mut ctx.errors, err_start, &units[u_idx].file_name);
        }
    }

    for (u_idx, _ext_only, sub, pid) in ext_proc_jobs {
        let err_start = ctx.errors.len();
        ProcAnalyzer::analyze_subprogram(&mut ctx, sub, None, None, pid);
        tag_errors(&mut ctx.errors, err_start, &units[u_idx].file_name);
    }

    for &(u_idx, ext_only, main_prog) in &mains {
        if ext_only {
            continue;
        }
        let pname = main_prog
            .name
            .clone()
            .unwrap_or_else(|| String::from("__fortran_main"));
        let mut stub = HirProc::new_stub(
            pname,
            String::from("__fortran_main"),
            SubprogramKind::Subroutine,
            FType::scalar(BaseType::Void),
            false,
            false,
            main_prog.span,
        );
        stub.end_label = main_prog.end_label;
        stub.source_file = u_idx as u32;
        let pid = ctx.alloc_proc_id(stub);
        ctx.main_proc = Some(pid);
        let err_start = ctx.errors.len();
        ProcAnalyzer::analyze_main_program(&mut ctx, main_prog, pid);
        tag_errors(&mut ctx.errors, err_start, &units[u_idx].file_name);
    }

    // Validate static/stack object and COMMON block sizes before IR lowering.
    for cb in &ctx.commons {
        if cb.size > MAX_STATIC_OBJECT_BYTES {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                super::span::Span::DUMMY,
                format!(
                    "COMMON/EQUIVALENCE storage `{}` size ({} bytes) exceeds limit",
                    cb.link_name, cb.size
                ),
            ));
        }
    }
    for g in &ctx.globals {
        if !g.is_external_only {
            let sz = ctx
                .types
                .storage_size_of(&g.ty, g.is_allocatable || g.is_pointer);
            if sz > MAX_STATIC_OBJECT_BYTES {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    super::span::Span::DUMMY,
                    format!("variable `{}` size ({sz} bytes) exceeds limit", g.name),
                ));
            }
        }
    }
    for p in &ctx.procs {
        if p.is_external_only {
            continue;
        }
        for eg in &p.equiv_groups {
            if eg.size > MAX_STATIC_OBJECT_BYTES {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    p.span,
                    format!(
                        "EQUIVALENCE storage in `{}` ({} bytes) exceeds limit",
                        p.name, eg.size
                    ),
                ));
            }
        }
        for loc in &p.locals {
            if matches!(loc.storage, LocalStorage::Stack) {
                let sz = ctx
                    .types
                    .storage_size_of(&loc.ty, loc.is_allocatable || loc.is_pointer);
                if sz > MAX_STATIC_OBJECT_BYTES {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        p.span,
                        format!(
                            "local variable `{}` in `{}` ({sz} bytes) exceeds limit",
                            loc.name, p.name
                        ),
                    ));
                }
            }
        }
    }

    if !ctx.errors.is_empty() {
        return Err(ctx.errors);
    }

    let emitted: Vec<ModuleInterface> = ctx
        .emitted_modules
        .iter()
        .filter_map(|name| ctx.modules.get(name).cloned())
        .collect();

    let prog = HirProgram {
        types: ctx.types,
        commons: ctx.commons,
        globals: ctx.globals,
        procs: ctx.procs,
        extern_procs: ctx.extern_procs,
        main_proc: ctx.main_proc,
    };
    Ok((prog, emitted))
}

fn module_scope_key(m: &ModuleUnit) -> String {
    match &m.parent_module {
        Some(parent) => format!("{parent}:{}", m.name),
        None => m.name.clone(),
    }
}

fn topo_sort_modules(mods: &[(usize, bool, &ModuleUnit)]) -> Vec<usize> {
    let mut name_to_idx: BTreeMap<String, usize> = BTreeMap::new();
    for (i, (_, _, m)) in mods.iter().enumerate() {
        name_to_idx.insert(module_scope_key(m), i);
    }

    let mut visited = alloc::vec![0u8; mods.len()];
    let mut order = Vec::with_capacity(mods.len());

    fn dfs(
        i: usize,
        mods: &[(usize, bool, &ModuleUnit)],
        name_to_idx: &BTreeMap<String, usize>,
        visited: &mut [u8],
        order: &mut Vec<usize>,
    ) {
        if visited[i] != 0 {
            return;
        }
        visited[i] = 1;
        visit_module_uses(mods[i].2, &mut |dep_name| {
            if let Some(&dep) = name_to_idx.get(dep_name) {
                dfs(dep, mods, name_to_idx, visited, order);
            }
        });
        visited[i] = 2;
        order.push(i);
    }

    for i in 0..mods.len() {
        dfs(i, mods, &name_to_idx, &mut visited, &mut order);
    }
    order
}

/// Analyze a `MODULE`'s specification part and populate its [`ModuleInterface`].
fn analyze_module_spec<'a>(
    ctx: &mut SemaCtx,
    u_idx: usize,
    ext_only: bool,
    m: &'a ModuleUnit,
    jobs: &mut Vec<(usize, bool, String, &'a Subprogram, ProcId)>,
) {
    let scope_key = module_scope_key(m);
    let link_mod = m.parent_module.as_deref().unwrap_or(&m.name);
    let is_submodule = m.parent_module.is_some();
    let sub_link_mod = if let Some(ref p) = m.parent_module {
        format!("{p}__{}", m.name)
    } else {
        m.name.clone()
    };
    let mut iface = ModuleInterface {
        name: m.name.clone(),
        implicit_rules: if ctx.opts.implicit_none {
            BTreeMap::new()
        } else {
            body::default_implicit_table(ctx.opts.default_int_kind, ctx.opts.default_real_kind)
        },
        ..ModuleInterface::default()
    };

    // Import symbols from `USE` statements into module scope (also re-exported unless PRIVATE).
    let mut derived_map: BTreeMap<String, DerivedId> = BTreeMap::new();
    let mut var_types: BTreeMap<String, FType> = BTreeMap::new();
    // F2008 SUBMODULE inherits all entities (including private ones) from its ancestor module.
    if let Some(ref parent_name) = m.parent_module {
        if let Some(parent_iface) = ctx.modules.get(parent_name).cloned() {
            iface.implicit_rules = parent_iface.implicit_rules;
            for (k, v) in parent_iface.constants {
                iface.constants.insert(k, v);
            }
            for (k, dt) in parent_iface.derived_types {
                derived_map.insert(k.clone(), dt.id);
                iface.derived_types.insert(k, dt);
            }
            for (k, v) in parent_iface.vars {
                var_types.insert(k.clone(), v.ty.clone());
                iface.vars.insert(k, v);
            }
            for (k, p) in parent_iface.procs {
                iface.procs.insert(k, p);
            }
            for (k, g) in parent_iface.generics {
                iface.generics.entry(k).or_default().extend(g);
            }
            for (k, o) in parent_iface.operators {
                iface.operators.entry(k).or_default().extend(o);
            }
            iface.assignments.extend(parent_iface.assignments);
            iface.external_names.extend(parent_iface.external_names);
            iface.intrinsic_names.extend(parent_iface.intrinsic_names);
        } else {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                m.span,
                format!(
                    "cannot find parent module `{parent_name}` for SUBMODULE `{}`",
                    m.name
                ),
            ));
        }
    }
    let mut local_vars: BTreeSet<String> = BTreeSet::new();
    let mut local_consts: BTreeSet<String> = BTreeSet::new();
    let mut local_procs: BTreeSet<String> = BTreeSet::new();
    let mut use_imported_names: BTreeSet<String> = BTreeSet::new();
    for u in &m.uses {
        import_use_into_module(
            ctx,
            u,
            &mut iface,
            &mut derived_map,
            &mut var_types,
            &mut use_imported_names,
        );
    }

    // Track explicit PUBLIC / PRIVATE visibility rules and F77 PARAMETER names.
    let mut default_private = false;
    let mut explicit_public: BTreeSet<String> = BTreeSet::new();
    let mut explicit_private: BTreeSet<String> = BTreeSet::new();
    let mut f77_param_names: BTreeSet<String> = BTreeSet::new();
    let mut module_ext_names: BTreeSet<String> = BTreeSet::new();
    let mut module_intr_names: BTreeSet<String> = BTreeSet::new();
    let mut module_const_non_intr: BTreeSet<String> = BTreeSet::new();
    let mut module_non_var_names: BTreeSet<String> = BTreeSet::new();
    for sub in &m.contains {
        module_const_non_intr.insert(sub.name.clone());
    }
    for d in &m.decls {
        match d {
            DeclStmt::ImplicitNone { .. } => {
                iface.implicit_rules.clear();
            }
            DeclStmt::Parameter { items, .. } => {
                for (n, _) in items {
                    f77_param_names.insert(n.clone());
                }
            }
            DeclStmt::External { names, .. } => {
                for n in names {
                    module_ext_names.insert(n.clone());
                    module_const_non_intr.insert(n.clone());
                }
            }
            DeclStmt::Intrinsic { names, .. } => {
                for n in names {
                    module_intr_names.insert(n.clone());
                }
            }
            DeclStmt::Procedure { entities, .. } => {
                for ent in entities {
                    module_const_non_intr.insert(ent.name.clone());
                }
            }
            DeclStmt::Interface(ib) => {
                if !ib.is_abstract
                    && let Some(GenericSpec::Name(gname)) = &ib.spec
                {
                    module_non_var_names.insert(gname.clone());
                }
                for b in &ib.bodies {
                    module_const_non_intr.insert(b.name.clone());
                }
            }
            DeclStmt::TypeDecl {
                attrs, entities, ..
            } => {
                let has_ext = attrs.iter().any(|a| matches!(a, AttrSpec::External));
                let has_intr = attrs.iter().any(|a| matches!(a, AttrSpec::Intrinsic));
                if has_ext || has_intr {
                    for ent in entities {
                        if has_ext {
                            module_ext_names.insert(ent.name.clone());
                            module_const_non_intr.insert(ent.name.clone());
                        }
                        if has_intr {
                            module_intr_names.insert(ent.name.clone());
                        }
                    }
                }
            }
            DeclStmt::Access {
                is_public, items, ..
            } => {
                if items.is_empty() {
                    default_private = !*is_public;
                } else {
                    for item in items {
                        let key = match item {
                            GenericSpec::Name(n) => n.clone(),
                            GenericSpec::Operator(op) => op_access_key(op),
                            GenericSpec::Assignment => String::from(ASSIGN_ACCESS_KEY),
                        };
                        if *is_public {
                            explicit_public.insert(key);
                        } else {
                            explicit_private.insert(key);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // First register all derived TYPE names so self/mutual pointer references work.
    let mut local_type_names: BTreeSet<String> = BTreeSet::new();
    for d in &m.decls {
        if let DeclStmt::TypeDef(td) = d {
            local_type_names.insert(td.name.clone());
            match td.is_public {
                Some(true) => {
                    explicit_public.insert(td.name.clone());
                }
                Some(false) => {
                    explicit_private.insert(td.name.clone());
                }
                None => {}
            }
            let id = if !is_submodule {
                ctx.types
                    .derived
                    .iter()
                    .find(|ex| {
                        ex.module.as_deref() == Some(scope_key.as_str()) && ex.name == td.name
                    })
                    .map(|ex| ex.id)
            } else {
                None
            }
            .unwrap_or_else(|| {
                ctx.types.alloc_derived(
                    td.name.clone(),
                    Some(scope_key.clone()),
                    td.is_sequence,
                    td.bind_c,
                )
            });
            shadow_iface_entity_with(
                &mut iface,
                &mut derived_map,
                &mut var_types,
                &td.name,
                decls_have_generic_name(&m.decls, &td.name),
            );
            derived_map.insert(td.name.clone(), id);
        }
    }

    // Collect attribute declarations (`DIMENSION`, `ALLOCATABLE`, `POINTER`, `TARGET`, `SAVE`) in module.
    let attr_decls = collect_attr_decls(&m.decls);
    let extra_dims = attr_decls.dims;
    let alloc_set = attr_decls.alloc;
    let ptr_set = attr_decls.ptr;
    let target_set = attr_decls.target;
    let mut saved_var_names: BTreeSet<String> = BTreeSet::new();
    for d in &m.decls {
        if let DeclStmt::Save { items, .. } = d {
            for it in items {
                if let SaveItem::Var(n) = it {
                    saved_var_names.insert(n.clone());
                }
            }
        }
    }
    let typed_decl_names = collect_typed_decl_names(&m.decls);
    let mut pending_f77_params: BTreeMap<String, (ConstVal, super::span::Span)> = BTreeMap::new();
    let mut local_decl_types: BTreeMap<String, FType> = BTreeMap::new();
    let mut local_decl_inits: BTreeMap<String, Option<ConstVal>> = BTreeMap::new();
    let mut evaluated_params: BTreeSet<String> = BTreeSet::new();
    let mut attr_shadowed: BTreeSet<String> = BTreeSet::new();
    let mut module_attr_vars: BTreeSet<String> = BTreeSet::new();
    let mut mod_ptr_alloc_seen: BTreeSet<String> = iface
        .vars
        .iter()
        .filter(|(_, mv)| mv.is_pointer || mv.is_allocatable)
        .map(|(k, _)| k.clone())
        .collect();
    for gname in &module_non_var_names {
        iface.constants.remove(gname);
        iface.vars.remove(gname);
        var_types.remove(gname);
        mod_ptr_alloc_seen.remove(gname);
    }
    let mut mod_local_ptr_alloc: BTreeSet<String> = BTreeSet::new();
    macro_rules! mod_pscope {
        () => {
            ConstProcScope {
                external_names: Some(&iface.external_names),
                intrinsic_names: Some(&iface.intrinsic_names),
                procs: Some(&iface.procs),
                vars: Some(&iface.vars),
                non_intr_names: Some(&module_attr_vars),
                extra_non_intr: Some(&module_const_non_intr),
                extra_intr: Some(&module_intr_names),
                generics: Some(&iface.generics),
                stmt_funcs: None,
                non_var_names: Some(&module_non_var_names),
                ptr_vars: Some(&mod_ptr_alloc_seen),
            }
        };
    }

    macro_rules! shadow_mod_attr {
        ($name:expr, $dims:expr, $is_common:expr, $sp:expr) => {{
            let n: &str = $name;
            let ds: &[DimSpec] = $dims;
            let is_common: bool = $is_common;
            if local_type_names.contains(n) {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    $sp,
                    format!(
                        "derived type `{n}` cannot have variable attributes or storage association"
                    ),
                ));
            } else {
                let ap = !is_common && (alloc_set.contains(n) || ptr_set.contains(n));
                if !local_vars.contains(n) && !local_consts.contains(n) {
                    if attr_shadowed.insert(String::from(n)) {
                        shadow_iface_entity_with(
                            &mut iface,
                            &mut derived_map,
                            &mut var_types,
                            n,
                            false,
                        );
                        if !mod_local_ptr_alloc.contains(n) {
                            mod_ptr_alloc_seen.remove(n);
                        }
                        if !f77_param_names.contains(n) {
                            module_attr_vars.insert(String::from(n));
                        }
                    } else if !f77_param_names.contains(n) {
                        iface.constants.remove(n);
                    }
                    if !ds.is_empty()
                        && let Some(bt) = body::implicit_type_of(&iface.implicit_rules, n)
                    {
                        let env = ctx
                            .const_env(&iface.constants, &var_types, &derived_map)
                            .with_implicit(&iface.implicit_rules)
                            .with_proc_scope(mod_pscope!());
                        if let Some(array) = ctx.resolve_dims(ds, ap, &env) {
                            var_types.insert(
                                String::from(n),
                                FType {
                                    base: bt,
                                    array: Some(array),
                                },
                            );
                        }
                    }
                } else if local_decl_types.contains_key(n)
                    && !evaluated_params.contains(n)
                    && !local_procs.contains(n)
                    && !ds.is_empty()
                    && let Some(cur_ty) = local_decl_types.get(n).cloned()
                {
                    let env = ctx
                        .const_env(&iface.constants, &var_types, &derived_map)
                        .with_implicit(&iface.implicit_rules)
                        .with_proc_scope(mod_pscope!());
                    if let Some(new_ty) = ctx.try_refine_attr_type(&cur_ty, ds, ap, &env) {
                        var_types.insert(String::from(n), new_ty.clone());
                        local_decl_types.insert(String::from(n), new_ty.clone());
                        if local_vars.contains(n)
                            && let Some(vsig) = iface.vars.get_mut(n)
                        {
                            vsig.ty = new_ty.clone();
                            if let Some(gid) = vsig.global_id {
                                let eff_ap = vsig.is_allocatable || vsig.is_pointer;
                                ctx.globals[gid.0 as usize].ty = new_ty.clone();
                                let explicit_init =
                                    local_decl_inits.get(n).and_then(|o| o.as_ref());
                                ctx.globals[gid.0 as usize].init_bytes = init_bytes_or_default(
                                    explicit_init,
                                    &new_ty,
                                    eff_ap,
                                    &ctx.types,
                                );
                            }
                        }
                    }
                }
            }
        }};
    }

    // Process TypeDecl and F77 PARAMETER and derived type components in order so constants
    // defined earlier are visible to later KIND/dimension/default-init expressions.
    let mut local_type_defs: Vec<(String, DerivedId, super::span::Span)> = Vec::new();
    let mut local_var_meta: BTreeMap<String, (Vec<DimSpec>, super::span::Span)> = BTreeMap::new();
    let mut local_proc_decls: BTreeSet<String> = BTreeSet::new();
    for d in &m.decls {
        match d {
            DeclStmt::TypeDef(td) => {
                if local_vars.contains(&td.name)
                    || local_consts.contains(&td.name)
                    || local_procs.contains(&td.name)
                    || module_ext_names.contains(&td.name)
                    || module_intr_names.contains(&td.name)
                    || attr_shadowed.contains(&td.name)
                {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        td.span,
                        format!("duplicate declaration for derived type `{}`", td.name),
                    ));
                    continue;
                }
                let Some(&did) = derived_map
                    .get(&td.name)
                    .filter(|_| !local_type_defs.iter().any(|(n, _, _)| n == &td.name))
                else {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        td.span,
                        format!("duplicate declaration for derived type `{}`", td.name),
                    ));
                    continue;
                };
                populate_derived_type(
                    ctx,
                    did,
                    td,
                    &iface.constants,
                    &var_types,
                    &derived_map,
                    Some(&iface.implicit_rules),
                    mod_pscope!(),
                    true,
                );
                local_type_defs.push((td.name.clone(), did, td.span));
                let ids: Vec<DerivedId> = local_type_defs.iter().map(|(_, id, _)| *id).collect();
                ctx.types.relayout_derived_group(&ids);
                for (tname, tid, _) in &local_type_defs {
                    let dt = ctx.types.get_derived(*tid).clone();
                    iface.derived_types.insert(tname.clone(), dt);
                }
            }
            DeclStmt::Parameter { items, span } => {
                for (name, expr) in items {
                    if evaluated_params.contains(name)
                        || local_vars.contains(name)
                        || local_procs.contains(name)
                        || module_ext_names.contains(name)
                        || module_intr_names.contains(name)
                        || local_type_defs.iter().any(|(tn, _, _)| tn == name)
                    {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!("duplicate declaration for `{name}`"),
                        ));
                        continue;
                    }
                    if alloc_set.contains(name)
                        || ptr_set.contains(name)
                        || saved_var_names.contains(name)
                        || target_set.contains(name)
                    {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!(
                                "PARAMETER `{name}` cannot have ALLOCATABLE, POINTER, SAVE, or TARGET attributes"
                            ),
                        ));
                    }
                    shadow_iface_entity(&mut iface, &mut derived_map, &mut var_types, name);
                    mod_ptr_alloc_seen.remove(name);
                    module_attr_vars.insert(name.clone());
                    if let Some(dt) = local_decl_types.get(name) {
                        var_types.insert(name.clone(), dt.clone());
                    }
                    let pscope = mod_pscope!();
                    let raw = {
                        let env = ctx
                            .const_env(&iface.constants, &var_types, &derived_map)
                            .with_implicit(&iface.implicit_rules)
                            .with_proc_scope(pscope);
                        eval_const_expr(expr, &env)
                    };
                    let mut eff_ty = local_decl_types.get(name).cloned();
                    let imp_bt = body::implicit_type_of(&iface.implicit_rules, name);
                    if eff_ty.is_none()
                        && !typed_decl_names.contains(name)
                        && let Some(ds) = extra_dims.get(name)
                        && !ds.is_empty()
                        && let Some(bt) = imp_bt
                    {
                        let env = ctx
                            .const_env(&iface.constants, &var_types, &derived_map)
                            .with_implicit(&iface.implicit_rules)
                            .with_proc_scope(pscope);
                        let array = ctx.resolve_dims(ds, false, &env);
                        eff_ty = Some(FType { base: bt, array });
                    }
                    if let Some(val) = record_f77_param(
                        name,
                        *span,
                        raw,
                        eff_ty.as_mut(),
                        typed_decl_names.contains(name),
                        imp_bt,
                        &mut pending_f77_params,
                        &ctx.types,
                        &mut ctx.errors,
                    ) {
                        iface.constants.insert(name.clone(), val);
                        if let Some(ty) = eff_ty {
                            var_types.insert(name.clone(), ty);
                        }
                    } else {
                        iface.constants.remove(name);
                    }
                    local_consts.insert(name.clone());
                    evaluated_params.insert(name.clone());
                }
            }
            DeclStmt::Dimension { items, span }
            | DeclStmt::Allocatable { items, span }
            | DeclStmt::Pointer { items, span }
            | DeclStmt::Target { items, span } => {
                let is_ap = matches!(d, DeclStmt::Allocatable { .. } | DeclStmt::Pointer { .. });
                for (n, ds) in items {
                    body::check_self_spec_refs(n, None, None, ds, *span, &mut ctx.errors);
                    shadow_mod_attr!(n, ds, false, *span);
                    if is_ap && !local_type_names.contains(n) {
                        mod_local_ptr_alloc.insert(n.clone());
                        mod_ptr_alloc_seen.insert(n.clone());
                    }
                }
            }
            DeclStmt::Save { items, span } => {
                for it in items {
                    if let SaveItem::Var(n) = it {
                        shadow_mod_attr!(n, &[], false, *span);
                    }
                }
            }
            DeclStmt::Common { blocks, span } => {
                for blk in blocks {
                    for (n, ds) in &blk.items {
                        if !ds.is_empty() {
                            body::check_self_spec_refs(n, None, None, ds, *span, &mut ctx.errors);
                        }
                        shadow_mod_attr!(n, ds, true, *span);
                    }
                }
            }
            DeclStmt::Equivalence { groups, span } => {
                for grp in groups {
                    for item in grp {
                        if let Some(n) = body::root_var_name_pub(item) {
                            shadow_mod_attr!(&n, &[], false, *span);
                        }
                    }
                }
            }
            DeclStmt::Data { groups, span } => {
                let mut dnames = BTreeSet::new();
                for grp in groups {
                    body::collect_data_target_names_pub(&grp.targets, &mut dnames);
                }
                for n in dnames {
                    shadow_mod_attr!(&n, &[], false, *span);
                }
            }
            DeclStmt::Implicit { rules, span } => {
                apply_implicit_rules(
                    ctx,
                    rules,
                    *span,
                    true,
                    &iface.constants,
                    &var_types,
                    &derived_map,
                    mod_pscope!(),
                    &mut iface.implicit_rules,
                );
            }
            DeclStmt::TypeDecl {
                ty,
                attrs,
                entities,
                span,
            } => {
                let is_param = attrs.iter().any(|a| matches!(a, AttrSpec::Parameter));
                let is_alloc = attrs.iter().any(|a| matches!(a, AttrSpec::Allocatable));
                let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                let is_save = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
                let is_target = attrs.iter().any(|a| matches!(a, AttrSpec::Target));
                let is_ext_attr = attrs.iter().any(|a| matches!(a, AttrSpec::External));
                let is_intr_attr = attrs.iter().any(|a| matches!(a, AttrSpec::Intrinsic));
                if attrs.iter().any(|a| {
                    matches!(
                        a,
                        AttrSpec::Intent(_) | AttrSpec::Optional | AttrSpec::Value
                    )
                }) {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        *span,
                        "INTENT, OPTIONAL, and VALUE attributes are only allowed on dummy arguments",
                    ));
                }
                let attr_dims: Option<&[DimSpec]> = attrs.iter().find_map(|a| match a {
                    AttrSpec::Dimension(ds) => Some(ds.as_slice()),
                    _ => None,
                });
                let bind_c = attrs.iter().find_map(|a| match a {
                    AttrSpec::BindC(n) => Some(n.clone()),
                    _ => None,
                });
                if bind_c.as_ref().is_some_and(|opt| opt.is_some()) && entities.len() > 1 {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        *span,
                        "BIND(C, NAME=...) cannot be specified for multiple entities in one declaration",
                    ));
                }
                let is_pub = attrs.iter().any(|a| matches!(a, AttrSpec::Public));
                let is_priv = attrs.iter().any(|a| matches!(a, AttrSpec::Private));

                let base_ty = {
                    let env = ctx
                        .const_env(&iface.constants, &var_types, &derived_map)
                        .with_implicit(&iface.implicit_rules)
                        .with_proc_scope(mod_pscope!());
                    match ctx.resolve_type_spec(ty, &env, *span) {
                        Ok(bt) => bt,
                        Err(e) => {
                            ctx.errors.push(e);
                            BaseType::INT4
                        }
                    }
                };

                for ent in entities {
                    if is_pub {
                        explicit_public.insert(ent.name.clone());
                    }
                    if is_priv {
                        explicit_private.insert(ent.name.clone());
                    }
                    let eff_alloc = is_alloc || alloc_set.contains(&ent.name);
                    let eff_ptr = is_ptr || ptr_set.contains(&ent.name);
                    let eff_ext = is_ext_attr || module_ext_names.contains(&ent.name);
                    let eff_intr = is_intr_attr || module_intr_names.contains(&ent.name);
                    let dims_slice = if !ent.dims.is_empty() {
                        ent.dims.as_slice()
                    } else if let Some(ad) = attr_dims {
                        ad
                    } else if let Some(ed) = extra_dims.get(&ent.name) {
                        ed.as_slice()
                    } else {
                        &[]
                    };

                    if eff_ext || eff_intr {
                        if local_vars.contains(&ent.name)
                            || local_decl_types.contains_key(&ent.name)
                            || local_proc_decls.contains(&ent.name)
                            || evaluated_params.contains(&ent.name)
                            || local_type_defs.iter().any(|(tn, _, _)| tn == &ent.name)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("duplicate declaration for `{}`", ent.name),
                            ));
                            continue;
                        }
                        shadow_iface_entity_with(
                            &mut iface,
                            &mut derived_map,
                            &mut var_types,
                            &ent.name,
                            decls_have_generic_name(&m.decls, &ent.name),
                        );
                        mod_ptr_alloc_seen.remove(&ent.name);
                        let mut cl_errs = Vec::new();
                        let ent_base = {
                            let env = ctx
                                .const_env(&iface.constants, &var_types, &derived_map)
                                .with_implicit(&iface.implicit_rules)
                                .with_proc_scope(mod_pscope!());
                            if let Some(cl) = &ent.char_len {
                                resolve_entity_char_len(base_ty, cl, &env, ent.span, &mut cl_errs)
                            } else {
                                base_ty
                            }
                        };
                        ctx.errors.extend(cl_errs);
                        if eff_ext && eff_intr {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "`{}` cannot have both EXTERNAL and INTRINSIC attributes",
                                    ent.name
                                ),
                            ));
                        }
                        if eff_alloc
                            || eff_ptr
                            || !dims_slice.is_empty()
                            || is_param
                            || f77_param_names.contains(&ent.name)
                            || is_save
                            || saved_var_names.contains(&ent.name)
                            || is_target
                            || target_set.contains(&ent.name)
                            || ent.init.is_some()
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "EXTERNAL/INTRINSIC procedure `{}` cannot have array, ALLOCATABLE, POINTER, PARAMETER, SAVE, TARGET, or initializer attributes",
                                    ent.name
                                ),
                            ));
                        }
                        if matches!(
                            ent_base,
                            BaseType::Character(CharLen::Deferred | CharLen::Dynamic)
                        ) {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "EXTERNAL/INTRINSIC function `{}` cannot have deferred or non-constant CHARACTER length",
                                    ent.name
                                ),
                            ));
                        }
                        let norm_bind_c = validate_bind_c_name(&bind_c, ent.span, &mut ctx.errors);
                        local_procs.insert(ent.name.clone());
                        local_decl_types.insert(ent.name.clone(), FType::scalar(ent_base));
                        if eff_ext {
                            let link = external_link_name(&ent.name, &norm_bind_c);
                            iface.external_names.insert(
                                ent.name.clone(),
                                ExternalNameInfo::fixed(ent.name.clone(), None),
                            );
                            iface.procs.insert(
                                ent.name.clone(),
                                ModuleProcSig {
                                    name: ent.name.clone(),
                                    link_name: link,
                                    kind: SubprogramKind::Function,
                                    is_elemental: false,
                                    proc_id: None,
                                    ret_type: FType::scalar(ent_base),
                                    ret_is_pointer: false,
                                    ret_is_allocatable: false,
                                    result_name: None,
                                    params: Vec::new(),
                                    has_explicit_interface: false,
                                    is_same_file_implicit: false,
                                    is_abstract: false,
                                    is_separate_iface: false,
                                    param_dim_specs: BTreeMap::new(),
                                    param_char_lens: BTreeMap::new(),
                                    bind_c: norm_bind_c.is_some(),
                                },
                            );
                        } else if eff_intr {
                            iface
                                .intrinsic_names
                                .insert(ent.name.clone(), ent.name.clone());
                        }
                        continue;
                    }

                    let is_f77_param = !is_param && f77_param_names.contains(&ent.name);
                    let is_dup = local_vars.contains(&ent.name)
                        || local_decl_types.contains_key(&ent.name)
                        || local_proc_decls.contains(&ent.name)
                        || local_type_defs.iter().any(|(tn, _, _)| tn == &ent.name)
                        || if is_param {
                            evaluated_params.contains(&ent.name)
                        } else if is_f77_param {
                            false
                        } else {
                            local_consts.contains(&ent.name)
                        };
                    if is_dup {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ent.span,
                            format!("duplicate declaration for `{}`", ent.name),
                        ));
                        continue;
                    }
                    shadow_iface_entity(&mut iface, &mut derived_map, &mut var_types, &ent.name);
                    mod_ptr_alloc_seen.remove(&ent.name);
                    let own_dims = if !ent.dims.is_empty() {
                        ent.dims.as_slice()
                    } else {
                        attr_dims.unwrap_or(&[])
                    };
                    body::check_self_spec_refs(
                        &ent.name,
                        Some(ty),
                        ent.char_len.as_ref(),
                        own_dims,
                        ent.span,
                        &mut ctx.errors,
                    );

                    let mut cl_errs = Vec::new();
                    let mut ftype = {
                        let env = ctx
                            .const_env(&iface.constants, &var_types, &derived_map)
                            .with_implicit(&iface.implicit_rules)
                            .with_proc_scope(mod_pscope!());
                        let mut ent_base = base_ty;
                        if let Some(cl) = &ent.char_len {
                            ent_base =
                                resolve_entity_char_len(base_ty, cl, &env, ent.span, &mut cl_errs);
                        }
                        let array = ctx.resolve_dims(dims_slice, eff_alloc || eff_ptr, &env);
                        FType {
                            base: ent_base,
                            array,
                        }
                    };
                    var_types.insert(ent.name.clone(), ftype.clone());
                    module_attr_vars.insert(ent.name.clone());
                    if !is_param
                        && !is_f77_param
                        && (is_alloc || is_ptr || mod_local_ptr_alloc.contains(&ent.name))
                    {
                        mod_local_ptr_alloc.insert(ent.name.clone());
                        mod_ptr_alloc_seen.insert(ent.name.clone());
                    }
                    let raw_init = {
                        let env = ctx
                            .const_env(&iface.constants, &var_types, &derived_map)
                            .with_implicit(&iface.implicit_rules)
                            .with_proc_scope(mod_pscope!());
                        match &ent.init {
                            Some(EntityInit::Value(e)) => eval_const_expr(e, &env),
                            Some(EntityInit::Pointer(pe)) => {
                                is_null_ast_expr(pe, &env).then_some(ConstVal::Null)
                            }
                            Some(EntityInit::DataVals(dv)) => {
                                if is_param {
                                    eval_data_vals_const(dv, &env)
                                } else {
                                    coerce_data_vals_init(dv, &ftype, &env)
                                }
                            }
                            None => None,
                        }
                    };
                    ctx.errors.extend(cl_errs);
                    if is_param || f77_param_names.contains(&ent.name) {
                        if is_save
                            || saved_var_names.contains(&ent.name)
                            || is_target
                            || target_set.contains(&ent.name)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "PARAMETER `{}` cannot have SAVE or TARGET attributes",
                                    ent.name
                                ),
                            ));
                        }
                        validate_decl_storage_type(
                            &ent.name,
                            &ftype,
                            dims_slice,
                            eff_alloc,
                            eff_ptr,
                            false,
                            DeclRole::Parameter,
                            ent.span,
                            &mut ctx.errors,
                        );
                    } else {
                        if eff_ptr && (is_target || target_set.contains(&ent.name)) {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "`{}` cannot have both POINTER and TARGET attributes",
                                    ent.name
                                ),
                            ));
                        }
                        local_var_meta.insert(ent.name.clone(), (dims_slice.to_vec(), ent.span));
                    }

                    if is_param {
                        if bind_c.is_some() {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("PARAMETER `{}` cannot have BIND(C) attribute", ent.name),
                            ));
                            let _ = validate_bind_c_name(&bind_c, ent.span, &mut ctx.errors);
                        }
                        if let Some(init) = &ent.init
                            && !check_entity_init_valid(
                                &ent.name,
                                ent.span,
                                init,
                                eff_alloc,
                                eff_ptr,
                                &mut ctx.errors,
                            )
                        {
                            continue;
                        }
                        if let Some(coerced) = finalize_parameter_const(
                            &ent.name,
                            ent.span,
                            raw_init,
                            Some(&mut ftype),
                            None,
                            &ctx.types,
                            &mut ctx.errors,
                        ) {
                            iface.constants.insert(ent.name.clone(), coerced);
                        }
                        local_consts.insert(ent.name.clone());
                        evaluated_params.insert(ent.name.clone());
                        local_decl_types.insert(ent.name.clone(), ftype.clone());
                        var_types.insert(ent.name.clone(), ftype);
                    } else if is_f77_param {
                        if bind_c.is_some() {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("PARAMETER `{}` cannot have BIND(C) attribute", ent.name),
                            ));
                            let _ = validate_bind_c_name(&bind_c, ent.span, &mut ctx.errors);
                        }
                        if ent.init.is_some() {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "PARAMETER `{}` cannot also have an entity initializer",
                                    ent.name
                                ),
                            ));
                        }
                        if let Some(coerced) = finalize_pending_f77_param(
                            &ent.name,
                            &mut ftype,
                            &mut pending_f77_params,
                            &ctx.types,
                            &mut ctx.errors,
                        ) {
                            iface.constants.insert(ent.name.clone(), coerced);
                        } else {
                            iface.constants.remove(&ent.name);
                        }
                        local_consts.insert(ent.name.clone());
                        local_decl_types.insert(ent.name.clone(), ftype.clone());
                        var_types.insert(ent.name.clone(), ftype);
                    } else {
                        let init_val = match &ent.init {
                            Some(init)
                                if !check_entity_init_valid(
                                    &ent.name,
                                    ent.span,
                                    init,
                                    eff_alloc,
                                    eff_ptr,
                                    &mut ctx.errors,
                                ) =>
                            {
                                None
                            }
                            Some(EntityInit::Pointer(_)) => {
                                if raw_init.is_none() {
                                    ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "only NULL() pointer initialization is supported in MODULE declarations for `{}`",
                                            ent.name
                                        ),
                                    ));
                                    None
                                } else {
                                    Some(ConstVal::Null)
                                }
                            }
                            Some(EntityInit::Value(_)) => {
                                let coerced = raw_init.and_then(|cv| {
                                    coerce_compact_entity_init(cv, &ftype, &ctx.types)
                                });
                                if coerced.is_none() {
                                    ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "invalid or non-constant initializer for module variable `{}`",
                                            ent.name
                                        ),
                                    ));
                                }
                                coerced
                            }
                            Some(EntityInit::DataVals(_)) => {
                                if raw_init.is_none() {
                                    ctx.errors.push(FortranError::new(
                                        Phase::Sema,
                                        ent.span,
                                        format!(
                                            "invalid or non-constant DATA initializer for module variable `{}`",
                                            ent.name
                                        ),
                                    ));
                                }
                                raw_init
                            }
                            None => None,
                        };
                        local_vars.insert(ent.name.clone());
                        local_decl_types.insert(ent.name.clone(), ftype.clone());
                        local_decl_inits.insert(ent.name.clone(), init_val.clone());
                        var_types.insert(ent.name.clone(), ftype.clone());
                        let var_mod = if is_submodule {
                            &sub_link_mod
                        } else {
                            link_mod
                        };
                        let norm_bind_c = validate_bind_c_name(&bind_c, ent.span, &mut ctx.errors);
                        let link = module_link_name(var_mod, &ent.name, &norm_bind_c);
                        let gid = GlobalId(ctx.globals.len() as u32);
                        let init_bytes = init_bytes_or_default(
                            init_val.as_ref(),
                            &ftype,
                            eff_alloc || eff_ptr,
                            &ctx.types,
                        );
                        ctx.globals.push(HirGlobal {
                            id: gid,
                            name: ent.name.clone(),
                            link_name: link.clone(),
                            is_exported: !ext_only && !is_submodule,
                            is_external_only: ext_only,
                            ty: ftype.clone(),
                            is_allocatable: eff_alloc,
                            is_pointer: eff_ptr,
                            init_bytes,
                            common_alias: None,
                        });
                        iface.vars.insert(
                            ent.name.clone(),
                            ModuleVarSig {
                                name: ent.name.clone(),
                                link_name: link,
                                ty: ftype,
                                is_allocatable: eff_alloc,
                                is_pointer: eff_ptr,
                                global_id: Some(gid),
                                common_alias: None,
                            },
                        );
                    }
                }
            }
            DeclStmt::Procedure {
                interface: _,
                ret_type: _,
                attrs,
                entities,
                span,
            } => {
                let is_pub = attrs.iter().any(|a| matches!(a, AttrSpec::Public));
                let is_priv = attrs.iter().any(|a| matches!(a, AttrSpec::Private));
                let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                let is_alloc = attrs.iter().any(|a| matches!(a, AttrSpec::Allocatable));
                let is_save = attrs.iter().any(|a| matches!(a, AttrSpec::Save));
                let is_target = attrs.iter().any(|a| matches!(a, AttrSpec::Target));
                let has_attr_dims = attrs.iter().any(|a| matches!(a, AttrSpec::Dimension(_)));
                if attrs.iter().any(|a| {
                    matches!(
                        a,
                        AttrSpec::Intent(_) | AttrSpec::Optional | AttrSpec::Value
                    )
                }) {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        *span,
                        "INTENT, OPTIONAL, and VALUE attributes are only allowed on dummy arguments",
                    ));
                }
                let bind_c = attrs.iter().find_map(|a| match a {
                    AttrSpec::BindC(n) => Some(n.clone()),
                    _ => None,
                });
                if bind_c.as_ref().is_some_and(|opt| opt.is_some()) && entities.len() > 1 {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        *span,
                        "BIND(C, NAME=...) cannot be specified for multiple entities in one declaration",
                    ));
                }
                let owner_mod = if is_submodule {
                    &sub_link_mod
                } else {
                    link_mod
                };
                for ent in entities {
                    if is_pub {
                        explicit_public.insert(ent.name.clone());
                    }
                    if is_priv {
                        explicit_private.insert(ent.name.clone());
                    }
                    let eff_ptr = is_ptr || ptr_set.contains(&ent.name);
                    let eff_alloc = is_alloc || alloc_set.contains(&ent.name);
                    let has_dims =
                        has_attr_dims || !ent.dims.is_empty() || extra_dims.contains_key(&ent.name);
                    if eff_alloc || has_dims {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            ent.span,
                            format!("PROCEDURE `{}` cannot be an array or ALLOCATABLE", ent.name),
                        ));
                    }
                    let norm_bind_c = validate_bind_c_name(&bind_c, ent.span, &mut ctx.errors);
                    if eff_ptr {
                        if is_target || target_set.contains(&ent.name) {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "`{}` cannot have both POINTER and TARGET attributes",
                                    ent.name
                                ),
                            ));
                        }
                        if module_ext_names.contains(&ent.name)
                            || module_intr_names.contains(&ent.name)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "EXTERNAL/INTRINSIC procedure `{}` cannot have POINTER attribute",
                                    ent.name
                                ),
                            ));
                            continue;
                        }
                        if local_vars.contains(&ent.name)
                            || local_decl_types.contains_key(&ent.name)
                            || local_proc_decls.contains(&ent.name)
                            || local_consts.contains(&ent.name)
                            || local_type_defs.iter().any(|(tn, _, _)| tn == &ent.name)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!("duplicate declaration for `{}`", ent.name),
                            ));
                            continue;
                        }
                        if let Some(init) = &ent.init
                            && check_entity_init_valid(
                                &ent.name,
                                ent.span,
                                init,
                                false,
                                true,
                                &mut ctx.errors,
                            )
                            && let EntityInit::Pointer(pe) = init
                        {
                            let env = ctx
                                .const_env(&iface.constants, &var_types, &derived_map)
                                .with_implicit(&iface.implicit_rules)
                                .with_proc_scope(mod_pscope!());
                            if !is_null_ast_expr(pe, &env) {
                                ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    ent.span,
                                    format!(
                                        "only NULL() pointer initialization is supported in MODULE declarations for `{}`",
                                        ent.name
                                    ),
                                ));
                            }
                        }
                        shadow_iface_entity(
                            &mut iface,
                            &mut derived_map,
                            &mut var_types,
                            &ent.name,
                        );
                        local_vars.insert(ent.name.clone());
                        if is_ptr || mod_local_ptr_alloc.contains(&ent.name) {
                            mod_local_ptr_alloc.insert(ent.name.clone());
                            mod_ptr_alloc_seen.insert(ent.name.clone());
                        } else {
                            mod_ptr_alloc_seen.remove(&ent.name);
                        }
                        let ftype = FType::scalar(BaseType::Procedure);
                        var_types.insert(ent.name.clone(), ftype.clone());
                        let link = module_link_name(owner_mod, &ent.name, &norm_bind_c);
                        let gid = GlobalId(ctx.globals.len() as u32);
                        ctx.globals.push(HirGlobal {
                            id: gid,
                            name: ent.name.clone(),
                            link_name: link.clone(),
                            is_exported: !ext_only && !is_submodule,
                            is_external_only: ext_only,
                            ty: ftype.clone(),
                            is_allocatable: false,
                            is_pointer: true,
                            init_bytes: Some(alloc::vec![0u8; 8]),
                            common_alias: None,
                        });
                        iface.vars.insert(
                            ent.name.clone(),
                            ModuleVarSig {
                                name: ent.name.clone(),
                                link_name: link,
                                ty: ftype,
                                is_allocatable: false,
                                is_pointer: true,
                                global_id: Some(gid),
                                common_alias: None,
                            },
                        );
                    } else {
                        if ent.init.is_some() {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "non-POINTER PROCEDURE `{}` cannot have an initializer",
                                    ent.name
                                ),
                            ));
                        }
                        if is_save
                            || saved_var_names.contains(&ent.name)
                            || is_target
                            || target_set.contains(&ent.name)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "non-POINTER PROCEDURE `{}` cannot have SAVE or TARGET attributes",
                                    ent.name
                                ),
                            ));
                        }
                        if module_ext_names.contains(&ent.name)
                            || module_intr_names.contains(&ent.name)
                            || local_vars.contains(&ent.name)
                            || local_decl_types.contains_key(&ent.name)
                            || local_consts.contains(&ent.name)
                            || f77_param_names.contains(&ent.name)
                            || local_type_defs.iter().any(|(tn, _, _)| tn == &ent.name)
                            || !local_proc_decls.insert(ent.name.clone())
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "duplicate or conflicting PROCEDURE declaration for `{}`",
                                    ent.name
                                ),
                            ));
                            continue;
                        }
                        shadow_iface_entity_with(
                            &mut iface,
                            &mut derived_map,
                            &mut var_types,
                            &ent.name,
                            decls_have_generic_name(&m.decls, &ent.name),
                        );
                        mod_ptr_alloc_seen.remove(&ent.name);
                        local_procs.insert(ent.name.clone());
                    }
                }
            }
            DeclStmt::External { names, span } => {
                for n in names {
                    if module_intr_names.contains(n) {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!("`{n}` cannot have both EXTERNAL and INTRINSIC attributes"),
                        ));
                    } else if alloc_set.contains(n)
                        || extra_dims.contains_key(n)
                        || ptr_set.contains(n)
                        || saved_var_names.contains(n)
                        || target_set.contains(n)
                        || local_vars.contains(n)
                        || f77_param_names.contains(n)
                        || local_consts.contains(n)
                        || local_proc_decls.contains(n)
                        || local_type_defs.iter().any(|(tn, _, _)| tn == n)
                    {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!(
                                "EXTERNAL procedure `{n}` conflicts with attribute, PROCEDURE, PARAMETER, or local entity"
                            ),
                        ));
                    } else if !local_procs.contains(n) {
                        shadow_iface_entity_with(
                            &mut iface,
                            &mut derived_map,
                            &mut var_types,
                            n,
                            decls_have_generic_name(&m.decls, n),
                        );
                        mod_ptr_alloc_seen.remove(n);
                        iface.external_names.insert(
                            n.clone(),
                            ExternalNameInfo::fixed(
                                n.clone(),
                                body::implicit_type_of(&iface.implicit_rules, n),
                            ),
                        );
                    } else if !iface.procs.contains_key(n) {
                        iface.external_names.insert(
                            n.clone(),
                            ExternalNameInfo::fixed(
                                n.clone(),
                                body::implicit_type_of(&iface.implicit_rules, n),
                            ),
                        );
                    } else {
                        iface
                            .external_names
                            .insert(n.clone(), ExternalNameInfo::fixed(n.clone(), None));
                    }
                    local_procs.insert(n.clone());
                }
            }
            DeclStmt::Intrinsic { names, span } => {
                for n in names {
                    if module_ext_names.contains(n) {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!("`{n}` cannot have both EXTERNAL and INTRINSIC attributes"),
                        ));
                    } else if alloc_set.contains(n)
                        || extra_dims.contains_key(n)
                        || ptr_set.contains(n)
                        || saved_var_names.contains(n)
                        || target_set.contains(n)
                        || local_vars.contains(n)
                        || f77_param_names.contains(n)
                        || local_consts.contains(n)
                        || local_type_defs.iter().any(|(tn, _, _)| tn == n)
                        || local_proc_decls.contains(n)
                    {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!(
                                "INTRINSIC procedure `{n}` conflicts with attribute, PROCEDURE, PARAMETER, or local entity"
                            ),
                        ));
                    } else if !local_procs.contains(n) {
                        shadow_iface_entity_with(
                            &mut iface,
                            &mut derived_map,
                            &mut var_types,
                            n,
                            decls_have_generic_name(&m.decls, n),
                        );
                        mod_ptr_alloc_seen.remove(n);
                        iface.intrinsic_names.insert(n.clone(), n.clone());
                    } else {
                        iface.intrinsic_names.insert(n.clone(), n.clone());
                    }
                    local_procs.insert(n.clone());
                }
            }
            DeclStmt::Intent { span, .. }
            | DeclStmt::Optional { span, .. }
            | DeclStmt::Value { span, .. } => {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    *span,
                    "INTENT, OPTIONAL, and VALUE statements are only allowed on dummy arguments",
                ));
            }
            _ => {}
        }
    }
    let type_spans: Vec<(DerivedId, super::span::Span)> = local_type_defs
        .iter()
        .map(|(_, id, sp)| (*id, *sp))
        .collect();
    // Refresh implicit return types on untyped local EXTERNAL names after all IMPLICIT statements.
    for n in &module_ext_names {
        if !iface.procs.contains_key(n)
            && let Some(info) = iface.external_names.get_mut(n)
        {
            info.implicit_ret = body::implicit_type_of(&iface.implicit_rules, n);
            info.fixed_implicit = true;
        }
    }
    check_derived_group_layout(ctx, &type_spans);

    // Materialize attribute-only module variables (`DIMENSION`, `ALLOCATABLE`, `POINTER`,
    // `TARGET`, `SAVE`) declared without a `TypeDecl`.
    let var_mod = if is_submodule {
        &sub_link_mod
    } else {
        link_mod
    };
    {
        let mut attr_only_names: BTreeSet<String> = BTreeSet::new();
        for n in extra_dims
            .keys()
            .chain(alloc_set.iter())
            .chain(ptr_set.iter())
            .chain(target_set.iter())
            .chain(saved_var_names.iter())
        {
            if !local_type_names.contains(n) {
                attr_only_names.insert(n.clone());
            }
        }
        for vname in attr_only_names {
            materialize_implicit_module_var(
                ctx,
                &mut iface,
                &mut var_types,
                &mut derived_map,
                &mut local_vars,
                &local_consts,
                &local_procs,
                &f77_param_names,
                &m.contains,
                &module_attr_vars,
                &module_const_non_intr,
                &module_intr_names,
                &module_non_var_names,
                var_mod,
                ext_only,
                is_submodule,
                &vname,
                extra_dims.get(&vname).map(Vec::as_slice),
                alloc_set.contains(&vname),
                ptr_set.contains(&vname),
                false,
                m.span,
            );
        }
    }
    for vname in &local_vars {
        if let Some(vsig) = iface.vars.get(vname) {
            if vsig.ty.base != BaseType::Procedure
                && !local_var_meta.contains_key(vname)
                && vsig.is_pointer
                && target_set.contains(vname)
            {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    m.span,
                    format!("`{vname}` cannot have both POINTER and TARGET attributes"),
                ));
            }
            let (raw_ds, vspan) = local_var_meta
                .get(vname)
                .map(|(ds, sp)| (ds.as_slice(), *sp))
                .unwrap_or_else(|| {
                    (
                        extra_dims.get(vname).map(Vec::as_slice).unwrap_or(&[]),
                        m.span,
                    )
                });
            validate_decl_storage_type(
                vname,
                &vsig.ty,
                raw_ds,
                vsig.is_allocatable,
                vsig.is_pointer,
                false,
                DeclRole::ModuleVar,
                vspan,
                &mut ctx.errors,
            );
        }
    }

    {
        let mut common_offsets: BTreeMap<CommonId, u64> = BTreeMap::new();
        let mut common_seen: BTreeSet<String> = BTreeSet::new();
        for decl in &m.decls {
            if let DeclStmt::Common { blocks, span } = decl {
                for blk in blocks {
                    let cid = ctx.get_or_create_common(blk.name.as_deref());
                    let mut off = *common_offsets.get(&cid).unwrap_or(&0);
                    for (vname, extra_dims_item) in &blk.items {
                        if iface.constants.contains_key(vname)
                            || local_consts.contains(vname)
                            || f77_param_names.contains(vname)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("PARAMETER `{vname}` cannot appear in COMMON"),
                            ));
                            continue;
                        }
                        if local_procs.contains(vname)
                            || module_ext_names.contains(vname)
                            || module_intr_names.contains(vname)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("procedure `{vname}` cannot appear in COMMON"),
                            ));
                            continue;
                        }
                        if local_type_names.contains(vname) {
                            continue;
                        }
                        if !common_seen.insert(vname.clone()) {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("variable `{vname}` appears more than once in COMMON"),
                            ));
                            continue;
                        }
                        let ds = if !extra_dims_item.is_empty() {
                            Some(extra_dims_item.as_slice())
                        } else {
                            extra_dims.get(vname).map(Vec::as_slice)
                        };
                        materialize_implicit_module_var(
                            ctx,
                            &mut iface,
                            &mut var_types,
                            &mut derived_map,
                            &mut local_vars,
                            &local_consts,
                            &local_procs,
                            &f77_param_names,
                            &m.contains,
                            &module_attr_vars,
                            &module_const_non_intr,
                            &module_intr_names,
                            &module_non_var_names,
                            var_mod,
                            ext_only,
                            is_submodule,
                            vname,
                            ds,
                            false,
                            false,
                            true,
                            *span,
                        );
                        if local_vars.contains(vname)
                            && let Some((gid, needs_dims)) =
                                iface.vars.get(vname).and_then(|vsig| {
                                    vsig.global_id.map(|g| (g, vsig.ty.array.is_none()))
                                })
                        {
                            let resolved_extra = if needs_dims && !extra_dims_item.is_empty() {
                                let pscope = iface_proc_scope(
                                    &iface,
                                    Some(&module_attr_vars),
                                    Some(&module_const_non_intr),
                                    Some(&module_intr_names),
                                    Some(&module_non_var_names),
                                );
                                let env = ctx
                                    .const_env(&iface.constants, &var_types, &derived_map)
                                    .with_implicit(&iface.implicit_rules)
                                    .with_proc_scope(pscope);
                                ctx.resolve_dims(extra_dims_item, false, &env)
                            } else {
                                None
                            };
                            let vsig = iface.vars.get_mut(vname).unwrap();
                            if let Some(arr) = resolved_extra {
                                vsig.ty.array = Some(arr);
                                ctx.globals[gid.0 as usize].ty = vsig.ty.clone();
                                var_types.insert(vname.clone(), vsig.ty.clone());
                            }
                            if !validate_storage_assoc_var(
                                "COMMON",
                                vname,
                                &vsig.ty,
                                vsig.is_allocatable,
                                vsig.is_pointer,
                                false,
                                *span,
                                &mut ctx.errors,
                            ) {
                                continue;
                            }
                            let al = ctx.types.storage_align_of(&vsig.ty, false).max(1);
                            let sz = ctx.types.storage_size_of(&vsig.ty, false).max(1);
                            off = off.checked_next_multiple_of(al).unwrap_or(u64::MAX);
                            vsig.common_alias = Some((blk.name.clone(), off));
                            let g = &mut ctx.globals[gid.0 as usize];
                            g.common_alias = Some((cid, off));
                            g.is_exported = false;
                            let init_bytes = g.init_bytes.take();
                            let cb = &mut ctx.commons[cid.0 as usize];
                            merge_common_init_bytes(cb, off, sz, init_bytes, !ext_only);
                            off = off.saturating_add(sz);
                        }
                    }
                    common_offsets.insert(cid, off);
                }
            }
        }
    }

    // Collect and resolve module-level EQUIVALENCE groups after all module variables are declared.
    {
        let mut implicit_eq_names: BTreeSet<String> = BTreeSet::new();
        for decl in &m.decls {
            if let DeclStmt::Equivalence { groups, span } = decl {
                for grp in groups {
                    for item in grp {
                        if let Some(n) = body::root_var_name_pub(item) {
                            if iface.constants.contains_key(&n)
                                || local_consts.contains(&n)
                                || f77_param_names.contains(&n)
                            {
                                ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    *span,
                                    format!("PARAMETER `{n}` cannot appear in EQUIVALENCE"),
                                ));
                            } else if local_procs.contains(&n)
                                || module_ext_names.contains(&n)
                                || module_intr_names.contains(&n)
                            {
                                ctx.errors.push(FortranError::new(
                                    Phase::Sema,
                                    *span,
                                    format!("procedure `{n}` cannot appear in EQUIVALENCE"),
                                ));
                            } else if !local_type_names.contains(&n) {
                                implicit_eq_names.insert(n);
                            }
                        }
                    }
                }
            }
        }
        for vname in implicit_eq_names {
            materialize_implicit_module_var(
                ctx,
                &mut iface,
                &mut var_types,
                &mut derived_map,
                &mut local_vars,
                &local_consts,
                &local_procs,
                &f77_param_names,
                &m.contains,
                &module_attr_vars,
                &module_const_non_intr,
                &module_intr_names,
                &module_non_var_names,
                var_mod,
                ext_only,
                is_submodule,
                &vname,
                None,
                false,
                false,
                false,
                m.span,
            );
        }
        let mut parsed_groups: Vec<Vec<(String, i64)>> = Vec::new();
        let mut eq_errs: Vec<FortranError> = Vec::new();
        {
            let pscope = iface_proc_scope(
                &iface,
                Some(&module_attr_vars),
                Some(&module_const_non_intr),
                Some(&module_intr_names),
                Some(&module_non_var_names),
            );
            let env = ctx
                .const_env(&iface.constants, &var_types, &derived_map)
                .with_implicit(&iface.implicit_rules)
                .with_proc_scope(pscope);
            for decl in &m.decls {
                if let DeclStmt::Equivalence { groups, span } = decl {
                    for grp in groups {
                        let mut items = Vec::new();
                        let mut grp_ok = true;
                        for item in grp {
                            let mut var_rejected = false;
                            let entry = eval_equiv_offset(item, &env, &mut |n, _| {
                                if !local_vars.contains(n) {
                                    var_rejected = true;
                                    return None;
                                }
                                let Some(v) = iface.vars.get(n) else {
                                    var_rejected = true;
                                    return None;
                                };
                                if !validate_storage_assoc_var(
                                    "EQUIVALENCE",
                                    n,
                                    &v.ty,
                                    v.is_allocatable,
                                    v.is_pointer,
                                    false,
                                    *span,
                                    &mut eq_errs,
                                ) {
                                    grp_ok = false;
                                    var_rejected = true;
                                    return None;
                                }
                                Some((String::from(n), v.ty.clone()))
                            });
                            if let Some((vname, _, boff)) = entry {
                                items.push((vname, boff));
                            } else if !var_rejected {
                                grp_ok = false;
                                eq_errs.push(FortranError::new(
                                    Phase::Sema,
                                    item.span,
                                    String::from("invalid EQUIVALENCE object or subscript"),
                                ));
                            }
                        }
                        if grp_ok && items.len() >= 2 {
                            parsed_groups.push(items);
                        }
                    }
                }
            }
        }
        ctx.errors.extend(eq_errs);
        let safe_scope = scope_key.replace(':', "__");
        let (comps, has_conflict) = solve_equiv_components(&parsed_groups);
        if has_conflict {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                m.span,
                String::from("conflicting offsets in EQUIVALENCE"),
            ));
        }
        for (eq_idx, comp) in comps.into_iter().enumerate() {
            let common_members: Vec<(CommonId, Option<String>, u64, i64)> = comp
                .iter()
                .filter_map(|(name, rel_off)| {
                    let vsig = iface.vars.get(name)?;
                    let gid = vsig.global_id?;
                    let (cid, c_off) = ctx.globals[gid.0 as usize].common_alias?;
                    let cname = ctx.commons[cid.0 as usize].name.clone();
                    Some((cid, cname, c_off, *rel_off))
                })
                .collect();
            if let Some(&(cid, ref cname, anchor_coff, anchor_rel)) = common_members.first() {
                let mut common_ok = true;
                for &(other_cid, _, other_coff, other_rel) in &common_members[1..] {
                    if other_cid != cid {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            m.span,
                            String::from("EQUIVALENCE cannot associate different COMMON blocks"),
                        ));
                        common_ok = false;
                    } else if (other_coff as i64)
                        != (anchor_coff as i64).saturating_add(other_rel.saturating_sub(anchor_rel))
                    {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            m.span,
                            String::from("conflicting COMMON offsets in EQUIVALENCE"),
                        ));
                        common_ok = false;
                    }
                }
                if !common_ok {
                    continue;
                }
                let mut neg_ext = false;
                for (_, off) in &comp {
                    let raw_off =
                        (anchor_coff as i64).saturating_add(off.saturating_sub(anchor_rel));
                    if raw_off < 0 {
                        ctx.errors.push(FortranError::new(
                            Phase::Sema,
                            m.span,
                            String::from(
                                "EQUIVALENCE cannot extend a COMMON block before its beginning",
                            ),
                        ));
                        neg_ext = true;
                        break;
                    }
                }
                if neg_ext {
                    continue;
                }
                for (name, off) in comp {
                    let target_off =
                        (anchor_coff as i64).saturating_add(off.saturating_sub(anchor_rel)) as u64;
                    if let Some(vsig) = iface.vars.get_mut(&name)
                        && let Some(gid) = vsig.global_id
                    {
                        vsig.common_alias = Some((cname.clone(), target_off));
                        let g = &mut ctx.globals[gid.0 as usize];
                        let sz = ctx
                            .types
                            .storage_size_of(&g.ty, g.is_allocatable || g.is_pointer)
                            .max(1);
                        g.common_alias = Some((cid, target_off));
                        g.is_exported = false;
                        let init_bytes = g.init_bytes.take();
                        let cb = &mut ctx.commons[cid.0 as usize];
                        merge_common_init_bytes(cb, target_off, sz, init_bytes, !ext_only);
                    }
                }
            } else if !ext_only {
                let min_off = comp.iter().map(|(_, o)| *o).min().unwrap_or(0);
                let mut max_end = 0u64;
                let mut members: Vec<(GlobalId, u64)> = Vec::new();
                for (name, off) in comp {
                    let rel = off.saturating_sub(min_off).max(0) as u64;
                    if let Some(vsig) = iface.vars.get(&name)
                        && let Some(gid) = vsig.global_id
                    {
                        let g = &ctx.globals[gid.0 as usize];
                        let sz = ctx
                            .types
                            .storage_size_of(&g.ty, g.is_allocatable || g.is_pointer)
                            .max(1);
                        max_end = max_end.max(rel.saturating_add(sz));
                        members.push((gid, rel));
                    }
                }
                if members.len() >= 2 && max_end > 0 {
                    let cid = CommonId(ctx.commons.len() as u32);
                    let init_bytes = if max_end <= MAX_STATIC_OBJECT_BYTES {
                        let mut init_buf = alloc::vec![0u8; max_end as usize];
                        let mut any_init = false;
                        for &(gid, rel) in &members {
                            if let Some(gb) = ctx.globals[gid.0 as usize].init_bytes.take() {
                                let start = rel as usize;
                                let copy = gb.len().min(init_buf.len().saturating_sub(start));
                                init_buf[start..start + copy].copy_from_slice(&gb[..copy]);
                                any_init = true;
                            }
                        }
                        any_init.then_some(init_buf)
                    } else {
                        None
                    };
                    ctx.commons.push(HirCommonBlock {
                        id: cid,
                        name: None,
                        link_name: format!("__eqv_{safe_scope}_{eq_idx}"),
                        size: max_end,
                        align: 8,
                        init_bytes,
                    });
                    for (gid, rel) in members {
                        ctx.globals[gid.0 as usize].common_alias = Some((cid, rel));
                    }
                }
            }
        }
    }

    // Materialize implicitly-typed module variables referenced by module-level DATA statements.
    {
        let mut implicit_data_names: BTreeSet<String> = BTreeSet::new();
        for d in &m.decls {
            if let DeclStmt::Data { groups, span } = d {
                for grp in groups {
                    let mut names = BTreeSet::new();
                    body::collect_data_target_names_pub(&grp.targets, &mut names);
                    for n in names {
                        if iface.constants.contains_key(&n)
                            || local_consts.contains(&n)
                            || f77_param_names.contains(&n)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("PARAMETER `{n}` cannot appear in DATA"),
                            ));
                        } else if local_procs.contains(&n)
                            || module_ext_names.contains(&n)
                            || module_intr_names.contains(&n)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                *span,
                                format!("procedure `{n}` cannot appear in DATA"),
                            ));
                        } else if !local_type_names.contains(&n) {
                            implicit_data_names.insert(n);
                        }
                    }
                }
            }
        }
        for vname in implicit_data_names {
            materialize_implicit_module_var(
                ctx,
                &mut iface,
                &mut var_types,
                &mut derived_map,
                &mut local_vars,
                &local_consts,
                &local_procs,
                &f77_param_names,
                &m.contains,
                &module_attr_vars,
                &module_const_non_intr,
                &module_intr_names,
                &module_non_var_names,
                var_mod,
                ext_only,
                is_submodule,
                &vname,
                None,
                false,
                false,
                false,
                m.span,
            );
        }
    }

    // Apply module-level DATA statements after EQUIVALENCE so aliased members write into shared storage.
    if !ext_only {
        for d in &m.decls {
            if let DeclStmt::Data { groups, span } = d {
                for grp in groups {
                    let mut dv_errs = Vec::new();
                    let expanded = {
                        let pscope = iface_proc_scope(
                            &iface,
                            Some(&module_attr_vars),
                            Some(&module_const_non_intr),
                            Some(&module_intr_names),
                            Some(&module_non_var_names),
                        );
                        let env = ctx
                            .const_env(&iface.constants, &var_types, &derived_map)
                            .with_implicit(&iface.implicit_rules)
                            .with_proc_scope(pscope);
                        expand_data_vals(&grp.values, &env, &mut dv_errs)
                    };
                    ctx.errors.extend(dv_errs);
                    let mut vi = 0usize;
                    for tgt in &grp.targets {
                        apply_module_data_target(
                            ctx,
                            tgt,
                            &expanded,
                            &mut vi,
                            &iface,
                            &local_vars,
                            &var_types,
                            &derived_map,
                            iface_proc_scope(
                                &iface,
                                Some(&module_attr_vars),
                                Some(&module_const_non_intr),
                                Some(&module_intr_names),
                                Some(&module_non_var_names),
                            ),
                            *span,
                        );
                    }
                }
            }
        }
    }

    // Store partial module interface so `CONTAINS` subprogram headers can look up module
    // constants and derived types while computing their signatures.
    ctx.modules.insert(scope_key.clone(), iface.clone());

    // Register all `CONTAINS` module procedures.
    let mut seen_contains: BTreeSet<String> = BTreeSet::new();
    for sub in &m.contains {
        if !seen_contains.insert(sub.name.clone()) {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                sub.span,
                format!("duplicate procedure `{}` in CONTAINS", sub.name),
            ));
            continue;
        }
        if local_vars.contains(&sub.name)
            || local_consts.contains(&sub.name)
            || local_procs.contains(&sub.name)
            || module_intr_names.contains(&sub.name)
            || attr_shadowed.contains(&sub.name)
            || local_type_defs.iter().any(|(tn, _, _)| tn == &sub.name)
        {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                sub.span,
                format!(
                    "CONTAINS procedure `{}` conflicts with local entity of the same name",
                    sub.name
                ),
            ));
            continue;
        }
        let is_submod_private = is_submodule && !sub.is_module_proc;
        let proc_mod = if is_submod_private {
            &sub_link_mod
        } else {
            link_mod
        };
        let sig = if sub.is_separate_module_proc || (is_submodule && sub.is_module_proc) {
            let parent_sig = m
                .parent_module
                .as_ref()
                .and_then(|pn| ctx.modules.get(pn))
                .and_then(|pm| pm.procs.get(&sub.name))
                .filter(|p| p.is_separate_iface && !p.is_abstract)
                .cloned();
            let Some(inherited) = parent_sig else {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    sub.span,
                    format!(
                        "separate MODULE procedure `{}` requires an unimplemented matching interface in an ancestor module",
                        sub.name
                    ),
                ));
                continue;
            };
            if sub.is_separate_module_proc {
                inherited
            } else {
                let norm_bind_c = validate_bind_c_name(&sub.bind_c, sub.span, &mut ctx.errors);
                let link = module_link_name(proc_mod, &sub.name, &norm_bind_c);
                let def_sig = body::compute_subprogram_sig_with_host(
                    ctx,
                    sub,
                    Some(&scope_key),
                    None,
                    None,
                    None,
                    Some((
                        &module_const_non_intr,
                        &module_intr_names,
                        &module_non_var_names,
                    )),
                    None,
                    true,
                    false,
                    &link,
                );
                if !separate_module_proc_matches(&inherited, &def_sig, &ctx.types) {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sub.span,
                        format!(
                            "separate MODULE procedure `{}` does not match its interface in ancestor module",
                            sub.name
                        ),
                    ));
                    continue;
                }
                def_sig
            }
        } else {
            let norm_bind_c = validate_bind_c_name(&sub.bind_c, sub.span, &mut ctx.errors);
            let link = module_link_name(proc_mod, &sub.name, &norm_bind_c);
            body::compute_subprogram_sig_with_host(
                ctx,
                sub,
                Some(&scope_key),
                None,
                None,
                None,
                Some((
                    &module_const_non_intr,
                    &module_intr_names,
                    &module_non_var_names,
                )),
                None,
                true,
                false,
                &link,
            )
        };
        let mut stub = HirProc::new_stub(
            sub.name.clone(),
            sig.link_name.clone(),
            sig.kind,
            sig.ret_type.clone(),
            !ext_only && !is_submod_private,
            ext_only,
            sub.span,
        );
        stub.end_label = sub.end_label;
        stub.source_file = u_idx as u32;
        let pid = ctx.alloc_proc_id(stub);
        let mut full_sig = sig;
        full_sig.proc_id = Some(pid);
        full_sig.is_separate_iface = false;
        let keep_gen = decls_have_generic_name(&m.decls, &sub.name)
            || (sub.is_module_proc && is_submodule && iface.generics.contains_key(&sub.name));
        shadow_iface_entity_with(
            &mut iface,
            &mut derived_map,
            &mut var_types,
            &sub.name,
            keep_gen,
        );
        iface.procs.insert(sub.name.clone(), full_sig.clone());
        if sub.is_module_proc && is_submodule {
            patch_separate_proc_id(&mut iface, &sub.name, &full_sig.link_name, pid);
        }
        if let Some(ref parent) = m.parent_module
            && sub.is_module_proc
            && let Some(pm) = ctx.modules.get_mut(parent)
        {
            patch_separate_proc_id(pm, &sub.name, &full_sig.link_name, pid);
        }
        jobs.push((u_idx, ext_only, scope_key.clone(), sub, pid));
    }

    // Refresh module snapshot so `MODULE SUBROUTINE/FUNCTION` interface bodies see `CONTAINS`
    // procedures (and in submodules, shadowed parent entities).
    ctx.modules.insert(scope_key.clone(), iface.clone());

    // Process `INTERFACE` blocks in two passes so forward-referenced `MODULE SUBROUTINE/FUNCTION`
    // interface bodies are visible to `MODULE PROCEDURE` lists in earlier generic interfaces.
    let mod_iface_hints = body::collect_scope_proc_hints(
        &iface.procs,
        &m.decls,
        &ptr_set,
        &BTreeSet::new(),
        is_submodule,
        &use_imported_names,
    );
    let mut iface_bodies_per_decl: Vec<Vec<ModuleProcSig>> = Vec::new();
    let mut seen_iface_bodies: BTreeSet<String> = BTreeSet::new();
    for d in &m.decls {
        let mut body_sigs = Vec::new();
        if let DeclStmt::Interface(ib) = d {
            for sub in &ib.bodies {
                if ib.is_abstract && sub.is_module_proc {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sub.span,
                        format!(
                            "ABSTRACT INTERFACE body `{}` cannot have the MODULE prefix",
                            sub.name
                        ),
                    ));
                    continue;
                }
                if !seen_iface_bodies.insert(sub.name.clone())
                    || seen_contains.contains(&sub.name)
                    || local_vars.contains(&sub.name)
                    || local_consts.contains(&sub.name)
                    || local_proc_decls.contains(&sub.name)
                    || module_ext_names.contains(&sub.name)
                    || module_intr_names.contains(&sub.name)
                    || attr_shadowed.contains(&sub.name)
                    || local_type_defs.iter().any(|(tn, _, _)| tn == &sub.name)
                {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        sub.span,
                        format!(
                            "INTERFACE body `{}` conflicts with local entity or CONTAINS procedure of the same name",
                            sub.name
                        ),
                    ));
                    continue;
                }
                let norm_bind_c = validate_bind_c_name(&sub.bind_c, sub.span, &mut ctx.errors);
                let link = if sub.is_module_proc {
                    module_link_name(link_mod, &sub.name, &norm_bind_c)
                } else {
                    external_link_name(&sub.name, &norm_bind_c)
                };
                let mut sig = body::compute_subprogram_sig_with_host(
                    ctx,
                    sub,
                    Some(&scope_key),
                    None,
                    None,
                    Some(&mod_iface_hints),
                    sub.is_module_proc.then_some((
                        &module_const_non_intr,
                        &module_intr_names,
                        &module_non_var_names,
                    )),
                    None,
                    sub.is_module_proc,
                    true,
                    &link,
                );
                sig.is_abstract = ib.is_abstract;
                sig.is_separate_iface = sub.is_module_proc && !ib.is_abstract;
                shadow_iface_entity_with(
                    &mut iface,
                    &mut derived_map,
                    &mut var_types,
                    &sub.name,
                    !ib.is_abstract && decls_have_generic_name(&m.decls, &sub.name),
                );
                iface.procs.insert(sub.name.clone(), sig.clone());
                body_sigs.push(sig);
            }
        }
        iface_bodies_per_decl.push(body_sigs);
    }
    // Shadow parent-module ABSTRACT INTERFACEs in a SUBMODULE before resolving `PROCEDURE(name)`
    // when a submodule non-abstract generic INTERFACE declares the same name.
    if is_submodule {
        for d in &m.decls {
            if let DeclStmt::Interface(ib) = d
                && !ib.is_abstract
                && let Some(GenericSpec::Name(gname)) = &ib.spec
                && iface.procs.get(gname).is_some_and(|p| p.is_abstract)
                && !seen_iface_bodies.contains(gname)
                && !use_imported_names.contains(gname)
            {
                iface.procs.remove(gname);
            }
        }
    }
    // Bind explicit interface signatures onto module `PROCEDURE(...)` declarations (pointer and non-pointer)
    // before resolving generic/operator/assignment `INTERFACE` member lists so `PROCEDURE :: p` resolves.
    for d in &m.decls {
        if let DeclStmt::Procedure {
            interface,
            ret_type,
            attrs,
            entities,
            span,
        } = d
        {
            let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
            let bind_c = attrs.iter().find_map(|a| match a {
                AttrSpec::BindC(n) => Some(n.clone()),
                _ => None,
            });
            let pscope = iface_proc_scope(
                &iface,
                Some(&module_attr_vars),
                Some(&module_const_non_intr),
                Some(&module_intr_names),
                Some(&module_non_var_names),
            );
            let (iface_sig, explicit_ret) = resolve_procedure_decl_sig(
                ctx,
                interface.as_deref(),
                ret_type.as_ref(),
                &iface.procs,
                &iface.constants,
                &var_types,
                &derived_map,
                &iface.implicit_rules,
                pscope,
                true,
                *span,
            );
            for ent in entities {
                let eff_ptr = is_ptr || ptr_set.contains(&ent.name);
                if eff_ptr && iface_sig.as_ref().is_some_and(|s| s.is_elemental) {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        ent.span,
                        format!(
                            "procedure pointer `{}` cannot have an ELEMENTAL interface",
                            ent.name
                        ),
                    ));
                }
                let bound_sig = bind_procedure_decl_sig(
                    &ent.name,
                    eff_ptr,
                    eff_ptr,
                    &bind_c,
                    iface_sig.as_ref(),
                    explicit_ret.as_ref(),
                );
                if !eff_ptr {
                    let implicit_ret = bound_sig
                        .is_none()
                        .then(|| body::implicit_type_of(&iface.implicit_rules, &ent.name))
                        .flatten();
                    iface.external_names.insert(
                        ent.name.clone(),
                        ExternalNameInfo::fixed(ent.name.clone(), implicit_ret),
                    );
                }
                if let Some(sig) = bound_sig {
                    iface.procs.insert(ent.name.clone(), sig);
                }
            }
        }
    }

    for (d, body_sigs) in m.decls.iter().zip(iface_bodies_per_decl) {
        if let DeclStmt::Interface(ib) = d {
            let members = collect_interface_members(
                ib,
                body_sigs,
                &iface.procs,
                |mp| iface.vars.get(mp).is_some_and(|v| v.is_pointer) || ptr_set.contains(mp),
                &mut ctx.errors,
            );
            if !ib.is_abstract
                && let Some(spec) = &ib.spec
            {
                match spec {
                    GenericSpec::Name(gname) => {
                        if local_vars.contains(gname)
                            || local_consts.contains(gname)
                            || f77_param_names.contains(gname)
                            || attr_shadowed.contains(gname)
                            || iface.procs.get(gname).is_some_and(|p| p.is_abstract)
                        {
                            ctx.errors.push(FortranError::new(
                                Phase::Sema,
                                ib.span,
                                format!(
                                    "generic INTERFACE `{gname}` conflicts with local entity or ABSTRACT INTERFACE of the same name"
                                ),
                            ));
                            continue;
                        }
                        iface.constants.remove(gname);
                        iface.vars.remove(gname);
                        iface
                            .generics
                            .entry(gname.clone())
                            .or_default()
                            .extend(members);
                    }
                    GenericSpec::Operator(op) => {
                        let valid = filter_operator_members(op, members, ib.span, &mut ctx.errors);
                        iface.operators.entry(op.clone()).or_default().extend(valid);
                    }
                    GenericSpec::Assignment => {
                        let valid = filter_assignment_members(members, ib.span, &mut ctx.errors);
                        iface.assignments.extend(valid);
                    }
                }
            }
        }
    }

    // Record private names (while keeping all names in `iface` so internal module procs see them,
    // external `USE` filters against `private_names`).
    if default_private {
        for k in iface
            .constants
            .keys()
            .chain(iface.vars.keys())
            .chain(iface.procs.keys())
            .chain(iface.generics.keys())
            .chain(iface.derived_types.keys())
            .chain(iface.external_names.keys())
            .chain(iface.intrinsic_names.keys())
        {
            if !explicit_public.contains(k) {
                iface.private_names.insert(k.clone());
            }
        }
        for op in iface.operators.keys() {
            let key = op_access_key(op);
            if !explicit_public.contains(&key) {
                iface.private_names.insert(key);
            }
        }
        if !iface.assignments.is_empty() && !explicit_public.contains(ASSIGN_ACCESS_KEY) {
            iface.private_names.insert(String::from(ASSIGN_ACCESS_KEY));
        }
    }
    for priv_name in explicit_private {
        iface.private_names.insert(priv_name);
    }

    // Ensure every derived type referenced by this module interface (e.g. via `USE m, ONLY: f`
    // where `f` uses a type not listed in `ONLY`) is stored as a private dependency type so
    // `.mod` serialization always remains self-contained.
    attach_referenced_derived_deps(&mut iface, &ctx.types);

    ctx.modules.insert(scope_key, iface);
    if !ext_only && m.parent_module.is_none() {
        ctx.emitted_modules.push(m.name.clone());
    }
}

pub(crate) fn decls_have_generic_name(decls: &[DeclStmt], name: &str) -> bool {
    decls.iter().any(|d| {
        matches!(
            d,
            DeclStmt::Interface(ib)
                if !ib.is_abstract
                    && matches!(&ib.spec, Some(GenericSpec::Name(g)) if g == name)
        )
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_procedure_decl_sig(
    ctx: &mut SemaCtx,
    interface: Option<&str>,
    ret_type: Option<&TypeSpec>,
    visible_procs: &BTreeMap<String, ModuleProcSig>,
    constants: &BTreeMap<String, ConstVal>,
    var_types: &BTreeMap<String, FType>,
    derived_map: &BTreeMap<String, DerivedId>,
    implicit: &BTreeMap<u8, BaseType>,
    proc_scope: ConstProcScope<'_>,
    forbid_dynamic_char: bool,
    span: super::span::Span,
) -> (Option<ModuleProcSig>, Option<FType>) {
    if let Some(iname) = interface {
        match visible_procs.get(iname) {
            Some(sig) if sig.has_explicit_interface => {
                return (Some(sig.clone()), Some(sig.ret_type.clone()));
            }
            _ => {
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("unknown or implicit PROCEDURE interface `{iname}`"),
                ));
                return (None, None);
            }
        }
    }
    let explicit_ret = ret_type.and_then(|ts| {
        let env = ctx
            .const_env(constants, var_types, derived_map)
            .with_implicit(implicit)
            .with_proc_scope(proc_scope);
        match ctx.resolve_type_spec(ts, &env, span) {
            Ok(bt) => {
                let bad_char = if forbid_dynamic_char {
                    matches!(bt, BaseType::Character(CharLen::Deferred | CharLen::Dynamic))
                } else {
                    matches!(bt, BaseType::Character(CharLen::Deferred))
                };
                if bad_char {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        String::from(if forbid_dynamic_char {
                            "PROCEDURE declaration cannot have deferred or non-constant CHARACTER length"
                        } else {
                            "PROCEDURE declaration cannot have deferred CHARACTER length"
                        }),
                    ));
                    None
                } else {
                    Some(FType::scalar(bt))
                }
            }
            Err(e) => {
                ctx.errors.push(e);
                None
            }
        }
    });
    (None, explicit_ret)
}

pub(crate) fn collect_interface_members(
    ib: &InterfaceBlock,
    body_sigs: Vec<ModuleProcSig>,
    visible_procs: &BTreeMap<String, ModuleProcSig>,
    is_proc_ptr: impl Fn(&str) -> bool,
    errors: &mut Vec<FortranError>,
) -> Vec<ModuleProcSig> {
    if ib.is_abstract && ib.spec.is_some() {
        errors.push(FortranError::new(
            Phase::Sema,
            ib.span,
            String::from("ABSTRACT INTERFACE cannot have a generic specification"),
        ));
    }
    if (ib.spec.is_none() || ib.is_abstract) && !ib.module_procedures.is_empty() {
        errors.push(FortranError::new(
            Phase::Sema,
            ib.span,
            String::from(
                "MODULE PROCEDURE / PROCEDURE statement is only allowed in a generic INTERFACE",
            ),
        ));
    }
    let mut members = Vec::new();
    if ib.spec.is_some() && !ib.is_abstract {
        for mp in &ib.module_procedures {
            if is_proc_ptr(mp) {
                errors.push(FortranError::new(
                    Phase::Sema,
                    ib.span,
                    format!(
                        "procedure pointer or dummy procedure `{mp}` cannot appear in generic INTERFACE"
                    ),
                ));
                continue;
            }
            if let Some(p) = visible_procs.get(mp)
                && p.has_explicit_interface
                && !p.is_abstract
            {
                members.push(p.clone());
            } else {
                errors.push(FortranError::new(
                    Phase::Sema,
                    ib.span,
                    format!(
                        "generic INTERFACE member `{mp}` must be a procedure with an explicit interface"
                    ),
                ));
            }
        }
    }
    members.extend(body_sigs);
    members
}

pub(crate) fn filter_operator_members(
    op: &str,
    members: Vec<ModuleProcSig>,
    span: super::span::Span,
    errors: &mut Vec<FortranError>,
) -> Vec<ModuleProcSig> {
    let mut valid = Vec::with_capacity(members.len());
    for sig in members {
        if operator_sig_valid(op, &sig) {
            valid.push(sig);
        } else {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!(
                    "INTERFACE OPERATOR({op}) member `{}` must be a FUNCTION with valid operator arity",
                    sig.name
                ),
            ));
        }
    }
    valid
}

pub(crate) fn filter_assignment_members(
    members: Vec<ModuleProcSig>,
    span: super::span::Span,
    errors: &mut Vec<FortranError>,
) -> Vec<ModuleProcSig> {
    let mut valid = Vec::with_capacity(members.len());
    for sig in members {
        if assignment_sig_valid(&sig) {
            valid.push(sig);
        } else {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!(
                    "INTERFACE ASSIGNMENT(=) member `{}` must be a 2-argument SUBROUTINE",
                    sig.name
                ),
            ));
        }
    }
    valid
}

/// Bind a `PROCEDURE(iface)` / `PROCEDURE(type)` entity to a [`ModuleProcSig`],
/// inheriting `BIND(C)` from `iface_sig` when the entity omits an explicit `BIND(C)`.
pub(crate) fn bind_procedure_decl_sig(
    ent_name: &str,
    is_ptr: bool,
    forbid_elemental: bool,
    bind_c: &Option<Option<String>>,
    iface_sig: Option<&ModuleProcSig>,
    explicit_ret: Option<&FType>,
) -> Option<ModuleProcSig> {
    if let Some(base_sig) = iface_sig {
        let mut sig = base_sig.clone();
        if sig.kind == SubprogramKind::Function && sig.result_name.is_none() {
            sig.result_name = Some(base_sig.name.clone());
        }
        sig.name = String::from(ent_name);
        sig.proc_id = None;
        sig.is_abstract = false;
        sig.is_separate_iface = false;
        if forbid_elemental {
            sig.is_elemental = false;
        }
        if is_ptr {
            sig.link_name = String::from(ent_name);
            if bind_c.is_some() {
                sig.bind_c = true;
            }
        } else {
            let eff_bind_c = bind_c.clone().or_else(|| sig.bind_c.then_some(None));
            sig.link_name = external_link_name(ent_name, &eff_bind_c);
            sig.bind_c = eff_bind_c.is_some();
        }
        Some(sig)
    } else if let Some(rt) = explicit_ret {
        let link_name = if is_ptr {
            String::from(ent_name)
        } else {
            external_link_name(ent_name, bind_c)
        };
        Some(ModuleProcSig {
            name: String::from(ent_name),
            link_name,
            kind: SubprogramKind::Function,
            result_name: None,
            ret_type: rt.clone(),
            params: Vec::new(),
            is_elemental: false,
            bind_c: bind_c.is_some(),
            has_explicit_interface: false,
            is_same_file_implicit: false,
            is_abstract: false,
            is_separate_iface: false,
            ret_is_pointer: false,
            ret_is_allocatable: false,
            proc_id: None,
            param_dim_specs: BTreeMap::new(),
            param_char_lens: BTreeMap::new(),
        })
    } else if !is_ptr && bind_c.is_some() {
        Some(ModuleProcSig {
            name: String::from(ent_name),
            link_name: external_link_name(ent_name, bind_c),
            kind: SubprogramKind::Subroutine,
            result_name: None,
            ret_type: FType::scalar(BaseType::Void),
            params: Vec::new(),
            is_elemental: false,
            bind_c: true,
            has_explicit_interface: false,
            is_same_file_implicit: false,
            is_abstract: false,
            is_separate_iface: false,
            ret_is_pointer: false,
            ret_is_allocatable: false,
            proc_id: None,
            param_dim_specs: BTreeMap::new(),
            param_char_lens: BTreeMap::new(),
        })
    } else {
        None
    }
}

fn attach_referenced_derived_deps(iface: &mut ModuleInterface, types: &TypeTable) {
    let existing: BTreeSet<DerivedId> = iface.derived_types.values().map(|dt| dt.id).collect();
    let ids = super::modfile::collect_interface_derived_ids(iface, false, Some(types));
    for did in ids {
        if !existing.contains(&did)
            && let Some(dt) = types.try_get_derived(did)
        {
            let key = format!("__dep_{}", did.0);
            iface.derived_types.insert(key.clone(), dt.clone());
            iface.private_names.insert(key);
        }
    }
}

pub(crate) fn merge_common_init_bytes(
    cb: &mut HirCommonBlock,
    off: u64,
    sz: u64,
    init_bytes: Option<Vec<u8>>,
    allow_init: bool,
) {
    let end = off.saturating_add(sz);
    if end > cb.size {
        cb.size = end;
    }
    if allow_init
        && cb.size <= MAX_STATIC_OBJECT_BYTES
        && let Some(ib) = init_bytes
    {
        let total = cb.size.max(1) as usize;
        let buf = cb.init_bytes.get_or_insert_with(|| alloc::vec![0u8; total]);
        if buf.len() < total {
            buf.resize(total, 0);
        }
        let start = off as usize;
        let n = ib.len().min(buf.len().saturating_sub(start));
        buf[start..start + n].copy_from_slice(&ib[..n]);
    }
}

fn eval_equiv_offset_inner<K, F>(
    expr: &Expr,
    env: &ConstEnv<'_>,
    resolve_var: &mut F,
) -> Option<(K, FType, i64, bool)>
where
    F: FnMut(&str, super::span::Span) -> Option<(K, FType)>,
{
    match &expr.kind {
        ExprKind::Var(name) => {
            let (k, ty) = resolve_var(name, expr.span)?;
            Some((k, ty, 0, false))
        }
        ExprKind::CallOrIndex { base, args } => {
            let (k, bty, boff, is_sub) = eval_equiv_offset_inner(base, env, resolve_var)?;
            if is_sub {
                return None;
            }
            if let Some((sub_off, w)) = const_char_substring_range(&bty, args, env) {
                if w == 0 {
                    return None;
                }
                let off = boff.checked_add(i64::try_from(sub_off).ok()?)?;
                Some((k, FType::scalar(bty.base), off, true))
            } else if let Some(eoff) = const_array_byte_offset(&bty, args, env, env.types) {
                let off = boff.checked_add(eoff)?;
                Some((k, FType::scalar(bty.base), off, false))
            } else {
                None
            }
        }
        ExprKind::Substring { base, start, end } => {
            let (k, bty, boff, is_sub) = eval_equiv_offset_inner(base, env, resolve_var)?;
            if is_sub {
                return None;
            }
            let tri = [CallArg::Triplet {
                start: start.clone(),
                end: end.clone(),
                stride: None,
            }];
            let (sub_off, w) = const_char_substring_range(&bty, &tri, env)?;
            if w == 0 {
                return None;
            }
            let off = boff.checked_add(i64::try_from(sub_off).ok()?)?;
            Some((k, FType::scalar(bty.base), off, true))
        }
        _ => None,
    }
}

pub(crate) fn eval_equiv_offset<K, F>(
    expr: &Expr,
    env: &ConstEnv<'_>,
    resolve_var: &mut F,
) -> Option<(K, FType, i64)>
where
    F: FnMut(&str, super::span::Span) -> Option<(K, FType)>,
{
    let (k, ty, off, _) = eval_equiv_offset_inner(expr, env, resolve_var)?;
    Some((k, ty, off))
}

/// Shared `USE` import visitor dispatching `(local, remote)` names, operators, and assignments.
pub(crate) fn visit_use_imports<FName, FOp, FAssign>(
    src: &ModuleInterface,
    u: Option<&UseStmt>,
    include_private: bool,
    mut on_name: FName,
    mut on_op: FOp,
    mut on_assign: FAssign,
) where
    FName: FnMut(&str, &str),
    FOp: FnMut(&str, &[ModuleProcSig]),
    FAssign: FnMut(&[ModuleProcSig]),
{
    let mut emit_name = |local: &str, remote: &str| {
        if include_private || !src.private_names.contains(remote) {
            on_name(local, remote);
        }
    };
    match u {
        Some(us) if us.only => {
            for item in &us.items {
                match item {
                    UseItem::Rename { local, remote } => emit_name(local, remote),
                    UseItem::Generic(GenericSpec::Operator(op)) => {
                        if (include_private || !src.private_names.contains(&op_access_key(op)))
                            && let Some(list) = src.operators.get(op)
                        {
                            on_op(op, list);
                        }
                    }
                    UseItem::Generic(GenericSpec::Assignment) => {
                        if include_private || !src.private_names.contains(ASSIGN_ACCESS_KEY) {
                            on_assign(&src.assignments);
                        }
                    }
                    UseItem::Generic(GenericSpec::Name(n)) => emit_name(n, n),
                }
            }
        }
        _ => {
            let mut renames: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
            if let Some(us) = u {
                for item in &us.items {
                    if let UseItem::Rename { local, remote } = item {
                        renames
                            .entry(remote.as_str())
                            .or_default()
                            .push(local.as_str());
                    }
                }
            }
            let mut visited: BTreeSet<&str> = BTreeSet::new();
            for k in src
                .constants
                .keys()
                .chain(src.derived_types.keys())
                .chain(src.vars.keys())
                .chain(src.procs.keys())
                .chain(src.generics.keys())
                .chain(src.external_names.keys())
                .chain(src.intrinsic_names.keys())
            {
                if visited.insert(k.as_str()) {
                    if let Some(locals) = renames.get(k.as_str()) {
                        for &local in locals {
                            emit_name(local, k);
                        }
                    } else {
                        emit_name(k, k);
                    }
                }
            }
            for (op, list) in &src.operators {
                if include_private || !src.private_names.contains(&op_access_key(op)) {
                    on_op(op, list);
                }
            }
            if !src.assignments.is_empty()
                && (include_private || !src.private_names.contains(ASSIGN_ACCESS_KEY))
            {
                on_assign(&src.assignments);
            }
        }
    }
}

fn shadow_iface_entity(
    iface: &mut ModuleInterface,
    derived_map: &mut BTreeMap<String, DerivedId>,
    var_types: &mut BTreeMap<String, FType>,
    name: &str,
) {
    shadow_iface_entity_with(iface, derived_map, var_types, name, false);
}

fn shadow_iface_entity_with(
    iface: &mut ModuleInterface,
    derived_map: &mut BTreeMap<String, DerivedId>,
    var_types: &mut BTreeMap<String, FType>,
    name: &str,
    keep_generic: bool,
) {
    iface.constants.remove(name);
    iface.derived_types.remove(name);
    iface.vars.remove(name);
    iface.procs.remove(name);
    iface.external_names.remove(name);
    iface.intrinsic_names.remove(name);
    if !keep_generic {
        iface.generics.remove(name);
    }
    derived_map.remove(name);
    var_types.remove(name);
}

fn patch_separate_proc_id(target: &mut ModuleInterface, name: &str, link_name: &str, pid: ProcId) {
    if let Some(ps) = target.procs.get_mut(name)
        && ps.link_name == link_name
        && ps.is_separate_iface
    {
        ps.proc_id = Some(pid);
        ps.is_separate_iface = false;
    }
    for list in target
        .generics
        .values_mut()
        .chain(target.operators.values_mut())
    {
        for ps in list.iter_mut() {
            if ps.link_name == link_name && ps.proc_id.is_none() {
                ps.proc_id = Some(pid);
                ps.is_separate_iface = false;
            }
        }
    }
    for ps in &mut target.assignments {
        if ps.link_name == link_name && ps.proc_id.is_none() {
            ps.proc_id = Some(pid);
            ps.is_separate_iface = false;
        }
    }
}

fn ftype_matches_separate_iface(iface: &FType, def: &FType, types: &TypeTable) -> bool {
    let base_ok = match (iface.base, def.base) {
        (BaseType::Derived(a), BaseType::Derived(b)) => types.derived_types_compatible(a, b),
        (BaseType::Character(ca), BaseType::Character(cb)) => match (ca, cb) {
            (CharLen::Const(la), CharLen::Const(lb)) => la == lb,
            (CharLen::Assumed, CharLen::Assumed) | (CharLen::Deferred, CharLen::Deferred) => true,
            (CharLen::Dynamic, CharLen::Dynamic | CharLen::Const(_))
            | (CharLen::Const(_), CharLen::Dynamic) => true,
            _ => false,
        },
        (a, b) => a == b,
    };
    if !base_ok {
        return false;
    }
    match (&iface.array, &def.array) {
        (None, None) => true,
        (Some(ia), Some(da)) => {
            ia.dims.len() == da.dims.len()
                && ia.kind == da.kind
                && ia.dims.iter().zip(da.dims.iter()).all(|(id, dd)| {
                    match (id.const_extent(), dd.const_extent()) {
                        (Some(ie), Some(de)) => ie == de,
                        _ => true,
                    }
                })
        }
        _ => false,
    }
}

fn separate_module_proc_matches(
    iface: &ModuleProcSig,
    def: &ModuleProcSig,
    types: &TypeTable,
) -> bool {
    if iface.kind != def.kind
        || iface.is_elemental != def.is_elemental
        || iface.bind_c != def.bind_c
        || iface.link_name != def.link_name
        || iface.ret_is_pointer != def.ret_is_pointer
        || iface.ret_is_allocatable != def.ret_is_allocatable
        || !ftype_matches_separate_iface(&iface.ret_type, &def.ret_type, types)
        || iface.params.len() != def.params.len()
    {
        return false;
    }
    iface.params.iter().zip(def.params.iter()).all(|(ip, dp)| {
        ip.is_alt_return == dp.is_alt_return
            && (ip.is_alt_return
                || (ip.name == dp.name
                    && ip.intent == dp.intent
                    && ip.is_optional == dp.is_optional
                    && ip.is_value == dp.is_value
                    && ip.is_allocatable == dp.is_allocatable
                    && ip.is_pointer == dp.is_pointer
                    && ftype_matches_separate_iface(&ip.ty, &dp.ty, types)))
    })
}

/// Entity maps to clear when a `USE` statement imports a local name.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct UseClearMask {
    pub consts: bool,
    pub vars: bool,
    pub var_types: bool,
    pub procs: bool,
    pub derived: bool,
    pub generics: bool,
}

/// Compute which local entity maps must be cleared on a `USE` import while preserving
/// F2003 derived-type + generic-constructor and specific + generic coexistence.
pub(crate) fn compute_use_clear_mask(
    first_import: bool,
    has_c: bool,
    has_dt: bool,
    has_v: bool,
    has_p: bool,
    has_g: bool,
) -> UseClearMask {
    if !(has_c || has_dt || has_v || has_p || has_g) {
        return UseClearMask::default();
    }
    if first_import {
        UseClearMask {
            consts: !has_c,
            vars: !has_v,
            var_types: !has_v,
            procs: !has_p,
            derived: !has_dt,
            generics: !has_g,
        }
    } else {
        UseClearMask {
            consts: !has_c && (has_v || has_p || has_dt || has_g),
            vars: !has_v && (has_c || has_p || has_dt || has_g),
            var_types: !has_v && (has_c || has_p || has_dt || has_g),
            procs: !has_p && (has_c || has_v || has_dt),
            derived: !has_dt && (has_c || has_v || has_p),
            generics: !has_g && (has_c || has_v),
        }
    }
}

fn import_use_into_module(
    ctx: &mut SemaCtx,
    u: &UseStmt,
    dst: &mut ModuleInterface,
    derived_map: &mut BTreeMap<String, DerivedId>,
    var_types: &mut BTreeMap<String, FType>,
    use_imported_names: &mut BTreeSet<String>,
) {
    let Some(src) = ctx.modules.get(&u.module_name).cloned() else {
        ctx.errors.push(FortranError::new(
            Phase::Sema,
            u.span,
            format!("cannot find module `{}`", u.module_name),
        ));
        return;
    };
    let ModuleInterface {
        constants: dst_constants,
        derived_types: dst_derived_types,
        vars: dst_vars,
        procs: dst_procs,
        generics: dst_generics,
        operators: dst_operators,
        assignments: dst_assignments,
        external_names: dst_external_names,
        intrinsic_names: dst_intrinsic_names,
        ..
    } = dst;
    visit_use_imports(
        &src,
        Some(u),
        false,
        |local, remote| {
            let has_c = src.constants.contains_key(remote);
            let has_dt = src.derived_types.contains_key(remote);
            let has_v = src.vars.contains_key(remote);
            let ext_info = src.external_names.get(remote).cloned();
            let intr_target = src.intrinsic_names.get(remote).cloned();
            let proc_sig = src.procs.get(remote);
            let has_p = proc_sig.is_some() || ext_info.is_some() || intr_target.is_some();
            let has_g = src.generics.contains_key(remote);
            let first = (has_c || has_dt || has_v || has_p || has_g)
                && use_imported_names.insert(String::from(local));
            let clr = compute_use_clear_mask(first, has_c, has_dt, has_v, has_p, has_g);
            let prev_is_abstract = dst_procs.get(local).is_some_and(|p| p.is_abstract);
            if clr.consts {
                dst_constants.remove(local);
            }
            if clr.vars {
                dst_vars.remove(local);
            }
            if clr.var_types {
                var_types.remove(local);
            }
            if clr.procs || has_p {
                dst_procs.remove(local);
                dst_external_names.remove(local);
                dst_intrinsic_names.remove(local);
            }
            if clr.derived {
                dst_derived_types.remove(local);
                derived_map.remove(local);
            }
            if clr.generics {
                dst_generics.remove(local);
            }
            if has_g && prev_is_abstract {
                if !first {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        u.span,
                        format!(
                            "USE-associated generic INTERFACE `{local}` conflicts with ABSTRACT INTERFACE of the same name"
                        ),
                    ));
                }
                if !has_p {
                    dst_procs.remove(local);
                }
            }
            if proc_sig.is_some_and(|p| p.is_abstract) && dst_generics.contains_key(local) {
                if !first {
                    ctx.errors.push(FortranError::new(
                        Phase::Sema,
                        u.span,
                        format!(
                            "USE-associated ABSTRACT INTERFACE `{local}` conflicts with generic INTERFACE of the same name"
                        ),
                    ));
                }
                dst_generics.remove(local);
            }
            if let Some(c) = src.constants.get(remote) {
                dst_constants.insert(String::from(local), c.clone());
            }
            if let Some(dt) = src.derived_types.get(remote) {
                dst_derived_types.insert(String::from(local), dt.clone());
                derived_map.insert(String::from(local), dt.id);
            }
            if let Some(v) = src.vars.get(remote) {
                dst_vars.insert(String::from(local), v.clone());
                var_types.insert(String::from(local), v.ty.clone());
            }
            if let Some(p) = proc_sig {
                let mut pc = p.clone();
                pc.is_separate_iface = false;
                dst_procs.insert(String::from(local), pc);
            }
            if let Some(info) = ext_info {
                dst_external_names.insert(String::from(local), info);
                dst_intrinsic_names.remove(local);
            }
            if let Some(target) = intr_target {
                dst_intrinsic_names.insert(String::from(local), target);
                dst_external_names.remove(local);
            }
            if let Some(g) = src.generics.get(remote) {
                dst_generics
                    .entry(String::from(local))
                    .or_default()
                    .extend(g.clone());
            }
        },
        |op, list| {
            dst_operators
                .entry(String::from(op))
                .or_default()
                .extend(list.iter().cloned());
        },
        |assigns| dst_assignments.extend(assigns.iter().cloned()),
    );
}

pub(crate) fn check_derived_group_layout(
    ctx: &mut SemaCtx,
    group: &[(DerivedId, super::span::Span)],
) {
    let ids: Vec<DerivedId> = group.iter().map(|&(id, _)| id).collect();
    let cyclic = ctx.types.value_cycle_nodes(&ids);
    for &(did, span) in group {
        if cyclic.contains(&did) {
            let name = ctx.types.get_derived(did).name.clone();
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("derived type `{name}` recursively contains itself by value"),
            ));
        } else {
            let dt = ctx.types.get_derived(did);
            if dt.size > MAX_STATIC_OBJECT_BYTES {
                let name = dt.name.clone();
                ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    span,
                    format!("derived type `{name}` size exceeds limit"),
                ));
            }
        }
    }
}

pub(crate) fn check_entity_init_valid(
    name: &str,
    span: super::span::Span,
    init: &EntityInit,
    is_alloc: bool,
    is_ptr: bool,
    errors: &mut Vec<FortranError>,
) -> bool {
    match init {
        EntityInit::Value(_) | EntityInit::DataVals(_) if is_alloc || is_ptr => {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("invalid value initializer for pointer/allocatable entity `{name}`"),
            ));
            false
        }
        EntityInit::Pointer(_) if is_alloc || !is_ptr => {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("pointer initializer `=>` requires POINTER attribute on `{name}`"),
            ));
            false
        }
        _ => true,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn populate_derived_type(
    ctx: &mut SemaCtx,
    did: DerivedId,
    td: &DerivedTypeDef,
    constants: &BTreeMap<String, ConstVal>,
    var_types: &BTreeMap<String, FType>,
    derived_map: &BTreeMap<String, DerivedId>,
    implicit: Option<&BTreeMap<u8, BaseType>>,
    proc_scope: ConstProcScope<'_>,
    emit_errors: bool,
) {
    let mut fields = Vec::new();
    let mut seen_fields: BTreeSet<String> = BTreeSet::new();
    let mut type_errs: Vec<FortranError> = Vec::new();
    if td.bind_c && td.is_sequence {
        type_errs.push(FortranError::new(
            Phase::Sema,
            td.span,
            format!(
                "derived type `{}` cannot have both BIND(C) and SEQUENCE",
                td.name
            ),
        ));
    }
    {
        let mut env = ctx
            .const_env(constants, var_types, derived_map)
            .with_proc_scope(proc_scope);
        if let Some(imp) = implicit {
            env = env.with_implicit(imp);
        }
        for comp in &td.components {
            if let DeclStmt::TypeDecl {
                ty,
                attrs,
                entities,
                span,
            } = comp
            {
                let is_alloc = attrs.iter().any(|a| matches!(a, AttrSpec::Allocatable));
                let is_ptr = attrs.iter().any(|a| matches!(a, AttrSpec::Pointer));
                let is_contig = attrs.iter().any(|a| matches!(a, AttrSpec::Contiguous));
                for a in attrs {
                    if !matches!(
                        a,
                        AttrSpec::Dimension(_)
                            | AttrSpec::Allocatable
                            | AttrSpec::Pointer
                            | AttrSpec::Public
                            | AttrSpec::Private
                            | AttrSpec::Contiguous
                    ) {
                        type_errs.push(FortranError::new(
                            Phase::Sema,
                            *span,
                            format!(
                                "invalid attribute on component of derived type `{}`",
                                td.name
                            ),
                        ));
                    }
                }
                let attr_dims: Option<&[DimSpec]> = attrs.iter().find_map(|a| match a {
                    AttrSpec::Dimension(ds) => Some(ds.as_slice()),
                    _ => None,
                });
                let base = match ctx.resolve_type_spec(ty, &env, *span) {
                    Ok(bt) => bt,
                    Err(e) => {
                        type_errs.push(e);
                        BaseType::INT4
                    }
                };
                for ent in entities {
                    if !seen_fields.insert(ent.name.clone()) {
                        type_errs.push(FortranError::new(
                            Phase::Sema,
                            ent.span,
                            format!(
                                "duplicate component `{}` in derived type `{}`",
                                ent.name, td.name
                            ),
                        ));
                        continue;
                    }
                    let mut eb = base;
                    if let Some(cl) = &ent.char_len {
                        eb = resolve_entity_char_len(base, cl, &env, ent.span, &mut type_errs);
                    }
                    let dims = if !ent.dims.is_empty() {
                        ent.dims.as_slice()
                    } else {
                        attr_dims.unwrap_or(&[])
                    };
                    if is_contig && (!is_ptr || dims.is_empty()) {
                        type_errs.push(FortranError::new(
                            Phase::Sema,
                            ent.span,
                            format!(
                                "CONTIGUOUS component `{}` in derived type `{}` must be an array pointer",
                                ent.name, td.name
                            ),
                        ));
                    }
                    let array = ctx.resolve_dims(dims, is_alloc || is_ptr, &env);
                    let mut ftype = FType { base: eb, array };
                    validate_decl_storage_type(
                        &ent.name,
                        &ftype,
                        dims,
                        is_alloc,
                        is_ptr,
                        false,
                        DeclRole::DerivedField,
                        ent.span,
                        &mut type_errs,
                    );
                    if !is_alloc
                        && !is_ptr
                        && matches!(ftype.base, BaseType::Character(cl) if !matches!(cl, CharLen::Const(_)))
                    {
                        ftype.base = BaseType::Character(CharLen::Const(0));
                    }
                    let default_init = match &ent.init {
                        Some(init)
                            if !check_entity_init_valid(
                                &ent.name,
                                ent.span,
                                init,
                                is_alloc,
                                is_ptr,
                                &mut type_errs,
                            ) =>
                        {
                            None
                        }
                        Some(EntityInit::Value(e)) => {
                            let coerced = eval_const_expr(e, &env)
                                .and_then(|cv| coerce_compact_entity_init(cv, &ftype, &ctx.types));
                            if coerced.is_none() {
                                type_errs.push(FortranError::new(
                                    Phase::Sema,
                                    ent.span,
                                    format!(
                                        "invalid default initializer for component `{}`",
                                        ent.name
                                    ),
                                ));
                            }
                            coerced
                        }
                        Some(EntityInit::Pointer(pe)) => {
                            if !is_null_ast_expr(pe, &env) {
                                type_errs.push(FortranError::new(
                                    Phase::Sema,
                                    ent.span,
                                    format!(
                                        "only NULL() pointer initialization is supported on derived-type component `{}`",
                                        ent.name
                                    ),
                                ));
                                None
                            } else {
                                Some(ConstVal::Null)
                            }
                        }
                        Some(EntityInit::DataVals(_)) => {
                            type_errs.push(FortranError::new(
                                Phase::Sema,
                                ent.span,
                                format!(
                                    "DATA-style initializer is not allowed on derived-type component `{}`",
                                    ent.name
                                ),
                            ));
                            None
                        }
                        None => None,
                    };
                    fields.push(DerivedField {
                        name: ent.name.clone(),
                        ty: ftype,
                        is_allocatable: is_alloc,
                        is_pointer: is_ptr,
                        offset: 0,
                        size: 0,
                        default_init,
                    });
                }
            } else {
                type_errs.push(FortranError::new(
                    Phase::Sema,
                    td.span,
                    format!("invalid statement inside derived type `{}`", td.name),
                ));
            }
        }
    }
    if emit_errors {
        ctx.errors.extend(type_errs);
    }
    ctx.types.get_derived_mut(did).fields = fields;
    ctx.types.layout_derived(did);
}

pub(crate) fn is_null_ast_expr(e: &Expr, env: &ConstEnv<'_>) -> bool {
    let ExprKind::CallOrIndex { base, args } = &e.kind else {
        return false;
    };
    let ExprKind::Var(n) = &base.kind else {
        return false;
    };
    args.is_empty()
        && !env.derived_map.contains_key(n)
        && !env.constants.contains_key(n)
        && !env
            .var_types
            .get(n)
            .is_some_and(|t| t.is_array() || t.base == BaseType::Procedure)
        && !env.is_blocked_non_intr(n)
        && env.resolve_intr_name(n) == "null"
}

pub(crate) fn coerce_compact_entity_init(
    cv: ConstVal,
    ftype: &FType,
    types: &TypeTable,
) -> Option<ConstVal> {
    if ftype.is_array() && matches!(cv, ConstVal::Array { .. }) {
        return try_coerce_const_val(cv, ftype, types).ok();
    }
    if let BaseType::Character(CharLen::Const(len)) = ftype.base {
        if let ConstVal::Char(mut bytes) = cv {
            if bytes.len() > len {
                bytes.truncate(len);
            }
            if bytes.len() > MAX_CONST_CHAR_LEN {
                return None;
            }
            return Some(ConstVal::Char(bytes));
        }
        return None;
    }
    try_coerce_scalar_const(cv, ftype.base, Some(types)).ok()
}

const MAX_DATA_WALK_STEPS: usize = 1_000_000;
const MAX_CONST_ARRAY_LEN: usize = 65_536;

pub(crate) struct ExpandedDataVal {
    pub val: ConstVal,
    pub is_null_call: bool,
}

fn push_unique_bad_span(bad_spans: &mut Vec<super::span::Span>, sp: super::span::Span) {
    if bad_spans.len() < 64 && !bad_spans.contains(&sp) {
        bad_spans.push(sp);
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_data_target_inner<F>(
    target: &DataTarget,
    vals: &[ExpandedDataVal],
    val_idx: &mut usize,
    constants: &BTreeMap<String, ConstVal>,
    var_types: &BTreeMap<String, FType>,
    derived_map: &BTreeMap<String, DerivedId>,
    implicit: Option<&BTreeMap<u8, BaseType>>,
    proc_scope: ConstProcScope<'_>,
    types: &TypeTable,
    default_int_kind: u8,
    default_real_kind: u8,
    loop_vars: &mut BTreeMap<String, Option<i64>>,
    steps: &mut usize,
    bad_spans: &mut Vec<super::span::Span>,
    on_expr: &mut F,
) where
    F: FnMut(
        &Expr,
        &BTreeMap<String, Option<i64>>,
        &[ExpandedDataVal],
        &mut usize,
        &mut Vec<super::span::Span>,
    ),
{
    if *steps >= MAX_DATA_WALK_STEPS {
        return;
    }
    *steps += 1;
    match target {
        DataTarget::ImpliedDo {
            items,
            var,
            start,
            end,
            step,
        } => {
            let env = ConstEnv {
                constants,
                loop_vars: Some(loop_vars),
                var_types,
                derived_map,
                implicit,
                proc_scope,
                types,
                default_int_kind,
                default_real_kind,
                step_budget: None,
                require_const: false,
            };
            let Some(lo) = eval_const_expr(start, &env).and_then(|v| v.as_i64()) else {
                push_unique_bad_span(bad_spans, start.span);
                return;
            };
            let Some(hi) = eval_const_expr(end, &env).and_then(|v| v.as_i64()) else {
                push_unique_bad_span(bad_spans, end.span);
                return;
            };
            let st = match step {
                Some(se) => {
                    let Some(v) = eval_const_expr(se, &env).and_then(|v| v.as_i64()) else {
                        push_unique_bad_span(bad_spans, se.span);
                        return;
                    };
                    if v == 0 {
                        push_unique_bad_span(bad_spans, se.span);
                        return;
                    }
                    v
                }
                None => 1,
            };
            let Some(trips) = const_eval::triplet_count(lo, hi, st) else {
                push_unique_bad_span(bad_spans, end.span);
                return;
            };
            let prev_var = loop_vars.get(var).copied();
            let mut cur = lo;
            for _ in 0..trips.min(MAX_DATA_WALK_STEPS as i64) {
                if *steps >= MAX_DATA_WALK_STEPS {
                    break;
                }
                *steps += 1;
                loop_vars.insert(var.clone(), Some(cur));
                for it in items {
                    walk_data_target_inner(
                        it,
                        vals,
                        val_idx,
                        constants,
                        var_types,
                        derived_map,
                        implicit,
                        proc_scope,
                        types,
                        default_int_kind,
                        default_real_kind,
                        loop_vars,
                        steps,
                        bad_spans,
                        on_expr,
                    );
                }
                cur = cur.wrapping_add(st);
            }
            if let Some(pv) = prev_var {
                loop_vars.insert(var.clone(), pv);
            } else {
                loop_vars.remove(var);
            }
        }
        DataTarget::Expr(e) => {
            on_expr(e, loop_vars, vals, val_idx, bad_spans);
        }
    }
}

/// Apply one `DATA` target (scalar, array, element, substring, or implied-DO) using caller-supplied
/// variable resolution and element-write callbacks.
fn resolve_data_designator<S, K, R>(
    state: &mut S,
    expr: &Expr,
    env: &ConstEnv<'_>,
    resolve_var: &mut R,
) -> Option<(K, usize, FType, Option<usize>, bool)>
where
    K: Copy,
    R: FnMut(&mut S, &str, super::span::Span) -> Option<(K, FType, bool)>,
{
    match &expr.kind {
        ExprKind::Var(name) => {
            let (key, ty, is_ptr) = resolve_var(state, name, expr.span)?;
            Some((key, 0, ty, None, is_ptr))
        }
        ExprKind::Member { base, field } => {
            let (key, boff, bty, prev_w, is_ptr) =
                resolve_data_designator(state, base, env, resolve_var)?;
            if is_ptr || prev_w.is_some() || !bty.is_scalar() {
                return None;
            }
            let BaseType::Derived(did) = bty.base else {
                return None;
            };
            let f = env
                .types
                .get_derived(did)
                .fields
                .iter()
                .find(|f| f.name == *field)?;
            if f.is_allocatable || f.is_pointer {
                return None;
            }
            let off = boff.checked_add(f.offset as usize)?;
            Some((key, off, f.ty.clone(), None, false))
        }
        ExprKind::CallOrIndex { base, args } => {
            let (key, boff, bty, prev_w, is_ptr) =
                resolve_data_designator(state, base, env, resolve_var)?;
            if is_ptr || prev_w.is_some() {
                return None;
            }
            if let Some((sub_off, w)) = const_char_substring_range(&bty, args, env) {
                let off = boff.checked_add(sub_off)?;
                Some((key, off, FType::scalar(bty.base), Some(w), false))
            } else if let Some(elem_off) = const_array_byte_offset(&bty, args, env, env.types) {
                let off = boff.checked_add(usize::try_from(elem_off).ok()?)?;
                Some((key, off, FType::scalar(bty.base), None, false))
            } else {
                None
            }
        }
        ExprKind::Substring { base, start, end } => {
            let (key, boff, bty, prev_w, is_ptr) =
                resolve_data_designator(state, base, env, resolve_var)?;
            if is_ptr || prev_w.is_some() {
                return None;
            }
            let tri = [CallArg::Triplet {
                start: start.clone(),
                end: end.clone(),
                stride: None,
            }];
            let (sub_off, w) = const_char_substring_range(&bty, &tri, env)?;
            let off = boff.checked_add(sub_off)?;
            Some((key, off, FType::scalar(bty.base), Some(w), false))
        }
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_data_target_with<S, K, R, W>(
    state: &mut S,
    target: &DataTarget,
    vals: &[ExpandedDataVal],
    val_idx: &mut usize,
    constants: &BTreeMap<String, ConstVal>,
    var_types: &BTreeMap<String, FType>,
    derived_map: &BTreeMap<String, DerivedId>,
    implicit: Option<&BTreeMap<u8, BaseType>>,
    proc_scope: ConstProcScope<'_>,
    types: &TypeTable,
    default_int_kind: u8,
    default_real_kind: u8,
    mut resolve_var: R,
    mut write_elem: W,
) -> Vec<super::span::Span>
where
    K: Copy,
    R: FnMut(&mut S, &str, super::span::Span) -> Option<(K, FType, bool)>,
    W: FnMut(&mut S, K, usize, BaseType, Option<usize>, &ExpandedDataVal),
{
    let mut steps = 0usize;
    let mut loop_vars = BTreeMap::new();
    let mut bad_spans = Vec::new();
    walk_data_target_inner(
        target,
        vals,
        val_idx,
        constants,
        var_types,
        derived_map,
        implicit,
        proc_scope,
        types,
        default_int_kind,
        default_real_kind,
        &mut loop_vars,
        &mut steps,
        &mut bad_spans,
        &mut |expr, lv, vals, vi, bad_spans| {
            let env = ConstEnv {
                constants,
                loop_vars: Some(lv),
                var_types,
                derived_map,
                implicit,
                proc_scope,
                types,
                default_int_kind,
                default_real_kind,
                step_budget: None,
                require_const: false,
            };
            let mut var_rejected = false;
            let Some((key, base_off, target_ty, width_override, is_ptr)) =
                resolve_data_designator(state, expr, &env, &mut |st, n, sp| {
                    let res = resolve_var(st, n, sp);
                    if res.is_none() {
                        var_rejected = true;
                    }
                    res
                })
            else {
                if !var_rejected {
                    push_unique_bad_span(bad_spans, expr.span);
                }
                return;
            };
            let elem_base = target_ty.base;
            if is_ptr || width_override.is_some() || target_ty.is_scalar() {
                if let Some(cv) = vals.get(*vi) {
                    write_elem(state, key, base_off, elem_base, width_override, cv);
                    *vi += 1;
                }
            } else {
                let esz = types.base_size_of(elem_base) as usize;
                let count = target_ty
                    .array
                    .as_ref()
                    .and_then(ArrayType::const_len)
                    .unwrap_or(1);
                let take = count.min(vals.len().saturating_sub(*vi));
                for i in 0..take {
                    let Some(elem_off) = i.checked_mul(esz) else {
                        break;
                    };
                    let Some(off) = base_off.checked_add(elem_off) else {
                        break;
                    };
                    write_elem(state, key, off, elem_base, None, &vals[*vi]);
                    *vi += 1;
                }
            }
        },
    );
    bad_spans
}

pub(crate) fn write_const_to_common_in(
    commons: &mut [HirCommonBlock],
    types: &TypeTable,
    cid: CommonId,
    byte_off: usize,
    val: &ConstVal,
    mode: StaticWriteMode<'_>,
) {
    let cb = &mut commons[cid.0 as usize];
    if cb.size > MAX_STATIC_OBJECT_BYTES {
        return;
    }
    let total = cb.size.max(1) as usize;
    let buf = cb.init_bytes.get_or_insert_with(|| alloc::vec![0u8; total]);
    if buf.len() < total {
        buf.resize(total, 0);
    }
    write_const_mode_bytes(types, buf, byte_off, val, mode);
}

pub(crate) fn write_const_to_global_in(
    globals: &mut [HirGlobal],
    commons: &mut [HirCommonBlock],
    types: &TypeTable,
    gid: GlobalId,
    byte_off: usize,
    val: &ConstVal,
    mode: StaticWriteMode<'_>,
) {
    let g = &globals[gid.0 as usize];
    if let Some((cid, alias_off)) = g.common_alias {
        write_const_to_common_in(
            commons,
            types,
            cid,
            (alias_off as usize).saturating_add(byte_off),
            val,
            mode,
        );
        return;
    }
    let g_ty = g.ty.clone();
    let g_ap = g.is_allocatable || g.is_pointer;
    let total_u64 = types.storage_size_of(&g_ty, g_ap).max(1);
    if total_u64 > MAX_STATIC_OBJECT_BYTES {
        return;
    }
    let total = total_u64 as usize;
    let fill = if !g_ap && g_ty.base.is_character() {
        b' '
    } else {
        0u8
    };
    let is_whole = matches!(mode, StaticWriteMode::Whole(_));
    let default_init = if g.init_bytes.is_none() && !g_ap && !is_whole {
        default_const_for_type(&g_ty, types)
    } else {
        None
    };
    let g = &mut globals[gid.0 as usize];
    let buf = g.init_bytes.get_or_insert_with(|| {
        let mut b = alloc::vec![fill; total];
        if let Some(def_cv) = default_init {
            write_const_to_bytes(&def_cv, &g_ty, types, &mut b);
        }
        b
    });
    if buf.len() < total {
        buf.resize(total, fill);
    }
    if g_ap && matches!(val, ConstVal::Null) {
        buf.fill(0);
        return;
    }
    write_const_mode_bytes(types, buf, byte_off, val, mode);
}

pub(crate) fn validate_data_scalar_val(
    edv: &ExpandedDataVal,
    elem_base: BaseType,
    types: &TypeTable,
    name: &str,
    span: super::span::Span,
    errors: &mut Vec<FortranError>,
    reported_val_err: &mut bool,
) -> bool {
    if edv.is_null_call {
        if !*reported_val_err {
            *reported_val_err = true;
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("NULL() can only initialize a POINTER in DATA for `{name}`"),
            ));
        }
        return false;
    }
    if matches!(edv.val, ConstVal::Array { .. })
        || !const_base_assignable(edv.val.base_type(), elem_base, types)
    {
        if !*reported_val_err {
            *reported_val_err = true;
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("incompatible DATA initializer value for `{name}`"),
            ));
        }
        return false;
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn apply_module_data_target(
    ctx: &mut SemaCtx,
    target: &DataTarget,
    vals: &[ExpandedDataVal],
    val_idx: &mut usize,
    iface: &ModuleInterface,
    local_vars: &BTreeSet<String>,
    var_types: &BTreeMap<String, FType>,
    derived_map: &BTreeMap<String, DerivedId>,
    proc_scope: ConstProcScope<'_>,
    span: super::span::Span,
) {
    let def_i = ctx.opts.default_int_kind;
    let def_r = ctx.opts.default_real_kind;
    let SemaCtx {
        globals,
        commons,
        types,
        errors,
        ..
    } = ctx;
    let mut state = (globals.as_mut_slice(), commons.as_mut_slice(), errors);
    let mut reported_val_err = false;
    let bad_spans = apply_data_target_with(
        &mut state,
        target,
        vals,
        val_idx,
        &iface.constants,
        var_types,
        derived_map,
        Some(&iface.implicit_rules),
        proc_scope,
        types,
        def_i,
        def_r,
        |(_, _, errs), vname, _| {
            if !local_vars.contains(vname) {
                return None;
            }
            let vsig = iface.vars.get(vname)?;
            if !validate_storage_assoc_var(
                "DATA",
                vname,
                &vsig.ty,
                vsig.is_allocatable,
                vsig.is_pointer,
                true,
                span,
                errs,
            ) {
                return None;
            }
            Some((vsig.global_id?, vsig.ty.clone(), vsig.is_pointer))
        },
        |(globs, comms, errs), gid, byte_off, elem_base, width_override, edv| {
            let g_ptr = globs[gid.0 as usize].is_pointer;
            if g_ptr {
                if !edv.is_null_call || byte_off != 0 || width_override.is_some() {
                    errs.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!(
                            "DATA initializer for POINTER `{}` must be NULL()",
                            globs[gid.0 as usize].name
                        ),
                    ));
                    return;
                }
                let gty = globs[gid.0 as usize].ty.clone();
                write_const_to_global_in(
                    globs,
                    comms,
                    types,
                    gid,
                    0,
                    &edv.val,
                    StaticWriteMode::Whole(&gty),
                );
                return;
            }
            if !validate_data_scalar_val(
                edv,
                elem_base,
                types,
                &globs[gid.0 as usize].name,
                span,
                errs,
                &mut reported_val_err,
            ) {
                return;
            }
            write_const_to_global_in(
                globs,
                comms,
                types,
                gid,
                byte_off,
                &edv.val,
                StaticWriteMode::Scalar {
                    base: elem_base,
                    width: width_override,
                },
            );
        },
    );
    for bsp in bad_spans {
        state.2.push(FortranError::new(
            Phase::Sema,
            bsp,
            String::from("invalid DATA target designator or subscript"),
        ));
    }
}

pub(super) fn const_init_bytes_for_type(
    cv: &ConstVal,
    ty: &FType,
    is_desc_or_ptr: bool,
    types: &TypeTable,
) -> Option<Vec<u8>> {
    let sz = types.storage_size_of(ty, is_desc_or_ptr).max(1);
    if sz > MAX_STATIC_OBJECT_BYTES {
        return None;
    }
    let mut buf = alloc::vec![0u8; sz as usize];
    write_const_to_bytes(cv, ty, types, &mut buf);
    Some(buf)
}

pub(super) fn default_init_bytes_for_type(ty: &FType, types: &TypeTable) -> Option<Vec<u8>> {
    let def_cv = default_const_for_type(ty, types)?;
    const_init_bytes_for_type(&def_cv, ty, false, types)
}

pub(crate) fn init_bytes_or_default(
    explicit: Option<&ConstVal>,
    ty: &FType,
    is_ap: bool,
    types: &TypeTable,
) -> Option<Vec<u8>> {
    if let Some(cv) = explicit {
        const_init_bytes_for_type(cv, ty, is_ap, types)
    } else if !is_ap {
        default_init_bytes_for_type(ty, types)
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn materialize_implicit_module_var(
    ctx: &mut SemaCtx,
    iface: &mut ModuleInterface,
    var_types: &mut BTreeMap<String, FType>,
    derived_map: &mut BTreeMap<String, DerivedId>,
    local_vars: &mut BTreeSet<String>,
    local_consts: &BTreeSet<String>,
    local_procs: &BTreeSet<String>,
    f77_param_names: &BTreeSet<String>,
    contains: &[Subprogram],
    module_attr_vars: &BTreeSet<String>,
    module_const_non_intr: &BTreeSet<String>,
    module_intr_names: &BTreeSet<String>,
    module_non_var_names: &BTreeSet<String>,
    var_mod: &str,
    ext_only: bool,
    is_submodule: bool,
    vname: &str,
    dims: Option<&[DimSpec]>,
    eff_alloc: bool,
    eff_ptr: bool,
    is_common: bool,
    span: super::span::Span,
) {
    if local_vars.contains(vname)
        || local_consts.contains(vname)
        || local_procs.contains(vname)
        || f77_param_names.contains(vname)
        || contains.iter().any(|s| s.name == vname)
    {
        return;
    }
    let bt = match body::implicit_type_of(&iface.implicit_rules, vname) {
        Some(b) => b,
        None => {
            ctx.errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("undeclared variable `{vname}` (IMPLICIT NONE)"),
            ));
            shadow_iface_entity(iface, derived_map, var_types, vname);
            return;
        }
    };
    let array = dims.and_then(|ds| {
        if ds.is_empty() {
            None
        } else {
            let env = ctx
                .const_env(&iface.constants, var_types, derived_map)
                .with_implicit(&iface.implicit_rules)
                .with_proc_scope(iface_proc_scope(
                    iface,
                    Some(module_attr_vars),
                    Some(module_const_non_intr),
                    Some(module_intr_names),
                    Some(module_non_var_names),
                ));
            ctx.resolve_dims(ds, eff_alloc || eff_ptr, &env)
        }
    });
    let ftype = FType { base: bt, array };
    shadow_iface_entity(iface, derived_map, var_types, vname);
    var_types.insert(String::from(vname), ftype.clone());
    let link = module_link_name(var_mod, vname, &None);
    let gid = GlobalId(ctx.globals.len() as u32);
    let init_bytes = (!is_common && !eff_alloc && !eff_ptr)
        .then(|| default_init_bytes_for_type(&ftype, &ctx.types))
        .flatten();
    ctx.globals.push(HirGlobal {
        id: gid,
        name: String::from(vname),
        link_name: link.clone(),
        is_exported: !is_common && !ext_only && !is_submodule,
        is_external_only: ext_only,
        ty: ftype.clone(),
        is_allocatable: eff_alloc,
        is_pointer: eff_ptr,
        init_bytes,
        common_alias: None,
    });
    iface.vars.insert(
        String::from(vname),
        ModuleVarSig {
            name: String::from(vname),
            link_name: link,
            ty: ftype,
            is_allocatable: eff_alloc,
            is_pointer: eff_ptr,
            global_id: Some(gid),
            common_alias: None,
        },
    );
    local_vars.insert(String::from(vname));
}

pub(crate) fn zero_const_for_type(ty: &FType, types: &TypeTable) -> ConstVal {
    let mut budget = MAX_CONST_BYTES;
    let mut visiting = BTreeSet::new();
    try_zero_const_for_type_inner(ty, types, 0, &mut visiting, &mut budget, false)
        .unwrap_or(ConstVal::Null)
}

fn has_any_default(base: BaseType, types: &TypeTable) -> bool {
    let BaseType::Derived(start) = base else {
        return false;
    };
    let mut seen: BTreeSet<DerivedId> = BTreeSet::new();
    let mut stack: Vec<DerivedId> = alloc::vec![start];
    while let Some(cur) = stack.pop() {
        if !seen.insert(cur) {
            continue;
        }
        let Some(dt) = types.try_get_derived(cur) else {
            continue;
        };
        for f in &dt.fields {
            if f.default_init.is_some() {
                return true;
            }
            if !f.is_allocatable
                && !f.is_pointer
                && let BaseType::Derived(sub) = f.ty.base
            {
                stack.push(sub);
            }
        }
    }
    false
}

fn try_zero_const_for_type_inner(
    ty: &FType,
    types: &TypeTable,
    depth: usize,
    visiting: &mut BTreeSet<DerivedId>,
    budget: &mut usize,
    expand_full: bool,
) -> Option<ConstVal> {
    if depth > 64 || *budget < 24 {
        return None;
    }
    *budget -= 24;
    let scalar = match ty.base {
        BaseType::Integer(k) => ConstVal::Int(0, k),
        BaseType::Real(k) => ConstVal::Real(0.0, k),
        BaseType::Complex(k) => ConstVal::Complex(0.0, 0.0, k),
        BaseType::Logical(k) => ConstVal::Logical(false, k),
        BaseType::Character(CharLen::Const(n)) if expand_full => {
            if n > MAX_CONST_CHAR_LEN || n > *budget {
                return None;
            }
            *budget -= n;
            ConstVal::Char(alloc::vec![b' '; n])
        }
        BaseType::Character(_) => ConstVal::Char(Vec::new()),
        BaseType::Derived(did) => {
            if !visiting.insert(did) {
                return None;
            }
            let res = if let Some(dt) = types.try_get_derived(did) {
                let mut fields = Vec::with_capacity(dt.fields.len());
                for f in &dt.fields {
                    if f.is_allocatable || f.is_pointer {
                        fields.push(ConstVal::Null);
                    } else if let Some(def) = &f.default_init {
                        let fv = if expand_full {
                            let Ok(v) = try_coerce_const_val(def.clone(), &f.ty, types) else {
                                visiting.remove(&did);
                                return None;
                            };
                            v
                        } else {
                            def.clone()
                        };
                        let cost = const_val_mem_cost(&fv);
                        if cost > *budget {
                            visiting.remove(&did);
                            return None;
                        }
                        *budget -= cost;
                        fields.push(fv);
                    } else if !expand_full
                        && matches!(f.ty.base, BaseType::Derived(_))
                        && !has_any_default(f.ty.base, types)
                    {
                        // Default-free nested struct: Null zero-fills its storage in O(1).
                        fields.push(ConstVal::Null);
                    } else {
                        let Some(fv) = try_zero_const_for_type_inner(
                            &f.ty,
                            types,
                            depth + 1,
                            visiting,
                            budget,
                            expand_full,
                        ) else {
                            visiting.remove(&did);
                            return None;
                        };
                        fields.push(fv);
                    }
                }
                ConstVal::Struct { id: did, fields }
            } else {
                ConstVal::Int(0, 4)
            };
            visiting.remove(&did);
            res
        }
        BaseType::Procedure | BaseType::CPtr | BaseType::Void => ConstVal::Null,
    };
    if expand_full && ty.is_array() {
        let arr = ty.array.as_ref()?;
        let n = arr.const_len()?;
        if n > MAX_CONST_ARRAY_LEN {
            return None;
        }
        let extra = n
            .saturating_sub(1)
            .saturating_mul(const_val_mem_cost(&scalar));
        if extra > *budget {
            return None;
        }
        *budget -= extra;
        return try_coerce_const_val(scalar, ty, types).ok();
    }
    Some(scalar)
}

/// Build a scalar default initializer [`ConstVal`] for `ty.base` if any derived component
/// has a `default_init` (callers broadcast it across array elements when `ty` is an array).
pub(crate) fn default_const_for_type(ty: &FType, types: &TypeTable) -> Option<ConstVal> {
    if !has_any_default(ty.base, types) {
        return None;
    }
    let scalar_ty = FType::scalar(ty.base);
    if types.storage_size_of(&scalar_ty, false) > MAX_STATIC_OBJECT_BYTES {
        return None;
    }
    let mut budget = MAX_CONST_BYTES;
    let mut visiting = BTreeSet::new();
    try_zero_const_for_type_inner(&scalar_ty, types, 0, &mut visiting, &mut budget, false)
}

/// Build a fully expanded default [`ConstVal`] for constant structure constructors,
/// preserving nested `CHARACTER` widths and array-component shapes.
pub(crate) fn expanded_default_const_for_type(ty: &FType, types: &TypeTable) -> Option<ConstVal> {
    if !has_any_default(ty.base, types) {
        return None;
    }
    if types.storage_size_of(ty, false) > MAX_STATIC_OBJECT_BYTES {
        return None;
    }
    if let Some(arr) = &ty.array
        && arr.const_len().is_none_or(|n| n > MAX_CONST_ARRAY_LEN)
    {
        return None;
    }
    let mut budget = MAX_CONST_BYTES;
    let mut visiting = BTreeSet::new();
    try_zero_const_for_type_inner(ty, types, 0, &mut visiting, &mut budget, true)
}

pub(crate) fn resolve_entity_char_len(
    base_ty: BaseType,
    cl: &CharLenSpec,
    env: &ConstEnv<'_>,
    span: super::span::Span,
    errors: &mut Vec<FortranError>,
) -> BaseType {
    if !base_ty.is_character() {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            String::from("character length specifier `*len` is only valid for CHARACTER entities"),
        ));
        return base_ty;
    }
    match cl {
        CharLenSpec::Assumed => BaseType::Character(CharLen::Assumed),
        CharLenSpec::Deferred => BaseType::Character(CharLen::Deferred),
        CharLenSpec::Expr(e) => {
            if let Some(n) = eval_const_expr(e, env).and_then(|v| v.as_i64()) {
                if n > MAX_STATIC_OBJECT_BYTES as i64 {
                    errors.push(FortranError::new(
                        Phase::Sema,
                        span,
                        format!("CHARACTER length ({n}) exceeds limit"),
                    ));
                    BaseType::Character(CharLen::Const(0))
                } else {
                    BaseType::Character(CharLen::Const(n.max(0) as usize))
                }
            } else {
                BaseType::Character(CharLen::Dynamic)
            }
        }
    }
}

pub(crate) fn eval_data_vals_const(vals: &[DataVal], env: &ConstEnv<'_>) -> Option<ConstVal> {
    let flat = expand_data_vals_strict(vals, env)?;
    if flat.is_empty() {
        return None;
    }
    if flat.len() == 1 {
        return Some(flat[0].clone());
    }
    let elem_base = flat[0].base_type();
    let n = flat.len() as i64;
    Some(ConstVal::Array {
        elem_base,
        dims: alloc::vec![(1, n)],
        elems: flat,
    })
}

pub(crate) fn coerce_data_vals_init(
    vals: &[DataVal],
    ftype: &FType,
    env: &ConstEnv<'_>,
) -> Option<ConstVal> {
    let mut flat = expand_data_vals_strict(vals, env)?;
    if let Some(arr) = &ftype.array {
        let dims: Vec<(i64, i64)> = if let Some(expected_len) = arr.const_len() {
            if flat.len() != expected_len {
                return None;
            }
            let mut ds = Vec::with_capacity(arr.dims.len());
            for d in &arr.dims {
                let StaticDim::Const { lower, upper } = *d else {
                    return None;
                };
                ds.push((lower, upper));
            }
            ds
        } else {
            if flat.is_empty() {
                return None;
            }
            alloc::vec![(1, flat.len() as i64)]
        };
        if let BaseType::Character(CharLen::Const(w)) = ftype.base
            && (w > MAX_CONST_CHAR_LEN
                || flat.len().saturating_mul(w.saturating_add(24)) > MAX_CONST_BYTES)
        {
            return None;
        }
        let mut coerced = Vec::with_capacity(flat.len());
        let mut max_char_len = 0usize;
        for el in flat {
            let c = match ftype.base {
                BaseType::Character(CharLen::Const(w)) => {
                    let ConstVal::Char(mut b) = el else {
                        return None;
                    };
                    b.resize(w, b' ');
                    ConstVal::Char(b)
                }
                BaseType::Character(_) => {
                    let ConstVal::Char(b) = el else {
                        return None;
                    };
                    max_char_len = max_char_len.max(b.len());
                    ConstVal::Char(b)
                }
                _ => try_coerce_scalar_const(el, ftype.base, Some(env.types)).ok()?,
            };
            coerced.push(c);
        }
        let elem_base = if matches!(ftype.base, BaseType::Character(cl) if !matches!(cl, CharLen::Const(_)))
        {
            BaseType::Character(CharLen::Const(max_char_len))
        } else {
            ftype.base
        };
        Some(ConstVal::Array {
            elem_base,
            dims,
            elems: coerced,
        })
    } else {
        if flat.len() != 1 {
            return None;
        }
        coerce_compact_entity_init(flat.pop()?, ftype, env.types)
    }
}

const MAX_DATA_VALS: usize = 1_000_000;

fn expand_data_vals_inner(
    vals: &[DataVal],
    env: &ConstEnv<'_>,
    allow_null_call: bool,
    mut errors: Option<&mut Vec<FortranError>>,
) -> Option<Vec<ExpandedDataVal>> {
    let mut out = Vec::new();
    let mut total_bytes = 0usize;
    for dv in vals {
        let count = match &dv.repeat {
            Some(re) => {
                let Some(r) = eval_const_expr(re, env).and_then(|v| v.as_i64()) else {
                    if let Some(errs) = errors.as_deref_mut() {
                        errs.push(FortranError::new(
                            Phase::Sema,
                            re.span,
                            String::from("DATA repeat count must be a constant integer"),
                        ));
                        continue;
                    }
                    return None;
                };
                if r < 0 {
                    if let Some(errs) = errors.as_deref_mut() {
                        errs.push(FortranError::new(
                            Phase::Sema,
                            re.span,
                            String::from("DATA repeat count cannot be negative"),
                        ));
                        continue;
                    }
                    return None;
                }
                let Ok(u) = usize::try_from(r) else {
                    if let Some(errs) = errors.as_deref_mut() {
                        errs.push(FortranError::new(
                            Phase::Sema,
                            re.span,
                            String::from("DATA repeat count exceeds supported limit"),
                        ));
                        continue;
                    }
                    return None;
                };
                u
            }
            None => 1,
        };
        let is_null_call = allow_null_call && is_null_ast_expr(&dv.value, env);
        let cv = if is_null_call {
            ConstVal::Null
        } else if let Some(v) = eval_const_expr(&dv.value, env) {
            v
        } else {
            if let Some(errs) = errors.as_deref_mut() {
                errs.push(FortranError::new(
                    Phase::Sema,
                    dv.value.span,
                    String::from("DATA value must be a constant expression"),
                ));
                continue;
            }
            return None;
        };
        let elem_cost = const_val_mem_cost(&cv).max(1);
        if count > MAX_DATA_VALS.saturating_sub(out.len())
            || count > MAX_CONST_BYTES.saturating_sub(total_bytes) / elem_cost
        {
            if let Some(errs) = errors.as_deref_mut() {
                errs.push(FortranError::new(
                    Phase::Sema,
                    dv.value.span,
                    String::from("DATA value list exceeds supported size limit"),
                ));
                break;
            }
            return None;
        }
        total_bytes = total_bytes.saturating_add(count.saturating_mul(elem_cost));
        for _ in 0..count {
            out.push(ExpandedDataVal {
                val: cv.clone(),
                is_null_call,
            });
        }
    }
    Some(out)
}

fn expand_data_vals_strict(vals: &[DataVal], env: &ConstEnv<'_>) -> Option<Vec<ConstVal>> {
    Some(
        expand_data_vals_inner(vals, env, false, None)?
            .into_iter()
            .map(|e| e.val)
            .collect(),
    )
}

pub(crate) fn expand_data_vals(
    vals: &[DataVal],
    env: &ConstEnv<'_>,
    errors: &mut Vec<FortranError>,
) -> Vec<ExpandedDataVal> {
    expand_data_vals_inner(vals, env, true, Some(errors)).unwrap_or_default()
}

pub(crate) fn resolve_param_const(ftype: &mut FType, init_val: &ConstVal) {
    if matches!(ftype.base, BaseType::Character(CharLen::Assumed)) {
        match init_val {
            ConstVal::Char(s) => {
                ftype.base = BaseType::Character(CharLen::Const(s.len()));
            }
            ConstVal::Array {
                elem_base: BaseType::Character(CharLen::Const(n)),
                ..
            } => {
                ftype.base = BaseType::Character(CharLen::Const(*n));
            }
            _ => {}
        }
    }
    if let ConstVal::Array { dims: val_dims, .. } = init_val
        && let Some(arr) = &mut ftype.array
        && arr.dims.len() == val_dims.len()
        && arr
            .dims
            .iter()
            .any(|d| matches!(d, StaticDim::AssumedSize { .. }))
    {
        for (sd, &(vlo, vhi)) in arr.dims.iter_mut().zip(val_dims.iter()) {
            if let StaticDim::AssumedSize { lower_const } = sd {
                let lo = lower_const.unwrap_or(1);
                let ext = (i128::from(vhi) - i128::from(vlo) + 1).max(0);
                let upper = (i128::from(lo) + ext - 1)
                    .clamp(i128::from(i64::MIN), i128::from(i64::MAX))
                    as i64;
                *sd = StaticDim::Const { lower: lo, upper };
            }
        }
        if arr
            .dims
            .iter()
            .all(|d| matches!(d, StaticDim::Const { .. }))
        {
            arr.kind = ArrayKind::Explicit;
        }
    }
}

#[derive(Default)]
pub(crate) struct AttrDeclMap {
    pub dims: BTreeMap<String, Vec<DimSpec>>,
    pub alloc: BTreeSet<String>,
    pub ptr: BTreeSet<String>,
    pub target: BTreeSet<String>,
}

/// Collect standalone `DIMENSION`, `ALLOCATABLE`, `POINTER`, and `TARGET` attribute declarations.
pub(crate) fn collect_attr_decls(decls: &[DeclStmt]) -> AttrDeclMap {
    let mut out = AttrDeclMap::default();
    for d in decls {
        match d {
            DeclStmt::Dimension { items, .. } => {
                for (n, ds) in items {
                    if !ds.is_empty() {
                        out.dims.insert(n.clone(), ds.clone());
                    }
                }
            }
            DeclStmt::Allocatable { items, .. } => {
                for (n, ds) in items {
                    out.alloc.insert(n.clone());
                    if !ds.is_empty() {
                        out.dims.insert(n.clone(), ds.clone());
                    }
                }
            }
            DeclStmt::Pointer { items, .. } => {
                for (n, ds) in items {
                    out.ptr.insert(n.clone());
                    if !ds.is_empty() {
                        out.dims.insert(n.clone(), ds.clone());
                    }
                }
            }
            DeclStmt::Target { items, .. } => {
                for (n, ds) in items {
                    out.target.insert(n.clone());
                    if !ds.is_empty() {
                        out.dims.insert(n.clone(), ds.clone());
                    }
                }
            }
            DeclStmt::Common { blocks, .. } => {
                for blk in blocks {
                    for (n, ds) in &blk.items {
                        if !ds.is_empty() {
                            out.dims.entry(n.clone()).or_insert_with(|| ds.clone());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_implicit_rules(
    ctx: &mut SemaCtx,
    rules: &[ImplicitRule],
    span: super::span::Span,
    emit_errors: bool,
    constants: &BTreeMap<String, ConstVal>,
    var_types: &BTreeMap<String, FType>,
    derived_map: &BTreeMap<String, DerivedId>,
    proc_scope: ConstProcScope<'_>,
    implicit: &mut BTreeMap<u8, BaseType>,
) {
    let mut errs = Vec::new();
    let resolved: Vec<(Vec<(u8, u8)>, BaseType)> = {
        let env = ctx
            .const_env(constants, var_types, derived_map)
            .with_implicit(implicit)
            .with_proc_scope(proc_scope);
        rules
            .iter()
            .filter_map(|r| match ctx.resolve_type_spec(&r.ty, &env, span) {
                Ok(bt) => {
                    if matches!(
                        bt,
                        BaseType::Void
                            | BaseType::Procedure
                            | BaseType::Character(
                                CharLen::Assumed | CharLen::Deferred | CharLen::Dynamic
                            )
                    ) {
                        errs.push(FortranError::new(
                            Phase::Sema,
                            span,
                            String::from("IMPLICIT type must have constant size"),
                        ));
                        None
                    } else {
                        Some((r.ranges.clone(), bt))
                    }
                }
                Err(e) => {
                    errs.push(e);
                    None
                }
            })
            .collect()
    };
    if emit_errors {
        ctx.errors.extend(errs);
    }
    for (ranges, bt) in resolved {
        for (lo, hi) in ranges {
            for ch in lo..=hi {
                implicit.insert(ch, bt);
            }
        }
    }
}

/// Collect names that receive an explicit `TypeDecl` (non-`PARAMETER`) in `decls`.
pub(crate) fn collect_typed_decl_names(decls: &[DeclStmt]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for d in decls {
        if let DeclStmt::TypeDecl {
            attrs, entities, ..
        } = d
            && !attrs.iter().any(|a| matches!(a, AttrSpec::Parameter))
        {
            for ent in entities {
                out.insert(ent.name.clone());
            }
        }
    }
    out
}

/// Runtime byte storage footprint of a `ConstVal` (for `MAX_STATIC_OBJECT_BYTES` enforcement).
pub(crate) fn const_val_storage_bytes(cv: &ConstVal, types: &TypeTable) -> u64 {
    match cv {
        ConstVal::Int(_, k) | ConstVal::Real(_, k) | ConstVal::Logical(_, k) => {
            u64::from((*k).max(1))
        }
        ConstVal::Complex(_, _, k) => u64::from((*k).max(1)) * 2,
        ConstVal::Char(b) => b.len() as u64,
        ConstVal::Null => 8,
        ConstVal::Struct { id, .. } => types.get_derived(*id).size.max(1),
        ConstVal::Array {
            elem_base,
            dims,
            elems,
        } => {
            let elem_sz = match elem_base {
                BaseType::Character(CharLen::Const(n)) => (*n as u64).max(1),
                BaseType::Character(_) => elems
                    .iter()
                    .map(|e| match e {
                        ConstVal::Char(b) => b.len() as u64,
                        _ => 1,
                    })
                    .max()
                    .unwrap_or(1)
                    .max(1),
                other => types.base_size_of(*other).max(1),
            };
            let mut total: u64 = 1;
            for &(lo, hi) in dims {
                let ext =
                    (i128::from(hi) - i128::from(lo) + 1).clamp(0, i128::from(u64::MAX)) as u64;
                total = total.saturating_mul(ext);
            }
            let count = total.max(elems.len() as u64);
            count.saturating_mul(elem_sz)
        }
    }
}

/// Handle an F77 `PARAMETER (name = expr)` declaration, deferring coercion when a later
/// `TypeDecl` in the same scope specifies the constant's type.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record_f77_param(
    name: &str,
    span: super::span::Span,
    raw_val: Option<ConstVal>,
    existing_ty: Option<&mut FType>,
    has_later_typedecl: bool,
    implicit_bt: Option<BaseType>,
    pending: &mut BTreeMap<String, (ConstVal, super::span::Span)>,
    types: &TypeTable,
    errors: &mut Vec<FortranError>,
) -> Option<ConstVal> {
    if existing_ty.is_none() && has_later_typedecl {
        let Some(cv) = raw_val else {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("PARAMETER `{name}` initializer is not a constant expression"),
            ));
            return None;
        };
        if const_val_storage_bytes(&cv, types) > MAX_STATIC_OBJECT_BYTES {
            errors.push(FortranError::new(
                Phase::Sema,
                span,
                format!("PARAMETER `{name}` size exceeds limit"),
            ));
            return None;
        }
        pending.insert(String::from(name), (cv.clone(), span));
        return Some(cv);
    }
    finalize_parameter_const(name, span, raw_val, existing_ty, implicit_bt, types, errors)
}

/// Re-coerce a previously recorded F77 `PARAMETER` once its `TypeDecl` is processed.
pub(crate) fn finalize_pending_f77_param(
    name: &str,
    ftype: &mut FType,
    pending: &mut BTreeMap<String, (ConstVal, super::span::Span)>,
    types: &TypeTable,
    errors: &mut Vec<FortranError>,
) -> Option<ConstVal> {
    let (raw_cv, pspan) = pending.remove(name)?;
    finalize_parameter_const(name, pspan, Some(raw_cv), Some(ftype), None, types, errors)
}

pub(crate) fn finalize_parameter_const(
    name: &str,
    span: super::span::Span,
    raw_val: Option<ConstVal>,
    explicit_ty: Option<&mut FType>,
    implicit_bt: Option<BaseType>,
    types: &TypeTable,
    errors: &mut Vec<FortranError>,
) -> Option<ConstVal> {
    let Some(cv) = raw_val else {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("PARAMETER `{name}` initializer is not a constant expression"),
        ));
        return None;
    };
    if const_val_storage_bytes(&cv, types) > MAX_STATIC_OBJECT_BYTES {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("PARAMETER `{name}` size exceeds limit"),
        ));
        return None;
    }
    let push_coerce_err = |errors: &mut Vec<FortranError>, err: CoerceConstErr| {
        let msg = match err {
            CoerceConstErr::SizeLimit => format!("PARAMETER `{name}` size exceeds limit"),
            CoerceConstErr::TypeMismatch => {
                format!("PARAMETER `{name}` initializer type is incompatible with declared type")
            }
        };
        errors.push(FortranError::new(Phase::Sema, span, msg));
    };
    if let Some(eff_ty) = explicit_ty {
        resolve_param_const(eff_ty, &cv);
        if types.storage_size_of(eff_ty, false) > MAX_STATIC_OBJECT_BYTES {
            push_coerce_err(errors, CoerceConstErr::SizeLimit);
            return None;
        }
        match try_coerce_const_val(cv, eff_ty, types) {
            Ok(coerced) => Some(coerced),
            Err(e) => {
                push_coerce_err(errors, e);
                None
            }
        }
    } else if let Some(bt) = implicit_bt {
        let mut target = FType::scalar(bt);
        resolve_param_const(&mut target, &cv);
        if types.storage_size_of(&target, false) > MAX_STATIC_OBJECT_BYTES {
            push_coerce_err(errors, CoerceConstErr::SizeLimit);
            return None;
        }
        match try_coerce_const_val(cv, &target, types) {
            Ok(coerced) => Some(coerced),
            Err(e) => {
                push_coerce_err(errors, e);
                None
            }
        }
    } else {
        errors.push(FortranError::new(
            Phase::Sema,
            span,
            format!("undeclared PARAMETER `{name}` (IMPLICIT NONE is active)"),
        ));
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoerceConstErr {
    TypeMismatch,
    SizeLimit,
}

pub(crate) fn const_base_assignable(src: BaseType, dst: BaseType, types: &TypeTable) -> bool {
    base_assignable_with(src, dst, |id| types.try_get_derived(id))
}

pub(crate) fn try_coerce_const_val(
    val: ConstVal,
    target: &FType,
    types: &TypeTable,
) -> Result<ConstVal, CoerceConstErr> {
    if matches!(target.base, BaseType::Character(CharLen::Const(w)) if w > MAX_CONST_CHAR_LEN) {
        return Err(CoerceConstErr::SizeLimit);
    }
    if target.array.is_some() {
        if let ConstVal::Array {
            elem_base,
            dims,
            elems,
        } = val
        {
            if !const_base_assignable(elem_base, target.base, types) {
                return Err(CoerceConstErr::TypeMismatch);
            }
            let eff_base = if let BaseType::Character(cl) = target.base
                && !matches!(cl, CharLen::Const(_))
            {
                let max_w = elems
                    .iter()
                    .filter_map(|e| match e {
                        ConstVal::Char(b) => Some(b.len()),
                        _ => None,
                    })
                    .max()
                    .unwrap_or(0);
                if max_w > MAX_CONST_CHAR_LEN
                    || elems.len().saturating_mul(max_w.saturating_add(24)) > MAX_CONST_BYTES
                {
                    return Err(CoerceConstErr::SizeLimit);
                }
                BaseType::Character(CharLen::Const(max_w))
            } else {
                target.base
            };
            if let BaseType::Character(CharLen::Const(w)) = eff_base
                && elems.len().saturating_mul(w.saturating_add(24)) > MAX_CONST_BYTES
            {
                return Err(CoerceConstErr::SizeLimit);
            }
            let mut coerced = Vec::with_capacity(elems.len());
            let mut bytes = 24usize;
            for e in elems {
                let ce = try_coerce_scalar_const(e, eff_base, Some(types))?;
                bytes = bytes.saturating_add(const_val_mem_cost(&ce));
                if bytes > MAX_CONST_BYTES {
                    return Err(CoerceConstErr::SizeLimit);
                }
                coerced.push(ce);
            }
            let Some(arr) = &target.array else {
                return Err(CoerceConstErr::TypeMismatch);
            };
            let mut eff_dims = Vec::with_capacity(arr.dims.len());
            for sd in &arr.dims {
                let StaticDim::Const { lower, upper } = sd else {
                    return Err(CoerceConstErr::TypeMismatch);
                };
                eff_dims.push((*lower, *upper));
            }
            if eff_dims.len() != dims.len()
                || eff_dims
                    .iter()
                    .zip(dims.iter())
                    .any(|(&(tlo, thi), &(vlo, vhi))| {
                        const_eval::dim_extent(tlo, thi) != const_eval::dim_extent(vlo, vhi)
                    })
            {
                return Err(CoerceConstErr::TypeMismatch);
            }
            let Some(n) = arr.const_len() else {
                return Err(CoerceConstErr::SizeLimit);
            };
            if n > MAX_CONST_ARRAY_LEN {
                return Err(CoerceConstErr::SizeLimit);
            }
            if n != coerced.len() {
                return Err(CoerceConstErr::TypeMismatch);
            }
            return Ok(ConstVal::Array {
                elem_base: eff_base,
                dims: eff_dims,
                elems: coerced,
            });
        }
        // Scalar broadcast into constant array.
        if let Some(arr) = &target.array {
            if let Some(n) = arr.const_len() {
                if n > MAX_CONST_ARRAY_LEN {
                    return Err(CoerceConstErr::SizeLimit);
                }
                let elem = try_coerce_scalar_const(val, target.base, Some(types))?;
                let eff_base = if matches!(
                    target.base,
                    BaseType::Character(cl) if !matches!(cl, CharLen::Const(_))
                ) {
                    elem.base_type()
                } else {
                    target.base
                };
                if n.saturating_mul(const_val_mem_cost(&elem)) > MAX_CONST_BYTES {
                    return Err(CoerceConstErr::SizeLimit);
                }
                let dims: Vec<(i64, i64)> = arr
                    .dims
                    .iter()
                    .filter_map(|sd| match sd {
                        StaticDim::Const { lower, upper } => Some((*lower, *upper)),
                        _ => None,
                    })
                    .collect();
                return Ok(ConstVal::Array {
                    elem_base: eff_base,
                    dims,
                    elems: alloc::vec![elem; n],
                });
            }
            if arr
                .dims
                .iter()
                .all(|d| matches!(d, StaticDim::Const { .. }))
            {
                return Err(CoerceConstErr::SizeLimit);
            }
        }
        return Err(CoerceConstErr::TypeMismatch);
    }
    if matches!(val, ConstVal::Array { .. }) {
        return Err(CoerceConstErr::TypeMismatch);
    }
    try_coerce_scalar_const(val, target.base, Some(types))
}

/// Coerce a flat `DataVals` constant initializer into a target variable type, reshaping
/// a 1D element sequence into multi-dimensional `StaticDim::Const` bounds when total
/// element counts match (ISO F90 5.2.9 column-major sequence initialization).
pub(crate) fn coerce_datavals_const(val: ConstVal, target: &FType, types: &TypeTable) -> ConstVal {
    let reshaped = match (val, &target.array) {
        (
            ConstVal::Array {
                elem_base,
                dims,
                elems,
            },
            Some(arr),
        ) if dims.len() == 1
            && arr.const_len().is_some_and(|n| n == elems.len())
            && arr
                .dims
                .iter()
                .all(|d| matches!(d, StaticDim::Const { .. })) =>
        {
            let target_dims = arr
                .dims
                .iter()
                .filter_map(|d| match d {
                    StaticDim::Const { lower, upper } => Some((*lower, *upper)),
                    _ => None,
                })
                .collect();
            ConstVal::Array {
                elem_base,
                dims: target_dims,
                elems,
            }
        }
        (v, _) => v,
    };
    try_coerce_const_val(reshaped.clone(), target, types).unwrap_or(reshaped)
}

pub(crate) fn try_coerce_scalar_const(
    val: ConstVal,
    target: BaseType,
    types: Option<&TypeTable>,
) -> Result<ConstVal, CoerceConstErr> {
    match target {
        BaseType::Integer(k) => match val {
            ConstVal::Int(n, _) => Ok(ConstVal::Int(const_eval::trunc_int_kind(n, k), k)),
            ConstVal::Real(x, _) | ConstVal::Complex(x, _, _) => {
                Ok(ConstVal::Int(const_eval::trunc_int_kind(x as i64, k), k))
            }
            _ => Err(CoerceConstErr::TypeMismatch),
        },
        BaseType::Real(k) => {
            let x = match val {
                ConstVal::Real(r, _) | ConstVal::Complex(r, _, _) => r,
                ConstVal::Int(n, _) => n as f64,
                _ => return Err(CoerceConstErr::TypeMismatch),
            };
            Ok(ConstVal::Real(const_eval::round_real_kind(x, k), k))
        }
        BaseType::Complex(k) => {
            let (r, i) = match val {
                ConstVal::Complex(r, i, _) => (r, i),
                ConstVal::Real(r, _) => (r, 0.0),
                ConstVal::Int(n, _) => (n as f64, 0.0),
                _ => return Err(CoerceConstErr::TypeMismatch),
            };
            Ok(ConstVal::Complex(
                const_eval::round_real_kind(r, k),
                const_eval::round_real_kind(i, k),
                k,
            ))
        }
        BaseType::Logical(k) => match val {
            ConstVal::Logical(b, _) => Ok(ConstVal::Logical(b, k)),
            _ => Err(CoerceConstErr::TypeMismatch),
        },
        BaseType::Character(CharLen::Const(len)) => {
            if len > MAX_CONST_CHAR_LEN {
                return Err(CoerceConstErr::SizeLimit);
            }
            if let ConstVal::Char(mut bytes) = val {
                if bytes.len() > len {
                    bytes.truncate(len);
                } else {
                    bytes.resize(len, b' ');
                }
                Ok(ConstVal::Char(bytes))
            } else {
                Err(CoerceConstErr::TypeMismatch)
            }
        }
        BaseType::Character(_) => {
            if let ConstVal::Char(bytes) = val {
                if bytes.len() > MAX_CONST_CHAR_LEN {
                    return Err(CoerceConstErr::SizeLimit);
                }
                Ok(ConstVal::Char(bytes))
            } else {
                Err(CoerceConstErr::TypeMismatch)
            }
        }
        BaseType::Derived(tid) => {
            if let ConstVal::Struct { id, fields } = val
                && (id == tid || types.is_some_and(|tt| tt.derived_types_compatible(id, tid)))
            {
                Ok(ConstVal::Struct { id: tid, fields })
            } else {
                Err(CoerceConstErr::TypeMismatch)
            }
        }
        BaseType::CPtr | BaseType::Procedure => {
            if matches!(val, ConstVal::Null) {
                Ok(ConstVal::Null)
            } else {
                Err(CoerceConstErr::TypeMismatch)
            }
        }
        BaseType::Void => Err(CoerceConstErr::TypeMismatch),
    }
}

fn analyze_block_data(ctx: &mut SemaCtx, bd: &BlockDataUnit) {
    let idx = ctx.next_anon_id;
    ctx.next_anon_id += 1;
    let link = bd.name.as_deref().map_or_else(
        || format!("__block_data_{idx}"),
        |n| format!("__bd_{n}_{idx}"),
    );
    let pid = ctx.alloc_proc_id(HirProc::new_stub(
        bd.name
            .clone()
            .unwrap_or_else(|| String::from("__block_data")),
        link,
        SubprogramKind::Subroutine,
        FType::scalar(BaseType::Void),
        false,
        true,
        bd.span,
    ));
    ProcAnalyzer::analyze_block_data(ctx, bd, pid);
}
