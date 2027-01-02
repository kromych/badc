//! Declaration resolution, lexical lookup, exports, and test discovery.

use super::super::ast::*;
use super::super::hir::*;
use super::super::span::Span;
use super::super::types::*;
use super::comptime_val::{ComptimePtr, ComptimeVal, FnTemplateKey, TypedComptime};
use super::eval::{EvalMode, EvalStop};
use super::{CallSite, DeclBinding, InitAddress, Sema, body};
use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

impl Sema {
    pub fn run_container_comptime_blocks(&mut self, cid: ContainerId) {
        if self.containers[cid.0 as usize].comptime_blocks_run {
            return;
        }
        self.containers[cid.0 as usize].comptime_blocks_run = true;
        let file = self.containers[cid.0 as usize].file;
        let members = self.containers[cid.0 as usize].members.clone();
        for m in members {
            if let ContainerMember::ComptimeBlock { body, .. } = m {
                self.branch_scope(|s| {
                    let _ = s.eval_comptime_expr(file, cid, &BTreeMap::new(), body, None);
                });
            }
        }
    }

    pub fn resolve_container_decl(&mut self, cid: ContainerId, name: &str) -> Option<DeclBinding> {
        if let Some(b) = self.containers[cid.0 as usize].resolved.get(name).cloned() {
            return Some(b);
        }
        if let Some(&(decl_id, _)) = self.containers[cid.0 as usize].decls_by_name.get(name) {
            if self
                .failed_decls
                .iter()
                .any(|(c, n)| *c == cid && n == name)
            {
                self.fail_transitively();
                return None;
            }
            if !self.containers[cid.0 as usize]
                .resolving
                .insert(String::from(name))
            {
                // The use may be in another file: the report is at the
                // declaration.
                let file = self.containers[cid.0 as usize].file;
                let decl = self.files[file.0 as usize].ast.decl(decl_id);
                // A container's identity precedes its tag type, which may name
                // a declaration in the container being defined.
                if let DeclKind::Var(v) = &decl.kind
                    && v.is_const
                    && let Some(expr) = v.init
                    && let Some(&ty) = self.container_memo.get(&(file, cid, expr, Vec::new()))
                {
                    return Some(DeclBinding::Comptime(TypedComptime::new(
                        TypeId::TYPE,
                        ComptimeVal::Type(ty),
                    )));
                }
                let span = decl.span;
                self.err(
                    file,
                    span,
                    format!("cyclic dependency while resolving `{name}`"),
                );
                return None;
            }
            let binding = self.branch_scope(|s| {
                let mut stop = None;
                let b = s.analyze_container_decl(cid, decl_id, &mut stop);
                if b.is_none() {
                    let file = s.containers[cid.0 as usize].file;
                    let span = s.files[file.0 as usize].ast.decl(decl_id).span;
                    let msg = format!("unable to evaluate the value of `{name}`");
                    s.err_comptime_failed(file, span, &msg, stop);
                }
                b
            });
            self.containers[cid.0 as usize].resolving.remove(name);
            if !self.initializing.is_empty() {
                self.initializing.remove(&(cid, name.into()));
            }
            match binding {
                Some(ref b) => {
                    let resolved = &mut self.containers[cid.0 as usize].resolved;
                    resolved.insert(String::from(name), b.clone());
                }
                None => {
                    self.failed_decls.push((cid, String::from(name)));
                    self.fail_transitively();
                }
            }
            return binding;
        }
        None
    }

    /// The declaration `name` of `cid` for a use of it as a member, as
    /// `C.name`, `value.name()`, and `.name` are, at `span` of `file`. One
    /// without `pub` is visible in the file of its container alone.
    pub(super) fn resolve_member(
        &mut self,
        cid: ContainerId,
        name: &str,
        (file, span): (FileId, Span),
    ) -> Option<DeclBinding> {
        if self.is_hidden(cid, name, (file, span)) {
            return None;
        }
        self.resolve_container_decl(cid, name)
    }

