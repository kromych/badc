//! What the type of a function says about its calls, apart from the parameters and the result.

use alloc::format;
use alloc::string::String;

use crate::badc_codegen::target::{CallConv, Target};

/// A calling convention, by its name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Abi(u8);

/// The targets of a calling convention.
#[derive(Clone, Copy)]
enum On {
    Every,
    X8664,
    /// Those of Windows, where it is that of C.
    Windows,
    NotWasm,
    Never,
}

/// The names, that of Rust functions first, whether it is one of C functions, and the targets.
const NAMES: [(&str, bool, On); 37] = [
    ("Rust", false, On::Every),
    ("C", true, On::Every),
    ("C-unwind", true, On::Every),
    ("system", true, On::Every),
    ("system-unwind", true, On::Every),
    ("cdecl", true, On::Every),
    ("cdecl-unwind", true, On::Every),
    ("stdcall", true, On::Windows),
    ("stdcall-unwind", true, On::Windows),
    ("fastcall", true, On::Windows),
    ("fastcall-unwind", true, On::Windows),
    ("thiscall", true, On::Never),
    ("thiscall-unwind", true, On::Never),
    ("vectorcall", true, On::X8664),
    ("vectorcall-unwind", true, On::X8664),
    ("win64", true, On::X8664),
    ("win64-unwind", true, On::X8664),
    ("sysv64", true, On::X8664),
    ("sysv64-unwind", true, On::X8664),
    ("aapcs", true, On::Never),
    ("aapcs-unwind", true, On::Never),
    ("efiapi", true, On::NotWasm),
    ("rust-call", false, On::Every),
    ("rust-cold", false, On::Every),
    ("rust-intrinsic", false, On::Every),
    ("rust-preserve-none", false, On::Every),
    ("unadjusted", false, On::Every),
    ("custom", false, On::Every),
    ("x86-interrupt", false, On::X8664),
    ("avr-interrupt", false, On::Never),
    ("avr-non-blocking-interrupt", false, On::Never),
    ("msp430-interrupt", false, On::Never),
    ("riscv-interrupt-m", false, On::Never),
    ("riscv-interrupt-s", false, On::Never),
    ("ptx-kernel", false, On::Never),
    ("gpu-kernel", false, On::Never),
    ("C-cmse-nonsecure-call", false, On::Never),
];

impl Abi {
    pub const RUST: Self = Self(0);
    /// That of `extern fn` without a name.
    pub const C: Self = Self(1);

    pub fn named(name: &str) -> Option<Self> {
        let at = NAMES.iter().position(|(n, ..)| *n == name)?;
        Some(Self(at as u8))
    }

    pub fn name(self) -> &'static str {
        NAMES[usize::from(self.0)].0
    }

    pub fn is_c(self) -> bool {
        NAMES[usize::from(self.0)].1
    }

    /// Whether this is an ABI of Rust functions. The language leaves to the compiler how they
    /// get their arguments.
    pub fn is_rust(self) -> bool {
        matches!(
            self.name(),
            "Rust" | "rust-call" | "rust-cold" | "rust-preserve-none"
        )
    }

    /// Whether a function of an `extern` block with this ABI can have variable arguments
    /// (Reference, `items.extern.variadic.conventions`).
    pub fn has_variadic(self) -> bool {
        let name = self.name();
        matches!(
            name.strip_suffix("-unwind").unwrap_or(name),
            "aapcs" | "C" | "cdecl" | "efiapi" | "system" | "sysv64" | "win64"
        )
    }

    /// Whether a panic goes on in the caller of a function with this ABI. At the others it ends
    /// the program.
    pub fn unwinds(self) -> bool {
        self.is_rust() || self.name().ends_with("-unwind")
    }

    pub(crate) fn is_supported(self, target: Target) -> bool {
        match NAMES[usize::from(self.0)].2 {
            On::Every => true,
            On::X8664 => target.is_x86_64(),
            On::Windows => target.is_windows(),
            On::NotWasm => !target.is_wasm(),
            On::Never => false,
        }
    }

    /// The convention of the calls. Two of x86-64 do not depend on the target.
    pub(crate) fn conv(self) -> CallConv {
        match self.name() {
            "sysv64" | "sysv64-unwind" => CallConv::SysV,
            "win64" | "win64-unwind" | "efiapi" => CallConv::Ms,
            _ => CallConv::Target,
        }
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
    /// Whether the traits `Fn`, `FnMut`, and `FnOnce` hold for the functions: for all that are
    /// safe, whatever their ABI. A list of parameters says nothing about variable arguments.
    pub fn has_fn_traits(self) -> bool {
        !self.is_unsafe && !self.is_variadic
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
