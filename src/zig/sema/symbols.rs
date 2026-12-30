//! The symbols `@export` and `@extern` name, with the binding, visibility,
//! and section their options give, as Zig's `resolveExportOptions` and
//! `resolveExternOptions` read them.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;

use crate::badc_codegen::mach_o_name::MachOSection;
use crate::badc_codegen::target::BinaryFormat;
use crate::zig::ast::{ExprId, LinkageKind, PtrSize};
use crate::zig::hir::{
    ExternFnId, GlobalId, HirExportAlias, HirExportTarget, HirExternFn, HirGlobal, HirGlobalInit,
    HirSymbolOptions, HirVisibility,
};
use crate::zig::span::Span;
use crate::zig::types::*;

use super::Sema;
use super::comptime_val::*;
use super::eval::EvalEnv;

impl Sema {
    /// The string field `name` of the options `opts`; `None` when it is null.
    fn option_string(&mut self, opts: &TypedComptime, name: &str) -> Option<String> {
        let v = self.option_field(opts, name)?;
        let v = match (v.val, self.types.get(v.ty)) {
            (ComptimeVal::Optional(Some(b)), TypeKind::Optional(ty)) => TypedComptime::new(*ty, *b),
            (ComptimeVal::Optional(None) | ComptimeVal::Null, _) => return None,
            (val, _) => TypedComptime::new(v.ty, val),
        };
        String::from_utf8(v.as_bytes(&self.heap, &self.types)?).ok()
    }

    fn option_bool(&mut self, opts: &TypedComptime, name: &str) -> bool {
        let v = self.option_field(opts, name).map(|v| v.val);
        matches!(v, Some(ComptimeVal::Bool(true)))
    }

    /// The binding and visibility the options `opts` give; `None` after an
    /// error.
    fn symbol_options(
        &mut self,
        file: FileId,
        span: Span,
        opts: &TypedComptime,
    ) -> Option<HirSymbolOptions> {
        let mut sym = HirSymbolOptions::default();
        if let Some(l) = self.option_field(opts, "linkage") {
            let tags = [("strong", false), ("weak", true)];
            sym.weak = self.option_tag(file, span, &l, ("GlobalLinkage", &tags))?;
        }
        if let Some(v) = self.option_field(opts, "visibility") {
            use HirVisibility::*;
            let tags = [
                ("default", Default),
                ("hidden", Hidden),
                ("protected", Protected),
            ];
            sym.visibility = self.option_tag(file, span, &v, ("SymbolVisibility", &tags))?;
        }
        Some(sym)
    }

    /// The section `name` in the target's spelling, for code when `code`: on
    /// Mach-O, a name with a comma is a section specifier. `None` after an
    /// error.
    fn symbol_section(
        &mut self,
        (file, span): (FileId, Span),
        name: String,
        code: bool,
    ) -> Option<String> {
        if self.config.target.binary_format() != BinaryFormat::MachO || !name.contains(',') {
            return Some(name);
        }
        let placed = MachOSection::parse(&name)
            .map_err(|why| format!("mach-o section specifier {why}"))
            .and_then(|spec| spec.elf_form(code).map(|_| spec.to_string()));
        placed.map_err(|msg| self.err(file, span, msg)).ok()
    }

    /// The section `linksection(e)` names on a function when `code`, or a
    /// variable; `None` after an error.
    pub(crate) fn link_section(
        &mut self,
        (file, cid): (FileId, ContainerId),
        env: &EvalEnv,
        e: ExprId,
        code: bool,
    ) -> Option<String> {
        let span = self.files[file.0 as usize].ast.expr(e).span;
        let ty = self.types.intern_slice(TypeId::U8, true, None);
        let cp = self.checkpoint();
        let cv = self.eval_comptime_expr(file, cid, env, e, Some(ty));
        let cv = cv.filter(|cv| !cv.val.holds_runtime());
        let Some(bytes) = cv.and_then(|cv| cv.as_bytes(&self.heap, &self.types)) else {
            if !self.reported_since(cp) {
                let notes = vec![(span, String::from("linksection must be comptime-known"))];
                self.err_with_notes(file, span, "unable to resolve comptime value", notes);
            }
            return None;
        };
        let name = String::from_utf8_lossy(&bytes).into_owned();
        self.symbol_section((file, span), name, code)
    }