    /// Whether `cid` has a declaration `name` that `file` does not see,
    /// which is reported at `span`.
    pub(super) fn is_hidden(
        &mut self,
        cid: ContainerId,
        name: &str,
        (file, span): (FileId, Span),
    ) -> bool {
        let container = &self.containers[cid.0 as usize];
        let declared_in = container.file;
        let Some(&(decl, false)) = container.decls_by_name.get(name) else {
            return false;
        };
        if declared_in == file {
            return false;
        }
        let at = self.files[declared_in.0 as usize]
            .ast
            .decl(decl)
            .from_keyword();
        let msg = format!("'{name}' is not marked 'pub'");
        self.err_with_note_in(file, span, &msg, declared_in, (at, "declared here"));
        true
    }

    pub fn container_has_decl(&mut self, cid: ContainerId, name: &str) -> bool {
        self.has_decl_in(cid, name, false)
    }

    /// Whether `name` is a public declaration of `cid`, as `@hasDecl` sees it.
    pub fn container_has_pub_decl(&mut self, cid: ContainerId, name: &str) -> bool {
        self.has_decl_in(cid, name, true)
    }

    fn has_decl_in(&mut self, cid: ContainerId, name: &str, public_only: bool) -> bool {
        match self.containers[cid.0 as usize].decls_by_name.get(name) {
            Some(&(_, is_pub)) => is_pub || !public_only,
            None => false,
        }
    }

    /// `name` at `span` names nothing in scope. AstGen reports such a name
    /// unless an earlier error ended its walk of the declaration, and Zig
    /// analyzes no file with AstGen errors: the unit fails with no report.
    pub fn unresolved_name(&mut self, file: FileId, span: Span, name: &str) {
        if self.files[file.0 as usize].ast.astgen_errors.is_empty() {
            let msg = int_type_name_error(name)
                .unwrap_or_else(|| format!("undeclared identifier `{name}`"));
            self.err(file, span, msg);
        } else {
            self.fail_transitively();
        }
    }

    /// Whether `name` is declared in `cid` or a container enclosing it: a
    /// lookup that fails then failed in its declaration, which reported it.
    pub fn declared_lexically(&mut self, cid: ContainerId, name: &str) -> bool {
        let mut cur = Some(cid);
        while let Some(c) = cur {
            if self.container_has_decl(c, name) {
                return true;
            }
            cur = self.containers[c.0 as usize].parent;
        }
        false
    }

    /// Look up a lexical identifier walking captured bindings -> enclosing containers -> primitives.
    /// The container whose declaration binds `name` as seen from `cid`;
    /// None when a captured comptime value or a built-in binds it.
    pub fn declaring_container(&mut self, cid: ContainerId, name: &str) -> Option<ContainerId> {
        let mut cur = Some(cid);
        while let Some(c) = cur {
            if self.container_has_decl(c, name) {
                return Some(c);
            }
            if self.containers[c.0 as usize].captured.contains_key(name) {
                return None;
            }
            cur = self.containers[c.0 as usize].parent;
        }
        None
    }

    pub fn lookup_lexical(&mut self, cid: ContainerId, name: &str) -> Option<DeclBinding> {
        // Walk container chain: check decls in `cur`, then captured comptime env of `cur`, then parent container.
        let mut cur = Some(cid);
        while let Some(c) = cur {
            if let Some(b) = self.resolve_container_decl(c, name) {
                return Some(b);
            }
            if let Some(cv) = self.containers[c.0 as usize].captured.get(name).cloned() {
                return Some(DeclBinding::Comptime(cv));
            }
            cur = self.containers[c.0 as usize].parent;
        }
        None
    }

    /// The primitive a bare identifier `e` names: `true`, `false`, `null`,
    /// `undefined` or a primitive type, which no declaration shadows, as
    /// AstGen's `identifier`. A name spelled `@"..."` names a declaration.
    pub fn bare_primitive(&mut self, file: FileId, e: ExprId, name: &str) -> Option<DeclBinding> {
        if self.files[file.0 as usize].ast.quoted_idents.contains(&e) {
            return None;
        }
        self.lookup_primitive(name)
    }

