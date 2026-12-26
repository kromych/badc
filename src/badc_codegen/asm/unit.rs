//! Assembly units, standalone or contributed by file-scope asm statements.
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::diag::{Config, Diagnostic, Level, Sink};
use crate::badc_codegen::program::{AliasBind, FunctionAlias, Program};
use crate::badc_codegen::{C5Error, ElfClass, Target};

/// Options for an assembly source after any preprocessing.
#[derive(Clone, Debug)]
pub struct AssemblerOptions {
    pub target: Target,
    pub elf_class: ElfClass,
    pub source_label: String,
    pub diag: Config,
}

impl AssemblerOptions {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            elf_class: ElfClass::default(),
            source_label: String::new(),
            diag: Config::default(),
        }
    }
}

/// Assemble a single source unit. Line markers identify the original lines
/// of a preprocessed source. The returned program has only the storage and
/// symbols the assembler directives define.
pub fn assemble(text: &str, opts: AssemblerOptions) -> Result<Program, C5Error> {
    let label = opts.source_label;
    let (text, lines) = super::AsmSourceMap::read(text, &label);
    let mut unit = AsmUnit::default();
    let mut sink = Sink::new(opts.diag, Default::default());
    // A row at the level its code resolves to; an ignored warning is none.
    let diagnostic = |sink: &Sink, e: super::AsmError| {
        let loc = lines.loc(e.line);
        let level = match e.is_error() {
            true => Level::Error,
            false => sink.level(e.code, loc.as_ref()),
        };
        let text = super::source_message(&e.text);
        let d = match loc {
            Some(loc) => Diagnostic::new(e.code, level, Some(loc), text),
            None => Diagnostic::new(e.code, level, None, alloc::format!("{label}: {text}")),
        };
        let d = e.invoked_at.iter().fold(d, |d, &line| {
            d.with_note(lines.loc(line), "macro invoked from here")
        });
        (level != Level::Ignore).then_some(d)
    };
    match unit.ingest(&text, opts.target, opts.elf_class, false) {
        Ok(warnings) => {
            for e in warnings {
                if let Some(d) = diagnostic(&sink, e) {
                    sink.record(d);
                }
            }
        }
        Err(rows) => {
            let rows = rows.0.into_iter();
            let rows = rows.filter_map(|e| diagnostic(&sink, e));
            return Err(C5Error::Compile(rows.collect()));
        }
    }
    let mut program = unit.into_program(opts.target, Vec::new());
    program.asm_unit = true;
    program.source_path = label;
    program.warnings = sink.take();
    Ok(program)
}

#[derive(Default)]
pub(crate) struct AsmUnit {
    /// File-scope `asm("...")` templates, validated at parse time
    /// (section data directives only). The codegen materializes them
    /// into the object's named sections under the emit target's
    /// directive conventions.
    file_asm: Vec<String>,

    /// `.weak` symbol names from file-scope asm, bound STB_WEAK by the
    /// object writer wherever the name surfaces.
    pub(crate) asm_weak_names: Vec<String>,
    /// `.globl` symbol names from file-scope asm, given an undefined global
    /// entry when the unit neither defines nor references the name.
    asm_global_names: Vec<String>,
    /// The names the two lists above hold.
    asm_bound_names: [crate::hash::HashSet<String>; 2],
    /// Symbol visibility named by `.hidden` / `.internal` / `.protected` in
    /// file-scope asm.
    asm_visibility: Vec<(String, crate::badc_codegen::program::SymVisibility)>,
    /// Names `.variant_pcs` marks in file-scope asm.
    pub(crate) asm_variant_pcs: Vec<String>,
    /// `.set name, target` symbol aliases from file-scope asm, merged
    /// onto `Program::function_aliases`.
    asm_sym_sets: Vec<(String, String, i64)>,
    /// `.file "name"` operands from file-scope asm, in directive order.
    asm_file_names: Vec<String>,
    /// `.ident` strings from file-scope asm, in directive order.
    asm_idents: Vec<String>,
    /// Sink the parse-time validation materializes every file-scope asm
    /// template into, in source order. Per unit, as the codegen sink is:
    /// a location expression may reach a label an earlier template
    /// defined (`.size name, .-name` split across two `asm()`).
    asm_validate_sink: crate::badc_codegen::asm::AsmSectionSink,

    /// Names given external linkage by a file-scope `asm(".globl name");`.
    /// The directive may precede the definition, so the names are applied
    /// once the unit is complete.
    pub(crate) pending_asm_globl: Vec<String>,
}