    /// Whether `v`, an optional or a pointer that allows zero, holds the
    /// address of a weak symbol defined elsewhere, which is null when no
    /// definition is linked: only the run time knows whether `v` is null.
    pub(crate) fn null_unknown(&self, v: &ComptimeVal) -> bool {
        let p = match v {
            ComptimeVal::Optional(Some(p)) => &**p,
            p => p,
        };
        match *p {
            ComptimeVal::Ptr(ComptimePtr::Global { id, .. }) => (self.hir_globals)
                .get(id.0 as usize)
                .is_some_and(|g| g.is_extern && g.sym.weak),
            ComptimeVal::Ptr(ComptimePtr::ExternFn(id)) => (self.hir_extern_fns)
                .get(id.0 as usize)
                .is_some_and(|f| f.sym.weak),
            _ => false,
        }
    }

    /// `v` as a null test reads it, its null state left to the run time
    /// when `null_unknown`.
    pub(crate) fn null_tested(&self, mut v: TypedComptime) -> TypedComptime {
        if self.null_unknown(&v.val) {
            v.val = ComptimeVal::RuntimeValue;
        }
        v
    }

    /// `@export(target, opts)`: the function or variable `target` points to
    /// takes the name `opts.name` with the binding and visibility of `opts`;
    /// one exported already keeps its name and gains `opts.name` as a
    /// further symbol. A section is the definition's, whose bytes all its
    /// names share.
    pub(crate) fn export_symbol(
        &mut self,
        file: FileId,
        span: Span,
        target: TypedComptime,
        opts: &TypedComptime,
    ) {
        let Some(name) = self.option_string(opts, "name") else {
            self.err(file, span, "@export needs a comptime-known `name`");
            return;
        };
        if name.is_empty() {
            self.err(file, span, "exported symbol name cannot be empty");
            return;
        }
        let Some(mut sym) = self.symbol_options(file, span, opts) else {
            return;
        };
        if let TypeKind::Pointer(p) = self.types.get(target.ty)
            && !self.check_symbol_type(file, span, p.child, LinkageKind::Export)
        {
            return;
        }
        let Some(export) = self.export_definition(file, span, &target.val) else {
            return;
        };
        if let Some(s) = self.option_string(opts, "section") {
            let code = matches!(export, HirExportTarget::Fn(_));
            let Some(s) = self.symbol_section((file, span), s, code) else {
                return;
            };
            sym.section = Some(s);
        }
        self.register_export(file, span, export, name, sym);
    }

    pub(super) fn export_definition(
        &mut self,
        file: FileId,
        span: Span,
        value: &ComptimeVal,
    ) -> Option<HirExportTarget> {
        Some(match value {
            ComptimeVal::Ptr(ComptimePtr::Fn(id)) | ComptimeVal::FnConcrete(id) => {
                HirExportTarget::Fn(*id)
            }
            ComptimeVal::FnTemplate(key) => {
                let id = self.instantiate_concrete(key, super::CallSite::at(file, span))?;
                HirExportTarget::Fn(id)
            }
            ComptimeVal::Ptr(ComptimePtr::Global { id, offset: 0 }) => HirExportTarget::Global(*id),
            ComptimeVal::Ptr(ComptimePtr::Slot {
                slot,
                path,
                offset: 0,
            }) if path.is_empty() && self.heap.is_const(*slot) => {
                HirExportTarget::Global(self.const_slot_global(*slot, file, span))
            }
            ComptimeVal::Ptr(ComptimePtr::Const { val, ty }) => {
                let value = TypedComptime::new(*ty, (**val).clone());
                let Some(slot) = self.const_slot(&value) else {
                    self.err(
                        file,
                        span,
                        "export target must have a runtime representation",
                    );
                    return None;
                };
                HirExportTarget::Global(self.const_slot_global(slot, file, span))
            }
            _ => {
                self.err(
                    file,
                    span,
                    "@export takes a pointer to a function or a variable",
                );
                return None;
            }
        })
    }

