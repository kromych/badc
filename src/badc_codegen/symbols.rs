//! Resolve imports, exports, and references to definitions in the current unit.

use super::*;

/// One resolved external import: a binding the program reaches
/// for via `Inst::CallExt`, plus everything the codegen and
/// writer need to wire it up. Built once per compilation by
/// [`ResolvedImports::resolve`] from the `#pragma binding(...)`
/// table the preprocessor parsed out of the included headers.
#[derive(Debug, Clone)]
pub struct ResolvedImport {
    /// Flat index into the program's `#pragma binding(...)` table
    /// -- the value the parser stored in the symbol's `val` field
    /// and emitted as `Inst::CallExt`'s `binding_idx`. The
    /// lowering uses [`ResolvedImports::index_of_binding`] to
    /// translate this back into a GOT / IAT slot index when
    /// patching call sites.
    pub binding_idx: i64,
    /// The portable c5-side name (`"printf"`). Used by the VM to
    /// dispatch to the right Rust shim, and in compile-error
    /// messages.
    pub local_name: String,
    /// The dylib's exported symbol (`"_printf"` on macOS,
    /// `"printf"` on Linux, `"printf"` on msvcrt). Goes verbatim
    /// into the symbol table / IAT name table.
    pub real_symbol: String,
    /// Index into [`ResolvedImports::dylibs`] -- which dylib this
    /// binding resolves through. Determines the LC_LOAD_DYLIB /
    /// DT_NEEDED / IMAGE_IMPORT_DESCRIPTOR the writer emits.
    pub dylib_index: usize,
    /// `true` when this import resolves through the runtime's flat
    /// namespace rather than [`Self::dylib_index`]'s dylib: a host
    /// symbol a shared library references and the loader supplies at
    /// `dlopen`. The Mach-O writer emits a flat-lookup bind; the ELF
    /// writer an undefined `.dynsym` entry with no `DT_NEEDED`.
    pub flat_lookup: bool,
    /// `true` when every reference to the import is weak: the Mach-O
    /// writer binds it weak, so dyld sets it to 0 when no image defines it.
    pub weak: bool,
    /// The ordinal a PE import names in place of [`Self::real_symbol`].
    pub ordinal: Option<u16>,
    /// What the symbol is; the ELF writer republishes it on the
    /// undefined `.dynsym` entry.
    pub kind: ImportKind,
    /// `true` if the binding's prototype ended with `, ...)`. The
    /// lowering reads this to decide whether the call site needs
    /// the platform's variadic ABI (macOS arm64 stack-packing,
    /// SysV `xor eax, eax`). Default `false` for bindings whose
    /// prototype the parser hasn't seen.
    pub is_variadic: bool,
    /// [`crate::badc_codegen::program::Binding::prototyped`].
    pub prototyped: bool,
    /// Number of fixed (non-variadic) parameters from the
    /// prototype -- the count *before* the trailing `...`.
    /// macOS arm64's variadic ABI passes these in `int_arg_regs`
    /// per AAPCS64; only the variadic tail spills to the stack.
    /// Meaningful only when `is_variadic == true`.
    pub fixed_args: usize,
    /// Return type tag (`Symbol::type_` encoding -- bare `Ty::Char`
    /// / `Ty::Int` / `Ty::Long` / ... possibly OR'd with the
    /// unsigned bit), `None` without a prototype on record. The codegen
    /// reads it after the call to decide whether the host's return
    /// register holds a sub-word value that needs sign- or zero-extension
    /// before becoming the c5 accumulator. Without the extension, msvcrt's
    /// `int` returns (atoi, fclose, ...) leave the upper 32 bits of RAX
    /// undefined, and a downstream 64-bit comparison against a negative
    /// literal sees garbage.
    pub return_type_tag: Option<i64>,
}

impl ResolvedImport {
    /// True when the prototype on record returns `float` or `double`, which
    /// arrive in the FP return register.
    pub(crate) fn returns_fp(&self) -> bool {
        use crate::badc_codegen::types as ty_helpers;
        self.return_type_tag.is_some_and(|tag| {
            let bare = ty_helpers::strip_unsigned(tag);
            ty_helpers::is_float_ty(bare) || ty_helpers::is_double_ty(bare)
        })
    }
}

/// What an import names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportKind {
    /// A function, or a reference with no type information (`STT_FUNC`).
    Function,
    /// A data object an input symbol table typed `STT_OBJECT`.
    Object,
    /// A shared library's thread-local (`STT_TLS`): its slot holds the
    /// variable's offset from the thread pointer, which the loader writes
    /// (`R_X86_64_TPOFF64`, `R_AARCH64_TLS_TPREL64`).
    ThreadLocal,
}