    /// Whether `e` is the identifier `name` spelled bare, not `@"..."`.
    pub fn is_bare_ident(&self, file: FileId, e: ExprId, name: &str) -> bool {
        let ast = &self.files[file.0 as usize].ast;
        matches!(&ast.expr(e).kind, ExprKind::Ident(n) if n == name)
            && !ast.quoted_idents.contains(&e)
    }

    /// The universe-scope identifiers: the primitive values and types.
    fn lookup_primitive(&mut self, name: &str) -> Option<DeclBinding> {
        match name {
            "true" => {
                return Some(DeclBinding::Comptime(TypedComptime::new(
                    TypeId::BOOL,
                    ComptimeVal::Bool(true),
                )));
            }
            "false" => {
                return Some(DeclBinding::Comptime(TypedComptime::new(
                    TypeId::BOOL,
                    ComptimeVal::Bool(false),
                )));
            }
            "null" => {
                return Some(DeclBinding::Comptime(TypedComptime::new(
                    TypeId::NULL,
                    ComptimeVal::Null,
                )));
            }
            "undefined" => {
                return Some(DeclBinding::Comptime(TypedComptime::new(
                    TypeId::UNDEFINED,
                    ComptimeVal::Undef,
                )));
            }
            _ => {}
        }
        if let Some(prim) = self.types.parse_primitive_name(name) {
            return Some(DeclBinding::Comptime(TypedComptime::new(
                TypeId::TYPE,
                ComptimeVal::Type(prim),
            )));
        }
        None
    }

    fn eval_initializer(
        &mut self,
        file: FileId,
        cid: ContainerId,
        init: ExprId,
        ty: Option<TypeId>,
        stop: &mut EvalStop,
    ) -> Option<TypedComptime> {
        match self.eval_comptime_with_slots(
            file,
            cid,
            BTreeMap::new(),
            init,
            (ty, None),
            EvalMode::COMPTIME,
        ) {
            Ok((cv, _)) => Some(cv),
            Err(at) => {
                *stop = at;
                None
            }
        }
    }