    pub(super) fn register_export(
        &mut self,
        file: FileId,
        span: Span,
        export: HirExportTarget,
        name: String,
        mut sym: HirSymbolOptions,
    ) {
        let (link_name, is_exported, def) = match export {
            HirExportTarget::Fn(fid) => {
                let f = &mut self.hir_fns[fid.0 as usize];
                (&mut f.link_name, &mut f.is_exported, &mut f.sym)
            }
            HirExportTarget::Global(id) => {
                let g = &mut self.hir_globals[id.0 as usize];
                g.is_anon = false;
                (&mut g.link_name, &mut g.is_exported, &mut g.sym)
            }
        };
        match (&def.section, &sym.section) {
            (Some(a), Some(b)) if a != b => {
                let msg = format!("`{name}` is exported in section `{b}`, its definition in `{a}`");
                self.err(file, span, msg);
                return;
            }
            (Some(_), None) => sym.section = def.section.clone(),
            _ => {}
        }
        if !*is_exported {
            (*link_name, *is_exported, *def) = (name, true, sym);
            return;
        }
        if *link_name == name {
            if !def.weak && !sym.weak {
                self.err(file, span, format!("exported symbol collision: {name}"));
            } else if def.weak {
                *def = sym;
            }
            return;
        }
        def.section = sym.section.take();
        let known = |a: &HirExportAlias| a.target == export && a.name == name;
        if !self.export_aliases.iter().any(known) {
            let target = export;
            self.export_aliases
                .push(HirExportAlias { target, name, sym });
        }
    }

    /// A strong export supersedes all weak exports of the name. Otherwise
    /// one weak definition supplies it. Each object's own uses remain.
    pub(super) fn select_weak_exports(&mut self) {
        let mut bound = BTreeSet::new();
        for f in &self.hir_fns {
            if f.is_exported && !f.sym.weak && !bound.insert(f.link_name.clone()) {
                self.err(
                    f.file,
                    f.span,
                    format!("exported symbol collision: {}", f.link_name),
                );
                return;
            }
        }
        for g in &self.hir_globals {
            if g.is_exported && !g.sym.weak && !bound.insert(g.link_name.clone()) {
                self.err(
                    g.file,
                    g.span,
                    format!("exported symbol collision: {}", g.link_name),
                );
                return;
            }
        }
        for a in &self.export_aliases {
            if !a.sym.weak && !bound.insert(a.name.clone()) {
                let (file, span) = match a.target {
                    HirExportTarget::Fn(id) => {
                        let f = &self.hir_fns[id.0 as usize];
                        (f.file, f.span)
                    }
                    HirExportTarget::Global(id) => {
                        let g = &self.hir_globals[id.0 as usize];
                        (g.file, g.span)
                    }
                };
                self.err(file, span, format!("exported symbol collision: {}", a.name));
                return;
            }
        }
        for f in &mut self.hir_fns {
            if f.is_exported && f.sym.weak && !bound.insert(f.link_name.clone()) {
                f.is_exported = false;
                f.sym.weak = false;
                f.link_name = format!("__zig_f{}_{}", f.id.0, f.name);
            }
        }
        for g in &mut self.hir_globals {
            if g.is_exported && g.sym.weak && !bound.insert(g.link_name.clone()) {
                g.is_exported = false;
                g.sym.weak = false;
                g.link_name = format!("__zig_g{}_{}", g.id.0, g.name);
            }
        }
        self.export_aliases
            .retain(|a| !a.sym.weak || bound.insert(a.name.clone()));
    }

