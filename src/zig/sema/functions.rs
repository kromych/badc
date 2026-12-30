//! Function signatures, calling conventions, instantiation, and body analysis.

use super::super::ast::*;
use super::super::hir::*;
use super::super::span::Span;
use super::super::types::*;
use super::comptime_val::{ComptimeKey, ComptimePtr, ComptimeVal, FnTemplateKey, TypedComptime};
use super::eval::{EvalEnv, const_env};
use super::{
    Arity, COMPTIME_DEPTH, CallSite, DEFAULT_EVAL_QUOTA, DeclBinding, InstanceParams,
    PendingFnBody, Sema, body,
};
use crate::badc_codegen::target::Target;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

impl Sema {
    /// The type of a function with prototype `proto`. A parameter declared
    /// `anytype` or whose type names an earlier parameter, and a return type
    /// that names a parameter, are [`TypeId::GENERIC`], as Zig decides them
    /// from the declaration alone. `!T` takes the inferred error set of the
    /// function `key`, unless it is generic.
    pub(crate) fn resolve_fn_proto_type(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        proto: &FnProto,
        key: Option<&FnTemplateKey>,
    ) -> Option<TypeId> {
        let names: Vec<String> = (proto.params.iter())
            .map(|p| p.name.clone().unwrap_or_default())
            .collect();
        let mut params = Vec::new();
        let mut comptime_params = 0u32;
        let mut noalias_params = 0u32;
        for (i, p) in proto.params.iter().enumerate() {
            let prior: Vec<&str> = names[..i].iter().map(String::as_str).collect();
            let pt = match p.ty {
                ParamType::Expr(e) if self.files[file.0 as usize].ast.mentions(e, &prior) => {
                    TypeId::GENERIC
                }
                ParamType::Expr(e) => self.eval_type_expr(file, cid, env, e)?,
                ParamType::Anytype => TypeId::GENERIC,
            };
            if i < 32 && p.is_comptime {
                comptime_params |= 1 << i;
            }
            if i < 32 && p.is_noalias {
                noalias_params |= 1 << i;
            }
            params.push(pt);
        }
        let all: Vec<&str> = names.iter().map(String::as_str).collect();
        // A function pointer field can take its own container by value
        // without requiring its layout to be resolved here.
        let generic = comptime_params != 0
            || params.iter().any(|&t| {
                let owner = key.is_none()
                    && self.types.container_id_of(t) == Some(cid)
                    && self.field_uses_open_decl(cid);
                !owner && self.comptime_only(t)
            });
        let inferred = match key {
            Some(k) if !generic && self.infers_error_set(file, proto.ret_ty) => {
                let args: Vec<_> = params.iter().map(|&t| (t, None)).collect();
                let memo = (k.clone(), params.iter().map(|&t| (t, None)).collect());
                Some(self.inferred_error_set(&memo, &args))
            }
            _ => None,
        };
        let ret = if self.files[file.0 as usize].ast.mentions(proto.ret_ty, &all)
            || generic && inferred.is_none() && self.infers_error_set(file, proto.ret_ty)
        {
            TypeId::GENERIC
        } else {
            self.eval_return_type(file, cid, env, proto.ret_ty, inferred)?
        };
        let (cc, stack_align) = if let Some(key) = key {
            self.declared_callconv(key)?
        } else if proto.is_inline {
            (CallConvKind::Inline, None)
        } else {
            self.eval_callconv(file, cid, env, proto.callconv, proto.linkage)?
        };
        Some(self.types.intern_fn(FnTypeInfo {
            params,
            ret,
            is_varargs: proto.is_varargs,
            callconv: cc,
            stack_align,
            comptime_params,
            noalias_params,
        }))
    }

    /// The type of `&f`: `*const fn ...`, aligned as `f` declares.
    pub fn fn_ptr_type(&mut self, fid: FnId) -> TypeId {
        let child = self.instance_fn_type(fid);
        self.types.place_ptr(
            child,
            PlaceAttrs {
                is_const: true,
                align: self.hir_fns[fid.0 as usize].align,
                ..Default::default()
            },
        )
    }

