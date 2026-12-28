//! Checks the declarations and the bodies of all crates, used or not, and shows their errors
//! instead of ending with them. That is for the development of the checks: `BADC_RUST_SURVEY=1`.

use std::panic::{AssertUnwindSafe, catch_unwind};

use super::super::Sema;
use crate::rust::diag::RustError;

impl Sema {
    pub(crate) fn survey(&mut self) {
        if !self.is_surveyed {
            return;
        }
        let mut errors = self.import_errors(false);
        errors.extend(self.check_overlaps(None));
        // The library is several crates for the reference and one here.
        fn is_other(s: &Sema, mod_id: usize) -> bool {
            let library = s.core_trait_id("marker", "Sized");
            let library = library.map(|t| s.modules[s.traits[t.0 as usize].mod_id].crate_root);
            Some(s.modules[mod_id].crate_root) != library
        }
        for i in 0..self.trait_impls.len() {
            errors.extend(self.check_impl_items(i));
            let of = &self.trait_impls[i];
            errors.extend(self.safety_error(of.trait_id, &of.block));
            errors.extend(self.automatic_impl_error(i));
            if is_other(self, self.trait_impls[i].mod_id) {
                errors.extend(self.orphan_error(i));
            }
        }
        for i in 0..self.generic_impls.len() {
            if is_other(self, self.generic_impls[i].mod_id) {
                errors.extend(self.safety_error(None, &self.generic_impls[i].block));
                errors.extend(self.foreign_impl_error(i));
            }
        }
        errors.extend(self.check_inherent_overlaps(is_other));
        errors.extend(self.check_bounds_of_declarations(|_, _| true));
        self.show("DECL", "", errors);
        let lists_functions = std::env::var("BADC_RUST_SURVEY").is_ok_and(|v| v == "functions");
        for (def, _) in self.all_bodies() {
            let name = self.item_name(def).0;
            let id = self.def_id(def);
            if lists_functions {
                if let Some(f) = self.fn_decl(def) {
                    let kind = if f.is_const { "const" } else { "plain" };
                    std::eprintln!("survey: {kind} fn {}", self.path_of(id));
                }
                continue;
            }
            let start = std::time::Instant::now();
            let checked = catch_unwind(AssertUnwindSafe(|| self.body_types(id).map(|_| ())));
            let time = start.elapsed().as_micros();
            match checked {
                Ok(Ok(())) => std::eprintln!("survey: ok {time} `{name}`"),
                Ok(Err(e)) => self.show("ERR", &name, [e]),
                Err(_) => std::eprintln!("survey: PANIC `{name}`"),
            }
            let borrows = core::mem::take(&mut self.surveyed);
            self.show("BORROW", &name, borrows);
        }
        self.is_surveyed = false;
    }

    fn show(&self, what: &str, of: &str, errors: impl IntoIterator<Item = RustError>) {
        for e in errors {
            let place = self.sources.place(e.span).unwrap_or_default();
            let line = self.sources.line(e.span).unwrap_or_default();
            let line = line.trim();
            std::eprintln!("survey: {what} `{of}` {place}: {} | {line}", e.message);
        }
    }
}
