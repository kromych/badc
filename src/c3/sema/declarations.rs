//! Registration of declarations, resolution of pending types, and method signatures.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    Analyzer, Attribute, ConstVal, ContractClause, EntryKind, ExternFnInfo, FaultId, FaultInfo,
    FnDecl, FnId, FnParamSig, FnSig, GenericItemTemplate, GlobalId, GlobalInfo, InterfaceLayout,
    InterfaceMethodSig, LayoutDecl, LayoutDeclKind, MacroDecl, ModuleScope, ModuleSection,
    ResolvedStructRecord, Span, StructDecl, TopDecl, TypeExpr, TypeId, TypeTable, TypedefDecl,
    Visibility, const_is_truthy, decl_cycles, enum_has_values, generic_item_info, has_attr,
    mangle_method, mangle_sym, method_generic_receiver_name, parse_operator_kind, visibility_of,
};

impl Analyzer {
    fn register_free_macro(
        &mut self,
        mname: &str,
        m: crate::c3::ast::MacroDecl,
        sec_attrs: &[Attribute],
    ) {
        let is_weak = has_attr(&m.attrs, "weak") || has_attr(sec_attrs, "weak");
        if is_weak
            && self
                .modules
                .get(mname)
                .and_then(|s| s.macros.get(&m.name))
                .is_some_and(|existing| !has_attr(&existing.attrs, "weak"))
        {
            return;
        }
        let vis = visibility_of(&m.attrs, sec_attrs);
        self.record_vis(mname, &m.name, &m.attrs, sec_attrs);
        self.macro_units
            .insert((String::from(mname), m.name.clone()), self.cur_unit_idx);
        if has_attr(&m.attrs, "builtin") {
            self.prelude_macro_origin
                .insert(m.name.clone(), String::from(mname));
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
        let scope = self.modules.get_mut(mname).unwrap();
        if vis == Visibility::Local {
            scope
                .local_macros
                .insert((self.cur_unit_idx, m.name.clone()), m.clone());
            scope.macros.entry(m.name.clone()).or_insert(m);
        } else {
            scope.macros.insert(m.name.clone(), m);
        }
    }

    /// Whether the current unit is a `.c3i` interface file.
    fn in_interface(&self) -> bool {
        self.interface_units
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false)
    }

    pub(super) fn index_pending_pass2_methods(
        &mut self,
        concrete_sections: &[(usize, String, ModuleSection)],
    ) {
        self.pending_pass2_methods.clear();
        for (unit_idx, mname, sec) in concrete_sections {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = *unit_idx;
            let decls = self.flatten_ct_top_decls_inner(&sec.decls, true);
            for decl in decls {
                if generic_item_info(&decl).is_some() {
                    continue;
                }
                if let Some(base_tname) = method_generic_receiver_name(&decl)
                    && self
                        .generic_items
                        .contains_key(&(mname.clone(), base_tname))
                {
                    continue;
                }
                let method_name = match &decl {
                    TopDecl::Fn(f) if f.receiver_type.is_some() => Some(f.name.clone()),
                    TopDecl::Macro(m) if m.receiver_type.is_some() => Some(m.name.clone()),
                    _ => None,
                };
                if let Some(name) = method_name {
                    self.pending_pass2_methods.entry(name).or_default().push((
                        mname.clone(),
                        *unit_idx,
                        sec.attrs.clone(),
                        decl,
                    ));
                }
            }
        }
    }