    pub(super) fn extern_fn_ptr_type(&mut self, id: ExternFnId, child: TypeId) -> TypeId {
        self.types.place_ptr(
            child,
            PlaceAttrs {
                is_const: true,
                align: self.hir_extern_fns[id.0 as usize].align,
                ..Default::default()
            },
        )
    }

    /// The function type of instance `fid`.
    pub fn instance_fn_type(&mut self, fid: FnId) -> TypeId {
        // The run-time parameters are those of the template with no bound value.
        let noalias_params = self.fn_origins.get(&fid).map_or(0, |(key, bound)| {
            let DeclKind::Fn(d) = &self.files[key.file.0 as usize].ast.decl(key.decl).kind else {
                return 0;
            };
            (d.proto.params.iter().zip(bound))
                .filter(|(_, b)| b.is_none())
                .enumerate()
                .filter(|(i, (p, _))| *i < 32 && p.is_noalias)
                .fold(0, |m, (i, _)| m | 1 << i)
        });
        let f = &self.hir_fns[fid.0 as usize];
        let info = FnTypeInfo {
            params: f.params.iter().map(|&(_, t)| t).collect(),
            ret: f.ret,
            is_varargs: false,
            callconv: f.callconv,
            stack_align: f.stack_align,
            comptime_params: 0,
            noalias_params,
        };
        self.types.intern_fn(info)
    }

    /// A named function's convention is resolved where it is declared.
    /// Its parameter bindings are not in scope in the convention expression.
    pub(super) fn declared_callconv(
        &mut self,
        key: &FnTemplateKey,
    ) -> Option<(CallConvKind, Option<u64>)> {
        if let Some(&cc) = self.conventions.get(key) {
            return Some(cc);
        }
        let DeclKind::Fn(fdecl) = &self.files[key.file.0 as usize].ast.decl(key.decl).kind else {
            return None;
        };
        if fdecl.proto.is_inline {
            return Some((CallConvKind::Inline, None));
        }
        let (expr, linkage) = (fdecl.proto.callconv, fdecl.proto.linkage);
        let Some(expr) = expr else {
            return Some((Self::default_callconv(linkage), None));
        };
        let env = const_env(&self.containers[key.container.0 as usize].captured.clone());
        let cc = self.eval_callconv(key.file, key.container, &env, Some(expr), linkage)?;
        self.conventions.insert(key.clone(), cc);
        Some(cc)
    }

    pub(crate) fn is_inline_fn(&mut self, key: &FnTemplateKey) -> bool {
        matches!(self.declared_callconv(key), Some((CallConvKind::Inline, _)))
    }

    fn default_callconv(linkage: LinkageKind) -> CallConvKind {
        match linkage {
            LinkageKind::Extern | LinkageKind::Export => CallConvKind::C,
            _ => CallConvKind::Auto,
        }
    }

    pub(crate) fn eval_callconv(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        cc_expr: Option<ExprId>,
        linkage: LinkageKind,
    ) -> Option<(CallConvKind, Option<u64>)> {
        let Some(e) = cc_expr else {
            return Some((Self::default_callconv(linkage), None));
        };
        // The operand is comptime, and its result type is
        // `std.builtin.CallingConvention`, where a decl literal such as
        // `.withStackAlign(.c, 16)` resolves.
        let cc_ty = self.std_builtin_type("CallingConvention");
        let span = self.files[file.0 as usize].ast.expr(e).span;
        let cv = self.eval_comptime_expr(file, cid, env, e, cc_ty)?;
        self.resolve_callconv(file, span, &cv)
    }

