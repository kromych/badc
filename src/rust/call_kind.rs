//! What the type of a function says about its calls, apart from the parameters and the result.

use alloc::format;
use alloc::string::String;

/// A calling convention, by its name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Abi(u8);

/// The names, that of Rust functions first, and whether it is one of C functions.
const NAMES: [(&str, bool); 37] = [
    ("Rust", false),
    ("C", true),
    ("C-unwind", true),
    ("system", true),
    ("system-unwind", true),
    ("cdecl", true),
    ("cdecl-unwind", true),
    ("stdcall", true),
    ("stdcall-unwind", true),
    ("fastcall", true),
    ("fastcall-unwind", true),
    ("thiscall", true),
    ("thiscall-unwind", true),
    ("vectorcall", true),
    ("vectorcall-unwind", true),
    ("win64", true),
    ("win64-unwind", true),
    ("sysv64", true),
    ("sysv64-unwind", true),
    ("aapcs", true),
    ("aapcs-unwind", true),
    ("efiapi", true),
    ("rust-call", false),
    ("rust-cold", false),
    ("rust-intrinsic", false),
    ("rust-preserve-none", false),
    ("unadjusted", false),
    ("custom", false),
    ("x86-interrupt", false),
    ("avr-interrupt", false),
    ("avr-non-blocking-interrupt", false),
    ("msp430-interrupt", false),
    ("riscv-interrupt-m", false),
    ("riscv-interrupt-s", false),
    ("ptx-kernel", false),
    ("gpu-kernel", false),
    ("C-cmse-nonsecure-call", false),
];

impl Abi {
    pub const RUST: Self = Self(0);
    /// That of `extern fn` without a name.
    pub const C: Self = Self(1);

    pub fn named(name: &str) -> Option<Self> {
        let at = NAMES.iter().position(|(n, _)| *n == name)?;
        Some(Self(at as u8))
    }

    pub fn name(self) -> &'static str {
        NAMES[usize::from(self.0)].0
    }

    pub fn is_c(self) -> bool {
        NAMES[usize::from(self.0)].1
    }
}

impl core::fmt::Debug for Abi {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.name())
    }
}

/// How a function is called. Functions that differ in it have different types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CallKind {
    pub abi: Abi,
    pub is_unsafe: bool,
    /// Whether a call can have more arguments than the function has parameters.
    pub is_variadic: bool,
}

impl CallKind {
    /// Whether the traits `Fn`, `FnMut`, and `FnOnce` hold for the functions.
    pub fn has_fn_traits(self) -> bool {
        self == Self::default()
    }

    /// The type of the functions with these parameters and this result.
    pub fn show(self, mut params: String, ret: Option<String>) -> String {
        if self.is_variadic {
            params += if params.is_empty() { "..." } else { ", ..." };
        }
        let safety = if self.is_unsafe { "unsafe " } else { "" };
        let abi = match self.abi {
            Abi::RUST => String::new(),
            abi => format!("extern \"{}\" ", abi.name()),
        };
        let ret = ret.map_or_else(String::new, |ret| format!(" -> {ret}"));
        format!("{safety}{abi}fn({params}){ret}")
    }
}
