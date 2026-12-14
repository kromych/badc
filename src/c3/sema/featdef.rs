//! `$featdef`: the features a program declares, and the values of the
//! derived ones, resolved before any `@feat` or `$feat` is evaluated.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{Analyzer, SourceUnit};
use crate::c3::ast::{BinaryOp, Expr, ExprKind, FeatDefDecl, TopDecl, UnaryOp};
use crate::c3::parser::decl::is_valid_const_name;
use crate::c3::span::Span;
use crate::diag::Code;

/// c3c's built-in features, which `$featdef` may not redeclare.
const BUILTIN_FEATURES: &[&str] = &[
    "AARCH64",
    "ANDROID",
    "ARCH_128_BIT",
    "ARCH_16_BIT",
    "ARCH_32_BIT",
    "ARCH_64_BIT",
    "ARCH_8_BIT",
    "ARM",
    "ARMB",
    "ASAN",
    "BACKTRACE",
    "BENCHMARKING",
    "BIG_ENDIAN",
    "BSD",
    "CUSTOM_LIBC",
    "DARWIN",
    "DEBUG_SYMBOLS",
    "EMSCRIPTEN",
    "FREEBSD",
    "FREESTANDING",
    "FREESTANDING_ELF",
    "FREESTANDING_MACHO",
    "FREESTANDING_PE32",
    "FREESTANDING_WASM",
    "IOS",
    "LIBC",
    "LINUX",
    "LITTLE_ENDIAN",
    "MACOS",
    "MSAN",
    "NATIVE_F16",
    "NATIVE_I128",
    "NETBSD",
    "NO_LIBC",
    "OPENBSD",
    "POSIX",
    "PRINT_PANIC",
    "RISCV32",
    "RISCV64",
    "SAFE_MODE",
    "TESTING",
    "TSAN",
    "TVOS",
    "WASI",
    "WASM",
    "WASM32",
    "WASM64",
    "WATCHOS",
    "WIN32",
    "X86",
    "X86_64",
    "XTENSA",
];

/// A declared feature's resolution: a derived one is evaluated once.
#[derive(Clone, Copy, PartialEq)]
enum State {
    Plain,
    Pending(usize),
    Running,
    Done(bool),
    Failed,
}

struct Resolver<'a> {
    defs: Vec<(usize, &'a FeatDefDecl)>,
    states: BTreeMap<&'a str, State>,
}

/// Whether `name` is a feature the compiler defines, which `$featdef`,
/// `-D` and `-U` may not name.
pub fn is_builtin_feature(name: &str) -> bool {
    BUILTIN_FEATURES.contains(&name)
}

impl Analyzer {
    /// Whether feature `name` is enabled. C3 deprecates testing a feature
    /// that is not enabled, declared, or built in; the first test warns.
    pub(crate) fn feature_enabled(&mut self, name: &str, span: Span) -> bool {
        if self.features.contains(name) {
            return true;
        }
        if !self.declared_features.contains(name)
            && !is_builtin_feature(name)
            && self.warned_features.insert(String::from(name))
        {
            self.warn(
                Code::UNDECLARED_FEATURE,
                span,
                "This feature has not been defined, use $featdef to define it. \
                 Checking for a feature without defining it is deprecated.",
            );
        }
        false
    }

    pub(super) fn resolve_feature_defs(&mut self, units: &[SourceUnit]) {
        let library = core::mem::take(&mut self.library_feature_defs);
        let saved = self.cur_unit_idx;
        self.resolve_feature_defs_in(units, &library);
        self.cur_unit_idx = saved;
    }

