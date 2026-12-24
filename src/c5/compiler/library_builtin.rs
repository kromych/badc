//! The library function a builtin calls, with the prototype the builtin
//! takes where no declaration is in scope.

use alloc::vec::Vec;

use super::super::preprocessor::builtins::library_prototype;
use super::super::token::Token;
use super::Compiler;
use crate::badc_codegen::symbol::FnParams;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{ATOMIC_LIBCALLS, LONG_DOUBLE_LIBCALLS};
use crate::badc_codegen::types::{
    is_struct_value_ty, long_double_ty, plain_char_ty, pointer_to_const, unsigned_ty, void_ty,
};

impl Compiler {
    /// Whether the auto-include retry cannot declare library function `name`.
    pub(super) fn auto_include_unavailable(&self, name: &str) -> bool {
        self.nostdinc
            || self.freestanding
            || self.preprocessed
            || self.library_name_is_opaque(name)
            || super::super::headers::header_declaring(name, self.target).is_none()
    }

    /// External function `name` with its builtin's prototype, in the slot
    /// `builtin_library_symbol` names, so the unit sees no declaration.
    pub(super) fn library_function_slot(&mut self, name: &str) -> Option<usize> {
        let proto = library_prototype(name)?;
        let slot = self.resolve_symbol_named(&alloc::format!("{name}.builtin"));
        if self.symbols[slot].class == 0 {
            let (ret, params, noreturn) = self.prototype_types(proto);
            let sym = &mut self.symbols[slot];
            sym.class = Token::Fun as i64;
            sym.type_ = ret;
            sym.set_fn_params(params);
            sym.is_noreturn = noreturn;
            sym.asm_name = Some(name.into());
            sym.linkage = crate::badc_codegen::symbol::Linkage::External;
            sym.defined_here = false;
        }
        Some(slot)
    }

    /// Declare the generic `__atomic_*` functions of the libatomic runtime,
    /// through which an `_Atomic` object no instruction covers is
    /// accessed ([`crate::badc_codegen::types::AtomicAccess::Library`]), when the unit
    /// formed such a type. Each takes a slot no source name reaches; the
    /// walker finds it by [`ATOMIC_LIBCALLS`]' slot name.
    pub(super) fn declare_atomic_libcalls(&mut self) {
        let formed = core::mem::take(&mut self.atomic_types_formed);
        let complete = |ty: i64| {
            !is_struct_value_ty(ty)
                || (self
                    .structs
                    .get(crate::badc_codegen::types::struct_id_of(ty)))
                .is_some_and(|s| s.is_complete)
        };
        let library = formed.iter().any(|&ty| {
            complete(ty)
                && self.atomic_layout_of(ty).access
                    == crate::badc_codegen::types::AtomicAccess::Library
        });
        if !library && !self.atomic_generic_libcalls {
            return;
        }
        for &(name, slot_name, proto) in ATOMIC_LIBCALLS {
            let slot = self.resolve_symbol_named(slot_name);
            if self.symbols[slot].class != 0 {
                continue;
            }
            let (ret, params, _) = self.prototype_types(proto);
            let sym = &mut self.symbols[slot];
            sym.class = Token::Fun as i64;
            sym.type_ = ret;
            sym.set_fn_params(params);
            sym.asm_name = Some(name.into());
            sym.linkage = crate::badc_codegen::symbol::Linkage::External;
            sym.defined_here = false;
        }
    }

    /// Declare the routines a `long double` wider than binary64 computes
    /// through ([`LONG_DOUBLE_LIBCALLS`]), each in a slot no source name
    /// reaches; those over `__int128` only when the unit formed that type.
    pub(super) fn declare_long_double_libcalls(&mut self) {
        let kind = self.target.long_double();
        if !kind.computes_wide() {
            return;
        }
        let x87 = kind == crate::badc_codegen::target::LongDoubleKind::X87;
        let int128 = self.structs.iter().any(|s| s.name == "__int128");
        for &(tf, xf, proto) in LONG_DOUBLE_LIBCALLS {
            let slot = self.resolve_symbol_named(&alloc::format!("{tf}.libcall"));
            if self.symbols[slot].class != 0 || (!int128 && proto.contains("__int128")) {
                continue;
            }
            let (ret, params, _) = self.prototype_types(proto);
            let sym = &mut self.symbols[slot];
            sym.class = Token::Fun as i64;
            sym.type_ = ret;
            sym.set_fn_params(params);
            sym.asm_name = Some(if x87 { xf } else { tf }.into());
            sym.linkage = crate::badc_codegen::symbol::Linkage::External;
            sym.defined_here = false;
        }
    }

