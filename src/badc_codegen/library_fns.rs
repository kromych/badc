//! Calls of C library functions that the code generator has instructions for,
//! or the value of for constant arguments.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{CallOperands, FunctionSsa, Inst, ValueId};
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::program::Program;
use crate::badc_codegen::types::{is_float_ty, is_floating_scalar};

/// A library function whose calls can be replaced (C17 7.1.4p1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryFn {
    Memcpy,
    Memmove,
    Memset,
    Memcmp,
    Bcmp,
    Strlen,
    Malloc,
    Calloc,
    Free,
    Abs,
    Math(MathFn),
}

/// A function of `<math.h>` whose value depends on its arguments alone (C17 7.12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MathFn {
    name: &'static str,
    /// The name of the function for `double`.
    pub base: &'static str,
    /// Its arguments and its value are of type `float`.
    pub is_f32: bool,
}

macro_rules! library_fns {
    ($($other:ident)+; $($base:literal)+) => {
        &[
            $(Self::$other,)+
            $(
                Self::Math(MathFn { name: $base, base: $base, is_f32: false }),
                Self::Math(MathFn { name: concat!($base, "f"), base: $base, is_f32: true }),
            )+
        ]
    };
}

impl LibraryFn {
    pub const ALL: &'static [Self] = library_fns!(
        Memcpy Memmove Memset Memcmp Bcmp Strlen Malloc Calloc Free Abs;
        "acos" "acosh" "asin" "asinh" "atan" "atan2" "atanh" "cbrt" "cos" "cosh" "erf" "erfc"
        "exp" "exp2" "expm1" "fabs" "log" "log10" "log1p" "log2" "pow" "sin" "sinh" "sqrt" "tan"
        "tanh" "tgamma"
    );

    pub fn name(self) -> &'static str {
        match self {
            Self::Memcpy => "memcpy",
            Self::Memmove => "memmove",
            Self::Memset => "memset",
            Self::Memcmp => "memcmp",
            Self::Bcmp => "bcmp",
            Self::Strlen => "strlen",
            Self::Malloc => "malloc",
            Self::Calloc => "calloc",
            Self::Free => "free",
            Self::Abs => "abs",
            Self::Math(f) => f.name,
        }
    }

    /// Whether the function writes a size of bytes, its third argument, at its first one.
    pub(crate) fn fills_memory(self) -> bool {
        matches!(self, Self::Memcpy | Self::Memmove | Self::Memset)
    }

    /// Whether `call` passes and takes numbers of the types that the function has. As with gcc and
    /// clang, one of another type is a call of a function that the program defines itself.
    fn has_type_of(self, call: &CallOperands) -> bool {
        let (arity, width) = match self {
            Self::Memcpy | Self::Memmove | Self::Memset | Self::Memcmp | Self::Bcmp => (3, None),
            Self::Calloc => (2, None),
            Self::Strlen | Self::Malloc | Self::Free | Self::Abs => (1, None),
            Self::Math(f) => (
                if matches!(f.base, "atan2" | "pow") {
                    2
                } else {
                    1
                },
                Some(if f.is_f32 { 4 } else { 8 }),
            ),
        };
        if self == Self::Abs && call.arg_widths.bytes(0) != 4 {
            return false;
        }
        let result = call.ret_type_tag.filter(|&tag| is_floating_scalar(tag));
        call.args.len() == arity
            && call.fp_return == width.is_some()
            && call.ret_agg.is_none()
            && call.arg_aggs.iter().all(Option::is_none)
            && result.is_none_or(|tag| is_float_ty(tag) == (width == Some(4)))
            && (0..arity).all(|i| {
                call.fp_arg_mask.has(i) == width.is_some()
                    && width.is_none_or(|bytes| call.arg_widths.bytes(i) == bytes)
            })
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
        let named = |name: &str| LibraryFn::ALL.iter().copied().find(|f| f.name() == name);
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
        let is_library =
            self.reserved.contains(&callee) || call.args.first().is_some_and(is_builtin);
        (is_library && callee.has_type_of(call)).then_some((callee, &call.args))
    }
}
