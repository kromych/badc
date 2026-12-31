//! The routines of Zig's compiler-rt (`src/zig/compiler_rt/`) that float
//! operations call: the transcendental builtins for every width, an `f16`
//! through the `f32` routine as compiler-rt's does, and the `f80` and
//! `f128` operations `crate::zig::rt_routines` names. An operand known at
//! comptime is evaluated by the routine, as Zig's `Value` does; analysis
//! instantiates the routine of each operation a run-time body performs.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::softfloat::{F128, Format};
use crate::zig::hir::{HirBinOp, HirBuiltinOp, HirCastKind, HirExpr, HirExprKind, HirReduceOp};
use crate::zig::parser::parse_own_module;
use crate::zig::rt_routines::{RtOp, conversion, routine};
use crate::zig::span::{LineMap, Span};
use crate::zig::stdlib::COMPILER_RT_SOURCE;
use crate::zig::types::{FileId, TypeId};

use super::comptime_val::{ComptimeVal, TypedComptime};
use super::{CallSite, FnTemplateKey, Sema, SourceFile};

impl Sema {
    /// The routine `name` of the bundled compiler-rt; an error at `span` of
    /// `file` naming the bundled source when it does not parse or declare it.
    fn bundled_routine(&mut self, name: &str, file: FileId, span: Span) -> Option<FnTemplateKey> {
        let rt = match self.compiler_rt_file() {
            Ok(rt) => rt,
            Err(msg) => {
                self.err(file, span, format!("the bundled `compiler_rt.zig` {msg}"));
                return None;
            }
        };
        let cid = self.ensure_file_container(rt);
        let key = (self.container_has_decl(cid, name))
            .then(|| self.resolve_container_decl(cid, name))
            .flatten()
            .and_then(|d| d.fn_template(&self.types).cloned());
        if key.is_none() {
            let msg =
                format!("the bundled `compiler_rt.zig` does not declare the routine `{name}`");
            self.err(file, span, msg);
        }
        key
    }

    /// The bundled compiler-rt module, parsed when a routine is first needed,
    /// or why it does not parse.
    fn compiler_rt_file(&mut self) -> Result<FileId, String> {
        if let Some(file) = &self.compiler_rt {
            return file.clone();
        }
        let line_map = LineMap::new(COMPILER_RT_SOURCE);
        let file = match parse_own_module(COMPILER_RT_SOURCE) {
            Ok(ast) => {
                self.files.push(SourceFile {
                    name: String::from("compiler_rt"),
                    path: String::from("<compiler_rt>"),
                    sub_path: String::from("compiler_rt.zig"),
                    ast,
                    line_map,
                });
                Ok(FileId(self.files.len() as u32 - 1))
            }
            Err(errs) => Err(errs.first().map_or(String::from("does not parse"), |e| {
                let at = line_map.line_col(e.span.start);
                format!("does not parse: {}:{}: {}", at.line, at.col, e.message)
            })),
        };
        self.compiler_rt = Some(file.clone());
        file
    }

    /// Instantiates the routine `name` for a run-time call at `span` of `file`.
    fn use_routine(&mut self, name: String, file: FileId, span: Span) {
        if self.float_routines.contains_key(&name) {
            return;
        }
        let Some(key) = self.bundled_routine(&name, file, span) else {
            return;
        };
        let site = CallSite::root(key.file, Span::DUMMY);
        match self.instantiate_concrete(&key, site) {
            Some(fid) => {
                self.float_routines.insert(name, fid);
            }
            None => {
                let msg =
                    format!("the bundled `compiler_rt.zig` routine `{name}` does not analyze");
                self.err(file, span, msg);
            }
        }
    }

    /// Instantiates the routines that the analyzed bodies not yet scanned
    /// call; whether that queued bodies to analyze.
    pub(crate) fn use_float_routines(&mut self) -> bool {
        let queued = self.fn_pending_bodies.len();
        for i in 0..self.hir_fns.len() {
            let f = &self.hir_fns[i];
            let analyzed = self.bodies_done.contains(&f.id)
                || !f.body.stmts.is_empty()
                || f.body.result.is_some();
            if !analyzed || !self.rt_scanned.insert(f.id) {
                continue;
            }
            let (file, mut uses) = (f.file, Vec::new());
            f.body
                .for_each_expr(&mut |e| self.routines_of(e, &mut uses));
            for (name, span) in uses {
                self.use_routine(name, file, span);
            }
        }
        self.fn_pending_bodies.len() > queued
    }

