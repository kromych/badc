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
use super::types::{TyKind, TypeId, TypeStore};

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
    Func,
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
    pub(crate) fn_defaults: BTreeMap<SymId, Vec<Option<ast::Expr>>>,
    pub(crate) anon_counter: u32,
    pub(crate) funcs: Vec<HirFunc>,
    pub(crate) main_sym: Option<SymId>,

    // Per-function state
    pub(crate) cur_ret_ty: TypeId,
    pub(crate) cur_locals: Vec<LocalVar>,
    pub(crate) scopes: Vec<ControlScope>,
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
            fn_defaults: BTreeMap::new(),
            anon_counter: 0,
            funcs: Vec::new(),
            main_sym: None,
            cur_ret_ty: TypeId::VOID,
            cur_locals: Vec::new(),
            scopes: Vec::new(),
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
        self.register_top_decls(&unit.subunits)?;

        // Resolve all top-level declarations (types, globals, constants, function prototypes).
        let n_pending = self.pending.len();
        for i in 0..n_pending {
            self.resolve_pending(i)?;
        }
        self.resolve_all_pending_enums()?;
        self.types.recompute_layouts();

        // Check static asserts at unit scope.
        for sub in &unit.subunits {
            self.cur_subunit = sub.file;
            for decl in &sub.decls {
                if let DeclKind::StaticAssert { cond, message } = &decl.kind {
                    self.check_static_assert(decl.loc, cond.as_ref(), message.as_ref())?;
                }
            }
        }

        // Check all function bodies.
        for i in 0..n_pending {
            let is_fn = matches!(
                self.pending[i].decl.kind,
                DeclKind::Func { body: Some(_), .. }
            );
            if !is_fn {
                continue;
            }
            let sym_id = self.pending[i].sym.unwrap();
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
            if flags.test && !self.opts.is_test {
                continue;
            }
            self.cur_subunit = sub_idx;
            let hf = self.check_func_body(sym_id, flags, &proto, &body)?;
            self.funcs.push(hf);
        }

        Ok(HirUnit {
            ns: self.opts.ns.clone(),
            source_files: self.source_files,
            types: self.types,
            symbols: self.symbols,
            funcs: self.funcs,
            main_sym: self.main_sym,
            imports: self.imports_used,
        })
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
            self.resolve_pending(i)?;
        }
        self.resolve_all_pending_enums()?;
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
                // Apply `-D` override on matching constant declarations.
                let mut decl_eff = decl.clone();
                if matches!(decl_eff.kind, DeclKind::Const { .. }) {
                    let full_key = if self.opts.ns.is_empty() {
                        key.clone()
                    } else {
                        ident.with_prefix(&self.opts.ns).unparse()
                    };
                    if let Some(over) = self
                        .overrides
                        .get(&full_key)
                        .or_else(|| self.overrides.get(&key))
                    {
                        decl_eff.kind = over.kind.clone();
                    }
                }
                let pidx = self.pending.len();
                self.pending.push(PendingDecl {
                    subunit_idx: sidx,
                    decl: decl_eff,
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
                if let Some(sym) = self.pending[pidx].sym {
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
                        full_ident,
                        decl.exported,
                        *storage,
                        variants,
                    )?;
                    return Ok(sym_id);
                }
                let (alias_id, sym_id) = self.ensure_pre_alias(pidx, full_ident, decl.exported);
                if let Some((sz, al)) = self.pre_size_type_ast(ty) {
                    self.types.set_alias_size_align(alias_id, sz, al);
                }
                let target_ty = self.resolve_type(ty)?;
                self.types.set_alias_target(alias_id, target_ty);
                Ok(sym_id)
            }
            DeclKind::Const { ty, init, .. } => {
                let hint = match ty {
                    Some(t) => Some(self.resolve_type_binding(t)?),
                    None => None,
                };
                let mut hexpr = self.check_expr(init, hint)?;
                let final_ty = match hint {
                    Some(t) => self.coerce_binding_type(t, &mut hexpr)?,
                    None => hexpr.ty,
                };
                let val = self.eval_const(&hexpr)?;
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
                let hint = match ty {
                    Some(t) => Some(self.resolve_type_binding(t)?),
                    None => None,
                };
                let link_name = self.make_link_name(&full_ident, symbol.as_deref(), decl.exported);
                let defined_here = !self.scan_only && init.is_some();
                let (final_ty, init_val) = if let Some(init_ast) = init {
                    if self.scan_only {
                        let t = hint.unwrap_or(TypeId::INVALID);
                        (t, None)
                    } else {
                        let mut hexpr = self.check_expr(init_ast, hint)?;
                        let t = match hint {
                            Some(ht) => self.coerce_binding_type(ht, &mut hexpr)?,
                            None => self.lower_flexible_expr(&mut hexpr),
                        };
                        let cv = self.eval_const(&hexpr)?;
                        (t, Some(cv))
                    }
                } else {
                    let t = hint.ok_or_else(|| {
                        HareError::new(
                            ErrorKind::Check,
                            decl.loc,
                            "extern global declaration requires a type",
                        )
                    })?;
                    (t, None)
                };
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
                let fn_ty = self.resolve_func_type(proto)?;
                let is_main = !self.scan_only
                    && decl.exported
                    && body.is_some()
                    && !flags.init
                    && !flags.fini
                    && !flags.test
                    && self.is_main_ident(&full_ident);
                let link_name = if let Some(s) = symbol {
                    s.clone()
                } else if is_main {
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
                let sym = self.resolve_pending(pidx)?.unwrap();
                return Ok(ScopeItem::Sym(sym));
            }
            if let Some(item) = self
                .subunit_imports
                .get(self.cur_subunit)
                .and_then(|m| m.get(name))
            {
                return Ok(item.clone());
            }
            return self.err(loc, format!("undefined identifier '{name}'"));
        }

        // 2. Multi-segment identifier:
        //    - Could be `EnumType::VARIANT` (2 segments where first is an enum in scope)
        //    - Could be `mod::member` or `mod::EnumType::VARIANT`
        //    - Could be a direct qualified declaration in a `.td` file (like `rt::malloc`)
        let full = ident.unparse();
        if let Some(&pidx) = self.unit_decls.get(&full) {
            let sym = self.resolve_pending(pidx)?.unwrap();
            return Ok(ScopeItem::Sym(sym));
        }

        let head = &ident.0[0];
        // Check enum access `E::V` (skip local variables, which cannot be namespaces).
        if ident.0.len() == 2 {
            let sym_opt = if let Some(&pidx) = self.unit_decls.get(head) {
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

        // Check imported module `mod::member` or `mod::Enum::VARIANT`
        let mod_entry = self
            .subunit_imports
            .get(self.cur_subunit)
            .and_then(|m| m.get(head))
            .cloned();
        if let Some(ScopeItem::Module(exports)) = mod_entry {
            return self.lookup_in_module(&exports, &ident.0[1..], loc);
        }

        // Check full-path cached module (e.g. inside `.td` files referencing `foo::bar::baz`)
        for split in (1..ident.0.len()).rev() {
            let mod_key = ident.0[..split].join("::");
            if let Some(exports) = self.mod_cache.get(&mod_key).cloned() {
                return self.lookup_in_module(&exports, &ident.0[split..], loc);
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
        let Some(cond_ast) = cond else {
            let msg = self.eval_assert_msg(message)?;
            return self.err(loc, format!("static abort: {msg}"));
        };
        let hcond = self.check_expr(cond_ast, Some(TypeId::BOOL))?;
        if self.types.dealias(hcond.ty) != TypeId::BOOL {
            return self.err(loc, "static assert condition must be bool");
        }
        let val = self.eval_const(&hcond)?;
        match val {
            ConstVal::Bool(true) => Ok(()),
            ConstVal::Bool(false) => {
                let msg = self.eval_assert_msg(message)?;
                self.err(loc, format!("static assertion failed: {msg}"))
            }
            _ => self.err(loc, "static assert condition is not constant"),
        }
    }

    pub(crate) fn eval_assert_msg(&mut self, message: Option<&ast::Expr>) -> HareResult<String> {
        let Some(m) = message else {
            return Ok(String::from("assertion failed"));
        };
        let hm = self.check_expr(m, Some(TypeId::STR))?;
        if let Ok(ConstVal::Str(b)) = self.eval_const(&hm) {
            return Ok(String::from_utf8_lossy(&b).into_owned());
        }
        Ok(String::from("assertion failed"))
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
