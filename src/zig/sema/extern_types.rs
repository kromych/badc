//! The types a function of a C calling convention takes and returns, and
//! those `@extern` points to, by Zig's `Type.validateExtern`, with the
//! notes of its `explainWhyTypeIsNotExtern`.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::zig::ast::{ContainerLayout, ExprKind, FnProto, LinkageKind, ParamType, PtrSize};
use crate::zig::span::Span;
use crate::zig::types::*;

use super::Sema;

/// Where a type appears: in a signature, as an array's element, or as the
/// type of an external symbol.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ExternPos {
    Ret,
    Param,
    Element,
    Other,
}

/// Whether a function of calling convention `cc` may take and return any
/// type, as Zig's `fnCallConvAllowsZigTypes` has it.
fn allows_zig_types(cc: CallConvKind) -> bool {
    matches!(cc, CallConvKind::Auto | CallConvKind::Inline)
}

impl Sema {
    pub(super) fn check_va_arg_type(&mut self, file: FileId, span: Span, ty: TypeId) {
        self.ensure_type_laid_out(ty);
        if let Some(notes) = self.not_extern(ty, ExternPos::Param) {
            let msg = format!(
                "cannot get `{}` from variadic argument",
                self.types.type_name(ty)
            );
            self.err_with_notes(
                file,
                span,
                &msg,
                notes.into_iter().map(|n| (span, n)).collect(),
            );
        }
    }

    /// Reports the first parameter or return type of a function of calling
    /// convention `cc` declared by `proto` that the convention does not
    /// take, as Zig's `funcCommon` and `validateResolvedFuncType` do.
    /// `params` are the types of `proto`'s run-time parameters.
    pub(crate) fn check_extern_signature(
        &mut self,
        file: FileId,
        proto: &FnProto,
        params: &[TypeId],
        ret: TypeId,
        cc: CallConvKind,
    ) {
        if allows_zig_types(cc) || self.report_comptime_params(file, proto, cc) {
            return;
        }
        let cc_name = cc.zig_name(self.config.target);
        let not_allowed = |what: String| {
            format!("{what} not allowed in function with calling convention `{cc_name}`")
        };
        for (p, &ty) in proto.params.iter().zip(params) {
            if ty == TypeId::GENERIC {
                self.err(
                    file,
                    p.span,
                    not_allowed(String::from("generic parameters")),
                );
                return;
            }
            if let Some(notes) = self.not_extern(ty, ExternPos::Param) {
                let what = format!("parameter of type `{}`", self.types.type_name(ty));
                let notes = notes.into_iter().map(|n| (p.span, n)).collect();
                self.err_with_notes(file, p.span, &not_allowed(what), notes);
                return;
            }
        }
        let ast = &self.files[file.0 as usize].ast;
        let span = ast.expr(proto.ret_ty).span;
        let what = match self.types.get(ret) {
            _ if ret == TypeId::GENERIC => String::from("generic return type"),
            TypeKind::ErrorUnion { payload, .. }
                if matches!(ast.expr(proto.ret_ty).kind, ExprKind::InferredErrorUnion(_)) =>
            {
                format!("return type `!{}`", self.types.type_name(*payload))
            }
            _ => {
                let Some(notes) = self.not_extern(ret, ExternPos::Ret) else {
                    return;
                };
                let what = format!("return type `{}`", self.types.type_name(ret));
                let notes = notes.into_iter().map(|n| (span, n)).collect();
                self.err_with_notes(file, span, &not_allowed(what), notes);
                return;
            }
        };
        self.err(file, span, not_allowed(what));
    }

    /// Reports a `comptime` or `anytype` parameter of `proto`, which a
    /// function of calling convention `cc` may not take; true once reported.
    pub(crate) fn report_comptime_params(
        &mut self,
        file: FileId,
        proto: &FnProto,
        cc: CallConvKind,
    ) -> bool {
        if allows_zig_types(cc) {
            return false;
        }
        for p in &proto.params {
            let kind = match p.ty {
                _ if p.is_comptime => "comptime",
                ParamType::Anytype => "generic",
                ParamType::Expr(_) => continue,
            };
            let cc_name = cc.zig_name(self.config.target);
            let msg = format!(
                "{kind} parameters not allowed in function with calling convention `{cc_name}`"
            );
            self.err(file, p.span, msg);
            return true;
        }
        false
    }

