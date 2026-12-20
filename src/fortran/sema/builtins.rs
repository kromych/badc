//! Built-in Fortran intrinsic modules and external `.mod` import into [`SemaCtx`].

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::diag::{FortranError, Phase};
use super::super::hir::*;
use super::super::span::Span;
use super::super::types::*;
use super::const_eval;
use super::data_init::{const_base_assignable, const_val_storage_bytes};
use super::{MAX_STATIC_OBJECT_BYTES, ModuleInterface, ModuleProcSig, SemaCtx};

/// The procedures of the intrinsic modules (F2018 17.10, 17.11, 18.2.3) the front end does
/// not implement, by module. A reference to one is rejected by name.
pub(super) const UNSUPPORTED_MODULE_PROCEDURES: &[(&str, &[&str])] = &[
    (
        "iso_c_binding",
        &["c_f_procpointer", "c_funloc", "c_sizeof"],
    ),
    (
        "ieee_exceptions",
        &[
            "ieee_get_flag",
            "ieee_get_halting_mode",
            "ieee_get_modes",
            "ieee_get_status",
            "ieee_set_flag",
            "ieee_set_halting_mode",
            "ieee_set_modes",
            "ieee_set_status",
            "ieee_support_flag",
            "ieee_support_halting",
        ],
    ),
    (
        "ieee_arithmetic",
        &[
            "ieee_class",
            "ieee_fma",
            "ieee_get_rounding_mode",
            "ieee_get_underflow_mode",
            "ieee_int",
            "ieee_is_negative",
            "ieee_is_normal",
            "ieee_logb",
            "ieee_max_num",
            "ieee_max_num_mag",
            "ieee_min_num",
            "ieee_min_num_mag",
            "ieee_next_after",
            "ieee_next_down",
            "ieee_next_up",
            "ieee_quiet_eq",
            "ieee_quiet_ge",
            "ieee_quiet_gt",
            "ieee_quiet_le",
            "ieee_quiet_lt",
            "ieee_quiet_ne",
            "ieee_real",
            "ieee_rem",
            "ieee_rint",
            "ieee_scalb",
            "ieee_selected_real_kind",
            "ieee_set_rounding_mode",
            "ieee_set_underflow_mode",
            "ieee_signaling_eq",
            "ieee_signaling_ge",
            "ieee_signaling_gt",
            "ieee_signaling_le",
            "ieee_signaling_lt",
            "ieee_signaling_ne",
            "ieee_signbit",
            "ieee_support_rounding",
            "ieee_support_subnormal",
            "ieee_unordered",
        ],
    ),
];

/// The diagnostic for a reference to the intrinsic module procedure `name` the front end
/// does not implement.
pub(super) fn unsupported_module_procedure(name: &str) -> Option<String> {
    let (module, _) = UNSUPPORTED_MODULE_PROCEDURES
        .iter()
        .find(|(_, names)| names.contains(&name))?;
    Some(format!(
        "the {} procedure {} is not supported",
        module.to_ascii_uppercase(),
        name.to_ascii_uppercase()
    ))
}

impl SemaCtx {
    pub(super) fn import_external_module(&mut self, mut m: ModuleInterface) {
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
                    Span::DUMMY,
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
                        Span::DUMMY,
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
                    Span::DUMMY,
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
                    Span::DUMMY,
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
                        Span::DUMMY,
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
                    Span::DUMMY,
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
                    Span::DUMMY,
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

    pub(super) fn register_builtin_modules(&mut self) {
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
            ("real128", -1),
            ("input_unit", 5),
            ("output_unit", 6),
            ("error_unit", 0),
            ("iostat_end", -1),
            ("iostat_eor", -2),
            ("character_storage_size", 8),
            ("numeric_storage_size", 32),
            ("file_storage_size", 8),
        ];
        let def_int = self.opts.kinds.int;
        for (k, v) in int_consts {
            env.constants
                .insert(String::from(k), ConstVal::Int(v, def_int));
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
        let c_long_k = self.opts.target.long_width_bytes() as i64;
        let c_ptr_k = self.opts.target.ptr_width_bytes() as i64;
        let c_kinds = [
            ("c_int", 4i64),
            ("c_short", 2),
            ("c_long", c_long_k),
            ("c_long_long", 8),
            ("c_signed_char", 1),
            ("c_size_t", c_ptr_k),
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
            ("c_intptr_t", c_ptr_k),
            ("c_ptrdiff_t", c_ptr_k),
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
            cb.constants
                .insert(String::from(k), ConstVal::Int(v, def_int));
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
        for (module, names) in UNSUPPORTED_MODULE_PROCEDURES {
            let iface = self.modules.get_mut(*module).expect("an intrinsic module");
            for &n in *names {
                iface
                    .intrinsic_names
                    .insert(String::from(n), String::from(n));
            }
        }
        // IEEE_ARITHMETIC makes public what IEEE_EXCEPTIONS does (F2018 17.1).
        let exc = self.modules["ieee_exceptions"].clone();
        let ieee = self
            .modules
            .get_mut("ieee_arithmetic")
            .expect("IEEE_ARITHMETIC");
        ieee.constants.extend(exc.constants);
        ieee.intrinsic_names.extend(exc.intrinsic_names);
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

fn remap_proc_sig(sig: &mut ModuleProcSig, id_map: &BTreeMap<DerivedId, DerivedId>) {
    sig.proc_id = None;
    remap_ftype(&mut sig.ret_type, id_map);
    for p in &mut sig.params {
        remap_ftype(&mut p.ty, id_map);
    }
}
