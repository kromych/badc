pub mod eval;
pub mod expr;
pub mod stmt;
pub mod ty;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::Target;

use super::ast::{self, Decl, DeclKind, Ident, ImportMode, Subunit, Unit};
use super::error::{ErrorKind, HareError, HareResult, Loc};
use super::hir::{ConstVal, HirFunc, HirUnit, LocalId, LocalVar, ScopeId, SymId, SymKind, Symbol};
use super::parse::Parser;
use super::types::{ArrayKind, TyKind, TypeId, TypeStore};

#[derive(Debug, Clone)]
pub struct CheckOptions {
    pub target: Target,
    pub ns: Vec<String>,
    pub is_test: bool,
    pub main_sym: String,
    pub main_ident: Option<Ident>,
    pub defines: Vec<String>,
    /// Pre-supplied module typedefs keyed by unparsed module ident (e.g. `"rt"`, `"os::exec"`).
    pub module_tds: BTreeMap<String, String>,
    /// Whether to fall back to `HARE_TD_<mod>` environment variables when `std` is enabled.
    pub read_env_tds: bool,
    /// Whether to also populate `Program::init_funcs` (ELF `.init_array`/`.fini_array`,
    /// Mach-O `__mod_init_func`, Windows `.CRT$XCU`, VM/JIT hooks) in addition to
    /// `.data.hare_init_array`/`.data.hare_fini_array`. Defaults to `false` on Linux ELF
    /// targets so objects linked with Hare's `rt` and `+libc` never run `@init`/`@fini` twice.
    pub emit_native_init_funcs: bool,
    /// Reject mutations to `const` bindings (locals, globals, value fields/arrays, and
    /// `append`/`insert`/`delete` on `const` slice headers). Defaults to `false` to match
    /// upstream `harec` 0.26.3 (whose own `hare-0.26.3` stdlib reassigns `const` locals in
    /// `math/math.ha` and `path/ext_stack.ha`).
    pub strict_const: bool,
    /// Optional `-M <path>` module path prefix stripped from input file paths in diagnostics
    /// and embedded `rt.abort` / `rt.fixedabort` source paths (matching upstream `harec -M`).
    pub mod_path: Option<String>,
}