    /// [`Self::check_extern_signature`] for the function type `fn_ty` of
    /// `proto`.
    pub(crate) fn check_extern_fn_type(&mut self, file: FileId, proto: &FnProto, fn_ty: TypeId) {
        if let TypeKind::Fn(f) = self.types.get(fn_ty).clone() {
            self.check_extern_signature(file, proto, &f.params, f.ret, f.callconv);
        }
    }

    /// Reports that `@extern`'s pointer type `ptr_ty`, to `child`, is not
    /// one an extern symbol can have; true once reported.
    pub(crate) fn report_extern_pointer(
        &mut self,
        (file, span): (FileId, Span),
        ptr_ty: TypeId,
        (child, is_const): (TypeId, bool),
    ) -> bool {
        let notes = match self.not_extern(child, ExternPos::Other) {
            Some(n) => {
                let name = self.types.type_name(child);
                [
                    vec![format!(
                        "pointer element type `{name}` is not extern compatible"
                    )],
                    n,
                ]
                .concat()
            }
            None if matches!(self.types.get(child), TypeKind::Fn(_)) && !is_const => {
                vec![String::from("pointer to extern function must be `const`")]
            }
            None => return false,
        };
        let msg = format!(
            "extern symbol cannot have type `{}`",
            self.types.type_name(ptr_ty)
        );
        let notes = notes.into_iter().map(|n| (span, n)).collect();
        self.err_with_notes(file, span, &msg, notes);
        true
    }

    pub(super) fn check_symbol_type(
        &mut self,
        file: FileId,
        span: Span,
        ty: TypeId,
        linkage: LinkageKind,
    ) -> bool {
        if linkage == LinkageKind::Normal {
            return true;
        }
        self.ensure_fields(ty);
        let Some(notes) = self.not_extern(ty, ExternPos::Other) else {
            return true;
        };
        let name = self.types.type_name(ty);
        let msg = match linkage {
            LinkageKind::Extern => format!("extern variable cannot have type `{name}`"),
            _ => format!("unable to export type `{name}`"),
        };
        self.err_with_notes(
            file,
            span,
            &msg,
            notes.into_iter().map(|n| (span, n)).collect(),
        );
        false
    }