    fn analyze_container_decl(
        &mut self,
        cid: ContainerId,
        decl_id: DeclId,
        stop: &mut EvalStop,
    ) -> Option<DeclBinding> {
        let file = self.containers[cid.0 as usize].file;
        let decl = self.files[file.0 as usize].ast.decl(decl_id).clone();
        match decl.kind {
            DeclKind::Fn(fdecl) => {
                if fdecl.proto.linkage != LinkageKind::Extern && fdecl.body.is_none() {
                    self.err(file, fdecl.span, "non-extern function has no body");
                    return None;
                }
                if fdecl.proto.linkage == LinkageKind::Extern && fdecl.body.is_none() {
                    let fname = fdecl.proto.name.clone().unwrap_or_default();
                    let fn_ty = self.resolve_fn_proto_type(
                        file,
                        cid,
                        &BTreeMap::new(),
                        &fdecl.proto,
                        None,
                    )?;
                    self.check_extern_fn_type(file, &fdecl.proto, fn_ty);
                    let (params, ret, is_varargs, callconv) = match self.types.get(fn_ty).clone() {
                        TypeKind::Fn(fi) => (fi.params, fi.ret, fi.is_varargs, fi.callconv),
                        _ => return None,
                    };
                    let id = if let Some(&existing) = self.extern_fn_by_link.get(&fname) {
                        existing
                    } else {
                        let align = fdecl
                            .proto
                            .align
                            .and_then(|e| self.resolve_align(file, cid, &BTreeMap::new(), e));
                        let id = ExternFnId(self.hir_extern_fns.len() as u32);
                        self.hir_extern_fns.push(HirExternFn {
                            id,
                            name: fname.clone(),
                            link_name: fname.clone(),
                            extern_lib: fdecl.proto.extern_lib.clone(),
                            align,
                            sym: Default::default(),
                            params,
                            ret,
                            is_varargs,
                            callconv,
                        });
                        self.extern_fn_by_link.insert(fname, id);
                        self.extern_fn_decls.insert(id, (file, fdecl.proto.span));
                        id
                    };
                    Some(DeclBinding::ExternFn { id, ty: fn_ty })
                } else {
                    Some(DeclBinding::FnTemplate(FnTemplateKey {
                        file,
                        container: cid,
                        decl: decl_id,
                        signature: None,
                    }))
                }
            }
            DeclKind::Var(vdecl) => {
                let explicit_ty = vdecl
                    .ty
                    .and_then(|e| self.eval_type_expr(file, cid, &BTreeMap::new(), e));
                let align = vdecl
                    .align
                    .and_then(|e| self.resolve_align(file, cid, &BTreeMap::new(), e));

                if vdecl.linkage == LinkageKind::Extern {
                    if let Some(init) = vdecl.init {
                        let at = self.files[file.0 as usize].ast.expr(init).span;
                        self.err(file, at, "extern variables have no initializers");
                        return None;
                    }
                    let Some(ty) = explicit_ty else {
                        if vdecl.ty.is_none() {
                            self.err(file, vdecl.span, "unable to infer variable type");
                        }
                        return None;
                    };
                    if !self.check_symbol_type(file, vdecl.span, ty, vdecl.linkage) {
                        return None;
                    }
                    let id = self.new_variable(file, &vdecl, ty, align);
                    return Some(DeclBinding::Global {
                        id,
                        ty,
                        is_const: vdecl.is_const,
                    });
                }

                let constant =
                    vdecl.is_const && vdecl.linkage != LinkageKind::Export && !vdecl.is_threadlocal;
                let key = (cid, vdecl.name.clone());
                if let Some(ty) = explicit_ty {
                    let place = if constant {
                        InitAddress::Constant { ty, align }
                    } else {
                        InitAddress::Variable {
                            ty,
                            align,
                            id: None,
                        }
                    };
                    self.initializing.insert(key.clone(), place);
                }
                if constant {
                    // Container-level `const`: evaluate at comptime
                    if let Some(init_expr) = vdecl.init {
                        let env = BTreeMap::new();
                        let name = |s: &Self| {
                            let parent = s.types.type_name(s.containers[cid.0 as usize].ty);
                            format!("{parent}.{}", vdecl.name)
                        };
                        let cv = if self.is_container_expr(file, init_expr) {
                            self.named_container(file, cid, &env, init_expr, name(self))
                        } else {
                            self.name_reified(file, init_expr, name);
                            self.eval_initializer(file, cid, init_expr, explicit_ty, stop)?
                        };
                        let at = self.files[file.0 as usize].ast.expr(init_expr).span;
                        if self.init_holds_runtime(file, at, Some(&cv)) {
                            return None;
                        }
                        let final_ty = explicit_ty.unwrap_or(cv.ty);
                        let coerced = self.coerce_comptime(file, vdecl.span, cv, final_ty);
                        if let Some(&slot) = self.decl_const_slots.get(&key) {
                            self.heap.finish_const(slot, coerced.val.clone());
                            if let Some(id) = self.heap.const_global(slot) {
                                self.set_const_init(id, &coerced.val, file, vdecl.span);
                            }
                        }
                        // A container-level function alias names the original
                        // declaration after checking the initializer.
                        if let ComptimeVal::FnTemplate(mut key) = coerced.val {
                            key.signature = None;
                            return Some(DeclBinding::FnTemplate(key));
                        }
                        // The stated alignment is that of the declaration's
                        // object, which its address points to.
                        if let Some(a) = align
                            && let Some(slot) = self.decl_const_slot(cid, &vdecl.name, &coerced)
                        {
                            self.heap.set_align(slot, a);
                        }
                        return Some(DeclBinding::Comptime(coerced));
                    }
                }

                // Runtime global (`var`, `threadlocal var`, or `export const`).
                let Some(init_expr) = vdecl.init else {
                    self.err(file, vdecl.span, "variables must be initialized");
                    return None;
                };
                let (ty, init) = {
                    let cp = self.checkpoint();
                    let cv = self.eval_initializer(file, cid, init_expr, explicit_ty, stop);
                    let at = self.files[file.0 as usize].ast.expr(init_expr).span;
                    if self.init_holds_runtime(file, at, cv.as_ref()) {
                        return None;
                    }
                    if cv.is_none() && !self.reported_since(cp) {
                        self.err_comptime_failed(
                            file,
                            at,
                            "unable to evaluate comptime expression",
                            *stop,
                        );
                    }
                    let cv = cv?;
                    let ty = explicit_ty.unwrap_or(cv.ty);
                    if vdecl.is_const
                        && vdecl.linkage == LinkageKind::Export
                        && !vdecl.is_threadlocal
                        && matches!(self.types.get(ty), TypeKind::Fn(_))
                    {
                        if !self.check_symbol_type(file, vdecl.span, ty, vdecl.linkage) {
                            return None;
                        }
                        let value = self.coerce_comptime(file, vdecl.span, cv, ty);
                        let target = self.export_definition(file, vdecl.span, &value.val)?;
                        let section = vdecl.linksection.and_then(|e| {
                            self.link_section((file, cid), &BTreeMap::new(), e, true)
                        });
                        self.register_export(
                            file,
                            vdecl.span,
                            target,
                            vdecl.name,
                            HirSymbolOptions {
                                section,
                                ..Default::default()
                            },
                        );
                        return Some(DeclBinding::Comptime(value));
                    }
                    if self.comptime_only(ty) {
                        if vdecl.is_const {
                            let name = self.types.type_name(ty);
                            self.err(file, vdecl.span, format!("unable to export type `{name}`"));
                        } else {
                            self.report_comptime_only_var(file, ty, at);
                        }
                        return None;
                    }
                    if !self.check_symbol_type(file, vdecl.span, ty, vdecl.linkage) {
                        return None;
                    }
                    let coerced = self.coerce_comptime(file, vdecl.span, cv, ty);
                    if matches!(coerced.val, ComptimeVal::Undef) {
                        self.ensure_type_laid_out(ty);
                        (ty, HirGlobalInit::Zero)
                    } else {
                        let (bytes, relocs) =
                            self.serialize_value(ty, &coerced.val, file, vdecl.span);
                        (ty, HirGlobalInit::Bytes { bytes, relocs })
                    }
                };
                let section = (vdecl.linksection)
                    .and_then(|e| self.link_section((file, cid), &BTreeMap::new(), e, false));
                let id = match self.initializing.get(&key) {
                    Some(InitAddress::Variable { id: Some(id), .. }) => *id,
                    _ => self.new_variable(file, &vdecl, ty, align),
                };
                let global = &mut self.hir_globals[id.0 as usize];
                global.init = init;
                global.sym.section = section;
                Some(DeclBinding::Global {
                    id,
                    ty,
                    is_const: vdecl.is_const,
                })
            }
        }
    }