    /// The convention a `std.lang.CallingConvention` value selects, with
    /// its `incoming_stack_alignment`. As Zig's `funcCommon` and
    /// `callconvSupported`, a value not known at comptime, an alignment
    /// not a power of two, and a convention of another architecture or
    /// one the code generator does not lower are errors.
    pub(crate) fn resolve_callconv(
        &mut self,
        file: FileId,
        span: Span,
        cv: &TypedComptime,
    ) -> Option<(CallConvKind, Option<u64>)> {
        let Some(name) = self.tag_name(cv) else {
            if matches!(cv.val, ComptimeVal::RuntimeValue) {
                let note = vec![(
                    span,
                    String::from("calling convention must be comptime-known"),
                )];
                self.err_with_notes(file, span, "unable to resolve comptime value", note);
            }
            return None;
        };
        let align = match &cv.val {
            ComptimeVal::Union { payload, .. } => {
                let payload_ty = self.ti_field_ty(cv.ty, &name);
                payload_ty.and_then(|t| self.named_field(t, payload, "incoming_stack_alignment"))
            }
            _ => None,
        };
        let align = align.and_then(|a| match a {
            ComptimeVal::Optional(Some(v)) => v.as_int(),
            _ => None,
        });
        if let Some(a) = align.filter(|&a| a <= 0 || (a as u128).count_ones() != 1) {
            let msg =
                format!("calling convention incoming stack alignment '{a}' is not a power of two");
            self.err(file, span, msg);
            return None;
        }
        let target = self.config.target;
        if let Some(kind) = CallConvKind::from_zig_name(target, &name) {
            return Some((kind, align.map(|a| a as u64)));
        }
        let arch = match target {
            Target::Wasm32 | Target::Wasm32Wasi => "wasm32",
            Target::Wasm64 | Target::Wasm64Wasi => "wasm64",
            _ if target.is_aarch64() => "aarch64",
            _ => "x86_64",
        };
        let msg = match self.callconv_archs(file, span, cv, &name) {
            Some(archs) if !archs.iter().any(|a| a == arch) => {
                let list: Vec<String> = archs.iter().map(|a| format!("`{a}`")).collect();
                format!(
                    "calling convention `{name}` only available on architectures {}",
                    list.join(", ")
                )
            }
            _ => format!("calling convention `{name}` not supported by compiler backend `other`"),
        };
        self.err(file, span, msg);
        None
    }

    /// The architectures Zig allows the convention `name` on, as
    /// `std.Target.Cpu.Arch.fromCallingConvention` lists them: by the
    /// graph's `std` when it declares that function, and for the x86-64 and
    /// AArch64 conventions otherwise.
    fn callconv_archs(
        &mut self,
        file: FileId,
        span: Span,
        cv: &TypedComptime,
        name: &str,
    ) -> Option<Vec<String>> {
        if let Some(archs) = self.std_callconv_archs(file, span, cv) {
            return Some(archs);
        }
        let archs: &[&str] = match name {
            "auto" | "async" | "naked" | "inline" => return None,
            _ if name.starts_with("x86_64_") => &["x86_64"],
            _ if name.starts_with("aarch64_") => &["aarch64", "aarch64_be"],
            _ if name.starts_with("wasm_") => &["wasm32", "wasm64"],
            _ => return None,
        };
        Some(archs.iter().map(|a| String::from(*a)).collect())
    }

    fn std_callconv_archs(
        &mut self,
        file: FileId,
        span: Span,
        cv: &TypedComptime,
    ) -> Option<Vec<String>> {
        let ComptimeVal::Union { field_idx, .. } = cv.val else {
            return None;
        };
        let TypeKind::Union(u) = self.types.get(cv.ty) else {
            return None;
        };
        let tag = TypedComptime::new(u.tag_ty?, u.fields.get(field_idx)?.tag().clone());
        let std_file = *self.config.named_modules.get("std")?;
        let mut cid = self.ensure_file_container(std_file);
        for name in ["Target", "Cpu", "Arch"] {
            let DeclBinding::Comptime(v) = self.resolve_container_decl(cid, name)? else {
                return None;
            };
            cid = self.types.container_id_of(v.val.as_type()?)?;
        }
        let DeclBinding::FnTemplate(key) =
            self.resolve_container_decl(cid, "fromCallingConvention")?
        else {
            return None;
        };
        let archs = self.call_comptime_fn(&key, &[tag], CallSite::at(file, span))?;
        let arch_ty = self.list_elem_ty(archs.ty)?;
        let elems = self.seq_elems(&archs)?;
        (elems.into_iter())
            .map(|e| self.tag_name(&TypedComptime::new(arch_ty, e)))
            .collect()
    }

