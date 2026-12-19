//! Layout dependencies between containers, ordered as Zig's `type_layout`
//! and `struct_defaults` analysis units.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Sema;
use crate::zig::ast::{ExprId, ExprKind};
use crate::zig::diag::ZigNote;
use crate::zig::span::Span;
use crate::zig::types::{ContainerId, FileId, TypeId, TypeKind};

/// Why a type's layout is needed, as Zig's `LayoutResolveReason` words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutReason {
    Variable,
    Constant,
    Field,
    Init,
    Coerce,
    SizeOf,
    AlignOf,
    TypeInfo,
}

impl LayoutReason {
    fn msg(self) -> &'static str {
        match self {
            Self::Variable => "for variable declared here",
            Self::Constant => "for constant declared here",
            Self::Field => "for field declared here",
            Self::Init => "for initialization performed here",
            Self::Coerce => "for coercion performed here",
            Self::SizeOf => "for size query here",
            Self::AlignOf => "for alignment query here",
            Self::TypeInfo => "for type information query here",
        }
    }
}

/// A layout request: where it was made and why.
#[derive(Debug, Clone, Copy)]
pub struct LayoutDep {
    pub file: FileId,
    pub span: Span,
    pub reason: LayoutReason,
}

/// Where the default values of a struct's runtime fields stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Defaults {
    Pending,
    Evaluating,
    Done,
    Failed,
}

impl Sema {
    /// The container whose fields are being resolved that a value of `ty`
    /// holds in place.
    fn layout_in_progress(&self, ty: TypeId) -> Option<ContainerId> {
        match self.types.get(ty) {
            TypeKind::Array(a) => self.layout_in_progress(a.child),
            TypeKind::Vector(v) => self.layout_in_progress(v.child),
            TypeKind::Optional(c) => self.layout_in_progress(*c),
            TypeKind::ErrorUnion { payload, .. } => self.layout_in_progress(*payload),
            TypeKind::Struct(s) if s.container_id.is_none() => (s.fields.iter())
                .filter(|f| !f.is_comptime)
                .find_map(|f| self.layout_in_progress(f.ty)),
            TypeKind::Struct(_) | TypeKind::Union(_) | TypeKind::Enum(_) => self
                .types
                .container_id_of(ty)
                .filter(|c| self.resolving.contains(c)),
            _ => None,
        }
    }

    /// Resolves the layout of `ty`, needed for `reason` at `span` in `file`,
    /// as Zig's `ensureLayoutResolved`. A container `ty` holds in place whose
    /// fields are being resolved is a dependency loop, reported.
    pub fn ensure_layout_resolved(
        &mut self,
        file: FileId,
        span: Span,
        ty: TypeId,
        reason: LayoutReason,
    ) -> bool {
        let dep = LayoutDep { file, span, reason };
        if let Some(c) = self.layout_in_progress(ty) {
            self.report_layout_loop(c, dep);
            return false;
        }
        let outer = self.layout_request.replace(dep);
        self.ensure_type_laid_out(ty);
        self.layout_request = outer;
        true
    }

    /// Reports `dep`, a request for the layout of `c` while its fields are
    /// being resolved, with each request on the way, as Zig words a loop.
    fn report_layout_loop(&mut self, c: ContainerId, dep: LayoutDep) {
        let name = |s: &Self, c: ContainerId| s.types.type_name(s.containers[c.0 as usize].ty);
        let at = self.resolving.iter().position(|&r| r == c).unwrap_or(0);
        let chain = self.resolving[at..].to_vec();
        if chain.len() == 1 {
            let msg = format!(
                "type `{}` depends on itself {}",
                name(self, c),
                dep.reason.msg()
            );
            return self.err(dep.file, dep.span, msg);
        }
        let mut notes = Vec::new();
        let edges = chain.windows(2).zip(&self.resolving_why[at + 1..]);
        for (w, why) in edges {
            let (from, to) = (name(self, w[0]), name(self, w[1]));
            notes.push(match why {
                Some(d) => (
                    d.file,
                    d.span,
                    format!("type `{from}` depends on type `{to}` {}", d.reason.msg()),
                ),
                None => {
                    let decl = &self.containers[w[1].0 as usize];
                    (
                        decl.file,
                        decl.span,
                        format!("type `{from}` depends on type `{to}`"),
                    )
                }
            });
        }
        let last = name(self, *chain.last().unwrap_or(&c));
        let closing = format!(
            "type `{last}` depends on type `{}` {}",
            name(self, c),
            dep.reason.msg()
        );
        notes.push((dep.file, dep.span, closing));
        let hint = "eliminate any one of these dependencies to break the loop";
        notes.push((dep.file, dep.span, String::from(hint)));
        let msg = format!("dependency loop with length {}", chain.len());
        self.err_with_notes_in(dep.file, dep.span, &msg, notes);
    }