/// Pre-baked DWARF byte streams from the multi-TU link.
/// `synth_build` populates this from `MergedNative`; the
/// final-image writer drops it into the output's `.debug_*`
/// sections instead of regenerating via `dwarf::emit`.
/// Address slots inside still need rebasing -- the producer
/// emitted them as placeholders paired with reloc records.
#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub struct MergedDwarf {
    pub debug_info: Vec<u8>,
    pub debug_abbrev: Vec<u8>,
    pub debug_line: Vec<u8>,
    pub debug_str: Vec<u8>,
    /// Text-targeting DWARF relocs the linker couldn't apply
    /// without the writer's committed `.text` runtime address.
    /// Each entry stores the placeholder offset inside its
    /// parent merged section, the merged-text offset of the
    /// target, and the write width (4 or 8). The writer adds
    /// `text_vaddr` to `merged_text_offset` and writes
    /// little-endian bytes over the placeholder.
    pub debug_info_text_relocs: Vec<DwarfTextReloc>,
    pub debug_line_text_relocs: Vec<DwarfTextReloc>,
    /// Data-targeting DWARF relocs, the same shape against the merged
    /// data image: a `DW_OP_addr` in an object's `DW_AT_location`. The
    /// offset follows the linker's data convention, with the zero-fill
    /// tail continuing past the image length.
    pub debug_info_data_relocs: Vec<DwarfDataReloc>,
    /// The inputs' `.debug_frame` records; the writer appends its own
    /// table, for the functions the lowering emitted, behind them.
    pub debug_frame: MergedDwarfSection,
    /// Every other `.debug_*` section the link merged.
    pub other: Vec<MergedDwarfSection>,
}

/// A merged `.debug_*` section outside the four [`MergedDwarf`] names,
/// with its placeholders.
#[derive(Debug, Clone, Default)]
pub struct MergedDwarfSection {
    pub name: String,
    pub bytes: Vec<u8>,
    pub text_relocs: Vec<DwarfTextReloc>,
    pub data_relocs: Vec<DwarfDataReloc>,
}

/// One text-targeting DWARF relocation surfaced through [`MergedDwarf`].
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct DwarfTextReloc {
    pub byte_offset: u64,
    pub merged_text_offset: u64,
    pub width: u8,
}

/// One data-targeting DWARF reloc surfaced through [`MergedDwarf`].
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct DwarfDataReloc {
    pub byte_offset: u64,
    pub merged_data_offset: u64,
    pub width: u8,
}

/// When a Mach-O image loads a library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DylibLoad {
    /// If an import binds to it, as an ELF or a PE image does.
    #[default]
    IfUsed,
    /// In any case, for a command names the library.
    Always,
    /// In any case, but the program starts without it (`LC_LOAD_WEAK_DYLIB`), and
    /// the addresses of its imports are null then.
    Weak,
    /// Never: the library is the executable that loads the image, a bundle.
    MainExecutable,
}

/// One resolved dylib the program needs at load time. Distinct from
/// [`crate::badc_codegen::program::DylibSpec`] in that this only contains the
/// dylibs whose bindings the program *uses* -- declaring `<windows.h>`
/// without calling any of its symbols won't pull in `kernel32.dll`.
#[derive(Debug, Clone)]
pub struct ResolvedDylib {
    /// Header-side handle (`"libc"`, `"kernel32"`). Currently used
    /// only for error messages.
    #[allow(dead_code)]
    pub name: String,
    /// Loader-search-name or filesystem path. Goes verbatim into the
    /// LC_LOAD_DYLIB / DT_NEEDED / IMAGE_IMPORT_DESCRIPTOR Name field.
    pub path: String,
    /// The imports of [`DylibLoad::MainExecutable`] bind to the main executable,
    /// and no load command names it.
    pub load: DylibLoad,
}

impl ResolvedDylib {
    /// The target's C runtime library, for code paths that need one
    /// when no `#pragma dylib` is in scope: the legacy-object link
    /// fallback and the Mach-O TLV libSystem anchor.
    pub fn runtime_default(target: Target) -> ResolvedDylib {
        let (name, path) = match target {
            Target::MacOSAarch64 => ("libSystem", "/usr/lib/libSystem.B.dylib"),
            Target::LinuxAarch64 => ("libc", "/lib/ld-linux-aarch64.so.1"),
            Target::LinuxX64 => ("libc", "/lib64/ld-linux-x86-64.so.2"),
            Target::WindowsX64 | Target::WindowsAarch64 => ("msvcrt", "msvcrt.dll"),
            // Neither has one; the link refuses what it leaves undefined.
            Target::Wasm32
            | Target::Wasm64
            | Target::CorgosAarch64
            | Target::CorgosX64
            | Target::UefiAarch64
            | Target::UefiX64 => ("env", "env"),
            Target::Wasm32Wasi | Target::Wasm64Wasi => {
                ("wasi_snapshot_preview1", "wasi_snapshot_preview1")
            }
        };
        ResolvedDylib {
            name: name.to_string(),
            path: path.to_string(),
            load: Default::default(),
        }
    }
}

