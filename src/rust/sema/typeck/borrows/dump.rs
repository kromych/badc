//! Shows what the check of a body works with. `BADC_BORROWS_DUMP=<name>` is for the functions whose
//! paths end with the name, and `BADC_BORROWS_PAIRS=1` for errors about lifetimes.

use super::super::flow::Event;
use super::Borrows;
use super::closures::{Order, Scheme};
use super::lives::Life;
use super::solve::Solver;

impl Borrows<'_, '_> {
    /// What the body of the closure `id` demands.
    pub(super) fn dump_scheme(&self, id: u32, scheme: &Scheme, general: &[bool], order: &Order) {
        if std::env::var_os("BADC_BORROWS_PAIRS").is_some() {
            std::eprintln!("borrows: SCHEME {id} {scheme:?} general {general:?} {order:?}");
        }
    }

    /// The flows that make `longer` have to outlive `shorter`.
    pub(super) fn dump_pair(&self, solver: &mut Solver<'_>, longer: Life, shorter: Life) {
        if std::env::var_os("BADC_BORROWS_PAIRS").is_none() {
            return;
        }
        let of = |l: Life| std::format!("{l:?} {:?}", self.lives.origins[l.index()]);
        std::eprintln!("borrows: PAIR {} -> {}", of(longer), of(shorter));
        for f in solver.way(longer, shorter) {
            let f = &self.lives.flows[f as usize];
            let at = self.cx.sema.sources.place(f.cause.span).unwrap_or_default();
            let (longer, shorter) = (of(f.longer), of(f.shorter));
            std::eprintln!("    {longer} -> {shorter} {at} {:?}", f.cause.why);
        }
    }

    pub(super) fn dump(&mut self, solver: &Solver<'_>) {
        let name = self
            .def
            .map(|d| self.cx.sema.path_of(d))
            .unwrap_or_default();
        let Ok(wanted) = std::env::var("BADC_BORROWS_DUMP") else {
            return;
        };
        if !name.ends_with(&wanted) {
            return;
        }
        std::eprintln!(
            "== {name}, points {}+{}",
            solver.graph.start,
            solver.graph.len
        );
        for i in 0..solver.graph.len {
            let node = &solver.flow.nodes[(i + solver.graph.start) as usize];
            let next: std::vec::Vec<_> = solver
                .graph
                .next
                .of(i)
                .iter()
                .map(|n| n + solver.graph.start)
                .collect();
            let what = match &node.event {
                Event::Use(p, a) => {
                    std::format!("{a:?} {} {:?}", self.show_place(p), p.typed().lives)
                }
                Event::Name(p) => std::format!("Name {}", self.show_place(p)),
                Event::End(p) => std::format!("End {}", self.show_place(p)),
                Event::Drop(p) => std::format!("Drop {}", self.show_place(p)),
                Event::Relocate(p) => std::format!("Relocate {}", self.show_place(p)),
                other => std::format!("{other:?}"),
            };
            let line = self.cx.sema.sources.place(node.span).unwrap_or_default();
            std::eprintln!("  {}: {what} -> {next:?} @{line}", i + solver.graph.start);
        }
        for (i, l) in self.loans.iter().enumerate() {
            let place = l.place.clone();
            std::eprintln!(
                "  loan {i}: {} mut={} at={} {:?} {:?}",
                self.show_place(&place),
                l.mutable,
                l.at.0,
                l.active,
                l.life
            );
        }
        for f in &self.lives.flows {
            std::eprintln!("  {:?} -> {:?} at {:?}", f.longer, f.shorter, f.cause.at);
        }
        for (i, l) in self.locals.iter().enumerate() {
            if let Some(l) = l {
                std::eprintln!(
                    "  local {i} {}: {:?}",
                    self.out.locals[i].name,
                    self.lives_of(l.lives)
                );
            }
        }
        for (i, l) in self.slots.iter().enumerate() {
            std::eprintln!("  slot {i}: {:?}", self.lives_of(l.0.lives));
        }
        for h in solver.held() {
            std::eprintln!(
                "  held {:?} {}..{:?}",
                self.lives_of(h.lives),
                h.from.0,
                h.to.map(|p| p.0)
            );
        }
    }

    fn show_place(&self, p: &super::Place) -> std::string::String {
        let steps: std::vec::Vec<_> = p.steps.iter().map(|s| s.0).collect();
        std::format!("{:?}{steps:?}", p.root)
    }
}
