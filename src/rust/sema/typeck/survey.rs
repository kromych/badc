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
        for i in 0..self.trait_impls.len() {
            errors.extend(self.check_impl_items(i));
        }
        errors.extend(self.check_bounds_of_declarations(|_, _| true));
        self.show("DECL", "", errors);
        for (def, _) in self.all_bodies() {
            let name = self.item_name(def).0;
            let id = self.def_id(def);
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