    /// Resolves the library's declarations, which name no loaded unit, and
    /// then the units', so a conflict is reported at the program's own.
    fn resolve_feature_defs_in<'a>(&mut self, units: &'a [SourceUnit], library: &'a [FeatDefDecl]) {
        let mut r = Resolver {
            defs: library.iter().map(|fd| (usize::MAX, fd)).collect(),
            states: BTreeMap::new(),
        };
        for (ui, unit) in units.iter().enumerate() {
            for sec in &unit.file.sections {
                for d in &sec.decls {
                    match d {
                        TopDecl::FeatDef(fd) => r.defs.push((ui, fd)),
                        TopDecl::CtIf(_) | TopDecl::CtSwitch { .. } => {
                            self.reject_nested_featdefs(ui, core::slice::from_ref(d));
                        }
                        _ => {}
                    }
                }
            }
        }
        let mut ok = true;
        for i in 0..r.defs.len() {
            let (ui, fd) = r.defs[i];
            let name = fd.name.as_str();
            if name.is_empty() {
                continue;
            }
            self.cur_unit_idx = ui;
            if BUILTIN_FEATURES.contains(&name) {
                self.err(
                    fd.span,
                    format!("'{name}' is a built-in feature and cannot be redeclared."),
                );
                ok = false;
            } else if let Some(&prev) = r.states.get(name) {
                if prev != State::Plain || fd.derived.is_some() {
                    self.err(
                        fd.span,
                        format!("'{name}' was already declared, and derived $featdefs may only be declared once."),
                    );
                    ok = false;
                }
            } else {
                let state = if fd.derived.is_some() {
                    State::Pending(i)
                } else {
                    State::Plain
                };
                r.states.insert(name, state);
            }
        }
        if !ok {
            return;
        }
        self.declared_features = r.states.keys().map(|n| String::from(*n)).collect();
        let unknown: Vec<String> = (self.given_features.iter())
            .filter(|_| !self.defines_reach_c)
            .filter(|n| !is_builtin_feature(n) && !self.declared_features.contains(*n))
            .cloned()
            .collect();
        for name in unknown {
            let msg = format!("an unknown feature '{name}' was defined.");
            self.diag.emit(Code::UNKNOWN_FEATURE, None, msg);
        }
        for i in 0..r.defs.len() {
            let name = r.defs[i].1.name.as_str();
            if r.states.get(name) == Some(&State::Pending(i)) {
                self.resolve_feature(&mut r, name);
            }
        }
        for (name, state) in &r.states {
            let (State::Done(_) | State::Failed) = state else {
                continue;
            };
            let Some(&(ui, fd)) = r.defs.iter().find(|(_, d)| d.name == *name) else {
                continue;
            };
            self.cur_unit_idx = ui;
            let how = if self.removed_features.contains(*name) {
                "removed with '-U'"
            } else if self.given_features.contains(*name) {
                "set with '-D' or added as a project 'feature'"
            } else {
                continue;
            };
            self.err(
                fd.span,
                format!("'{name}' is a derived feature (declared with '=') and cannot be {how}."),
            );
        }
    }

    fn reject_nested_featdefs(&mut self, ui: usize, decls: &[TopDecl]) {
        for d in decls {
            match d {
                TopDecl::FeatDef(fd) => {
                    self.cur_unit_idx = ui;
                    self.err(
                        fd.span,
                        "'$featdef' is only valid at the top level of a module.",
                    );
                }
                TopDecl::CtIf(ct) => {
                    self.reject_nested_featdefs(ui, &ct.then_decls);
                    self.reject_nested_featdefs(ui, &ct.else_decls);
                }
                TopDecl::CtSwitch { cases, default, .. } => {
                    for (_, body) in cases {
                        self.reject_nested_featdefs(ui, body);
                    }
                    self.reject_nested_featdefs(ui, default);
                }
                _ => {}
            }
        }
    }

    /// Evaluates the derived feature `name` and enables it when it holds
    /// and `-U` does not remove it.
    fn resolve_feature<'a>(&mut self, r: &mut Resolver<'a>, name: &'a str) -> Option<bool> {
        let i = match r.states.get(name) {
            Some(State::Pending(i)) => *i,
            Some(State::Done(v)) => return Some(*v),
            Some(State::Plain) => return Some(self.features.contains(name)),
            Some(State::Failed) => return None,
            Some(State::Running) => {
                let (ui, fd) = (r.defs.iter()).find(|(_, d)| d.name == name).copied()?;
                self.cur_unit_idx = ui;
                self.err(
                    fd.span,
                    format!("The default of feature '{name}' depends on itself."),
                );
                r.states.insert(name, State::Failed);
                return None;
            }
            None => return None,
        };
        r.states.insert(name, State::Running);
        let (ui, fd) = r.defs[i];
        let expr = fd.derived.as_ref()?;
        let value = self.eval_derived_feature(r, ui, expr);
        if r.states.get(name) == Some(&State::Failed) {
            return None;
        }
        let Some(v) = value else {
            r.states.insert(name, State::Failed);
            return None;
        };
        r.states.insert(name, State::Done(v));
        if v && !self.removed_features.contains(name) {
            self.features.insert(String::from(name));
        }
        Some(v)
    }

    fn eval_derived_feature<'a>(
        &mut self,
        r: &mut Resolver<'a>,
        ui: usize,
        e: &'a Expr,
    ) -> Option<bool> {
        match &e.kind {
            ExprKind::Unary {
                op: UnaryOp::LogNot,
                expr,
            } => self.eval_derived_feature(r, ui, expr).map(|v| !v),
            ExprKind::Binary {
                op: op @ (BinaryOp::BitAnd | BinaryOp::BitOr),
                lhs,
                rhs,
            } => {
                let l = self.eval_derived_feature(r, ui, lhs)?;
                let rv = self.eval_derived_feature(r, ui, rhs)?;
                Some(if *op == BinaryOp::BitAnd {
                    l && rv
                } else {
                    l || rv
                })
            }
            ExprKind::Ident(name) if is_valid_const_name(name) => {
                if BUILTIN_FEATURES.contains(&name.as_str()) {
                    return Some(self.features.contains(name.as_str()));
                }
                if !r.states.contains_key(name.as_str()) {
                    self.cur_unit_idx = ui;
                    self.err(e.span, format!("'{name}' is not a defined feature."));
                    return None;
                }
                self.resolve_feature(r, name)?;
                Some(self.features.contains(name.as_str()))
            }
            ExprKind::BoolLit(_) => {
                self.cur_unit_idx = ui;
                self.err(
                    e.span,
                    "A derived feature may only refer to other features.",
                );
                None
            }
            _ => {
                self.cur_unit_idx = ui;
                self.err(
                    e.span,
                    "Only feature names, '!', '&', '|' and '( )' are allowed in a derived feature.",
                );
                None
            }
        }
    }
}
