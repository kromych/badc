//! The program a run executes as a Wasm module: a project's units compiled
//! for `wasm32-wasi` and linked in memory with badc's WASI C library.

use std::cell::RefCell;
use std::collections::BTreeMap;

use badc::diag::{Diagnostic, Sink};
use badc::{
    C5Error, CompileOptions, NativeOptions, OutputKind, Target, WasmLinkItem, WasmLinkOptions,
    WasmLinked, WasmObject, embedded_runtime, embedded_source_label, link_wasm_items,
    parse_wasm_object,
};

use crate::gfx::PlaygroundGfx;
use crate::link::compile_unit_objects;
use crate::link::{LinkedBuild, ProjectFile, UnitObjects, compile_embedded_reloc};
use crate::{VM_MEMORY_LIMIT, WASM_STACK_BYTES};

/// The target a run by the Wasm engine compiles for.
pub const TARGET: Target = Target::Wasm32Wasi;
/// The import module of the `<playground.h>` functions.
const PLAYGROUND_MODULE: &str = "playground";

thread_local! {
    /// The startup object of each entry name.
    static STARTUP: RefCell<BTreeMap<String, WasmObject>> = const { RefCell::new(BTreeMap::new()) };
}

/// The object that defines `_start`, which calls `entry`.
fn startup_object(entry: &str, epoch_secs: i64) -> Result<WasmObject, C5Error> {
    if let Some(obj) = STARTUP.with_borrow(|s| s.get(entry).cloned()) {
        return Ok(obj);
    }
    let (name, body) = embedded_runtime()[0];
    let label = embedded_source_label("runtime", name, TARGET);
    let defines = [("__BADC_C5_START__", "1"), ("__BADC_ENTRY__", entry)];
    let mut opts = NativeOptions::new().with_optimize();
    opts.output_kind = OutputKind::Relocatable;
    let source = body.to_string();
    let (bytes, _) = compile_embedded_reloc(&label, source, TARGET, epoch_secs, &defines, &opts)?;
    let obj = parse_wasm_object(&bytes, &label)?;
    STARTUP.with_borrow_mut(|s| s.insert(entry.to_string(), obj.clone()));
    Ok(obj)
}

/// Compile and link `units`. A `<playground.h>` function the program calls
/// and does not define is an import of the `playground` module.
pub fn build_wasm_program(
    units: &[&ProjectFile],
    copts: &CompileOptions,
    nopts: &NativeOptions,
    entry_flag: Option<&str>,
    epoch_secs: i64,
) -> Result<LinkedBuild, (String, Vec<Diagnostic>)> {
    let mut reloc_opts = nopts.clone();
    reloc_opts.output_kind = OutputKind::Relocatable;
    reloc_opts.listing = false;
    let UnitObjects {
        objects,
        ssa_parts,
        mut diagnostics,
        entry,
        ..
    } = compile_unit_objects(units, TARGET, copts, &reloc_opts, true)?;
    let entry = entry_flag.map(str::to_string).or(entry);
    let entry = entry.unwrap_or_else(|| "main".to_string());
    let link = || -> Result<WasmLinked, C5Error> {
        let mut parsed = vec![startup_object(&entry, epoch_secs)?];
        for (name, bytes) in &objects {
            parsed.push(parse_wasm_object(bytes, name)?);
        }
        // Only the page's debugger needs a breakpoint table, a shadow call
        // stack and the suspension import. Keep normal runs free of all three.
        let mut exports = Vec::new();
        if reloc_opts.debug_info {
            let label = "<playground-debug>";
            let (bytes, _) = compile_embedded_reloc(
                label,
                include_str!("debug_hooks.c").to_owned(),
                TARGET,
                epoch_secs,
                &[],
                &NativeOptions::new().with_optimize(),
            )?;
            parsed.push(parse_wasm_object(&bytes, label)?);
            exports = ["enter", "leave", "line", "arm", "frame"]
                .map(|name| format!("__badc_dbg_{name}"))
                .into();
        }
        let supplied = |field: &str| {
            PlaygroundGfx::supplies(field)
                && !parsed
                    .iter()
                    .any(|o| o.funcs.iter().any(|f| f.name == field))
        };
        let imported: Vec<Vec<bool>> = (parsed.iter())
            .map(|o| o.func_imports.iter().map(|i| supplied(&i.field)).collect())
            .collect();
        for (obj, supplied) in parsed.iter_mut().zip(imported) {
            for (import, _) in obj
                .func_imports
                .iter_mut()
                .zip(supplied)
                .filter(|(_, s)| *s)
            {
                import.module = PLAYGROUND_MODULE.to_string();
            }
        }
        let items = (parsed.into_iter())
            .map(|o| WasmLinkItem::Object(Box::new(o)))
            .collect();
        let options = WasmLinkOptions {
            target: TARGET,
            gc_sections: true,
            entry: Some("_start".to_string()),
            program_entry: entry.clone(),
            stack_size: WASM_STACK_BYTES as u32,
            max_memory: Some(VM_MEMORY_LIMIT as u32),
            pull_wasi_libc: true,
            strip_debug: !reloc_opts.debug_info,
            exports,
            ..WasmLinkOptions::default()
        };
        match crate::link::runtime_set(TARGET, true) {
            Some(set) => set.link_wasm_items(items, &options),
            None => link_wasm_items(items, &options),
        }
    };
    let linked = match link() {
        Ok(linked) => linked,
        Err(e) => return Err((e.to_string(), [&diagnostics, e.diagnostics()].concat())),
    };
    let mut sink = Sink::new(nopts.diag.clone(), Default::default());
    for (code, text) in linked.warnings {
        sink.emit(code, None, text);
    }
    let failed = sink.has_errors();
    diagnostics.extend(sink.take());
    if failed {
        let msg = "badc: error: warnings treated as errors";
        return Err((msg.to_string(), diagnostics));
    }
    Ok(LinkedBuild {
        image: linked.module,
        ssa_dump: ssa_parts.join("\n"),
        diagnostics,
    })
}