    /// The return type `ret_expr` names; `!T` takes the error set `inferred`.
    pub(crate) fn eval_return_type(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        ret_expr: ExprId,
        inferred: Option<TypeId>,
    ) -> Option<TypeId> {
        if let ExprKind::InferredErrorUnion(inner) =
            self.files[file.0 as usize].ast.expr(ret_expr).kind
        {
            let payload = self.eval_type_expr(file, cid, env, inner)?;
            let err = inferred.unwrap_or(TypeId::ANYERROR);
            return self.error_union_type(file, err, (inner, payload));
        }
        self.eval_type_expr(file, cid, env, ret_expr)
    }

    pub(crate) fn infers_error_set(&self, file: FileId, ret_expr: ExprId) -> bool {
        let kind = &self.files[file.0 as usize].ast.expr(ret_expr).kind;
        matches!(kind, ExprKind::InferredErrorUnion(_))
    }

    /// Instantiate (or reuse memoized) concrete runtime `FnId` for a function template.
    /// `arg_specs` carries `(arg_type, Option<comptime_val>)` for each call argument.
    pub fn instantiate_fn(
        &mut self,
        key: &FnTemplateKey,
        arg_specs: &[(TypeId, Option<TypedComptime>)],
        site: CallSite,
    ) -> Option<FnId> {
        // Zig abandons an analysis at its first error, so a failed unit
        // instantiates no function.
        if self.unit_failed == Some(true) {
            return None;
        }
        self.nested(site, |s| s.instantiate_fn_at(key, arg_specs, site))
    }

    /// The runtime function a template names when it takes no compile-time
    /// parameters and returns a run-time type, as Zig's `fnHasRuntimeBits`
    /// has it; a generic one names no runtime function.
    pub fn instantiate_concrete(&mut self, key: &FnTemplateKey, site: CallSite) -> Option<FnId> {
        let DeclKind::Fn(fdecl) = &self.files[key.file.0 as usize].ast.decl(key.decl).kind else {
            return None;
        };
        let names: Vec<_> = fdecl
            .proto
            .params
            .iter()
            .filter_map(|p| p.name.as_deref())
            .collect();
        if self.files[key.file.0 as usize]
            .ast
            .mentions(fdecl.proto.ret_ty, &names)
        {
            return None;
        }
        let params: Vec<_> = fdecl
            .proto
            .params
            .iter()
            .map(|p| (p.is_comptime, p.ty.clone()))
            .collect();
        let ret_ty = fdecl.proto.ret_ty;
        let env = BTreeMap::new();
        for (is_comptime, ty) in params {
            let ParamType::Expr(te) = ty else {
                return None;
            };
            let cp = self.checkpoint();
            let pty = self.eval_type_expr(key.file, key.container, &const_env(&env), te);
            self.rollback(cp);
            if is_comptime || pty.is_none_or(|t| self.comptime_only(t)) {
                return None;
            }
        }
        let cp = self.checkpoint();
        let ret = self.eval_type_expr(key.file, key.container, &const_env(&env), ret_ty);
        self.rollback(cp);
        if ret.is_some_and(|t| self.comptime_only(t)) {
            return None;
        }
        self.instantiate_fn(key, &[], site)
    }

    /// Runs `f`, a comptime call or an instantiation, one level deeper;
    /// past the bound [`fit_comptime_depth_to_stack`](super::fit_comptime_depth_to_stack) sets it is an error,
    /// not a stack the compiler runs out of.
    pub fn nested<T>(
        &mut self,
        site: CallSite,
        f: impl FnOnce(&mut Self) -> Option<T>,
    ) -> Option<T> {
        if !self.enter_nested(site) {
            return None;
        }
        let r = f(self);
        self.leave_nested();
        r
    }

