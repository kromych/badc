//! The values of initializers at comptime.

use super::super::comptime_val::*;
use super::super::initializer::{InitSteps, Part, PartValue};
use super::super::layout::LayoutReason;
use super::super::{EvalSite, Sema};
use super::{EvalFlow, EvalFrame};
use crate::zig::ast::*;
use crate::zig::types::*;
use alloc::boxed::Box;
use alloc::vec;

impl Sema {
    /// The steps of the initializer `fields` of the type `ty`, whose layout
    /// and defaults are resolved first.
    pub(super) fn eval_init_steps(
        &mut self,
        EvalSite { file, span, .. }: EvalSite,
        ty: TypeId,
        fields: &[InitField],
    ) -> Result<InitSteps, ()> {
        // Zig asks for the layout with the first initializer's field type.
        let first = fields.first().map(|f| match f {
            InitField::Named { value, .. } | InitField::Positional(value) => *value,
        });
        let at = first.map_or(span, |v| self.expr_span(file, v));
        let resolved = self.ensure_layout_resolved(file, at, ty, LayoutReason::Init)
            && self.ensure_struct_defaults(file, span, ty);
        match resolved {
            true => self.init_steps(file, span, ty, fields),
            false => Err(()),
        }
    }

    /// The value of the initializer `steps` of the type `ty`.
    pub(super) fn eval_whole_init(
        &mut self,
        EvalSite { file, cid, span }: EvalSite,
        frame: &mut EvalFrame,
        ty: TypeId,
        steps: &InitSteps,
    ) -> EvalFlow {
        let len = match self.types.get(ty) {
            TypeKind::Struct(s) => s.fields.len(),
            _ => steps.steps.len(),
        };
        let mut vals = vec![ComptimeVal::Undef; len];
        for step in &steps.steps {
            let v = match step.value {
                PartValue::Source(v) => {
                    match self.eval_expr_flow(file, cid, frame, v, Some(step.ty)) {
                        EvalFlow::Value(v) => self.coerce_comptime(file, span, v, step.ty).val,
                        flow => return flow,
                    }
                }
                PartValue::Default => self.default_part(ty, step.part),
                PartValue::Own(given) => {
                    match self.eval_own_part((file, cid), frame, (ty, step.part), given) {
                        Ok(v) => v,
                        Err(flow) => return flow,
                    }
                }
            };
            if let TypeKind::Union(_) = self.types.get(ty) {
                let (field_idx, payload) = (step.part.index(), Box::new(v));
                let v = ComptimeVal::Union { field_idx, payload };
                return EvalFlow::Value(TypedComptime::new(ty, v));
            }
            vals[step.part.index()] = v;
        }
        if !self.steps_complete(file, span, ty, steps) {
            return EvalFlow::Err;
        }
        let vals = vals.into();
        let v = match self.types.get(ty) {
            TypeKind::Array(_) => ComptimeVal::Array(vals),
            TypeKind::Vector(_) => ComptimeVal::Vector(vals),
            _ => ComptimeVal::Struct(vals),
        };
        EvalFlow::Value(TypedComptime::new(ty, v))
    }

    /// The value of the `comptime` field `part` of `ty`, which `given` in an
    /// initializer has to repeat.
    pub(super) fn eval_own_part(
        &mut self,
        (file, cid): (FileId, ContainerId),
        frame: &mut EvalFrame,
        (ty, part): (TypeId, Part),
        given: Option<ExprId>,
    ) -> Result<ComptimeVal, EvalFlow> {
        let own = self.default_part(ty, part);
        let (Some(e), TypeKind::Struct(s)) = (given, self.types.get(ty)) else {
            return Ok(own);
        };
        let field_ty = s.fields[part.index()].ty;
        let v = match self.eval_expr_flow(file, cid, frame, e, Some(field_ty)) {
            EvalFlow::Value(v) => v,
            flow => return Err(flow),
        };
        let span = self.expr_span(file, e);
        let v = self.coerce_comptime(file, span, v, field_ty);
        if !self.same_value(field_ty, &v.val, &own) {
            let msg =
                "value stored in comptime field does not match the default value of the field";
            self.err(file, span, msg);
            return Err(EvalFlow::Err);
        }
        Ok(own)
    }

    /// The default value of the field `part` of the struct `ty`.
    pub(super) fn default_part(&self, ty: TypeId, part: Part) -> ComptimeVal {
        let TypeKind::Struct(s) = self.types.get(ty) else {
            return ComptimeVal::Undef;
        };
        let f = &s.fields[part.index()];
        match f.comptime_val_idx {
            Some(ci) => self.comptime_defaults[ci].val.clone(),
            None => default_undef_val(&self.types, f.ty),
        }
    }
}