impl CheckOptions {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            ns: Vec::new(),
            is_test: false,
            main_sym: String::from("main"),
            main_ident: None,
            defines: Vec::new(),
            module_tds: BTreeMap::new(),
            read_env_tds: true,
            emit_native_init_funcs: !matches!(target, Target::LinuxX64 | Target::LinuxAarch64),
            strict_const: false,
            mod_path: None,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum ScopeItem {
    Sym(SymId),
    Local(LocalId),
    Const { ty: TypeId, val: ConstVal },
    Module(BTreeMap<String, ModuleEntry>),
}

#[derive(Debug, Clone)]
pub(crate) enum ModuleEntry {
    Sym(SymId),
}

#[derive(Debug, Clone)]
pub(crate) struct PendingDecl {
    pub subunit_idx: usize,
    pub decl: Decl,
    pub state: ResolveState,
    pub sym: Option<SymId>,
    /// Pre-allocated alias TypeId so recursive pointer types resolve cleanly.
    pub pre_alias: Option<TypeId>,
}

#[derive(Debug, Clone)]
pub(crate) struct PendingEnum {
    pub subunit_idx: usize,
    pub storage: TypeId,
    pub variants: Vec<ast::EnumVariantDecl>,
    pub states: Vec<ResolveState>,
    pub values: Vec<Option<i128>>,
    pub by_name: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResolveState {
    Unresolved,
    Resolving,
    Resolved,
}

#[derive(Debug, Clone)]
pub(crate) struct ControlScope {
    pub id: ScopeId,
    pub label: Option<String>,
    pub kind: ControlScopeKind,
    pub hint: Option<TypeId>,
    pub locals: BTreeMap<String, ScopeItem>,
    pub result_types: Vec<TypeId>,
    pub has_yield_or_break_val: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ControlScopeKind {
    Compound,
    Loop,
    Switch,
    Match,
    Defer,
    Func,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IterSliceRef {
    Local(LocalId),
    Global(SymId),
}

pub struct Checker {
    pub(crate) opts: CheckOptions,
    pub(crate) types: TypeStore,
    pub(crate) symbols: Vec<Symbol>,
    pub(crate) source_files: Vec<String>,
    pub(crate) imports_used: Vec<Ident>,
    pub(crate) mod_cache: BTreeMap<String, BTreeMap<String, ModuleEntry>>,
    pub(crate) subunit_imports: Vec<BTreeMap<String, ScopeItem>>,
    pub(crate) unit_decls: BTreeMap<String, usize>,
    pub(crate) pending: Vec<PendingDecl>,
    pub(crate) pending_enums: BTreeMap<TypeId, PendingEnum>,
    pub(crate) cur_enum_stack: Vec<TypeId>,
    pub(crate) cur_subunit: usize,
    pub(crate) in_indirect_depth: u32,
    pub(crate) scan_only: bool,
    pub(crate) overrides: BTreeMap<String, Decl>,
    pub(crate) resolved_defines: BTreeMap<String, (TypeId, ConstVal)>,
    pub(crate) fn_defaults: BTreeMap<SymId, Vec<Option<ast::Expr>>>,
    pub(crate) anon_counter: u32,
    pub(crate) funcs: Vec<HirFunc>,
    pub(crate) main_sym: Option<SymId>,

    // Per-function state
    pub(crate) cur_ret_ty: TypeId,
    pub(crate) cur_locals: Vec<LocalVar>,
    pub(crate) scopes: Vec<ControlScope>,
    pub(crate) active_iter_slices: Vec<IterSliceRef>,
    pub(crate) next_scope_id: u32,
}

pub fn check_unit(
    unit: &Unit,
    source_files: Vec<String>,
    opts: CheckOptions,
) -> HareResult<HirUnit> {
    let c = Checker::new(opts, source_files)?;
    c.check_root(unit)
}

impl Checker {
    pub(crate) fn new(opts: CheckOptions, source_files: Vec<String>) -> HareResult<Self> {
        let mut overrides = BTreeMap::new();
        for def_str in &opts.defines {
            let decl = Parser::new(def_str, 0).parse_define_decl()?;
            if let DeclKind::Const { ref ident, .. } = decl.kind {
                overrides.insert(ident.unparse(), decl);
            }
        }
        let target = opts.target;
        Ok(Self {
            opts,
            types: TypeStore::new(target),
            symbols: Vec::new(),
            source_files,
            imports_used: Vec::new(),
            mod_cache: BTreeMap::new(),
            subunit_imports: Vec::new(),
            unit_decls: BTreeMap::new(),
            pending: Vec::new(),
            pending_enums: BTreeMap::new(),
            cur_enum_stack: Vec::new(),
            cur_subunit: 0,
            in_indirect_depth: 0,
            scan_only: false,
            overrides,
            resolved_defines: BTreeMap::new(),
            fn_defaults: BTreeMap::new(),
            anon_counter: 0,
            funcs: Vec::new(),
            main_sym: None,
            cur_ret_ty: TypeId::VOID,
            cur_locals: Vec::new(),
            scopes: Vec::new(),
            active_iter_slices: Vec::new(),
            next_scope_id: 0,
        })
    }

    pub(crate) fn err<T>(&self, loc: Loc, msg: impl Into<String>) -> HareResult<T> {
        let mut e = HareError::new(ErrorKind::Check, loc, msg);
        if let Some(name) = self.source_files.get(loc.file) {
            e = e.with_file(name.clone());
        }
        Err(e)
    }

    pub(crate) fn alloc_sym(&mut self, sym: Symbol) -> SymId {
        let id = SymId(self.symbols.len() as u32);
        let mut s = sym;
        s.id = id;
        self.symbols.push(s);
        id
    }

    pub(crate) fn alloc_local(
        &mut self,
        name: String,
        ty: TypeId,
        is_const: bool,
        is_param: bool,
    ) -> LocalId {
        let id = LocalId(self.cur_locals.len() as u32);
        self.cur_locals.push(LocalVar {
            id,
            name,
            ty,
            is_const,
            is_param,
        });
        id
    }

    pub(crate) fn alloc_scope_id(&mut self) -> ScopeId {
        let id = ScopeId(self.next_scope_id);
        self.next_scope_id += 1;
        id
    }

    pub(crate) fn push_scope(&mut self, kind: ControlScopeKind, label: Option<String>) -> ScopeId {
        self.push_scope_with_hint(kind, label, None)
    }

    pub(crate) fn push_scope_with_hint(
        &mut self,
        kind: ControlScopeKind,
        label: Option<String>,
        hint: Option<TypeId>,
    ) -> ScopeId {
        let id = self.alloc_scope_id();
        self.scopes.push(ControlScope {
            id,
            label,
            kind,
            hint,
            locals: BTreeMap::new(),
            result_types: Vec::new(),
            has_yield_or_break_val: false,
        });
        id
    }

    pub(crate) fn pop_scope(&mut self) -> ControlScope {
        self.scopes.pop().expect("scope stack underflow")
    }

    pub(crate) fn bind_local_item(&mut self, name: String, item: ScopeItem) {
        if let Some(top) = self.scopes.last_mut() {
            top.locals.insert(name, item);
        }
    }

    fn check_root(mut self, unit: &Unit) -> HareResult<HirUnit> {
        self.load_subunits_imports(&unit.subunits)?;
        self.resolve_cli_defines()?;
        self.register_top_decls(&unit.subunits)?;

        const MAX_ERRORS: usize = 20;
        let mut collected: Vec<HareError> = Vec::new();

        // Reject `-D` defines shadowing non-`def` declarations (e.g. `const`, `let`, `fn`, `type`).
        for (name, &pidx) in &self.unit_decls {
            if !matches!(self.pending[pidx].decl.kind, DeclKind::Const { .. })
                && self
                    .lookup_cli_define(&self.pending[pidx].decl.kind)
                    .is_some()
            {
                let loc = self.pending[pidx].decl.loc;
                if let Err(e) = self.err::<()>(
                    loc,
                    format!("declaration '{name}' cannot be shadowed by -D define"),
                ) {
                    collected.push(e);
                    if collected.len() >= MAX_ERRORS {
                        break;
                    }
                }
            }
        }

        // Pass 1: resolve all type declarations before constants/globals/functions so
        // pre-aliased forward references (e.g. `nullable *reader` in `vtable`) always
        // have their target populated before initializers inspect them.
        let n_pending = self.pending.len();
        for i in 0..n_pending {
            if matches!(self.pending[i].decl.kind, DeclKind::Type { .. }) {
                self.resolve_pending(i)?;
            }
        }
        self.resolve_all_pending_enums()?;
        self.types.recompute_layouts();

        // Pass 2: resolve remaining top-level declarations (globals, constants, function prototypes).
        for i in 0..n_pending {
            if let Err(e) = self.resolve_pending(i) {
                self.pending[i].state = ResolveState::Resolved;
                collected.push(e);
                if collected.len() >= MAX_ERRORS {
                    break;
                }
            }
        }
        if collected.len() < MAX_ERRORS
            && let Err(e) = self.resolve_all_pending_enums()
        {
            collected.push(e);
        }
        self.types.recompute_layouts();

        // Check static asserts at unit scope, recovering across independent assertions.
        if collected.len() < MAX_ERRORS {
            'sa: for sub in &unit.subunits {
                self.cur_subunit = sub.file;
                for decl in &sub.decls {
                    if let DeclKind::StaticAssert { cond, message } = &decl.kind
                        && let Err(e) =
                            self.check_static_assert(decl.loc, cond.as_ref(), message.as_ref())
                    {
                        collected.push(e);
                        if collected.len() >= MAX_ERRORS {
                            break 'sa;
                        }
                    }
                }
            }
        }

        // Check all function bodies, recovering across independent function definitions.
        if collected.len() < MAX_ERRORS {
            for i in 0..n_pending {
                let is_fn = matches!(
                    self.pending[i].decl.kind,
                    DeclKind::Func { body: Some(_), .. }
                );
                if !is_fn {
                    continue;
                }
                let Some(sym_id) = self.pending[i].sym else {
                    continue;
                };
                let sub_idx = self.pending[i].subunit_idx;
                let (flags, proto, body) = match self.pending[i].decl.kind.clone() {
                    DeclKind::Func {
                        flags,
                        proto,
                        body: Some(body),
                        ..
                    } => (flags, proto, body),
                    _ => unreachable!(),
                };
                self.cur_subunit = sub_idx;
                match self.check_func_body(sym_id, flags, &proto, &body) {
                    Ok(hf) => {
                        if !flags.test || self.opts.is_test {
                            self.funcs.push(hf);
                        }
                    }
                    Err(e) => {
                        self.cur_locals.clear();
                        self.scopes.clear();
                        self.active_iter_slices.clear();
                        collected.push(e);
                        if collected.len() >= MAX_ERRORS {
                            break;
                        }
                    }
                }
            }
        }

        if !collected.is_empty() {
            let mut primary = collected.remove(0);
            primary.extra = collected;
            return Err(primary);
        }

        Ok(HirUnit {
            ns: self.opts.ns.clone(),
            emit_native_init_funcs: self.opts.emit_native_init_funcs,
            full_source_files: self.source_files.clone(),
            source_files: self.source_files,
            types: self.types,
            symbols: self.symbols,
            funcs: self.funcs,
            main_sym: self.main_sym,
            imports: self.imports_used,
        })
    }

    fn resolve_cli_defines(&mut self) -> HareResult<()> {
        let overrides: Vec<(String, Decl)> = self
            .overrides
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (key, decl) in overrides {
            let DeclKind::Const { ty, init, .. } = &decl.kind else {
                continue;
            };
            let (final_ty, val) = self.eval_const_decl(decl.loc, ty.as_ref(), init)?;
            self.resolved_defines.insert(key, (final_ty, val));
        }
        Ok(())
    }

    fn lookup_cli_define(&self, kind: &DeclKind) -> Option<(TypeId, ConstVal)> {
        if self.scan_only {
            return None;
        }
        let ident = decl_ident(kind);
        let key = ident.unparse();
        let full_key = if self.opts.ns.is_empty() {
            key.clone()
        } else {
            ident.with_prefix(&self.opts.ns).unparse()
        };
        self.resolved_defines
            .get(&full_key)
            .or_else(|| self.resolved_defines.get(&key))
            .cloned()
    }

    fn eval_const_decl(
        &mut self,
        loc: Loc,
        ty: Option<&ast::TypeExpr>,
        init: &ast::Expr,
    ) -> HareResult<(TypeId, ConstVal)> {
        let binding = match ty {
            Some(t) => Some(self.resolve_type_binding_kind(t)?),
            None => None,
        };
        let hint = match binding {
            Some(ty::BindingType::Concrete(t)) => Some(t),
            Some(ty::BindingType::ContextualArray(elem)) => {
                Some(self.types.mk_array(elem, ArrayKind::Unbounded))
            }
            None => None,
        };
        let mut hexpr = self.check_expr(init, hint)?;
        let final_ty = match binding {
            Some(ty::BindingType::Concrete(t)) => {
                if self.types.size_of(t) == super::types::SIZE_UNDEFINED {
                    return self.err(loc, "cannot define constant of undefined size");
                }
                self.coerce_in_place(&mut hexpr, t)?;
                t
            }
            Some(ty::BindingType::ContextualArray(elem)) => {
                let id_dealias = self.types.dealias(hexpr.ty);
                let TyKind::Array {
                    kind: ArrayKind::Bounded(n),
                    ..
                } = self.types.get(id_dealias).kind
                else {
                    return self.err(init.loc, "cannot infer array length from non-array type");
                };
                let concrete = self.types.mk_array(elem, ArrayKind::Bounded(n));
                if !self.types.is_assignable(concrete, hexpr.ty)
                    && self.types.dealias(hexpr.ty) != concrete
                {
                    return self.err(
                        init.loc,
                        "initializer is not assignable to contextual array",
                    );
                }
                hexpr.ty = concrete;
                concrete
            }
            None => {
                if hexpr.ty == TypeId::UNDEFINED {
                    return self.err(init.loc, "cannot infer type from @undefined");
                }
                if let TyKind::Array {
                    elem,
                    kind: ArrayKind::Bounded(0),
                } = self.types.get(hexpr.ty).kind
                    && elem == TypeId::VOID
                {
                    return self.err(init.loc, "cannot infer type of empty array literal");
                }
                hexpr.ty
            }
        };
        if self.types.dealias(final_ty) == TypeId::NEVER {
            return self.err(loc, "cannot declare constant of type never");
        }
        let val = self.eval_const(&hexpr)?;
        Ok((final_ty, val))
    }

    fn load_subunits_imports(&mut self, subunits: &[Subunit]) -> HareResult<()> {
        self.subunit_imports = vec![BTreeMap::new(); subunits.len()];
        for (idx, sub) in subunits.iter().enumerate() {
            for imp in &sub.imports {
                let mod_exports = self.load_module(&imp.ident, imp.loc)?;
                if !self.imports_used.contains(&imp.ident) {
                    self.imports_used.push(imp.ident.clone());
                }
                let map = &mut self.subunit_imports[idx];
                match &imp.mode {
                    ImportMode::Normal => {
                        let local_name = String::from(imp.ident.last());
                        if imp.ident.0.len() > 1 {
                            map.insert(imp.ident.unparse(), ScopeItem::Module(mod_exports.clone()));
                        }
                        map.insert(local_name, ScopeItem::Module(mod_exports));
                    }
                    ImportMode::Alias(alias) => {
                        map.insert(alias.clone(), ScopeItem::Module(mod_exports));
                    }
                    ImportMode::Members(members) => {
                        for (mloc, mname) in members {
                            let Some(ent) = mod_exports.get(mname) else {
                                return self.err(
                                    *mloc,
                                    format!(
                                        "module '{}' has no exported member '{}'",
                                        imp.ident.unparse(),
                                        mname
                                    ),
                                );
                            };
                            let ModuleEntry::Sym(s) = ent;
                            map.insert(mname.clone(), ScopeItem::Sym(*s));
                        }
                    }
                    ImportMode::Wildcard => {
                        for (mname, ent) in mod_exports {
                            let ModuleEntry::Sym(s) = ent;
                            map.insert(mname, ScopeItem::Sym(s));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn load_module(
        &mut self,
        ident: &Ident,
        loc: Loc,
    ) -> HareResult<BTreeMap<String, ModuleEntry>> {
        let key = ident.unparse();
        if let Some(cached) = self.mod_cache.get(&key) {
            return Ok(cached.clone());
        }
        let td_src = self.read_module_td(&key, loc)?;
        let file_idx = self.source_files.len();
        self.source_files.push(format!("<td:{key}>"));
        let sub = Parser::new(&td_src, file_idx).parse_subunit(file_idx)?;

        // Save current unit state and scan imported module's exported declarations.
        let saved_sub_imports = core::mem::take(&mut self.subunit_imports);
        let saved_unit_decls = core::mem::take(&mut self.unit_decls);
        let saved_pending = core::mem::take(&mut self.pending);
        let saved_pending_enums = core::mem::take(&mut self.pending_enums);
        let saved_enum_stack = core::mem::take(&mut self.cur_enum_stack);
        let saved_cur = self.cur_subunit;
        let saved_scan = self.scan_only;
        let saved_ns = core::mem::replace(&mut self.opts.ns, ident.0.clone());

        self.scan_only = true;
        let res = self.scan_imported_subunit(&sub);

        self.opts.ns = saved_ns;
        self.scan_only = saved_scan;
        self.cur_subunit = saved_cur;
        self.cur_enum_stack = saved_enum_stack;
        self.pending_enums = saved_pending_enums;
        self.pending = saved_pending;
        self.unit_decls = saved_unit_decls;
        self.subunit_imports = saved_sub_imports;

        let exports = res?;
        self.mod_cache.insert(key, exports.clone());
        Ok(exports)
    }

    fn scan_imported_subunit(
        &mut self,
        sub: &Subunit,
    ) -> HareResult<BTreeMap<String, ModuleEntry>> {
        let subs = core::slice::from_ref(sub);
        self.load_subunits_imports(subs)?;
        self.register_top_decls(subs)?;
        let n = self.pending.len();
        for i in 0..n {
            if matches!(self.pending[i].decl.kind, DeclKind::Type { .. }) {
                self.resolve_pending(i)?;
            }
        }
        self.resolve_all_pending_enums()?;
        self.types.recompute_layouts();
        for i in 0..n {
            self.resolve_pending(i)?;
        }
        self.resolve_all_pending_enums()?;
        self.types.recompute_layouts();
        let mut exports = BTreeMap::new();
        for &pidx in self.unit_decls.values() {
            if let Some(sym_id) = self.pending[pidx].sym {
                let sym = &self.symbols[sym_id.0 as usize];
                if sym.exported {
                    let export_name = String::from(sym.ident.last());
                    exports.insert(export_name, ModuleEntry::Sym(sym_id));
                }
            }
        }
        Ok(exports)
    }

    fn read_module_td(&self, mod_name: &str, loc: Loc) -> HareResult<String> {
        if let Some(src) = self.opts.module_tds.get(mod_name) {
            return Ok(src.clone());
        }
        #[cfg(feature = "std")]
        if self.opts.read_env_tds {
            let var = format!("HARE_TD_{mod_name}");
            if let Ok(path) = std::env::var(&var) {
                return std::fs::read_to_string(&path).map_err(|e| {
                    HareError::new(
                        ErrorKind::User,
                        loc,
                        format!("could not read module '{mod_name}' from '{path}': {e}"),
                    )
                });
            }
        }
        Err(HareError::new(
            ErrorKind::User,
            loc,
            format!(
                "could not open module '{mod_name}': typedef variable $HARE_TD_{mod_name} not set"
            ),
        ))
    }

    fn register_top_decls(&mut self, subunits: &[Subunit]) -> HareResult<()> {
        for (sidx, sub) in subunits.iter().enumerate() {
            for decl in &sub.decls {
                if matches!(decl.kind, DeclKind::StaticAssert { .. }) {
                    continue;
                }
                let is_special_fn = matches!(
                    decl.kind,
                    DeclKind::Func { flags, .. } if flags.init || flags.fini || flags.test
                );
                let ident = decl_ident(&decl.kind);
                let key = ident.unparse();
                if !is_special_fn && self.unit_decls.contains_key(&key) {
                    return self.err(decl.loc, format!("duplicate declaration '{key}'"));
                }
                let pidx = self.pending.len();
                self.pending.push(PendingDecl {
                    subunit_idx: sidx,
                    decl: decl.clone(),
                    state: ResolveState::Unresolved,
                    sym: None,
                    pre_alias: None,
                });
                if !is_special_fn {
                    self.unit_decls.insert(key, pidx);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn resolve_pending(&mut self, pidx: usize) -> HareResult<Option<SymId>> {
        match self.pending[pidx].state {
            ResolveState::Resolved => return Ok(self.pending[pidx].sym),
            ResolveState::Resolving => {
                if self.in_indirect_depth > 0
                    && matches!(self.pending[pidx].decl.kind, DeclKind::Type { .. })
                    && let Some(sym) = self.pending[pidx].sym
                {
                    return Ok(Some(sym));
                }
                let loc = self.pending[pidx].decl.loc;
                return self.err(loc, "circular dependency in declaration");
            }
            ResolveState::Unresolved => {}
        }

        self.pending[pidx].state = ResolveState::Resolving;
        let saved_sub = self.cur_subunit;
        self.cur_subunit = self.pending[pidx].subunit_idx;
        let decl = self.pending[pidx].decl.clone();

        let res = self.resolve_decl_inner(pidx, &decl);
        self.cur_subunit = saved_sub;
        let sym = res?;
        self.pending[pidx].sym = Some(sym);
        self.pending[pidx].state = ResolveState::Resolved;
        Ok(Some(sym))
    }

    fn resolve_decl_inner(&mut self, pidx: usize, decl: &Decl) -> HareResult<SymId> {
        let full_ident = self.qualify_ident(decl_ident(&decl.kind));
        match &decl.kind {
            DeclKind::Type { ty, .. } => {
                if let ast::TypeKind::Enum { storage, variants } = &ty.kind {
                    let sym_id = self.register_enum_decl(
                        pidx,
                        full_ident.clone(),
                        decl.exported,
                        *storage,
                        variants,
                    )?;
                    self.check_hosted_main_non_fn(decl.loc, decl.exported, &full_ident, None)?;
                    return Ok(sym_id);
                }
                let (alias_id, sym_id) =
                    self.ensure_pre_alias(pidx, full_ident.clone(), decl.exported);
                if let Some((sz, al)) = self.pre_size_type_ast(ty) {
                    self.types.set_alias_size_align(alias_id, sz, al);
                }
                let target_ty = self.resolve_type(ty)?;
                if self.types.dealias(target_ty) == TypeId::NEVER {
                    return self.err(decl.loc, "cannot create type alias of never");
                }
                self.types.set_alias_target(alias_id, target_ty);
                if decl.exported && !self.scan_only {
                    self.check_exported_type(decl.loc, target_ty)?;
                }
                self.check_hosted_main_non_fn(decl.loc, decl.exported, &full_ident, None)?;
                Ok(sym_id)
            }
            DeclKind::Const { ty, init, .. } => {
                let (mut final_ty, mut val) = self.eval_const_decl(decl.loc, ty.as_ref(), init)?;
                if let Some((def_ty, def_val)) = self.lookup_cli_define(&decl.kind) {
                    if self.types.is_flexible(final_ty) || self.types.is_flexible(def_ty) {
                        let Some(promoted) = self.types.promote_flexible(final_ty, def_ty) else {
                            return self.err(
                                decl.loc,
                                "constant is shadowed by -D define of incompatible type",
                            );
                        };
                        final_ty = promoted;
                        val = def_val;
                    } else if final_ty != def_ty {
                        return self.err(
                            decl.loc,
                            "constant is shadowed by -D define of incompatible type",
                        );
                    } else {
                        val = def_val;
                    }
                }
                if decl.exported && !self.scan_only {
                    self.check_exported_type(decl.loc, final_ty)?;
                }
                self.check_hosted_main_non_fn(decl.loc, decl.exported, &full_ident, None)?;
                Ok(self.alloc_sym(Symbol {
                    id: SymId(0),
                    ident: full_ident.clone(),
                    link_name: full_ident.to_sym(),
                    exported: decl.exported,
                    imported: self.scan_only,
                    kind: SymKind::Const { ty: final_ty, val },
                }))
            }
            DeclKind::Global {
                is_const,
                threadlocal,
                symbol,
                ty,
                init,
                ..
            } => {
                let binding = match ty {
                    Some(t) => Some(self.resolve_type_binding_kind(t)?),
                    None => None,
                };
                let hint = match binding {
                    Some(ty::BindingType::Concrete(t)) => Some(t),
                    Some(ty::BindingType::ContextualArray(elem)) => {
                        Some(self.types.mk_array(elem, ArrayKind::Unbounded))
                    }
                    None => None,
                };
                let link_name = self.make_link_name(
                    &full_ident,
                    symbol.as_deref(),
                    decl.exported || init.is_none(),
                );
                let defined_here = !self.scan_only && init.is_some();
                let (final_ty, init_val) = if let Some(init_ast) = init {
                    if self.scan_only {
                        let t = hint.unwrap_or(TypeId::INVALID);
                        (t, None)
                    } else {
                        let mut hexpr = self.check_expr(init_ast, hint)?;
                        let t = match binding {
                            Some(ty::BindingType::Concrete(ht)) => {
                                if self.types.size_of(ht) == super::types::SIZE_UNDEFINED {
                                    return self.err(
                                        decl.loc,
                                        "cannot initialize object of undefined size",
                                    );
                                }
                                self.coerce_in_place(&mut hexpr, ht)?;
                                ht
                            }
                            Some(ty::BindingType::ContextualArray(elem)) => {
                                let id_d = self.types.dealias(hexpr.ty);
                                let TyKind::Array {
                                    kind: ArrayKind::Bounded(n),
                                    ..
                                } = self.types.get(id_d).kind
                                else {
                                    return self.err(
                                        init_ast.loc,
                                        "cannot infer array length from non-array type",
                                    );
                                };
                                let concrete = self.types.mk_array(elem, ArrayKind::Bounded(n));
                                self.coerce_in_place(&mut hexpr, concrete)?;
                                concrete
                            }
                            None => {
                                if matches!(hexpr.ty, TypeId::NULL | TypeId::UNDEFINED) {
                                    return self.err(
                                        init_ast.loc,
                                        "cannot infer global type from null or @undefined",
                                    );
                                }
                                if let TyKind::Array {
                                    elem,
                                    kind: ArrayKind::Bounded(0),
                                } = self.types.get(hexpr.ty).kind
                                    && elem == TypeId::VOID
                                {
                                    return self.err(
                                        init_ast.loc,
                                        "cannot infer type of empty array literal",
                                    );
                                }
                                self.lower_flexible_expr(&mut hexpr)
                            }
                        };
                        let cv = self.eval_const(&hexpr)?;
                        (t, Some(cv))
                    }
                } else {
                    match binding {
                        Some(ty::BindingType::Concrete(t)) => (t, None),
                        Some(ty::BindingType::ContextualArray(_)) => {
                            return self.err(
                                decl.loc,
                                "context-defined array declaration requires an initializer",
                            );
                        }
                        None => {
                            return self.err(decl.loc, "extern global declaration requires a type");
                        }
                    }
                };
                if self.types.dealias(final_ty) == TypeId::NEVER {
                    return self.err(decl.loc, "cannot declare global of type never");
                }
                if decl.exported && !self.scan_only {
                    self.check_exported_type(decl.loc, final_ty)?;
                }
                self.check_hosted_main_non_fn(
                    decl.loc,
                    decl.exported,
                    &full_ident,
                    symbol.as_deref(),
                )?;
                Ok(self.alloc_sym(Symbol {
                    id: SymId(0),
                    ident: full_ident,
                    link_name,
                    exported: decl.exported,
                    imported: self.scan_only,
                    kind: SymKind::Global {
                        ty: final_ty,
                        is_const: *is_const,
                        threadlocal: *threadlocal,
                        defined_here,
                        init: init_val,
                    },
                }))
            }
            DeclKind::Func {
                flags,
                symbol,
                proto,
                body,
                ..
            } => {
                if flags.init || flags.fini || flags.test {
                    if body.is_none() {
                        return self.err(
                            decl.loc,
                            "@init, @fini, and @test functions must have a body",
                        );
                    }
                    if proto.variadism != ast::Variadism::None {
                        return self.err(
                            decl.loc,
                            "@init, @fini, and @test functions cannot be variadic",
                        );
                    }
                }
                let fn_ty = self.resolve_func_type(proto)?;
                let claims_main = self.check_hosted_main_fn(
                    decl.loc,
                    decl.exported,
                    &full_ident,
                    symbol.as_deref(),
                    *flags,
                    proto,
                    fn_ty,
                    body.is_some(),
                )?;
                if decl.exported && !self.scan_only {
                    self.check_exported_type(decl.loc, fn_ty)?;
                }
                let is_main = claims_main && body.is_some();
                let link_name = if let Some(s) = symbol {
                    s.clone()
                } else if claims_main {
                    self.opts.main_sym.clone()
                } else {
                    self.make_link_name(&full_ident, None, decl.exported || body.is_none())
                };
                let defined_here = !self.scan_only && body.is_some();
                let sym_id = self.alloc_sym(Symbol {
                    id: SymId(0),
                    ident: full_ident,
                    link_name,
                    exported: decl.exported,
                    imported: self.scan_only,
                    kind: SymKind::Func {
                        ty: fn_ty,
                        flags: *flags,
                        defined_here,
                    },
                });
                if is_main {
                    self.main_sym = Some(sym_id);
                }
                let defaults: Vec<Option<ast::Expr>> =
                    proto.params.iter().map(|p| p.default_val.clone()).collect();
                if defaults.iter().any(Option::is_some) {
                    self.fn_defaults.insert(sym_id, defaults);
                }
                Ok(sym_id)
            }
            DeclKind::StaticAssert { .. } => unreachable!(),
        }
    }

    fn check_exported_type(&self, loc: Loc, ty: TypeId) -> HareResult<()> {
        let mut visited = alloc::collections::BTreeSet::new();
        self.check_exported_type_rec(loc, ty, &mut visited)
    }

    fn check_exported_type_rec(
        &self,
        loc: Loc,
        ty: TypeId,
        visited: &mut alloc::collections::BTreeSet<TypeId>,
    ) -> HareResult<()> {
        if !visited.insert(ty) {
            return Ok(());
        }
        match &self.types.get(ty).kind {
            TyKind::Alias { exported, .. } | TyKind::Enum { exported, .. } => {
                if !exported {
                    return self.err(
                        loc,
                        format!(
                            "cannot use unexported type '{}' in exported declaration",
                            self.types.format_type(ty)
                        ),
                    );
                }
            }
            TyKind::Array { elem, .. }
            | TyKind::Slice(elem)
            | TyKind::Error(elem)
            | TyKind::Pointer { referent: elem, .. } => {
                self.check_exported_type_rec(loc, *elem, visited)?;
            }
            TyKind::Func(sig) => {
                for p in &sig.params {
                    self.check_exported_type_rec(loc, p.ty, visited)?;
                }
                self.check_exported_type_rec(loc, sig.result, visited)?;
            }
            TyKind::Struct { fields, .. } | TyKind::Union { fields } => {
                for f in fields {
                    self.check_exported_type_rec(loc, f.ty, visited)?;
                }
            }
            TyKind::Tagged(ms) => {
                for &m in ms {
                    self.check_exported_type_rec(loc, m, visited)?;
                }
            }
            TyKind::Tuple(elems) => {
                for el in elems {
                    self.check_exported_type_rec(loc, el.ty, visited)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn check_hosted_main_non_fn(
        &self,
        loc: Loc,
        exported: bool,
        full_ident: &Ident,
        symbol: Option<&str>,
    ) -> HareResult<()> {
        if self.scan_only || !exported || self.opts.main_sym.is_empty() || !self.opts.ns.is_empty()
        {
            return Ok(());
        }
        let claims = match symbol {
            Some(s) => s == self.opts.main_sym,
            None => self.is_main_ident(full_ident),
        };
        if claims {
            return self.err(loc, "main declaration must be an exported function");
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn check_hosted_main_fn(
        &self,
        loc: Loc,
        exported: bool,
        full_ident: &Ident,
        symbol: Option<&str>,
        flags: ast::FuncFlags,
        proto: &ast::FuncType,
        fn_ty: TypeId,
        has_body: bool,
    ) -> HareResult<bool> {
        if self.scan_only || self.opts.main_sym.is_empty() || !self.opts.ns.is_empty() {
            return Ok(false);
        }
        if flags.init || flags.fini || flags.test {
            return Ok(false);
        }
        if !exported {
            if has_body && symbol.is_none() && self.is_main_ident(full_ident) {
                return self.err(loc, "main function must be exported");
            }
            return Ok(false);
        }
        let claims = match symbol {
            Some(s) => s == self.opts.main_sym,
            None => self.is_main_ident(full_ident),
        };
        if !claims {
            return Ok(false);
        }
        if !proto.params.is_empty() || proto.variadism != ast::Variadism::None {
            return self.err(loc, "main function must take no parameters");
        }
        let ret_ty = match &self.types.get(fn_ty).kind {
            TyKind::Func(sig) => sig.result,
            _ => TypeId::INVALID,
        };
        if ret_ty != TypeId::VOID {
            return self.err(loc, "main function must return void");
        }
        Ok(true)
    }

    pub(crate) fn ensure_pre_alias(
        &mut self,
        pidx: usize,
        full_ident: Ident,
        exported: bool,
    ) -> (TypeId, SymId) {
        if let (Some(a), Some(s)) = (self.pending[pidx].pre_alias, self.pending[pidx].sym) {
            return (a, s);
        }
        let alias_id = self.types.mk_alias(full_ident.clone(), exported);
        let sym_id = self.alloc_sym(Symbol {
            id: SymId(0),
            ident: full_ident.clone(),
            link_name: full_ident.to_sym(),
            exported,
            imported: self.scan_only,
            kind: SymKind::Type(alias_id),
        });
        self.pending[pidx].sym = Some(sym_id);
        self.pending[pidx].pre_alias = Some(alias_id);
        (alias_id, sym_id)
    }

    fn pre_size_type_ast(&self, ty: &ast::TypeExpr) -> Option<(u64, u64)> {
        match &ty.kind {
            ast::TypeKind::Pointer { .. } => {
                let sz = self.types.size_of(TypeId::UINTPTR);
                Some((sz, sz))
            }
            ast::TypeKind::Slice(_) => {
                let sz = self.types.size_of(TypeId::UINTPTR);
                Some((3 * sz, sz))
            }
            ast::TypeKind::Error(inner) => self.pre_size_type_ast(inner),
            ast::TypeKind::Prim(p) => {
                let id = TypeStore::prim_id(*p);
                let sz = self.types.size_of(id);
                let al = self.types.align_of(id);
                if sz != super::types::SIZE_UNDEFINED {
                    Some((sz, al))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn register_enum_decl(
        &mut self,
        pidx: usize,
        ident: Ident,
        exported: bool,
        storage: ast::PrimType,
        variants: &[ast::EnumVariantDecl],
    ) -> HareResult<SymId> {
        let storage_ty = TypeStore::prim_id(storage);
        let enum_ty = self
            .types
            .mk_enum(ident.clone(), exported, storage_ty, BTreeMap::new());
        let sym_id = self.alloc_sym(Symbol {
            id: SymId(0),
            ident: ident.clone(),
            link_name: ident.to_sym(),
            exported,
            imported: self.scan_only,
            kind: SymKind::Type(enum_ty),
        });
        let mut by_name = BTreeMap::new();
        for (i, v) in variants.iter().enumerate() {
            by_name.insert(v.name.clone(), i);
        }
        let n = variants.len();
        self.pending_enums.insert(
            enum_ty,
            PendingEnum {
                subunit_idx: self.pending[pidx].subunit_idx,
                storage: storage_ty,
                variants: variants.to_vec(),
                states: vec![ResolveState::Unresolved; n],
                values: vec![None; n],
                by_name,
            },
        );
        Ok(sym_id)
    }

    fn resolve_enum_variant(&mut self, enum_ty: TypeId, vidx: usize) -> HareResult<i128> {
        let (state, cached, sub_idx, storage_ty, vdecl) = {
            let pe = self.pending_enums.get(&enum_ty).unwrap();
            (
                pe.states[vidx],
                pe.values[vidx],
                pe.subunit_idx,
                pe.storage,
                pe.variants[vidx].clone(),
            )
        };
        match state {
            ResolveState::Resolved => return Ok(cached.unwrap()),
            ResolveState::Resolving => {
                return self.err(vdecl.loc, "circular dependency in enum variant");
            }
            ResolveState::Unresolved => {}
        }
        self.pending_enums.get_mut(&enum_ty).unwrap().states[vidx] = ResolveState::Resolving;
        let saved_sub = self.cur_subunit;
        self.cur_subunit = sub_idx;
        self.cur_enum_stack.push(enum_ty);

        let val_res = if let Some(expr) = &vdecl.value {
            self.check_expr(expr, Some(storage_ty))
                .and_then(|hexpr| self.eval_const(&hexpr))
                .and_then(|cv| {
                    const_to_i128(&cv).ok_or_else(|| {
                        HareError::new(
                            ErrorKind::Check,
                            vdecl.loc,
                            "enum variant value must be integer/rune",
                        )
                    })
                })
        } else if vidx == 0 {
            Ok(0)
        } else {
            self.resolve_enum_variant(enum_ty, vidx - 1).map(|v| v + 1)
        };

        self.cur_enum_stack.pop();
        self.cur_subunit = saved_sub;
        let val = val_res?;

        let (lo, hi) = self
            .types
            .int_bounds(storage_ty)
            .unwrap_or((0, u32::MAX as i128));
        if val < lo || val > hi {
            return self.err(
                vdecl.loc,
                format!("enum variant '{}' value {val} out of range", vdecl.name),
            );
        }
        {
            let pe = self.pending_enums.get_mut(&enum_ty).unwrap();
            pe.values[vidx] = Some(val);
            pe.states[vidx] = ResolveState::Resolved;
        }
        self.types.insert_enum_variant(enum_ty, vdecl.name, val);
        Ok(val)
    }

    fn resolve_all_pending_enums(&mut self) -> HareResult<()> {
        let keys: Vec<(TypeId, usize)> = self
            .pending_enums
            .iter()
            .map(|(&ty, pe)| (ty, pe.variants.len()))
            .collect();
        for (ty, n) in keys {
            for i in 0..n {
                self.resolve_enum_variant(ty, i)?;
            }
        }
        Ok(())
    }

    fn is_main_ident(&self, full: &Ident) -> bool {
        if let Some(ref want) = self.opts.main_ident {
            return full == want;
        }
        full.0.len() == 1 && full.0[0] == "main"
    }

    pub(crate) fn qualify_ident(&self, ident: &Ident) -> Ident {
        if self.opts.ns.is_empty() || ident.0.len() > 1 {
            ident.clone()
        } else {
            ident.with_prefix(&self.opts.ns)
        }
    }

    fn make_link_name(&mut self, full: &Ident, explicit: Option<&str>, external: bool) -> String {
        if let Some(s) = explicit {
            return String::from(s);
        }
        if external {
            full.to_sym()
        } else {
            self.anon_counter += 1;
            format!("{}.{}", full.to_sym(), self.anon_counter)
        }
    }

    pub(crate) fn lookup_ident(&mut self, ident: &Ident, loc: Loc) -> HareResult<ScopeItem> {
        // 1. Single-segment identifier: check enclosing enum -> local scopes -> unit decls -> subunit imports.
        if ident.is_single() {
            let name = &ident.0[0];
            if let Some(&cur_et) = self.cur_enum_stack.last()
                && let Some((vidx, storage)) = self
                    .pending_enums
                    .get(&cur_et)
                    .and_then(|pe| pe.by_name.get(name).map(|&i| (i, pe.storage)))
            {
                let v = self.resolve_enum_variant(cur_et, vidx)?;
                return Ok(ScopeItem::Const {
                    ty: cur_et,
                    val: self.enum_const_val(storage, v),
                });
            }
            for sc in self.scopes.iter().rev() {
                if let Some(item) = sc.locals.get(name) {
                    return Ok(item.clone());
                }
            }
            if let Some(&pidx) = self.unit_decls.get(name) {
                if self.pending[pidx].state == ResolveState::Resolving
                    && matches!(self.pending[pidx].decl.kind, DeclKind::Const { .. })
                    && let Some((ty, val)) = self.lookup_cli_define(&self.pending[pidx].decl.kind)
                {
                    return Ok(ScopeItem::Const { ty, val });
                }
                let Some(sym) = self.resolve_pending(pidx)? else {
                    return self.err(loc, format!("undefined identifier '{name}'"));
                };
                return Ok(ScopeItem::Sym(sym));
            }
            if let Some(item) = self
                .subunit_imports
                .get(self.cur_subunit)
                .and_then(|m| m.get(name))
            {
                return Ok(item.clone());
            }
            if !self.scan_only {
                let full_key = if self.opts.ns.is_empty() {
                    name.clone()
                } else {
                    format!("{}::{name}", self.opts.ns.join("::"))
                };
                if let Some((ty, val)) = self
                    .resolved_defines
                    .get(&full_key)
                    .or_else(|| self.resolved_defines.get(name))
                    .cloned()
                {
                    return Ok(ScopeItem::Const { ty, val });
                }
            }
            return self.err(loc, format!("undefined identifier '{name}'"));
        }

        // 2. Multi-segment identifier:
        //    - Could be `EnumType::VARIANT` (2 segments where first is an enum in scope)
        //    - Could be `mod::member` or `mod::EnumType::VARIANT`
        //    - Could be a direct qualified declaration in a `.td` file (like `rt::malloc`)
        let full = ident.unparse();
        if let Some(&pidx) = self.unit_decls.get(&full) {
            let Some(sym) = self.resolve_pending(pidx)? else {
                return self.err(loc, format!("undefined identifier '{full}'"));
            };
            return Ok(ScopeItem::Sym(sym));
        }

        let head = &ident.0[0];
        // Check enum access `E::V` (skip local variables, which cannot be namespaces).
        if ident.0.len() == 2 {
            let sym_opt = if let Some(&pidx) = self.unit_decls.get(head)
                && self.pending[pidx].state != ResolveState::Resolving
                && matches!(self.pending[pidx].decl.kind, DeclKind::Type { .. })
            {
                self.resolve_pending(pidx)?
            } else if let Some(ScopeItem::Sym(s)) = self
                .subunit_imports
                .get(self.cur_subunit)
                .and_then(|m| m.get(head))
                .cloned()
            {
                Some(s)
            } else {
                None
            };
            if let Some(sym_id) = sym_opt
                && let SymKind::Type(tid) = self.symbols[sym_id.0 as usize].kind
            {
                let deal = self.types.dealias(tid);
                let vname = &ident.0[1];
                if let Some((vidx, storage)) = self
                    .pending_enums
                    .get(&deal)
                    .and_then(|pe| pe.by_name.get(vname).map(|&i| (i, pe.storage)))
                {
                    let v = self.resolve_enum_variant(deal, vidx)?;
                    return Ok(ScopeItem::Const {
                        ty: deal,
                        val: self.enum_const_val(storage, v),
                    });
                }
                if let TyKind::Enum {
                    storage, variants, ..
                } = self.types.get(deal).kind.clone()
                {
                    if let Some(&v) = variants.get(vname) {
                        return Ok(ScopeItem::Const {
                            ty: deal,
                            val: self.enum_const_val(storage, v),
                        });
                    }
                    return self.err(loc, format!("enum '{}' has no variant '{vname}'", head));
                }
            }
        }

        // Check multi-segment imported module path (e.g. `use crypto::math;` -> `crypto::math::fn`).
        if ident.0.len() >= 3 {
            for split in (2..ident.0.len()).rev() {
                let mod_key = ident.0[..split].join("::");
                if let Some(ScopeItem::Module(exports)) = self
                    .subunit_imports
                    .get(self.cur_subunit)
                    .and_then(|m| m.get(&mod_key))
                    .cloned()
                {
                    return self.lookup_in_module(&exports, &ident.0[split..], loc);
                }
            }
        }

        // Check full-path cached module first when scanning `.td` files with length >= 3
        // (e.g. `types::c::char` inside a `.td` file that imports both `types` and `types::c`).
        if self.scan_only && ident.0.len() >= 3 {
            for split in (2..ident.0.len()).rev() {
                let mod_key = ident.0[..split].join("::");
                if let Some(exports) = self.mod_cache.get(&mod_key).cloned() {
                    return self.lookup_in_module(&exports, &ident.0[split..], loc);
                }
            }
        }

        // Check imported module `mod::member` or `mod::Enum::VARIANT`
        let mod_entry = self
            .subunit_imports
            .get(self.cur_subunit)
            .and_then(|m| m.get(head))
            .cloned();
        if let Some(ScopeItem::Module(exports)) = mod_entry {
            return self.lookup_in_module(&exports, &ident.0[1..], loc);
        }

        // Check full-path cached module (only inside `.td` files referencing `foo::bar`).
        if self.scan_only {
            for split in (1..ident.0.len()).rev() {
                let mod_key = ident.0[..split].join("::");
                if let Some(exports) = self.mod_cache.get(&mod_key).cloned() {
                    return self.lookup_in_module(&exports, &ident.0[split..], loc);
                }
            }
        }

        self.err(loc, format!("undefined identifier '{full}'"))
    }

    fn enum_const_val(&self, storage: TypeId, v: i128) -> ConstVal {
        if storage == TypeId::RUNE {
            ConstVal::Rune(v as u32)
        } else if self.types.is_signed(storage) {
            ConstVal::Int(v)
        } else {
            ConstVal::Uint(v as u64)
        }
    }

    fn lookup_in_module(
        &self,
        exports: &BTreeMap<String, ModuleEntry>,
        rest: &[String],
        loc: Loc,
    ) -> HareResult<ScopeItem> {
        let Some(first) = rest.first() else {
            return self.err(loc, "expected member after module name");
        };
        let Some(ent) = exports.get(first) else {
            return self.err(loc, format!("no exported member '{first}'"));
        };
        if rest.len() == 1 {
            let ModuleEntry::Sym(s) = ent;
            return Ok(ScopeItem::Sym(*s));
        }
        if rest.len() == 2 {
            let ModuleEntry::Sym(sym_id) = ent;
            if let SymKind::Type(tid) = self.symbols[sym_id.0 as usize].kind {
                let deal = self.types.dealias(tid);
                if let TyKind::Enum {
                    storage, variants, ..
                } = &self.types.get(deal).kind
                {
                    let vname = &rest[1];
                    if let Some(&v) = variants.get(vname) {
                        let cv = if *storage == TypeId::RUNE {
                            ConstVal::Rune(v as u32)
                        } else if self.types.is_signed(*storage) {
                            ConstVal::Int(v)
                        } else {
                            ConstVal::Uint(v as u64)
                        };
                        return Ok(ScopeItem::Const { ty: deal, val: cv });
                    }
                }
            }
        }
        self.err(loc, format!("undefined member '{}'", rest.join("::")))
    }

    fn check_static_assert(
        &mut self,
        loc: Loc,
        cond: Option<&ast::Expr>,
        message: Option<&ast::Expr>,
    ) -> HareResult<()> {
        let msg = self.eval_assert_msg(message)?;
        let Some(cond_ast) = cond else {
            return self.err(loc, format!("static abort: {msg}"));
        };
        let hcond = self.check_expr(cond_ast, Some(TypeId::BOOL))?;
        if self.types.dealias(hcond.ty) != TypeId::BOOL {
            return self.err(loc, "static assert condition must be bool");
        }
        let val = self.eval_const(&hcond)?;
        match val {
            ConstVal::Bool(true) => Ok(()),
            ConstVal::Bool(false) => self.err(loc, format!("static assertion failed: {msg}")),
            _ => self.err(loc, "static assert condition is not constant"),
        }
    }

    pub(crate) fn eval_assert_msg(&mut self, message: Option<&ast::Expr>) -> HareResult<String> {
        let Some(m) = message else {
            return Ok(String::from("assertion failed"));
        };
        let hm = self.check_expr(m, Some(TypeId::STR))?;
        if self.types.dealias(hm.ty) != TypeId::STR {
            return self.err(m.loc, "static assert message must be a string");
        }
        match self.eval_const(&hm)? {
            ConstVal::Str(b) => Ok(String::from_utf8_lossy(&b).into_owned()),
            _ => self.err(m.loc, "static assert message must be a constant string"),
        }
    }

    pub(crate) fn type_contains_error(&self, ty: TypeId) -> bool {
        if self.types.is_error(ty) {
            return true;
        }
        match &self.types.get(self.types.dealias(ty)).kind {
            TyKind::Tagged(ms) => ms.iter().any(|&m| self.type_contains_error(m)),
            _ => false,
        }
    }

    pub(crate) fn type_has_default(&self, ty: TypeId) -> bool {
        match &self.types.get(ty).kind {
            TyKind::Alias {
                target: Some(t), ..
            }
            | TyKind::Error(t) => self.type_has_default(*t),
            TyKind::Prim(p) => !matches!(
                p,
                ast::PrimType::Never | ast::PrimType::Opaque | ast::PrimType::Null
            ),
            TyKind::Pointer { nullable, .. } => *nullable,
            TyKind::Slice(_) => true,
            TyKind::Array { elem, kind } => {
                matches!(kind, ArrayKind::Bounded(_)) && self.type_has_default(*elem)
            }
            TyKind::Tuple(elems) => elems.iter().all(|e| self.type_has_default(e.ty)),
            TyKind::Struct { fields, .. } => fields.iter().all(|f| self.type_has_default(f.ty)),
            TyKind::Union { fields } => {
                fields.is_empty() || fields.iter().any(|f| self.type_has_default(f.ty))
            }
            TyKind::Enum { variants, .. } => variants.values().any(|&v| v == 0),
            TyKind::Tagged(_) | TyKind::Func(_) => false,
            _ => false,
        }
    }

    pub(crate) fn is_valid_type_test(&self, from_ty: TypeId, target: TypeId) -> bool {
        let td = self.types.dealias(target);
        if matches!(td, TypeId::NEVER | TypeId::OPAQUE)
            || self.types.size_of(target) == super::types::SIZE_UNDEFINED
        {
            return false;
        }
        let from_d = self.types.dealias(from_ty);
        match self.types.get(from_d).kind {
            TyKind::Tagged(_) => {
                self.types
                    .tagged_select_subtype(from_ty, target, false)
                    .is_some()
                    || self
                        .types
                        .tagged_select_subtype(from_ty, target, true)
                        .is_some()
                    || self.types.tagged_subset_compat(from_ty, target)
            }
            TyKind::Pointer {
                nullable: true,
                referent,
            } => {
                if td == TypeId::NULL {
                    return true;
                }
                if let TyKind::Pointer {
                    nullable: false,
                    referent: r2,
                } = self.types.get(td).kind
                {
                    if self.types.dealias(r2) == self.types.dealias(referent) {
                        return true;
                    }
                    if matches!(
                        self.types.get(self.types.dealias(referent)).kind,
                        TyKind::Tagged(_)
                    ) {
                        return self.is_valid_type_test(referent, r2);
                    }
                }
                false
            }
            TyKind::Pointer {
                nullable: false,
                referent,
            } if matches!(
                self.types.get(self.types.dealias(referent)).kind,
                TyKind::Tagged(_)
            ) =>
            {
                if self.types.size_of(td) == 0 {
                    self.is_valid_type_test(referent, target)
                } else if let TyKind::Pointer {
                    nullable: false,
                    referent: r2,
                } = self.types.get(td).kind
                {
                    self.types.dealias(r2) == self.types.dealias(referent)
                        || self.is_valid_type_test(referent, r2)
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    pub(crate) fn slice_ref_of(expr: &super::hir::HirExpr) -> Option<IterSliceRef> {
        match &expr.kind {
            super::hir::HirExprKind::LocalRef(lid) => Some(IterSliceRef::Local(*lid)),
            super::hir::HirExprKind::GlobalRef(sym) => Some(IterSliceRef::Global(*sym)),
            super::hir::HirExprKind::Unary {
                op: ast::UnOp::Addr | ast::UnOp::Deref,
                operand,
            } => Self::slice_ref_of(operand),
            super::hir::HirExprKind::Index { obj, .. }
            | super::hir::HirExprKind::Slice { obj, .. } => Self::slice_ref_of(obj),
            _ => None,
        }
    }
}

pub(crate) fn decl_ident(kind: &DeclKind) -> &Ident {
    match kind {
        DeclKind::Global { ident, .. }
        | DeclKind::Const { ident, .. }
        | DeclKind::Type { ident, .. }
        | DeclKind::Func { ident, .. } => ident,
        DeclKind::StaticAssert { .. } => unreachable!(),
    }
}

pub(crate) fn const_to_i128(cv: &ConstVal) -> Option<i128> {
    match cv {
        ConstVal::Int(v) => Some(*v),
        ConstVal::Uint(v) => Some(*v as i128),
        ConstVal::Rune(r) => Some(*r as i128),
        _ => None,
    }
}
