//! Multi-module semantic analysis, generic instantiation, and macro expansion for C3.

mod builtins;
mod eval;
mod expr;
mod stmt;
mod types_resolve;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::Target;

use super::ast::{
    AliasDecl, Attribute, BitstructDecl, ConstDecl, ContractClause, EnumDecl, FnDecl,
    InterfaceDecl, MacroDecl, ModuleFile, ModuleSection, StructDecl, TopDecl, TypeExpr,
    TypedefDecl, VarDecl,
};
use super::diag::{C3Error, Phase};
use super::hir::{
    EntryKind, ExternFnInfo, FaultId, FaultInfo, FnId, GlobalId, GlobalInit, IfaceImplEntry,
    LocalId, LocalInfo, TypedFn, TypedGlobal, TypedProgram,
};
use super::span::Span;
use super::types::{
    ConstVal, InterfaceLayout, InterfaceMethodSig, TypeId, TypeTable, fnv1a_64_nonzero,
};

/// A named input module unit fed to semantic analysis.
#[derive(Debug, Clone)]
pub struct SourceUnit {
    pub default_module: String,
    pub file_name: String,
    /// When true (auto-discovered imports during per-file `-c` emission), `@export`
    /// items are imported as external declarations instead of re-emitted.
    pub external_only: bool,
    pub file: ModuleFile,
}