/// The full set of imports a single compilation needs, derived from
/// the SSA walk + the `#pragma binding` table. Each
/// [`ResolvedImport`]'s position in `imports` is also its GOT / IAT
/// slot index, so the lowering pass and the wire-format writer share
/// a single enumeration without coordinating through a static table.
#[derive(Debug, Default, Clone)]
pub struct ResolvedImports {
    pub imports: Vec<ResolvedImport>,
    pub dylibs: Vec<ResolvedDylib>,
    /// Data symbols bound to a host data object via `#pragma
    /// binding(data <lib>::<local>, "<host>")`. Each entry is
    /// `(local_name, host_symbol, dylib_index)`: the image-side symbol
    /// the source references, the dynamic symbol it resolves to, and
    /// the owning entry in `dylibs`. The ELF writer turns each into a
    /// COPY relocation; PE / Mach-O route the reference through a
    /// loader-filled import slot. Unlike `imports`, these are not call
    /// sites and carry no GOT/PLT slot of their own.
    pub data_bindings: Vec<(String, String, usize)>,
    /// The symbol version an import binds, keyed by
    /// [`ResolvedImport::local_name`], for the libraries the link read.
    /// `Some(None)` is a library that was read and versions nothing; an
    /// absent entry is one no input supplied, and the ELF writer takes
    /// the target's manifest for it.
    pub import_versions: alloc::collections::BTreeMap<String, Option<String>>,
}

impl ResolvedImports {
    /// The language handler a `__try` scope table names, from the target's
    /// C runtime; no binding names it, so its binding index is none.
    pub fn import_language_handler(&mut self, target: Target) {
        const NAME: &str = "__C_specific_handler";
        if self.imports.iter().any(|i| i.local_name == NAME) {
            return;
        }
        let dll = ResolvedDylib::runtime_default(target);
        let dylib_index = match self.dylibs.iter().position(|d| d.path == dll.path) {
            Some(i) => i,
            None => {
                self.dylibs.push(dll);
                self.dylibs.len() - 1
            }
        };
        self.imports.push(ResolvedImport {
            binding_idx: -1,
            local_name: NAME.into(),
            real_symbol: NAME.into(),
            dylib_index,
            flat_lookup: false,
            weak: false,
            ordinal: None,
            kind: ImportKind::Function,
            is_variadic: false,
            prototyped: false,
            fixed_args: 4,
            return_type_tag: None,
        });
    }

    /// Look up the slot index for a given binding-flat index.
    /// `None` if the program doesn't reach for that binding --
    /// callers should treat that as a codegen bug (lowering
    /// shouldn't emit a fixup for an `Inst::CallExt` whose
    /// `binding_idx` isn't in the resolved set).
    pub fn index_of_binding(&self, binding_idx: i64) -> Option<usize> {
        self.imports
            .iter()
            .position(|i| i.binding_idx == binding_idx)
    }

