//! The `f80` and `f128` routines of Zig's compiler-rt that the
//! transcendental builtins call (`src/zig/compiler_rt.zig`): an operand
//! known at comptime is evaluated by the routine, as Zig's `Value` does, and
//! one known at run time calls its instance.

use alloc::format;
use alloc::string::String;

use crate::c5::softfloat::F128;
use crate::zig::parser::parse;
use crate::zig::span::{LineMap, Span};
use crate::zig::stdlib::COMPILER_RT_SOURCE;
use crate::zig::types::{FileId, TypeId};

use super::comptime_val::{ComptimeVal, TypedComptime};
use super::{CallSite, FnTemplateKey, Sema, SourceFile};

impl Sema {
    /// The routine of the family `name` (`sin`) for floats of `bits`, when
    /// compiler-rt has one: `sin_f128`.
    fn float_routine(&mut self, name: &str, bits: u16) -> Option<(String, FnTemplateKey)> {
        if !matches!(bits, 80 | 128) {
            return None;
        }
        let routine = format!("{name}_f{bits}");
        let file = self.compiler_rt_file()?;
        let cid = self.ensure_file_container(file);
        if !self.container_has_decl(cid, &routine) {
            return None;
        }
        let key = self
            .resolve_container_decl(cid, &routine)?
            .fn_template()?
            .clone();
        Some((routine, key))
    }

    /// The bundled compiler-rt module, parsed when a routine is first needed.
    fn compiler_rt_file(&mut self) -> Option<FileId> {
        if let Some(file) = self.compiler_rt {
            return file;
        }
        let file = parse(COMPILER_RT_SOURCE).ok().map(|ast| {
            self.files.push(SourceFile {
                name: String::from("compiler_rt"),
                path: String::from("<compiler_rt>"),
                sub_path: String::from("compiler_rt.zig"),
                ast,
                line_map: LineMap::new(COMPILER_RT_SOURCE),
            });
            FileId(self.files.len() as u32 - 1)
        });
        self.compiler_rt = Some(file);
        file
    }

    /// Instantiates the routine of `name` a run-time operand of the float
    /// type `ty` calls, when compiler-rt computes it.
    pub(crate) fn use_float_routine(&mut self, name: &str, ty: TypeId) {
        let Some(bits) = self.types.wide_float_bits(ty) else {
            return;
        };
        let Some((routine, key)) = self.float_routine(name, bits) else {
            return;
        };
        if !self.float_routines.contains_key(&routine) {
            let site = CallSite::root(self.compiler_rt_file().unwrap_or(FileId(0)), Span::DUMMY);
            if let Some(fid) = self.instantiate_concrete(&key, site) {
                self.float_routines.insert(routine, fid);
            }
        }
    }

    /// The routine of `name` evaluated at `f`, of the float format of `bits`;
    /// none where compiler-rt has no routine. Like Zig's evaluation, which
    /// runs the compiler's own, it does not count against the branch quota.
    pub(crate) fn eval_float_routine(&mut self, name: &str, f: F128, bits: u16) -> Option<F128> {
        let (_, key) = self.float_routine(name, bits)?;
        let ty = if bits == 80 {
            TypeId::F80
        } else {
            TypeId::F128
        };
        let site = CallSite::root(self.compiler_rt_file()?, Span::DUMMY);
        let arg = TypedComptime::new(ty, ComptimeVal::Float(f));
        let r = self.branch_scope(|s| {
            s.eval_quota = usize::MAX;
            s.call_comptime_fn(&key, &[arg], site)
        })?;
        self.float_value(&r, ty)
    }
}
