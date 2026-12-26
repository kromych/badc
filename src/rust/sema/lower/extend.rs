//! The temporaries and the variables that a `let` extends: they live as long as its variables.

use super::*;

impl Lowerer<'_> {
    /// Notes what the declaration `l` extends, and returns how long its variables live.
    pub(super) fn extends(&mut self, l: &LetStmt) -> Lives {
        let lives = match (l.is_super, self.extended.contains(&pat_key(&l.pat))) {
            (false, _) => Lives::Block,
            (true, true) => Lives::Extended,
            // Its initializer extends nothing.
            (true, false) => return Lives::Statement,
        };
        let types = Rc::clone(&self.types);
        let extended = &mut self.extended;
        types.extended_by_let(self.sema, l, &mut |key| {
            extended.insert(key);
        });
        lives
    }
}
