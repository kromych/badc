//! Whole-program frontends consume their own inputs before the per-file frontend.

use super::args::Cli;
use super::diag::{eprint_diagnostic, eprint_error};
use super::inputs::{Inputs, StdinSource};
use super::options::{Mode, SourceKind};

type Run = fn(Cli, Inputs, &StdinSource, Objects);

pub(super) fn frontend(kind: SourceKind) -> Option<Run> {
    match kind {
        #[cfg(feature = "modula2")]
        SourceKind::Modula2 { .. } => Some(super::m2::run_modula2),
        #[cfg(feature = "c3")]
        SourceKind::C3 { .. } => Some(super::c3::run_c3),
        #[cfg(feature = "zig")]
        SourceKind::Zig => Some(super::zig::run_zig),
        #[cfg(feature = "fortran")]
        SourceKind::Fortran { .. } => Some(super::fortran::run_fortran),
        _ => None,
    }
}

pub(super) fn select(cli: &Cli, inputs: &Inputs) -> Option<Run> {
    let mut groups = inputs.sources.iter().filter_map(|path| {
        let kind = cli.front.source_kind(path);
        frontend(kind).map(|run| (std::mem::discriminant(&kind), run))
    });
    let (kind, run) = groups.next()?;
    if groups.any(|(other, _)| other != kind) {
        check_mixed(cli);
    }
    Some(run)
}

pub(super) fn check_mixed(cli: &Cli) {
    let why = if !cli.syntax_only
        && !matches!(cli.mode, Mode::NativeExecutable | Mode::SharedLibrary)
    {
        cli.mode.flag_name()
    } else if cli.compile_only && cli.output_path.is_some() {
        "-c or -S with one output path"
    } else if cli.deps.is_some() || cli.dump_records || cli.dump_prototypes || cli.dump_enumerators
    {
        "dependency and C metadata options"
    } else if let Some(flag) = &cli.codegen.code_mode_flag {
        flag.as_str()
    } else {
        return;
    };
    eprint_diagnostic(format!(
        "badc: error: {why} cannot combine multiple whole-program languages"
    ));
    std::process::exit(1);
}

#[derive(Default)]
pub(crate) struct Objects {
    native: Vec<badc::NativeObject>,
    wasm: Vec<badc::WasmObject>,
    pub(super) first: Option<String>,
}

impl Objects {
    pub(super) fn emit(&mut self, cli: &Cli, program: badc::Program, path: &str) {
        self.first.get_or_insert_with(|| path.to_owned());
        let placed = cli.mode == Mode::NativeExecutable
            && cli.exec_form().placed()
            && cli.target.binary_format() == badc::BinaryFormat::Elf;
        let mut opts = cli.codegen.relocatable_options(
            cli.front.optimize,
            !cli.target.is_wasm() && !placed,
            &cli.front.diag,
        );
        opts.output_kind = badc::OutputKind::Relocatable;
        if !cli.target.is_wasm() && cli.mode == Mode::SharedLibrary {
            opts.pic = true;
            opts.pie = false;
        }
        let notes = program.undefined_notes();
        let emitted =
            badc::emit_native_reporting(program, cli.target, opts, None).unwrap_or_else(|e| {
                eprint_error("badc: ", &e);
                std::process::exit(1);
            });
        eprint!("{}", emitted.ssa_dump);
        if cli.target.is_wasm() {
            let obj = badc::parse_wasm_object(&emitted.image, path).unwrap_or_else(|e| {
                eprint_diagnostic(format!("badc: {path}: {e}"));
                std::process::exit(1);
            });
            self.wasm.push(obj);
        } else {
            let mut obj = badc::parse_native_elf(&emitted.image).unwrap_or_else(|e| {
                eprint_diagnostic(format!("badc: {path}: {e}"));
                std::process::exit(1);
            });
            obj.source = path.to_owned();
            obj.undefined_notes = notes;
            self.native.push(obj);
        }
    }

    pub(super) fn finish(self, cli: Cli, inputs: Inputs, stdin: &StdinSource) {
        if let Some(next) = select(&cli, &inputs) {
            return next(cli, inputs, stdin, self);
        }
        if cli.syntax_only || cli.compile_only {
            if !inputs.sources.is_empty() {
                if cli.syntax_only {
                    super::objects::check_syntax(&cli, &inputs, stdin);
                } else {
                    super::objects::compile_objects(&cli, &inputs, stdin);
                }
            }
            return;
        }
        if cli.target.is_wasm() {
            super::driver::refuse_link_options(&cli, false);
            super::native_link::link_wasm_image(
                &cli,
                inputs.sources,
                inputs.ordered,
                self.wasm,
                self.first.as_deref(),
                stdin,
            );
        } else {
            super::native_link::link_image_with_prebuilt(
                &cli,
                inputs,
                stdin,
                self.native,
                self.first.as_deref(),
            );
        }
    }
}
