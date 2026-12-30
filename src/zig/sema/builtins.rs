//! Comptime evaluation of Zig `@builtin(...)` intrinsics and `@typeInfo` synthesis.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::zig::ast::*;
use crate::zig::span::Span;
use crate::zig::types::*;

use super::comptime_val::*;
use crate::zig::hir::{GlobalId, HirReduceOp};

/// A sequence's typed elements and, when they share one, the element type
/// and sentinel.
pub(crate) type SeqElems = (
    Vec<(ComptimeVal, TypeId)>,
    Option<(TypeId, Option<Sentinel>)>,
);
use super::eval::{EvalEnv, EvalFrame, EvalMode, LocalSlot, const_env};
use super::layout::LayoutReason;
use super::options::{self, Operand};
use super::{ContainerData, DeclBinding, EvalSite, Peer, ResultLoc, Sema, collect_decl_map};
use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::softfloat::{F128, Format};

/// Whether the cast builtin `name` takes its destination from an error
/// union's payload and from an optional's child; `None` for other builtins.
pub(crate) fn cast_unwraps(name: &str) -> Option<(bool, bool)> {
    Some(match name {
        "bitCast" | "intCast" | "truncate" | "floatCast" | "intFromFloat" | "floatFromInt"
        | "intToFloat" | "enumFromInt" | "fromBackingInt" | "splat" | "floor" | "ceil"
        | "trunc" | "round" | "fieldParentPtr" => (true, true),
        "ptrFromInt" | "ptrCast" | "alignCast" | "addrSpaceCast" | "constCast" | "volatileCast" => {
            (true, false)
        }
        "errorCast" => (false, true),
        _ => return None,
    })
}

/// The object that a known pointer points into.
#[derive(PartialEq)]
enum Pointed {
    Slot(u32),
    Global(GlobalId),
}

impl Sema {
    pub(super) fn backing_int_result(&mut self, ty: TypeId) -> Option<TypeId> {
        let source = match self.types.get(ty) {
            TypeKind::Union(u) if u.layout != ContainerLayout::Packed => u.tag_ty?,
            _ => ty,
        };
        self.types.backing_int_of(source)
    }

    /// The backing integer keeps its declared width until the enclosing
    /// expression coerces it. A tagged union contributes the active tag.
    pub(super) fn fold_backing_int(
        &mut self,
        val: TypedComptime,
        dst: TypeId,
    ) -> Option<TypedComptime> {
        if self.types.is_packed(val.ty) {
            return Some(self.comptime_bitcast(val, dst));
        }
        let bits = match val.val {
            v @ (ComptimeVal::Int(_)
            | ComptimeVal::BigInt(_)
            | ComptimeVal::Undef
            | ComptimeVal::RuntimeValue) => v,
            ComptimeVal::Union { field_idx, .. } => {
                self.types.union_field_tag(val.ty, field_idx)?.clone()
            }
            _ => return None,
        };
        Some(TypedComptime::new(dst, bits))
    }

    /// The type of `@intFromPtr` for the operand of type `ty` at `at`; `None`
    /// after an error.
    pub(super) fn int_from_ptr_type(
        &mut self,
        file: FileId,
        at: Span,
        ty: TypeId,
    ) -> Option<TypeId> {
        let (lane, len) = match self.types.get(ty) {
            TypeKind::Vector(v) => (v.child, Some(v.len)),
            _ => (ty, None),
        };
        if !self.types.is_address(lane) {
            let found = self.types.type_name(lane);
            self.err(file, at, format!("expected pointer, found `{found}`"));
            return None;
        }
        Some(match len {
            Some(len) => self.types.intern_vector(len, TypeId::USIZE),
            None => TypeId::USIZE,
        })
    }

    /// `val` as the address of type `ty`. Only integer addresses are known at
    /// comptime. An absent optional pointer has address zero.
    pub(super) fn int_from_ptr(&self, val: TypedComptime, ty: TypeId) -> Option<TypedComptime> {
        let address = |v| {
            let addr = match v {
                ComptimeVal::Optional(Some(p)) => *p,
                ComptimeVal::Optional(None) => ComptimeVal::Null,
                v => v,
            };
            match addr {
                ComptimeVal::Int(_) | ComptimeVal::Undef | ComptimeVal::RuntimeValue => Some(addr),
                ComptimeVal::Null => Some(ComptimeVal::Int(0)),
                _ => None,
            }
        };
        let result = match val.val {
            ComptimeVal::Vector(v) => {
                ComptimeVal::Vector(v.into_iter().map(address).collect::<Option<_>>()?)
            }
            v => address(v)?,
        };
        Some(TypedComptime::new(ty, result))
    }

    /// The code of an error value or the sole code its type permits.
    pub(super) fn int_from_error(
        &mut self,
        file: FileId,
        span: Span,
        val: TypedComptime,
    ) -> Option<TypedComptime> {
        let known = !matches!(val.val, ComptimeVal::RuntimeValue);
        if !self.coercion_ok(val.ty, TypeId::ANYERROR, known) {
            self.err_coercion(file, span, val.ty, TypeId::ANYERROR);
            return None;
        }
        let code = match val.val {
            ComptimeVal::Error(e) => ComptimeVal::Int(i128::from(e)),
            v => self.sole_error_code(val.ty).map_or(v, ComptimeVal::Int),
        };
        Some(TypedComptime::new(TypeId::U16, code))
    }

    /// Scalar and vector `@intFromBool` map each boolean lane to a u1.
    pub(super) fn int_from_bool(
        &mut self,
        file: FileId,
        span: Span,
        val: TypedComptime,
    ) -> Option<TypedComptime> {
        if self.types.scalar_type(val.ty) != TypeId::BOOL {
            let name = self.types.type_name(val.ty);
            self.err(file, span, format!("expected type `bool`, found `{name}`"));
            return None;
        }
        if let TypeKind::Vector(vt) = self.types.get(val.ty).clone() {
            let ty = self.types.intern_vector(vt.len, TypeId::U1);
            let ComptimeVal::Vector(elems) = &val.val else {
                return Some(TypedComptime::new(ty, ComptimeVal::RuntimeValue));
            };
            let bits = elems.iter().map(|e| match e {
                ComptimeVal::Bool(b) => Some(ComptimeVal::Int(i128::from(*b))),
                _ => None,
            });
            return Some(TypedComptime::new(
                ty,
                ComptimeVal::Vector(bits.collect::<Option<_>>()?),
            ));
        }
        if matches!(val.val, ComptimeVal::RuntimeValue) {
            return Some(TypedComptime::new(TypeId::U1, ComptimeVal::RuntimeValue));
        }
        let b = self.comptime_cond(file, span, &val)?;
        Some(TypedComptime::new(
            TypeId::U1,
            ComptimeVal::Int(i128::from(b)),
        ))
    }

    /// Determine the result type for a runtime operand and compute the same
    /// operation at the declared lane width for a known operand.
    pub(super) fn bit_builtin_value(
        &mut self,
        file: FileId,
        at: Span,
        name: &str,
        v: TypedComptime,
    ) -> Option<TypedComptime> {
        let rty = self.bit_builtin_type(file, at, name, v.ty)?;
        let elem_ty = self.types.scalar_type(v.ty);
        let elem_rty = self.types.scalar_type(rty);
        let (_, bits) = self.types.int_info(elem_ty)?;
        let one = |x: &ComptimeVal| {
            // Bit operations preserve an undefined integer, including a
            // single lane of an otherwise known vector. The result still
            // has the type computed by the builtin.
            if matches!(x, ComptimeVal::Undef) {
                return Some(ComptimeVal::Undef);
            }
            let r = bit_builtin(name, &int_value(&self.types, x, elem_ty)?, bits);
            int_of_type(&self.types, &r, elem_rty, true)
        };
        let val = match &v.val {
            val if val.holds_runtime() => ComptimeVal::RuntimeValue,
            ComptimeVal::Vector(es) => {
                ComptimeVal::Vector(es.iter().map(one).collect::<Option<_>>()?)
            }
            val => one(val)?,
        };
        Some(TypedComptime::new(rty, val))
    }

    fn bit_builtin_type(
        &mut self,
        file: FileId,
        span: Span,
        name: &str,
        ty: TypeId,
    ) -> Option<TypeId> {
        if !self.check_int_or_vector(file, span, ty) {
            return None;
        }
        let elem = self.types.scalar_type(ty);
        let (_, bits) = self.types.int_info(elem)?;
        if name == "byteSwap" && bits % 8 != 0 {
            let tn = self.types.type_name(elem);
            let msg = format!(
                "@byteSwap requires the number of bits to be evenly divisible by 8, but {tn} has {bits} bits"
            );
            self.err(file, span, msg);
            return None;
        }
        if !matches!(name, "popCount" | "clz" | "ctz") {
            return Some(ty);
        }
        let ret = self
            .types
            .intern_int(false, 16 - bits.leading_zeros() as u16);
        Some(match self.types.get(ty) {
            TypeKind::Vector(v) => self.types.intern_vector(v.len, ret),
            _ => ret,
        })
    }

    pub(super) fn check_numeric_operand(
        &mut self,
        file: FileId,
        span: Span,
        name: &str,
        ty: TypeId,
    ) -> bool {
        let scalar = self.types.scalar_type(ty);
        if self.types.is_int(scalar) || self.types.is_float(scalar) {
            return true;
        }
        let expected = match name {
            "abs" => "integer, float, or vector of either integers or floats",
            _ => "number",
        };
        let found = self.types.type_name(ty);
        self.err(file, span, format!("expected {expected}, found `{found}`"));
        false
    }

    /// The element type of the operand at `at` of a memory builtin, which has
    /// the type `ty`, as Zig's `checkMemOperand` asks for.
    fn mem_operand(&mut self, file: FileId, at: Span, ty: TypeId) -> Option<TypeId> {
        if let TypeKind::Pointer(p) = self.types.get(ty)
            && (p.size != PtrSize::One || self.types.is_array_ptr(ty))
        {
            return self.types.memory_elem(ty);
        }
        let msg = format!(
            "type `{}` is not an indexable pointer",
            self.types.type_name(ty)
        );
        let note = "operand must be a slice, a many pointer or a pointer to an array";
        self.err_with_notes(file, at, &msg, vec![(at, String::from(note))]);
        None
    }

    pub(super) fn memset_element(&mut self, file: FileId, at: Span, ty: TypeId) -> Option<TypeId> {
        let elem = self.mem_operand(file, at, ty)?;
        let message = match self.types.get(ty) {
            TypeKind::Pointer(p) if p.is_const => "cannot memset constant pointer",
            TypeKind::Pointer(p) if matches!(p.size, PtrSize::Many | PtrSize::C) => {
                "unknown @memset length"
            }
            _ => return Some(elem),
        };
        self.err(file, at, message);
        None
    }

    /// The operands of `@memcpy`, or with `overlap` of `@memmove`, where the
    /// call at `span` states them, as Zig's `zirMemcpy` checks them. `false`
    /// when an error is reported.
    pub(super) fn check_copy(
        &mut self,
        (file, span): (FileId, Span),
        [(dst_at, dst), (src_at, src)]: [(Span, &TypedComptime); 2],
        overlap: bool,
    ) -> bool {
        let Some(dst_elem) = self.mem_operand(file, dst_at, dst.ty) else {
            return false;
        };
        let Some(src_elem) = self.mem_operand(file, src_at, src.ty) else {
            return false;
        };
        if matches!(self.types.get(dst.ty), TypeKind::Pointer(p) if p.is_const) {
            self.err(file, dst_at, "cannot copy to constant pointer");
            return false;
        }
        let no_len = |s: &Self, ty| {
            matches!(s.types.get(ty), TypeKind::Pointer(p)
                if matches!(p.size, PtrSize::Many | PtrSize::C))
        };
        if no_len(self, dst.ty) && no_len(self, src.ty) {
            let name = |ty| self.types.type_name(ty);
            let notes = vec![
                (
                    dst_at,
                    format!("destination type `{}` provides no length", name(dst.ty)),
                ),
                (
                    src_at,
                    format!("source type `{}` provides no length", name(src.ty)),
                ),
            ];
            self.err_with_notes(file, span, "unknown copy length", notes);
            return false;
        }
        if !self.in_memory(dst_elem, src_elem, false) {
            let [d, s] = [dst_elem, src_elem].map(|t| self.types.type_name(t));
            let msg = format!("pointer element type `{s}` cannot coerce into element type `{d}`");
            self.err(file, span, msg);
            return false;
        }
        let lens = [dst, src].map(|v| self.copy_operand_len(v));
        if let [Some(d), Some(s)] = lens
            && d != s
        {
            let notes = [(dst_at, d), (src_at, s)].map(|(at, n)| (at, format!("length {n} here")));
            self.err_with_notes(file, span, "non-matching copy lengths", notes.into());
            return false;
        }
        let bytes = (lens[0].or(lens[1])).map(|n| n as i64 * self.size_of(dst_elem) as i64);
        if !overlap
            && let (Some(n), Some(d), Some(s)) =
                (bytes, self.pointed_object(dst), self.pointed_object(src))
            && d.0 == s.0
            && (d.1 - s.1).abs() < n
        {
            self.err(file, span, "'@memcpy' arguments alias");
            return false;
        }
        true
    }

    /// What the known pointer or slice `v` points into, and where in bytes.
    fn pointed_object(&self, v: &TypedComptime) -> Option<(Pointed, i64)> {
        let (ComptimeVal::Ptr(ptr) | ComptimeVal::Slice { ptr, .. }) = &v.val else {
            return None;
        };
        if let ComptimePtr::Global { id, offset } = ptr {
            return Some((Pointed::Global(*id), *offset));
        }
        let (slot, offset) = self.heap.pointer_place(&self.types, ptr)?;
        Some((Pointed::Slot(slot), offset))
    }

    /// `@memcpy` of the operands `args` with the values `dst` and `src` at
    /// comptime, or with `overlap` `@memmove`.
    pub(super) fn eval_copy(
        &mut self,
        EvalSite { file, span, .. }: EvalSite,
        frame: &EvalFrame,
        args: &[ExprId],
        [dst, src]: [&TypedComptime; 2],
        overlap: bool,
    ) -> bool {
        let operands = [
            (self.expr_span(file, args[0]), dst),
            (self.expr_span(file, args[1]), src),
        ];
        let reports = self.reports;
        if !self.check_copy((file, span), operands, overlap) {
            return false;
        }
        if !(frame.mode.type_only && dst.val.holds_runtime()) {
            self.exec_comptime_memcpy((file, span), dst, src);
        }
        self.reports == reports
    }

    /// The destination the cast builtin `name` takes from its result type
    /// `ty`, as Zig's `resolveDestType`: an error union gives its payload
    /// and an optional its child, as far as the builtin's rule removes them.
    pub(crate) fn cast_dest(&self, name: &str, ty: Option<TypeId>) -> Option<TypeId> {
        let Some((eu, opt)) = cast_unwraps(name) else {
            return ty;
        };
        let mut ty = ty?;
        if let TypeKind::ErrorUnion { payload, .. } = self.types.get(ty)
            && eu
        {
            ty = *payload;
        }
        if let TypeKind::Optional(child) = self.types.get(ty)
            && opt
        {
            ty = *child;
        }
        Some(ty)
    }

    pub(super) fn require_result_type(
        &mut self,
        file: FileId,
        span: Span,
        name: &str,
        target_ty: Option<TypeId>,
    ) -> Option<TypeId> {
        if target_ty.is_none() {
            let msg = format!("@{name} must have a known result type");
            let note = "use @as to provide explicit result type";
            self.err_with_notes(file, span, &msg, vec![(span, note.into())]);
        }
        target_ty
    }