    /// `@extern(ptr_ty, opts)`: a pointer to the external symbol `opts`
    /// names, as Zig's `zirBuiltinExtern` makes it. It is optional when the
    /// symbol binds weak and `ptr_ty` does not allow zero.
    pub(crate) fn extern_symbol(
        &mut self,
        (file, span): (FileId, Span),
        (ptr_ty, ty_span): (TypeId, Span),
        opts: &TypedComptime,
    ) -> Option<TypedComptime> {
        let (ptr, nullable) = match self.types.get(ptr_ty) {
            TypeKind::Pointer(p) => (Some(p.clone()), p.is_allowzero || p.size == PtrSize::C),
            TypeKind::Optional(c) => match self.types.get(*c) {
                TypeKind::Pointer(p) => (Some(p.clone()), true),
                _ => (None, true),
            },
            _ => (None, false),
        };
        let Some(ptr) = ptr.filter(|p| p.size != PtrSize::Slice) else {
            self.err(file, ty_span, "expected (optional) pointer");
            return None;
        };
        self.ensure_fields(ptr.child);
        let at = (file, ty_span);
        if self.report_extern_pointer(at, ptr_ty, (ptr.child, ptr.is_const)) {
            return None;
        }
        let name = self.option_string(opts, "name").unwrap_or_default();
        let lib = self.option_string(opts, "library_name");
        let mut sym = self.symbol_options(file, span, opts)?;
        sym.dll_import = self.option_bool(opts, "is_dll_import");
        let is_threadlocal = self.option_bool(opts, "is_thread_local");
        let reloc = self.option_field(opts, "relocation");
        let tags = [("any", false), ("pcrel", true)];
        let pcrel = match reloc {
            Some(r) => self.option_tag(file, span, &r, ("ExternOptions.Relocation", &tags))?,
            None => false,
        };
        // Each decoration names a GPU address space, and pointers here are in
        // the generic one.
        let decoration = (self.option_field(opts, "decoration")).and_then(|d| match d.val {
            ComptimeVal::Optional(Some(d)) => Some(*d),
            ComptimeVal::Optional(None) | ComptimeVal::Null => None,
            d => Some(d),
        });
        let msg = match decoration {
            _ if lib.as_deref() == Some("") => "library name cannot be empty",
            _ if name.is_empty() => "extern symbol name cannot be empty",
            _ if pcrel && sym.visibility == HirVisibility::Default => {
                "cannot require a pc-relative relocation to a symbol with default visibility"
            }
            Some(ComptimeVal::Union { field_idx: 0, .. }) => {
                "`location` decoration requires `input` or `output` address space"
            }
            Some(ComptimeVal::Union { field_idx: 1, .. }) => {
                "`flat` decoration requires `input` or `output` address space"
            }
            Some(_) => {
                "`descriptor` decoration requires `storage_buffer`, `uniform`, `constant`, or \
                 `global` address space"
            }
            None => "",
        };
        if !msg.is_empty() {
            self.err(file, span, msg);
            return None;
        }
        let weak = sym.weak;
        let target = match self.types.get(ptr.child).clone() {
            TypeKind::Fn(f) => {
                let id = match self.extern_fn_by_link.get(&name) {
                    Some(&id) => id,
                    None => {
                        let id = ExternFnId(self.hir_extern_fns.len() as u32);
                        self.hir_extern_fns.push(HirExternFn {
                            id,
                            name: name.clone(),
                            link_name: name.clone(),
                            extern_lib: lib,
                            align: ptr.align.map(u64::from),
                            sym,
                            params: f.params,
                            ret: f.ret,
                            is_varargs: f.is_varargs,
                            callconv: f.callconv,
                        });
                        self.extern_fn_by_link.insert(name, id);
                        id
                    }
                };
                ComptimePtr::ExternFn(id)
            }
            _ => {
                let key = (name.clone(), ptr.child, is_threadlocal);
                let id = match self.extern_globals.get(&key) {
                    Some(&id) => id,
                    None => {
                        let id = GlobalId(self.hir_globals.len() as u32);
                        self.hir_globals.push(HirGlobal {
                            id,
                            name: name.clone(),
                            link_name: name,
                            ty: ptr.child,
                            is_const: ptr.is_const,
                            is_threadlocal,
                            is_extern: true,
                            extern_lib: lib,
                            is_exported: false,
                            sym,
                            is_anon: false,
                            align: ptr.align.map(u64::from),
                            init: HirGlobalInit::Zero,
                            file,
                            span,
                        });
                        self.extern_globals.insert(key, id);
                        id
                    }
                };
                ComptimePtr::Global { id, offset: 0 }
            }
        };
        let ptr = ComptimeVal::Ptr(target);
        let ty = match weak && !nullable {
            true => self.types.intern_optional(ptr_ty),
            false => ptr_ty,
        };
        Some(match self.types.get(ty) {
            TypeKind::Optional(_) => {
                TypedComptime::new(ty, ComptimeVal::Optional(Some(Box::new(ptr))))
            }
            _ => TypedComptime::new(ty, ptr),
        })
    }
}
