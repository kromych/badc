//! The names and the sections of functions and statics in object files.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Sema;
use super::resolve::{attr_str, inline_of};
use super::typeck::defs::Res;
use crate::badc_codegen::mach_o_name::{MachOSection, name as mach_o_name};
use crate::badc_codegen::target::BinaryFormat;
use crate::rust::ast::{Attr, FnDecl, has_attr};
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::{FnHead, HirFn, HirGlobalDef, LinkName, Placement};
use crate::rust::names;
use crate::rust::span::Span;

impl Sema {
    fn is_mach_o(&self) -> bool {
        self.config.target.binary_format() == BinaryFormat::MachO
    }

    /// The symbol that an attribute gives. After `\x01` it is as the object file has it.
    fn symbol(&self, given: String) -> String {
        match given.strip_prefix('\x01') {
            Some(symbol) if self.is_mach_o() => mach_o_name(symbol).into_owned(),
            Some(symbol) => symbol.into(),
            None => given,
        }
    }

    /// The symbol of the foreign item `name`.
    pub(super) fn foreign_symbol(&self, name: &str, attrs: &[Attr]) -> String {
        match attr_str(attrs, "link_name") {
            Some(given) => self.symbol(given),
            None => names::spelled(name).into_owned(),
        }
    }

    /// The name of the item `name` of `path` in the object file.
    pub(super) fn link_name(&self, path: &str, name: &str, attrs: &[Attr]) -> LinkName {
        if let Some(given) = attr_str(attrs, "export_name") {
            return LinkName::Exported(self.symbol(given));
        }
        if has_attr(attrs, "no_mangle") {
            return LinkName::Exported(names::spelled(name).into_owned());
        }
        let segments = path.split("::").chain([name]).filter(|s| !s.is_empty());
        let segments =
            segments.map(|s| s.replace(|c: char| !c.is_ascii_alphanumeric() && c != '_', "_"));
        LinkName::Internal(segments.collect::<Vec<_>>().join("."))
    }

    /// The errors for the symbols that more than one of the functions and statics define.
    pub(super) fn check_symbols(&self, fns: &[HirFn]) -> Vec<RustError> {
        let fns = fns.iter().map(|f| (&f.head.link_name, f.span));
        let statics = self.globals.iter().filter_map(|g| match &g.def {
            HirGlobalDef::Here { link_name, .. } => Some((link_name, g.span)),
            HirGlobalDef::Extern(_) => None,
        });
        let named = fns.chain(statics).filter_map(|(name, span)| match name {
            LinkName::Exported(name) | LinkName::Public(name) => Some((name, span)),
            LinkName::Internal(_) => None,
        });
        let mut named: Vec<(&String, Span)> = named.collect();
        named.sort_by_key(|(name, span)| (*name, span.start()));
        let repeated = named.windows(2).filter(|two| two[0].0 == two[1].0);
        let errors = repeated.map(|two| {
            let message = format!("symbol `{}` is already defined", two[1].0);
            RustError::new(Phase::Sema, two[1].1, message)
        });
        errors.collect()
    }

    /// The section that `#[link_section]` names, unless it is empty.
    fn named_section(attrs: &[Attr]) -> Option<String> {
        attr_str(attrs, "link_section").filter(|name| !name.is_empty())
    }

    /// The section `spec` in the form that the object writer reads.
    fn mach_o_section(spec: MachOSection<'_>, is_code: bool, span: Span) -> Res<String> {
        let form = spec.elf_form(is_code);
        form.map(|_| format!("{spec}"))
            .map_err(|why| RustError::new(Phase::Sema, span, why))
    }

    fn mach_o_specifier(name: &str, span: Span) -> Res<MachOSection<'_>> {
        MachOSection::parse(name).map_err(|why| {
            let message = format!("mach-o section specifier {why}");
            RustError::new(Phase::Sema, span, message)
        })
    }

    /// The section of a function.
    fn code_section(&self, attrs: &[Attr], span: Span) -> Res<Option<String>> {
        let Some(name) = Self::named_section(attrs) else {
            return Ok(None);
        };
        if !self.is_mach_o() {
            return Ok(Some(name));
        }
        let spec = Self::mach_o_specifier(&name, span)?;
        Self::mach_o_section(spec, true, span).map(Some)
    }

    /// The place of a static.
    pub(super) fn placement(&self, attrs: &[Attr], span: Span) -> Res<Placement> {
        let Some(name) = Self::named_section(attrs) else {
            return Ok(Placement::Data);
        };
        if !self.is_mach_o() {
            return Ok(Placement::Section(name));
        }
        let spec = Self::mach_o_specifier(&name, span)?;
        // The loader does not run the functions that a section lists for the end of a program.
        if spec.kind_name() == "mod_term_funcs" {
            return Ok(Placement::Data);
        }
        Self::mach_o_section(spec, false, span).map(Placement::Section)
    }

    /// The head of the function `decl` of `path`.
    pub(super) fn fn_head(&self, path: &str, decl: &FnDecl, attrs: &[Attr]) -> Res<FnHead> {
        Ok(FnHead {
            name: decl.name.clone(),
            link_name: self.link_name(path, &decl.name, attrs),
            link_section: self.code_section(attrs, decl.name_span)?,
            call: decl.call,
            inline: inline_of(attrs),
            is_cold: has_attr(attrs, "cold"),
            is_promotable: has_attr(attrs, "rustc_promotable"),
        })
    }
}