    /// Enters a call at `site` one level deeper, unless that is past the
    /// bound, which is reported.
    pub(crate) fn enter_nested(&mut self, site: CallSite) -> bool {
        let limit = COMPTIME_DEPTH.load(core::sync::atomic::Ordering::Relaxed);
        if self.comptime_depth >= limit {
            let msg = format!("comptime calls nest deeper than {limit} levels");
            self.err(site.file, site.span, msg);
            return false;
        }
        self.comptime_depth += 1;
        self.call_stack.push(site);
        true
    }

    pub(crate) fn leave_nested(&mut self) {
        self.call_stack.pop();
        self.comptime_depth -= 1;
    }

    /// Concrete slots of a coerced generic signature decide the argument
    /// and result types. Only the generic slots consult the declaration.
    pub(super) fn signature_type(
        &self,
        key: &FnTemplateKey,
        param: Option<usize>,
    ) -> Option<TypeId> {
        let TypeKind::Fn(sig) = self.types.get(key.signature?) else {
            return None;
        };
        let ty = match param {
            Some(i) => *sig.params.get(i)?,
            None => sig.ret,
        };
        (ty != TypeId::GENERIC).then_some(ty)
    }

    pub(super) fn instance_return_type(
        &mut self,
        key: &FnTemplateKey,
        env: &EvalEnv,
        ret: ExprId,
        inferred: Option<TypeId>,
    ) -> Option<TypeId> {
        self.signature_type(key, None)
            .or_else(|| self.eval_return_type(key.file, key.container, env, ret, inferred))
    }

    /// The receiver is addressed or dereferenced before wrapping the argument.
    pub(super) fn receiver_type(&self, mut ty: TypeId) -> TypeId {
        while let TypeKind::Optional(payload) | TypeKind::ErrorUnion { payload, .. } =
            self.types.get(ty)
        {
            ty = *payload;
        }
        ty
    }

    /// The declared type of parameter `i` of `key`'s function in `env`, `None`
    /// for `anytype`. One that fails before any argument can decide it fails
    /// the function, as its declaration's type fails in Zig.
    pub(crate) fn declared_param_type(
        &mut self,
        key: &FnTemplateKey,
        proto: &FnProto,
        i: usize,
        env: &BTreeMap<String, TypedComptime>,
    ) -> Result<Option<TypeId>, ()> {
        if let Some(t) = self.signature_type(key, Some(i)) {
            return Ok(Some(t));
        }
        let ParamType::Expr(te) = proto.params[i].ty else {
            return Ok(None);
        };
        if let Some(t) = self.eval_type_expr(key.file, key.container, &const_env(env), te) {
            return Ok(Some(t));
        }
        let decided = !self.is_inline_fn(key)
            && (proto.params[..i].iter())
                .all(|q| !q.is_comptime && matches!(q.ty, ParamType::Expr(_)))
            && env
                .values()
                .all(|v| matches!(v.val, ComptimeVal::RuntimeValue));
        if decided {
            self.failed_fns.insert(key.clone());
        }
        Err(())
    }

    /// The return type `key` declares when it names no parameter, `None` when
    /// the arguments decide it. One that fails fails the function.
    pub(crate) fn declared_return_type(
        &mut self,
        key: &FnTemplateKey,
        proto: &FnProto,
    ) -> Result<Option<TypeId>, ()> {
        if let Some(t) = self.signature_type(key, None) {
            return Ok(Some(t));
        }
        let names: Vec<&str> = (proto.params.iter())
            .filter_map(|p| p.name.as_deref())
            .collect();
        if (self.files[key.file.0 as usize].ast).mentions(proto.ret_ty, &names) {
            return Ok(None);
        }
        let env = EvalEnv::new();
        match self.eval_return_type(key.file, key.container, &env, proto.ret_ty, None) {
            Some(t) => Ok(Some(t)),
            None => {
                self.failed_fns.insert(key.clone());
                Err(())
            }
        }
    }

    /// Whether `key`'s function failed for every argument; its use then
    /// fails the analysis unit without a report.
    pub(crate) fn fn_failed(&mut self, key: &FnTemplateKey) -> bool {
        let failed = self.failed_fns.contains(key);
        if failed {
            self.fail_transitively();
        }
        failed
    }

