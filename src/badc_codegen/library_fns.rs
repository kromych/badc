//! Calls of C library functions that the code generator has instructions for.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{FunctionSsa, Inst, ValueId};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::program::Program;

/// A library function whose calls can be replaced (C17 7.1.4p1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryFn {
    Memcpy,
    Memmove,
    Memset,
    Strlen,
    Malloc,
    Calloc,
    Free,
}

impl LibraryFn {
    pub const ALL: [Self; 7] = [
        Self::Memcpy,
        Self::Memmove,
        Self::Memset,
        Self::Strlen,
        Self::Malloc,
        Self::Calloc,
        Self::Free,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Memcpy => "memcpy",
            Self::Memmove => "memmove",
            Self::Memset => "memset",
            Self::Strlen => "strlen",
            Self::Malloc => "malloc",
            Self::Calloc => "calloc",
            Self::Free => "free",
        }
    }

    /// Whether the function writes a size of bytes, its third argument, at its first one.
    pub(crate) fn fills_memory(self) -> bool {
        matches!(self, Self::Memcpy | Self::Memmove | Self::Memset)
    }
}

/// What the calls of a program name: bindings of a library or imports of the unit.
#[derive(Default)]
pub(crate) struct LibraryCalls {
    bindings: BTreeMap<i64, LibraryFn>,
    imports: BTreeMap<usize, LibraryFn>,
    /// See [`Program::library_fns`].
    reserved: Vec<LibraryFn>,
}

impl LibraryCalls {
    pub(crate) fn of(program: &Program) -> Self {
        let named = |name: &str| LibraryFn::ALL.into_iter().find(|f| f.name() == name);
        let bindings = program.dylibs.iter().flat_map(|d| &d.bindings);
        let imports = program.extern_function_imports.iter();
        Self {
            bindings: (0..)
                .zip(bindings)
                .filter_map(|(i, b)| Some((i, named(&b.local_name)?)))
                .collect(),
            imports: imports
                .filter_map(|(pc, name)| Some((*pc, named(name)?)))
                .collect(),
            reserved: program.library_fns.clone(),
        }
    }

    /// The binding with this number is a call of `callee`.
    #[cfg(test)]
    pub(crate) fn binding(number: i64, callee: LibraryFn) -> Self {
        Self {
            bindings: BTreeMap::from([(number, callee)]),
            reserved: alloc::vec![callee],
            ..Self::default()
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.bindings.is_empty() && self.imports.is_empty()
    }

    /// The function that `inst` calls and the arguments, if the call can be replaced: the unit
    /// reserves the name, or the source has the `__builtin_` spelling.
    pub(crate) fn get<'f>(
        &self,
        func: &'f FunctionSsa,
        inst: &'f Inst,
    ) -> Option<(LibraryFn, &'f [ValueId])> {
        let (&callee, call) = match inst {
            Inst::CallExt { binding_idx, call } => (self.bindings.get(binding_idx)?, call),
            Inst::Call { target_pc, call } => (self.imports.get(target_pc)?, call),
            _ => return None,
        };
        let is_builtin = |v: &ValueId| matches!(&func.insts[*v as usize], Inst::Intrinsic { kind, .. } if Intrinsic::is_builtin_arg(*kind));
        (self.reserved.contains(&callee) || call.args.first().is_some_and(is_builtin))
            .then_some((callee, &call.args))
    }
}
