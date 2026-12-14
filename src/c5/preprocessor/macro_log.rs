//! The macro definitions of a unit in definition order: a redefinition
//! keeps its place and `#undef` drops the name.

use crate::hash::HashMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::directive::Directive;
use super::{FnMacro, LinePass, Preprocessor, Site};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MacroDef {
    pub name: String,
    /// A function-like macro's parameters, without a variadic `...`.
    pub params: Option<Vec<String>>,
    pub variadic: bool,
    /// The GNU named-rest parameter of `#define f(a, rest...)`.
    pub va_name: Option<String>,
    pub body: String,
    /// Where the name was defined: file, line and column, 1-based.
    pub file: String,
    pub line: u32,
    pub col: u32,
}

/// Definition order with tombstones for the names `#undef` removed.
#[derive(Default)]
pub(super) struct MacroLog {
    order: Vec<Option<String>>,
    slot: HashMap<String, usize>,
    sites: HashMap<String, (String, u32, u32)>,
}

/// Names the expansion site gives a value.
const DYNAMIC: [&str; 8] = [
    "__FILE__",
    "__LINE__",
    "__COUNTER__",
    "__DATE__",
    "__TIME__",
    "__TIMESTAMP__",
    "__INCLUDE_LEVEL__",
    "__BASE_FILE__",
];

impl Preprocessor {
    /// Record each definition from now on, after the predefines by name.
    pub fn log_macros(&mut self) {
        let mut log = MacroLog::default();
        let mut names: Vec<&String> = self.macros.keys().chain(self.fn_macros.keys()).collect();
        names.sort();
        for name in names {
            log.define(name, ("<builtin>".to_string(), 1, 1));
        }
        self.macro_log = Some(log);
    }

    /// Log a definition the command line or `#pragma pop_macro` made at
    /// `site`, or the removal, for `defined` false.
    pub(super) fn log_reinstated(&mut self, name: &str, defined: bool, site: Site<'_>) {
        let Some(log) = self.macro_log.as_mut() else {
            return;
        };
        let key = crate::c5::ident::key(name.trim());
        match defined {
            true => log.define(&key, (site.file.to_string(), site.line as u32, 1)),
            false => log.remove(&key),
        }
    }

    /// The macros defined at the end of the pass, in definition order.
    pub fn logged_macros(&self) -> Vec<MacroDef> {
        let Some(log) = self.macro_log.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for name in log.order.iter().flatten() {
            if DYNAMIC.contains(&name.as_str()) {
                continue;
            }
            let (params, variadic, va_name, body) =
                match (self.macros.get(name), self.fn_macros.get(name)) {
                    (Some(body), _) => (None, false, None, body.clone()),
                    (
                        None,
                        Some(FnMacro {
                            params,
                            body,
                            is_variadic,
                            va_name,
                        }),
                    ) => (
                        Some(params.clone()),
                        *is_variadic,
                        va_name.clone(),
                        body.clone(),
                    ),
                    (None, None) => continue,
                };
            let (file, line, col) = log.sites.get(name).cloned().unwrap_or_default();
            out.push(MacroDef {
                name: name.clone(),
                params,
                variadic,
                va_name,
                body,
                file,
                line,
                col,
            });
        }
        out
    }
}

impl LinePass<'_, '_> {
    /// Log the definition or removal a directive on `line` made.
    pub(super) fn log_directive(&mut self, parsed: &Directive<'_>, line: &str, line_no: usize) {
        let name = match parsed {
            Directive::Define(name, _) | Directive::DefineFn(name, ..) => *name,
            Directive::Undef(name) => {
                let key = crate::c5::ident::key(name);
                if let Some(log) = self.pp.macro_log.as_mut() {
                    log.remove(&key);
                }
                return;
            }
            _ => return,
        };
        let col = (name.as_ptr() as usize).wrapping_sub(line.as_ptr() as usize) + 1;
        let col = if col <= line.len() { col } else { 1 };
        let key = crate::c5::ident::key(name);
        let site = (self.filename.to_string(), line_no as u32, col as u32);
        if let Some(log) = self.pp.macro_log.as_mut() {
            log.define(&key, site);
        }
    }
}

impl MacroLog {
    fn define(&mut self, name: &str, site: (String, u32, u32)) {
        if !self.slot.contains_key(name) {
            self.slot.insert(name.to_string(), self.order.len());
            self.order.push(Some(name.to_string()));
        }
        self.sites.insert(name.to_string(), site);
    }

    fn remove(&mut self, name: &str) {
        if let Some(at) = self.slot.remove(name) {
            self.order[at] = None;
        }
    }
}
