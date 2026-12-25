//! The program entry.

use super::derive::{block_of, call_expr, path_expr, path_ty};
use super::*;

impl Sema {
    /// Make a function that passes `main` to `lang_start` the entry: `main` may return any type
    /// that implements `Termination`. An exported `main` is the entry itself. Tests that return a
    /// value are started the same way.
    pub(super) fn declare_entry(&mut self) {
        for i in 0..self.tests.len() {
            let test = self.tests[i].fn_id;
            if self.fn_sigs[test.0 as usize].ret != TY_UNIT {
                self.tests[i].fn_id = self.started_by_library(test);
            }
        }
        let Some(&main) = self.modules[0].fns.get("main") else {
            return;
        };
        let sig = &self.fn_sigs[main.0 as usize];
        self.entry_fn = if self.config.test_mode || sig.head.link_name.is_exported() {
            Some(main)
        } else if sig.params.is_empty() {
            Some(self.started_by_library(main))
        } else {
            None
        };
    }

    /// `fn() -> i32 { lang_start(f) }`
    fn started_by_library(&mut self, f: FnId) -> FnId {
        let Some(pending) = self.pending_fns.iter().find(|pf| pf.fn_id == f) else {
            return f;
        };
        let (mod_id, span) = (pending.mod_id, pending.decl.span);
        let name = pending.decl.name.clone();
        let sig = &self.fn_sigs[f.0 as usize];
        let (ret, opaque) = (sig.ret, sig.is_rpit);
        let termination = ["", "core", "process", "Termination"].map(String::from);
        let termination = self.resolve_trait_path(&termination, 0);
        if !opaque && !termination.is_some_and(|t| self.type_implements_trait(ret, t)) {
            let ret = self.types.type_name(ret);
            let message = format!("`{name}` has invalid return type `{ret}`");
            self.errors.push(RustError::new(Phase::Sema, span, message));
            return f;
        }
        let mut start = path_expr(&["", "core", "rt", "lang_start"]);
        let mut argument = path_expr(&["self", &name]);
        (start.span, argument.span) = (span, span);
        let mut call = call_expr(start, vec![argument]);
        call.span = span;
        let decl = FnDecl {
            name_span: span,
            name: format!("start_{name}"),
            generics: Vec::new(),
            where_clause: Vec::new(),
            where_assoc_bounds: Vec::new(),
            where_trait_bounds: Vec::new(),
            is_unsafe: false,
            is_const: false,
            abi: None,
            params: alloc::rc::Rc::new([]),
            is_variadic: false,
            ret: Some(path_ty(&["i32"])),
            body: Some(Rc::new(block_of(Vec::new(), Some(call)))),
            span,
            unstable: None,
        };
        let entry = self.reserve_fn(mod_id, None, &decl, &[]);
        self.fn_sigs[entry.0 as usize].ret = TY_I32;
        entry
    }
}