    /// On-demand registration of Pass-4 methods during Pass-3 `$defined(T.method)` probes so
    /// generic module constants (e.g. `HashMap::COPY_KEYS = types::implements_copy(String)`) see
    /// methods declared on concrete types before Pass 4 runs.
    pub(crate) fn ensure_pending_method_registered(&mut self, tid: TypeId, method_name: &str) {
        if self.pending_pass2_methods.is_empty() || !self.in_defined_probe {
            return;
        }
        if self.find_method_for_type(tid, method_name).is_some()
            || self.has_macro_method_for_type(tid, method_name)
        {
            return;
        }
        let Some(candidates) = self.pending_pass2_methods.get(method_name).cloned() else {
            return;
        };
        let mut target_tys = alloc::vec![tid];
        let mut cur = tid;
        for _ in 0..self.types.len() {
            if let crate::c3::types::TypeKind::Distinct { inner, .. } = self.types.get(cur).kind {
                if !target_tys.contains(&inner) {
                    target_tys.push(inner);
                }
                cur = inner;
            } else {
                break;
            }
        }
        for (_, anc) in self.types.inline_ancestors(tid) {
            if !target_tys.contains(&anc) {
                target_tys.push(anc);
            }
            let u = self.types.unwrap_distinct(anc);
            if !target_tys.contains(&u) {
                target_tys.push(u);
            }
        }
        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        for (mname, uidx, sec_attrs, decl) in candidates {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            let recv_ty = match &decl {
                TopDecl::Fn(f) => f.receiver_type.as_ref(),
                TopDecl::Macro(m) => m.receiver_type.as_ref(),
                _ => None,
            };
            let Some(recv_te) = recv_ty else {
                continue;
            };
            let err_mark = self.errors.len();
            if !self.can_resolve_type_silently(recv_te) {
                self.errors.truncate(err_mark);
                continue;
            }
            let rtid = self.resolve_type(recv_te);
            if self.errors.len() > err_mark || !target_tys.contains(&rtid) {
                self.errors.truncate(err_mark);
                continue;
            }
            let synth_sec = ModuleSection {
                name: Vec::new(),
                generic_params: Vec::new(),
                attrs: sec_attrs,
                doc_contracts: None,
                imports: Vec::new(),
                decls: alloc::vec![decl],
                span: Span::new(0, 0),
            };
            self.register_section_pass2(&mname, &synth_sec);
            self.errors.truncate(err_mark);
        }
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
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

    pub(super) fn verify_declared_interfaces(&mut self) {
        let decls = core::mem::take(&mut self.struct_interfaces);
        let saved_mod = core::mem::take(&mut self.cur_mod);
        let saved_unit = self.cur_unit_idx;
        for (mname, unit, stid, ifaces, span) in decls {
            // Name lookup and every span in the list belong to its declaration.
            self.cur_mod = mname;
            self.cur_unit_idx = unit;
            for te in ifaces {
                let mark = self.errors.len();
                let itid = self.resolve_type(&te);
                if self.errors.len() > mark {
                    // The recovery type cannot diagnose the interface claim.
                    continue;
                }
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
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
    }

    fn insert_mod_type(
        &mut self,
        mname: &str,
        name: String,
        tid: TypeId,
        item_attrs: &[Attribute],
        sec_attrs: &[Attribute],
    ) {
        let vis = visibility_of(item_attrs, sec_attrs);
        let m = self.modules.get_mut(mname).unwrap();
        if vis == Visibility::Local {
            m.local_types.insert((self.cur_unit_idx, name.clone()), tid);
            m.types.entry(name.clone()).or_insert(tid);
        } else {
            m.types.insert(name.clone(), tid);
        }
        let is_core_prelude_override = (mname == "std::core::string"
            && matches!(name.as_str(), "String" | "ZString" | "WString"))
            || (mname == "std::core::mem::alloc" && name == "Allocator");
        if has_attr(item_attrs, "builtin") || is_core_prelude_override {
            self.modules
                .get_mut("__prelude__")
                .unwrap()
                .types
                .insert(name.clone(), tid);
        }
        self.record_type_extern(mname, &name, tid, item_attrs, sec_attrs);
        self.record_vis(mname, &name, item_attrs, sec_attrs);
    }

    pub(super) fn register_struct_layout(
        &mut self,
        mname: &str,
        sec: &ModuleSection,
        s: StructDecl,
    ) {
        let packed = has_attr(&s.attrs, "packed");
        let tid =
            self.types
                .alloc_struct_placeholder(format!("{mname}::{}", s.name), s.is_union, packed);
        self.record_declared_mod_type(
            mname,
            &s.name,
            &s.attrs,
            &sec.attrs,
            Some(tid),
            true,
            s.span,
        );
        self.insert_mod_type(mname, s.name.clone(), tid, &s.attrs, &sec.attrs);
        if !s.interfaces.is_empty() {
            self.struct_interfaces.push((
                String::from(mname),
                self.cur_unit_idx,
                tid,
                s.interfaces.clone(),
                s.span,
            ));
        }
        self.layout_decls.insert(
            tid,
            LayoutDecl {
                module: String::from(mname),
                unit: self.cur_unit_idx,
                env: self.generic_env_here(),
                decl: LayoutDeclKind::Struct(s),
            },
        );
        self.pending_structs.push(tid);
    }

    pub(crate) fn register_section_pass1(&mut self, mname: &str, sec: &ModuleSection) {
        self.cur_mod = String::from(mname);
        if let Some(c) = self.eval_attr_string(&sec.attrs, "cname") {
            self.module_cnames.insert(String::from(mname), c);
        }
        self.record_raw_imports(mname, &sec.imports);
        self.record_unit_section_imports(mname, self.cur_unit_idx, sec);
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
        let decls = self.flatten_ct_top_decls_inner(&sec.decls, true);
        self.check_generic_export(mname, &decls);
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
                    if !self.seeded_structs.remove(&(self.cur_unit_idx, s.span)) {
                        self.register_struct_layout(mname, sec, s);
                    }
                }
                TopDecl::Interface(iface) => {
                    let tid = self
                        .types
                        .add_interface_placeholder(format!("{mname}::{}", iface.name));
                    self.record_declared_mod_type(
                        mname,
                        &iface.name,
                        &iface.attrs,
                        &sec.attrs,
                        Some(tid),
                        false,
                        iface.span,
                    );
                    self.insert_mod_type(mname, iface.name.clone(), tid, &iface.attrs, &sec.attrs);
                    self.pending_interfaces.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        tid,
                        iface,
                    ));
                }
                TopDecl::Enum(mut e) => {
                    self.retain_enabled_variants(&mut e, false);
                    self.record_declared_mod_type(
                        mname, &e.name, &e.attrs, &sec.attrs, None, false, e.span,
                    );
                    let vis = visibility_of(&e.attrs, &sec.attrs);
                    if vis != Visibility::Local
                        && self
                            .modules
                            .get(mname)
                            .and_then(|m| m.types.get(&e.name))
                            .is_some()
                    {
                        continue;
                    }
                    if vis == Visibility::Local
                        && self.modules.get(mname).is_some_and(|m| {
                            m.local_types
                                .contains_key(&(self.cur_unit_idx, e.name.clone()))
                        })
                    {
                        continue;
                    }
                    let placeholder = self.types.add_enum(crate::c3::types::EnumLayout {
                        name: format!("{mname}::{}", e.name),
                        backing: TypeId::INT,
                        is_constset: e.is_constset,
                        is_inline_backing: e.is_inline_backing,
                        assoc_fields: Vec::new(),
                        variants: Vec::new(),
                    });
                    self.insert_mod_type(mname, e.name.clone(), placeholder, &e.attrs, &sec.attrs);
                    self.pending_enums.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        placeholder,
                        e,
                    ));
                }
                TopDecl::FaultDef(f) => {
                    let ext_only = self
                        .unit_external_only
                        .get(self.cur_unit_idx)
                        .copied()
                        .unwrap_or(false);
                    let decl_builtin = has_attr(&f.attrs, "builtin");
                    for (idx, (fname, fsp)) in f.names.into_iter().enumerate() {
                        let iattrs = f.item_attrs.get(idx).map(|v| v.as_slice()).unwrap_or(&[]);
                        if !self.attrs_enabled(iattrs) {
                            continue;
                        }
                        if !ext_only
                            && !self.in_defined_probe
                            && !self.generic_inst_mods.contains(mname)
                            && self
                                .modules
                                .get(mname)
                                .is_some_and(|m| m.faults.contains_key(&fname))
                        {
                            self.err(fsp, format!("Duplicate definition of fault `{fname}`."));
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
                    self.all_aliases.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        al.clone(),
                        sec.attrs.clone(),
                    ));
                    if !matches!(al.target, crate::c3::ast::AliasTarget::Module(_)) {
                        self.pending_aliases
                            .push((String::from(mname), self.cur_unit_idx, al));
                    }
                }
                TopDecl::Typedef(td) => {
                    let placeholder = self.types.add_distinct(
                        format!("{mname}::{}", td.name),
                        TypeId::VOID,
                        td.is_inline,
                    );
                    self.record_declared_mod_type(
                        mname,
                        &td.name,
                        &td.attrs,
                        &sec.attrs,
                        Some(placeholder),
                        true,
                        td.span,
                    );
                    self.insert_mod_type(
                        mname,
                        td.name.clone(),
                        placeholder,
                        &td.attrs,
                        &sec.attrs,
                    );
                    self.unresolved_typedef_ids.insert(placeholder);
                    self.layout_decls.insert(
                        placeholder,
                        LayoutDecl {
                            module: String::from(mname),
                            unit: self.cur_unit_idx,
                            env: self.generic_env_here(),
                            decl: LayoutDeclKind::Typedef(td),
                        },
                    );
                    self.pending_typedefs.push(placeholder);
                }
                TopDecl::Bitstruct(bs) => {
                    let placeholder = self
                        .types
                        .alloc_bitstruct_placeholder(format!("{mname}::{}", bs.name));
                    self.record_declared_mod_type(
                        mname,
                        &bs.name,
                        &bs.attrs,
                        &sec.attrs,
                        Some(placeholder),
                        true,
                        bs.span,
                    );
                    self.insert_mod_type(
                        mname,
                        bs.name.clone(),
                        placeholder,
                        &bs.attrs,
                        &sec.attrs,
                    );
                    if !bs.interfaces.is_empty() {
                        self.struct_interfaces.push((
                            String::from(mname),
                            self.cur_unit_idx,
                            placeholder,
                            bs.interfaces.clone(),
                            bs.span,
                        ));
                    }
                    self.layout_decls.insert(
                        placeholder,
                        LayoutDecl {
                            module: String::from(mname),
                            unit: self.cur_unit_idx,
                            env: self.generic_env_here(),
                            decl: LayoutDeclKind::Bitstruct(bs),
                        },
                    );
                    self.pending_bitstructs.push(placeholder);
                }
                TopDecl::Const(c) => {
                    self.record_vis(mname, &c.name, &c.attrs, &sec.attrs);
                    if self.check_const_weak_validation(mname, &c, &sec.attrs) {
                        let weak = has_attr(&c.attrs, "weak") || has_attr(&sec.attrs, "weak");
                        let id = self.register_const(mname, self.cur_unit_idx, &c, weak);
                        self.pending_consts.push(id);
                        if self.is_export(&c.attrs, &sec.attrs) {
                            let named = (self.eval_attr_string(&c.attrs, "cname"))
                                .or_else(|| self.eval_attr_string(&c.attrs, "export"));
                            self.exported_consts.push((id, named));
                        }
                    }
                }
                TopDecl::Macro(m) => {
                    if m.receiver_type.is_none() && !has_attr(&m.attrs, "if") {
                        self.check_macro_decl_validation(mname, &m, &sec.attrs);
                        self.register_free_macro(mname, m, &sec.attrs);
                    }
                }
                TopDecl::AttrDef(ad) => {
                    self.attr_defs
                        .insert(ad.name.clone(), (String::from(mname), ad));
                }
                d @ TopDecl::CtAssert { .. } => {
                    (self.pending_ct_asserts).push((String::from(mname), self.cur_unit_idx, d));
                }
                TopDecl::CtEcho { expr, span } => {
                    self.pending_ct_echos.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        expr,
                        span,
                    ));
                }
                TopDecl::CtExpand { expr, span } => {
                    self.pending_ct_expands.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        sec.imports.clone(),
                        sec.attrs.clone(),
                        expr,
                        span,
                    ));
                }
                _ => {}
            }
        }
    }

    pub(super) fn can_resolve_type_silently(&self, te: &TypeExpr) -> bool {
        use crate::c3::ast::TypeExprKind;
        match &te.kind {
            TypeExprKind::Prim(_) => true,
            TypeExprKind::Ptr(i)
            | TypeExprKind::Slice(i)
            | TypeExprKind::Array(i, _)
            | TypeExprKind::InferredArray(i)
            | TypeExprKind::Vector(i, _)
            | TypeExprKind::InferredVector(i)
            | TypeExprKind::Optional(i)
            | TypeExprKind::Simd(i) => self.can_resolve_type_silently(i),
            TypeExprKind::FnPtr { ret, params, .. } => {
                self.can_resolve_type_silently(ret)
                    && params.iter().all(|p| self.can_resolve_type_silently(p))
            }
            TypeExprKind::Named { path, generic_args } => {
                if !generic_args.is_empty() {
                    return true;
                }
                if path.len() == 1 {
                    let n = &path[0];
                    self.ct_type_env.contains_key(n)
                        || self.generic_type_env.contains_key(n)
                        || self.lookup_type_in_scope(n).is_some()
                } else {
                    let p = path[..path.len() - 1].join("::");
                    let leaf = path.last().unwrap();
                    self.lookup_type_qualified_with_mod(&p, leaf).is_some()
                }
            }
            TypeExprKind::Typeof(_) => false,
            _ => true,
        }
    }

    pub(super) fn install_type_alias(
        &mut self,
        mname: &str,
        name: String,
        tid: TypeId,
        is_builtin: bool,
    ) {
        if is_builtin {
            self.modules
                .get_mut("__prelude__")
                .unwrap()
                .types
                .insert(name.clone(), tid);
        }
        self.modules.get_mut(mname).unwrap().types.insert(name, tid);
    }

    fn resolve_pending_interfaces(&mut self) {
        let ifaces = core::mem::take(&mut self.pending_interfaces);
        let mut iface_parents = Vec::new();
        for (mname, uidx, tid, idecl) in ifaces {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            let mut methods = Vec::new();
            for m in &idecl.methods {
                let ret = self.resolve_type(&m.ret);
                let mut params = Vec::new();
                let mut param_sigs = Vec::new();
                for (i, p) in m.params.iter().enumerate() {
                    if i == 0 && (p.ty.is_none() || p.name.as_deref() == Some("self")) {
                        continue;
                    }
                    let base =
                        p.ty.as_ref()
                            .map(|t| self.resolve_type(t))
                            .unwrap_or(TypeId::VOID_PTR);
                    let (pty, vararg_elem) = if p.is_vararg_typed {
                        (self.types.make_slice(base), Some(base))
                    } else if p.is_ref {
                        (self.types.make_ptr(base), None)
                    } else {
                        (base, None)
                    };
                    params.push(pty);
                    param_sigs.push(FnParamSig {
                        name: p.name.clone(),
                        ty: pty,
                        default: p.default.clone(),
                        vararg_elem,
                        is_vararg_untyped: p.is_vararg_untyped,
                        inout_mode: crate::c3::ast::ParamInOutMode::Any,
                    });
                }
                self.iface_method_params
                    .insert((tid, m.name.clone()), (mname.clone(), param_sigs));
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
                    parents: Vec::new(),
                    methods,
                },
            );
            if !idecl.parents.is_empty() {
                iface_parents.push(decl_cycles::PendingParents {
                    mname,
                    uidx,
                    tid,
                    name: idecl.name,
                    span: idecl.span,
                    parents: idecl.parents,
                });
            }
        }
        self.inherit_interface_parents(&iface_parents);
    }

    pub(crate) fn resolve_pending_types_and_consts(&mut self) {
        // Set enum backing layouts first (only when backing type is already resolvable) so enum
        // variant values & `from_ordinal` work in aliases & consts without premature unknown-type errors.
        let enums = core::mem::take(&mut self.pending_enums);
        for (mname, uidx, tid, edecl) in &enums {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = *uidx;
            if edecl
                .backing
                .as_ref()
                .is_none_or(|t| self.can_resolve_type_silently(t))
            {
                self.set_enum_backing_layout(mname, *tid, edecl);
            }
        }

        // Install path aliases first. Retry aliases whose names depend on
        // another alias as names become available. Constants and layouts
        // resolve on demand in their declaring scopes.
        let aliases = core::mem::take(&mut self.pending_aliases);
        let mut rem_aliases = Vec::new();
        let mut path_decls = Vec::new();
        for (mname, uidx, al) in aliases {
            if matches!(al.target, crate::c3::ast::AliasTarget::Path { .. }) {
                path_decls.push((mname.clone(), uidx, al.clone()));
            }
            match al.target {
                crate::c3::ast::AliasTarget::Path { path, generic_args } => {
                    self.path_aliases += 1;
                    if has_attr(&al.attrs, "builtin") {
                        self.path_aliases += 1;
                        let qpath = if path.len() == 1 {
                            let mut segs: Vec<String> =
                                mname.split("::").map(String::from).collect();
                            segs.push(path[0].clone());
                            segs
                        } else {
                            path.clone()
                        };
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .fn_aliases
                            .insert(al.name.clone(), (qpath, generic_args.clone()));
                    }
                    self.modules
                        .get_mut(&mname)
                        .unwrap()
                        .fn_aliases
                        .insert(al.name, (path, generic_args));
                }
                crate::c3::ast::AliasTarget::Expr(expr) => {
                    if has_attr(&al.attrs, "builtin") {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .expr_aliases
                            .insert(al.name.clone(), expr.clone());
                    }
                    self.modules
                        .get_mut(&mname)
                        .unwrap()
                        .expr_aliases
                        .insert(al.name, expr);
                }
                _ => rem_aliases.push((mname, uidx, al)),
            }
        }
        self.alias_cycles(&path_decls);
        let saved_probe = self.probing_alias_at.replace(self.generic_depth);
        loop {
            let mut progressed = false;
            let mut next_aliases = Vec::new();
            for (mname, uidx, al) in rem_aliases {
                self.cur_mod = mname.clone();
                self.cur_unit_idx = uidx;
                if let Some(ref dc) = al.doc_contracts
                    && !dc.opt_returns.is_empty()
                {
                    self.alias_opt_returns
                        .insert((mname.clone(), al.name.clone()), dc.opt_returns.clone());
                }
                let if_status = self.eval_if_attrs_status(&al.attrs);
                if if_status == Some(false) {
                    continue;
                }
                if if_status.is_none() {
                    next_aliases.push((mname, uidx, al));
                    continue;
                }
                let is_builtin = has_attr(&al.attrs, "builtin");
                let err_mark = self.errors.len();
                let resolved = match &al.target {
                    crate::c3::ast::AliasTarget::Type(ty_expr) => {
                        if matches!(ty_expr.kind, crate::c3::ast::TypeExprKind::Typeof(_))
                            || self.can_resolve_type_silently(ty_expr)
                        {
                            Some(self.resolve_type(ty_expr))
                        } else {
                            None
                        }
                    }
                    crate::c3::ast::AliasTarget::CondType {
                        cond,
                        then_ty,
                        else_ty,
                    } => {
                        if let Some(cv) = self.eval_const_expr(cond) {
                            let chosen = if const_is_truthy(&cv) {
                                then_ty
                            } else {
                                else_ty
                            };
                            if self.can_resolve_type_silently(chosen) {
                                Some(self.resolve_type(chosen))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                    crate::c3::ast::AliasTarget::ConstType(expr) => {
                        if let Some(ConstVal::Typeid(raw)) = self.eval_const_expr(expr) {
                            self.find_type_by_stable_id(raw)
                        } else {
                            None
                        }
                    }
                    crate::c3::ast::AliasTarget::Path { .. }
                    | crate::c3::ast::AliasTarget::Expr(_)
                    | crate::c3::ast::AliasTarget::Module(_) => None,
                };
                if self.errors.len() > err_mark {
                    self.errors.truncate(err_mark);
                    next_aliases.push((mname, uidx, al));
                } else if let Some(tid) = resolved {
                    self.record_weak_type_alias_early(&mname, &al);
                    self.install_type_alias(&mname, al.name, tid, is_builtin);
                    progressed = true;
                } else {
                    next_aliases.push((mname, uidx, al));
                }
            }
            rem_aliases = next_aliases;
            if !progressed || rem_aliases.is_empty() {
                break;
            }
        }
        self.probing_alias_at = saved_probe;
        self.report_alias_cycles(&mut rem_aliases);
        // A generic value argument in a remaining alias can require a cast
        // to a typedef. Resolve its representation before checking the cast.
        self.resolve_pending_typedefs();
        // Partition remaining aliases: defer `$Typeof(...)` aliases until after interfaces finish
        // (e.g. `alias WriteFn = $Typeof(OutStream.write);`) and finalize all other aliases now.
        let mut typeof_aliases = Vec::new();
        for (mname, uidx, al) in rem_aliases {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            if !self.attrs_enabled(&al.attrs) {
                continue;
            }
            if matches!(
                al.target,
                crate::c3::ast::AliasTarget::Type(crate::c3::ast::TypeExpr {
                    kind: crate::c3::ast::TypeExprKind::Typeof(_)
                        | crate::c3::ast::TypeExprKind::CtTypefrom(_),
                    ..
                })
            ) {
                typeof_aliases.push((mname, uidx, al));
                continue;
            }
            let is_builtin = has_attr(&al.attrs, "builtin");
            let tid = match &al.target {
                crate::c3::ast::AliasTarget::Type(ty_expr) => self.resolve_type(ty_expr),
                crate::c3::ast::AliasTarget::CondType {
                    cond,
                    then_ty,
                    else_ty,
                } => {
                    // Probing may defer a forward reference. On the final
                    // pass an unresolved condition selects neither branch.
                    let mark = self.errors.len();
                    if let Some(value) = self.eval_const_expr(cond) {
                        self.resolve_type(if const_is_truthy(&value) {
                            then_ty
                        } else {
                            else_ty
                        })
                    } else {
                        if self.errors.len() == mark {
                            let msg = match Self::expr_display_name(cond) {
                                Some(name) => format!(
                                    "'{name}' is not a constant condition for a type alias."
                                ),
                                None => String::from("A type alias requires a constant condition."),
                            };
                            self.err(cond.span, msg);
                        }
                        TypeId::INT
                    }
                }
                crate::c3::ast::AliasTarget::ConstType(expr) => match self.eval_const_expr(expr) {
                    Some(ConstVal::Typeid(raw)) => {
                        self.find_type_by_stable_id(raw).unwrap_or(TypeId::INT)
                    }
                    _ => TypeId::INT,
                },
                crate::c3::ast::AliasTarget::Path { .. }
                | crate::c3::ast::AliasTarget::Expr(_)
                | crate::c3::ast::AliasTarget::Module(_) => continue,
            };
            self.record_weak_type_alias_early(&mname, &al);
            self.install_type_alias(&mname, al.name, tid, is_builtin);
        }

        // Resolve bitstructs before structs so structs containing bitstructs get exact sizes.
        let bitstructs = core::mem::take(&mut self.pending_bitstructs);
        for tid in bitstructs {
            self.require_layout(tid);
        }

        // Re-run enum backing layouts in case an enum's backing type was an alias/typedef just resolved.
        for (mname, uidx, tid, edecl) in &enums {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = *uidx;
            self.set_enum_backing_layout(mname, *tid, edecl);
        }

        // Resolve interface method signatures before `$Typeof(Iface.method)` aliases & structs.
        self.resolve_pending_interfaces();

        // Now resolve deferred `$Typeof(...)` / `$Typefrom(...)` aliases.
        for (mname, uidx, al) in typeof_aliases {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            let is_builtin = has_attr(&al.attrs, "builtin");
            let err_mark = self.errors.len();
            if let crate::c3::ast::AliasTarget::Type(ref ty_expr) = al.target {
                let tid = self.resolve_type(ty_expr);
                if !self.pass4_complete && self.errors.len() > err_mark {
                    self.errors.truncate(err_mark);
                    self.pending_aliases.push((mname, uidx, al));
                } else {
                    self.install_type_alias(&mname, al.name, tid, is_builtin);
                }
            }
        }

        self.resolve_pending_structs();

        // Finish enum variants and associated values now that struct layouts are complete.
        for (mname, uidx, tid, edecl) in enums {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            let final_ = self.const_is_final(&mname) || !enum_has_values(&edecl);
            let err_mark = self.errors.len();
            self.finish_enum_layout(&mname, tid, &edecl, final_);
            if !final_ {
                self.errors.truncate(err_mark);
                let env = self.generic_env_here();
                self.provisional_enums.push((mname, uidx, tid, edecl, env));
            }
        }
        self.finish_provisional_enums();
        self.resolve_pending_consts();
    }

    fn resolve_pending_typedefs(&mut self) {
        for tid in core::mem::take(&mut self.pending_typedefs) {
            self.resolve_layout_decl(tid);
        }
    }

    pub(super) fn finish_typedef(&mut self, module: &str, tid: TypeId, td: &TypedefDecl) {
        self.check_type_tag_self_ref(&td.name, &td.attrs);
        let mut inner = self.resolve_type(&td.target);
        if self.unresolved_typedef_ids.contains(&inner) && !self.resolve_layout_decl(inner) {
            inner = TypeId::INT;
        }
        let align = self.eval_align_attr(&td.attrs, td.span);
        let constinit = has_attr(&td.attrs, "constinit");
        let tags = self.collect_tag_attrs(&td.attrs);
        if !tags.is_empty() {
            self.type_tags.insert(tid, tags);
        }
        if self.types.is_optional(inner) {
            self.err(
                td.span,
                "An optional type cannot be used as a typedef target.",
            );
            inner = self.types.unwrap_optional(inner);
        }
        self.types
            .finish_distinct(tid, inner, td.is_inline, constinit, align);
        self.unresolved_typedef_ids.remove(&tid);
        if self.type_has_value_cycle(tid) {
            self.err(td.span, format!("Recursive definition of '{}'.", td.name));
            self.types
                .finish_distinct(tid, TypeId::INT, td.is_inline, constinit, align);
        }
        if !td.interfaces.is_empty() {
            self.struct_interfaces.push((
                String::from(module),
                self.cur_unit_idx,
                tid,
                td.interfaces.clone(),
                td.span,
            ));
        }
    }

    /// Lays out the structs registered and not yet laid out on demand.
    fn resolve_pending_structs(&mut self) {
        // A generic module instantiated by a field can contain the enclosing
        // struct by value even when the field is just a pointer. Lay out only
        // the types actually needed, then drain its queue with the caller's.
        if self
            .probing_alias_at
            .is_some_and(|d| d < self.generic_depth)
            || self.generic_type_env.values().any(|arg| {
                self.layouts_in_progress
                    .iter()
                    .any(|(open, ..)| open == arg)
            })
        {
            return;
        }
        let start_idx = if self.generic_depth == 0 {
            0
        } else {
            self.all_resolved_structs.len()
        };
        while !self.pending_structs.is_empty() {
            for tid in core::mem::take(&mut self.pending_structs) {
                self.require_layout(tid);
            }
        }
        self.validate_resolved_structs(start_idx);
    }

    /// Records struct `tid` for the checks made once its layout exists.
    pub(crate) fn record_resolved_struct(
        &mut self,
        mname: &str,
        uidx: usize,
        tid: TypeId,
        decl: &StructDecl,
    ) {
        if self.all_resolved_struct_tids.insert(tid) {
            self.all_resolved_structs.push(ResolvedStructRecord {
                mname: String::from(mname),
                uidx,
                tid,
                decl: decl.clone(),
                generic_type_env: self.generic_type_env.clone(),
                generic_const_env: self.generic_const_env.clone(),
                generic_const_types: self.generic_const_types.clone(),
            });
        }
    }

    pub(crate) fn register_section_pass2(&mut self, mname: &str, sec: &ModuleSection) {
        self.cur_mod = String::from(mname);
        for a in &sec.attrs {
            if a.name == "link" {
                self.check_link_attr(a);
            }
        }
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
                    self.check_macro_decl_validation(mname, &m, &sec.attrs);
                    if let Some(ref recv_ty) = m.receiver_type {
                        let rtid = self.resolve_type(recv_ty);
                        self.check_receiver_method_and_operator_rules(
                            rtid, &m.name, &m.attrs, m.span,
                        );
                        let vis = visibility_of(&m.attrs, &[]);
                        if vis != Visibility::Public {
                            self.method_vis.insert(
                                (rtid, m.name.clone()),
                                (String::from(mname), vis, self.cur_unit_idx),
                            );
                        }
                        self.try_register_macro_operator_fn(mname, &m, &sec.attrs);
                        for a in &m.attrs {
                            if matches!(a.name.as_str(), "operator" | "operator_s" | "operator_r")
                                && let Some(op_str) = a.args.first().and_then(|e| match &e.kind {
                                    crate::c3::ast::ExprKind::StringLit(b) => {
                                        core::str::from_utf8(b).ok()
                                    }
                                    _ => None,
                                })
                                && let Some(ok) = parse_operator_kind(op_str, m.params.len())
                            {
                                if a.name != "operator_r" {
                                    self.macro_operators
                                        .entry((rtid, ok, false))
                                        .or_default()
                                        .push((String::from(mname), self.cur_unit_idx, m.clone()));
                                }
                                if matches!(a.name.as_str(), "operator_s" | "operator_r") {
                                    self.macro_operators
                                        .entry((rtid, ok, true))
                                        .or_default()
                                        .push((String::from(mname), self.cur_unit_idx, m.clone()));
                                }
                            }
                        }
                        self.macro_methods.insert(
                            (rtid, m.name.clone()),
                            (String::from(mname), self.cur_unit_idx, m),
                        );
                    } else if has_attr(&m.attrs, "if") {
                        self.register_free_macro(mname, m, &sec.attrs);
                    }
                }
                TopDecl::GlobalVar(gv) => {
                    let ty = gv.ty.as_ref().map_or(TypeId::INT, |t| self.resolve_type(t));
                    let gv_attrs = self.expand_attrs(&gv.attrs);
                    let is_weak = has_attr(&gv_attrs, "weak") || has_attr(&sec.attrs, "weak");
                    if !self.check_global_var_validation(mname, &gv, &gv_attrs, &sec.attrs, ty) {
                        continue;
                    }
                    let gid = GlobalId(self.globals.len() as u32);
                    let links = self.link_names(&gv_attrs, &sec.attrs);
                    if !links.is_empty() {
                        self.global_links.insert(gid, links);
                    }
                    let is_exported = self.is_export(&gv_attrs, &sec.attrs);
                    let vis = visibility_of(&gv_attrs, &sec.attrs);
                    let is_tu_public = vis == Visibility::Public
                        && (is_weak || !self.unit_is_stdlib(self.cur_unit_idx))
                        && !self.generic_inst_mods.contains(mname);
                    let ext_only = self
                        .unit_external_only
                        .get(self.cur_unit_idx)
                        .copied()
                        .unwrap_or(false);
                    let ext_only = ext_only && !(is_weak && self.unit_is_stdlib(self.cur_unit_idx));
                    let is_extern = gv.is_extern
                        || self.in_interface()
                        || (ext_only && (is_exported || is_tu_public));
                    let section = self.eval_attr_string(&gv_attrs, "section");
                    let link_name = self.explicit_link_name(&gv_attrs).unwrap_or_else(|| {
                        if gv.is_extern {
                            gv.name.clone()
                        } else if is_exported {
                            self.export_extern_name(mname, &gv.name, None)
                        } else {
                            mangle_sym(mname, &gv.name)
                        }
                    });
                    self.globals.push(GlobalInfo {
                        section,
                        id: gid,
                        name: gv.name.clone(),
                        link_name,
                        ty,
                        is_const: gv.is_const,
                        is_tlocal: gv.is_tlocal,
                        is_extern,
                        is_exported: is_exported && !ext_only,
                        is_external_linkage: !ext_only && is_tu_public && !is_extern,
                        is_weak,
                        is_nostrip: has_attr(&gv_attrs, "nostrip"),
                        is_stdlib: self.unit_is_stdlib(self.cur_unit_idx),
                        qualified_name: format!("{mname}::{}", gv.name),
                        source_file: self.cur_unit_idx as u32,
                        local: None,
                        artificial: false,
                        const_init: None,
                    });
                    let gtags = self.tags_in(mname, &gv_attrs);
                    if !gtags.is_empty() {
                        self.global_tags.insert(gid, gtags);
                    }
                    self.global_inits.push(None);
                    self.record_vis(mname, &gv.name, &gv_attrs, &sec.attrs);
                    let prev_replaced = if vis != Visibility::Local {
                        self.modules
                            .get(mname)
                            .and_then(|ms| ms.globals.get(&gv.name).copied())
                    } else {
                        None
                    };
                    if let Some(prev_gid) = prev_replaced {
                        self.globals[prev_gid.0 as usize].is_external_linkage = false;
                        self.globals[prev_gid.0 as usize].is_exported = false;
                        self.globals[prev_gid.0 as usize].link_name =
                            format!("__weak_replaced_g_{}", prev_gid.0);
                    }
                    let mscope = self.modules.get_mut(mname).unwrap();
                    if vis == Visibility::Local {
                        mscope
                            .local_globals
                            .insert((self.cur_unit_idx, gv.name.clone()), gid);
                        mscope.globals.entry(gv.name.clone()).or_insert(gid);
                    } else {
                        mscope.globals.insert(gv.name.clone(), gid);
                    }
                    if has_attr(&gv_attrs, "builtin") {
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
                    if f.body.is_none() && !f.is_extern && !self.in_interface() {
                        self.err(
                            f.name_span,
                            "Expected a function body, if you want to declare an extern function use 'extern' or place it in an .c3i file.",
                        );
                    }
                    self.register_fn_sig(mname, f, &sec.attrs);
                }
                _ => {}
            }
        }
    }

    fn try_register_macro_operator_fn(
        &mut self,
        mname: &str,
        m: &MacroDecl,
        sec_attrs: &[Attribute],
    ) {
        let Some(ref recv_ty) = m.receiver_type else {
            return;
        };
        let has_op_attr = m
            .attrs
            .iter()
            .any(|a| matches!(a.name.as_str(), "operator" | "operator_s" | "operator_r"));
        if !has_op_attr || m.body_param.is_some() || m.is_variadic {
            return;
        }
        let mut fn_params = Vec::with_capacity(m.params.len());
        for (pi, mp) in m.params.iter().enumerate() {
            if !matches!(
                mp.kind,
                crate::c3::ast::MacroParamKind::Normal | crate::c3::ast::MacroParamKind::Ref
            ) || mp.is_vararg_typed
            {
                return;
            }
            let is_ref = matches!(mp.kind, crate::c3::ast::MacroParamKind::Ref);
            let pty = if let Some(ref t) = mp.ty {
                Some(t.clone())
            } else if pi == 0 {
                None
            } else {
                // Untyped non-self param cannot be lowered to a monomorphic fn without knowing its type.
                return;
            };
            fn_params.push(crate::c3::ast::Param {
                ty: pty,
                name: Some(mp.name.clone()),
                is_ref,
                is_vararg_typed: false,
                is_vararg_untyped: false,
                attrs: Vec::new(),
                default: mp.default.clone(),
                span: mp.span,
            });
        }
        let ret = if let Some(ref rt) = m.ret {
            rt.clone()
        } else {
            let is_eq = m.attrs.iter().any(|a| {
                matches!(a.name.as_str(), "operator" | "operator_s" | "operator_r")
                    && a.args.first().is_some_and(|e| {
                        matches!(
                            &e.kind,
                            crate::c3::ast::ExprKind::StringLit(b) if b == b"==" || b == b"!="
                        )
                    })
            });
            if is_eq {
                TypeExpr {
                    kind: crate::c3::ast::TypeExprKind::Prim(crate::c3::ast::PrimType::Bool),
                    span: m.span,
                }
            } else {
                return;
            }
        };
        let synth = FnDecl {
            name: format!("__macop_{}", m.name),
            name_span: m.span,
            receiver_type: Some(recv_ty.clone()),
            generic_params: Vec::new(),
            ret,
            params: fn_params,
            is_variadic: false,
            is_extern: false,
            attrs: m.attrs.clone(),
            contracts: Vec::new(),
            doc_contracts: None,
            ref_params: Vec::new(),
            body: Some(m.body.clone()),
            span: m.span,
        };
        self.register_fn_sig(mname, synth, sec_attrs);
    }

    /// The priority of the `@init` or `@finalizer` attribute `name`; None for
    /// 65535, the default, which an unprioritized constructor also has.
    fn xtor_priority(&mut self, attrs: &[Attribute], name: &str) -> Option<Option<u32>> {
        has_attr(attrs, name).then_some(())?;
        let prio = self
            .eval_attr_int(attrs, name)
            .and_then(|v| u32::try_from(v).ok());
        Some(prio.filter(|&p| p != 65535))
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
            let inout_mode = p
                .name
                .as_deref()
                .and_then(|pn| {
                    f.doc_contracts
                        .as_ref()
                        .and_then(|dc| dc.params.iter().find(|cp| cp.name == pn).map(|cp| cp.mode))
                })
                .unwrap_or(crate::c3::ast::ParamInOutMode::Any);
            params.push(FnParamSig {
                name: p.name.clone(),
                ty: pty,
                default: p.default.clone(),
                vararg_elem,
                is_vararg_untyped: p.is_vararg_untyped,
                inout_mode,
            });
        }

        let ext_only = self
            .unit_external_only
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false);
        let f_attrs = self.expand_attrs(&f.attrs);
        let is_weak = has_attr(&f_attrs, "weak") || has_attr(sec_attrs, "weak");
        let ext_only = ext_only && !(is_weak && self.unit_is_stdlib(self.cur_unit_idx));
        let is_exported = self.is_export(&f_attrs, sec_attrs);
        let vis = visibility_of(&f_attrs, sec_attrs);
        let is_tu_public = vis == Visibility::Public
            && (is_weak || !self.unit_is_stdlib(self.cur_unit_idx))
            && !self.generic_inst_mods.contains(mname);
        let is_extern_effective =
            f.is_extern || f.body.is_none() || (ext_only && (is_exported || is_tu_public));
        let is_noreturn = has_attr(&f_attrs, "noreturn");
        let is_test = (has_attr(&f_attrs, "test")
            || (has_attr(sec_attrs, "test")
                && receiver.is_none()
                && params.is_empty()
                && !is_extern_effective
                && !has_attr(&f_attrs, "private")
                && !has_attr(&f_attrs, "local")
                && (ret == TypeId::VOID || self.types.unwrap_optional(ret) == TypeId::VOID)))
            && !ext_only;
        let (init_priority, finalizer_priority) = if ext_only {
            (None, None)
        } else {
            (
                self.xtor_priority(&f_attrs, "init"),
                self.xtor_priority(&f_attrs, "finalizer"),
            )
        };
        let is_main = receiver.is_none() && f.name == "main" && !is_extern_effective && !ext_only;

        let link_name = self.explicit_link_name(&f_attrs).unwrap_or_else(|| {
            if f.is_extern || (f.body.is_none() && !self.in_interface()) {
                f.name.clone()
            } else if is_exported {
                self.export_extern_name(mname, &f.name, receiver)
            } else if is_main {
                String::from("__c3_user_main")
            } else if let Some(recv) = receiver {
                mangle_method(mname, &self.types.type_name(recv), &f.name)
            } else {
                mangle_sym(mname, &f.name)
            }
        });

        let skip_benchtest_body = !ext_only
            && (((has_attr(&f_attrs, "test")
                || (has_attr(sec_attrs, "test") && receiver.is_none()))
                && !self.features.contains("TESTING"))
                || ((has_attr(&f_attrs, "benchmark")
                    || (has_attr(sec_attrs, "benchmark") && receiver.is_none()))
                    && !self.features.contains("BENCHMARK")));

        let is_nodiscard = has_attr(&f_attrs, "nodiscard");
        let is_maydiscard = has_attr(&f_attrs, "maydiscard");
        let opt_returns = f
            .doc_contracts
            .as_ref()
            .filter(|dc| !dc.opt_returns.is_empty())
            .map(|dc| self.resolve_doc_opt_returns(&dc.opt_returns));
        let requires: Vec<ContractClause> = f
            .contracts
            .iter()
            .filter(|c| !c.is_ensure)
            .cloned()
            .collect();
        let fid = FnId(self.fn_sigs.len() as u32);
        if let Some(ref dc) = f.doc_contracts
            && !dc.opt_returns.is_empty()
        {
            self.fn_raw_opt_returns
                .insert(fid, (String::from(mname), dc.opt_returns.clone()));
        }
        if let Some(index) = self.format_index(&f_attrs) {
            self.fn_format_attrs.insert(fid, index);
        }
        let sig = FnSig {
            is_extern: is_extern_effective,
            module: String::from(mname),
            name: f.name.clone(),
            link_name: link_name.clone(),
            params: params.clone(),
            is_variadic: f.is_variadic,
            ret,
            is_exported: is_exported && !ext_only && !skip_benchtest_body,
            is_external_linkage: !ext_only
                && is_tu_public
                && !is_extern_effective
                && !is_main
                && !skip_benchtest_body,
            is_weak,
            is_nostrip: has_attr(&f_attrs, "nostrip"),
            is_stdlib: self.unit_is_stdlib(self.cur_unit_idx),
            is_noreturn,
            is_nodiscard,
            is_maydiscard,
            is_test,
            init_priority,
            finalizer_priority,
            opt_returns,
            requires,
        };
        self.fn_sigs.push(sig);
        if let Some(recv) = receiver {
            self.check_receiver_method_and_operator_rules(recv, &f.name, &f_attrs, f.span);
        }
        self.check_fn_decl_validation(mname, &f, &f_attrs, sec_attrs, receiver, ret, &params, fid);
        let tags = self.tags_in(mname, &f_attrs);
        if !tags.is_empty() {
            self.fn_tags.insert(fid, tags);
        }
        for (pi, p) in f.params.iter().enumerate() {
            if !p.attrs.is_empty() {
                for a in &p.attrs {
                    if matches!(a.name.as_str(), "align" | "if") {
                        self.err(
                            a.span,
                            format!("'@{}' is not allowed on a parameter.", a.name),
                        );
                    }
                }
                let ptags = self.check_nested_tags(&p.attrs);
                if !ptags.is_empty() {
                    self.param_tags.insert((fid, pi), ptags);
                }
            }
        }

        if let Some(recv) = receiver {
            if !is_weak || !self.methods.contains_key(&(recv, f.name.clone())) {
                self.methods.insert((recv, f.name.clone()), fid);
            }
            if !f.name.starts_with("__macop_") {
                let order = self.method_order.entry(recv).or_default();
                if !order.contains(&f.name) {
                    order.push(f.name.clone());
                }
            }
            let vis = visibility_of(&f_attrs, &[]);
            if vis != Visibility::Public {
                self.method_vis.insert(
                    (recv, f.name.clone()),
                    (String::from(mname), vis, self.cur_unit_idx),
                );
            }
            for attr in &f_attrs {
                let is_sym = matches!(attr.name.as_str(), "operator_s" | "operator_r");
                if (attr.name == "operator" || is_sym)
                    && let Some(arg) = attr.args.first()
                    && let crate::c3::ast::ExprKind::StringLit(bytes) = &arg.kind
                    && let Ok(op_str) = core::str::from_utf8(bytes)
                    && let Some(opk) = parse_operator_kind(op_str, params.len())
                {
                    if !ext_only && !self.in_defined_probe && !is_weak {
                        let existing = if attr.name == "operator_r" {
                            self.symmetric_ops.get(&(recv, opk))
                        } else {
                            self.operators.get(&(recv, opk))
                        };
                        if let Some(existing) = existing {
                            let p1_ty = params
                                .get(1)
                                .map(|p| self.types.unwrap_inline_distinct(p.ty));
                            let dup = existing.iter().any(|&efid| {
                                let esig = &self.fn_sigs[efid.0 as usize];
                                esig.params.len() == params.len()
                                    && esig
                                        .params
                                        .get(1)
                                        .map(|p| self.types.unwrap_inline_distinct(p.ty))
                                        == p1_ty
                            });
                            if dup {
                                self.err(attr.span, "This operator is already defined.");
                            }
                        }
                    }
                    if attr.name != "operator_r" {
                        self.operators.entry((recv, opk)).or_default().push(fid);
                    }
                    if is_sym {
                        self.symmetric_ops.entry((recv, opk)).or_default().push(fid);
                    }
                }
            }
        } else {
            let skip_weak_overwrite = is_weak
                && vis != Visibility::Local
                && self
                    .modules
                    .get(mname)
                    .and_then(|m| m.fns.get(&f.name))
                    .is_some();
            if skip_weak_overwrite {
                return;
            }
            if !is_weak
                && vis != Visibility::Local
                && let Some(&(wfid, _, wcnt, _)) =
                    self.weak_fns.get(&(String::from(mname), f.name.clone()))
                && wcnt > 0
            {
                self.fn_sigs[wfid.0 as usize].is_external_linkage = false;
                self.fn_sigs[wfid.0 as usize].is_exported = false;
                self.fn_sigs[wfid.0 as usize].link_name = format!("__weak_replaced_f_{}", wfid.0);
            }
            self.record_vis(mname, &f.name, &f_attrs, sec_attrs);
            if has_attr(&f_attrs, "builtin") {
                self.modules
                    .get_mut("__prelude__")
                    .unwrap()
                    .fns
                    .insert(f.name.clone(), fid);
            }
            let mscope = self.modules.get_mut(mname).unwrap();
            if vis == Visibility::Local {
                mscope
                    .local_fns
                    .insert((self.cur_unit_idx, f.name.clone()), fid);
                mscope.fns.entry(f.name.clone()).or_insert(fid);
            } else {
                mscope.fns.insert(f.name.clone(), fid);
            }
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
        } else if !skip_benchtest_body {
            if is_main {
                let kind = classify_entry_kind(&self.types, ret, &params);
                if self.entry_fn.is_none() {
                    self.entry_fn = Some(fid);
                    self.entry_kind = kind;
                }
                if self.object_units.contains(&self.cur_unit_idx) {
                    self.facts
                        .object_entries
                        .entry(self.cur_unit_idx)
                        .or_insert((fid, kind));
                }
            }
            self.pending_fn_bodies
                .push((String::from(mname), self.cur_unit_idx, fid, f));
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