    /// Add a binding the writer needs even if the SSA walk didn't
    /// find a call site for it. Currently used by the ELF
    /// writers' `_start` stub, which always tail-calls libc `exit`
    /// regardless of whether the user's code did.
    ///
    /// Resolves by name through `program.dylibs` the same way the
    /// SSA walk would, so a source that forgot `<stdlib.h>` still
    /// gets the friendly "no `#pragma binding(... ::exit, ...)`"
    /// diagnostic instead of a writer-side panic.
    pub fn force_include_by_name(
        &mut self,
        local_name: &str,
        program: &Program,
    ) -> Result<(), C5Error> {
        if self.imports.iter().any(|i| i.local_name == local_name) {
            return Ok(());
        }
        let mut found: Option<(
            i64,
            &crate::badc_codegen::program::DylibSpec,
            &crate::badc_codegen::program::Binding,
        )> = None;
        let mut binding_idx: i64 = 0;
        'outer: for spec in &program.dylibs {
            for b in &spec.bindings {
                if b.local_name == local_name {
                    found = Some((binding_idx, spec, b));
                    break 'outer;
                }
                binding_idx += 1;
            }
        }
        let Some((idx, spec, b)) = found else {
            return Err(C5Error::hard(
                Code::UNDEFINED_SYMBOL,
                format!(
                    "no `#pragma binding(<dylib>::{local_name}, ...)` is in scope -- the target's \
                 `_start` stub needs `{local_name}` and the codegen has nowhere to import it from. \
                 Did you forget to `#include <stdlib.h>`?"
                ),
            ));
        };
        let dylib_index = match self.dylibs.iter().position(|d| d.name == spec.name) {
            Some(i) => i,
            None => {
                self.dylibs.push(ResolvedDylib {
                    name: spec.name.clone(),
                    path: spec.path.clone(),
                    load: Default::default(),
                });
                self.dylibs.len() - 1
            }
        };
        self.imports.push(ResolvedImport {
            binding_idx: idx,
            local_name: local_name.to_string(),
            real_symbol: b.real_symbol.clone(),
            dylib_index,
            flat_lookup: false,
            weak: false,
            ordinal: None,
            kind: crate::badc_codegen::ImportKind::Function,
            is_variadic: b.is_variadic,
            prototyped: b.prototyped,
            fixed_args: b.fixed_args,
            return_type_tag: b.return_type_tag,
        });
        Ok(())
    }

    /// Import `exit` from the C library when the image binds that library
    /// and no binding for the name is in scope. The import takes a binding
    /// index past the binding table, which no call site carries.
    pub fn include_libc_exit(&mut self, program: &Program) {
        let Some(dylib_index) = self.dylibs.iter().position(|d| d.name == "libc") else {
            return;
        };
        if self.imports.iter().any(|i| i.local_name == "exit") {
            return;
        }
        let bindings: usize = program.dylibs.iter().map(|d| d.bindings.len()).sum();
        self.imports.push(ResolvedImport {
            binding_idx: bindings as i64,
            local_name: "exit".to_string(),
            real_symbol: "exit".to_string(),
            dylib_index,
            flat_lookup: false,
            weak: false,
            ordinal: None,
            kind: crate::badc_codegen::ImportKind::Function,
            is_variadic: false,
            prototyped: true,
            fixed_args: 1,
            return_type_tag: Some(crate::badc_codegen::types::void_ty()),
        });
    }

    /// Add a dylib no import references, for images that depend on a
    /// loader-resolved symbol outside the binding table. Prefers an
    /// in-scope `#pragma dylib` spec whose path contains `fragment`;
    /// falls back to the target's runtime dylib. No-op when a matching
    /// dylib is already listed.
    pub fn ensure_dylib(&mut self, fragment: &str, program: &Program, target: Target) {
        if self.dylibs.iter().any(|d| d.path.contains(fragment)) {
            return;
        }
        let dylib = program
            .dylibs
            .iter()
            .find(|s| s.path.contains(fragment))
            .map(|s| ResolvedDylib {
                name: s.name.clone(),
                path: s.path.clone(),
                load: Default::default(),
            })
            .unwrap_or_else(|| ResolvedDylib::runtime_default(target));
        self.dylibs.push(dylib);
    }

    /// Collect every libc binding the program reaches for and
    /// look each one up in `program.dylibs`. The dylib list is
    /// built by deduplicating against `program.dylibs` ordering,
    /// so a program that calls `printf` (in `libc`) and
    /// `LoadLibraryA` (in `kernel32`) gets two dylibs in that
    /// declaration order.
    ///
    /// Sources: the imports [`Program::bodies`] name.
    pub fn resolve(program: &Program) -> Result<Self, C5Error> {
        Self::resolve_with(program, &[])
    }

    /// [`resolve`](Self::resolve) plus `bodies`, the SSA a caller is about
    /// to lower in place of the program's own. Those bodies are the
    /// authority on which imports the object references: an inlined callee's
    /// `Inst::CallExt` / `Inst::ImmExtCode` survives in its caller after
    /// the callee itself is gone, so scanning only the program's bodies
    /// would leave the binding unresolved and the emit with nothing to point at.
    pub fn resolve_with(
        program: &Program,
        bodies: &[crate::badc_codegen::ir::FunctionSsa],
    ) -> Result<Self, C5Error> {
        let mut seen: alloc::collections::BTreeSet<i64> = alloc::collections::BTreeSet::new();
        let mut used: Vec<i64> = Vec::new();
        let mut push = |idx: i64| {
            if seen.insert(idx) {
                used.push(idx);
            }
        };
        program.bodies.imports(&mut push);
        ssa::bodies::ssa_imports(bodies, &mut push);

        // Resolve each used binding-idx through `program.dylibs`.
        // Build the dylib list lazily: each new dylib gets
        // appended once and its index is reused for any further
        // bindings.
        let mut dylibs: Vec<ResolvedDylib> = Vec::new();
        let mut imports: Vec<ResolvedImport> = Vec::new();
        let weak = program.weak_link_names();
        for binding_idx in used {
            let Some((spec, b)) = lookup_binding(program, binding_idx) else {
                return Err(C5Error::internal(format!(
                    "Inst::CallExt binding_idx {binding_idx} is out of range for the \
                     program's `#pragma binding(...)` table"
                )));
            };
            let dylib_index = match dylibs.iter().position(|d| d.name == spec.name) {
                Some(i) => i,
                None => {
                    dylibs.push(ResolvedDylib {
                        name: spec.name.clone(),
                        path: spec.path.clone(),
                        load: Default::default(),
                    });
                    dylibs.len() - 1
                }
            };
            imports.push(ResolvedImport {
                binding_idx,
                local_name: b.local_name.clone(),
                real_symbol: b.real_symbol.clone(),
                dylib_index,
                flat_lookup: false,
                weak: weak.contains(b.local_name.as_str()),
                ordinal: None,
                kind: crate::badc_codegen::ImportKind::Function,
                is_variadic: b.is_variadic,
                prototyped: b.prototyped,
                fixed_args: b.fixed_args,
                return_type_tag: b.return_type_tag,
            });
        }

        // Data symbols bound via `#pragma binding(data ...)`. A data
        // import is referenced as an object, never called, so it never
        // appears as an `Inst::CallExt`; it is collected here instead.
        // Every such binding in scope is carried through, and its
        // library with it; synth_build emits a COPY relocation only
        // when the final ELF image defines the local symbol zero-filled
        // (the runtime supplies `environ` for every hosted image, so the
        // binding binds it to the host's data object).
        // A binding naming a dllimport object is one too: a PE import
        // table does not tell data from functions.
        let dllimport_objects: alloc::collections::BTreeSet<&str> = (program.symbols.iter())
            .filter(|s| {
                s.dllimport && s.class == crate::badc_codegen::symbol::SymbolClass::Glo as i64
            })
            .map(|s| s.name.as_str())
            .collect();
        let mut data_bindings: Vec<(String, String, usize)> = Vec::new();
        for spec in &program.dylibs {
            for b in &spec.bindings {
                if !b.is_data && !dllimport_objects.contains(b.local_name.as_str()) {
                    continue;
                }
                let dylib_index = match dylibs.iter().position(|d| d.name == spec.name) {
                    Some(i) => i,
                    None => {
                        dylibs.push(ResolvedDylib {
                            name: spec.name.clone(),
                            path: spec.path.clone(),
                            load: Default::default(),
                        });
                        dylibs.len() - 1
                    }
                };
                let entry = (b.local_name.clone(), b.real_symbol.clone(), dylib_index);
                if !data_bindings.contains(&entry) {
                    data_bindings.push(entry);
                }
            }
        }

        // A `#pragma dylib(name, "path")` the unit's own source
        // declared but bound no symbol from still flows through as a
        // LOAD_DYLIB / DT_NEEDED entry: it is how a program names a
        // library it reaches only by runtime lookup, such as AppKit,
        // whose Objective-C classes must be registered before
        // `objc_getClass("NSApplication")` resolves. The passes above
        // collect only the dylibs an import routes to. A bundled
        // header's declaration is not a dependency -- `<math.h>` names
        // libm whether or not the unit calls into it -- so it stops
        // here, and the image records the library only when an import
        // routes to it. Append the rest in source-declared order so the
        // load-command sequence matches the user's intent.
        for spec in &program.dylibs {
            if !spec.own_header && !dylibs.iter().any(|d| d.name == spec.name) {
                dylibs.push(ResolvedDylib {
                    name: spec.name.clone(),
                    path: spec.path.clone(),
                    load: Default::default(),
                });
            }
        }

        Ok(ResolvedImports {
            imports,
            dylibs,
            data_bindings,
            import_versions: alloc::collections::BTreeMap::new(),
        })
    }
}

