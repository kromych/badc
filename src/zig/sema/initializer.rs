//! The steps of an initializer, `T{ ... }` or `.{ ... }`. Run-time code and
//! the evaluator carry out the same ones, on values or in a destination.

use super::Sema;
use crate::zig::ast::*;
use crate::zig::span::Span;
use crate::zig::types::*;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// A part of a struct, union, array, or vector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Field(usize),
    Elem(usize),
}

impl Part {
    pub fn index(self) -> usize {
        match self {
            Self::Field(i) | Self::Elem(i) => i,
        }
    }
}

/// Where the value of a part comes from.
#[derive(Clone, Copy, Debug)]
pub(super) enum PartValue {
    Source(ExprId),
    /// The default value of the field.
    Default,
    /// A `comptime` field has a value of its own, which the source can repeat.
    Own(Option<ExprId>),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct InitStep {
    pub part: Part,
    pub ty: TypeId,
    pub value: PartValue,
}

pub(super) struct InitSteps {
    /// The values in the order of the source, then the defaults.
    pub steps: Vec<InitStep>,
    /// The fields with neither, by index and name.
    pub missing: Vec<(usize, String)>,
}

impl Sema {
    /// The steps of the initializer `fields` at `span` of the type `ty`, whose
    /// layout is resolved. `Err` when it is reported as no initializer of the
    /// type.
    pub(super) fn init_steps(
        &mut self,
        file: FileId,
        span: Span,
        ty: TypeId,
        fields: &[InitField],
    ) -> Result<InitSteps, ()> {
        let named = fields.iter().any(|f| matches!(f, InitField::Named { .. }));
        let all = |steps| InitSteps {
            steps,
            missing: Vec::new(),
        };
        Ok(match self.types.get(ty).clone() {
            TypeKind::Struct(s) if named || s.is_tuple || fields.is_empty() => {
                self.struct_steps(file, ty, &s, fields)?
            }
            TypeKind::Union(u) => {
                let init = self.union_init_field(file, span, ty, fields);
                let (idx, value) = init.ok_or(())?;
                all(Vec::from([InitStep {
                    part: Part::Field(idx),
                    ty: u.fields[idx].ty,
                    value: PartValue::Source(value),
                }]))
            }
            TypeKind::Array(ArrayTypeInfo { len, child, .. }) if !named => {
                all(self.elem_steps(file, span, "array", (len, child), fields)?)
            }
            TypeKind::Vector(VectorTypeInfo { len, child }) if !named => {
                all(self.elem_steps(file, span, "vector", (len.into(), child), fields)?)
            }
            _ => {
                let kind = if named { "struct" } else { "array" };
                let name = self.types.type_name(ty);
                let msg = format!("type `{name}` does not support {kind} initialization syntax");
                self.err(file, span, msg);
                return Err(());
            }
        })
    }

    fn struct_steps(
        &mut self,
        file: FileId,
        ty: TypeId,
        s: &StructInfo,
        fields: &[InitField],
    ) -> Result<InitSteps, ()> {
        let mut steps = Vec::with_capacity(s.fields.len());
        let mut given = vec![false; s.fields.len()];
        for (i, f) in fields.iter().enumerate() {
            let (idx, value) = match f {
                InitField::Positional(value) => (Some(i), *value),
                InitField::Named { name, value, span } => {
                    if self.report_missing_field(file, *span, ty, name) {
                        return Err(());
                    }
                    (s.fields.iter().position(|f| f.name == *name), *value)
                }
            };
            let Some(idx) = idx.filter(|&i| i < s.fields.len()) else {
                let name = self.types.type_name(ty);
                let msg = format!("index `{i}` out of bounds of tuple `{name}`");
                self.err(file, self.expr_span(file, value), msg);
                return Err(());
            };
            given[idx] = true;
            steps.push(InitStep {
                part: Part::Field(idx),
                ty: s.fields[idx].ty,
                value: match s.fields[idx].is_comptime {
                    true => PartValue::Own(Some(value)),
                    false => PartValue::Source(value),
                },
            });
        }
        let mut missing = Vec::new();
        for (i, f) in s.fields.iter().enumerate().filter(|(i, _)| !given[*i]) {
            let value = match f.default_expr.is_some() || f.comptime_val_idx.is_some() {
                _ if f.is_comptime => PartValue::Own(None),
                true => PartValue::Default,
                false => {
                    missing.push((i, f.name.clone()));
                    continue;
                }
            };
            steps.push(InitStep {
                part: Part::Field(i),
                ty: f.ty,
                value,
            });
        }
        Ok(InitSteps { steps, missing })
    }

    /// Whether the initializer at `span` leaves out no part without a default
    /// value; reported otherwise, after the errors in its values.
    pub(super) fn steps_complete(
        &mut self,
        file: FileId,
        span: Span,
        ty: TypeId,
        steps: &InitSteps,
    ) -> bool {
        let is_tuple = matches!(self.types.get(ty), TypeKind::Struct(s) if s.is_tuple);
        self.report_missing_fields(file, span, is_tuple, &steps.missing);
        steps.missing.is_empty()
    }

    fn elem_steps(
        &mut self,
        file: FileId,
        span: Span,
        kind: &str,
        (len, child): (u64, TypeId),
        fields: &[InitField],
    ) -> Result<Vec<InitStep>, ()> {
        if fields.len() as u64 != len {
            let n = fields.len();
            let msg = format!("expected {len} {kind} elements; found {n}");
            self.err(file, span, msg);
            return Err(());
        }
        let step = |(i, f): (usize, &InitField)| {
            let (InitField::Positional(value) | InitField::Named { value, .. }) = f;
            InitStep {
                part: Part::Elem(i),
                ty: child,
                value: PartValue::Source(*value),
            }
        };
        Ok(fields.iter().enumerate().map(step).collect())
    }
}