#[derive(Debug, Clone)]
pub(crate) struct FnSig {
    pub is_extern: bool,
    pub name: String,
    pub link_name: String,
    pub params: Vec<FnParamSig>,
    pub is_variadic: bool,
    pub ret: TypeId,
    pub is_exported: bool,
    pub is_external_linkage: bool,
    pub is_noreturn: bool,
    pub is_test: bool,
    pub init_priority: Option<Option<u32>>,
    pub is_finalizer: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct FnParamSig {
    pub name: Option<String>,
    pub ty: TypeId,
    pub default: Option<super::ast::Expr>,
    pub vararg_elem: Option<TypeId>,
}

#[derive(Debug, Clone)]
pub(crate) struct GlobalInfo {
    pub id: GlobalId,
    pub name: String,
    pub link_name: String,
    pub ty: TypeId,
    pub is_const: bool,
    pub is_tlocal: bool,
    pub is_extern: bool,
    pub is_exported: bool,
    pub is_external_linkage: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Visibility {
    Public,
    Private,
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum OperatorKind {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    Eq,
    Ne,
    Neg,
    BitNot,
    Index,
    IndexAssign,
    IndexRef,
    Len,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    ModAssign,
    BitAndAssign,
    BitOrAssign,
    BitXorAssign,
    ShlAssign,
    ShrAssign,
}

#[derive(Debug, Clone)]
pub(crate) struct ModuleScope {
    pub imports: Vec<String>,
    pub types: BTreeMap<String, TypeId>,
    pub consts: BTreeMap<String, (TypeId, ConstVal)>,
    pub faults: BTreeMap<String, FaultId>,
    pub globals: BTreeMap<String, GlobalId>,
    pub fns: BTreeMap<String, FnId>,
    pub macros: BTreeMap<String, MacroDecl>,
    pub fn_aliases: BTreeMap<String, (Vec<String>, Vec<super::ast::GenericArg>)>,
    pub item_vis: BTreeMap<String, (Visibility, usize)>,
}

impl ModuleScope {
    fn new() -> Self {
        Self {
            imports: Vec::new(),
            types: BTreeMap::new(),
            consts: BTreeMap::new(),
            faults: BTreeMap::new(),
            globals: BTreeMap::new(),
            fns: BTreeMap::new(),
            macros: BTreeMap::new(),
            fn_aliases: BTreeMap::new(),
            item_vis: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct GenericModuleTemplate {
    pub sections: Vec<(usize, ModuleSection)>,
}

#[derive(Debug, Clone)]
pub(crate) struct GenericItemTemplate {
    pub unit_idx: usize,
    pub generic_params: Vec<super::ast::GenericParam>,
    pub imports: Vec<super::ast::ImportDecl>,
    pub sec_attrs: Vec<Attribute>,
    pub decl: TopDecl,
    pub methods: Vec<(usize, TopDecl)>,
}

/// Compile-time configuration for semantic analysis (`$feature` flags and `$embed` payloads).
#[derive(Debug, Clone, Default)]
pub struct SemaConfig {
    pub features: BTreeSet<String>,
    pub embedded_files: BTreeMap<String, Vec<u8>>,
}

/// Analyze one or more parsed C3 source units into a typed HIR program.
pub fn analyze_units(units: &[SourceUnit], target: Target) -> Result<TypedProgram, Vec<C3Error>> {
    analyze_units_with_config(units, target, &SemaConfig::default())
}

/// Analyze one or more parsed C3 source units with explicit feature flags and embedded files.
pub fn analyze_units_with_config(
    units: &[SourceUnit],
    target: Target,
    cfg: &SemaConfig,
) -> Result<TypedProgram, Vec<C3Error>> {
    let mut a = Analyzer::new(target, cfg);
    a.run(units);
    if a.errors.is_empty() {
        Ok(a.finish())
    } else {
        Err(a.errors)
    }
}

pub(crate) struct Analyzer {
    pub(crate) target: Target,
    pub(crate) types: TypeTable,
    pub(crate) modules: BTreeMap<String, ModuleScope>,
    pub(crate) generic_templates: BTreeMap<String, GenericModuleTemplate>,
    pub(crate) generic_instances: BTreeMap<String, String>,
    pub(crate) generic_inst_mods: BTreeSet<String>,
    pub(crate) generic_items: BTreeMap<(String, String), GenericItemTemplate>,
    pub(crate) generic_item_instances: BTreeMap<String, String>,
    pub(crate) builtin_generic_items: BTreeMap<String, String>,
    pub(crate) generic_inst_origin: BTreeMap<String, (String, usize)>,
    pub(crate) faults: Vec<FaultInfo>,
    pub(crate) fn_sigs: Vec<FnSig>,
    pub(crate) extern_fns: Vec<ExternFnInfo>,
    pub(crate) methods: BTreeMap<(TypeId, String), FnId>,
    pub(crate) method_vis: BTreeMap<(TypeId, String), (String, Visibility, usize)>,
    pub(crate) macro_methods: BTreeMap<(TypeId, String), (String, usize, MacroDecl)>,
    pub(crate) macro_units: BTreeMap<(String, String), usize>,
    pub(crate) operators: BTreeMap<(TypeId, OperatorKind), Vec<FnId>>,
    pub(crate) symmetric_ops: BTreeMap<(TypeId, OperatorKind), Vec<FnId>>,
    pub(crate) globals: Vec<GlobalInfo>,
    pub(crate) global_inits: Vec<Option<GlobalInit>>,
    pub(crate) typed_fns: Vec<TypedFn>,
    pub(crate) pending_fn_bodies: Vec<(String, usize, FnId, FnDecl)>,
    pub(crate) pending_structs: Vec<(String, TypeId, StructDecl)>,
    pub(crate) pending_interfaces: Vec<(String, TypeId, InterfaceDecl)>,
    pub(crate) struct_interfaces: Vec<(String, TypeId, Vec<TypeExpr>, Span)>,
    pub(crate) used_iface_impls: BTreeSet<(TypeId, TypeId)>,
    pub(crate) pending_aliases: Vec<(String, AliasDecl)>,
    pub(crate) pending_typedefs: Vec<(String, TypeId, TypedefDecl)>,
    pub(crate) pending_bitstructs: Vec<(String, TypeId, BitstructDecl)>,
    pub(crate) pending_consts: Vec<(String, ConstDecl)>,
    pub(crate) pending_globals: Vec<(String, usize, GlobalId, VarDecl)>,
    pub(crate) pending_enums: Vec<(String, TypeId, EnumDecl)>,
    pub(crate) entry_fn: Option<FnId>,
    pub(crate) entry_kind: EntryKind,
    pub(crate) errors: Vec<C3Error>,
    pub(crate) next_label_id: u32,
    pub(crate) next_lambda_id: u32,
    /// Active generic substitution map during generic instantiation.
    pub(crate) generic_type_env: BTreeMap<String, TypeId>,
    pub(crate) generic_const_env: BTreeMap<String, ConstVal>,
    /// Current module and source unit being analyzed.
    pub(crate) unit_files: Vec<String>,
    pub(crate) unit_external_only: Vec<bool>,
    pub(crate) cur_mod: String,
    pub(crate) cur_unit_idx: usize,
    /// Function-local checking state.
    pub(crate) cur_fn_name: String,
    pub(crate) cur_fn_ret: TypeId,
    pub(crate) cur_fn_ensures: Vec<ContractClause>,
    pub(crate) cur_locals: Vec<LocalInfo>,
    pub(crate) scopes: Vec<BTreeMap<String, ScopeBinding>>,
    /// Locals of optional type `T?` proven non-fault on the current control-flow path.
    pub(crate) unwrapped_opt_locals: BTreeMap<LocalId, TypeId>,
    pub(crate) loop_stack: Vec<LoopTarget>,
    pub(crate) macro_depth: u32,
    /// Hygienic `#expr` macro parameter frames: each frame maps `param_name -> (arg_expr, caller_scope_depth)`.
    pub(crate) macro_expr_frames: Vec<BTreeMap<String, (super::ast::Expr, usize)>>,
    /// Trailing `@body` macro blocks: `(param_names, body_stmts, caller_scope_depth, caller_macro_ret_depth)`.
    pub(crate) macro_body_frames: Vec<(Vec<String>, Vec<super::ast::Stmt>, usize, usize)>,
    /// Variadic macro extra arguments (`$vacount`, `$vaarg`, `$vasplat`).
    pub(crate) macro_va_frames: Vec<(Vec<super::ast::Expr>, usize)>,
    /// Active macro return targets so `return` anywhere inside a macro returns from the macro.
    pub(crate) macro_ret_stack: Vec<MacroReturnTarget>,
    /// Active macro defining `(module_name, unit_idx)` stack for visibility checks inside macros.
    pub(crate) macro_owner_stack: Vec<(String, usize)>,
    /// Active compile-time `$var` and `$Type` bindings (for `$for`/`$foreach` and macro `$` params).
    pub(crate) ct_var_env: BTreeMap<String, ConstVal>,
    pub(crate) ct_type_env: BTreeMap<String, TypeId>,
    /// Enabled `$feature(...)` flags and preloaded `$embed(...)` byte blobs.
    pub(crate) features: BTreeSet<String>,
    pub(crate) embedded_files: BTreeMap<String, Vec<u8>>,
}

#[derive(Debug, Clone)]
pub(crate) struct MacroReturnTarget {
    pub exit_label: u32,
    pub expected_ty: Option<TypeId>,
    pub result_local: Option<LocalId>,
    pub result_ty: Option<TypeId>,
    pub used_return: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum ScopeBinding {
    Local(LocalId),
    StaticGlobal(GlobalId),
}

#[derive(Debug, Clone)]
pub(crate) struct LoopTarget {
    pub label: Option<String>,
    pub label_id: u32,
    pub is_switch: bool,
    pub is_break_only: bool,
    pub scrut_ty: Option<TypeId>,
}

impl Analyzer {
    fn new(target: Target, cfg: &SemaConfig) -> Self {
        let mut a = Self {
            target,
            types: TypeTable::new(target),
            modules: BTreeMap::new(),
            generic_templates: BTreeMap::new(),
            generic_instances: BTreeMap::new(),
            generic_inst_mods: BTreeSet::new(),
            generic_items: BTreeMap::new(),
            generic_item_instances: BTreeMap::new(),
            builtin_generic_items: BTreeMap::new(),
            generic_inst_origin: BTreeMap::new(),
            faults: Vec::new(),
            fn_sigs: Vec::new(),
            extern_fns: Vec::new(),
            methods: BTreeMap::new(),
            method_vis: BTreeMap::new(),
            macro_methods: BTreeMap::new(),
            macro_units: BTreeMap::new(),
            operators: BTreeMap::new(),
            symmetric_ops: BTreeMap::new(),
            globals: Vec::new(),
            global_inits: Vec::new(),
            typed_fns: Vec::new(),
            pending_fn_bodies: Vec::new(),
            pending_structs: Vec::new(),
            pending_interfaces: Vec::new(),
            struct_interfaces: Vec::new(),
            used_iface_impls: BTreeSet::new(),
            pending_aliases: Vec::new(),
            pending_typedefs: Vec::new(),
            pending_bitstructs: Vec::new(),
            pending_consts: Vec::new(),
            pending_globals: Vec::new(),
            pending_enums: Vec::new(),
            entry_fn: None,
            entry_kind: EntryKind::None,
            errors: Vec::new(),
            next_label_id: 1,
            next_lambda_id: 1,
            generic_type_env: BTreeMap::new(),
            generic_const_env: BTreeMap::new(),
            unit_files: Vec::new(),
            unit_external_only: Vec::new(),
            cur_mod: String::new(),
            cur_unit_idx: 0,
            cur_fn_name: String::new(),
            cur_fn_ret: TypeId::VOID,
            cur_fn_ensures: Vec::new(),
            cur_locals: Vec::new(),
            scopes: Vec::new(),
            unwrapped_opt_locals: BTreeMap::new(),
            loop_stack: Vec::new(),
            macro_depth: 0,
            macro_expr_frames: Vec::new(),
            macro_body_frames: Vec::new(),
            macro_va_frames: Vec::new(),
            macro_ret_stack: Vec::new(),
            macro_owner_stack: Vec::new(),
            ct_var_env: BTreeMap::new(),
            ct_type_env: BTreeMap::new(),
            features: cfg.features.clone(),
            embedded_files: cfg.embedded_files.clone(),
        };
        a.seed_target_features(target);
        a.seed_builtin_aliases();
        a
    }

    fn seed_target_features(&mut self, target: Target) {
        self.features.insert(String::from("ARCH_64_BIT"));
        self.features.insert(String::from("LITTLE_ENDIAN"));
        self.features.insert(String::from("NATIVE_I128"));
        self.features.insert(String::from("SAFE_MODE"));
        self.features.insert(String::from("PRINT_PANIC"));
        if !self.features.contains("NO_LIBC") {
            self.features.insert(String::from("LIBC"));
        }
        match target {
            Target::LinuxX64 | Target::WindowsX64 => {
                self.features.insert(String::from("X86_64"));
            }
            Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => {
                self.features.insert(String::from("AARCH64"));
                self.features.insert(String::from("ARM64"));
            }
        }
        match target.binary_format() {
            crate::BinaryFormat::MachO => {
                self.features.insert(String::from("DARWIN"));
                self.features.insert(String::from("MACOS"));
                self.features.insert(String::from("POSIX"));
                self.features.insert(String::from("BSD"));
            }
            crate::BinaryFormat::Elf => {
                self.features.insert(String::from("LINUX"));
                self.features.insert(String::from("POSIX"));
            }
            crate::BinaryFormat::Pe => {
                self.features.insert(String::from("WIN32"));
            }
        }
    }

    pub(crate) fn attrs_enabled(&mut self, attrs: &[Attribute]) -> bool {
        for a in attrs {
            if a.name == "feat" && !a.args.is_empty() {
                let any_ok = a.args.iter().any(|arg| self.eval_feature_expr(arg));
                if !any_ok {
                    return false;
                }
            }
            if a.name == "if"
                && let Some(cond) = a.args.first()
                && let Some(cv) = self.eval_const_expr(cond)
                && !const_is_truthy(&cv)
            {
                return false;
            }
        }
        true
    }

    fn seed_builtin_aliases(&mut self) {
        // C3's built-in prelude types: `String = char[]`, `ZString = char*`, `WString = ushort*`.
        let mut prelude = ModuleScope::new();
        prelude.types.insert(String::from("String"), TypeId::STRING);
        prelude
            .types
            .insert(String::from("ZString"), TypeId::CHAR_PTR);
        let wstr = self.types.make_ptr(TypeId::USHORT);
        prelude.types.insert(String::from("WString"), wstr);
        prelude
            .types
            .insert(String::from("Allocator"), TypeId::VOID_PTR);
        self.modules.insert(String::from("__prelude__"), prelude);
    }

    pub(crate) fn err(&mut self, span: Span, msg: impl Into<String>) {
        let mut e = C3Error::new(Phase::Sema, span, msg);
        if let Some(fname) = self.unit_files.get(self.cur_unit_idx)
            && !fname.is_empty()
        {
            e = e.with_file(fname.clone());
        }
        self.errors.push(e);
    }

    fn effective_vis_origin<'a>(&'a self, mod_name: &'a str, unit: usize) -> (&'a str, usize) {
        if let Some((orig_mod, orig_unit)) = self.generic_inst_origin.get(mod_name) {
            (orig_mod.as_str(), *orig_unit)
        } else {
            (mod_name, unit)
        }
    }

    pub(crate) fn check_method_visibility(&mut self, recv: TypeId, name: &str, span: Span) {
        let vis_info = self.method_vis.get(&(recv, String::from(name))).cloned();
        let Some((raw_target_mod, vis, raw_def_unit)) = vis_info else {
            return;
        };
        let (target_mod, def_unit) = self.effective_vis_origin(&raw_target_mod, raw_def_unit);
        let (raw_eff_mod, raw_eff_unit) = self
            .macro_owner_stack
            .last()
            .map(|(m, u)| (m.as_str(), *u))
            .unwrap_or((self.cur_mod.as_str(), self.cur_unit_idx));
        let (eff_mod, eff_unit) = self.effective_vis_origin(raw_eff_mod, raw_eff_unit);
        match vis {
            Visibility::Public => {}
            Visibility::Private => {
                if target_mod != eff_mod {
                    self.err(
                        span,
                        format!("method `{name}` in module `{target_mod}` is @private"),
                    );
                }
            }
            Visibility::Local => {
                if target_mod != eff_mod || def_unit != eff_unit {
                    self.err(
                        span,
                        format!("method `{name}` in module `{target_mod}` is @local"),
                    );
                }
            }
        }
    }

    pub(crate) fn alloc_label(&mut self) -> u32 {
        let id = self.next_label_id;
        self.next_label_id += 1;
        id
    }

    fn run(&mut self, units: &[SourceUnit]) {
        self.unit_files = units.iter().map(|u| u.file_name.clone()).collect();
        self.unit_external_only = units.iter().map(|u| u.external_only).collect();
        // Pass 1: collect non-generic sections & generic module templates.
        let mut concrete_sections: Vec<(usize, String, ModuleSection)> = Vec::new();
        for (unit_idx, unit) in units.iter().enumerate() {
            for sec in &unit.file.sections {
                let mname = if sec.name.is_empty() {
                    unit.default_module.clone()
                } else {
                    sec.name.join("::")
                };
                if !sec.generic_params.is_empty() {
                    // Check @feat immediately; defer @if until generic params are bound.
                    let feat_ok = sec.attrs.iter().all(|a| {
                        a.name != "feat"
                            || a.args.is_empty()
                            || a.args.iter().any(|arg| self.eval_feature_expr(arg))
                    });
                    if !feat_ok {
                        continue;
                    }
                    self.generic_templates
                        .entry(mname)
                        .or_insert_with(|| GenericModuleTemplate {
                            sections: Vec::new(),
                        })
                        .sections
                        .push((unit_idx, sec.clone()));
                } else {
                    if !self.attrs_enabled(&sec.attrs) {
                        continue;
                    }
                    concrete_sections.push((unit_idx, mname, sec.clone()));
                }
            }
        }

        // Pass 2: register imports, types (placeholders), faults, macros, and item-level generic templates.
        for (unit_idx, mname, sec) in &concrete_sections {
            self.cur_unit_idx = *unit_idx;
            self.register_section_pass1(mname, sec);
        }

        // Attach non-generic method declarations targeting item-level generic types (`Atomic.load`, etc.)
        // BEFORE Pass 3 so generic instantiations triggered during layout already have all methods.
        self.attach_generic_item_methods(&concrete_sections);

        // Pass 3: resolve aliases, typedefs, enums, bitstructs, struct layouts, interfaces, consts.
        self.resolve_pending_types_and_consts();

        // Pass 4: register globals and function signatures (including methods and operators).
        for (unit_idx, mname, sec) in &concrete_sections {
            self.cur_unit_idx = *unit_idx;
            self.register_section_pass2(mname, sec);
        }

        // Verify explicitly declared struct interfaces after all methods are registered.
        self.verify_declared_interfaces();

        // Pass 5: resolve global initializers and check function bodies.
        // Loop because generic instantiations may queue more functions/types.
        let mut body_cursor = 0usize;
        let mut global_cursor = 0usize;
        loop {
            self.resolve_pending_types_and_consts();
            while global_cursor < self.pending_globals.len() {
                let (mname, uidx, gid, decl) = self.pending_globals[global_cursor].clone();
                global_cursor += 1;
                self.cur_unit_idx = uidx;
                self.check_global_init(&mname, gid, &decl);
            }
            if body_cursor >= self.pending_fn_bodies.len() {
                break;
            }
            let (mname, uidx, fid, decl) = self.pending_fn_bodies[body_cursor].clone();
            body_cursor += 1;
            self.cur_unit_idx = uidx;
            self.check_fn_body(&mname, fid, &decl);
        }
    }

    pub(crate) fn record_vis(
        &mut self,
        mname: &str,
        item: &str,
        item_attrs: &[Attribute],
        sec_attrs: &[Attribute],
    ) {
        let vis = visibility_of(item_attrs, sec_attrs);
        if vis != Visibility::Public
            && let Some(m) = self.modules.get_mut(mname)
        {
            m.item_vis
                .insert(String::from(item), (vis, self.cur_unit_idx));
        }
    }

    pub(crate) fn check_visibility(&mut self, target_mod: &str, name: &str, span: Span) {
        let vis_info = self
            .modules
            .get(target_mod)
            .and_then(|m| m.item_vis.get(name))
            .copied();
        let Some((vis, raw_def_unit)) = vis_info else {
            return;
        };
        let (eff_target_mod, def_unit) = self.effective_vis_origin(target_mod, raw_def_unit);
        let (raw_eff_mod, raw_eff_unit) = self
            .macro_owner_stack
            .last()
            .map(|(m, u)| (m.as_str(), *u))
            .unwrap_or((self.cur_mod.as_str(), self.cur_unit_idx));
        let (eff_mod, eff_unit) = self.effective_vis_origin(raw_eff_mod, raw_eff_unit);
        match vis {
            Visibility::Public => {}
            Visibility::Private => {
                if eff_target_mod != eff_mod {
                    self.err(
                        span,
                        format!("symbol `{name}` in module `{target_mod}` is @private"),
                    );
                }
            }
            Visibility::Local => {
                if eff_target_mod != eff_mod || def_unit != eff_unit {
                    self.err(
                        span,
                        format!("symbol `{name}` in module `{target_mod}` is @local"),
                    );
                }
            }
        }
    }

    pub(crate) fn find_method_for_type(
        &self,
        concrete_ty: TypeId,
        method_name: &str,
    ) -> Option<(FnId, u64)> {
        let base_concrete = self.types.unwrap_distinct(concrete_ty);
        if let Some(&fid) = self
            .methods
            .get(&(concrete_ty, String::from(method_name)))
            .or_else(|| {
                self.methods
                    .get(&(base_concrete, String::from(method_name)))
            })
        {
            return Some((fid, 0));
        }
        for (off, anc_ty) in self.types.inline_ancestors(concrete_ty) {
            let anc_base = self.types.unwrap_distinct(anc_ty);
            if let Some(&fid) = self
                .methods
                .get(&(anc_ty, String::from(method_name)))
                .or_else(|| self.methods.get(&(anc_base, String::from(method_name))))
            {
                return Some((fid, off));
            }
        }
        None
    }

    pub(crate) fn type_implements_interface(
        &self,
        concrete_ty: TypeId,
        iface_ty: TypeId,
    ) -> Result<(), String> {
        let Some(il) = self.types.interface_layout(iface_ty) else {
            return Ok(());
        };
        for m in &il.methods {
            if m.is_optional {
                continue;
            }
            let Some((fid, _)) = self.find_method_for_type(concrete_ty, &m.name) else {
                return Err(format!(
                    "type `{}` does not implement interface `{}`: missing method `{}`",
                    self.types.type_name(concrete_ty),
                    il.name,
                    m.name
                ));
            };
            let sig = &self.fn_sigs[fid.0 as usize];
            let impl_args = sig.params.len().saturating_sub(1);
            if impl_args != m.params.len() {
                return Err(format!(
                    "type `{}` method `{}` takes {} arg(s), interface `{}` expects {}",
                    self.types.type_name(concrete_ty),
                    m.name,
                    impl_args,
                    il.name,
                    m.params.len()
                ));
            }
            if sig.ret != m.ret {
                return Err(format!(
                    "type `{}` method `{}` returns `{}`, interface `{}` expects `{}`",
                    self.types.type_name(concrete_ty),
                    m.name,
                    self.types.type_name(sig.ret),
                    il.name,
                    self.types.type_name(m.ret)
                ));
            }
            for (i, (&exp_p, got_p)) in m.params.iter().zip(sig.params.iter().skip(1)).enumerate() {
                if got_p.ty != exp_p {
                    return Err(format!(
                        "type `{}` method `{}` param {} has type `{}`, interface `{}` expects `{}`",
                        self.types.type_name(concrete_ty),
                        m.name,
                        i + 1,
                        self.types.type_name(got_p.ty),
                        il.name,
                        self.types.type_name(exp_p)
                    ));
                }
            }
        }
        Ok(())
    }

    fn verify_declared_interfaces(&mut self) {
        let decls = core::mem::take(&mut self.struct_interfaces);
        for (mname, stid, ifaces, span) in decls {
            self.cur_mod = mname;
            for te in ifaces {
                let itid = self.resolve_type(&te);
                if self.types.is_interface(itid) {
                    if let Err(msg) = self.type_implements_interface(stid, itid) {
                        self.err(span, msg);
                    } else {
                        self.used_iface_impls.insert((stid, itid));
                    }
                } else {
                    self.err(
                        te.span,
                        format!("`{}` is not an interface", self.types.type_name(itid)),
                    );
                }
            }
        }
    }

    pub(crate) fn register_section_pass1(&mut self, mname: &str, sec: &ModuleSection) {
        self.cur_mod = String::from(mname);
        let scope = self
            .modules
            .entry(String::from(mname))
            .or_insert_with(ModuleScope::new);
        let prelude_name = String::from("__prelude__");
        if !scope.imports.contains(&prelude_name) {
            scope.imports.push(prelude_name);
        }
        for imp in &sec.imports {
            let p = imp.path.join("::");
            if !scope.imports.contains(&p) {
                scope.imports.push(p);
            }
        }
        let decls = self.flatten_ct_top_decls(&sec.decls);
        for decl in decls {
            if let Some((item_name, gparams, is_builtin)) = generic_item_info(&decl) {
                if is_builtin {
                    self.builtin_generic_items
                        .insert(item_name.clone(), String::from(mname));
                }
                self.generic_items.insert(
                    (String::from(mname), item_name),
                    GenericItemTemplate {
                        unit_idx: self.cur_unit_idx,
                        generic_params: gparams,
                        imports: sec.imports.clone(),
                        sec_attrs: sec.attrs.clone(),
                        decl,
                        methods: Vec::new(),
                    },
                );
                continue;
            }
            match decl {
                TopDecl::Struct(s) => {
                    let packed = has_attr(&s.attrs, "packed");
                    let tid = self.types.alloc_struct_placeholder(
                        format!("{mname}::{}", s.name),
                        s.is_union,
                        packed,
                    );
                    self.modules
                        .get_mut(mname)
                        .unwrap()
                        .types
                        .insert(s.name.clone(), tid);
                    if has_attr(&s.attrs, "builtin") {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .types
                            .insert(s.name.clone(), tid);
                    }
                    self.record_vis(mname, &s.name, &s.attrs, &sec.attrs);
                    if !s.interfaces.is_empty() {
                        self.struct_interfaces.push((
                            String::from(mname),
                            tid,
                            s.interfaces.clone(),
                            s.span,
                        ));
                    }
                    self.pending_structs.push((String::from(mname), tid, s));
                }
                TopDecl::Interface(iface) => {
                    let tid = self
                        .types
                        .add_interface_placeholder(format!("{mname}::{}", iface.name));
                    self.modules
                        .get_mut(mname)
                        .unwrap()
                        .types
                        .insert(iface.name.clone(), tid);
                    if has_attr(&iface.attrs, "builtin") {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .types
                            .insert(iface.name.clone(), tid);
                    }
                    self.record_vis(mname, &iface.name, &iface.attrs, &sec.attrs);
                    self.pending_interfaces
                        .push((String::from(mname), tid, iface));
                }
                TopDecl::Enum(e) => {
                    let placeholder = self.types.add_enum(super::types::EnumLayout {
                        name: format!("{mname}::{}", e.name),
                        backing: TypeId::INT,
                        is_constset: e.is_constset,
                        is_inline_backing: e.is_inline_backing,
                        assoc_fields: Vec::new(),
                        variants: Vec::new(),
                    });
                    self.modules
                        .get_mut(mname)
                        .unwrap()
                        .types
                        .insert(e.name.clone(), placeholder);
                    if has_attr(&e.attrs, "builtin") {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .types
                            .insert(e.name.clone(), placeholder);
                    }
                    self.record_vis(mname, &e.name, &e.attrs, &sec.attrs);
                    self.pending_enums
                        .push((String::from(mname), placeholder, e));
                }
                TopDecl::FaultDef(f) => {
                    let decl_builtin = has_attr(&f.attrs, "builtin");
                    for (idx, (fname, _sp)) in f.names.into_iter().enumerate() {
                        let iattrs = f.item_attrs.get(idx).map(|v| v.as_slice()).unwrap_or(&[]);
                        if !self.attrs_enabled(iattrs) {
                            continue;
                        }
                        let fid = FaultId(self.faults.len() as u32 + 1);
                        self.faults.push(FaultInfo {
                            id: fid,
                            name: fname.clone(),
                            qualified: format!("{mname}::{fname}"),
                        });
                        self.modules
                            .get_mut(mname)
                            .unwrap()
                            .faults
                            .insert(fname.clone(), fid);
                        if decl_builtin || has_attr(iattrs, "builtin") {
                            self.modules
                                .get_mut("__prelude__")
                                .unwrap()
                                .faults
                                .insert(fname.clone(), fid);
                        }
                        self.record_vis(mname, &fname, &f.attrs, &sec.attrs);
                    }
                }
                TopDecl::Alias(al) => {
                    self.record_vis(mname, &al.name, &al.attrs, &sec.attrs);
                    self.pending_aliases.push((String::from(mname), al));
                }
                TopDecl::Typedef(td) => {
                    let placeholder = self.types.add_distinct(
                        format!("{mname}::{}", td.name),
                        TypeId::VOID,
                        td.is_inline,
                    );
                    self.modules
                        .get_mut(mname)
                        .unwrap()
                        .types
                        .insert(td.name.clone(), placeholder);
                    if has_attr(&td.attrs, "builtin") {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .types
                            .insert(td.name.clone(), placeholder);
                    }
                    self.record_vis(mname, &td.name, &td.attrs, &sec.attrs);
                    self.pending_typedefs
                        .push((String::from(mname), placeholder, td));
                }
                TopDecl::Bitstruct(bs) => {
                    let placeholder = self
                        .types
                        .alloc_bitstruct_placeholder(format!("{mname}::{}", bs.name));
                    self.modules
                        .get_mut(mname)
                        .unwrap()
                        .types
                        .insert(bs.name.clone(), placeholder);
                    if has_attr(&bs.attrs, "builtin") {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .types
                            .insert(bs.name.clone(), placeholder);
                    }
                    self.record_vis(mname, &bs.name, &bs.attrs, &sec.attrs);
                    self.pending_bitstructs
                        .push((String::from(mname), placeholder, bs));
                }
                TopDecl::Const(c) => {
                    self.record_vis(mname, &c.name, &c.attrs, &sec.attrs);
                    self.pending_consts.push((String::from(mname), c));
                }
                TopDecl::Macro(m) => {
                    if m.receiver_type.is_none() {
                        self.record_vis(mname, &m.name, &m.attrs, &sec.attrs);
                        self.macro_units
                            .insert((String::from(mname), m.name.clone()), self.cur_unit_idx);
                        if has_attr(&m.attrs, "builtin") {
                            self.macro_units.insert(
                                (String::from("__prelude__"), m.name.clone()),
                                self.cur_unit_idx,
                            );
                            self.modules
                                .get_mut("__prelude__")
                                .unwrap()
                                .macros
                                .insert(m.name.clone(), m.clone());
                        }
                        self.modules
                            .get_mut(mname)
                            .unwrap()
                            .macros
                            .insert(m.name.clone(), m);
                    }
                }
                TopDecl::CtAssert { cond, msg, span } => {
                    if let Some(v) = self.eval_const_expr(&cond)
                        && !const_is_truthy(&v)
                    {
                        let m = msg
                            .as_ref()
                            .and_then(|e| self.eval_const_expr(e))
                            .and_then(|cv| match cv {
                                ConstVal::String(b) => String::from_utf8(b).ok(),
                                _ => None,
                            })
                            .unwrap_or_else(|| String::from("$assert failed"));
                        self.err(span, m);
                    }
                }
                TopDecl::CtError { msg, span } => {
                    let m = self
                        .eval_const_expr(&msg)
                        .and_then(|cv| match cv {
                            ConstVal::String(b) => String::from_utf8(b).ok(),
                            _ => None,
                        })
                        .unwrap_or_else(|| String::from("$error"));
                    self.err(span, m);
                }
                _ => {}
            }
        }
    }

    pub(crate) fn resolve_pending_types_and_consts(&mut self) {
        // Resolve aliases first (may alias primitive or named types).
        let aliases = core::mem::take(&mut self.pending_aliases);
        for (mname, al) in aliases {
            self.cur_mod = mname.clone();
            let is_builtin = has_attr(&al.attrs, "builtin");
            match al.target {
                super::ast::AliasTarget::Type(ty_expr) => {
                    let tid = self.resolve_type(&ty_expr);
                    if is_builtin {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .types
                            .insert(al.name.clone(), tid);
                    }
                    self.modules
                        .get_mut(&mname)
                        .unwrap()
                        .types
                        .insert(al.name, tid);
                }
                super::ast::AliasTarget::Path { path, generic_args } => {
                    if is_builtin {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .fn_aliases
                            .insert(al.name.clone(), (path.clone(), generic_args.clone()));
                    }
                    self.modules
                        .get_mut(&mname)
                        .unwrap()
                        .fn_aliases
                        .insert(al.name, (path, generic_args));
                }
                super::ast::AliasTarget::CondType {
                    cond,
                    then_ty,
                    else_ty,
                } => {
                    let chosen = if self
                        .eval_const_expr(&cond)
                        .is_some_and(|cv| const_is_truthy(&cv))
                    {
                        &then_ty
                    } else {
                        &else_ty
                    };
                    let tid = self.resolve_type(chosen);
                    if is_builtin {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .types
                            .insert(al.name.clone(), tid);
                    }
                    self.modules
                        .get_mut(&mname)
                        .unwrap()
                        .types
                        .insert(al.name, tid);
                }
                super::ast::AliasTarget::ConstType(expr) => {
                    let tid = match self.eval_const_expr(&expr) {
                        Some(ConstVal::Typeid(raw)) => {
                            self.find_type_by_stable_id(raw).unwrap_or(TypeId::INT)
                        }
                        _ => TypeId::INT,
                    };
                    if is_builtin {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .types
                            .insert(al.name.clone(), tid);
                    }
                    self.modules
                        .get_mut(&mname)
                        .unwrap()
                        .types
                        .insert(al.name, tid);
                }
            }
        }

        // Resolve distinct typedefs before consts & structs so `const typeid T = MyType.typeid`
        // and `struct S { MyType x; }` resolve cleanly; layouts refresh after structs finish.
        let typedefs = core::mem::take(&mut self.pending_typedefs);
        for (mname, tid, td) in typedefs {
            self.cur_mod = mname.clone();
            let inner = self.resolve_type(&td.target);
            self.types.finish_distinct(tid, inner, td.is_inline);
            if !td.interfaces.is_empty() {
                self.struct_interfaces
                    .push((mname.clone(), tid, td.interfaces, td.span));
            }
        }

        // Resolve scalar consts first (may be used in array lengths, bitstruct ranges & enum values).
        // Defer typed aggregate consts (struct/bitstruct/array init lists) until layouts finish.
        let consts = core::mem::take(&mut self.pending_consts);
        let mut deferred_consts = Vec::new();
        for (mname, c) in consts {
            self.cur_mod = mname.clone();
            let cty = c.ty.as_ref().map(|t| self.resolve_type(t));
            if let Some(val) = self.eval_const_expr(&c.value) {
                let ty = cty.unwrap_or_else(|| self.const_default_type(&val));
                if has_attr(&c.attrs, "builtin") {
                    self.modules
                        .get_mut("__prelude__")
                        .unwrap()
                        .consts
                        .insert(c.name.clone(), (ty, val.clone()));
                }
                self.modules
                    .get_mut(&mname)
                    .unwrap()
                    .consts
                    .insert(c.name, (ty, val));
            } else {
                deferred_consts.push((mname, cty, c));
            }
        }

        // Resolve bitstructs before structs so structs containing bitstructs get exact sizes.
        let bitstructs = core::mem::take(&mut self.pending_bitstructs);
        for (mname, tid, bs) in bitstructs {
            self.cur_mod = mname.clone();
            self.finish_bitstruct_layout(&mname, tid, &bs);
        }

        // Set enum backing sizes first so structs with enum fields get exact layout,
        // then resolve structs, then evaluate enum associated values (which may be structs).
        let enums = core::mem::take(&mut self.pending_enums);
        for (mname, tid, edecl) in &enums {
            self.cur_mod = mname.clone();
            self.set_enum_backing_layout(mname, *tid, edecl);
        }

        // Resolve structs/unions.
        let structs = core::mem::take(&mut self.pending_structs);
        for (mname, tid, sdecl) in structs {
            self.cur_mod = mname.clone();
            self.finish_struct_layout(&mname, tid, &sdecl);
        }
        self.types.refresh_distinct_layouts();

        // Now resolve deferred aggregate consts (struct/bitstruct/array literals).
        for (mname, cty, c) in deferred_consts {
            self.cur_mod = mname.clone();
            let ty = cty.unwrap_or(TypeId::INT);
            let val = self
                .eval_const_for_type(&c.value, ty)
                .unwrap_or(ConstVal::Int(0));
            if has_attr(&c.attrs, "builtin") {
                self.modules
                    .get_mut("__prelude__")
                    .unwrap()
                    .consts
                    .insert(c.name.clone(), (ty, val.clone()));
            }
            self.modules
                .get_mut(&mname)
                .unwrap()
                .consts
                .insert(c.name, (ty, val));
        }

        // Finish enum variants and associated values now that struct layouts are complete.
        for (mname, tid, edecl) in enums {
            self.cur_mod = mname.clone();
            self.finish_enum_layout(&mname, tid, &edecl);
        }

        // Resolve interface method signatures, then inherit parent interface methods.
        let ifaces = core::mem::take(&mut self.pending_interfaces);
        let mut iface_parents: Vec<(String, TypeId, Vec<TypeExpr>)> = Vec::new();
        for (mname, tid, idecl) in ifaces {
            self.cur_mod = mname.clone();
            let mut methods = Vec::new();
            for m in &idecl.methods {
                let ret = self.resolve_type(&m.ret);
                let mut params = Vec::new();
                for (i, p) in m.params.iter().enumerate() {
                    if i == 0 && (p.ty.is_none() || p.name.as_deref() == Some("self")) {
                        continue;
                    }
                    let base =
                        p.ty.as_ref()
                            .map(|t| self.resolve_type(t))
                            .unwrap_or(TypeId::VOID_PTR);
                    let pty = if p.is_vararg_typed {
                        self.types.make_slice(base)
                    } else if p.is_ref {
                        self.types.make_ptr(base)
                    } else {
                        base
                    };
                    params.push(pty);
                }
                methods.push(InterfaceMethodSig {
                    name: m.name.clone(),
                    params,
                    ret,
                    is_optional: has_attr(&m.attrs, "optional"),
                });
            }
            self.types.finish_interface(
                tid,
                InterfaceLayout {
                    name: format!("{mname}::{}", idecl.name),
                    methods,
                },
            );
            if !idecl.parents.is_empty() {
                iface_parents.push((mname, tid, idecl.parents));
            }
        }
        // Resolve parent interfaces iteratively (handles multi-level inheritance regardless of order).
        for _ in 0..8 {
            let mut changed = false;
            for (mname, tid, parents) in &iface_parents {
                self.cur_mod = mname.clone();
                let mut parent_methods = Vec::new();
                for pte in parents {
                    let ptid = self.resolve_type(pte);
                    if let Some(pl) = self.types.interface_layout(ptid) {
                        parent_methods.extend(pl.methods.clone());
                    }
                }
                if let Some(il) = self.types.interface_layout(*tid).cloned() {
                    let mut combined = il.methods;
                    for pm in parent_methods {
                        if !combined.iter().any(|m| m.name == pm.name) {
                            combined.push(pm);
                            changed = true;
                        }
                    }
                    if changed {
                        self.types.finish_interface(
                            *tid,
                            InterfaceLayout {
                                name: il.name,
                                methods: combined,
                            },
                        );
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    pub(crate) fn register_section_pass2(&mut self, mname: &str, sec: &ModuleSection) {
        self.cur_mod = String::from(mname);
        let decls = self.flatten_ct_top_decls(&sec.decls);
        for decl in decls {
            if generic_item_info(&decl).is_some() {
                continue;
            }
            if let Some(base_tname) = method_generic_receiver_name(&decl)
                && self
                    .generic_items
                    .contains_key(&(String::from(mname), base_tname))
            {
                continue;
            }
            match decl {
                TopDecl::Typedef(_) | TopDecl::Bitstruct(_) | TopDecl::Interface(_) => {}
                TopDecl::Macro(m) => {
                    if let Some(ref recv_ty) = m.receiver_type {
                        let rtid = self.resolve_type(recv_ty);
                        let vis = visibility_of(&m.attrs, &sec.attrs);
                        if vis != Visibility::Public {
                            self.method_vis.insert(
                                (rtid, m.name.clone()),
                                (String::from(mname), vis, self.cur_unit_idx),
                            );
                        }
                        self.macro_methods.insert(
                            (rtid, m.name.clone()),
                            (String::from(mname), self.cur_unit_idx, m),
                        );
                    }
                }
                TopDecl::GlobalVar(gv) => {
                    let ty = gv
                        .ty
                        .as_ref()
                        .map(|t| self.resolve_type(t))
                        .unwrap_or(TypeId::INT);
                    let gid = GlobalId(self.globals.len() as u32);
                    let is_exported = has_attr(&gv.attrs, "export");
                    let vis = visibility_of(&gv.attrs, &sec.attrs);
                    let is_tu_public = vis == Visibility::Public
                        && !mname.starts_with("std::")
                        && !self.generic_inst_mods.contains(mname);
                    let ext_only = self
                        .unit_external_only
                        .get(self.cur_unit_idx)
                        .copied()
                        .unwrap_or(false);
                    let is_extern = gv.is_extern || (ext_only && (is_exported || is_tu_public));
                    let link_name = attr_string(&gv.attrs, "cname")
                        .or_else(|| attr_string(&gv.attrs, "extern"))
                        .or_else(|| attr_string(&gv.attrs, "export"))
                        .unwrap_or_else(|| {
                            if gv.is_extern || is_exported {
                                gv.name.clone()
                            } else {
                                mangle_sym(mname, &gv.name)
                            }
                        });
                    self.globals.push(GlobalInfo {
                        id: gid,
                        name: gv.name.clone(),
                        link_name,
                        ty,
                        is_const: gv.is_const,
                        is_tlocal: gv.is_tlocal,
                        is_extern,
                        is_exported: is_exported && !ext_only,
                        is_external_linkage: !ext_only && is_tu_public && !is_extern,
                    });
                    self.global_inits.push(None);
                    self.record_vis(mname, &gv.name, &gv.attrs, &sec.attrs);
                    self.modules
                        .get_mut(mname)
                        .unwrap()
                        .globals
                        .insert(gv.name.clone(), gid);
                    if has_attr(&gv.attrs, "builtin") {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .globals
                            .insert(gv.name.clone(), gid);
                    }
                    if !is_extern {
                        self.pending_globals.push((
                            String::from(mname),
                            self.cur_unit_idx,
                            gid,
                            gv,
                        ));
                    }
                }
                TopDecl::Fn(f) => {
                    self.register_fn_sig(mname, f, &sec.attrs);
                }
                _ => {}
            }
        }
    }

    fn register_fn_sig(&mut self, mname: &str, f: FnDecl, sec_attrs: &[Attribute]) {
        let ret = self.resolve_type(&f.ret);
        let receiver = f.receiver_type.as_ref().map(|r| self.resolve_type(r));
        let mut params = Vec::new();
        for p in &f.params {
            let (pty, vararg_elem) = if let Some(ref ty_expr) = p.ty {
                let base = self.resolve_type(ty_expr);
                if p.is_vararg_typed {
                    (self.types.make_slice(base), Some(base))
                } else if p.is_ref {
                    (self.types.make_ptr(base), None)
                } else {
                    (base, None)
                }
            } else if let Some(recv) = receiver {
                let t = if p.is_ref {
                    self.types.make_ptr(recv)
                } else {
                    recv
                };
                (t, None)
            } else {
                (TypeId::VOID_PTR, None)
            };
            params.push(FnParamSig {
                name: p.name.clone(),
                ty: pty,
                default: p.default.clone(),
                vararg_elem,
            });
        }

        let ext_only = self
            .unit_external_only
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false);
        let is_exported = has_attr(&f.attrs, "export");
        let vis = visibility_of(&f.attrs, sec_attrs);
        let is_tu_public = vis == Visibility::Public
            && !mname.starts_with("std::")
            && !self.generic_inst_mods.contains(mname);
        let is_extern_effective =
            f.is_extern || f.body.is_none() || (ext_only && (is_exported || is_tu_public));
        let is_noreturn = has_attr(&f.attrs, "noreturn");
        let is_test = (has_attr(&f.attrs, "test")
            || (has_attr(sec_attrs, "test")
                && receiver.is_none()
                && params.is_empty()
                && !is_extern_effective
                && !has_attr(&f.attrs, "private")
                && !has_attr(&f.attrs, "local")
                && (ret == TypeId::VOID || self.types.unwrap_optional(ret) == TypeId::VOID)))
            && !ext_only;
        let init_priority = if has_attr(&f.attrs, "init") && !ext_only {
            Some(attr_int(&f.attrs, "init").map(|v| v as u32))
        } else {
            None
        };
        let is_finalizer = has_attr(&f.attrs, "finalizer") && !ext_only;
        let is_main = receiver.is_none() && f.name == "main" && !is_extern_effective && !ext_only;

        let link_name = attr_string(&f.attrs, "cname")
            .or_else(|| attr_string(&f.attrs, "extern"))
            .or_else(|| attr_string(&f.attrs, "export"))
            .unwrap_or_else(|| {
                if f.is_extern || f.body.is_none() || is_exported {
                    f.name.clone()
                } else if is_main {
                    String::from("__c3_user_main")
                } else if let Some(recv) = receiver {
                    mangle_method(mname, &self.types.type_name(recv), &f.name)
                } else {
                    mangle_sym(mname, &f.name)
                }
            });

        let fid = FnId(self.fn_sigs.len() as u32);
        let sig = FnSig {
            is_extern: is_extern_effective,
            name: f.name.clone(),
            link_name: link_name.clone(),
            params: params.clone(),
            is_variadic: f.is_variadic,
            ret,
            is_exported: is_exported && !ext_only,
            is_external_linkage: !ext_only && is_tu_public && !is_extern_effective && !is_main,
            is_noreturn,
            is_test,
            init_priority,
            is_finalizer,
        };
        self.fn_sigs.push(sig);

        if let Some(recv) = receiver {
            self.methods.insert((recv, f.name.clone()), fid);
            let vis = visibility_of(&f.attrs, sec_attrs);
            if vis != Visibility::Public {
                self.method_vis.insert(
                    (recv, f.name.clone()),
                    (String::from(mname), vis, self.cur_unit_idx),
                );
            }
            for attr in &f.attrs {
                let is_sym = matches!(attr.name.as_str(), "operator_s" | "operator_r");
                if (attr.name == "operator" || is_sym)
                    && let Some(arg) = attr.args.first()
                    && let super::ast::ExprKind::StringLit(bytes) = &arg.kind
                    && let Ok(op_str) = core::str::from_utf8(bytes)
                    && let Some(opk) = parse_operator_kind(op_str, params.len())
                {
                    if attr.name != "operator_r" {
                        self.operators.entry((recv, opk)).or_default().push(fid);
                    }
                    if is_sym {
                        self.symmetric_ops.entry((recv, opk)).or_default().push(fid);
                    }
                }
            }
        } else {
            self.record_vis(mname, &f.name, &f.attrs, sec_attrs);
            if has_attr(&f.attrs, "builtin") {
                self.modules
                    .get_mut("__prelude__")
                    .unwrap()
                    .fns
                    .insert(f.name.clone(), fid);
            }
            self.modules
                .get_mut(mname)
                .unwrap()
                .fns
                .insert(f.name.clone(), fid);
        }

        if is_extern_effective {
            self.extern_fns.push(ExternFnInfo {
                id: fid,
                name: f.name.clone(),
                link_name,
                params: params.iter().map(|p| p.ty).collect(),
                ret,
                is_variadic: f.is_variadic,
                is_noreturn,
            });
        } else {
            if is_main && self.entry_fn.is_none() {
                self.entry_fn = Some(fid);
                self.entry_kind = classify_entry_kind(&self.types, ret, &params);
            }
            self.pending_fn_bodies
                .push((String::from(mname), self.cur_unit_idx, fid, f));
        }
    }

    pub(crate) fn flatten_ct_top_decls(&mut self, decls: &[TopDecl]) -> Vec<TopDecl> {
        let mut out = Vec::new();
        for d in decls {
            let decl_attrs: Option<&[Attribute]> = match d {
                TopDecl::Fn(x) => Some(&x.attrs),
                TopDecl::Macro(x) => Some(&x.attrs),
                TopDecl::Struct(x) => Some(&x.attrs),
                TopDecl::Enum(x) => Some(&x.attrs),
                TopDecl::Bitstruct(x) => Some(&x.attrs),
                TopDecl::FaultDef(x) => Some(&x.attrs),
                TopDecl::Alias(x) => Some(&x.attrs),
                TopDecl::Typedef(x) => Some(&x.attrs),
                TopDecl::Interface(x) => Some(&x.attrs),
                TopDecl::Const(x) => Some(&x.attrs),
                TopDecl::GlobalVar(x) => Some(&x.attrs),
                _ => None,
            };
            if let Some(attrs) = decl_attrs
                && !self.attrs_enabled(attrs)
            {
                continue;
            }
            match d {
                TopDecl::CtIf(ct) => {
                    let take_then = self
                        .eval_const_expr(&ct.cond)
                        .map(|v| const_is_truthy(&v))
                        .unwrap_or(false);
                    let branch = if take_then {
                        &ct.then_decls
                    } else {
                        &ct.else_decls
                    };
                    out.extend(self.flatten_ct_top_decls(branch));
                }
                TopDecl::CtSwitch {
                    expr,
                    cases,
                    default,
                    ..
                } => {
                    let mut chosen: Option<&[TopDecl]> = None;
                    if let Some(scrut) = expr {
                        if let Some(sv) = self.eval_const_expr(scrut) {
                            for (pats, body) in cases {
                                if pats.iter().any(|p| {
                                    self.eval_const_expr(p)
                                        .is_some_and(|pv| const_val_eq(&pv, &sv))
                                }) {
                                    chosen = Some(body);
                                    break;
                                }
                            }
                        }
                    } else {
                        for (pats, body) in cases {
                            if pats.iter().any(|p| {
                                self.eval_const_expr(p).is_some_and(|v| const_is_truthy(&v))
                            }) {
                                chosen = Some(body);
                                break;
                            }
                        }
                    }
                    let branch = chosen.unwrap_or(default.as_slice());
                    out.extend(self.flatten_ct_top_decls(branch));
                }
                _ => out.push(d.clone()),
            }
        }
        out
    }

    fn attach_generic_item_methods(
        &mut self,
        concrete_sections: &[(usize, String, ModuleSection)],
    ) {
        for (unit_idx, mname, sec) in concrete_sections {
            self.cur_unit_idx = *unit_idx;
            self.cur_mod = mname.clone();
            let decls = self.flatten_ct_top_decls(&sec.decls);
            for decl in decls {
                if generic_item_info(&decl).is_some() {
                    continue;
                }
                if let Some(base_tname) = method_generic_receiver_name(&decl)
                    && let Some(tmpl) = self.generic_items.get_mut(&(mname.clone(), base_tname))
                {
                    tmpl.methods.push((*unit_idx, decl));
                }
            }
        }
    }

    fn bind_generic_args(
        &mut self,
        label: &str,
        gparams: &[super::ast::GenericParam],
        args: &[super::ast::GenericArg],
        span: Span,
    ) -> Option<BoundGenericArgs> {
        if args.len() != gparams.len() {
            self.err(
                span,
                format!(
                    "generic `{label}` expects {} argument(s), got {}",
                    gparams.len(),
                    args.len()
                ),
            );
            return None;
        }
        let mut key_parts = Vec::with_capacity(args.len());
        let mut new_type_env = BTreeMap::new();
        let mut new_const_env = BTreeMap::new();
        for (gp, arg) in gparams.iter().zip(args.iter()) {
            if gp.is_type {
                let tid = match arg {
                    super::ast::GenericArg::Type(te) => self.resolve_type(te),
                    super::ast::GenericArg::Expr(e) => self.resolve_type_or_expr_type(e),
                };
                key_parts.push(format!("T{:016x}", self.types.stable_typeid(tid)));
                new_type_env.insert(gp.name.clone(), tid);
            } else {
                let val = match arg {
                    super::ast::GenericArg::Expr(e) => {
                        self.eval_const_expr(e).unwrap_or(ConstVal::Int(0))
                    }
                    super::ast::GenericArg::Type(te) => {
                        if let super::ast::TypeExprKind::Named { path, .. } = &te.kind {
                            let fake = if path.len() == 1 {
                                super::ast::Expr {
                                    kind: super::ast::ExprKind::Ident(path[0].clone()),
                                    span: te.span,
                                }
                            } else {
                                super::ast::Expr {
                                    kind: super::ast::ExprKind::Path {
                                        segments: path.clone(),
                                        generic_args: Vec::new(),
                                    },
                                    span: te.span,
                                }
                            };
                            self.eval_const_expr(&fake).unwrap_or(ConstVal::Int(0))
                        } else {
                            self.err(
                                span,
                                format!("expected constant argument for `{}`", gp.name),
                            );
                            ConstVal::Int(0)
                        }
                    }
                };
                key_parts.push(format!("C{val:?}"));
                new_const_env.insert(gp.name.clone(), val);
            }
        }
        Some(BoundGenericArgs {
            types: new_type_env,
            consts: new_const_env,
            key_parts,
        })
    }

    fn save_pending_queues(&mut self) -> PendingQueues {
        PendingQueues {
            aliases: core::mem::take(&mut self.pending_aliases),
            typedefs: core::mem::take(&mut self.pending_typedefs),
            consts: core::mem::take(&mut self.pending_consts),
            bitstructs: core::mem::take(&mut self.pending_bitstructs),
            enums: core::mem::take(&mut self.pending_enums),
            structs: core::mem::take(&mut self.pending_structs),
            interfaces: core::mem::take(&mut self.pending_interfaces),
        }
    }

    fn restore_pending_queues(&mut self, saved: PendingQueues) {
        self.pending_aliases = saved.aliases;
        self.pending_typedefs = saved.typedefs;
        self.pending_consts = saved.consts;
        self.pending_bitstructs = saved.bitstructs;
        self.pending_enums = saved.enums;
        self.pending_structs = saved.structs;
        self.pending_interfaces = saved.interfaces;
    }

    /// Instantiate a generic module template `base_mod{args}` on demand.
    pub(crate) fn instantiate_generic_module(
        &mut self,
        base_mod: &str,
        args: &[super::ast::GenericArg],
        span: Span,
    ) -> Option<String> {
        let tmpl = self.generic_templates.get(base_mod)?.clone();
        let matching: Vec<(usize, ModuleSection)> = tmpl
            .sections
            .into_iter()
            .filter(|(_, s)| s.generic_params.len() == args.len())
            .collect();
        if matching.is_empty() {
            let expected = self
                .generic_templates
                .get(base_mod)
                .and_then(|t| t.sections.first())
                .map(|(_, s)| s.generic_params.len())
                .unwrap_or(0);
            self.err(
                span,
                format!(
                    "generic module `{base_mod}` expects {expected} argument(s), got {}",
                    args.len()
                ),
            );
            return None;
        }
        let bound_first =
            self.bind_generic_args(base_mod, &matching[0].1.generic_params, args, span)?;
        let inst_key = format!("{base_mod}<{}>", bound_first.key_parts.join(","));
        if let Some(existing) = self.generic_instances.get(&inst_key) {
            return Some(existing.clone());
        }
        let inst_mod = format!("{base_mod}__{}", bound_first.key_parts.join("_"));
        self.generic_instances.insert(inst_key, inst_mod.clone());
        self.generic_inst_mods.insert(inst_mod.clone());
        self.generic_inst_origin
            .insert(inst_mod.clone(), (String::from(base_mod), matching[0].0));

        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        let saved_pending = self.save_pending_queues();
        let saved_tenv = self.generic_type_env.clone();
        let saved_cenv = self.generic_const_env.clone();

        // Bind each section's own parameter names (they match in arity; may differ in spelling).
        let mut bound_sections = Vec::new();
        for (uidx, sec) in matching {
            if let Some(bound) = self.bind_generic_args(base_mod, &sec.generic_params, args, span) {
                bound_sections.push((uidx, sec, bound.types, bound.consts));
            }
        }
        let inst_scope = self
            .modules
            .entry(inst_mod.clone())
            .or_insert_with(ModuleScope::new);
        let base_s = String::from(base_mod);
        if !inst_scope.imports.contains(&base_s) {
            inst_scope.imports.push(base_s);
        }
        if let Some((_, _, first_t, first_c)) = bound_sections.first() {
            for (name, &tid) in first_t {
                inst_scope.types.insert(name.clone(), tid);
            }
            for (name, val) in first_c {
                let cty = self.const_default_type(val);
                self.modules
                    .get_mut(&inst_mod)
                    .unwrap()
                    .consts
                    .insert(name.clone(), (cty, val.clone()));
            }
        }

        let mut enabled_sections = Vec::new();
        for (uidx, sec, tenv, cenv) in bound_sections {
            self.cur_unit_idx = uidx;
            self.cur_mod = inst_mod.clone();
            self.generic_type_env = tenv;
            self.generic_const_env = cenv;
            if !self.attrs_enabled(&sec.attrs) {
                continue;
            }
            self.register_section_pass1(&inst_mod, &sec);
            enabled_sections.push((
                uidx,
                sec,
                self.generic_type_env.clone(),
                self.generic_const_env.clone(),
            ));
        }
        if let Some((_, _, tenv, cenv)) = enabled_sections.first() {
            self.generic_type_env = tenv.clone();
            self.generic_const_env = cenv.clone();
        }
        self.resolve_pending_types_and_consts();
        for (uidx, sec, tenv, cenv) in enabled_sections {
            self.cur_unit_idx = uidx;
            self.generic_type_env = tenv;
            self.generic_const_env = cenv;
            self.register_section_pass2(&inst_mod, &sec);
        }

        self.generic_type_env = saved_tenv;
        self.generic_const_env = saved_cenv;
        self.restore_pending_queues(saved_pending);
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
        Some(inst_mod)
    }

    /// Instantiate an item-level generic declaration (`struct Foo <T>`, `typedef Foo <T>`,
    /// `alias Foo <T>`, `fn ... foo(...) <T>`, `macro ... <T>`) and its attached methods.
    pub(crate) fn instantiate_generic_item(
        &mut self,
        owner_mod: &str,
        item_name: &str,
        args: &[super::ast::GenericArg],
        span: Span,
    ) -> Option<String> {
        let tmpl = self
            .generic_items
            .get(&(String::from(owner_mod), String::from(item_name)))?
            .clone();
        let bound = self.bind_generic_args(item_name, &tmpl.generic_params, args, span)?;
        let (new_type_env, new_const_env, key_parts) = (bound.types, bound.consts, bound.key_parts);
        let inst_key = format!("{owner_mod}::{item_name}<{}>", key_parts.join(","));
        if let Some(existing) = self.generic_item_instances.get(&inst_key) {
            return Some(existing.clone());
        }
        let inst_mod = format!("{owner_mod}::{item_name}__{}", key_parts.join("_"));
        self.generic_item_instances
            .insert(inst_key, inst_mod.clone());
        self.generic_inst_mods.insert(inst_mod.clone());
        self.generic_inst_origin
            .insert(inst_mod.clone(), (String::from(owner_mod), tmpl.unit_idx));

        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        let saved_pending = self.save_pending_queues();
        let saved_tenv = core::mem::replace(&mut self.generic_type_env, new_type_env.clone());
        let saved_cenv = core::mem::replace(&mut self.generic_const_env, new_const_env.clone());

        // Inherit sibling items and imports from the owning module.
        let owner_imports = self
            .modules
            .get(owner_mod)
            .map(|m| m.imports.clone())
            .unwrap_or_default();
        let inst_scope = self
            .modules
            .entry(inst_mod.clone())
            .or_insert_with(ModuleScope::new);
        let owner_s = String::from(owner_mod);
        if !inst_scope.imports.contains(&owner_s) {
            inst_scope.imports.push(owner_s);
        }
        for imp in owner_imports {
            if !inst_scope.imports.contains(&imp) {
                inst_scope.imports.push(imp);
            }
        }
        for (name, &tid) in &new_type_env {
            inst_scope.types.insert(name.clone(), tid);
        }
        for (name, val) in &new_const_env {
            let cty = self.const_default_type(val);
            self.modules
                .get_mut(&inst_mod)
                .unwrap()
                .consts
                .insert(name.clone(), (cty, val.clone()));
        }

        let stripped_decl = strip_decl_generic_params(tmpl.decl);
        let synth_sec = ModuleSection {
            name: Vec::new(),
            generic_params: Vec::new(),
            attrs: tmpl.sec_attrs,
            imports: tmpl.imports,
            decls: alloc::vec![stripped_decl],
            span,
        };
        self.cur_unit_idx = tmpl.unit_idx;
        self.register_section_pass1(&inst_mod, &synth_sec);
        self.resolve_pending_types_and_consts();
        self.register_section_pass2(&inst_mod, &synth_sec);

        for (m_uidx, m_decl) in tmpl.methods {
            let method_sec = ModuleSection {
                name: Vec::new(),
                generic_params: Vec::new(),
                attrs: Vec::new(),
                imports: Vec::new(),
                decls: alloc::vec![m_decl],
                span,
            };
            self.cur_unit_idx = m_uidx;
            self.register_section_pass2(&inst_mod, &method_sec);
        }

        self.generic_type_env = saved_tenv;
        self.generic_const_env = saved_cenv;
        self.restore_pending_queues(saved_pending);
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
        Some(inst_mod)
    }

    fn finish(self) -> TypedProgram {
        let mut iface_impls = Vec::new();
        let mut seen_impls = BTreeSet::new();
        for &(concrete_ty, iface_ty) in &self.used_iface_impls {
            let Some(il) = self.types.interface_layout(iface_ty) else {
                continue;
            };
            let concrete_tid = self.types.stable_typeid(concrete_ty);
            for m in &il.methods {
                if let Some((fid, offset)) = self.find_method_for_type(concrete_ty, &m.name)
                    && !self.fn_sigs[fid.0 as usize].is_extern
                {
                    let mhash =
                        fnv1a_64_nonzero(format!("iface:{}::{}", il.name, m.name).as_bytes());
                    if seen_impls.insert((concrete_tid, mhash)) {
                        iface_impls.push(IfaceImplEntry {
                            concrete_tid,
                            method_hash: mhash,
                            fn_id: fid,
                            offset,
                        });
                    }
                }
            }
        }
        let globals = self
            .globals
            .into_iter()
            .zip(self.global_inits)
            .map(|(g, init)| TypedGlobal {
                id: g.id,
                name: g.name,
                link_name: g.link_name,
                ty: g.ty,
                is_const: g.is_const,
                is_tlocal: g.is_tlocal,
                is_extern: g.is_extern,
                is_exported: g.is_exported,
                is_external_linkage: g.is_external_linkage,
                init,
            })
            .collect();
        TypedProgram {
            types: self.types,
            faults: self.faults,
            globals,
            extern_fns: self.extern_fns,
            fns: self.typed_fns,
            iface_impls,
            entry_fn: self.entry_fn,
            entry_kind: self.entry_kind,
        }
    }
}

fn classify_entry_kind(types: &TypeTable, ret: TypeId, params: &[FnParamSig]) -> EntryKind {
    let is_void = ret == TypeId::VOID;
    match params.len() {
        0 => {
            if is_void {
                EntryKind::VoidNoArgs
            } else {
                EntryKind::IntNoArgs
            }
        }
        1 if types.is_slice(params[0].ty) => {
            if is_void {
                EntryKind::VoidSliceArgs
            } else {
                EntryKind::IntSliceArgs
            }
        }
        2 => {
            if is_void {
                EntryKind::VoidCArgs
            } else {
                EntryKind::IntCArgs
            }
        }
        _ => {
            if is_void {
                EntryKind::VoidNoArgs
            } else {
                EntryKind::IntNoArgs
            }
        }
    }
}

pub(crate) fn has_attr(attrs: &[Attribute], name: &str) -> bool {
    attrs.iter().any(|a| a.name == name)
}

pub(crate) fn visibility_of(item_attrs: &[Attribute], sec_attrs: &[Attribute]) -> Visibility {
    if has_attr(item_attrs, "local") {
        Visibility::Local
    } else if has_attr(item_attrs, "private") {
        Visibility::Private
    } else if has_attr(item_attrs, "public") {
        Visibility::Public
    } else if has_attr(sec_attrs, "local") {
        Visibility::Local
    } else if has_attr(sec_attrs, "private") {
        Visibility::Private
    } else {
        Visibility::Public
    }
}

pub(crate) fn parse_operator_kind(s: &str, param_count: usize) -> Option<OperatorKind> {
    Some(match s {
        "+" => OperatorKind::Add,
        "-" => {
            if param_count <= 1 {
                OperatorKind::Neg
            } else {
                OperatorKind::Sub
            }
        }
        "*" => OperatorKind::Mul,
        "/" => OperatorKind::Div,
        "%" => OperatorKind::Mod,
        "&" => OperatorKind::BitAnd,
        "|" => OperatorKind::BitOr,
        "^" => OperatorKind::BitXor,
        "<<" => OperatorKind::Shl,
        ">>" => OperatorKind::Shr,
        "==" => OperatorKind::Eq,
        "!=" => OperatorKind::Ne,
        "~" => OperatorKind::BitNot,
        "[]" => OperatorKind::Index,
        "[]=" => OperatorKind::IndexAssign,
        "&[]" => OperatorKind::IndexRef,
        "len" => OperatorKind::Len,
        "+=" => OperatorKind::AddAssign,
        "-=" => OperatorKind::SubAssign,
        "*=" => OperatorKind::MulAssign,
        "/=" => OperatorKind::DivAssign,
        "%=" => OperatorKind::ModAssign,
        "&=" => OperatorKind::BitAndAssign,
        "|=" => OperatorKind::BitOrAssign,
        "^=" => OperatorKind::BitXorAssign,
        "<<=" => OperatorKind::ShlAssign,
        ">>=" => OperatorKind::ShrAssign,
        _ => return None,
    })
}

pub(crate) fn attr_string(attrs: &[Attribute], name: &str) -> Option<String> {
    let a = attrs.iter().find(|a| a.name == name)?;
    if let Some(arg) = a.args.first()
        && let super::ast::ExprKind::StringLit(bytes) = &arg.kind
    {
        return String::from_utf8(bytes.clone()).ok();
    }
    None
}

pub(crate) fn attr_int(attrs: &[Attribute], name: &str) -> Option<i128> {
    let a = attrs.iter().find(|a| a.name == name)?;
    if let Some(arg) = a.args.first()
        && let super::ast::ExprKind::IntLit(v, _) = &arg.kind
    {
        return Some(*v as i128);
    }
    None
}

pub(crate) fn mangle_sym(module: &str, name: &str) -> String {
    let clean = module.replace("::", "_");
    format!("__c3_{clean}_{name}")
}

pub(crate) fn mangle_method(module: &str, recv: &str, name: &str) -> String {
    let cm = module.replace("::", "_");
    let cr: String = recv
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("__c3_{cm}_{cr}_{name}")
}

pub(crate) fn const_val_eq(a: &ConstVal, b: &ConstVal) -> bool {
    match (a, b) {
        (ConstVal::Int(x), ConstVal::Uint(y)) => *x >= 0 && (*x as u128) == *y,
        (ConstVal::Uint(x), ConstVal::Int(y)) => *y >= 0 && *x == (*y as u128),
        _ => a == b,
    }
}

pub(crate) fn const_is_truthy(v: &ConstVal) -> bool {
    match v {
        ConstVal::Bool(b) => *b,
        ConstVal::Int(n) => *n != 0,
        ConstVal::Uint(n) => *n != 0,
        ConstVal::Float(f) => *f != 0.0,
        ConstVal::Null => false,
        ConstVal::String(s) | ConstVal::Bytes(s) => !s.is_empty(),
        ConstVal::Fault(f) => *f != 0,
        ConstVal::Typeid(t) => *t != 0,
    }
}

struct BoundGenericArgs {
    types: BTreeMap<String, TypeId>,
    consts: BTreeMap<String, ConstVal>,
    key_parts: Vec<String>,
}

struct PendingQueues {
    aliases: Vec<(String, AliasDecl)>,
    typedefs: Vec<(String, TypeId, TypedefDecl)>,
    consts: Vec<(String, ConstDecl)>,
    bitstructs: Vec<(String, TypeId, BitstructDecl)>,
    enums: Vec<(String, TypeId, EnumDecl)>,
    structs: Vec<(String, TypeId, StructDecl)>,
    interfaces: Vec<(String, TypeId, InterfaceDecl)>,
}

fn generic_item_info(decl: &TopDecl) -> Option<(String, Vec<super::ast::GenericParam>, bool)> {
    match decl {
        TopDecl::Struct(s) if !s.generic_params.is_empty() => Some((
            s.name.clone(),
            s.generic_params.clone(),
            has_attr(&s.attrs, "builtin"),
        )),
        TopDecl::Typedef(t) if !t.generic_params.is_empty() => Some((
            t.name.clone(),
            t.generic_params.clone(),
            has_attr(&t.attrs, "builtin"),
        )),
        TopDecl::Alias(a) if !a.generic_params.is_empty() => Some((
            a.name.clone(),
            a.generic_params.clone(),
            has_attr(&a.attrs, "builtin"),
        )),
        TopDecl::Interface(i) if !i.generic_params.is_empty() => Some((
            i.name.clone(),
            i.generic_params.clone(),
            has_attr(&i.attrs, "builtin"),
        )),
        TopDecl::Fn(f) if f.receiver_type.is_none() && !f.generic_params.is_empty() => Some((
            f.name.clone(),
            f.generic_params.clone(),
            has_attr(&f.attrs, "builtin"),
        )),
        TopDecl::Macro(m) if m.receiver_type.is_none() && !m.generic_params.is_empty() => Some((
            m.name.clone(),
            m.generic_params.clone(),
            has_attr(&m.attrs, "builtin"),
        )),
        _ => None,
    }
}

fn method_generic_receiver_name(decl: &TopDecl) -> Option<String> {
    let recv = match decl {
        TopDecl::Fn(f) => f.receiver_type.as_ref()?,
        TopDecl::Macro(m) => m.receiver_type.as_ref()?,
        _ => return None,
    };
    if let super::ast::TypeExprKind::Named { path, generic_args } = &recv.kind
        && generic_args.is_empty()
    {
        return path.last().cloned();
    }
    None
}

fn strip_decl_generic_params(decl: TopDecl) -> TopDecl {
    match decl {
        TopDecl::Struct(mut s) => {
            s.generic_params.clear();
            TopDecl::Struct(s)
        }
        TopDecl::Typedef(mut t) => {
            t.generic_params.clear();
            TopDecl::Typedef(t)
        }
        TopDecl::Alias(mut a) => {
            a.generic_params.clear();
            TopDecl::Alias(a)
        }
        TopDecl::Interface(mut i) => {
            i.generic_params.clear();
            TopDecl::Interface(i)
        }
        TopDecl::Fn(mut f) => {
            f.generic_params.clear();
            TopDecl::Fn(f)
        }
        TopDecl::Macro(mut m) => {
            m.generic_params.clear();
            TopDecl::Macro(m)
        }
        other => other,
    }
}