    /// Where an error of `callee`, the function of a call, is reported: at the
    /// `.` of a field access, and at the name of a decl literal.
    pub(super) fn callee_span(&self, file: FileId, callee: ExprId) -> Span {
        let e = self.files[file.0 as usize].ast.expr(callee);
        match &e.kind {
            ExprKind::Field { name_at, .. } => Span {
                start: name_at.start.saturating_sub(1),
                end: name_at.end,
            },
            ExprKind::EnumLiteral(_) => Span {
                start: e.span.start + 1,
                end: e.span.end,
            },
            _ => e.span,
        }
    }

    /// Where the function that `callee` is, or points to, is declared.
    pub(super) fn fn_declared_at(&self, callee: &TypedComptime) -> Option<(FileId, Span)> {
        match &callee.val {
            ComptimeVal::FnConcrete(id) | ComptimeVal::Ptr(ComptimePtr::Fn(id)) => {
                let f = &self.hir_fns[id.0 as usize];
                Some((f.file, f.span))
            }
            ComptimeVal::ExternFn(id) | ComptimeVal::Ptr(ComptimePtr::ExternFn(id)) => {
                self.extern_fn_decls.get(id).copied()
            }
            _ => {
                let key = callee.fn_template(&self.types)?;
                let decl = self.files[key.file.0 as usize].ast.decl(key.decl);
                match &decl.kind {
                    DeclKind::Fn(f) => Some((key.file, f.proto.span)),
                    _ => None,
                }
            }
        }
    }

    /// Whether a function takes the `given` arguments of a call, and the
    /// receiver of a `member` function. Else reported at `at`, the callee, as
    /// by Zig's `checkCallArgumentCount`.
    pub(super) fn takes_args(
        &mut self,
        (file, at): (FileId, Span),
        arity: Arity,
        given: usize,
        member: bool,
    ) -> bool {
        let Arity {
            params,
            is_varargs,
            declared,
        } = arity;
        let total = given + usize::from(member);
        if total == params || is_varargs && total > params {
            return true;
        }
        let member_text = if member { "member function " } else { "" };
        let least = if is_varargs { "at least " } else { "" };
        let expected = params.saturating_sub(usize::from(member));
        let msg = format!("{member_text}expected {least}{expected} argument(s), found {given}");
        let note = |(file, span)| (file, span, String::from("function declared here"));
        self.err_with_notes_in(file, at, &msg, declared.map(note).into_iter().collect());
        false
    }

    /// The comptime bindings, the run-time parameters and the memo key of the
    /// instance of `key` that a call with `arg_specs` names.
    pub(crate) fn instance_params(
        &mut self,
        key: &FnTemplateKey,
        proto: &FnProto,
        arg_specs: &[(TypeId, Option<TypedComptime>)],
        site: CallSite,
    ) -> Option<InstanceParams> {
        let mut env: BTreeMap<String, TypedComptime> = BTreeMap::new();
        let mut runtime_params: Vec<(String, TypeId)> = Vec::new();
        let mut memo_key_args: Vec<(TypeId, Option<ComptimeKey>)> = Vec::new();
        if self.fn_failed(key) {
            return None;
        }
        for (i, p) in proto.params.iter().enumerate() {
            let pname = p.name.clone().unwrap_or_else(|| format!("__p{i}"));
            let spec = arg_specs.get(i);
            // The declared type, evaluated once; one that fails fails the instance.
            let declared = self.declared_param_type(key, proto, i, &env).ok()?;
            let p_is_type_param = declared.is_some_and(|t| self.comptime_only(t));
            if p.is_comptime || p_is_type_param {
                let expected = declared;
                let cv = match spec.and_then(|(_, c)| c.clone()) {
                    Some(c) => {
                        if let Some(et) = expected {
                            self.coerce_comptime(site.file, site.span, c, et)
                        } else {
                            c
                        }
                    }
                    None => {
                        self.err(
                            site.file,
                            site.span,
                            format!("comptime parameter `{pname}` requires a compile-time known argument"),
                        );
                        return None;
                    }
                };
                memo_key_args.push((cv.ty, Some(self.value_key(cv.ty, &cv.val))));
                env.insert(pname, cv);
            } else {
                // An inline call keeps its comptime-known arguments comptime-known.
                if (site.inline || self.is_inline_fn(key))
                    && let Some(cv) = spec.and_then(|(_, c)| c.clone())
                {
                    memo_key_args.push((cv.ty, Some(self.value_key(cv.ty, &cv.val))));
                    env.insert(pname, cv);
                    continue;
                }
                let pty = match declared {
                    None => {
                        let raw = spec.map(|(t, _)| *t).unwrap_or(TypeId::VOID);
                        if self.comptime_only(raw)
                            && let Some(cv) = spec.and_then(|(_, c)| c.clone())
                        {
                            memo_key_args.push((cv.ty, Some(self.value_key(cv.ty, &cv.val))));
                            env.insert(pname, cv);
                            continue;
                        }
                        raw
                    }
                    Some(t) => t,
                };
                memo_key_args.push((pty, None));
                env.insert(
                    pname.clone(),
                    TypedComptime::new(pty, ComptimeVal::RuntimeValue),
                );
                runtime_params.push((pname, pty));
            }
        }

        Some((env, runtime_params, (key.clone(), memo_key_args)))
    }