    /// The routines that `e` and its subexpressions call, with their spans.
    fn routines_of(&self, e: &HirExpr, out: &mut Vec<(String, Span)>) {
        let target = self.types.target;
        let bits = |ty: TypeId| self.types.float_bits(self.types.scalar_type(ty));
        let rt = |op: RtOp, ty: TypeId| match (op, bits(ty)?) {
            // Half multiply-add uses an exact product in binary64.
            (RtOp::Fma, 16) => None,
            (_, b) => routine(op, b.max(32), target),
        };
        let names: Vec<String> = match &e.kind {
            HirExprKind::Binary { op, lhs, .. } => (binary_rt_op(*op).and_then(|r| rt(r, lhs.ty)))
                .into_iter()
                .collect(),
            HirExprKind::Reduce { op, val } => {
                let r = match op {
                    HirReduceOp::Add => Some(RtOp::Add),
                    HirReduceOp::Mul => Some(RtOp::Mul),
                    _ => None,
                };
                r.and_then(|r| rt(r, val.ty)).into_iter().collect()
            }
            HirExprKind::Builtin { op, args } if !args.is_empty() => {
                let ty = args[0].ty;
                let family =
                    (op.float_routine().zip(bits(ty))).map(|(f, w)| format!("{f}_f{}", w.max(32)));
                let ops = builtin_rt_ops(*op).iter().filter_map(|r| rt(*r, ty));
                family.into_iter().chain(ops).collect()
            }
            HirExprKind::Cast {
                kind: HirCastKind::FloatToFloat,
                operand,
            } => (bits(operand.ty).zip(bits(e.ty)))
                .and_then(|(from, to)| conversion(from, to, target))
                .into_iter()
                .collect(),
            _ => Vec::new(),
        };
        out.extend(names.into_iter().map(|n| (n, e.span)));
        e.for_each_child(&mut |c| self.routines_of(c, out));
    }

    /// The routine of `name` evaluated at `f`, of the float format of `bits`;
    /// none where compiler-rt has no routine. Like Zig's evaluation, which
    /// runs the compiler's own, it does not count against the branch quota.
    pub(crate) fn eval_float_routine(
        &mut self,
        name: &str,
        f: F128,
        bits: u16,
        file: FileId,
        span: Span,
    ) -> Option<F128> {
        let key = self.bundled_routine(&format!("{name}_f{}", bits.max(32)), file, span)?;
        let (ty, f) = match bits {
            16 => (TypeId::F32, f.convert(Format::F16, Format::F32)),
            32 => (TypeId::F32, f),
            64 => (TypeId::F64, f),
            80 => (TypeId::F80, f),
            _ => (TypeId::F128, f),
        };
        let site = CallSite::root(key.file, Span::DUMMY);
        let arg = TypedComptime::new(ty, ComptimeVal::Float(f));
        let r = self.branch_scope(|s| {
            s.eval_quota = usize::MAX;
            s.call_comptime_fn(&key, &[arg], site)
        })?;
        let r = self.float_value(&r, ty)?;
        Some(if bits == 16 {
            r.convert(Format::F32, Format::F16)
        } else {
            r
        })
    }
}

/// The routine of the binary operator `op` over floats.
fn binary_rt_op(op: HirBinOp) -> Option<RtOp> {
    Some(match op {
        HirBinOp::Add => RtOp::Add,
        HirBinOp::Sub => RtOp::Sub,
        HirBinOp::Mul => RtOp::Mul,
        HirBinOp::Div => RtOp::Div,
        HirBinOp::Rem => RtOp::Fmod,
        _ => return None,
    })
}

/// The routines besides a transcendental one that the builtin `op` calls.
fn builtin_rt_ops(op: HirBuiltinOp) -> &'static [RtOp] {
    use HirBuiltinOp as B;
    match op {
        B::Sqrt => &[RtOp::Sqrt],
        B::Floor => &[RtOp::Floor],
        B::Ceil => &[RtOp::Ceil],
        B::Trunc => &[RtOp::Trunc],
        B::Round => &[RtOp::Round],
        B::MulAdd => &[RtOp::Fma],
        B::Rem => &[RtOp::Fmod],
        B::Mod => &[RtOp::Fmod, RtOp::Add],
        B::DivExact | B::DivTrunc => &[RtOp::Div, RtOp::Trunc],
        B::DivFloor => &[RtOp::Div, RtOp::Floor],
        B::DivCeil => &[RtOp::Div, RtOp::Ceil],
        _ => &[],
    }
}