    /// Why `ty` may not appear at `pos`: Zig's notes, none when it may.
    fn not_extern(&self, ty: TypeId, pos: ExternPos) -> Option<Vec<String>> {
        let t = &self.types;
        let note = |n: &str| Some(vec![String::from(n)]);
        let nested = |what: String, inner: Option<Vec<String>>| {
            inner.map(|notes| [vec![what], notes].concat())
        };
        match t.get(ty) {
            TypeKind::Type
            | TypeKind::ComptimeInt
            | TypeKind::ComptimeFloat
            | TypeKind::EnumLiteral
            | TypeKind::Undefined
            | TypeKind::Null
            | TypeKind::Generic
            | TypeKind::AnyError
            | TypeKind::ErrorSet(_)
            | TypeKind::ErrorUnion { .. } => Some(Vec::new()),
            TypeKind::Void if matches!(pos, ExternPos::Param | ExternPos::Other) => {
                note("`void` is a zero bit type")
            }
            TypeKind::NoReturn if pos != ExternPos::Ret => {
                note("`noreturn` is only allowed as a return type")
            }
            TypeKind::Void | TypeKind::NoReturn | TypeKind::Bool | TypeKind::AnyOpaque => None,
            TypeKind::Vector(_) if !matches!(pos, ExternPos::Param | ExternPos::Ret) => {
                note("vectors have no guaranteed in-memory representation")
            }
            TypeKind::Opaque { .. } | TypeKind::Vector(_) => None,
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                note("slices have no guaranteed in-memory representation")
            }
            TypeKind::Pointer(p) => match t.get(p.child) {
                TypeKind::Fn(_) if !p.is_const => {
                    note("pointer to extern function must be `const`")
                }
                TypeKind::Fn(f) => match f.callconv {
                    CallConvKind::Auto => note("extern function must specify calling convention"),
                    CallConvKind::Inline => note("inline function cannot be extern"),
                    _ => None,
                },
                _ => None,
            },
            TypeKind::Int {
                bits: 0 | 8 | 16 | 32 | 64 | 128,
                ..
            } => None,
            TypeKind::Int { bits, .. } if bits.is_power_of_two() => {
                note("only integers with 0, 8, 16, 32, 64 and 128 bits are extern compatible")
            }
            TypeKind::Int { .. } => {
                note("only integers with 0 or power of two bits are extern compatible")
            }
            // Zig passes an `f80` by its compiler-rt ABI, in hardware on x86 only.
            TypeKind::Float { bits: 80 } if !self.config.target.is_x86_64() => note(&format!(
                "`{}` is not extern compatible on this target",
                t.type_name(ty)
            )),
            TypeKind::Float { .. } => None,
            TypeKind::Fn(f) if pos == ExternPos::Other => match f.callconv {
                CallConvKind::Auto => note("extern function must specify calling convention"),
                CallConvKind::Inline => note("inline function cannot be extern"),
                _ => None,
            },
            TypeKind::Fn(_) => Some(vec![
                String::from("type has no guaranteed in-memory representation"),
                String::from("use `*const ` to make a function pointer type"),
            ]),
            TypeKind::Enum(e) if !e.tag_explicit => Some(vec![
                String::from("integer tag type of enum is inferred"),
                String::from("consider explicitly specifying the integer tag type"),
            ]),
            TypeKind::Enum(e) => nested(
                format!(
                    "enum tag type `{}` is not extern compatible",
                    t.type_name(e.backing_ty)
                ),
                self.not_extern(e.backing_ty, pos),
            ),
            TypeKind::Struct(s) if s.is_tuple => {
                note("tuples have no guaranteed in-memory representation")
            }
            TypeKind::Struct(s) => match (s.layout, s.backing_ty) {
                (ContainerLayout::Extern, _) => None,
                (ContainerLayout::Auto, _) => {
                    note("struct with automatic layout has no guaranteed in-memory representation")
                }
                (ContainerLayout::Packed, None) => {
                    note("inferred backing integer of packed struct has unspecified signedness")
                }
                (ContainerLayout::Packed, Some(b)) => nested(
                    format!(
                        "packed struct backing integer type `{}` is not extern compatible",
                        t.type_name(b)
                    ),
                    self.not_extern(b, pos),
                ),
            },
            TypeKind::Union(u) => match (u.layout, u.backing_ty) {
                (ContainerLayout::Extern, _) => None,
                (ContainerLayout::Auto, _) => {
                    note("union with automatic layout has no guaranteed in-memory representation")
                }
                (ContainerLayout::Packed, None) => {
                    note("inferred backing integer of packed union has unspecified signedness")
                }
                (ContainerLayout::Packed, Some(b)) => nested(
                    format!(
                        "packed union backing integer type `{}` is not extern compatible",
                        t.type_name(b)
                    ),
                    self.not_extern(b, pos),
                ),
            },
            TypeKind::Array(_) if pos == ExternPos::Ret => {
                note("arrays are not allowed as a return type")
            }
            TypeKind::Array(_) if pos == ExternPos::Param => {
                note("arrays are not allowed as a parameter type")
            }
            TypeKind::Array(a) => self.not_extern(a.child, ExternPos::Element),
            TypeKind::Optional(c) => match t.get(*c) {
                TypeKind::Pointer(p)
                    if matches!(p.size, PtrSize::One | PtrSize::Many) && !p.is_allowzero =>
                {
                    None
                }
                _ => note("non-pointer optionals have no guaranteed in-memory representation"),
            },
        }
    }
}