impl AsmUnit {
    pub(crate) fn add_weak(&mut self, name: String) {
        if self.asm_bound_names[0].insert(name.clone()) {
            self.asm_weak_names.push(name);
        }
    }

    /// Record a `.set` alias of the unit, a later assignment to the same name
    /// winning.
    pub(crate) fn set_alias(&mut self, name: &str, target: &str, addend: i64) {
        let e = (String::from(name), String::from(target), addend);
        match self.asm_sym_sets.iter_mut().find(|(n, _, _)| n == name) {
            Some(slot) => *slot = e,
            None => self.asm_sym_sets.push(e),
        }
    }

    /// Run one assembly source unit through the section-directive engine and
    /// record it for the object writers. `globl_shortcut` routes a stream of
    /// nothing but `.globl` at C symbols, which only a translation unit has.
    ///
    /// Shared by the file-scope `asm("...")` parse and the assembler driver so
    /// both accept the same constructs and reject the rest identically,
    /// every bad statement at its line of `text`.
    pub(crate) fn ingest(
        &mut self,
        text: &str,
        target: Target,
        elf_class: ElfClass,
        globl_shortcut: bool,
    ) -> Result<Vec<super::AsmError>, super::AsmErrors> {
        if !cfg!(feature = "assembler") {
            return Err(super::NO_ASSEMBLER.into());
        }
        if target.is_wasm() {
            if text.trim().is_empty() {
                return Ok(Vec::new());
            }
            return Err(super::AsmErrors::at(
                0,
                alloc::string::String::from(
                    "file-scope inline assembly is not supported for WebAssembly",
                ),
            ));
        }
        use super::{AsmError, AsmErrors, AsmSectionItem};
        // Comment stripping, assembler macro expansion, and the per-definition
        // rename of redefined numeric labels, once; the stored text is the
        // prepared form so the codegen materialization sees the same
        // statements the validation below does.
        let aarch64 = target.is_aarch64();
        let comments = if aarch64 {
            super::AsmComments::A64
        } else {
            super::AsmComments::X86
        };
        let super::AsmPrepared {
            text: prepared,
            origin,
            mut errors,
        } = super::prepare_file_asm_text(text, comments);
        let text = prepared.as_str();
        // The unit-level names below leave the assembler for the C symbols.
        let format = target.binary_format();
        let sym = |n: &str| super::asm_symbol_name(format, n).into_owned();
        // Errors at lines of the prepared text.
        let mut later = Vec::new();
        // The stream outside pushed sections is either linkage directives only
        // (`.globl name`, applied to a C symbol) or a trampoline body (labels +
        // instructions in the default `.text` section). The first routes through
        // `.globl` collection; the second is assembled as a `.text` section.
        // The probe runs the function-scope extractor, which rejects forms
        // only the file-scope one accepts (`.text` switches, `.subsection`),
        // so its error falls through to the file-scope parse.
        let dialect = super::AsmDialect::of(aarch64, format);
        let mut blocks = match super::extract_asm_sections(text, dialect) {
            Ok(Some(ex)) if globl_shortcut && ex.is_linkage_only() => {
                for name in ex.globl_names() {
                    self.pending_asm_globl.push(sym(name));
                }
                ex.blocks
            }
            _ => super::extract_file_scope_asm_sections_noting(text, dialect, &mut later),
        };
        for b in &blocks {
            for li in &b.items {
                match &li.item {
                    AsmSectionItem::Data { values, .. }
                        if values
                            .iter()
                            .any(|v| matches!(v, super::AsmSectionValue::OperandConst(_))) =>
                    {
                        later.push(AsmError::at(
                            li.line,
                            String::from(
                                "operand reference in file-scope asm (no operands at file scope)",
                            ),
                        ));
                    }
                    // Unit-level symbol directives: `.weak name` binds the
                    // symbol weak wherever it is defined; `.set name, target`
                    // is an object-level alias emitted at the target's
                    // definition.
                    AsmSectionItem::Weak(name) => {
                        self.add_weak(sym(name));
                    }
                    AsmSectionItem::Global(name) => {
                        let name = sym(name);
                        if self.asm_bound_names[1].insert(name.clone()) {
                            self.asm_global_names.push(name);
                        }
                    }
                    AsmSectionItem::Visibility { name, vis } => {
                        let name = sym(name);
                        match self.asm_visibility.iter_mut().find(|(n, _)| *n == name) {
                            Some(e) => e.1 = *vis,
                            None => self.asm_visibility.push((name, *vis)),
                        }
                    }
                    AsmSectionItem::VariantPcs(name) => {
                        if format != crate::badc_codegen::target::BinaryFormat::Elf {
                            later.push(AsmError::at(
                                li.line,
                                String::from("`.variant_pcs` marks an ELF symbol"),
                            ));
                        }
                        let name = sym(name);
                        if !self.asm_variant_pcs.contains(&name) {
                            self.asm_variant_pcs.push(name);
                        }
                    }
                    AsmSectionItem::File(name) => {
                        self.asm_file_names.push(name.clone());
                    }
                    AsmSectionItem::Ident(s) => {
                        self.asm_idents.push(s.clone());
                    }
                    AsmSectionItem::SymSet { name, target } => {
                        self.set_alias(&sym(name), &sym(target), 0);
                    }
                    // `.set name, sym + k` names the same alias at an offset.
                    // A target this unit's layout places defines the name as
                    // a label of the owning section instead; the object
                    // writer drops the alias record there.
                    AsmSectionItem::SetExpr { name, expr } => {
                        if let Some((target, addend)) = super::asm_sym_offset_expr(expr) {
                            let (name, target) = (sym(name), sym(target));
                            self.set_alias(&name, &target, addend);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Assemble the section's instructions and materialize into the unit's
        // validation sink now so directive and encoding errors are diagnosed at
        // the source line; the codegen re-materializes into the object's
        // sections under the emit target's conventions. The sink spans the unit
        // so a template resolves the labels its predecessors defined, matching
        // the codegen materialization, which shares one sink per unit.
        match crate::badc_codegen::encode_file_asm_section_code(&mut blocks, target, elf_class) {
            Ok(warnings) => later.extend(warnings),
            Err(e) => later.extend(e.0),
        }
        // The layout reads every statement's size: it needs all of them.
        if !errors.iter().any(|(_, e)| e.is_error())
            && !later.iter().any(AsmError::is_error)
            && let Err(e) = super::materialize_asm_sections(
                &blocks,
                &super::AsmOperandResolver::NONE,
                &|_| None,
                &|_| None,
                aarch64,
                &mut self.asm_validate_sink,
            )
        {
            later.extend(e.0);
        }
        later.append(&mut self.asm_validate_sink.warnings);
        // In source statement order; an expansion error first on a tie.
        for mut e in later {
            let read = e.line.checked_sub(1).unwrap_or(u32::MAX);
            origin.place(&mut e);
            errors.push((read, e));
        }
        errors.sort_by_key(|&(read, _)| read);
        let warnings = AsmErrors::split(errors.into_iter().map(|(_, e)| e).collect())?;
        self.file_asm.push(prepared);
        Ok(warnings)
    }

    /// [`Program::asm_definitions`](crate::badc_codegen::program::Program::asm_definitions)
    /// from what the file-scope asm laid out. A symbol-valued `.set` is an
    /// alias of [`Program::function_aliases`](crate::badc_codegen::program::Program::function_aliases).
    fn definitions(&self, target: Target) -> BTreeMap<String, bool> {
        use super::AsmSymValue;
        let format = target.binary_format();
        let sym = |n: &str| super::asm_symbol_name(format, n).into_owned();
        let sink = &self.asm_validate_sink;
        let labels = (sink.sections.all().iter()).flat_map(|s| &s.labels);
        let mut defined: BTreeMap<String, bool> = labels.map(|l| (sym(&l.name), false)).collect();
        for d in &sink.sym_decls {
            if d.common.is_some() {
                defined.entry(sym(&d.name)).or_insert(true);
            } else if let Some(AsmSymValue::Abs(_)) = d.value {
                defined.entry(sym(&d.name)).or_insert(false);
            }
        }
        defined
    }

    /// The assembler's contribution to a program. C supplies any aliases
    /// declared outside asm and extends the result with its own data and bodies.
    pub(crate) fn into_program(self, target: Target, mut aliases: Vec<FunctionAlias>) -> Program {
        let asm_definitions = self.definitions(target);
        // A .set takes its binding from .globl or .weak in either order.
        for (name, target, addend) in self.asm_sym_sets {
            aliases.push(FunctionAlias {
                name,
                target,
                bind: AliasBind::Assigned,
                addend,
            });
        }
        Program {
            file_asm: self.file_asm,
            asm_weak_names: self.asm_weak_names,
            asm_global_names: self.asm_global_names,
            asm_definitions,
            asm_visibility: self.asm_visibility,
            variant_pcs: self.asm_variant_pcs,
            asm_file_names: self.asm_file_names,
            asm_idents: self.asm_idents,
            function_aliases: aliases,
            ..Program::empty(target)
        }
    }
}