    pub(super) fn library_param_types(&mut self, fn_name: &str) -> Vec<i64> {
        let proto = library_prototype(fn_name).expect("a builtin's library function");
        self.prototype_types(proto).1.types
    }

    /// The return type, parameters and `_Noreturn` of `size_t(const char *)`.
    pub(super) fn prototype_types(&mut self, proto: &str) -> (i64, FnParams, bool) {
        let spaced = proto
            .replace('(', " ( ")
            .replace(')', " ) ")
            .replace(',', " , ")
            .replace('*', " * ");
        let words: Vec<&str> = spaced.split_whitespace().collect();
        let noreturn = words.first() == Some(&"_Noreturn");
        let words = &words[usize::from(noreturn)..];
        let open = words
            .iter()
            .position(|&w| w == "(")
            .expect("a parameter list");
        let ret = self.prototype_type(&words[..open]);
        let mut params = FnParams {
            prototyped: true,
            ..FnParams::default()
        };
        let list = &words[open + 1..words.len() - 1];
        for param in list.split(|&w| w == ",") {
            match param {
                ["..."] => params.variadic = true,
                ["void"] => {}
                _ => params.types.push(self.prototype_type(param)),
            }
        }
        (ret, params, noreturn)
    }

    /// A base type and its `*`s; a `const` qualifies what the next `*` points to.
    fn prototype_type(&mut self, words: &[&str]) -> i64 {
        let mut base = Vec::new();
        let mut ty = None;
        let mut pointee_const = false;
        for &w in words {
            match w {
                "const" => pointee_const = true,
                "*" => {
                    let t = match ty {
                        Some(t) => t,
                        None => self.prototype_base(&base),
                    };
                    ty = Some(if pointee_const {
                        pointer_to_const(t)
                    } else {
                        self.ptr_level(t)
                    });
                    pointee_const = false;
                }
                word => base.push(word),
            }
        }
        ty.unwrap_or_else(|| self.prototype_base(&base))
    }

    fn prototype_base(&mut self, words: &[&str]) -> i64 {
        match words.join(" ").as_str() {
            "void" | "FILE" | "struct tm" => void_ty(),
            "_Bool" => Ty::Bool as i64,
            "char" => plain_char_ty(self.lex.char_signed),
            "int" | "pid_t" => Ty::Int as i64,
            "long" => Ty::Long as i64,
            "long long" => Ty::LongLong as i64,
            "unsigned long long" => unsigned_ty(Ty::LongLong as i64),
            "__int128" => self.builtin_int128_tag(),
            "unsigned __int128" => unsigned_ty(self.builtin_int128_tag()),
            "float" => Ty::Float as i64,
            "double" => Ty::Double as i64,
            "long double" => long_double_ty(),
            "size_t" => self.size_t_ty(),
            "intmax_t" => self.intmax_t_ty(),
            "wchar_t" => self
                .prefixed_char_ty(crate::c5::lexer::StrPrefix::Wide)
                .expect("wchar_t"),
            // The platform C library's, as <wchar.h> declares it.
            "wint_t" => {
                use crate::badc_codegen::target::Target;
                match self.target {
                    Target::WindowsX64 | Target::WindowsAarch64 => unsigned_ty(Ty::Short as i64),
                    Target::LinuxX64 | Target::LinuxAarch64 => unsigned_ty(Ty::Int as i64),
                    Target::MacOSAarch64
                    | Target::Wasm32
                    | Target::Wasm32Wasi
                    | Target::Wasm64
                    | Target::Wasm64Wasi => Ty::Int as i64,
                }
            }
            "va_list" => self.va_list_param_ty(),
            other => unreachable!("no base type `{other}` in the builtin prototypes"),
        }
    }

    pub(super) fn intmax_t_ty(&self) -> i64 {
        if self.target.long_width_bytes() == 4 {
            Ty::LongLong as i64
        } else {
            Ty::Long as i64
        }
    }

    /// `__builtin_va_list` adjusted as a parameter (C99 6.7.5.3p7), leaving
    /// the array noted for a declaration in progress.
    fn va_list_param_ty(&mut self) -> i64 {
        let p = &mut self.pending;
        let size = p.typedef_base_array_size;
        let dims = core::mem::take(&mut p.typedef_base_array_dims);
        let zero_len = p.typedef_base_zero_len;
        let tag = self.builtin_va_list_tag();
        self.pending.set_base_array(size, dims, zero_len);
        if is_struct_value_ty(tag) {
            self.ptr_level(tag)
        } else {
            tag
        }
    }
}
