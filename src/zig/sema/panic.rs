//! The panic handler: `@panic` and the run-time safety checks call the
//! functions of `std.builtin.panic`, which Zig requires to be complete. It
//! is the root file's `panic` when the root declares one and otherwise
//! `std.debug.FullPanic(std.debug.defaultPanic)`; for the bundled `std`,
//! whose `defaultPanic` prints the message and aborts, the module's own
//! panic function stands in for the latter.

use alloc::format;

use crate::zig::hir::PanicFn;
use crate::zig::span::Span;
use crate::zig::types::{ContainerId, FileId, TypeId};

use super::{CallSite, DeclBinding, FnTemplateKey, Sema};

impl Sema {
    /// The namespace of `std.builtin.panic` when the root file declares
    /// `panic` or `std` is Zig's own: on the first call each of its
    /// functions is looked up, and those of fixed parameters instantiated.
    pub(crate) fn panic_namespace(&mut self) -> Option<ContainerId> {
        if let Some(ns) = self.panic_ns {
            return ns;
        }
        self.panic_ns = Some(None);
        let root = self.root_file();
        let root_cid = self.ensure_file_container(root);
        if !self.config.upstream_std && !self.container_has_pub_decl(root_cid, "panic") {
            return None;
        }
        let ns = self.std_builtin_panic().or_else(|| {
            let binding = self.resolve_container_decl(root_cid, "panic")?;
            self.binding_container(&binding)
        })?;
        self.panic_ns = Some(Some(ns));
        for kind in PanicFn::ALL {
            let Some(key) = self.panic_member(ns, kind) else {
                break;
            };
            let site = CallSite::root(root, Span::DUMMY);
            if !kind.is_generic()
                && let Some(fid) = self.instantiate_concrete(&key, site)
            {
                self.panic_handlers.fns.insert(kind, fid);
            }
        }
        Some(ns)
    }

    /// Instantiates the generic function `kind` of the panic namespace for
    /// operands of `ty`.
    pub(crate) fn generic_panic(&mut self, kind: PanicFn, ty: TypeId) {
        let Some(ns) = self.panic_namespace() else {
            return;
        };
        if self.panic_handlers.generic.contains_key(&(kind, ty)) {
            return;
        }
        let site = CallSite::root(self.root_file(), Span::DUMMY);
        if let Some(key) = self.panic_member(ns, kind)
            && let Some(fid) = self.instantiate_fn(&key, &[(ty, None), (ty, None)], site)
        {
            self.panic_handlers.generic.insert((kind, ty), fid);
        }
    }

    fn root_file(&self) -> FileId {
        (self.config.named_modules.get("root").copied()).unwrap_or(FileId(0))
    }

    /// `std.builtin.panic`, when the `std` module declares it.
    fn std_builtin_panic(&mut self) -> Option<ContainerId> {
        let std = self.config.named_modules.get("std").copied()?;
        let std_cid = self.ensure_file_container(std);
        if !self.container_has_decl(std_cid, "builtin") {
            return None;
        }
        let binding = self.resolve_container_decl(std_cid, "builtin")?;
        let builtin = self.binding_container(&binding)?;
        if !self.container_has_decl(builtin, "panic") {
            return None;
        }
        let binding = self.resolve_container_decl(builtin, "panic")?;
        self.binding_container(&binding)
    }

    pub(super) fn binding_container(&self, binding: &DeclBinding) -> Option<ContainerId> {
        let DeclBinding::Comptime(tc) = binding else {
            return None;
        };
        self.types.container_id_of(tc.val.as_type()?)
    }

    /// The function `kind` of the panic namespace `ns`; Zig's error where
    /// the namespace lacks it.
    fn panic_member(&mut self, ns: ContainerId, kind: PanicFn) -> Option<FnTemplateKey> {
        let name = kind.name();
        let key = match self.container_has_decl(ns, name) {
            true => self.resolve_container_decl(ns, name),
            false => None,
        };
        let key = key
            .as_ref()
            .and_then(|b| b.fn_template(&self.types))
            .cloned();
        if key.is_none() {
            let root = self.root_file();
            let root_cid = self.ensure_file_container(root);
            let decl = self.containers[root_cid.0 as usize].decls_by_name["panic"].0;
            let span = self.files[root.0 as usize].ast.decl(decl).span;
            self.err(root, span, format!("std.builtin.panic missing {name}"));
        }
        key
    }
}