    fn instantiate_fn_at(
        &mut self,
        key: &FnTemplateKey,
        arg_specs: &[(TypeId, Option<TypedComptime>)],
        site: CallSite,
    ) -> Option<FnId> {
        let decl = self.files[key.file.0 as usize].ast.decl(key.decl).clone();
        let DeclKind::Fn(fdecl) = decl.kind else {
            return None;
        };
        let proto = &fdecl.proto;
        // An exported function has no caller to bind a comptime parameter.
        let generic =
            (proto.params.iter()).any(|p| p.is_comptime || matches!(p.ty, ParamType::Anytype));
        if proto.linkage == LinkageKind::Export && generic {
            let (cc, _) = self.declared_callconv(key)?;
            if self.report_comptime_params(key.file, proto, cc) {
                return None;
            }
        }
        let (env, runtime_params, memo_key) = self.instance_params(key, proto, arg_specs, site)?;
        if let Some(&existing) = self.fn_memo.get(&memo_key) {
            return Some(existing);
        }

        let inferred = self.infers_error_set(key.file, proto.ret_ty);
        let inferred = inferred.then(|| self.inferred_error_set(&memo_key, arg_specs));
        let ret_ty = self
            .instance_return_type(key, &const_env(&env), proto.ret_ty, inferred)
            .unwrap_or(TypeId::VOID);

        let fn_align = (proto.align)
            .and_then(|e| self.resolve_align(key.file, key.container, &const_env(&env), e));
        let at = (key.file, key.container);
        let section =
            (proto.linksection).and_then(|e| self.link_section(at, &const_env(&env), e, true));
        let fn_id = FnId(self.hir_fns.len() as u32);
        let raw_name = proto
            .name
            .clone()
            .unwrap_or_else(|| format!("anon_{}", fn_id.0));
        let is_exported = proto.linkage == LinkageKind::Export;
        let (callconv, stack_align) = self.declared_callconv(key)?;
        let sig: Vec<TypeId> = runtime_params.iter().map(|&(_, t)| t).collect();
        self.check_extern_signature(key.file, proto, &sig, ret_ty, callconv);
        let link_name = if is_exported {
            raw_name.clone()
        } else {
            format!("__zig_f{}_{}", fn_id.0, raw_name)
        };

        self.fn_memo.insert(memo_key, fn_id);
        let bound = (proto.params.iter().enumerate())
            .map(|(i, p)| {
                let pname = p.name.clone().unwrap_or_else(|| format!("__p{i}"));
                env.get(&pname)
                    .filter(|cv| !matches!(cv.val, ComptimeVal::RuntimeValue))
                    .cloned()
            })
            .collect();
        self.fn_origins.insert(fn_id, (key.clone(), bound));
        self.hir_fns.push(HirFn {
            id: fn_id,
            name: raw_name,
            link_name,
            is_exported,
            sym: HirSymbolOptions {
                section,
                ..Default::default()
            },
            align: fn_align,
            is_noinline: proto.is_noinline,
            is_varargs: proto.is_varargs,
            callconv,
            stack_align,
            params: runtime_params
                .iter()
                .enumerate()
                .map(|(i, (_, t))| (LocalId(i as u32), *t))
                .collect(),
            ret: ret_ty,
            locals: Vec::new(),
            body: HirBlock {
                label: None,
                stmts: Vec::new(),
                result: None,
                ty: ret_ty,
                span: fdecl.span,
            },
            file: key.file,
            span: fdecl.span,
        });

        self.fn_pending_bodies.push(PendingFnBody {
            fn_id,
            key: key.clone(),
            runtime_params,
            comptime_bindings: env,
            ret_ty,
            callers: self.call_stack.clone(),
        });
        self.body_queue_index
            .insert(fn_id, self.fn_pending_bodies.len() - 1);
        if let Some(set) = inferred.and_then(|t| self.inferred_sets.get_mut(&t)) {
            set.fn_id = Some(fn_id);
        }
        // As in Zig's `analyzeCall`, the parameter and return types are laid out.
        let sig: Vec<TypeId> = self.hir_fns[fn_id.0 as usize]
            .params
            .iter()
            .map(|&(_, t)| t)
            .collect();
        for ty in sig.into_iter().chain([ret_ty]) {
            self.ensure_type_laid_out(ty);
        }
        Some(fn_id)
    }

