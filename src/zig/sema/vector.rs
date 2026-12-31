//! The operand types and lane indices shared by both paths of `@select` and `@shuffle`.
use super::Sema;
use super::comptime_val::{ComptimeVal, TypedComptime, one_possible_value};
use crate::zig::ast::{ExprId, PtrSize};
use crate::zig::span::Span;
use crate::zig::types::{FileId, TypeId, TypeKind};
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

pub(super) struct Shuffle {
    pub a: TypeId,
    pub b: TypeId,
    pub result: TypeId,
    pub mask: Vec<Option<i32>>,
}

impl Sema {
    fn check_lane_type(&mut self, file: FileId, at: Span, elem: TypeId) -> Option<()> {
        let valid = match self.types.get(elem) {
            TypeKind::Int { .. } | TypeKind::Float { .. } | TypeKind::Bool => true,
            TypeKind::Pointer(p) => p.size != PtrSize::Slice,
            TypeKind::Optional(child) => {
                self.types.optional_null_is_zero(*child)
                    && matches!(self.types.get(*child), TypeKind::Pointer(p) if p.size != PtrSize::Slice)
            }
            _ => false,
        };
        if !valid {
            let name = self.types.type_name(elem);
            self.err(file, at, format!("expected integer, float, bool, or pointer for the vector element type; found `{name}`"));
            return None;
        }
        Some(())
    }

    /// A shuffle source has an element type but no prescribed length. Untyped
    /// `undefined` supplies no lanes. Masks always need an array or vector.
    fn vector_len(
        &mut self,
        file: FileId,
        at: Span,
        ty: TypeId,
        source: Option<TypeId>,
    ) -> Option<u32> {
        let expected = match self.types.get(ty) {
            TypeKind::Vector(v) => return Some(v.len),
            TypeKind::Array(a) => match u32::try_from(a.len) {
                Ok(len) => return Some(len),
                Err(_) => {
                    self.err(file, at, "array length does not fit in a vector");
                    return None;
                }
            },
            TypeKind::Undefined if source.is_some() => return Some(0),
            _ => match source {
                Some(elem) => format!("vector of `{}`", self.types.type_name(elem)),
                None => "vector or array".into(),
            },
        };
        let found = self.types.type_name(ty);
        self.err(file, at, format!("expected {expected}, found `{found}`"));
        None
    }

    pub(super) fn select_types(
        &mut self,
        file: FileId,
        args: &[ExprId],
        elem: TypeId,
        pred: TypeId,
    ) -> Option<(TypeId, TypeId)> {
        let (elem_at, pred_at) = (self.expr_span(file, args[0]), self.expr_span(file, args[1]));
        self.check_lane_type(file, elem_at, elem)?;
        let len = self.vector_len(file, pred_at, pred, None)?;
        // The mask is coerced lane by lane. An empty mask has no
        // conversions and its expression still has to run.
        let mask = if len == 0 {
            pred
        } else {
            self.types.intern_vector(len, TypeId::BOOL)
        };
        Some((mask, self.types.intern_vector(len, elem)))
    }