/// Find the binding at flat-index `binding_idx` across all dylibs
/// in declaration order: the `binding_slot` the lexer seeded each
/// binding's local_name with, a `SymbolClass::Sys` symbol's `val`.
fn lookup_binding(
    program: &Program,
    binding_idx: i64,
) -> Option<(
    &crate::badc_codegen::program::DylibSpec,
    &crate::badc_codegen::program::Binding,
)> {
    if binding_idx < 0 {
        return None;
    }
    let target = binding_idx as usize;
    let mut running = 0usize;
    for spec in &program.dylibs {
        if running + spec.bindings.len() > target {
            return Some((spec, &spec.bindings[target - running]));
        }
        running += spec.bindings.len();
    }
    None
}

/// One resolved data-import copy relocation. `host_symbol` is the
/// dynamic data symbol to bind (e.g. `__environ`); the local data
/// object the image already defines sits at `local_offset` within its
/// `.data` (or `.bss` when `is_bss`) section, `size` bytes wide. The
/// ELF writer exports `host_symbol` at that runtime address and emits
/// an `R_*_COPY` so the loader binds the host's object into the image.
#[derive(Debug, Clone)]
pub struct CopyRelocReq {
    pub host_symbol: String,
    pub local_offset: u64,
    pub is_bss: bool,
    pub size: u64,
    /// The library whose object the copy takes, an index into
    /// [`ResolvedImports::dylibs`], and the version the object binds there,
    /// as [`ResolvedImports::import_versions`] states one.
    pub library: Option<(usize, Option<Option<String>>)>,
}

/// Where each piece of the program-being-built ends up in the final
/// image. The codegen and image-writer halves both populate this --
/// the codegen knows the code bytes, the pinned data bytes, and which
/// libc symbols the code wants to call; the writer arranges them into
/// segments and patches the codegen's GOT / data / function-pointer
/// placeholders with the actual vmaddrs.
/// A defined global symbol exported from an executable image so a
/// dynamically loaded module can bind against it. Carries the
/// attributes the defining unit's `.symtab` gave the symbol, so the
/// writers republish them rather than re-deriving them.
#[derive(Debug, Clone)]
pub struct DynamicExport {
    pub name: String,
    pub section: DynamicExportSection,
    /// Byte offset within the section's offset space (see
    /// [`DynamicExportSection`]).
    pub offset: u64,
    /// Byte length of the object or function body; zero when the
    /// definition carried no size. A consumer resolving a copy
    /// relocation against a data export needs it.
    pub size: u64,
    /// Data object rather than code -- `STT_OBJECT` / `STT_FUNC`.
    pub is_object: bool,
    /// `STB_WEAK` definition: a strong definition elsewhere in the
    /// process overrides it.
    pub weak: bool,
}

/// One row of a linked image's static symbol table: a symbol a unit
/// defines, with the type, binding, size and visibility its `.symtab`
/// gave it.
#[derive(Debug, Clone)]
pub struct ImageSymbol {
    pub name: String,
    pub place: SymbolPlace,
    pub size: u64,
    /// `st_info`: the binding in the high nibble, the type in the low.
    pub info: u8,
    /// `st_other`: the visibility.
    pub other: u8,
}