    pub(super) fn check_cast_types(
        &mut self,
        file: FileId,
        span: Span,
        name: &str,
        dst: TypeId,
        at: Span,
        src: TypeId,
    ) -> bool {
        let int = |s: &mut Self, loc, ty| {
            ty == TypeId::COMPTIME_INT || s.check_int_or_vector(file, loc, ty)
        };
        let float = |s: &mut Self, loc, ty| s.check_float_math_operand(file, loc, ty, true);
        let valid = match name {
            "intCast" | "truncate" => int(self, span, dst) && int(self, at, src),
            "floatCast" => {
                float(self, span, dst) && (src == TypeId::COMPTIME_INT || float(self, at, src))
            }
            "floatFromInt" | "intToFloat" => float(self, span, dst) && int(self, at, src),
            "intFromFloat" => int(self, span, dst) && self.check_float_operand(file, at, src),
            "enumFromInt" => {
                if !matches!(self.types.get(dst), TypeKind::Enum(_)) {
                    let tn = self.types.type_name(dst);
                    self.err(file, span, format!("expected enum, found `{tn}`"));
                    return false;
                }
                if !self.types.is_int(src) {
                    let tn = self.types.type_name(src);
                    self.err(file, at, format!("expected integer type, found `{tn}`"));
                    return false;
                }
                return true;
            }
            _ => return true,
        };
        if !valid {
            return false;
        }
        if name == "truncate"
            && let Some((signed, _)) = self.types.int_info(self.types.scalar_type(dst))
            && let Some((from_signed, _)) = self.types.int_info(self.types.scalar_type(src))
            && signed != from_signed
        {
            let sign = if signed { "signed" } else { "unsigned" };
            let tn = self.types.type_name(src);
            self.err(
                file,
                at,
                format!("expected {sign} integer type, found `{tn}`"),
            );
            return false;
        }
        let lanes = |ty| match self.types.get(ty) {
            TypeKind::Vector(v) => Some(v.len),
            _ => None,
        };
        if lanes(dst) != lanes(src) {
            self.err(file, at, "vector length mismatch in cast");
            return false;
        }
        true
    }

    /// A known integer must fit the tag type and name a field of an exhaustive enum.
    pub(crate) fn enum_from_int(
        &mut self,
        file: FileId,
        span: Span,
        dst: TypeId,
        val: TypedComptime,
    ) -> Option<TypedComptime> {
        let TypeKind::Enum(e) = self.types.get(dst) else {
            return None;
        };
        let Some(v) = int_value(&self.types, &val.val, val.ty) else {
            return Some(TypedComptime::new(dst, val.val));
        };
        let image = int_of_type(&self.types, &v, e.backing_ty, false);
        let found = image.filter(|i| e.non_exhaustive || e.field_with(&self.types, i).is_some());
        if found.is_none() {
            let name = self.types.type_name(dst);
            let msg = match e.non_exhaustive {
                true => {
                    format!("int value `{v}` out of range of non-exhaustive enum `{name}`")
                }
                false => format!("enum `{name}` has no tag with value `{v}`"),
            };
            self.err(file, span, msg);
        }
        found.map(|i| TypedComptime::new(dst, i))
    }

    /// Evaluate a `@builtin(...)` call at comptime.
    pub(crate) fn eval_comptime_builtin(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        // The operands of the type-constructing builtins are comptime
        // expressions, as AstGen evaluates them.
        if !frame.mode.folding_runtime
            || !matches!(
                name,
                "Int"
                    | "Tuple"
                    | "Struct"
                    | "Union"
                    | "Enum"
                    | "Pointer"
                    | "Fn"
                    | "Vector"
                    | "FieldType"
            )
        {
            return self.eval_builtin_value(site, frame, name, args, target_ty);
        }
        let mode = EvalMode {
            folding_runtime: false,
            ..frame.mode
        };
        frame.with_mode(mode, |f| {
            self.eval_builtin_value(site, f, name, args, target_ty)
        })
    }