    fn new_variable(
        &mut self,
        file: FileId,
        vdecl: &VarDecl,
        ty: TypeId,
        align: Option<u64>,
    ) -> GlobalId {
        let id = GlobalId(self.hir_globals.len() as u32);
        let is_extern = vdecl.linkage == LinkageKind::Extern;
        let is_exported = vdecl.linkage == LinkageKind::Export;
        let link_name = if is_extern || is_exported {
            vdecl.name.clone()
        } else {
            format!("__zig_g{}_{}", id.0, vdecl.name)
        };
        self.hir_globals.push(HirGlobal {
            id,
            name: vdecl.name.clone(),
            link_name,
            ty,
            is_const: vdecl.is_const,
            is_threadlocal: vdecl.is_threadlocal,
            is_extern,
            extern_lib: vdecl.extern_lib.clone(),
            is_exported,
            sym: Default::default(),
            is_anon: false,
            align,
            init: HirGlobalInit::Zero,
            file,
            span: vdecl.span,
        });
        id
    }

    pub(super) fn global_place(&mut self, cid: ContainerId, name: &str) -> Option<DeclBinding> {
        if self.containers[cid.0 as usize].resolving.contains(name) {
            let key = (cid, name.into());
            if let Some(InitAddress::Variable { ty, align, id }) =
                self.initializing.get(&key).copied()
            {
                let id = match id {
                    Some(id) => id,
                    None => {
                        let container = &self.containers[cid.0 as usize];
                        let file = container.file;
                        let (decl, _) = *container.decls_by_name.get(name)?;
                        let DeclKind::Var(v) =
                            self.files[file.0 as usize].ast.decl(decl).kind.clone()
                        else {
                            return None;
                        };
                        let id = self.new_variable(file, &v, ty, align);
                        self.initializing.insert(
                            key,
                            InitAddress::Variable {
                                ty,
                                align,
                                id: Some(id),
                            },
                        );
                        id
                    }
                };
                let is_const = self.hir_globals[id.0 as usize].is_const;
                return Some(DeclBinding::Global { id, ty, is_const });
            }
        }
        self.resolve_container_decl(cid, name)
    }