/// Where an [`ImageSymbol`] lies: a byte offset in [`Build::text`], in
/// [`Build::data`], in the zero-fill past it, or in the thread-local block
/// (`.tdata` then `.tbss`), or a link-time constant (`SHN_ABS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolPlace {
    Text(u64),
    Data(u64),
    Bss(u64),
    Tls(u64),
    Abs(u64),
}

/// The offset space a [`DynamicExport`] addresses. The writer maps
/// the offset to a runtime address and to the output section that
/// holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicExportSection {
    /// Byte offset within [`Build::text`].
    Text,
    /// Byte offset within the merged data-byte space
    /// `[read-only prefix][relro][writable data][zero-fill tail]`: the same
    /// space [`DataFixup`] addresses, so an offset at or past
    /// `Build::data.len()` names a `.bss` byte.
    Data,
    /// Byte offset within the TLS template, `.tdata` then `.tbss`: an ELF
    /// `STT_TLS` symbol's value.
    Tls,
}

/// `.init_array` / `.fini_array` placement in the merged data segment.
/// Each is `(byte offset within `data`, byte length)`, or `None` when the
/// program declares no constructors / destructors. The dynamic-ELF writer
/// converts the offset to a vaddr and emits the matching DT_INIT_ARRAY /
/// DT_FINI_ARRAY (plus the size tags) so the dynamic loader runs the
/// pointer arrays; the slots themselves carry R_*_RELATIVE from the link.
#[derive(Debug, Clone, Copy, Default)]
pub struct InitFiniArrays {
    pub init: Option<(u64, u64)>,
    pub fini: Option<(u64, u64)>,
    /// The PE TLS directory's null-terminated callback array.
    pub tls_callbacks: Option<u64>,
    /// The PE TLS directory's own place, when a unit names `_tls_used`.
    pub tls_directory: Option<u64>,
    /// The PE load-config directory, `_load_config_used`, where an input
    /// defines it.
    pub load_config: Option<u64>,
}

/// A name's place in the unit's own image: a data or a text offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitDef {
    Data(u64),
    Text(usize),
}

pub type UnitDefs = alloc::collections::BTreeMap<String, UnitDef>;

impl UnitDef {
    /// Record the fixup of `part` at `instr_offset` to this plus `addend`.
    pub fn bind(self, build: &mut Build, instr_offset: usize, part: AddrPart, addend: i64) {
        match self {
            UnitDef::Data(data_offset) => build.data_fixups.push(DataFixup {
                instr_offset,
                data_offset,
                addend,
                part,
            }),
            UnitDef::Text(target_native_offset) => build.func_fixups.push(FuncFixup {
                instr_offset,
                target_native_offset,
                addend,
                part,
            }),
        }
    }
}

/// A name's definition in the unit: a data offset, or a function's entry
/// pc and a byte offset from its start.
#[derive(Debug, Clone, Copy)]
pub(crate) enum UnitName {
    Data(u64),
    Func(usize, i64),
}

/// Every data object and function a unit defines, which a by-name reference
/// binds to as an assembler binds one within its file; `funcs` names the
/// unit's functions with their entry pcs.
pub(crate) fn unit_names<'a>(
    program: &'a Program,
    funcs: impl IntoIterator<Item = (&'a str, usize)>,
) -> alloc::collections::BTreeMap<&'a str, UnitName> {
    use crate::badc_codegen::symbol::Linkage;
    use crate::badc_codegen::symbol::SymbolClass;
    let mut defs = alloc::collections::BTreeMap::new();
    for s in &program.symbols {
        if s.class == SymbolClass::Glo as i64
            && s.defined_here
            && !s.is_alias
            && !s.is_thread_local
            && !s.name.is_empty()
            && matches!(s.linkage, Linkage::External | Linkage::Internal)
        {
            defs.insert(s.link_name(), UnitName::Data(s.val.max(0) as u64));
        }
    }
    for (name, pc) in funcs {
        if !name.is_empty() {
            defs.entry(name).or_insert(UnitName::Func(pc, 0));
        }
    }
    // An alias is its target, perhaps through another alias.
    for s in &program.symbols {
        if s.is_alias && s.class == SymbolClass::Glo as i64 && s.defined_here && !s.name.is_empty()
        {
            (defs.entry(s.link_name())).or_insert(UnitName::Data(s.val.max(0) as u64));
        }
    }
    for _ in &program.function_aliases {
        for a in &program.function_aliases {
            if let Some(&UnitName::Func(pc, at)) = defs.get(a.target.as_str())
                && !defs.contains_key(a.name.as_str())
            {
                defs.insert(a.name.as_str(), UnitName::Func(pc, at + a.addend));
            }
        }
    }
    defs
}

/// [`unit_names`] over the lowered functions, placed in the unit's image.
pub fn unit_definitions(program: &Program, build: &Build) -> UnitDefs {
    let lowered = (build.func_names.iter().zip(&build.func_ent_pcs))
        .filter(|&(_, &pc)| build.pc_to_native.get(pc).is_some())
        .map(|(name, &pc)| (name.as_str(), pc));
    (unit_names(program, lowered).into_iter())
        .filter_map(|(name, def)| {
            let def = match def {
                UnitName::Data(off) => UnitDef::Data(off),
                UnitName::Func(pc, at) => {
                    UnitDef::Text(build.pc_to_native.get(pc)?.wrapping_add_signed(at as isize))
                }
            };
            Some((String::from(name), def))
        })
        .collect()
}

