//! Multi-module semantic analysis, generic instantiation, and macro expansion for C3.

mod eval;
mod expr;
mod stmt;
mod types_resolve;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::Target;

use super::ast::{
    AliasDecl, Attribute, ConstDecl, EnumDecl, FnDecl, MacroDecl, ModuleFile, ModuleSection,
    StructDecl, TopDecl, VarDecl,
};
use super::diag::{C3Error, Phase};
use super::hir::{
    EntryKind, ExternFnInfo, FaultId, FaultInfo, FnId, GlobalId, GlobalInit, LocalId, LocalInfo,
    TypedFn, TypedGlobal, TypedProgram,
};
use super::span::Span;
use super::types::{ConstVal, TypeId, TypeTable};

/// A named input module unit fed to semantic analysis.
#[derive(Debug, Clone)]
pub struct SourceUnit {
    pub default_module: String,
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
    pub is_noreturn: bool,
    pub init_priority: Option<u32>,
    pub is_finalizer: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct FnParamSig {
    pub name: Option<String>,
    pub ty: TypeId,
    pub default: Option<super::ast::Expr>,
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
    pub fn_aliases: BTreeMap<String, Vec<String>>,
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
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct GenericModuleTemplate {
    pub section: ModuleSection,
}

/// Analyze one or more parsed C3 source units into a typed HIR program.
pub fn analyze_units(units: &[SourceUnit], target: Target) -> Result<TypedProgram, Vec<C3Error>> {
    let mut a = Analyzer::new(target);
    a.run(units);
    if a.errors.is_empty() {
        Ok(a.finish())
    } else {
        Err(a.errors)
    }
}

pub(crate) struct Analyzer {
    pub(crate) types: TypeTable,
    pub(crate) modules: BTreeMap<String, ModuleScope>,
    pub(crate) generic_templates: BTreeMap<String, GenericModuleTemplate>,
    pub(crate) generic_instances: BTreeMap<String, String>,
    pub(crate) faults: Vec<FaultInfo>,
    pub(crate) fn_sigs: Vec<FnSig>,
    pub(crate) extern_fns: Vec<ExternFnInfo>,
    pub(crate) methods: BTreeMap<(TypeId, String), FnId>,
    pub(crate) macro_methods: BTreeMap<(TypeId, String), (String, MacroDecl)>,
    pub(crate) globals: Vec<GlobalInfo>,
    pub(crate) global_inits: Vec<Option<GlobalInit>>,
    pub(crate) typed_fns: Vec<TypedFn>,
    pub(crate) pending_fn_bodies: Vec<(String, FnId, FnDecl)>,
    pub(crate) pending_structs: Vec<(String, TypeId, StructDecl)>,
    pub(crate) pending_aliases: Vec<(String, AliasDecl)>,
    pub(crate) pending_consts: Vec<(String, ConstDecl)>,
    pub(crate) pending_globals: Vec<(String, GlobalId, VarDecl)>,
    pub(crate) pending_enums: Vec<(String, TypeId, EnumDecl)>,
    pub(crate) entry_fn: Option<FnId>,
    pub(crate) entry_kind: EntryKind,
    pub(crate) errors: Vec<C3Error>,
    pub(crate) next_label_id: u32,
    pub(crate) next_lambda_id: u32,
    /// Active generic substitution map during generic instantiation.
    pub(crate) generic_type_env: BTreeMap<String, TypeId>,
    pub(crate) generic_const_env: BTreeMap<String, ConstVal>,
    /// Current module being analyzed.
    pub(crate) cur_mod: String,
    /// Function-local checking state.
    pub(crate) cur_fn_ret: TypeId,
    pub(crate) cur_locals: Vec<LocalInfo>,
    pub(crate) scopes: Vec<BTreeMap<String, LocalId>>,
    pub(crate) loop_stack: Vec<LoopTarget>,
    pub(crate) macro_depth: u32,
    /// Hygienic `#expr` macro parameter frames: each frame maps `param_name -> (arg_expr, caller_scope_depth)`.
    pub(crate) macro_expr_frames: Vec<BTreeMap<String, (super::ast::Expr, usize)>>,
}

#[derive(Debug, Clone)]
pub(crate) struct LoopTarget {
    pub label: Option<String>,
    pub label_id: u32,
    pub is_switch: bool,
}

impl Analyzer {
    fn new(target: Target) -> Self {
        let mut a = Self {
            types: TypeTable::new(target),
            modules: BTreeMap::new(),
            generic_templates: BTreeMap::new(),
            generic_instances: BTreeMap::new(),
            faults: Vec::new(),
            fn_sigs: Vec::new(),
            extern_fns: Vec::new(),
            methods: BTreeMap::new(),
            macro_methods: BTreeMap::new(),
            globals: Vec::new(),
            global_inits: Vec::new(),
            typed_fns: Vec::new(),
            pending_fn_bodies: Vec::new(),
            pending_structs: Vec::new(),
            pending_aliases: Vec::new(),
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
            cur_mod: String::new(),
            cur_fn_ret: TypeId::VOID,
            cur_locals: Vec::new(),
            scopes: Vec::new(),
            loop_stack: Vec::new(),
            macro_depth: 0,
            macro_expr_frames: Vec::new(),
        };
        a.seed_builtin_aliases();
        a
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
        self.errors.push(C3Error::new(Phase::Sema, span, msg));
    }

    pub(crate) fn alloc_label(&mut self) -> u32 {
        let id = self.next_label_id;
        self.next_label_id += 1;
        id
    }

    fn run(&mut self, units: &[SourceUnit]) {
        // Pass 1: collect non-generic sections & generic module templates.
        let mut concrete_sections: Vec<(String, ModuleSection)> = Vec::new();
        for unit in units {
            for sec in &unit.file.sections {
                let mname = if sec.name.is_empty() {
                    unit.default_module.clone()
                } else {
                    sec.name.join("::")
                };
                if !sec.generic_params.is_empty() {
                    self.generic_templates.insert(
                        mname,
                        GenericModuleTemplate {
                            section: sec.clone(),
                        },
                    );
                } else {
                    concrete_sections.push((mname, sec.clone()));
                }
            }
        }

        // Pass 2: register imports, types (placeholders), faults, macros.
        for (mname, sec) in &concrete_sections {
            self.register_section_pass1(mname, sec);
        }

        // Pass 3: resolve aliases, typedefs, enums, bitstructs, struct layouts, consts.
        self.resolve_pending_types_and_consts();

        // Pass 4: register globals and function signatures (including methods).
        for (mname, sec) in &concrete_sections {
            self.register_section_pass2(mname, sec);
        }

        // Pass 5: resolve global initializers and check function bodies.
        // Loop because generic instantiations may queue more functions/types.
        let mut body_cursor = 0usize;
        let mut global_cursor = 0usize;
        loop {
            self.resolve_pending_types_and_consts();
            while global_cursor < self.pending_globals.len() {
                let (mname, gid, decl) = self.pending_globals[global_cursor].clone();
                global_cursor += 1;
                self.check_global_init(&mname, gid, &decl);
            }
            if body_cursor >= self.pending_fn_bodies.len() {
                break;
            }
            let (mname, fid, decl) = self.pending_fn_bodies[body_cursor].clone();
            body_cursor += 1;
            self.check_fn_body(&mname, fid, &decl);
        }
    }

    pub(crate) fn register_section_pass1(&mut self, mname: &str, sec: &ModuleSection) {
        self.cur_mod = String::from(mname);
        let scope = self
            .modules
            .entry(String::from(mname))
            .or_insert_with(ModuleScope::new);
        for imp in &sec.imports {
            let p = imp.path.join("::");
            if !scope.imports.contains(&p) {
                scope.imports.push(p);
            }
        }
        let decls = self.flatten_ct_top_decls(&sec.decls);
        for decl in decls {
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
                    self.pending_structs.push((String::from(mname), tid, s));
                }
                TopDecl::Enum(e) => {
                    let placeholder = self.types.add_enum(super::types::EnumLayout {
                        name: format!("{mname}::{}", e.name),
                        backing: TypeId::INT,
                        assoc_fields: Vec::new(),
                        variants: Vec::new(),
                    });
                    self.modules
                        .get_mut(mname)
                        .unwrap()
                        .types
                        .insert(e.name.clone(), placeholder);
                    self.pending_enums
                        .push((String::from(mname), placeholder, e));
                }
                TopDecl::FaultDef(f) => {
                    for (fname, _sp) in f.names {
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
                            .insert(fname, fid);
                    }
                }
                TopDecl::Alias(al) => {
                    self.pending_aliases.push((String::from(mname), al));
                }
                TopDecl::Const(c) => {
                    self.pending_consts.push((String::from(mname), c));
                }
                TopDecl::Macro(m) => {
                    if m.receiver_type.is_none() {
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
                _ => {}
            }
        }
    }

    pub(crate) fn resolve_pending_types_and_consts(&mut self) {
        // Resolve aliases first (may alias primitive or named types).
        let aliases = core::mem::take(&mut self.pending_aliases);
        for (mname, al) in aliases {
            self.cur_mod = mname.clone();
            match al.target {
                super::ast::AliasTarget::Type(ty_expr) => {
                    let tid = self.resolve_type(&ty_expr);
                    self.modules
                        .get_mut(&mname)
                        .unwrap()
                        .types
                        .insert(al.name, tid);
                }
                super::ast::AliasTarget::Path(path) => {
                    self.modules
                        .get_mut(&mname)
                        .unwrap()
                        .fn_aliases
                        .insert(al.name, path);
                }
            }
        }

        // Resolve consts (may be used in array lengths & enum values).
        let consts = core::mem::take(&mut self.pending_consts);
        for (mname, c) in consts {
            self.cur_mod = mname.clone();
            let cty = c.ty.as_ref().map(|t| self.resolve_type(t));
            if let Some(val) = self.eval_const_expr(&c.value) {
                let ty = cty.unwrap_or_else(|| self.const_default_type(&val));
                self.modules
                    .get_mut(&mname)
                    .unwrap()
                    .consts
                    .insert(c.name, (ty, val));
            } else {
                let ty = cty.unwrap_or(TypeId::INT);
                self.modules
                    .get_mut(&mname)
                    .unwrap()
                    .consts
                    .insert(c.name, (ty, ConstVal::Int(0)));
            }
        }

        // Resolve enums.
        let enums = core::mem::take(&mut self.pending_enums);
        for (mname, tid, edecl) in enums {
            self.cur_mod = mname.clone();
            self.finish_enum_layout(&mname, tid, &edecl);
        }

        // Resolve structs/unions.
        let structs = core::mem::take(&mut self.pending_structs);
        for (mname, tid, sdecl) in structs {
            self.cur_mod = mname.clone();
            self.finish_struct_layout(&mname, tid, &sdecl);
        }
    }

    pub(crate) fn register_section_pass2(&mut self, mname: &str, sec: &ModuleSection) {
        self.cur_mod = String::from(mname);
        let decls = self.flatten_ct_top_decls(&sec.decls);
        for decl in decls {
            match decl {
                TopDecl::Typedef(td) => {
                    let inner = self.resolve_type(&td.target);
                    let tid = self.types.add_distinct(
                        format!("{mname}::{}", td.name),
                        inner,
                        td.is_inline,
                    );
                    self.modules
                        .get_mut(mname)
                        .unwrap()
                        .types
                        .insert(td.name, tid);
                }
                TopDecl::Bitstruct(bs) => {
                    let tid = self.build_bitstruct_layout(mname, &bs);
                    self.modules
                        .get_mut(mname)
                        .unwrap()
                        .types
                        .insert(bs.name, tid);
                }
                TopDecl::Interface(iface) => {
                    // Interfaces act as `any` fat pointers at runtime.
                    self.modules
                        .get_mut(mname)
                        .unwrap()
                        .types
                        .insert(iface.name, TypeId::ANY);
                }
                TopDecl::Macro(m) => {
                    if let Some(ref recv_ty) = m.receiver_type {
                        let rtid = self.resolve_type(recv_ty);
                        self.macro_methods
                            .insert((rtid, m.name.clone()), (String::from(mname), m));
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
                        is_extern: gv.is_extern,
                        is_exported,
                    });
                    self.global_inits.push(None);
                    self.modules
                        .get_mut(mname)
                        .unwrap()
                        .globals
                        .insert(gv.name.clone(), gid);
                    self.pending_globals.push((String::from(mname), gid, gv));
                }
                TopDecl::Fn(f) => {
                    self.register_fn_sig(mname, f);
                }
                _ => {}
            }
        }
    }

    fn register_fn_sig(&mut self, mname: &str, f: FnDecl) {
        let ret = self.resolve_type(&f.ret);
        let receiver = f.receiver_type.as_ref().map(|r| self.resolve_type(r));
        let mut params = Vec::new();
        for p in &f.params {
            let pty = if let Some(ref ty_expr) = p.ty {
                let base = self.resolve_type(ty_expr);
                if p.is_vararg_typed {
                    self.types.make_slice(base)
                } else if p.is_ref {
                    self.types.make_ptr(base)
                } else {
                    base
                }
            } else if let Some(recv) = receiver {
                if p.is_ref {
                    self.types.make_ptr(recv)
                } else {
                    recv
                }
            } else {
                TypeId::VOID_PTR
            };
            params.push(FnParamSig {
                name: p.name.clone(),
                ty: pty,
                default: p.default.clone(),
            });
        }

        let is_exported = has_attr(&f.attrs, "export");
        let is_noreturn = has_attr(&f.attrs, "noreturn");
        let init_priority = if has_attr(&f.attrs, "init") {
            Some(attr_int(&f.attrs, "init").unwrap_or(65535) as u32)
        } else {
            None
        };
        let is_finalizer = has_attr(&f.attrs, "finalizer");
        let is_main = receiver.is_none() && f.name == "main" && !f.is_extern;

        let link_name = attr_string(&f.attrs, "cname")
            .or_else(|| attr_string(&f.attrs, "extern"))
            .or_else(|| attr_string(&f.attrs, "export"))
            .unwrap_or_else(|| {
                if f.is_extern || is_exported {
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
            is_extern: f.is_extern || f.body.is_none(),
            name: f.name.clone(),
            link_name: link_name.clone(),
            params: params.clone(),
            is_variadic: f.is_variadic,
            ret,
            is_exported,
            is_noreturn,
            init_priority,
            is_finalizer,
        };
        self.fn_sigs.push(sig);

        if let Some(recv) = receiver {
            self.methods.insert((recv, f.name.clone()), fid);
        } else {
            self.modules
                .get_mut(mname)
                .unwrap()
                .fns
                .insert(f.name.clone(), fid);
        }

        if f.is_extern || f.body.is_none() {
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
            self.pending_fn_bodies.push((String::from(mname), fid, f));
        }
    }

    pub(crate) fn flatten_ct_top_decls(&mut self, decls: &[TopDecl]) -> Vec<TopDecl> {
        let mut out = Vec::new();
        for d in decls {
            if let TopDecl::CtIf(ct) = d {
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
            } else {
                out.push(d.clone());
            }
        }
        out
    }

    /// Instantiate a generic module template `base_mod{args}` on demand.
    pub(crate) fn instantiate_generic_module(
        &mut self,
        base_mod: &str,
        args: &[super::ast::GenericArg],
        span: Span,
    ) -> Option<String> {
        let tmpl = self.generic_templates.get(base_mod)?.clone();
        if args.len() != tmpl.section.generic_params.len() {
            self.err(
                span,
                format!(
                    "generic module `{base_mod}` expects {} argument(s), got {}",
                    tmpl.section.generic_params.len(),
                    args.len()
                ),
            );
            return None;
        }
        let mut key_parts = Vec::new();
        let mut new_type_env = BTreeMap::new();
        let mut new_const_env = BTreeMap::new();
        for (gp, arg) in tmpl.section.generic_params.iter().zip(args.iter()) {
            if gp.is_type {
                let tid = match arg {
                    super::ast::GenericArg::Type(te) => self.resolve_type(te),
                    super::ast::GenericArg::Expr(_) => {
                        self.err(span, format!("expected type argument for `{}`", gp.name));
                        TypeId::INT
                    }
                };
                key_parts.push(format!("T{}", tid.0));
                new_type_env.insert(gp.name.clone(), tid);
            } else {
                let val = match arg {
                    super::ast::GenericArg::Expr(e) => {
                        self.eval_const_expr(e).unwrap_or(ConstVal::Int(0))
                    }
                    super::ast::GenericArg::Type(_) => {
                        self.err(
                            span,
                            format!("expected constant argument for `{}`", gp.name),
                        );
                        ConstVal::Int(0)
                    }
                };
                key_parts.push(format!("C{val:?}"));
                new_const_env.insert(gp.name.clone(), val);
            }
        }
        let inst_key = format!("{base_mod}<{}>", key_parts.join(","));
        if let Some(existing) = self.generic_instances.get(&inst_key) {
            return Some(existing.clone());
        }
        let inst_mod = format!("{base_mod}__{}", key_parts.join("_"));
        self.generic_instances.insert(inst_key, inst_mod.clone());

        let saved_mod = self.cur_mod.clone();
        let inst_scope = self
            .modules
            .entry(inst_mod.clone())
            .or_insert_with(ModuleScope::new);
        for (name, &tid) in &new_type_env {
            inst_scope.types.insert(name.clone(), tid);
        }
        for (name, val) in &new_const_env {
            let cty = match val {
                ConstVal::Bool(_) => TypeId::BOOL,
                ConstVal::Float(_) => TypeId::DOUBLE,
                ConstVal::Uint(_) => TypeId::USZ,
                ConstVal::String(_) => TypeId::STRING,
                _ => TypeId::INT,
            };
            inst_scope.consts.insert(name.clone(), (cty, val.clone()));
        }
        let saved_tenv = core::mem::replace(&mut self.generic_type_env, new_type_env);
        let saved_cenv = core::mem::replace(&mut self.generic_const_env, new_const_env);

        self.register_section_pass1(&inst_mod, &tmpl.section);
        self.resolve_pending_types_and_consts();
        self.register_section_pass2(&inst_mod, &tmpl.section);

        self.generic_type_env = saved_tenv;
        self.generic_const_env = saved_cenv;
        self.cur_mod = saved_mod;
        Some(inst_mod)
    }

    fn finish(self) -> TypedProgram {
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
                init,
            })
            .collect();
        TypedProgram {
            types: self.types,
            faults: self.faults,
            globals,
            extern_fns: self.extern_fns,
            fns: self.typed_fns,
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

pub(crate) fn const_is_truthy(v: &ConstVal) -> bool {
    match v {
        ConstVal::Bool(b) => *b,
        ConstVal::Int(n) => *n != 0,
        ConstVal::Uint(n) => *n != 0,
        ConstVal::Float(f) => *f != 0.0,
        ConstVal::Null => false,
        ConstVal::String(s) => !s.is_empty(),
        ConstVal::Fault(f) => *f != 0,
        ConstVal::Typeid(t) => *t != 0,
    }
}
