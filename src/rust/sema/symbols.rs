//! The names and the sections of functions and statics in object files.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Sema;
use super::resolve::{attr_str, has_attr, inline_of};
use super::typeck::defs::Res;
use crate::badc_backend::linker::object::{InitTable, init_table};
use crate::badc_codegen::mach_o_name::{MachOSection, name as mach_o_name};
use crate::badc_codegen::target::BinaryFormat;
use crate::rust::ast::{Attr, FnDecl, is_c_abi};
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::{FnHead, LinkName, Placement};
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
        match self.config.target.binary_format() {
            BinaryFormat::MachO => {
                let spec = Self::mach_o_specifier(&name, span)?;
                let at_exit = match (spec.kind_name(), spec.sect) {
                    ("mod_init_funcs", _) | ("regular", "__mod_init_func") => false,
                    ("mod_term_funcs", _) | ("regular", "__mod_term_func") => true,
                    _ => return Self::mach_o_section(spec, false, span).map(Placement::Section),
                };
                let priority = None;
                Ok(Placement::Startup { at_exit, priority })
            }
            BinaryFormat::Elf => {
                let (at_exit, priority) = match init_table(&name) {
                    Some(InitTable::Init(priority)) => (false, priority),
                    Some(InitTable::Fini(priority)) => (true, priority),
                    Some(InitTable::Crt(_)) | None => return Ok(Placement::Section(name)),
                };
                Ok(Placement::Startup { at_exit, priority })
            }
            // The linker orders the tables of the C runtime by the names of their sections.
            _ => Ok(Placement::Section(name)),
        }
    }

    /// The head of the function `decl` of `path`.
    pub(super) fn fn_head(&self, path: &str, decl: &FnDecl, attrs: &[Attr]) -> Res<FnHead> {
        Ok(FnHead {
            name: decl.name.clone(),
            link_name: self.link_name(path, &decl.name, attrs),
            link_section: self.code_section(attrs, decl.name_span)?,
            is_c_abi: is_c_abi(decl.abi.as_deref()),
            inline: inline_of(attrs),
            is_cold: has_attr(attrs, "cold"),
            is_promotable: has_attr(attrs, "rustc_promotable"),
        })
    }
}