/// The start and end symbols a link defines for the section `name`: the
/// `__start_` / `__stop_` pair of a C identifier, and on Mach-O ld64's
/// `section$start$seg$sect` / `section$end$seg$sect` pair of a `seg,sect`.
pub(crate) fn section_bound_names(name: &str, target: Target) -> Option<[String; 2]> {
    if is_c_identifier(name) {
        return Some([format!("__start_{name}"), format!("__stop_{name}")]);
    }
    let (seg, sect) = (crate::badc_codegen::mach_o_name::section_pair(name))
        .filter(|_| target.binary_format() == BinaryFormat::MachO)?;
    let raw = crate::badc_codegen::mach_o_name::RAW;
    Some([
        format!("{raw}section$start${seg}${sect}"),
        format!("{raw}section$end${seg}${sect}"),
    ])
}

/// bfd's test for a section name a `__start_` / `__stop_` pair can be
/// spliced onto: every byte alphanumeric or `_`, so no standard family
/// name qualifies -- each carries a `.`.
pub fn is_c_identifier(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// The bounds of each section the unit's functions or objects name that a
/// link bounds, which its own image defines as a link does: the lowering
/// groups a section's functions and the layout its objects.
pub fn section_bounds(program: &Program, build: &Build) -> Vec<(String, UnitDef)> {
    use crate::badc_codegen::symbol::SymbolClass;
    fn named(s: &crate::badc_codegen::symbol::Symbol, target: Target) -> Option<&str> {
        (s.section_name.as_deref()).filter(|n| section_bound_names(n, target).is_some())
    }
    let functions = || {
        (program.symbols.iter()).filter(|s| s.class == SymbolClass::Fun as i64 && s.defined_here)
    };
    let section_of: alloc::collections::BTreeMap<&str, Option<&str>> = functions()
        .map(|s| (s.def_link_name(), named(s, program.target)))
        .collect();
    let mut text: alloc::collections::BTreeMap<&str, (usize, usize)> = Default::default();
    let mut current = None;
    for (k, (&pc, name)) in build.func_ent_pcs.iter().zip(&build.func_names).enumerate() {
        // A funclet, which no symbol names, follows its function.
        current = section_of.get(name.as_str()).copied().unwrap_or(current);
        let (Some(sec), Some(&start)) = (current, build.pc_to_native.get(pc)) else {
            continue;
        };
        let next = (build.func_ent_pcs.get(k + 1)).and_then(|&p| build.pc_to_native.get(p));
        let end = (build.func_ends.get(k).or(next).copied()).unwrap_or(build.text.len());
        let e = text.entry(sec).or_insert((start, end));
        *e = (e.0.min(start), e.1.max(end));
    }
    let mut data: alloc::collections::BTreeMap<&str, (u64, u64)> = Default::default();
    for s in &program.symbols {
        if s.class == SymbolClass::Glo as i64
            && s.defined_here
            && !s.is_thread_local
            && let Some(sec) = named(s, program.target).filter(|sec| !text.contains_key(sec))
        {
            let (start, end) = (
                s.val.max(0) as u64,
                (s.val + s.data_byte_size).max(0) as u64,
            );
            let e = data.entry(sec).or_insert((start, end));
            *e = (e.0.min(start), e.1.max(end));
        }
    }
    let pair = |sec: &str, a: UnitDef, b: UnitDef| {
        let [start, end] = section_bound_names(sec, program.target).unwrap_or_default();
        [(start, a), (end, b)]
    };
    (text.into_iter())
        .flat_map(|(sec, (a, b))| pair(sec, UnitDef::Text(a), UnitDef::Text(b)))
        .chain(
            (data.into_iter())
                .flat_map(|(sec, (a, b))| pair(sec, UnitDef::Data(a), UnitDef::Data(b))),
        )
        .collect()
}

/// Whether the RIP-relative field at `field` is the operand of a `lea`.
pub fn x86_64_lea_rip(code: &[u8], field: usize) -> bool {
    field >= 2 && code[field - 2] == 0x8D && code[field - 1] & 0xC7 == 0x05
}

/// The GOT slots through which a unit's own image reaches the imported
/// objects (`#pragma binding(data ...)`) it names, registered on first use.
pub struct DataImportSlots {
    hosts: alloc::collections::BTreeMap<String, (String, usize)>,
    slots: alloc::collections::BTreeMap<String, usize>,
    /// The loader looks each up by name alone, not in its binding's library.
    flat: bool,
    path: &'static str,
}

impl DataImportSlots {
    pub fn new(build: &Build, flat: bool, path: &'static str) -> Self {
        let hosts = (build.imports.data_bindings.iter())
            .map(|(local, host, dylib)| (local.clone(), (host.clone(), *dylib)))
            .collect();
        Self {
            hosts,
            slots: alloc::collections::BTreeMap::new(),
            flat,
            path,
        }
    }

    pub fn binds(&self, name: &str) -> bool {
        self.hosts.contains_key(name)
    }

    /// Take `name`, which nothing binds, as the loaded libraries' export
    /// `host`, as a dynamic linker's flat lookup finds it; false where the
    /// lookup is not flat.
    pub fn admit_flat(&mut self, name: &str, host: &str) -> bool {
        if self.flat {
            self.hosts.insert(name.into(), (host.into(), 0));
        }
        self.flat
    }

    /// Route `r` through its object's slot, which stands in for the address
    /// alone: an x86-64 asm `sym(%rip)` qualifies only as a `lea` operand.
    pub fn route_ref(&mut self, build: &mut Build, r: &UserExternDataRef) -> Result<(), C5Error> {
        if let Some(addend) = r.direct_pcrel
            && (addend != -4 || !x86_64_lea_rip(&build.text, r.instr_offset + 3))
        {
            return Err(self.used_in_place(&r.symbol_name));
        }
        let import_index = self.slot(build, &r.symbol_name);
        build.got_fixups.push(GotFixup {
            instr_offset: r.instr_offset,
            part: AddrPart::Whole,
            import_index,
            is_data_load: true,
        });
        Ok(())
    }

    /// The same for an aarch64 asm `adrp` or `add :lo12:` operand.
    pub fn route_asm_operand(
        &mut self,
        build: &mut Build,
        fx: &AsmSymFixup,
        name: &str,
    ) -> Result<(), C5Error> {
        use crate::badc_codegen::asm::AsmRelocKind;
        let part = match fx.kind {
            AsmRelocKind::A64AdrpPage21 | AsmRelocKind::A64GotPage21 if fx.addend == 0 => {
                AddrPart::Page
            }
            AsmRelocKind::A64AddLo12 | AsmRelocKind::A64GotLo12 if fx.addend == 0 => {
                AddrPart::InPage
            }
            _ => return Err(self.used_in_place(name)),
        };
        let import_index = self.slot(build, name);
        build.got_fixups.push(GotFixup {
            instr_offset: fx.instr_offset,
            part,
            import_index,
            is_data_load: true,
        });
        Ok(())
    }

    /// Bind the data slot `r` to its object at load; false when no binding names it.
    pub fn bind_slot(&mut self, build: &mut Build, r: &program::ExternDataReloc) -> bool {
        if !self.binds(&r.symbol_name) {
            return false;
        }
        let import = self.slot(build, &r.symbol_name);
        build.data_import_binds.push(DataImportBind {
            data_offset: r.data_offset,
            import,
            addend: r.addend,
        });
        true
    }

    fn slot(&mut self, build: &mut Build, name: &str) -> usize {
        if let Some(&i) = self.slots.get(name) {
            return i;
        }
        let (real_symbol, dylib_index) = self.hosts[name].clone();
        let i = build.imports.imports.len();
        // A data import has no call stub.
        if build.plt_trampoline_offsets.len() == i {
            build.plt_trampoline_offsets.push(None);
        }
        build.imports.imports.push(ResolvedImport {
            binding_idx: i as i64,
            local_name: name.into(),
            real_symbol,
            dylib_index,
            flat_lookup: self.flat,
            weak: false,
            ordinal: None,
            kind: if self.flat {
                ImportKind::Function
            } else {
                ImportKind::Object
            },
            is_variadic: false,
            prototyped: false,
            fixed_args: 0,
            return_type_tag: None,
        });
        self.slots.insert(name.into(), i);
        i
    }

    fn used_in_place(&self, name: &str) -> C5Error {
        C5Error::hard(
            Code::RELOCATION,
            format!(
                "inline asm uses the imported object `{name}` in place or at an offset; {} \
                 reaches it only through its GOT slot, which stands in for its address alone \
                 (`lea {name}(%rip)`, `adrp` + `add :lo12:{name}`)",
                self.path
            ),
        )
    }
}

/// Which of the unit's definitions a reference names by its symbol, so the
/// link binds it: a weak one, and an interposable one
/// ([`Symbol::is_interposable_definition`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct NamedRefs {
    pub weak: bool,
    pub interposable: bool,
    /// [`crate::badc_codegen::program::Program::no_plt_calls`].
    pub got_calls: bool,
}

impl NamedRefs {
    pub fn of(program: &crate::badc_codegen::program::Program) -> Self {
        Self {
            weak: program.weak_refs_by_name,
            interposable: program.interposable_refs,
            got_calls: program.no_plt_calls,
        }
    }

    pub fn names(self, s: &Symbol) -> bool {
        (self.weak && s.is_weak_definition())
            || (self.interposable && s.is_interposable_definition())
    }

    /// `-fno-plt`: a call to a library binding or to a function this unit
    /// declares without defining loads the callee from its GOT entry,
    /// unless its visibility binds it within the component.
    pub fn calls_through_got(self, s: &Symbol) -> bool {
        use crate::badc_codegen::program::SymVisibility;
        self.got_calls
            && (s.class == SymbolClass::Sys as i64 || (s.is_fun_entity() && !s.defined_here))
            && !matches!(
                s.visibility,
                Some(SymVisibility::Hidden | SymVisibility::Internal)
            )
    }
}