    /// Analyze a queued body under the calls that instantiated it, which an
    /// error inside it lists.
    pub(super) fn analyze_fn_body(&mut self, pending: PendingFnBody) {
        let outer = core::mem::replace(&mut self.call_stack, pending.callers.clone());
        let switches = core::mem::take(&mut self.comptime_switches);
        let blocks = core::mem::take(&mut self.comptime_exits);
        let inferred = self.open_inferred_set(pending.fn_id, pending.ret_ty);
        self.branch_scope(|s| s.analyze_fn_body_in(pending));
        self.close_inferred_set(inferred);
        (self.comptime_switches, self.comptime_exits) = (switches, blocks);
        self.call_stack = outer;
    }

    /// Analyzes the body of `fn_id` now, ahead of its place in the queue,
    /// unless it has been.
    pub(crate) fn ensure_body_analyzed(&mut self, fn_id: FnId) {
        if let Some(&i) = self.body_queue_index.get(&fn_id)
            && self.bodies_done.insert(fn_id)
        {
            let pending = self.fn_pending_bodies[i].clone();
            self.analyze_fn_body(pending);
        }
    }

    /// Run `f` as an analysis unit with its own branch quota, as each of Zig's
    /// analyses of a declaration, a function body, a test or a comptime block has.
    pub(super) fn branch_scope<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let outer = (
            self.eval_steps,
            self.eval_quota,
            self.unit_failed,
            self.unit,
        );
        (self.eval_steps, self.eval_quota) = (0, DEFAULT_EVAL_QUOTA);
        self.units_begun += 1;
        (self.unit_failed, self.unit) = (Some(false), self.units_begun);
        let r = f(self);
        (
            self.eval_steps,
            self.eval_quota,
            self.unit_failed,
            self.unit,
        ) = outer;
        r
    }

    fn analyze_fn_body_in(&mut self, pending: PendingFnBody) {
        let decl = self.files[pending.key.file.0 as usize]
            .ast
            .decl(pending.key.decl)
            .clone();
        let DeclKind::Fn(fdecl) = decl.kind else {
            return;
        };
        let Some(body_expr) = fdecl.body else {
            return;
        };
        let hir_fn = body::analyze_body_expr(
            self,
            pending.fn_id,
            pending.key.file,
            pending.key.container,
            &pending.runtime_params,
            &pending.comptime_bindings,
            pending.ret_ty,
            body_expr,
            fdecl.span,
        );
        self.hir_fns[pending.fn_id.0 as usize] = hir_fn;
    }
}