    pub(super) fn analyze_container_exports(&mut self, cid: ContainerId) {
        let file = self.containers[cid.0 as usize].file;
        let members = self.containers[cid.0 as usize].members.clone();
        for m in members {
            if let ContainerMember::Decl(did) = m {
                let decl = self.files[file.0 as usize].ast.decl(did).clone();
                match decl.kind {
                    DeclKind::Fn(f) if f.proto.linkage == LinkageKind::Export => {
                        let key = FnTemplateKey {
                            file,
                            container: cid,
                            decl: did,
                            signature: None,
                        };
                        let _ = self.instantiate_fn(&key, &[], CallSite::root(file, f.span));
                    }
                    DeclKind::Var(v) if v.linkage == LinkageKind::Export => {
                        let _ = self.resolve_container_decl(cid, &v.name);
                    }
                    _ => {}
                }
            }
        }
    }

    /// The files of the module rooted at `root`.
    pub(super) fn main_module_files(&self, root: FileId) -> BTreeSet<FileId> {
        (0..self.files.len() as u32)
            .map(FileId)
            .filter(|&f| self.module_root_of(f) == root)
            .collect()
    }

    /// The root file of `file`'s module.
    pub(crate) fn module_root_of(&self, file: FileId) -> FileId {
        self.config.file_modules.get(&file).copied().unwrap_or(file)
    }