    /// [`Self::err`] with notes in the files they name.
    fn err_with_notes_in(
        &mut self,
        file: FileId,
        span: Span,
        msg: &str,
        notes: Vec<(FileId, Span, String)>,
    ) {
        let n = self.diagnostics.len();
        self.err(file, span, msg);
        let path = |s: &Self, f: FileId| s.files.get(f.0 as usize).map(|f| f.path.clone());
        let notes: Vec<ZigNote> = (notes.into_iter())
            .map(|(f, span, message)| ZigNote {
                span,
                file: path(self, f),
                message,
            })
            .collect();
        if let Some(e) = self.diagnostics.get_mut(n) {
            e.notes.splice(0..0, notes);
        }
    }

    /// Evaluates the defaults of the runtime fields of the struct `ty` once
    /// its layout is final, as Zig's `ensureStructDefaultsResolved`; a
    /// request at `span` in `file` while they are evaluated is a loop.
    pub fn ensure_struct_defaults(&mut self, file: FileId, span: Span, ty: TypeId) -> bool {
        let Some(cid) = self.types.container_id_of(ty) else {
            return true;
        };
        match self.defaults.get(&cid) {
            None | Some(Defaults::Done) => true,
            Some(Defaults::Failed) => {
                self.fail_transitively();
                false
            }
            Some(Defaults::Evaluating) => {
                let name = self.types.type_name(ty);
                let msg = format!(
                    "default field values of `{name}` depend on themselves for initialization here"
                );
                self.err(file, span, msg);
                false
            }
            Some(Defaults::Pending) if self.resolving.contains(&cid) => true,
            Some(Defaults::Pending) => self.eval_struct_defaults(cid),
        }
    }

    /// Whether `e` is an initializer, `T{...}` or `.{...}`.
    pub(super) fn is_init_expr(&self, file: FileId, e: ExprId) -> bool {
        matches!(
            self.files[file.0 as usize].ast.expr(e).kind,
            ExprKind::Init { .. }
        )
    }

    /// [`Self::ensure_struct_defaults`] for a request with no site of its
    /// own, reported at the struct's declaration.
    pub(super) fn ensure_struct_defaults_at_decl(&mut self, ty: TypeId) -> bool {
        let Some(c) = self.types.container_id_of(ty) else {
            return true;
        };
        let (file, span) = (
            self.containers[c.0 as usize].file,
            self.containers[c.0 as usize].span,
        );
        self.ensure_struct_defaults(file, span, ty)
    }

    /// Evaluates the pending defaults once no container's fields are being
    /// resolved and no defaults are being evaluated.
    pub(super) fn flush_struct_defaults(&mut self) {
        if !self.resolving.is_empty() || self.defaults_open > 0 {
            return;
        }
        while let Some(c) = self.defaults_queue.pop() {
            if self.defaults.get(&c) == Some(&Defaults::Pending) {
                self.eval_struct_defaults(c);
            }
        }
    }

    fn eval_struct_defaults(&mut self, cid: ContainerId) -> bool {
        let ty = self.containers[cid.0 as usize].ty;
        self.defaults.insert(cid, Defaults::Evaluating);
        self.defaults_open += 1;
        let failed = self.branch_scope(|s| {
            let TypeKind::Struct(st) = s.types.get(ty).clone() else {
                return false;
            };
            for (i, f) in st.fields.iter().enumerate() {
                let Some((dfile, dexpr)) = f.default_expr.filter(|_| !f.is_comptime) else {
                    continue;
                };
                let env = BTreeMap::new();
                let Some(v) = s.eval_comptime_with_target(dfile, cid, &env, dexpr, Some(f.ty))
                else {
                    continue;
                };
                let at = s.files[dfile.0 as usize].ast.expr(dexpr).span;
                let v = s.coerce_comptime(dfile, at, v, f.ty);
                let ci = s.comptime_defaults.len();
                s.comptime_defaults.push(v);
                if let TypeKind::Struct(st) = s.types.get_mut(ty) {
                    st.fields[i].comptime_val_idx = Some(ci);
                }
            }
            s.unit_failed == Some(true)
        });
        self.defaults_open -= 1;
        let state = if failed {
            Defaults::Failed
        } else {
            Defaults::Done
        };
        self.defaults.insert(cid, state);
        if failed {
            self.fail_transitively();
        }
        self.flush_struct_defaults();
        !failed
    }
}
