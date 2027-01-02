//! Fortran declaration storage validation, linkage naming, interface binding, and type rules.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::ast::*;
use super::super::diag::{FortranError, Phase};
use super::super::span::Span;
use super::super::types::*;
use super::const_eval::{ConstEnv, ConstProcScope, eval_const_expr};
use super::data_init::*;
use super::{MAX_STATIC_OBJECT_BYTES, ModuleProcSig, SemaCtx};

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
    span: Span,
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
    span: Span,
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

/// Validate and normalize a `BIND(C, NAME="...")` binding label per ISO Fortran 2003 15.5.2.
/// Leading and trailing ASCII blanks are stripped; an all-blank `NAME=""` clears the C binding
/// label (keeping `bind_c` active while falling back to default Fortran mangling).
pub(crate) fn validate_bind_c_name(
    bind_c: &Option<Option<String>>,
    span: Span,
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
    span: Span,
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
    span: Span,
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
    span: Span,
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

pub(crate) fn check_derived_group_layout(ctx: &mut SemaCtx, group: &[(DerivedId, Span)]) {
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
    span: Span,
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

pub(crate) fn resolve_entity_char_len(
    base_ty: BaseType,
    cl: &CharLenSpec,
    env: &ConstEnv<'_>,
    span: Span,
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

/// The names to which `decls` give the TARGET or the VOLATILE attribute.
pub(crate) fn shared_names(decls: &[DeclStmt]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for d in decls {
        match d {
            DeclStmt::TypeDecl {
                attrs, entities, ..
            } if (attrs.iter()).any(|a| matches!(a, AttrSpec::Target | AttrSpec::Volatile)) => {
                out.extend(entities.iter().map(|e| e.name.clone()));
            }
            DeclStmt::Target { items, .. } => out.extend(items.iter().map(|(n, _)| n.clone())),
            _ => {}
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_implicit_rules(
    ctx: &mut SemaCtx,
    rules: &[ImplicitRule],
    span: Span,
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