    fn eval_builtin_value(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        let target_ty = self.cast_dest(name, target_ty);
        let EvalSite { file, cid, span } = site;
        match name {
            "atomicLoad" | "atomicStore" | "atomicRmw" | "cmpxchgStrong" | "cmpxchgWeak" => {
                self.eval_atomic(site, frame, name, args)
            }
            "import" => {
                let path_cv = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let bytes = path_cv.val.as_bytes(&self.heap, &self.types)?;
                let path_str = core::str::from_utf8(&bytes).ok()?;
                let Some(fid) = self.resolve_import(file, path_str) else {
                    let msg = match path_str.ends_with(".zig") || path_str.ends_with(".zon") {
                        true => format!("cannot find `@import(\"{path_str}\")`"),
                        false => format!(
                            "no module named '{path_str}' available within module '{}'",
                            self.module_of(file)
                        ),
                    };
                    self.err(file, span, msg);
                    return None;
                };
                let mod_cid = self.ensure_file_container(fid);
                // A ZON file is its value, coerced to the result type.
                if let Some(root) = self.files[fid.0 as usize].ast.zon_root {
                    return self.eval_comptime_expr(fid, mod_cid, &EvalEnv::new(), root, target_ty);
                }
                let mod_ty = self.containers[mod_cid.0 as usize].ty;
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(mod_ty)))
            }
            "This" => {
                let ty = self.containers[cid.0 as usize].ty;
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(ty)))
            }
            "TypeOf" => {
                let mode = EvalMode {
                    type_only: true,
                    ..frame.mode
                };
                let vals: Option<Vec<_>> = frame.with_mode(mode, |f| {
                    args.iter()
                        .map(|&a| self.arg_operand(file, cid, f, a, &ResultLoc::None))
                        .collect()
                });
                let mut peers = Vec::new();
                for (cv, &a) in vals?.into_iter().zip(args) {
                    let mut peer = Peer::valued(&cv, Some(self.expr_span(file, a)));
                    if let ComptimeVal::FnTemplate(key) = cv.val
                        && cv.ty == TypeId::TYPE
                    {
                        peer.ty = self.fn_template_value(key).ty;
                    }
                    peers.push(peer);
                }
                let res_ty = self.peer_types_at(file, span, &peers);
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(res_ty)))
            }
            "typeInfo" => {
                let ty = self.arg_type(file, cid, frame, *args.first()?)?;
                if !self.ensure_layout_resolved(file, span, ty, LayoutReason::TypeInfo)
                    || !self.ensure_struct_defaults(file, span, ty)
                {
                    return None;
                }
                self.build_type_info_val(ty)
            }
            "typeName" => {
                let ty = self.arg_type(file, cid, frame, *args.first()?)?;
                let tname = self.types.type_name(ty);
                Some(self.string_literal(tname.into_bytes()))
            }
            "sizeOf" => {
                let ty = self.arg_type(file, cid, frame, *args.first()?)?;
                let at = self.expr_span(file, args[0]);
                if !self.ensure_layout_resolved(file, at, ty, LayoutReason::SizeOf) {
                    return None;
                }
                let sz = self.size_of(ty);
                Some(TypedComptime::new(
                    TypeId::COMPTIME_INT,
                    ComptimeVal::Int(i128::from(sz)),
                ))
            }
            "bitSizeOf" => {
                let ty = self.arg_type(file, cid, frame, *args.first()?)?;
                let at = self.expr_span(file, args[0]);
                if !self.ensure_layout_resolved(file, at, ty, LayoutReason::SizeOf) {
                    return None;
                }
                let bs = self.bit_size_of(ty);
                Some(TypedComptime::new(
                    TypeId::COMPTIME_INT,
                    ComptimeVal::Int(i128::from(bs)),
                ))
            }
            "alignOf" => {
                let ty = self.arg_type(file, cid, frame, *args.first()?)?;
                let at = self.expr_span(file, args[0]);
                if !self.ensure_layout_resolved(file, at, ty, LayoutReason::AlignOf) {
                    return None;
                }
                let al = self.align_of(ty);
                Some(TypedComptime::new(
                    TypeId::COMPTIME_INT,
                    ComptimeVal::Int(i128::from(al)),
                ))
            }
            "offsetOf" | "bitOffsetOf" => {
                let ty = self.arg_type(file, cid, frame, *args.first()?)?;
                self.ensure_fields(ty);
                let name_cv = self.arg_val(file, cid, frame, *args.get(1)?, None)?;
                let fname_bytes = name_cv.val.as_bytes(&self.heap, &self.types)?;
                let fname = core::str::from_utf8(&fname_bytes).ok()?;
                if let TypeKind::Struct(s) = self.types.get(ty)
                    && let Some(f) = s.fields.iter().find(|f| f.name == fname)
                {
                    let v = if name == "bitOffsetOf" {
                        if s.layout == ContainerLayout::Packed {
                            i128::from(f.bit_offset)
                        } else {
                            i128::from(f.offset * 8)
                        }
                    } else {
                        i128::from(f.offset)
                    };
                    return Some(TypedComptime::new(
                        TypeId::COMPTIME_INT,
                        ComptimeVal::Int(v),
                    ));
                }
                Some(TypedComptime::new(
                    TypeId::COMPTIME_INT,
                    ComptimeVal::Int(0),
                ))
            }
            "hasDecl" => {
                let ty = self.arg_type(file, cid, frame, *args.first()?)?;
                let name_cv = self.arg_val(file, cid, frame, *args.get(1)?, None)?;
                let bytes = name_cv.val.as_bytes(&self.heap, &self.types)?;
                let dname = core::str::from_utf8(&bytes).ok()?;
                let has = self
                    .types
                    .container_id_of(ty)
                    .is_some_and(|c| self.container_has_pub_decl(c, dname));
                Some(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(has)))
            }
            "hasField" => {
                let ty = self.arg_type(file, cid, frame, *args.first()?)?;
                self.ensure_fields(ty);
                let name_cv = self.arg_val(file, cid, frame, *args.get(1)?, None)?;
                let bytes = name_cv.val.as_bytes(&self.heap, &self.types)?;
                let fname = core::str::from_utf8(&bytes).ok()?;
                let has = match self.types.get(ty) {
                    TypeKind::Struct(s) => s.fields.iter().any(|f| f.name == fname),
                    TypeKind::Union(u) => u.fields.iter().any(|f| f.name == fname),
                    TypeKind::Enum(e) => e.fields.iter().any(|f| f.name == fname),
                    _ => false,
                };
                Some(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(has)))
            }
            "FieldType" => {
                let ty = self.arg_type(file, cid, frame, *args.first()?)?;
                self.ensure_fields(ty);
                let name_cv = self.arg_val(file, cid, frame, *args.get(1)?, None)?;
                let bytes = name_cv.val.as_bytes(&self.heap, &self.types)?;
                let fname = core::str::from_utf8(&bytes).ok()?;
                let fty = match self.types.get(ty) {
                    TypeKind::Struct(s) => s.fields.iter().find(|f| f.name == fname).map(|f| f.ty),
                    TypeKind::Union(u) => u.fields.iter().find(|f| f.name == fname).map(|f| f.ty),
                    _ => None,
                };
                let Some(fty) = fty else {
                    let at = self.expr_span(file, args[1]);
                    let fname = String::from(fname);
                    self.report_missing_field(file, at, ty, &fname);
                    return None;
                };
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(fty)))
            }
            "fieldParentPtr" => {
                let name_cv = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let bytes = name_cv.val.as_bytes(&self.heap, &self.types)?;
                let fname = String::from_utf8(bytes).ok()?;
                let ptr = self.arg_val(file, cid, frame, *args.get(1)?, None)?;
                let Some(dst) =
                    target_ty.filter(|&t| matches!(self.types.get(t), TypeKind::Pointer(_)))
                else {
                    self.err(file, span, "@fieldParentPtr must have a known result type");
                    return None;
                };
                let at = |e: ExprId| self.expr_span(file, e);
                let spans = (at(args[0]), at(args[1]), span);
                self.comptime_field_parent_ptr(file, spans, (&fname, args[1]), ptr, dst)
            }
            "field" => {
                let base = self.arg_operand(file, cid, frame, *args.first()?, &ResultLoc::None)?;
                let name_cv = self.arg_val(file, cid, frame, *args.get(1)?, None)?;
                let bytes = name_cv.val.as_bytes(&self.heap, &self.types)?;
                let fname = core::str::from_utf8(&bytes).ok()?;
                let ty = base.ty;
                let v = self.eval_field_in(file, base, fname, span, frame.mode);
                if v.is_none() {
                    let at = self.expr_span(file, *args.get(1)?);
                    self.report_missing_field(file, at, ty, fname);
                }
                v
            }
            "Vector" => {
                let len = self.arg_u32(file, cid, frame, *args.first()?)?;
                let elem = self.arg_type(file, cid, frame, *args.get(1)?)?;
                let vty = self.types.intern_vector(len, elem);
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(vty)))
            }
            "Int" | "EnumLiteral" | "Tuple" | "Struct" | "Enum" | "Union" | "Pointer" | "Fn" => {
                self.eval_reify_builtin(site, frame, name, args)
            }
            "disableInstrumentation" | "disableIntrinsics" => {
                Some(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            "unionInit" => {
                let uty = self.arg_type(file, cid, frame, *args.first()?)?;
                self.ensure_fields(uty);
                let fname_cv = self.arg_val(file, cid, frame, *args.get(1)?, None)?;
                let bytes = fname_cv.val.as_bytes(&self.heap, &self.types)?;
                let fname = core::str::from_utf8(&bytes).ok()?;
                let TypeKind::Union(uinfo) = self.types.get(uty).clone() else {
                    return None;
                };
                let (idx, f) = uinfo
                    .fields
                    .iter()
                    .enumerate()
                    .find(|(_, f)| f.name == fname)?;
                let payload = self.arg_val(file, cid, frame, *args.get(2)?, Some(f.ty))?;
                let coerced = self.coerce_comptime(file, span, payload, f.ty);
                Some(TypedComptime::new(
                    uty,
                    ComptimeVal::Union {
                        field_idx: idx,
                        payload: Box::new(coerced.val),
                    },
                ))
            }
            // As in Zig, comptime code has no return address; folded runtime code has one.
            "returnAddress" => (!frame.mode.folding_runtime)
                .then(|| TypedComptime::new(TypeId::USIZE, ComptimeVal::Int(0))),
            // A run-time instruction has a type under @TypeOf and no comptime value.
            "frameAddress" | "wasmMemorySize" | "wasmMemoryGrow" => {
                if name != "frameAddress" {
                    self.wasm_memory_index(site, &frame.env(), name, args[0])?;
                }
                let ty = if name == "wasmMemoryGrow" {
                    let delta = self.arg_val(file, cid, frame, args[1], Some(TypeId::USIZE))?;
                    let at = self.expr_span(file, args[1]);
                    if delta.val.holds_runtime() {
                        if !self.coercion_ok(delta.ty, TypeId::USIZE, false) {
                            self.err_coercion(file, at, delta.ty, TypeId::USIZE);
                            return None;
                        }
                    } else {
                        self.coerce_comptime(file, at, delta, TypeId::USIZE);
                    }
                    TypeId::ISIZE
                } else {
                    TypeId::USIZE
                };
                if frame.mode.type_only {
                    Some(TypedComptime::new(ty, ComptimeVal::RuntimeValue))
                } else {
                    self.err_comptime_failed(
                        file,
                        span,
                        "unable to evaluate comptime expression",
                        frame.stop,
                    );
                    None
                }
            }
            "inComptime" => Some(TypedComptime::new(
                TypeId::BOOL,
                ComptimeVal::Bool(!frame.mode.folding_runtime),
            )),
            "setEvalBranchQuota" => {
                let q = self.arg_u32(file, cid, frame, *args.first()?)?;
                // Cap at 2M steps so buggy comptime loops terminate cleanly.
                self.eval_quota = self.eval_quota.max((q as usize).min(2_000_000));
                Some(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            "setRuntimeSafety" | "setFloatMode" | "branchHint" | "prefetch" | "export" => {
                // A speculative argument evaluation must not install a symbol
                // that checking the same expression will export again.
                if name == "export" && frame.mode.folding_runtime {
                    return None;
                }
                let opt = match name {
                    "setRuntimeSafety" => options::RUNTIME_SAFETY,
                    "setFloatMode" => options::FLOAT_MODE,
                    "branchHint" => options::BRANCH_HINT,
                    "prefetch" => options::PREFETCH_OPTIONS,
                    _ => options::EXPORT_OPTIONS,
                };
                let target = match args {
                    [t, _] if name == "export" => Some(self.export_target(file, cid, frame, *t)?),
                    [t, _] => Some(self.arg_val(file, cid, frame, *t, None)?),
                    _ => None,
                };
                let cv = self.builtin_option((file, cid), frame, *args.last()?, opt, false);
                match (cv, target) {
                    (Operand::Failed, _) => return None,
                    (Operand::Known(opts), Some(t)) if name == "export" => {
                        self.export_symbol(file, span, t, &opts)
                    }
                    _ => {}
                }
                Some(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            "extern" => {
                let ty = self.arg_type(file, cid, frame, *args.first()?)?;
                let ty_span = self.expr_span(file, args[0]);
                let opt = options::EXTERN_OPTIONS;
                let opts = self.builtin_option((file, cid), frame, *args.get(1)?, opt, false);
                self.extern_symbol((file, span), (ty, ty_span), &opts.known()?)
            }
            "compileLog" => {
                let mut out = Vec::with_capacity(args.len());
                for &a in args {
                    let text = match self.arg_operand(file, cid, frame, a, &ResultLoc::None) {
                        Some(v) => {
                            format!(
                                "@as({}, {})",
                                self.types.type_name(v.ty),
                                (self.types).value_text(&v.val, v.ty, &|p| {
                                    p.as_bytes(&self.heap, &self.types)
                                })
                            )
                        }
                        None => String::from("[unresolved]"),
                    };
                    out.push(text);
                }
                self.push_compile_log(file, span, out.join(", "));
                Some(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            "compileError" => {
                let msg = args
                    .first()
                    .and_then(|&a| self.arg_val(file, cid, frame, a, None))
                    .and_then(|cv| cv.val.as_bytes(&self.heap, &self.types))
                    .and_then(|b| String::from_utf8(b).ok())
                    .unwrap_or_else(|| String::from("compile error"));
                self.err(file, span, msg);
                None
            }
            "embedFile" => {
                let p = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let bytes = p.val.as_bytes(&self.heap, &self.types)?;
                let key = (file, String::from_utf8(bytes).ok()?);
                if !self.config.embedded_files.contains_key(&key)
                    && let Some(data) =
                        (self.config.embed_loader.clone()).and_then(|load| (load.0)(file, &key.1))
                {
                    self.config.embedded_files.insert(key.clone(), data);
                }
                let Some(data) = self.config.embedded_files.get(&key).cloned() else {
                    self.err(
                        file,
                        span,
                        format!("cannot embed `{}`: no such file", key.1),
                    );
                    return None;
                };
                let arr_ty =
                    self.types
                        .intern_array(data.len() as u64, TypeId::U8, Some(Sentinel::ZERO));
                let ptr_ty = self.types.intern_one_ptr(arr_ty, true);
                Some(TypedComptime::new(
                    ptr_ty,
                    ComptimeVal::Ptr(ComptimePtr::Bytes {
                        bytes: data.into(),
                        offset: 0,
                        nul_terminated: true,
                        within: None,
                    }),
                ))
            }
            "memcpy" | "memmove" => {
                // Comptime `@memcpy(dest, src)`; the source is read whole
                // first, so an overlap copies as `@memmove` does.
                let dst = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let src = self.arg_val(file, cid, frame, *args.get(1)?, None)?;
                let site = EvalSite { file, cid, span };
                self.eval_copy(site, frame, args, [&dst, &src], name == "memmove")
                    .then(|| TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            "memset" => {
                let dst = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let at = self.expr_span(file, args[0]);
                let elem = self.memset_element(file, at, dst.ty)?;
                let val = self.arg_val(file, cid, frame, *args.get(1)?, Some(elem))?;
                let val = self.coerce_comptime(file, span, val, elem);
                if !(frame.mode.type_only && dst.val.holds_runtime()) {
                    self.exec_comptime_memset((file, span), &dst, &val);
                }
                Some(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            "src" => self.eval_comptime_src(file, span),
            "breakpoint" if frame.mode.type_only => {
                Some(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            "trap" | "panic" if frame.mode.type_only => Some(TypedComptime::new(
                TypeId::NORETURN,
                ComptimeVal::RuntimeValue,
            )),
            "panic" => {
                let msg = args
                    .first()
                    .and_then(|&a| self.arg_val(file, cid, frame, a, None))
                    .and_then(|cv| cv.val.as_bytes(&self.heap, &self.types))
                    .and_then(|b| String::from_utf8(b).ok())
                    .unwrap_or_else(|| String::from("comptime panic"));
                self.err(file, span, format!("comptime panic: {msg}"));
                None
            }
            _ => self.eval_comptime_value_builtin(site, frame, name, args, target_ty),
        }
    }

    /// Whether `e` is a chain of pointer casts that includes `@ptrCast` or
    /// `@alignCast`, which take a result type.
    pub(crate) fn ptr_cast_chain_has_dest(&self, file: FileId, mut e: ExprId) -> bool {
        let ast = &self.files[file.0 as usize].ast;
        while let ExprKind::BuiltinCall { name, args } = &ast.expr(e).kind {
            match name.as_str() {
                "ptrCast" | "alignCast" => return true,
                "constCast" | "volatileCast" if args.len() == 1 => e = args[0],
                _ => return false,
            }
        }
        false
    }

    /// Whether `e` is a chain of pointer casts around `@fieldParentPtr`, which
    /// takes the chain's result type as Zig's single cast instruction does.
    fn cast_chain_ends_in_field_parent_ptr(&self, file: FileId, mut e: ExprId) -> bool {
        let ast = &self.files[file.0 as usize].ast;
        while let ExprKind::BuiltinCall { name, args } = &ast.expr(e).kind {
            match name.as_str() {
                "fieldParentPtr" => return true,
                "ptrCast" | "alignCast" | "constCast" | "volatileCast" | "addrSpaceCast"
                    if args.len() == 1 =>
                {
                    e = args[0]
                }
                _ => return false,
            }
        }
        false
    }

    /// `@fieldParentPtr(fname, ptr)` at comptime, of the pointer type `dst`:
    /// the pointer to the parent whose field `fname` `ptr` points to, under
    /// the checks of Zig's `zirFieldParentPtr`.
    /// Zig's rule that `@fieldParentPtr` not increase the alignment of the
    /// pointer unless an `@alignCast` wraps it: the field pointer the parent
    /// pointer type `dst` implies for field `idx` is aligned as Zig's
    /// `fieldPtrAlign` gives, and `dst` asks for no more. Reports and
    /// returns false when it does.
    pub(crate) fn field_parent_ptr_aligned(
        &mut self,
        file: FileId,
        span: Span,
        field_ptr: ExprId,
        dst: TypeId,
        idx: usize,
    ) -> bool {
        let TypeKind::Pointer(p) = self.types.get(dst).clone() else {
            return true;
        };
        if self.files[file.0 as usize]
            .ast
            .align_cast_parents
            .contains(&field_ptr)
        {
            return true;
        }
        let parent_align = match p.align {
            Some(a) if a > 0 => u64::from(a),
            _ => self.align_of(p.child),
        };
        let (field_align, field) = match self.types.get(p.child).clone() {
            TypeKind::Struct(s) if s.fields[idx].is_comptime => return true,
            TypeKind::Struct(s) => {
                let f = &s.fields[idx];
                let natural = if f.align != 0 {
                    f.align
                } else {
                    self.align_of(f.ty)
                };
                let field_align = match s.layout {
                    ContainerLayout::Packed => parent_align,
                    ContainerLayout::Extern if f.offset == 0 => parent_align,
                    ContainerLayout::Extern => parent_align.min(1 << f.offset.trailing_zeros()),
                    ContainerLayout::Auto => parent_align.min(natural),
                };
                let field = match s.is_tuple {
                    true => format!("tuple field '{idx}'"),
                    false => format!("struct field '{}'", f.name),
                };
                (field_align, field)
            }
            TypeKind::Union(u) => {
                let f = &u.fields[idx];
                let natural = if f.align != 0 {
                    f.align
                } else {
                    self.align_of(f.ty)
                };
                let field_align = match u.layout {
                    ContainerLayout::Auto => parent_align.min(natural),
                    _ => parent_align,
                };
                (field_align, format!("union field '{}'", f.name))
            }
            _ => return true,
        };
        if field_align >= parent_align {
            return true;
        }
        let ptr_name = self.types.type_name(dst);
        let notes = vec![
            (
                span,
                format!("parent pointer type `{ptr_name}` has alignment {parent_align}"),
            ),
            (span, format!("{field} limits alignment to {field_align}")),
            (
                span,
                String::from("use @alignCast to assert pointer alignment"),
            ),
        ];
        self.err_with_notes(
            file,
            span,
            "@fieldParentPtr increases pointer alignment",
            notes,
        );
        false
    }

    fn comptime_field_parent_ptr(
        &mut self,
        file: FileId,
        (name_at, ptr_at, span): (Span, Span, Span),
        (fname, field_ptr): (&str, ExprId),
        ptr: TypedComptime,
        dst: TypeId,
    ) -> Option<TypedComptime> {
        let parent = match self.types.get(dst) {
            TypeKind::Pointer(p) => p.child,
            _ => return None,
        };
        self.ensure_fields(parent);
        let field = match self.types.get(parent) {
            TypeKind::Struct(s) => {
                (s.fields.iter().position(|f| f.name == fname)).map(|i| (i, s.fields[i].offset))
            }
            TypeKind::Union(u) => {
                (u.fields.iter().position(|f| f.name == fname)).map(|i| (i, u.payload_offset))
            }
            _ => None,
        };
        let Some((idx, offset)) = field else {
            if !self.report_missing_field(file, name_at, parent, fname) {
                let name = self.types.type_name(parent);
                self.err(
                    file,
                    span,
                    format!("expected pointer to struct or union; found `*{name}`"),
                );
            }
            return None;
        };
        if !self.field_parent_ptr_aligned(file, span, field_ptr, dst, idx) {
            return None;
        }
        let val = match ptr.val {
            ComptimeVal::RuntimeValue => ComptimeVal::RuntimeValue,
            ComptimeVal::Ptr(ComptimePtr::Global { id, offset: at }) => {
                ComptimeVal::Ptr(ComptimePtr::Global {
                    id,
                    offset: at - offset as i64,
                })
            }
            ComptimeVal::Ptr(ComptimePtr::Slot {
                slot,
                mut path,
                offset: 0,
            }) if matches!(path.last(), Some(ComptimePathStep::Field(_)))
                && self
                    .heap
                    .path_type(&self.types, slot, &path[..path.len() - 1])
                    == parent =>
            {
                if let Some(&ComptimePathStep::Field(at)) = path.last()
                    && at != idx
                {
                    let name = self.types.type_name(parent);
                    let msg = format!(
                        "field `{fname}` has index `{idx}` but pointer value is index `{at}` of struct `{name}`"
                    );
                    self.err(file, span, msg);
                    return None;
                }
                path.pop();
                ComptimeVal::Ptr(ComptimePtr::Slot {
                    slot,
                    path,
                    offset: 0,
                })
            }
            _ => {
                self.err(file, ptr_at, "pointer value not based on parent struct");
                return None;
            }
        };
        Some(TypedComptime::new(dst, val))
    }

    /// The comptime conversions, casts and arithmetic; the rest go to
    /// [`Self::eval_comptime_vector_builtin`].
    fn eval_comptime_value_builtin(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        let EvalSite { file, cid, span } = site;
        match name {
            "as" => {
                let dst = self.arg_type(file, cid, frame, *args.first()?)?;
                let val = self.arg_operand(file, cid, frame, *args.get(1)?, &ResultLoc::Ty(dst))?;
                Some(self.coerce_comptime(file, span, val, dst))
            }
            "intCast" | "truncate" | "floatCast" | "floatFromInt" | "intToFloat"
            | "intFromFloat" => {
                let dst = self.require_result_type(file, span, name, target_ty)?;
                let val = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let at = self.expr_span(file, args[0]);
                if !self.check_cast_types(file, span, name, dst, at, val.ty) {
                    return None;
                }
                self.numeric_cast(name, file, span, val, dst)
            }
            "intFromBool" => {
                let val = self.arg_val(file, cid, frame, *args.first()?, None)?;
                self.int_from_bool(file, span, val)
            }
            "intFromEnum" | "backingInt" => {
                let val = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let dst = self
                    .backing_int_result(val.ty)
                    .or(target_ty)
                    .unwrap_or(TypeId::COMPTIME_INT);
                let v = self.fold_backing_int(val, dst)?;
                match target_ty {
                    Some(t) if t != v.ty => Some(self.coerce_comptime(file, span, v, t)),
                    _ => Some(v),
                }
            }
            "enumFromInt" => {
                let dst = self.require_result_type(file, span, name, target_ty)?;
                self.ensure_type_laid_out(dst);
                let val = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let at = self.expr_span(file, args[0]);
                if !self.check_cast_types(file, span, name, dst, at, val.ty) {
                    return None;
                }
                self.enum_from_int(file, span, dst, val)
            }
            "fromBackingInt" => {
                let dst = self.require_result_type(file, span, name, target_ty)?;
                self.ensure_type_laid_out(dst);
                let backing = self.types.backing_int_of(dst);
                let val = self.arg_val(file, cid, frame, *args.first()?, backing)?;
                let val = match backing {
                    Some(b) => self.coerce_comptime(file, span, val, b),
                    None => val,
                };
                Some(self.backing_value_as(val, dst))
            }
            "intFromError" => {
                let val = self.arg_val(file, cid, frame, *args.first()?, None)?;
                self.int_from_error(file, self.expr_span(file, args[0]), val)
            }
            "errorFromInt" => {
                let val = self.arg_val(file, cid, frame, *args.first()?, Some(TypeId::U16))?;
                let val = self.coerce_comptime(file, span, val, TypeId::U16);
                let code = val.val.as_int().unwrap_or(0) as u16;
                Some(TypedComptime::new(
                    TypeId::ANYERROR,
                    ComptimeVal::Error(code),
                ))
            }
            "errorName" | "tagName" => {
                let val = self.arg_val(file, cid, frame, *args.first()?, None)?;
                self.builtin_name_value(name, val)
            }
            "errorCast" => {
                let val = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let Some(dst) = target_ty else {
                    self.err(file, span, "@errorCast must have a known result type");
                    return None;
                };
                let (_, dst_set) = self.error_cast_sets(file, span, val.ty, dst)?;
                let to_eu = matches!(self.types.get(dst), TypeKind::ErrorUnion { .. });
                let out = match val.val {
                    ComptimeVal::Error(c) | ComptimeVal::ErrorUnion(Err(c)) => {
                        if !self.error_set_holds(dst_set, c) {
                            let name = self.types.error_names[usize::from(c) - 1].clone();
                            let set = self.types.type_name(dst_set);
                            let msg = format!("'error.{name}' not a member of error set '{set}'");
                            self.err(file, span, msg);
                            return None;
                        }
                        match to_eu {
                            true => ComptimeVal::ErrorUnion(Err(c)),
                            false => ComptimeVal::Error(c),
                        }
                    }
                    v => v,
                };
                Some(TypedComptime::new(dst, out))
            }
            "ptrCast" | "alignCast" | "constCast" | "volatileCast" => {
                let inner =
                    (target_ty).filter(|_| self.cast_chain_ends_in_field_parent_ptr(file, args[0]));
                let val = self.arg_val(file, cid, frame, *args.first()?, inner)?;
                let own = match name {
                    "constCast" => self.types.without_qualifier(val.ty, true),
                    "volatileCast" => self.types.without_qualifier(val.ty, false),
                    _ => val.ty,
                };
                // A chain of only `@constCast` and `@volatileCast` has the
                // operand's type, then coerces to the result type.
                if matches!(name, "constCast" | "volatileCast")
                    && !self.ptr_cast_chain_has_dest(file, args[0])
                {
                    let out = TypedComptime::new(own, val.val);
                    return Some(match target_ty {
                        Some(tt) => self.coerce_comptime(file, span, out, tt),
                        None => out,
                    });
                }
                let dst = target_ty.unwrap_or(own);
                self.ensure_pointee_layout(val.ty);
                self.ensure_pointee_layout(dst);
                self.cast_known_pointer(file, span, name, val, dst)
            }
            "ptrFromInt" => {
                let dst = self.require_result_type(file, span, name, target_ty)?;
                let val = self.arg_val(file, cid, frame, *args.first()?, None)?;
                self.ensure_pointee_layout(dst);
                Some(self.pointer_from_integer(val, dst))
            }
            "intFromPtr" => {
                let val = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let at = self.expr_span(file, args[0]);
                let ty = self.int_from_ptr_type(file, at, val.ty)?;
                self.int_from_ptr(val, ty)
            }
            "addWithOverflow" | "subWithOverflow" | "mulWithOverflow" => {
                let &[lhs, rhs] = args else { return None };
                let a = self.arg_val(file, cid, frame, lhs, None)?;
                let b = self.arg_val(file, cid, frame, rhs, None)?;
                let (a_at, b_at) = (self.expr_span(file, lhs), self.expr_span(file, rhs));
                let (pa, pb) = (Peer::valued(&a, Some(a_at)), Peer::valued(&b, Some(b_at)));
                let ty = self.peer_type_at(file, span, pa, pb);
                let a = self.coerce_comptime(file, span, a, ty);
                let b = self.coerce_comptime(file, span, b, ty);
                if !self.check_overflow_type(file, span, ty) {
                    return None;
                }
                self.comptime_overflow_op(name, ty, &a.val, &b)
            }
            "bitCast" => {
                let dst = self.require_result_type(file, span, name, target_ty)?;
                let val = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let at = self.expr_span(file, args[0]);
                self.check_bitcast(file, span, at, val.ty, dst);
                Some(self.comptime_bitcast(val, dst))
            }
            "min" | "max" => {
                let is_max = name == "max";
                let mut vals = Vec::with_capacity(args.len());
                for &a in args {
                    let at = self.expr_span(file, a);
                    let v = self.arg_val(file, cid, frame, a, None)?;
                    if !self.check_numeric_operand(file, at, name, v.ty) {
                        return None;
                    }
                    vals.push((v, at));
                }
                self.comptime_min_max(file, span, &vals, is_max)
            }
            "abs" => {
                let v = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let at = self.expr_span(file, args[0]);
                if !self.check_numeric_operand(file, at, name, v.ty) {
                    return None;
                }
                self.comptime_abs(v)
            }
            "sqrt" | "sin" | "cos" | "tan" | "exp" | "exp2" | "log" | "log2" | "log10"
            | "floor" | "ceil" | "trunc" | "round" => {
                let rounds = matches!(name, "floor" | "ceil" | "trunc" | "round");
                let int_dst = target_ty
                    .filter(|&t| self.types.is_int(t))
                    .filter(|_| rounds);
                let arg = *args.first()?;
                let at = self.expr_span(file, arg);
                let operand = self.float_operand_loc(file, at, name, target_ty).ok()?;
                let v = self.arg_val_rl(file, cid, frame, arg, &operand)?;
                let v = match operand {
                    ResultLoc::Ty(t) if !v.val.holds_runtime() => {
                        self.coerce_comptime(file, span, v, t)
                    }
                    _ => v,
                };
                let to_result = rounds && target_ty.is_some();
                if !self.check_float_math_operand(file, at, v.ty, to_result) {
                    return None;
                }
                self.unary_math_value(file, span, name, v, int_dst)
            }
            "mulAdd" => {
                let &[dst, a, b, c] = args else {
                    return None;
                };
                let ty = self.arg_type(file, cid, frame, dst)?;
                let mut operand = |arg| {
                    let v = self.arg_val(file, cid, frame, arg, Some(ty))?;
                    let at = self.expr_span(file, arg);
                    Some(self.coerce_comptime(file, at, v, ty).val)
                };
                let values = [operand(a)?, operand(b)?, operand(c)?];
                self.mul_add_value(file, span, ty, values)
            }
            "divExact" | "divTrunc" | "divFloor" | "divCeil" | "mod" | "rem" => {
                // Zig gives the operands no result type: they resolve as peers.
                let a = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let b = self.arg_val(file, cid, frame, *args.get(1)?, None)?;
                let at = [args[0], args[1]].map(|e| self.expr_span(file, e));
                self.comptime_div_builtin(file, (span, at), name, a, b)
            }
            "popCount" | "clz" | "ctz" | "bitReverse" | "byteSwap" => {
                let v = self.arg_val(file, cid, frame, *args.first()?, None)?;
                let at = self.expr_span(file, args[0]);
                self.bit_builtin_value(file, at, name, v)
            }
            "shlExact" | "shrExact" | "shlWithOverflow" => {
                let &[lhs, rhs] = args else { return None };
                let a = self.arg_val(file, cid, frame, lhs, None)?;
                let count = self.shift_builtin_count_type(file, span, name, lhs, a.ty)?;
                let at = self.expr_span(file, rhs);
                let cp = self.checkpoint();
                let b = self.arg_val(file, cid, frame, rhs, Some(count))?;
                let b = self.coerce_comptime(file, at, b, count);
                if self.reported_since(cp) || !self.check_builtin_shift(file, at, a.ty, &b.val) {
                    return None;
                }
                if name == "shlWithOverflow" {
                    self.comptime_overflow_op(name, a.ty, &a.val, &b)
                } else {
                    self.comptime_exact_shift(file, span, name, a, b)
                }
            }
            _ => self.eval_comptime_vector_builtin(site, frame, name, args, target_ty),
        }
    }

    /// The comptime vector builtins.
    fn eval_comptime_vector_builtin(
        &mut self,
        site: EvalSite,
        frame: &mut EvalFrame,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        let EvalSite { file, cid, span } = site;
        match name {
            "splat" => {
                let dst = target_ty?;
                let (len, elem_ty, is_vec) = match self.types.get(dst).clone() {
                    TypeKind::Array(a) => (a.len as usize, a.child, false),
                    TypeKind::Vector(v) => (v.len as usize, v.child, true),
                    _ => return None,
                };
                let elem = self.arg_val(file, cid, frame, *args.first()?, Some(elem_ty))?;
                let coerced = self.coerce_comptime(file, span, elem, elem_ty);
                let elems = vec![coerced.val; len].into();
                let v = if is_vec {
                    ComptimeVal::Vector(elems)
                } else {
                    ComptimeVal::Array(elems)
                };
                Some(TypedComptime::new(dst, v))
            }
            "shuffle" => {
                let elem = self.arg_type(file, cid, frame, args[0])?;
                let a = self.arg_val(file, cid, frame, args[1], None)?;
                let b = self.arg_val(file, cid, frame, args[2], None)?;
                let mask = self.arg_val(file, cid, frame, args[3], None)?;
                let plan = self.shuffle_plan(file, args, elem, [a.ty, b.ty], Some(mask))?;
                let (a_at, b_at) = (self.expr_span(file, args[1]), self.expr_span(file, args[2]));
                let a = self.coerce_comptime(file, a_at, a, plan.a);
                let b = self.coerce_comptime(file, b_at, b, plan.b);
                self.fold_shuffle(&plan, &a, &b)
            }
            "select" => {
                let elem = self.arg_type(file, cid, frame, args[0])?;
                let pred = self.arg_val(file, cid, frame, args[1], None)?;
                let (mask, result) = self.select_types(file, args, elem, pred.ty)?;
                let a = self.arg_val(file, cid, frame, args[2], None)?;
                let b = self.arg_val(file, cid, frame, args[3], None)?;
                let [p_at, a_at, b_at] = [1, 2, 3].map(|i| self.expr_span(file, args[i]));
                let pred = self.coerce_comptime(file, p_at, pred, mask);
                let a = self.coerce_comptime(file, a_at, a, result);
                let b = self.coerce_comptime(file, b_at, b, result);
                self.fold_select(result, &pred, &a, &b)
            }
            "reduce" => {
                let opt = options::REDUCE_OP;
                let at = self.expr_span(file, args[0]);
                let op = match self.builtin_option((file, cid), frame, args[0], opt, false) {
                    Operand::Known(cv) => Some(self.reduce_op(file, at, &cv)?),
                    Operand::Runtime => None,
                    Operand::Failed => return None,
                };
                let v = self.arg_val(file, cid, frame, args[1], None)?;
                let at = self.expr_span(file, args[1]);
                self.reduce_value(file, at, op, v)
            }
            _ => {
                self.err(
                    file,
                    span,
                    format!("unsupported comptime builtin `@{name}`"),
                );
                None
            }
        }
    }

    /// The memory index of `@wasmMemorySize` or `@wasmMemoryGrow`.
    pub(super) fn wasm_memory_index(
        &mut self,
        site: EvalSite,
        env: &EvalEnv,
        name: &str,
        arg: ExprId,
    ) -> Option<i128> {
        let EvalSite { file, cid, span } = site;
        let reason = "wasm memory index must be comptime-known";
        let index = self.resolve_comptime_int(file, cid, env, arg, TypeId::U32, reason)?;
        let target = self.config.target;
        if target.is_wasm() {
            return Some(index);
        }
        let arch = crate::zig::stdlib::target_tags(target).0;
        let msg = format!(
            "builtin @{name} is available when targeting WebAssembly; targeted CPU architecture \
             is {arch}"
        );
        self.err(file, span, msg);
        None
    }

    /// All three operands of `@mulAdd` take the explicit type. Check it
    /// before deciding whether the fused operation can be folded.
    pub(super) fn mul_add_value(
        &mut self,
        file: FileId,
        span: Span,
        ty: TypeId,
        values: [ComptimeVal; 3],
    ) -> Option<TypedComptime> {
        use ComptimeVal::{Float, RuntimeValue, Undef, Vector};
        if !self.check_float_math_operand(file, span, ty, false) {
            return None;
        }
        if values.iter().any(ComptimeVal::holds_runtime) {
            return Some(TypedComptime::new(ty, RuntimeValue));
        }
        let fmt = float_format(&self.types, self.types.scalar_type(ty));
        let lane = |i: usize| {
            let [a, b, c] = values.each_ref().map(|v| match v {
                Vector(es) => es.get(i),
                _ => Some(v),
            });
            match (a?, b?, c?) {
                (Float(x), Float(y), Float(z)) => Some(Float(x.mul_add(*y, *z, fmt))),
                (Undef, _, _) | (_, Undef, _) | (_, _, Undef) => Some(Undef),
                _ => None,
            }
        };
        let val = match self.types.get(ty) {
            TypeKind::Vector(v) => Vector((0..v.len as usize).map(lane).collect::<Option<_>>()?),
            _ => lane(0)?,
        };
        Some(TypedComptime::new(ty, val))
    }

    /// The operation of `@reduce` that `op` names; `None` after an error.
    pub(crate) fn reduce_op(
        &mut self,
        file: FileId,
        span: Span,
        op: &TypedComptime,
    ) -> Option<HirReduceOp> {
        use HirReduceOp::*;
        let tags = [
            ("And", And),
            ("Or", Or),
            ("Xor", Xor),
            ("Min", Min),
            ("Max", Max),
            ("Add", Add),
            ("Mul", Mul),
        ];
        self.option_tag(file, span, op, ("ReduceOp", &tags))
    }

    /// Check the operand of `@reduce` before folding a known vector or
    /// emitting a reduction. Only speculative evaluation can lack the op.
    pub(super) fn reduce_value(
        &mut self,
        file: FileId,
        at: Span,
        op: Option<HirReduceOp>,
        v: TypedComptime,
    ) -> Option<TypedComptime> {
        use HirReduceOp::*;
        let TypeKind::Vector(vec) = self.types.get(v.ty) else {
            let name = self.types.type_name(v.ty);
            self.err(file, at, format!("expected vector, found `{name}`"));
            return None;
        };
        let elem = vec.child;
        let Some(op) = op else {
            return Some(TypedComptime::new(elem, ComptimeVal::RuntimeValue));
        };
        let integer = self.types.int_info(elem).is_some();
        let expected = match op {
            And | Or | Xor if !integer && elem != TypeId::BOOL => Some("integer or boolean"),
            Add | Mul | Min | Max if !integer && self.types.float_bits(elem).is_none() => {
                Some("integer or float")
            }
            _ => None,
        };
        if let Some(expected) = expected {
            let name = self.types.type_name(v.ty);
            let msg =
                format!("@reduce operation '{op:?}' requires {expected} operand; found `{name}`");
            self.err(file, at, msg);
            return None;
        }
        if vec.len == 0 {
            self.err(
                file,
                at,
                "@reduce operation requires a vector with nonzero length",
            );
            return None;
        }
        if v.val.holds_runtime() {
            return Some(TypedComptime::new(elem, ComptimeVal::RuntimeValue));
        }
        if matches!(v.val, ComptimeVal::Undef) {
            return Some(TypedComptime::new(elem, ComptimeVal::Undef));
        }
        let mut lanes = self.extract_val_list(&v.val)?.into_iter();
        let mut acc = lanes.next()?;
        for cur in lanes {
            if integer {
                let a = TypedComptime::new(elem, acc);
                let b = TypedComptime::new(elem, cur);
                acc = self.reduce_int(file, at, op, a, b)?.val;
                continue;
            }
            use ComptimeVal::{Bool, Float, Undef};
            acc = match (op, acc, cur) {
                (Add, Float(x), Float(y)) => Float(x.add(y, float_format(&self.types, elem))),
                (Mul, Float(x), Float(y)) => Float(x.mul(y, float_format(&self.types, elem))),
                (Min, Float(x), Float(y)) => Float(x.min(y)),
                (Max, Float(x), Float(y)) => Float(x.max(y)),
                (And, Bool(x), Bool(y)) => Bool(x && y),
                (Or, Bool(x), Bool(y)) => Bool(x || y),
                (Xor, Bool(x), Bool(y)) => Bool(x ^ y),
                (_, Undef, _) | (_, _, Undef) => Undef,
                _ => return None,
            };
        }
        Some(TypedComptime::new(elem, acc))
    }

    /// One step of an integer `@reduce` at the lane type of `a`. `.Add` and
    /// `.Mul` wrap.
    fn reduce_int(
        &mut self,
        file: FileId,
        span: Span,
        op: HirReduceOp,
        a: TypedComptime,
        b: TypedComptime,
    ) -> Option<TypedComptime> {
        let bop = match op {
            HirReduceOp::Add => BinaryOp::AddWrap,
            HirReduceOp::Mul => BinaryOp::MulWrap,
            HirReduceOp::And => BinaryOp::BitAnd,
            HirReduceOp::Or => BinaryOp::BitOr,
            HirReduceOp::Xor => BinaryOp::BitXor,
            HirReduceOp::Min | HirReduceOp::Max => {
                let lt = self.eval_binary_values(file, span, BinaryOp::Lt, a.clone(), b.clone());
                let super::eval::EvalFlow::Value(TypedComptime {
                    val: ComptimeVal::Bool(lt),
                    ..
                }) = lt
                else {
                    return None;
                };
                return Some(if lt == (op == HirReduceOp::Min) { a } else { b });
            }
        };
        match self.eval_binary_values(file, span, bop, a, b) {
            super::eval::EvalFlow::Value(v) => Some(v),
            _ => None,
        }
    }

    /// `@src()`: a `std.builtin.SourceLocation` for the call -- its module, its
    /// file relative to the module's root directory, the function or test
    /// it is in, and its line and column.
    fn eval_comptime_src(&mut self, file: FileId, span: Span) -> Option<TypedComptime> {
        let ty = self.std_builtin_type("SourceLocation")?;
        let module = self.module_of(file);
        let path = self.files[file.0 as usize].sub_path.clone();
        let f = &self.files[file.0 as usize];
        let lc = f.line_map.line_col(span.start);
        let fn_name = enclosing_fn_name(&f.ast, span).unwrap_or_default();
        let str_ty = self
            .types
            .intern_slice(TypeId::U8, true, Some(Sentinel::ZERO));
        let mut vals = Vec::new();
        for s in [module, path, fn_name] {
            let lit = self.string_literal(s.into_bytes());
            vals.push(self.coerce_comptime(file, span, lit, str_ty).val);
        }
        vals.extend([lc.line, lc.col].map(|n| ComptimeVal::Int(i128::from(n))));
        Some(TypedComptime::new(ty, ComptimeVal::Struct(vals.into())))
    }

    /// The name of `file`'s namespace: its module-relative path with `.` for
    /// each separator and no extension.
    pub(crate) fn file_namespace_name(&self, file: FileId) -> String {
        let path = &self.files[file.0 as usize].sub_path;
        let base = path.rfind(['/', '\\']).map_or(0, |i| i + 1);
        let stem = path[base..]
            .rfind('.')
            .filter(|&i| i > 0)
            .map_or(path.as_str(), |i| &path[..base + i]);
        stem.replace(['/', '\\'], ".")
    }

    /// The fully qualified name of what holds `span` in `cid`: the innermost
    /// function or test there whose body holds it (a test is `test.name`),
    /// or, with `vars`, a container-level variable whose initializer does,
    /// or else `cid`.
    pub(crate) fn scope_name(
        &self,
        file: FileId,
        cid: ContainerId,
        span: Span,
        vars: bool,
    ) -> String {
        let container = &self.containers[cid.0 as usize];
        let base = self.types.type_name(container.ty);
        // A declaration that holds `cid` itself is part of `base` already.
        let within = container.parent.map(|_| container.span);
        match enclosing_decl(&self.files[file.0 as usize].ast, span, vars, within) {
            Some((name, true)) => format!("{base}.test.{name}"),
            Some((name, false)) => format!("{base}.{name}"),
            None => base,
        }
    }

    pub(super) fn is_container_expr(&self, file: FileId, expr: ExprId) -> bool {
        matches!(
            self.files[file.0 as usize].ast.expr(expr).kind,
            ExprKind::Container { .. }
        )
    }

    /// Only the immediate initializer or returned expression gets a name.
    /// Nested anonymous containers are named after their enclosing scope.
    pub(super) fn named_container(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        expr: ExprId,
        name: String,
    ) -> TypedComptime {
        let ty = self.instantiate_container(file, cid, env, expr, Some(name));
        TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(ty))
    }

    pub(super) fn local_container(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        expr: ExprId,
        var: &str,
    ) -> TypedComptime {
        let name = self.local_type_name(file, cid, expr, var);
        self.named_container(file, cid, env, expr, name)
    }

    /// The name of the type that `expr`, the initializer of the local `var`,
    /// makes.
    pub(super) fn local_type_name(
        &self,
        file: FileId,
        cid: ContainerId,
        expr: ExprId,
        var: &str,
    ) -> String {
        let scope = self.scope_name(file, cid, self.expr_span(file, expr), false);
        format!("{scope}.{var}")
    }

    /// `Fn(arg,...)`, the name of a container a call of `name` in `cid` with
    /// `args` returns, when each argument has a printed form.
    pub(crate) fn fn_type_name(
        &self,
        cid: ContainerId,
        name: &str,
        args: &[TypedComptime],
    ) -> Option<String> {
        let parent = self.types.type_name(self.containers[cid.0 as usize].ty);
        let args = (args.iter())
            .map(|a| match (&a.val, self.types.get(a.ty)) {
                (ComptimeVal::Type(t), _) => Some(self.types.type_name(*t)),
                (ComptimeVal::Int(_) | ComptimeVal::BigInt(_), TypeKind::Enum(e)) => e
                    .field_with(&self.types, &a.val)
                    .map(|f| format!(".{}", f.name)),
                (ComptimeVal::Int(v), _) => Some(format!("{v}")),
                (ComptimeVal::Bool(b), _) => Some(format!("{b}")),
                (ComptimeVal::EnumLiteral(s), _) => Some(format!(".{s}")),
                (ComptimeVal::Null, _) => Some(String::from("null")),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        Some(format!("{parent}.{name}({})", args.join(",")))
    }

    /// The name of the module `file` belongs to.
    pub(crate) fn module_of(&self, file: FileId) -> String {
        let root = self.module_root_of(file);
        self.files[root.0 as usize].name.clone()
    }

    pub fn eval_comptime_field_access(
        &mut self,
        file: FileId,
        _cid: ContainerId,
        base: TypedComptime,
        fname: &str,
        span: Span,
    ) -> Option<TypedComptime> {
        self.eval_field_in(file, base, fname, span, EvalMode::COMPTIME)
    }

    pub(super) fn eval_field_in(
        &mut self,
        file: FileId,
        base: TypedComptime,
        fname: &str,
        span: Span,
        mode: EvalMode,
    ) -> Option<TypedComptime> {
        // Dereference pointer to struct/array/container if needed.
        let mut cur_ty = base.ty;
        let mut cur_val = base.val;
        if let TypeKind::Pointer(p) = self.types.get(cur_ty).clone() {
            if p.size == PtrSize::Slice {
                match fname {
                    "len" => {
                        if matches!(cur_val, ComptimeVal::RuntimeValue) {
                            return Some(TypedComptime::new(
                                TypeId::USIZE,
                                ComptimeVal::RuntimeValue,
                            ));
                        }
                        let len = match &cur_val {
                            ComptimeVal::Slice { len, .. } => *len,
                            ComptimeVal::Bytes(b) => b.len(),
                            _ => 0,
                        };
                        return Some(TypedComptime::new(
                            TypeId::USIZE,
                            ComptimeVal::Int(len as i128),
                        ));
                    }
                    "ptr" => {
                        let mptr_ty = self.types.intern_ptr(PtrTypeInfo {
                            size: PtrSize::Many,
                            ..p.clone()
                        });
                        if matches!(cur_val, ComptimeVal::RuntimeValue) {
                            return Some(TypedComptime::new(mptr_ty, ComptimeVal::RuntimeValue));
                        }
                        let ptr = match cur_val {
                            ComptimeVal::Slice { ptr, .. } => ptr,
                            ComptimeVal::Bytes(b) => ComptimePtr::Bytes {
                                bytes: b,
                                offset: 0,
                                nul_terminated: p.sentinel == Some(Sentinel::ZERO),
                                within: None,
                            },
                            _ => ComptimePtr::Null,
                        };
                        return Some(TypedComptime::new(mptr_ty, ptr.into_val()));
                    }
                    _ => {}
                }
            } else if p.size == PtrSize::One {
                // Auto-dereference `ptr.field` or `ptr.len` for `*[N]T`.
                if let TypeKind::Array(a) = self.types.get(p.child).clone() {
                    match fname {
                        "len" => {
                            let len = ComptimeVal::Int(i128::from(a.len));
                            return Some(TypedComptime::new(TypeId::USIZE, len));
                        }
                        "ptr" => {
                            let ty = self.types.intern_ptr(PtrTypeInfo {
                                size: PtrSize::Many,
                                child: a.child,
                                sentinel: a.sentinel,
                                ..p.clone()
                            });
                            return Some(TypedComptime::new(ty, cur_val));
                        }
                        _ => {}
                    }
                }
                if matches!(cur_val, ComptimeVal::RuntimeValue) {
                    cur_ty = p.child;
                } else if let Some(derefed) = self.read_comptime_ptr(&cur_val, p.child) {
                    cur_ty = p.child;
                    cur_val = derefed;
                } else if mode.type_only {
                    // A field's type does not require reading the pointer's storage.
                    cur_ty = p.child;
                    cur_val = ComptimeVal::RuntimeValue;
                }
                // `.len` and `.ptr` through a `*[]T` are the slice's.
                if matches!(self.types.get(cur_ty), TypeKind::Pointer(q) if q.size == PtrSize::Slice)
                {
                    let slice = TypedComptime::new(cur_ty, cur_val);
                    return self.eval_field_in(file, slice, fname, span, mode);
                }
            }
        }

        // If `base` is a `type` value (`ComptimeVal::Type(t)`), access container declaration or enum/error variant
        if cur_ty == TypeId::TYPE {
            let target_t = cur_val.as_type()?;
            // A declaration needs no layout: a container's tag or backing
            // type may name one of its own (`union(@This().Tag)`).
            if let Some(tcid) = self.types.container_id_of(target_t) {
                if let Some(binding) = self.resolve_container_decl(tcid, fname) {
                    return match binding {
                        DeclBinding::Comptime(cv) => Some(cv),
                        DeclBinding::FnTemplate(key) => Some(self.fn_template_value(key)),
                        DeclBinding::ExternFn { id, ty } => {
                            Some(TypedComptime::new(ty, ComptimeVal::ExternFn(id)))
                        }
                        DeclBinding::Global { ty, .. } => {
                            Some(TypedComptime::new(ty, ComptimeVal::RuntimeValue))
                        }
                    };
                }
                self.ensure_container_fields(tcid);
            }
            match self.types.get(target_t).clone() {
                TypeKind::Enum(e) => {
                    if let Some(f) = e.fields.iter().find(|f| f.name == fname) {
                        return Some(TypedComptime::new(target_t, f.value().clone()));
                    }
                }
                TypeKind::Union(u) => {
                    // A field of a tagged union type names its tag, which
                    // coerces to the union when the field has no payload.
                    if let Some(tag) = u.tag_ty
                        && let Some(f) = u.fields.iter().find(|f| f.name == fname)
                    {
                        return Some(TypedComptime::new(tag, f.tag().clone()));
                    }
                }
                TypeKind::ErrorSet(_) => {
                    let names = self.error_set_members(target_t).unwrap_or_default();
                    if names.iter().any(|n| n == fname) {
                        let code = self.intern_error(fname);
                        return Some(TypedComptime::new(target_t, ComptimeVal::Error(code)));
                    }
                }
                // `anyerror.Name` is `error.Name`, of the set of that error.
                TypeKind::AnyError => {
                    let code = self.intern_error(fname);
                    let set = self.types.intern_error_set(vec![String::from(fname)]);
                    return Some(TypedComptime::new(set, ComptimeVal::Error(code)));
                }
                _ => {}
            }
            self.err(
                file,
                span,
                format!(
                    "type `{}` has no member `{fname}`",
                    self.types.type_name(target_t)
                ),
            );
            return None;
        }

        // A pointer's child can still have lazy fields at this point, for
        // both structs and unions. Resolve them before looking up the field.
        self.ensure_fields(cur_ty);
        match self.types.get(cur_ty).clone() {
            TypeKind::Array(a) if fname == "len" => Some(TypedComptime::new(
                TypeId::USIZE,
                ComptimeVal::Int(i128::from(a.len)),
            )),
            TypeKind::Struct(s) => {
                if s.is_tuple && fname == "len" {
                    let len = ComptimeVal::Int(s.fields.len() as i128);
                    return Some(TypedComptime::new(TypeId::USIZE, len));
                }
                if let Some((idx, f)) = s.fields.iter().enumerate().find(|(_, f)| f.name == fname) {
                    if f.is_comptime
                        && let Some(ci) = f.comptime_val_idx
                    {
                        return Some(self.comptime_defaults[ci].clone());
                    }
                    if matches!(cur_val, ComptimeVal::RuntimeValue | ComptimeVal::Undef) {
                        return Some(TypedComptime::new(f.ty, cur_val));
                    }
                    if let ComptimeVal::Struct(ref vals) = cur_val
                        && let Some(v) = vals.get(idx)
                    {
                        return Some(TypedComptime::new(f.ty, v.clone()));
                    }
                }
                None
            }
            TypeKind::Union(u) => {
                if let Some((idx, f)) = u.fields.iter().enumerate().find(|(_, f)| f.name == fname) {
                    if matches!(cur_val, ComptimeVal::RuntimeValue) {
                        return Some(TypedComptime::new(f.ty, ComptimeVal::RuntimeValue));
                    }
                    if matches!(cur_val, ComptimeVal::Undef) {
                        let msg = "use of undefined value here causes illegal behavior";
                        self.err(file, span, msg);
                    }
                    if let ComptimeVal::Union {
                        field_idx,
                        ref payload,
                        ..
                    } = cur_val
                    {
                        if field_idx == idx {
                            return Some(TypedComptime::new(f.ty, (**payload).clone()));
                        }
                        if let Some(v) = self.reinterpret_union_field(cur_ty, &cur_val, idx) {
                            return Some(TypedComptime::new(f.ty, v));
                        }
                        let active = u.fields.get(field_idx).map_or("", |a| a.name.as_str());
                        let msg = format!(
                            "access of union field `{fname}` while field `{active}` is active"
                        );
                        self.err(file, span, msg);
                    }
                }
                None
            }
            _ => None,
        }
    }

    pub fn exec_comptime_memcpy(
        &mut self,
        at: (FileId, Span),
        dst: &TypedComptime,
        src: &TypedComptime,
    ) {
        let (slot, path, offset) = match &dst.val {
            ComptimeVal::Slice {
                ptr: ComptimePtr::Slot { slot, path, offset },
                ..
            }
            | ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                (*slot, path.clone(), *offset)
            }
            _ => return self.err_copied_at_run_time(at, dst),
        };
        let len = self
            .copy_operand_len(dst)
            .or_else(|| self.copy_operand_len(src));
        if let Some(elems) = self.extract_val_list(&src.val) {
            let len = len.unwrap_or(elems.len());
            for (i, elem) in elems.into_iter().take(len).enumerate() {
                let mut p = path.clone();
                p.push(ComptimePathStep::Index(offset + i));
                if !self.store_slot(at, slot, &p, elem) {
                    return;
                }
            }
        }
    }

    pub(super) fn numeric_cast(
        &mut self,
        name: &str,
        file: FileId,
        span: Span,
        val: TypedComptime,
        dst: TypeId,
    ) -> Option<TypedComptime> {
        if val.val.holds_runtime() {
            return Some(TypedComptime::new(dst, ComptimeVal::RuntimeValue));
        }
        let (TypeKind::Vector(d), TypeKind::Vector(s)) =
            (self.types.get(dst), self.types.get(val.ty))
        else {
            return self.scalar_cast(name, file, span, val, dst);
        };
        let (src_elem, dst_elem) = (s.child, d.child);
        let ComptimeVal::Vector(elems) = val.val else {
            return None;
        };
        let lanes = elems.into_iter().map(|e| {
            let lane = TypedComptime::new(src_elem, e);
            Some(self.scalar_cast(name, file, span, lane, dst_elem)?.val)
        });
        Some(TypedComptime::new(
            dst,
            ComptimeVal::Vector(lanes.collect::<Option<_>>()?),
        ))
    }

    /// The scalar `val` converted to `dst` by the numeric cast builtin `name`.
    fn scalar_cast(
        &mut self,
        name: &str,
        file: FileId,
        span: Span,
        val: TypedComptime,
        dst: TypeId,
    ) -> Option<TypedComptime> {
        match name {
            "intCast" | "truncate" => {
                let v = int_value(&self.types, &val.val, val.ty)?;
                if name == "intCast" {
                    return self.exact_int(file, span, v, dst);
                }
                let cv = int_of_type(&self.types, &v, dst, true)?;
                Some(TypedComptime::new(dst, cv))
            }
            "intFromFloat" => {
                if val.ty == TypeId::COMPTIME_INT && self.types.is_int(dst) {
                    let v = int_value(&self.types, &val.val, val.ty)?;
                    return self.exact_int(file, span, v, dst);
                }
                let fv = self.float_value(&val, val.ty)?;
                if !self.types.is_int(dst) {
                    let int = fv.to_big().unwrap_or_else(|| BigInt::from_i128(0));
                    return Some(TypedComptime::new(dst, ComptimeVal::from_big(int)));
                }
                let v = self.int_from_float(file, span, fv, dst, false)?;
                Some(TypedComptime::new(dst, v))
            }
            // `@floatCast` and `@floatFromInt` round once to `dst`.
            _ => {
                let fv = self.float_value(&val, dst)?;
                Some(TypedComptime::new(dst, ComptimeVal::Float(fv)))
            }
        }
    }

    pub(super) fn backing_value_as(&mut self, val: TypedComptime, dst: TypeId) -> TypedComptime {
        if self.types.is_packed(dst) {
            return self.comptime_bitcast(val, dst);
        }
        TypedComptime::new(dst, val.val)
    }

    pub(super) fn pointer_from_integer(&self, val: TypedComptime, dst: TypeId) -> TypedComptime {
        let out = match (self.types.get(dst), val.val) {
            (TypeKind::Optional(_), ComptimeVal::Int(0)) => ComptimeVal::Optional(None),
            (_, v) => self.ptr_of(dst, v),
        };
        TypedComptime::new(dst, out)
    }

    pub(super) fn cast_known_pointer(
        &mut self,
        file: FileId,
        span: Span,
        name: &str,
        val: TypedComptime,
        dst: TypeId,
    ) -> Option<TypedComptime> {
        // An optional pointer is cast through its payload, and the
        // result takes the optional form of `dst`.
        let Some(val) = self.ptr_payload(val) else {
            if matches!(self.types.get(dst), TypeKind::Pointer(p) if p.is_allowzero) {
                return Some(TypedComptime::new(dst, ComptimeVal::Int(0)));
            }
            if !matches!(self.types.get(dst), TypeKind::Optional(_)) {
                let msg = format!(
                    "null pointer casted to type `{}`",
                    self.types.type_name(dst)
                );
                self.err(file, span, msg);
                return None;
            }
            return Some(TypedComptime::new(dst, ComptimeVal::Optional(None)));
        };
        let dst_ptr = match self.types.get(dst) {
            TypeKind::Optional(c) => *c,
            _ => dst,
        };
        let val = self.element_ptr_as_offset(val, dst_ptr);
        let out = match name {
            "ptrCast" => self.view_cast(&val, dst_ptr).unwrap_or(val.val),
            _ => val.val,
        };
        Some(TypedComptime::new(dst, self.ptr_of(dst, out)))
    }

    /// The pointer an optional pointer `val` holds, typed as the optional's
    /// child; `None` for null. A pointer that is not optional is itself.
    fn ptr_payload(&self, val: TypedComptime) -> Option<TypedComptime> {
        let TypeKind::Optional(child) = *self.types.get(val.ty) else {
            return Some(val);
        };
        match val.val {
            ComptimeVal::Null | ComptimeVal::Optional(None) => None,
            ComptimeVal::Optional(Some(v)) => Some(TypedComptime::new(child, *v)),
            v => Some(TypedComptime::new(child, v)),
        }
    }

    /// The pointer `ptr` as a value of the pointer type `dst`: wrapped when
    /// `dst` is optional.
    fn ptr_of(&self, dst: TypeId, ptr: ComptimeVal) -> ComptimeVal {
        match self.types.get(dst) {
            TypeKind::Optional(_) => ComptimeVal::Optional(Some(Box::new(ptr))),
            _ => ptr,
        }
    }

    /// `val`, a pointer to an array element, as a pointer at that element's
    /// offset in the array, when `dst` addresses a sequence: a many-item
    /// pointer or a pointer to an array reaches the elements that follow.
    fn element_ptr_as_offset(&mut self, val: TypedComptime, dst: TypeId) -> TypedComptime {
        let TypeKind::Pointer(p) = self.types.get(dst) else {
            return val;
        };
        let row = matches!(self.types.get(val.ty), TypeKind::Pointer(sp)
            if sp.size == PtrSize::One && sp.child == p.child);
        let seq = matches!(p.size, PtrSize::Many | PtrSize::C)
            || matches!(self.types.get(p.child), TypeKind::Array(_)) && !row;
        let ComptimeVal::Ptr(ComptimePtr::Slot {
            slot,
            path,
            offset: 0,
        }) = &val.val
        else {
            return val;
        };
        let Some((ComptimePathStep::Index(i), parent)) = path.split_last() else {
            return val;
        };
        let parent_ty = self.heap.path_type(&self.types, *slot, parent);
        if !seq || !matches!(self.types.get(parent_ty), TypeKind::Array(_)) {
            return val;
        }
        let ptr = ComptimePtr::Slot {
            slot: *slot,
            path: parent.to_vec(),
            offset: *i,
        };
        TypedComptime::new(val.ty, ComptimeVal::Ptr(ptr))
    }

    /// A fixed-size view may span preceding pointer casts, array elements
    /// or fields. A many-item pointer can move in both directions within
    /// the enclosing array or extern struct.
    fn cast_region(
        &mut self,
        slot: u32,
        path: &mut Vec<ComptimePathStep>,
        offset: usize,
        extent: Option<usize>,
    ) -> Option<(TypeId, usize)> {
        let mut ty = self.heap.path_type(&self.types, slot, path);
        let mut at = match self.types.get(ty) {
            TypeKind::Array(a) => offset.checked_mul(self.size_of(a.child) as usize)?,
            _ if offset == 0 => 0,
            _ => return None,
        };
        while let Some((step, outer)) = path.split_last() {
            if let Some(n) = extent
                && at.checked_add(n)? <= self.size_of(ty) as usize
            {
                break;
            }
            let holder = self.heap.path_type(&self.types, slot, outer);
            let start = match (step, self.types.get(holder)) {
                (ComptimePathStep::Field(i), TypeKind::Struct(s))
                    if extent.is_some() || s.layout == ContainerLayout::Extern =>
                {
                    s.fields.get(*i)?.offset as usize
                }
                (ComptimePathStep::Index(i), TypeKind::Array(a)) => {
                    i.checked_mul(self.size_of(a.child) as usize)?
                }
                (ComptimePathStep::View { byte_offset, .. }, _) => *byte_offset,
                _ => break,
            };
            at = at.checked_add(start)?;
            ty = holder;
            path.pop();
        }
        if let Some(n) = extent
            && at.checked_add(n)? > self.size_of(ty) as usize
        {
            return None;
        }
        Some((ty, at))
    }

    /// A comptime `@ptrCast` that changes the pointer's view of its storage.
    /// `None` leaves the pointer itself unchanged.
    fn view_cast(&mut self, val: &TypedComptime, dst: TypeId) -> Option<ComptimeVal> {
        let (TypeKind::Pointer(sp), TypeKind::Pointer(dp)) =
            (self.types.get(val.ty).clone(), self.types.get(dst).clone())
        else {
            return None;
        };
        self.ensure_type_laid_out(sp.child);
        self.ensure_type_laid_out(dp.child);
        let elem = |s: &Self, p: &PtrTypeInfo| match (p.size, s.types.get(p.child)) {
            (PtrSize::One, TypeKind::Array(a)) => (a.child, Some(a.len as usize)),
            (PtrSize::One, _) => (p.child, Some(1)),
            _ => (p.child, None),
        };
        let ((s_elem, s_count), (d_elem, _)) = (elem(self, &sp), elem(self, &dp));
        let d_size = self.size_of(d_elem) as usize;
        let s_size = self.size_of(s_elem) as usize;
        let (mut ptr, s_count) = match &val.val {
            ComptimeVal::Slice { ptr, len } => (ptr.clone(), Some(*len)),
            ComptimeVal::Ptr(ptr) => (ptr.clone(), s_count),
            _ => return None,
        };
        if dp.size == PtrSize::Slice && (d_elem == s_elem || s_size == 0 && d_size != 0) {
            let len = if d_elem == s_elem { s_count? } else { 0 };
            if sp.size == PtrSize::One && !matches!(self.types.get(sp.child), TypeKind::Array(_)) {
                if let ComptimePtr::Const { ty, val } = ptr {
                    let slot = self.heap.intern_const(ty, *val);
                    ptr = ComptimePtr::Slot {
                        slot,
                        path: Vec::new(),
                        offset: 0,
                    };
                }
                if let ComptimePtr::Slot { path, .. } = &mut ptr {
                    path.push(ComptimePathStep::Single);
                }
            }
            return Some(ComptimeVal::Slice { ptr, len });
        }
        let many = matches!(dp.size, PtrSize::Many | PtrSize::C);
        if many && s_elem == d_elem && matches!(ptr, ComptimePtr::Bytes { .. }) {
            return None;
        }
        let regroup = s_size == 0
            && d_size == 0
            && sp.size == PtrSize::One
            && dp.size == PtrSize::One
            && sp.child != dp.child
            && self.comptime_only(s_elem);
        if !regroup && (s_elem == d_elem && !many || d_size == 0 || s_size == 0) {
            return None;
        }
        let (slot, path, offset) = match ptr {
            ComptimePtr::Slot { slot, path, offset } => (slot, path, offset),
            ComptimePtr::Const { val, ty } => (self.heap.intern_const(ty, *val), Vec::new(), 0),
            ComptimePtr::Bytes { bytes, offset, .. } => {
                let ty = self
                    .types
                    .intern_array(bytes.len() as u64, TypeId::U8, None);
                (
                    self.heap.intern_const(ty, ComptimeVal::Bytes(bytes)),
                    Vec::new(),
                    offset,
                )
            }
            _ => return None,
        };
        // A value seen as a one-element array has the value's bytes.
        let mut path = path;
        if path.last() == Some(&ComptimePathStep::Single) {
            path.pop();
        }
        if regroup {
            let region_ty = self.heap.path_type(&self.types, slot, &path);
            let (base, n) = array_shape(&self.types, region_ty)?;
            let (other, m) = array_shape(&self.types, dp.child)?;
            let stride = match self.types.get(region_ty) {
                TypeKind::Array(a) => array_shape(&self.types, a.child)?.1,
                _ => 1,
            };
            let start = offset.checked_mul(stride)?;
            if base != other || m == 0 || start.checked_add(m)? > n {
                return None;
            }
            path.push(ComptimePathStep::Reshape {
                start,
                ty: dp.child,
            });
            return Some(ComptimeVal::Ptr(ComptimePtr::Slot {
                slot,
                path,
                offset: 0,
            }));
        }
        let extent = match dp.size {
            PtrSize::One => Some(self.size_of(dp.child) as usize),
            PtrSize::Slice => Some(s_count?.checked_mul(s_size)?),
            PtrSize::Many | PtrSize::C => None,
        };
        let (region_ty, mut byte_offset) = self.cast_region(slot, &mut path, offset, extent)?;
        let offset = if many { byte_offset / d_size } else { 0 };
        byte_offset -= offset * d_size;
        let (view_ty, len) = if dp.size == PtrSize::One {
            (dp.child, None)
        } else {
            let bytes = match extent {
                Some(n) => n,
                None => (self.size_of(region_ty) as usize).checked_sub(byte_offset)?,
            };
            let n = bytes / d_size;
            (self.types.intern_array(n as u64, d_elem, None), Some(n))
        };
        if region_ty != view_ty || byte_offset != 0 {
            path.push(ComptimePathStep::View {
                byte_offset,
                ty: view_ty,
            });
        }
        let ptr = ComptimePtr::Slot { slot, path, offset };
        Some(match (dp.size, len) {
            (PtrSize::Slice, Some(len)) => ComptimeVal::Slice { ptr, len },
            _ => ComptimeVal::Ptr(ptr),
        })
    }

    /// The element count of a `@memcpy` operand: a slice's length or a
    /// pointer to an array's; `None` for a many-item pointer.
    fn copy_operand_len(&self, v: &TypedComptime) -> Option<usize> {
        match (&v.val, self.types.get(v.ty)) {
            (ComptimeVal::Slice { len, .. }, _) => Some(*len),
            (_, TypeKind::Pointer(p)) if p.size == PtrSize::One => match self.types.get(p.child) {
                TypeKind::Array(a) => Some(a.len as usize),
                _ => None,
            },
            _ => None,
        }
    }

    /// Reports `dst`, where `@memcpy` or `@memset` stores at comptime, when it
    /// is memory that only the run time has.
    fn err_copied_at_run_time(&mut self, (file, at): (FileId, Span), dst: &TypedComptime) {
        if self.copy_operand_len(dst) != Some(0) {
            self.err(file, at, "unable to evaluate comptime expression");
        }
    }

    pub fn exec_comptime_memset(
        &mut self,
        at: (FileId, Span),
        dst: &TypedComptime,
        val: &TypedComptime,
    ) {
        let (slot, path, offset, len) = match &dst.val {
            ComptimeVal::Slice {
                ptr: ComptimePtr::Slot { slot, path, offset },
                len,
            } => (*slot, path.clone(), *offset, *len),
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                let n = self.array_ptr_len(
                    dst.ty,
                    &ComptimePtr::Slot {
                        slot: *slot,
                        path: path.clone(),
                        offset: *offset,
                    },
                );
                (*slot, path.clone(), *offset, n)
            }
            _ => return self.err_copied_at_run_time(at, dst),
        };
        for i in 0..len {
            let mut p = path.clone();
            p.push(ComptimePathStep::Index(offset + i));
            if !self.store_slot(at, slot, &p, val.val.clone()) {
                return;
            }
        }
    }

    /// The value of a function declaration, typed with its function type;
    /// `type` stands in when the prototype does not resolve.
    pub fn fn_template_value(&mut self, key: FnTemplateKey) -> TypedComptime {
        let decl = self.files[key.file.0 as usize].ast.decl(key.decl).clone();
        if let DeclKind::Fn(fdecl) = decl.kind {
            if !self.fn_types_resolving.insert(key.clone()) {
                self.fn_type_loops.insert(key.clone());
            } else {
                let env = self.containers[key.container.0 as usize].captured.clone();
                let cp = self.checkpoint();
                let res = self.resolve_fn_proto_type(
                    key.file,
                    key.container,
                    &const_env(&env),
                    &fdecl.proto,
                    Some(&key),
                );
                self.fn_types_resolving.remove(&key);
                if self.fn_type_loops.remove(&key) {
                    self.rollback(cp);
                    let name = fdecl.proto.name.as_deref().unwrap_or("fn");
                    let msg = format!("dependency loop: the type of `{name}` names `{name}`");
                    self.err(key.file, fdecl.span, msg);
                } else if !self.reported_since(cp) {
                    if let Some(fty) = res {
                        return TypedComptime::new(fty, ComptimeVal::FnTemplate(key));
                    }
                } else {
                    self.rollback(cp);
                }
            }
        }
        TypedComptime::new(TypeId::TYPE, ComptimeVal::FnTemplate(key))
    }

    /// Division and remainder require a numeric peer type, even when the
    /// operands are identical and no coercion is needed.
    pub(super) fn division_builtin_type(
        &mut self,
        file: FileId,
        span: Span,
        lhs: Peer,
        rhs: Peer,
    ) -> Option<TypeId> {
        let reports = self.reports;
        let ty = self.peer_type_at(file, span, lhs, rhs);
        if self.reports != reports {
            return None;
        }
        let scalar = self.types.scalar_type(ty);
        if self.types.is_int(scalar) || self.types.is_float(scalar) {
            return Some(ty);
        }
        let l = self.types.type_name(lhs.ty);
        let r = self.types.type_name(rhs.ty);
        self.err(
            file,
            span,
            format!("invalid operands to binary expression: `{l}` and `{r}`"),
        );
        None
    }

    /// `@divExact`, `@divFloor`, `@divCeil`, `@divTrunc`, `@mod` or `@rem` of
    /// comptime-known operands, in their peer type; vectors lane by lane, a
    /// scalar operand splatted.
    pub(crate) fn comptime_div_builtin(
        &mut self,
        file: FileId,
        (span, at): (Span, [Span; 2]),
        name: &str,
        a: TypedComptime,
        b: TypedComptime,
    ) -> Option<TypedComptime> {
        let (pa, pb) = (Peer::valued(&a, None), Peer::valued(&b, None));
        let pty = self.division_builtin_type(file, span, pa, pb)?;
        let (a, b) = self.coerce_operands(file, at, a, b)?;
        if matches!(a.val, ComptimeVal::RuntimeValue) || matches!(b.val, ComptimeVal::RuntimeValue)
        {
            return Some(TypedComptime::new(pty, ComptimeVal::RuntimeValue));
        }
        if let TypeKind::Vector(vt) = self.types.get(pty).clone() {
            let lanes = |s: &Self, v: &TypedComptime| match (&v.val, s.types.get(v.ty)) {
                (ComptimeVal::Vector(es), TypeKind::Vector(t)) => Some(
                    es.iter()
                        .map(|e| TypedComptime::new(t.child, e.clone()))
                        .collect(),
                ),
                (_, TypeKind::Vector(_)) => None,
                _ => Some(vec![v.clone(); vt.len as usize]),
            };
            let (xs, ys) = (lanes(self, &a)?, lanes(self, &b)?);
            let mut out = Vec::with_capacity(xs.len());
            for (x, y) in xs.into_iter().zip(ys) {
                out.push(self.comptime_div_builtin(file, (span, at), name, x, y)?.val);
            }
            return Some(TypedComptime::new(pty, ComptimeVal::Vector(out.into())));
        }
        if let (Some(x), Some(y)) = (
            int_value(&self.types, &a.val, a.ty),
            int_value(&self.types, &b.val, b.ty),
        ) {
            let Some(((q, r), (fq, fr))) = x.div_rem(&y).zip(x.div_mod_floor(&y)) else {
                self.div_by_zero(file, span);
                return None;
            };
            let exact = r == BigInt::from_i128(0);
            if name == "divExact" && !exact {
                self.err(file, span, "exact division produced remainder");
                return None;
            }
            let r = match name {
                "divExact" | "divTrunc" => q,
                "divFloor" => fq,
                "divCeil" if exact => fq,
                "divCeil" => fq.add(&BigInt::from_i128(1)),
                "mod" => fr,
                _ => r,
            };
            let Some(v) = int_of_type(&self.types, &r, pty, false) else {
                self.int_overflow(file, span, pty, &r);
                return None;
            };
            return Some(TypedComptime::new(pty, v));
        }
        if let (Some(x), Some(y)) = (self.float_value(&a, pty), self.float_value(&b, pty)) {
            let fmt = float_format(&self.types, pty);
            if name == "divExact" {
                if y.is_zero() {
                    self.div_by_zero(file, span);
                    return None;
                }
                if !x.rem_in(y, fmt).is_zero() {
                    self.err(file, span, "exact division produced remainder");
                    return None;
                }
            }
            let negative = x.compare(F128::ZERO) == Some(core::cmp::Ordering::Less);
            let r = match name {
                "divFloor" => x.div(y, fmt).integral_in(F128::floor, fmt),
                "divCeil" => x.div(y, fmt).integral_in(F128::ceil, fmt),
                "divTrunc" | "divExact" => x.div(y, fmt).integral_in(F128::trunc, fmt),
                "rem" => x.rem_in(y, fmt),
                // A negative dividend takes the remainder of the sum of its
                // remainder and the divisor, as Zig lowers the float `@mod`.
                "mod" if negative => x.rem_in(y, fmt).add(y, fmt).rem_in(y, fmt),
                "mod" => x.rem_in(y, fmt),
                _ => F128::ZERO,
            };
            return Some(TypedComptime::new(pty, ComptimeVal::Float(r)));
        }
        None
    }

    /// Exact shifts take a comptime integer or a fixed-width integer
    /// (possibly a vector). An overflow bit requires a fixed width.
    pub(super) fn shift_builtin_count_type(
        &mut self,
        file: FileId,
        span: Span,
        name: &str,
        lhs: ExprId,
        ty: TypeId,
    ) -> Option<TypeId> {
        let overflow = name == "shlWithOverflow";
        if ty == TypeId::COMPTIME_INT {
            if overflow {
                self.check_overflow_type(file, span, ty);
                return None;
            }
            return Some(ty);
        }
        if let Some(count) = self.types.log2_int_type(ty) {
            return Some(count);
        }
        let at = if overflow {
            span
        } else {
            self.expr_span(file, lhs)
        };
        let found = self.types.type_name(self.types.scalar_type(ty));
        self.err(
            file,
            at,
            format!("bit shifting operation expected integer type, found `{found}`"),
        );
        None
    }

    /// `@shlExact` or `@shrExact` of comptime-known operands; shifting out a
    /// set bit is an error.
    pub(crate) fn comptime_exact_shift(
        &mut self,
        file: FileId,
        span: Span,
        name: &str,
        a: TypedComptime,
        b: TypedComptime,
    ) -> Option<TypedComptime> {
        if matches!(a.val, ComptimeVal::RuntimeValue) || matches!(b.val, ComptimeVal::RuntimeValue)
        {
            return Some(TypedComptime::new(a.ty, ComptimeVal::RuntimeValue));
        }
        if let (TypeKind::Vector(x), TypeKind::Vector(y)) =
            (self.types.get(a.ty), self.types.get(b.ty))
        {
            let (xt, yt) = (x.child, y.child);
            let xs = self.extract_val_list(&a.val)?;
            let ys = self.extract_val_list(&b.val)?;
            if xs.len() != ys.len() {
                self.err(file, span, "vector length mismatch in shift");
                return None;
            }
            let mut lanes = Vec::with_capacity(xs.len());
            for (x, y) in xs.into_iter().zip(ys) {
                let xv = TypedComptime::new(xt, x);
                let yv = TypedComptime::new(yt, y);
                lanes.push(self.comptime_exact_shift(file, span, name, xv, yv)?.val);
            }
            return Some(TypedComptime::new(a.ty, ComptimeVal::Vector(lanes.into())));
        }
        let x = int_value(&self.types, &a.val, a.ty)?;
        let s = int_value(&self.types, &b.val, b.ty)?.to_i128()?;
        let (r, shl) = match name {
            "shlExact" => (x.shl(s as u64), true),
            _ => (x.shr(s as u64), false),
        };
        let exact = shl || r.shl(s as u64) == x;
        let Some(v) = int_of_type(&self.types, &r, a.ty, false).filter(|_| exact) else {
            self.err(file, span, format!("`@{name}` shifted out 1 bits"));
            return None;
        };
        Some(TypedComptime::new(a.ty, v))
    }

    /// `best` or `cur`, whichever orders `want` against the other, element by
    /// element for vectors; a scalar operand applies to every element.
    /// `@addWithOverflow` and its kin on comptime operands of type `ty`: the
    /// wrapped result and whether it differs from the exact one, per lane
    /// of a vector.
    pub(super) fn comptime_overflow_op(
        &mut self,
        name: &str,
        ty: TypeId,
        a: &ComptimeVal,
        b: &TypedComptime,
    ) -> Option<TypedComptime> {
        let lane = |t: &TypeTable, ty: TypeId| match t.get(ty) {
            TypeKind::Vector(v) => v.child,
            _ => ty,
        };
        let (lane_ty, b_lane) = (lane(&self.types, ty), lane(&self.types, b.ty));
        let (is_vec, ov_ty) = match self.types.get(ty).clone() {
            TypeKind::Vector(v) => (true, self.types.intern_vector(v.len, TypeId::U1)),
            _ => (false, TypeId::U1),
        };
        let res_ty = self.tuple_of(&[ty, ov_ty]);
        if a.holds_runtime() || b.val.holds_runtime() {
            return Some(TypedComptime::new(res_ty, ComptimeVal::RuntimeValue));
        }
        let lanes = |v: &ComptimeVal| match v {
            ComptimeVal::Vector(e) => e.clone(),
            v => vec![v.clone()].into(),
        };
        let (mut vals, mut ovs) = (Vec::new(), Vec::new());
        for (x, y) in lanes(a).iter().zip(&lanes(&b.val)) {
            let x = int_value(&self.types, x, lane_ty)?;
            let y = int_value(&self.types, y, b_lane)?;
            let r = match name {
                "addWithOverflow" => x.add(&y),
                "subWithOverflow" => x.sub(&y),
                "mulWithOverflow" => x.mul(&y),
                _ => x.shl(u64::try_from(y.to_i128()?).ok()?),
            };
            let ov = (self.types.int_info(lane_ty)).is_some_and(|(s, bits)| !r.fits(s, bits));
            vals.push(int_of_type(&self.types, &r, lane_ty, true)?);
            ovs.push(ComptimeVal::Int(i128::from(ov)));
        }
        let pack = |mut v: Vec<ComptimeVal>| match is_vec {
            true => Some(ComptimeVal::Vector(v.into())),
            false => v.pop(),
        };
        let val = ComptimeVal::Struct(vec![pack(vals)?, pack(ovs)?].into());
        Some(TypedComptime::new(res_ty, val))
    }

    /// `@min` (`@max` when `is_max`) of the comptime-known operands `vals`,
    /// each with its location.
    pub(crate) fn comptime_min_max(
        &mut self,
        file: FileId,
        span: Span,
        vals: &[(TypedComptime, Span)],
        is_max: bool,
    ) -> Option<TypedComptime> {
        let want = match is_max {
            true => core::cmp::Ordering::Greater,
            false => core::cmp::Ordering::Less,
        };
        let ops: Vec<_> = vals.iter().map(|(v, _)| (v.ty, Some(&v.val))).collect();
        let ty = match self.min_max_types(&ops, is_max) {
            Some((ty, _)) => ty,
            None => {
                let peer = |(v, at): &(TypedComptime, Span)| Peer::valued(v, Some(*at));
                let peers: Vec<Peer> = vals.iter().map(peer).collect();
                self.peer_types_at(file, span, &peers)
            }
        };
        let ((first, _), rest) = vals.split_first()?;
        let mut best = first.clone();
        for (cur, _) in rest {
            best = TypedComptime::new(ty, self.pick_min_max(&best, cur, want));
        }
        Some(TypedComptime::new(ty, best.val))
    }

    fn pick_min_max(
        &self,
        best: &TypedComptime,
        cur: &TypedComptime,
        want: core::cmp::Ordering,
    ) -> ComptimeVal {
        let elem = |t: &TypedComptime, i: usize| match (&t.val, self.types.get(t.ty)) {
            (ComptimeVal::Vector(es), TypeKind::Vector(v)) => (es.get(i).cloned(), v.child),
            _ => (Some(t.val.clone()), t.ty),
        };
        let pick = |(b, bt): (Option<ComptimeVal>, TypeId),
                    (c, ct): (Option<ComptimeVal>, TypeId)| {
            let (b, c) = (
                b.unwrap_or(ComptimeVal::Undef),
                c.unwrap_or(ComptimeVal::Undef),
            );
            let b_nan = matches!(b, ComptimeVal::Float(f) if f.is_nan());
            if b_nan || cmp_comptime(&self.types, &c, ct, &b, bt) == Some(want) {
                c
            } else {
                b
            }
        };
        let len = match (&best.val, &cur.val) {
            (ComptimeVal::Vector(es), _) | (_, ComptimeVal::Vector(es)) => es.len(),
            _ => return pick(elem(best, 0), elem(cur, 0)),
        };
        ComptimeVal::Vector(
            (0..len)
                .map(|i| pick(elem(best, i), elem(cur, i)))
                .collect(),
        )
    }

    pub fn read_comptime_ptr(&self, val: &ComptimeVal, expected_ty: TypeId) -> Option<ComptimeVal> {
        match val {
            ComptimeVal::Ptr(ComptimePtr::ExternFn(id))
                if matches!(self.types.get(expected_ty), TypeKind::Fn(_)) =>
            {
                Some(ComptimeVal::ExternFn(*id))
            }
            ComptimeVal::Ptr(ComptimePtr::Fn(id))
                if matches!(self.types.get(expected_ty), TypeKind::Fn(_)) =>
            {
                Some(ComptimeVal::FnConcrete(*id))
            }
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                let mut p = path.clone();
                // A pointer to an array within a larger array reads a range of
                // it, as the lvalue it dereferences to names one.
                let held_len = match self.heap.read_path(&self.types, *slot, path) {
                    Some(ComptimeVal::Array(v)) => Some(v.len()),
                    Some(ComptimeVal::Bytes(b)) => Some(b.len()),
                    _ => None,
                };
                match self.types.get(expected_ty) {
                    TypeKind::Array(a) if *offset > 0 || held_len != Some(a.len as usize) => {
                        let len = a.len as usize;
                        p.push(ComptimePathStep::Range {
                            start: *offset,
                            len,
                        });
                    }
                    _ if *offset > 0 => p.push(ComptimePathStep::Index(*offset)),
                    _ => {}
                }
                self.heap.read_path(&self.types, *slot, &p)
            }
            ComptimeVal::Ptr(ComptimePtr::Const { val: inner, .. }) => Some((**inner).clone()),
            ComptimeVal::Ptr(ComptimePtr::Bytes { bytes, offset, .. }) => {
                if expected_ty == TypeId::U8 {
                    let b = *bytes.get(*offset).unwrap_or(&0);
                    Some(ComptimeVal::Int(i128::from(b)))
                } else {
                    Some(ComptimeVal::Bytes(
                        bytes.get(*offset..).unwrap_or(&[]).to_vec().into(),
                    ))
                }
            }
            _ => None,
        }
    }

    /// The string literal naming a known error or tag.
    pub(super) fn builtin_name_value(
        &mut self,
        name: &str,
        val: TypedComptime,
    ) -> Option<TypedComptime> {
        let text = match name {
            "errorName" => {
                let ComptimeVal::Error(c @ 1..) = val.val else {
                    return None;
                };
                self.types.error_names.get(usize::from(c - 1))?.clone()
            }
            "tagName" => match (self.types.get(val.ty), &val.val) {
                (TypeKind::Union(u), ComptimeVal::Union { field_idx, .. }) => {
                    u.fields.get(*field_idx)?.name.clone()
                }
                _ => self.enum_tag_name(&val)?,
            },
            _ => unreachable!("expected a name builtin"),
        };
        Some(self.string_literal(text.into_bytes()))
    }

    /// `bytes` as a string literal: a constant pointer to a zero-terminated array.
    pub fn string_literal(&mut self, bytes: Vec<u8>) -> TypedComptime {
        let arr_ty = self
            .types
            .intern_array(bytes.len() as u64, TypeId::U8, Some(Sentinel::ZERO));
        let ptr_ty = self.types.intern_one_ptr(arr_ty, true);
        let ptr = ComptimePtr::Bytes {
            bytes: bytes.into(),
            offset: 0,
            nul_terminated: true,
            within: None,
        };
        TypedComptime::new(ptr_ty, ComptimeVal::Ptr(ptr))
    }

    /// The elements of the sequence `v`; an undefined array or tuple has
    /// undefined elements. A pointer to an array into a longer one holds no
    /// length of its own: its type gives it.
    /// Types the elements `seq_elems` gives for a sequence of type `ty`,
    /// a single-item pointer standing for its pointee. Also gives the element
    /// type and sentinel when every element has the same type.
    pub(crate) fn typed_seq_elems(&mut self, ty: TypeId, list: Vec<ComptimeVal>) -> SeqElems {
        let seq_ty = match self.types.get(ty) {
            TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
            _ => ty,
        };
        self.ensure_fields(seq_ty);
        let (elem_ty, sent) = match self.types.get(seq_ty).clone() {
            TypeKind::Struct(s) if s.is_tuple => {
                let elems = (list.into_iter().enumerate())
                    .map(|(i, v)| (v, s.fields.get(i).map_or(TypeId::U8, |f| f.ty)))
                    .collect();
                return (elems, None);
            }
            TypeKind::Array(a) => (a.child, a.sentinel),
            TypeKind::Vector(v) => (v.child, None),
            TypeKind::Pointer(p) => (p.child, p.sentinel),
            _ => (TypeId::U8, None),
        };
        let elems = list.into_iter().map(|v| (v, elem_ty)).collect();
        (elems, Some((elem_ty, sent)))
    }

    pub fn seq_elems(&mut self, v: &TypedComptime) -> Option<Vec<ComptimeVal>> {
        self.ensure_type_laid_out(v.ty);
        let len = match (&v.val, self.types.get(v.ty)) {
            (ComptimeVal::Undef, TypeKind::Array(a)) => usize::try_from(a.len).ok()?,
            (ComptimeVal::Undef, TypeKind::Struct(s)) if s.is_tuple => s.fields.len(),
            (val, ty) => {
                let n = match ty {
                    TypeKind::Pointer(p) if p.size == PtrSize::One => match self.types.get(p.child)
                    {
                        TypeKind::Array(a) => usize::try_from(a.len).ok(),
                        _ => None,
                    },
                    _ => None,
                };
                let mut elems = self.extract_val_list(val)?;
                elems.truncate(n.unwrap_or(elems.len()));
                return Some(elems);
            }
        };
        Some(vec![ComptimeVal::Undef; len])
    }

    /// The elements of an array, a vector, or a tuple, or of the one that a
    /// pointer or a slice points to.
    pub fn extract_val_list(&self, val: &ComptimeVal) -> Option<Vec<ComptimeVal>> {
        Some(self.elems(val)?.to_vec())
    }

    /// [`Self::extract_val_list`] without a copy of the elements.
    pub(super) fn elems(&self, val: &ComptimeVal) -> Option<Elems> {
        let pointee = |ptr: &ComptimePtr| match ptr {
            ComptimePtr::Const { val, .. } => Some((self.elems(val)?, 0)),
            ComptimePtr::Slot { slot, path, offset } => {
                let held = self.heap.read_path(&self.types, *slot, path)?;
                Some((self.elems(&held)?, *offset))
            }
            ComptimePtr::Bytes { bytes, offset, .. } => Some((Elems::of(bytes.clone()), *offset)),
            _ => None,
        };
        match val {
            ComptimeVal::Array(v) | ComptimeVal::Vector(v) | ComptimeVal::Struct(v) => {
                Some(Elems::of(v.clone()))
            }
            ComptimeVal::Bytes(b) => Some(Elems::of(b.clone())),
            ComptimeVal::Ptr(ptr) => {
                let (all, offset) = pointee(ptr)?;
                Some(all.part(offset, usize::MAX))
            }
            // A slice of one element may point to the element.
            ComptimeVal::Slice { ptr, len } => match (pointee(ptr), ptr) {
                (Some((all, offset)), _) => Some(all.part(offset, *len)),
                (None, ComptimePtr::Const { val, .. }) if *len == 1 => {
                    Some(Elems::of(Shared::from(vec![(**val).clone()])))
                }
                _ => None,
            },
            _ => None,
        }
    }

    pub(crate) fn extract_type_list(&mut self, v: &TypedComptime) -> Option<Vec<TypeId>> {
        let vals = self.seq_elems(v)?;
        let mut out = Vec::with_capacity(vals.len());
        for v in vals {
            out.push(v.as_type()?);
        }
        Some(out)
    }

    pub(crate) fn extract_string_list(&mut self, v: &TypedComptime) -> Option<Vec<String>> {
        let vals = self.seq_elems(v)?;
        let mut out = Vec::with_capacity(vals.len());
        for v in vals {
            let b = v.as_bytes(&self.heap, &self.types)?;
            out.push(String::from_utf8_lossy(&b).into_owned());
        }
        Some(out)
    }

    /// The `comptime`, `align` and default of a `std.lang.Type.Struct.FieldAttributes`
    /// value `val` of type `attr_ty`, for a field of type `field_ty`.
    pub(crate) fn extract_struct_field_attrs(
        &self,
        attr_ty: TypeId,
        val: &ComptimeVal,
        field_ty: TypeId,
    ) -> (bool, u64, Option<TypedComptime>) {
        let is_comptime = self
            .named_field(attr_ty, val, "comptime")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let align = match self.named_field(attr_ty, val, "align") {
            Some(ComptimeVal::Optional(Some(a))) => a.as_int(),
            Some(v) => v.as_int(),
            None => None,
        };
        let default = match self.named_field(attr_ty, val, "default_value_ptr") {
            Some(ComptimeVal::Optional(Some(p))) => self.read_comptime_ptr(&p, field_ty),
            Some(p @ ComptimeVal::Ptr(_)) => self.read_comptime_ptr(&p, field_ty),
            _ => None,
        };
        (
            is_comptime,
            align.unwrap_or(0).max(0) as u64,
            default.map(|v| TypedComptime::new(field_ty, v)),
        )
    }

    pub fn comptime_bitcast(&mut self, val: TypedComptime, dst: TypeId) -> TypedComptime {
        if let Some(only) = one_possible_value(&self.types, dst) {
            return TypedComptime::new(dst, only);
        }
        if val.val.holds_runtime() {
            return TypedComptime::new(dst, ComptimeVal::RuntimeValue);
        }
        if let Some(v) = self.bitcast_bytes(&val, dst) {
            return TypedComptime::new(dst, v);
        }
        match (self.types.get(val.ty), self.types.get(dst)) {
            (TypeKind::Float { bits: fb }, TypeKind::Int { signed, bits }) if fb == bits => {
                let fmt = Format::of_bits(*fb).unwrap_or(Format::F128);
                let img = val.val.to_float(fmt).unwrap_or(F128::ZERO).image(fmt);
                TypedComptime::new(dst, ComptimeVal::Int(wrap_int(img as i128, *signed, *bits)))
            }
            (TypeKind::Int { bits, .. }, TypeKind::Float { bits: fb }) if fb == bits => {
                let fmt = Format::of_bits(*fb).unwrap_or(Format::F128);
                let img = val.val.as_int().unwrap_or(0) as u128;
                TypedComptime::new(dst, ComptimeVal::Float(F128::from_image(img, fmt)))
            }
            (TypeKind::Int { .. }, TypeKind::Int { signed, bits }) => {
                let iv = val.val.as_int().unwrap_or(0);
                TypedComptime::new(dst, ComptimeVal::Int(wrap_int(iv, *signed, *bits)))
            }
            (TypeKind::Vector(sv), TypeKind::Vector(dv)) if sv.len == dv.len => {
                let (sc, dc) = (sv.child, dv.child);
                if let ComptimeVal::Vector(elems) = &val.val {
                    let out = elems
                        .iter()
                        .map(|e| {
                            self.comptime_bitcast(TypedComptime::new(sc, e.clone()), dc)
                                .val
                        })
                        .collect();
                    return TypedComptime::new(dst, ComptimeVal::Vector(out));
                }
                TypedComptime::new(dst, val.val)
            }
            _ => TypedComptime::new(dst, val.val),
        }
    }

    /// Field `idx` of the value `val` of the packed or extern union `ty`
    /// while another field is active: the bits the two share, as Zig reads
    /// an inactive field of such a union. A packed union's fields share its
    /// low bits, an extern union's its first bytes.
    pub fn reinterpret_union_field(
        &mut self,
        ty: TypeId,
        val: &ComptimeVal,
        idx: usize,
    ) -> Option<ComptimeVal> {
        let TypeKind::Union(u) = self.types.get(ty).clone() else {
            return None;
        };
        let fty = u.fields.get(idx)?.ty;
        let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
        serialize_comptime(&self.types, &self.heap, ty, val, &mut bytes, &mut relocs)?;
        if !relocs.is_empty() {
            return None;
        }
        match u.layout {
            ContainerLayout::Extern | ContainerLayout::Packed => {
                deserialize_comptime(&self.types, fty, &bytes)
            }
            ContainerLayout::Auto => None,
        }
    }

    /// `val` read back as a `dst` from its bytes, when both types have the same
    /// size and the value holds no pointer.
    fn bitcast_bytes(&mut self, val: &TypedComptime, dst: TypeId) -> Option<ComptimeVal> {
        let bits = self.bit_size_of(dst);
        if bits == 0 || bits != self.bit_size_of(val.ty) {
            return None;
        }
        if matches!(val.val, ComptimeVal::Undef) {
            return Some(ComptimeVal::Undef);
        }
        let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
        let heap = &self.heap;
        if serialize_comptime(&self.types, heap, val.ty, &val.val, &mut bytes, &mut relocs)
            .is_none()
            || !relocs.is_empty()
        {
            // A symbolic address has no concrete bits until link time.
            return Some(if val.ty == dst {
                val.val.clone()
            } else {
                ComptimeVal::RuntimeValue
            });
        }
        if let Some(chunks) = self.types.bitcast_chunks(val.ty, dst) {
            let mut out = vec![0; self.types.size_of(dst) as usize];
            for (from, to, n) in chunks {
                let bits = bytes[(from / 8) as usize] >> (from % 8);
                out[(to / 8) as usize] |= (bits & (u8::MAX >> (8 - n))) << (to % 8);
            }
            return deserialize_comptime(&self.types, dst, &out);
        }
        // Equal bit sizes may differ in padding: `[5]u8` and `u40`.
        bytes.resize(self.size_of(dst) as usize, 0);
        deserialize_comptime(&self.types, dst, &bytes)
    }

    /// A `struct` of unnamed fields only is a tuple type, one type with
    /// every tuple of the same field types and comptime values.
    fn declared_tuple(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        members: &[ContainerMember],
    ) -> Option<TypeId> {
        let defs: Vec<&FieldDef> = (members.iter())
            .map(|m| match m {
                ContainerMember::Field(f) if f.name.is_none() && f.align.is_none() => Some(f),
                _ => None,
            })
            .collect::<Option<_>>()?;
        if defs.is_empty() {
            return None;
        }
        let mut fields = Vec::with_capacity(defs.len());
        for (i, f) in defs.into_iter().enumerate() {
            let ty = self.eval_type_expr(file, cid, env, f.ty?)?;
            self.ensure_type_laid_out(ty);
            let comptime_val_idx = match f.default {
                Some(d) => {
                    let v = self.eval_comptime_with_target(file, cid, env, d, Some(ty))?;
                    let v = self.coerce_comptime(file, f.span, v, ty);
                    self.comptime_defaults.push(v);
                    Some(self.comptime_defaults.len() - 1)
                }
                None => None,
            };
            fields.push(StructFieldInfo {
                name: format!("{i}"),
                ty,
                is_comptime: f.is_comptime,
                offset: 0,
                bit_offset: 0,
                bit_width: 0,
                align: 0,
                default_expr: f.default.map(|d| (file, d)),
                comptime_val_idx,
            });
        }
        Some(self.intern_tuple(fields))
    }

    /// Instantiate a container expression (`struct`/`enum`/`union`/`opaque`) at comptime,
    /// capturing enclosing comptime bindings and memoizing by `(file, expr_id, captured_env)`.
    pub(crate) fn instantiate_container(
        &mut self,
        file: FileId,
        parent_cid: ContainerId,
        env: &EvalEnv,
        expr_id: ExprId,
        name: Option<String>,
    ) -> TypeId {
        let ExprKind::Container {
            kind,
            layout,
            backing_ty: backing_ty_expr,
            union_tag,
            non_exhaustive,
            members,
        } = self.files[file.0 as usize].ast.expr(expr_id).kind.clone()
        else {
            unreachable!("only a container expression can instantiate a container");
        };
        // A type captures the values of the scope's bindings it names, so
        // the same expression over the same values is the same type.
        let mut named = BTreeSet::new();
        self.files[file.0 as usize].ast.any_expr(expr_id, |k| {
            if let ExprKind::Ident(n) = k {
                named.insert(n.clone());
            }
            false
        });
        let captured: BTreeMap<String, TypedComptime> = (env.iter())
            .filter(|(k, _)| named.contains(*k))
            .map(|(k, v)| match v {
                LocalSlot::Const(cv) => (k.clone(), cv.clone()),
                LocalSlot::Var { slot, ty } => {
                    let val = self.heap.read_slot(*slot).cloned();
                    (
                        k.clone(),
                        TypedComptime::new(*ty, val.unwrap_or(ComptimeVal::Undef)),
                    )
                }
            })
            .collect();
        let mut cap_key: Vec<(String, TypeId, ComptimeKey)> = captured
            .iter()
            .map(|(k, v)| (k.clone(), v.ty, v.val.to_key()))
            .collect();
        cap_key.sort();
        let memo_key = (file, parent_cid, expr_id, cap_key);
        if let Some(&existing) = self.container_memo.get(&memo_key) {
            return existing;
        }
        if kind == ContainerKind::Struct
            && layout == ContainerLayout::Auto
            && let Some(ty) = self.declared_tuple(file, parent_cid, env, &members)
        {
            self.container_memo.insert(memo_key, ty);
            return ty;
        }

        let new_cid = ContainerId(self.containers.len() as u32);
        let decls_by_name = collect_decl_map(&self.files[file.0 as usize].ast, &members);
        // Unnamed by a declaration or a function, a container is named
        // after what holds it.
        let cname = name.unwrap_or_else(|| {
            let span = self.files[file.0 as usize].ast.expr(expr_id).span;
            let word = match kind {
                ContainerKind::Struct => "struct",
                ContainerKind::Enum => "enum",
                ContainerKind::Union => "union",
                ContainerKind::Opaque => "opaque",
            };
            format!(
                "{}__{word}_{}",
                self.scope_name(file, parent_cid, span, true),
                new_cid.0
            )
        });

        let ty = match kind {
            ContainerKind::Struct => self.types.alloc_struct(StructInfo {
                name: cname,
                layout,
                backing_ty: None,
                is_tuple: false,
                fields: Vec::new(),
                size: 0,
                align: 1,
                container_id: Some(new_cid),
            }),
            ContainerKind::Enum => self.types.alloc_enum(EnumInfo {
                name: cname,
                backing_ty: TypeId::VOID,
                tag_explicit: false,
                fields: Vec::new(),
                non_exhaustive,
                container_id: Some(new_cid),
            }),
            ContainerKind::Union => self.types.alloc_union(UnionInfo {
                name: cname,
                layout,
                tag_ty: None,
                safety_tag: None,
                backing_ty: None,
                fields: Vec::new(),
                tag_offset: None,
                payload_offset: 0,
                size: 0,
                align: 1,
                container_id: Some(new_cid),
            }),
            ContainerKind::Opaque => self.types.alloc_opaque(cname, Some(new_cid)),
        };

        self.container_memo.insert(memo_key, ty);
        let span = self.files[file.0 as usize].ast.expr(expr_id).span;
        let backing_expr = match (kind, layout, &union_tag) {
            (ContainerKind::Struct, ..) => backing_ty_expr,
            (ContainerKind::Union, ContainerLayout::Packed, UnionTag::Explicit(te)) => Some(*te),
            _ => None,
        };
        self.types.set_unresolved(ty, true);
        self.containers.push(ContainerData {
            id: new_cid,
            file,
            span,
            ty,
            parent: Some(parent_cid),
            captured,
            members,
            decls_by_name,
            resolved: BTreeMap::new(),
            resolving: BTreeSet::new(),
            comptime_blocks_run: false,
            fields_resolved: false,
            fields_failed: false,
            backing_expr,
        });
        // An enum's tag type and a union's are evaluated in the container's
        // namespace, where its declarations are visible, once the container
        // has its id.
        let backing_ty = (backing_ty_expr.filter(|_| backing_expr.is_none()))
            .and_then(|e| self.eval_type_expr(file, new_cid, env, e));
        let union_tag = match &union_tag {
            _ if backing_expr.is_some() => None,
            UnionTag::None => None,
            UnionTag::AutoEnum => Some(backing_ty.unwrap_or(TypeId::ENUM_LITERAL)),
            UnionTag::Explicit(te) => self.eval_type_expr(file, new_cid, env, *te),
        };
        match self.types.get_mut(ty) {
            TypeKind::Struct(s) => Rc::make_mut(s).backing_ty = backing_ty,
            TypeKind::Enum(e) => {
                let e = Rc::make_mut(e);
                e.tag_explicit = backing_ty.is_some();
                e.backing_ty = backing_ty.unwrap_or(TypeId::VOID);
            }
            TypeKind::Union(u) if u.layout == ContainerLayout::Packed => {
                Rc::make_mut(u).backing_ty = union_tag
            }
            TypeKind::Union(u) => Rc::make_mut(u).tag_ty = union_tag,
            _ => {}
        }

        // Keep field resolution lazy so mutually recursive container types
        // (e.g. `const Value = union(enum) { array: *ArrayList(Value) }`) can
        // finish registering their `TypeId` before resolving member types.
        ty
    }
}

/// The name of the innermost function or test of `ast` whose body holds `span`.
fn enclosing_fn_name(ast: &AstFile, span: Span) -> Option<String> {
    enclosing_decl(ast, span, false, None).map(|(name, _)| name)
}

/// The name of the innermost function or test of `ast` whose body holds
/// `span`, or, with `vars`, a container-level variable whose initializer
/// does, and whether it is a test. With `within`, the container there holds
/// the declaration.
fn enclosing_decl(
    ast: &AstFile,
    span: Span,
    vars: bool,
    within: Option<Span>,
) -> Option<(String, bool)> {
    let covers = |outer: Span, s: Span| outer.start <= s.start && s.end <= outer.end;
    let holds = |b: ExprId| {
        let s = ast.expr(b).span;
        (covers(s, span) && within.is_none_or(|c| c != s && covers(c, s)))
            .then_some(s.end - s.start)
    };
    let fns = ast.decls.iter().filter_map(|d| match &d.kind {
        DeclKind::Fn(f) => Some((
            holds(f.body?)?,
            f.proto.name.clone().unwrap_or_default(),
            false,
        )),
        DeclKind::Var(v) if vars => Some((holds(v.init?)?, v.name.clone(), false)),
        DeclKind::Var(_) => None,
    });
    let nested = ast.exprs.iter().filter_map(|e| match &e.kind {
        ExprKind::Container { members, .. } => Some(members.as_slice()),
        _ => None,
    });
    let tests = core::iter::once(ast.root_members.as_slice())
        .chain(nested)
        .flatten()
        .filter_map(|m| match m {
            ContainerMember::Test(t) => {
                Some((holds(t.body)?, t.name.clone().unwrap_or_default(), true))
            }
            _ => None,
        });
    fns.chain(tests)
        .min_by_key(|&(len, _, _)| len)
        .map(|(_, name, test)| (name, test))
}