    pub(super) fn shuffle_plan(
        &mut self,
        file: FileId,
        args: &[ExprId],
        elem: TypeId,
        input: [TypeId; 2],
        mask: Option<TypedComptime>,
    ) -> Option<Shuffle> {
        let [elem_at, a_at, b_at, at] = [0, 1, 2, 3].map(|i| self.expr_span(file, args[i]));
        self.check_lane_type(file, elem_at, elem)?;
        let Some(mask) = mask.filter(|m| !m.val.holds_runtime()) else {
            self.err_with_notes(
                file,
                at,
                "unable to resolve comptime value",
                vec![(at, "`@shuffle` mask must be comptime-known".into())],
            );
            return None;
        };
        let len = self.vector_len(file, at, mask.ty, None)?;
        let mask_ty = self.types.intern_vector(len, TypeId::I32);
        let cp = self.checkpoint();
        let mask = self.coerce_comptime(file, at, mask, mask_ty);
        if self.reported_since(cp) {
            return None;
        }
        let a_len = self.vector_len(file, a_at, input[0], Some(elem))?;
        let b_len = self.vector_len(file, b_at, input[1], Some(elem))?;
        let a = self.types.intern_vector(a_len, elem);
        let b = self.types.intern_vector(b_len, elem);
        let result = self.types.intern_vector(len, elem);
        let mut indices = Vec::with_capacity(len as usize);
        for i in 0..len as usize {
            let lane = lane(&mask.val, i)?;
            if matches!(lane, ComptimeVal::Undef) {
                indices.push(None);
                continue;
            }
            let raw = i32::try_from(lane.as_int()?).ok()?;
            let (idx, limit, ty, src) = if raw < 0 {
                (!raw as u32, b_len, b, b_at)
            } else {
                (raw as u32, a_len, a, a_at)
            };
            if idx >= limit {
                let msg = format!("mask element at index `{i}` selects out-of-bounds index");
                let name = self.types.type_name(ty);
                let mut notes = vec![(
                    src,
                    format!("index `{idx}` exceeds bounds of `{name}` given here"),
                )];
                if raw >= 0 && idx < b_len {
                    notes.push((
                        b_at,
                        format!("use `~@as(u32, {idx})` to index into second vector given here"),
                    ));
                }
                self.err_with_notes(file, at, &msg, notes);
                return None;
            }
            indices.push(Some(raw));
        }
        Some(Shuffle {
            a,
            b,
            result,
            mask: indices,
        })
    }

    /// Even an undefined lane has the element's only value when its type
    /// has just one. Validate the mask and operands before folding.
    pub(super) fn fold_shuffle(
        &self,
        plan: &Shuffle,
        a: &TypedComptime,
        b: &TypedComptime,
    ) -> Option<TypedComptime> {
        if let Some(value) = one_possible_value(&self.types, plan.result) {
            return Some(TypedComptime::new(plan.result, value));
        }
        let mut out = Vec::with_capacity(plan.mask.len());
        for &m in &plan.mask {
            let v = match m {
                Some(i) if i >= 0 => lane(&a.val, i as usize)?.clone(),
                Some(i) => lane(&b.val, !i as usize)?.clone(),
                None => ComptimeVal::Undef,
            };
            out.push(v);
        }
        Some(TypedComptime::new(
            plan.result,
            ComptimeVal::Vector(out.into()),
        ))
    }

    pub(super) fn fold_select(
        &self,
        result: TypeId,
        pred: &TypedComptime,
        a: &TypedComptime,
        b: &TypedComptime,
    ) -> Option<TypedComptime> {
        if let Some(value) = one_possible_value(&self.types, result) {
            return Some(TypedComptime::new(result, value));
        }
        if [pred, a, b].iter().any(|v| v.val.holds_runtime()) {
            return Some(TypedComptime::new(result, ComptimeVal::RuntimeValue));
        }
        let ComptimeVal::Vector(pv) = &pred.val else {
            return Some(TypedComptime::new(result, ComptimeVal::Undef));
        };
        let mut out = Vec::with_capacity(pv.len());
        for (i, p) in pv.iter().enumerate() {
            let v = match p {
                ComptimeVal::Undef => ComptimeVal::Undef,
                ComptimeVal::Bool(take_a) => {
                    let selected = if *take_a { a } else { b };
                    lane(&selected.val, i)?.clone()
                }
                _ => return None,
            };
            out.push(v);
        }
        Some(TypedComptime::new(result, ComptimeVal::Vector(out.into())))
    }
}

/// Coercion has already checked the length and element type. A wholly
/// undefined vector has no element list to index.
fn lane(value: &ComptimeVal, index: usize) -> Option<&ComptimeVal> {
    match value {
        ComptimeVal::Vector(v) => v.get(index),
        ComptimeVal::Undef | ComptimeVal::RuntimeValue => Some(value),
        _ => None,
    }
}