    /// Each test of `cid` joins the suite under its fully qualified name, as
    /// Zig names it: `<namespace>.test.<name>`, `<namespace>.decltest.<name>`
    /// or `<namespace>.test_<i>` for the i-th unnamed one, which a filter
    /// does not select.
    pub(super) fn analyze_container_tests(&mut self, cid: ContainerId) {
        let file = self.containers[cid.0 as usize].file;
        let ns = self.types.type_name(self.containers[cid.0 as usize].ty);
        let members = self.containers[cid.0 as usize].members.clone();
        let mut unnamed = 0;
        for m in &members {
            if let ContainerMember::Test(td) = m {
                let fqn = match &td.name {
                    Some(n) if td.is_decltest => format!("{ns}.decltest.{n}"),
                    Some(n) => format!("{ns}.test.{n}"),
                    None => {
                        unnamed += 1;
                        format!("{ns}.test_{}", unnamed - 1)
                    }
                };
                if let Some(ref flt) = self.config.test_filter
                    && td.name.is_some()
                    && !fqn.contains(flt.as_str())
                {
                    continue;
                }
                let tname = td
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("test_{}", unnamed - 1));
                self.branch_scope(|s| s.analyze_test_decl(file, cid, tname, fqn, td.body, td.span));
            }
        }
    }

    /// With a test runner as `root`, `builtin.test_functions` lists the
    /// suite, as Zig's compiler sets it once every test is analyzed.
    pub(super) fn fill_test_functions(&mut self) {
        if self.config.main_module.is_none() {
            return;
        }
        let Some(&builtin) = self.config.named_modules.get("builtin") else {
            return;
        };
        let Some(gi) =
            (self.hir_globals.iter()).position(|g| g.file == builtin && g.name == "test_functions")
        else {
            return;
        };
        let (file, span, slice_ty) = {
            let g = &self.hir_globals[gi];
            (g.file, g.span, g.ty)
        };
        let test_fn_ty = match self.types.get(slice_ty) {
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => p.child,
            _ => return,
        };
        let TypeKind::Struct(info) = self.types.get(test_fn_ty).clone() else {
            return;
        };
        let mut vals = Vec::new();
        for t in self.hir_tests.clone() {
            let mut fields = Vec::new();
            for f in &info.fields {
                let v = match f.name.as_str() {
                    "name" => {
                        let lit = self.string_literal(t.fqn.clone().into_bytes());
                        self.coerce_comptime(file, span, lit, f.ty).val
                    }
                    "func" => ComptimeVal::Ptr(ComptimePtr::Fn(t.fn_id)),
                    _ => ComptimeVal::Undef,
                };
                fields.push(v);
            }
            vals.push(ComptimeVal::Struct(fields.into()));
        }
        let arr_ty = self.types.intern_array(vals.len() as u64, test_fn_ty, None);
        let val = ComptimeVal::Slice {
            len: vals.len(),
            ptr: ComptimePtr::Const {
                val: Box::new(ComptimeVal::Array(vals.into())),
                ty: arr_ty,
            },
        };
        let (bytes, relocs) = self.serialize_value(slice_ty, &val, file, span);
        self.hir_globals[gi].init = HirGlobalInit::Bytes { bytes, relocs };
    }

    fn analyze_test_decl(
        &mut self,
        file: FileId,
        cid: ContainerId,
        name: String,
        fqn: String,
        body_expr: ExprId,
        span: Span,
    ) {
        let fn_id = FnId(self.hir_fns.len() as u32);
        let ret_ty = self
            .types
            .intern_error_union(TypeId::ANYERROR, TypeId::VOID);
        let link_name = format!("__zig_test_{}", fn_id.0);
        self.hir_fns.push(HirFn {
            id: fn_id,
            name: name.clone(),
            link_name,
            is_exported: false,
            sym: Default::default(),
            align: None,
            is_noinline: false,
            is_varargs: false,
            callconv: CallConvKind::Auto,
            stack_align: None,
            params: Vec::new(),
            ret: ret_ty,
            locals: Vec::new(),
            body: HirBlock {
                label: None,
                stmts: Vec::new(),
                result: None,
                ty: TypeId::VOID,
                span,
            },
            file,
            span,
        });
        let hir_fn = body::analyze_body_expr(
            self,
            fn_id,
            file,
            cid,
            &[],
            &BTreeMap::new(),
            ret_ty,
            body_expr,
            span,
        );
        self.hir_fns[fn_id.0 as usize] = hir_fn;
        self.hir_tests.push(HirTest { name, fqn, fn_id });
    }

    pub(super) fn field_uses_open_decl(&self, cid: ContainerId) -> bool {
        let owner = &self.containers[cid.0 as usize];
        if owner.fields_resolved || owner.resolving.is_empty() {
            return false;
        }
        let ast = &self.files[owner.file.0 as usize].ast;
        let names: Vec<_> = owner.resolving.iter().map(String::as_str).collect();
        owner.members.iter().any(|m| match m {
            ContainerMember::Field(f) => f.ty.is_some_and(|e| ast.mentions(e, &names)),
            _ => false,
        })
    }
}
