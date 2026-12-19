//! The C library export set the bundled headers describe for a target.
//!
//! A hosted link resolves undefined references that name C library
//! entry points against this set. Such a reference carries no
//! `#pragma binding`: C99 7.1.4p2 lets a program declare a library
//! function itself instead of including its header, and an object from
//! another toolchain states no routing at all.
//!
//! Which names the library has is a property of the target, and the
//! bundled headers' binding set is badc's description of it -- already
//! what every declared call binds through. Reading the link host's own
//! shared object instead would make the image depend on the machine
//! that ran the compiler.
//!
//! Names are admitted on demand: `headers::headers_declaring` names
//! the headers that declare a symbol, each is preprocessed for the
//! target once, and their bindings decide the answer.
//!
//! A binding also states the symbol the library ships the name under,
//! not always the name itself -- `_puts` on Mach-O, `_write` on
//! msvcrt. 7.1.4p2 makes a self-declared call the call the header
//! would have made, so the import carries the binding's symbol.
//!
//! A PE image that loads the user-mode C runtime also links kernel32.dll
//! by default, as link.exe does through the C runtime library's
//! `/DEFAULTLIB:kernel32.lib`; a name no other input resolves is looked up
//! in its description ([`super::system_dlls`]), which no bundled header's
//! bindings cover in full. After the on-demand sources a name is looked up
//! in the C library's own exports: libSystem's on Mach-O
//! (`dylibs/libSystem.txt`), glibc's on ELF, which the symbol-version
//! manifest lists (`libc/versions/elf-<arch>.txt`), and msvcrt.dll's, then
//! ucrtbase.dll's, on PE.

#![cfg(feature = "std")]

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::{String, ToString};

use super::object::{NativeMachine, SharedLibrary};
use crate::c5::codegen::{BinaryFormat, Machine, Target};
use crate::c5::headers;
use crate::c5::mach_o_name;
use crate::c5::object::so_versions;
use crate::c5::preprocessor::Preprocessor;

/// The `#pragma dylib` name the bundled headers give the target's C
/// library. On PE that is `msvcrt`: every bundled header that declares
/// a C library entry point for Windows binds it there, and the
/// embedded startup runtime imports `exit`, `atexit` and
/// `__getmainargs` from the same `msvcrt.dll`. The `ucrtbase` handle a
/// few headers also name holds what msvcrt.dll does not export, the
/// place `libm` takes on the ELF side, and is no more implicit here
/// than `libm` is there.
fn c_library_dylib(target: Target) -> &'static str {
    match target.binary_format() {
        BinaryFormat::Elf | BinaryFormat::MachO => "libc",
        BinaryFormat::Pe => "msvcrt",
        BinaryFormat::Wasm => "wasi_snapshot_preview1",
    }
}

/// The `#pragma dylib` name and the DLL of the UCRT, which the bundled
/// headers bind what msvcrt.dll lacks to.
const UCRT_DYLIB: &str = "ucrtbase";
/// The DLL a PE image loading the user-mode C runtime links by default.
const DEFAULT_DLL: &str = "kernel32.dll";
const UCRT_DLL: &str = "ucrtbase.dll";
/// The DLL the bundled headers bind the C library to.
const MSVCRT_DLL: &str = "msvcrt.dll";
/// libSystem and its exports to an arm64 image, sorted (gen_libsystem_exports.py).
const LIBSYSTEM: &str = "/usr/lib/libSystem.B.dylib";
const LIBSYSTEM_EXPORTS: &str = include_str!("dylibs/libSystem.txt");

/// The `#pragma dylib` names of the C library's parts besides its main one:
/// glibc's libm, libdl, libpthread, librt and libutil, whose functions a
/// program may declare itself as it may libc's (C99 7.1.4p2), and the UCRT
/// on PE. libSystem holds the whole C library.
fn c_library_parts(target: Target) -> &'static [&'static str] {
    match target.binary_format() {
        BinaryFormat::Elf => &["libm", "libdl", "libpthread", "librt", "libutil"],
        BinaryFormat::Pe => &[UCRT_DYLIB],
        BinaryFormat::MachO | BinaryFormat::Wasm => &[],
    }
}

fn target_machine(target: Target) -> NativeMachine {
    if target.is_x86_64() {
        NativeMachine::X86_64
    } else {
        NativeMachine::Aarch64
    }
}

/// A `-l` naming a part of the target's C library, whose functions the bundled
/// headers route: glibc's libc, libm, libpthread, libdl, librt and libutil;
/// libSystem and its libc, libm, libpthread and libdl; on Windows libm and
/// libpthread, which the on-demand sources stand for.
pub fn c_library_part(name: &str, target: Target) -> bool {
    match target.binary_format() {
        BinaryFormat::Elf => matches!(name, "c" | "m" | "pthread" | "dl" | "rt" | "util"),
        BinaryFormat::MachO => matches!(name, "System" | "c" | "m" | "pthread" | "dl"),
        BinaryFormat::Pe => matches!(name, "m" | "pthread"),
        BinaryFormat::Wasm => matches!(name, "c" | "m"),
    }
}

/// The target's C library, materialized from the bundled headers as
/// names are queried, and on PE the DLL a hosted image links by default.
pub struct TargetCLibrary {
    target: Target,
    dylib: &'static str,
    lib: SharedLibrary,
    /// kernel32.dll, whose functions a PE image loading the user-mode C
    /// runtime takes by default, with the exports admitted so far, and its
    /// description, read on the first name the headers do not bind;
    /// `None` elsewhere.
    default_dll: Option<SharedLibrary>,
    default_dll_exports: Option<SharedLibrary>,
    /// The C library's other parts, each with its `#pragma dylib` name and
    /// the names the bundled headers bind to it ([`c_library_parts`]).
    parts: alloc::vec::Vec<(&'static str, SharedLibrary)>,
    /// Headers already preprocessed for this target.
    scanned: BTreeSet<&'static str>,
    /// The header whose binding admitted each data export.
    data_headers: BTreeMap<String, &'static str>,
    /// Names already queried, so a repeated miss costs one lookup.
    queried: BTreeSet<String>,
    /// [`LIBSYSTEM_EXPORTS`], read on the first name asked of it.
    libsystem: Option<alloc::vec::Vec<&'static str>>,
    /// msvcrt.dll's and ucrtbase.dll's descriptions, read on the first name
    /// asked of them.
    crt: Option<[SharedLibrary; 2]>,
}

/// A library with no export admitted yet.
fn no_exports(soname: &str, target: Target) -> SharedLibrary {
    SharedLibrary::described(soname.to_string(), target_machine(target))
}

impl TargetCLibrary {
    pub fn new(target: Target) -> Self {
        let pe = target.binary_format() == BinaryFormat::Pe;
        Self {
            target,
            dylib: c_library_dylib(target),
            lib: no_exports("", target),
            default_dll: pe.then(|| no_exports(DEFAULT_DLL, target)),
            default_dll_exports: None,
            parts: (c_library_parts(target).iter())
                .map(|&d| {
                    (
                        d,
                        no_exports(if d == UCRT_DYLIB { UCRT_DLL } else { "" }, target),
                    )
                })
                .collect(),
            scanned: BTreeSet::new(),
            data_headers: BTreeMap::new(),
            queried: BTreeSet::new(),
            libsystem: None,
            crt: None,
        }
    }

    /// An image that cannot load kernel32.dll, a native-subsystem or EFI
    /// one, takes none of its functions by default.
    pub fn drop_default_dll(&mut self) {
        self.default_dll = None;
    }

    /// Whether the target's C library, or else the DLL linked by default,
    /// exports `name`, admitting it to that export set when it does.
    pub fn admit(&mut self, name: &str) -> bool {
        let has = |l: &Option<SharedLibrary>| l.as_ref().is_some_and(|d| d.exports.contains(name));
        let in_part = |s: &Self| s.parts.iter().any(|(_, l)| l.exports.contains(name));
        if self.lib.exports.contains(name) || in_part(self) || has(&self.default_dll) {
            return true;
        }
        if !self.queried.insert(name.to_string()) {
            return false;
        }
        // A name can be bound to a different library in each header
        // declaring it, so every candidate is tried until one binds it
        // to the target's C library; then each header binding a function
        // to `name` as its library symbol.
        let candidates = headers::headers_declaring(name).iter();
        for &header in candidates.chain(headers::headers_binding_symbol(name)) {
            if self.scanned.insert(header) {
                self.scan(header);
            }
            if self.lib.exports.contains(name) || in_part(self) {
                return true;
            }
        }
        let Some(dll) = self.default_dll.as_mut() else {
            return false;
        };
        let machine = target_machine(self.target);
        let all = (self.default_dll_exports)
            .get_or_insert_with(|| super::system_dlls::system_dll(DEFAULT_DLL, machine).unwrap());
        if !all.exports.contains(name) {
            return false;
        }
        if all.data_exports.contains(name) {
            dll.data_exports.insert(name.to_string());
        }
        dll.exports.insert(name.to_string());
        true
    }

    /// [`Self::admit`], else whether the platform's C library exports `name`,
    /// admitting it: on Mach-O libSystem's export list, on ELF glibc's in the
    /// symbol-version manifest, on PE msvcrt.dll's and ucrtbase.dll's; a Wasm
    /// module imports none. ld64 takes `-lSystem`, GNU ld the driver's `-lc`,
    /// and link.exe the default libraries after the archives, so a link asks
    /// this of what its inputs and on-demand sources leave.
    pub fn admit_system(&mut self, name: &str) -> bool {
        if self.admit(name) {
            return true;
        }
        match self.target.binary_format() {
            BinaryFormat::MachO => self.admit_libsystem(name),
            BinaryFormat::Elf => self.admit_glibc(name),
            BinaryFormat::Pe => self.admit_crt(name),
            BinaryFormat::Wasm => false,
        }
    }

    /// Admit `name` from msvcrt.dll's export list, else ucrtbase.dll's. The
    /// bundled headers take from ucrtbase.dll only what msvcrt.dll lacks or
    /// implements apart from C99, and link.exe takes a name from the first
    /// import library on its line that defines it.
    fn admit_crt(&mut self, name: &str) -> bool {
        let machine = target_machine(self.target);
        let crt = self.crt.get_or_insert_with(|| {
            [MSVCRT_DLL, UCRT_DLL]
                .map(|d| super::system_dlls::system_dll(d, machine).expect("a bundled C runtime"))
        });
        let Some(k) = crt.iter().position(|l| l.exports.contains(name)) else {
            return false;
        };
        let data = crt[k].data_exports.contains(name);
        let lib = match k {
            0 => &mut self.lib,
            _ => match self.parts.iter_mut().find(|(d, _)| *d == UCRT_DYLIB) {
                Some((_, l)) => l,
                None => return false,
            },
        };
        if lib.soname.is_empty() {
            lib.soname = [MSVCRT_DLL, UCRT_DLL][k].to_string();
        }
        lib.exports.insert(name.to_string());
        if data {
            lib.data_exports.insert(name.to_string());
        }
        true
    }

    /// Admit `name` to the part of glibc the manifest lists it under, as the
    /// object it is where it is one: a copy of it takes the size and
    /// alignment recorded.
    fn admit_glibc(&mut self, name: &str) -> bool {
        let machine = if self.target.is_x86_64() {
            Machine::X86_64
        } else {
            Machine::Aarch64
        };
        let Some((soname, object)) = so_versions::c_library_export(machine, name) else {
            return false;
        };
        // The part whose `#pragma dylib` name the soname begins with, and the
        // dynamic linker, which no header binds, under its soname.
        let dylib = soname.split('.').next().unwrap_or(soname);
        let lib = if dylib == self.dylib {
            &mut self.lib
        } else if let Some(at) = self
            .parts
            .iter()
            .position(|(d, _)| *d == dylib || *d == soname)
        {
            &mut self.parts[at].1
        } else {
            self.parts.push((soname, no_exports(soname, self.target)));
            &mut self.parts.last_mut().unwrap().1
        };
        if lib.soname.is_empty() {
            lib.soname = soname.to_string();
        }
        lib.exports.insert(name.to_string());
        if let Some(shape) = object {
            lib.data_exports.insert(name.to_string());
            lib.object_sizes.insert(name.to_string(), shape);
        }
        true
    }

    /// Whether libSystem's export list has `name`, admitting it.
    fn admit_libsystem(&mut self, name: &str) -> bool {
        let symbol = mach_o_name::spelling(name);
        let list = self.libsystem.get_or_insert_with(|| {
            (LIBSYSTEM_EXPORTS.lines())
                .filter(|l| !l.starts_with('#'))
                .collect()
        });
        if list.binary_search(&symbol.as_ref()).is_err() {
            return false;
        }
        if self.lib.soname.is_empty() {
            self.lib.soname = LIBSYSTEM.to_string();
        }
        self.lib.exports.insert(name.to_string());
        (self.lib.export_symbols).insert(name.to_string(), symbol.into_owned());
        true
    }

    /// The symbol an admitted `name` is exported as where that is another
    /// name, as msvcrt.dll exports `strdup` as `_strdup`.
    pub fn export_symbol(&self, name: &str) -> Option<&str> {
        (self.libraries())
            .find_map(|l| l.export_symbols.get(name))
            .map(String::as_str)
    }

    /// The export set admitted so far, empty when no queried name
    /// belongs to the target's C library.
    pub fn library(&self) -> &SharedLibrary {
        &self.lib
    }

    /// The C library, its other parts, then the DLL linked by default,
    /// each with the names admitted to it.
    pub fn libraries(&self) -> impl Iterator<Item = &SharedLibrary> {
        (core::iter::once(&self.lib).chain(self.parts.iter().map(|(_, l)| l)))
            .chain(&self.default_dll)
    }

    /// A unit defining each of `names` the library exports as data,
    /// with the type its header declares -- the size of a copy of the
    /// library's object, which the header's data binding makes the image
    /// take -- aligned as the type and the manifest's placement require.
    /// `None` when no name is such an object; one no header declares takes
    /// the shape the manifest records. The type is taken while the name
    /// still denotes the declaration, or the macro a header puts in its
    /// place.
    pub fn copy_definitions(&self, names: &BTreeSet<String>) -> Option<String> {
        let names: alloc::vec::Vec<&String> = names
            .iter()
            .filter(|n| self.data_headers.contains_key(*n))
            .collect();
        if names.is_empty() {
            return None;
        }
        let headers: BTreeSet<&str> = names.iter().map(|n| self.data_headers[*n]).collect();
        let mut src = String::from("#define _GNU_SOURCE 1\n");
        for header in headers {
            src += &alloc::format!("#include <{header}>\n");
        }
        let machine = match self.target.is_x86_64() {
            true => Machine::X86_64,
            false => Machine::Aarch64,
        };
        for (k, name) in names.iter().enumerate() {
            let symbol = self.export_symbol(name).unwrap_or(name);
            let placed = so_versions::c_library_export(machine, symbol).and_then(|(_, o)| o);
            let align = placed.map_or(1, |(_, align)| align);
            src += &alloc::format!(
                "typedef __typeof__({name}) __badc_copy_{k};\n#undef {name}\n\
                 _Alignas({align}) _Alignas(__badc_copy_{k}) __badc_copy_{k} {name};\n"
            );
        }
        Some(src)
    }

    /// Preprocess one bundled header for the target and fold its C
    /// library bindings into the export set. A header that does not
    /// stand alone on this target (a Windows header on an ELF target,
    /// say) contributes nothing, the same as one with no bindings.
    fn scan(&mut self, header: &'static str) {
        // `_GNU_SOURCE` widens a glibc header to the library's full
        // surface. Where it picks between two entry points the two
        // share one portable name, which is what this set is keyed by.
        let source = alloc::format!("#define _GNU_SOURCE 1\n#include <{header}>\n");
        let mut pp = Preprocessor::new(self.target.id_str(), self.target, "0");
        if pp.process(&source).is_err() {
            return;
        }
        for spec in &pp.dylibs {
            let part = self.parts.iter_mut().find(|(d, _)| *d == spec.name);
            let lib = match part {
                Some((_, l)) => l,
                None if spec.name == self.dylib => &mut self.lib,
                None => continue,
            };
            if lib.soname.is_empty() {
                lib.soname = spec.path.clone();
            }
            for b in &spec.bindings {
                // Keyed by the portable name: the spelling a reference
                // that never saw the header uses, and the one the
                // shared-object and `.tbd` readers produce. The
                // binding's symbol is what the loader resolves, so it
                // is recorded where the two differ; the first header
                // binding a name states it (`strerror_r` has two).
                lib.exports.insert(b.local_name.clone());
                if b.real_symbol != b.local_name {
                    lib.export_symbols
                        .entry(b.local_name.clone())
                        .or_insert_with(|| b.real_symbol.clone());
                }
                if b.is_data {
                    lib.data_exports.insert(b.local_name.clone());
                    self.data_headers
                        .entry(b.local_name.clone())
                        .or_insert(header);
                } else {
                    // The function's own symbol, which code compiled
                    // against the platform's headers calls: `__error`
                    // behind Darwin's errno.
                    let own = match self.target.binary_format() {
                        BinaryFormat::MachO => mach_o_name::name(&b.real_symbol).into_owned(),
                        _ => b.real_symbol.clone(),
                    };
                    if own != b.real_symbol {
                        (lib.export_symbols.entry(own.clone()))
                            .or_insert_with(|| b.real_symbol.clone());
                    }
                    lib.exports.insert(own);
                }
            }
        }
    }
}

/// Every `(soname, symbol)` the bundled headers bind for `target`, in
/// sorted order. The link's description of the target's libraries: the
/// symbol-version manifest under `libc/versions/` is keyed by it, and
/// `--dump-bindings` prints it.
pub fn library_bindings(target: Target) -> alloc::vec::Vec<(String, String)> {
    let mut out = alloc::vec::Vec::new();
    for (name, _, _) in headers::embedded_headers() {
        let source = alloc::format!("#define _GNU_SOURCE 1\n#include <{name}>\n");
        let mut pp = Preprocessor::new(target.id_str(), target, "0");
        if pp.process(&source).is_err() {
            continue;
        }
        for spec in &pp.dylibs {
            for b in &spec.bindings {
                out.push((spec.path.clone(), b.real_symbol.clone()));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The target's C library as a walk over every bundled header finds it.
fn full_set(target: Target) -> TargetCLibrary {
    let mut lib = TargetCLibrary::new(target);
    for (name, _, _) in headers::embedded_headers() {
        if lib.scanned.insert(name) {
            lib.scan(name);
        }
    }
    lib
}

/// `libc/bindings/<target>.txt`, which `--dump-c-library` prints: every
/// name the target's C library exports as the bundled headers describe it,
/// the set [`TargetCLibrary::admit`] answers from. A `[<dylib> <path>]` line
/// opens each library; a row states a name, the symbol the library exports
/// it under, and `data` for an object. A name two libraries export is
/// listed under the first, which a link admits it from.
pub fn c_library_table(target: Target) -> String {
    let lib = full_set(target);
    let id = target.id_str();
    let mut out = alloc::format!(
        "# The C library the bundled headers describe for {id}.\n\
         # Generated by `badc --dump-c-library --target={id}`.\n"
    );
    let mut listed = BTreeSet::new();
    let parts = lib.parts.iter().map(|(d, l)| (*d, l));
    for (dylib, l) in core::iter::once((lib.dylib, &lib.lib)).chain(parts) {
        let mut names = l
            .exports
            .iter()
            .filter(|n| listed.insert(n.as_str()))
            .peekable();
        if names.peek().is_none() {
            continue;
        }
        out += &alloc::format!("[{dylib} {}]\n", l.soname);
        for name in names {
            let symbol = l.export_symbols.get(name).unwrap_or(name);
            let data = if l.data_exports.contains(name) {
                " data"
            } else {
                ""
            };
            out += &alloc::format!("{name} {symbol}{data}\n");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    /// `libc/bindings/` states, for every target, the C library the bundled
    /// headers describe, which the front ends read in place of the headers.
    #[test]
    fn the_committed_c_library_tables_match_the_headers() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("libc/bindings");
        for target in Target::ALL {
            let id = target.id_str();
            let committed = std::fs::read_to_string(dir.join(alloc::format!("{id}.txt")));
            assert!(
                committed.is_ok_and(|t| t.replace("\r\n", "\n") == c_library_table(target)),
                "libc/bindings/{id}.txt does not state the C library the bundled headers \
                 describe; regenerate it with \
                 `badc --dump-c-library --target={id} > libc/bindings/{id}.txt`"
            );
        }
    }

    /// On-demand admission reaches every name the full walk finds: an
    /// index entry pointing at a header that does not bind the name
    /// would leave that entry point unresolvable at link time.
    #[test]
    fn on_demand_admission_matches_the_full_header_walk() {
        for target in [
            Target::LinuxX64,
            Target::LinuxAarch64,
            Target::MacOSAarch64,
            Target::WindowsX64,
            Target::WindowsAarch64,
        ] {
            let full = full_set(target);
            let mut lazy = TargetCLibrary::new(target);
            let parts = full.parts.iter().flat_map(|(_, l)| &l.exports);
            let missed: Vec<&String> = (full.lib.exports.iter().chain(parts))
                .filter(|n| !lazy.admit(n))
                .collect();
            assert!(
                missed.is_empty(),
                "{}: the header index does not reach {missed:?}",
                target.id_str()
            );
            assert_eq!(
                full.lib.soname,
                lazy.lib.soname,
                "{}: same C library",
                target.id_str()
            );
        }
    }

    /// A name the C library exports under another symbol reports that
    /// symbol once admitted; one it exports as itself reports none.
    #[test]
    fn an_admitted_name_reports_the_symbol_the_library_exports() {
        let mut lib = TargetCLibrary::new(Target::WindowsX64);
        for (name, symbol) in [("isascii", Some("__isascii")), ("strdup", Some("_strdup"))] {
            assert!(lib.admit(name), "{name}");
            assert_eq!(lib.export_symbol(name), symbol, "{name}");
        }
        assert!(lib.admit("strnlen"));
        assert_eq!(lib.export_symbol("strnlen"), None);
        let mut lib = TargetCLibrary::new(Target::MacOSAarch64);
        assert!(lib.admit("strsep"));
        assert_eq!(lib.export_symbol("strsep"), Some("_strsep"));
    }

    /// On Mach-O a name no bundled header binds is admitted from libSystem's
    /// export list under the symbol the library ships; a header's binding
    /// keeps its symbol, and no other target has the list.
    #[test]
    fn a_name_only_libsystem_exports_is_admitted_from_its_export_list() {
        let mut mac = TargetCLibrary::new(Target::MacOSAarch64);
        for (name, symbol) in [
            ("__sincosf_stret", "___sincosf_stret"),
            ("__cxa_atexit", "___cxa_atexit"),
            ("cexp", "_cexp"),
        ] {
            assert!(!mac.admit(name), "{name}");
            assert!(mac.admit_system(name), "{name}");
            assert_eq!(mac.export_symbol(name), Some(symbol), "{name}");
        }
        assert_eq!(mac.library().soname, LIBSYSTEM);
        assert!(mac.admit_system("acosl"));
        assert_eq!(mac.export_symbol("acosl"), Some("_acos"));
        assert!(!mac.admit_system("__sincosf_stret_r"));
        let mut linux = TargetCLibrary::new(Target::LinuxX64);
        assert!(!linux.admit_system("__sincosf_stret"));
        let list: Vec<&str> = (LIBSYSTEM_EXPORTS.lines())
            .filter(|l| !l.starts_with('#'))
            .collect();
        assert!(list.windows(2).all(|w| w[0] < w[1]), "sorted, each once");
    }

    /// On ELF a name no bundled header binds is admitted from glibc's export
    /// list to the library exporting it: libc.so.6 ahead of libm.so.6 for a
    /// name both export, the dynamic linker under its soname, and a data
    /// object with the size and alignment a copy of it takes.
    #[test]
    fn a_name_only_glibc_exports_is_admitted_from_its_export_list() {
        for (target, ld_so, align) in [
            (Target::LinuxX64, "ld-linux-x86-64.so.2", 32),
            (Target::LinuxAarch64, "ld-linux-aarch64.so.1", 8),
        ] {
            let mut lib = TargetCLibrary::new(target);
            let soname = |lib: &TargetCLibrary, name: &str| {
                (lib.libraries().find(|l| l.exports.contains(name))).map(|l| l.soname.clone())
            };
            for (name, want) in [
                ("lseek64", "libc.so.6"),
                ("ptrace", "libc.so.6"),
                ("dl_iterate_phdr", "libc.so.6"),
                ("finite", "libc.so.6"),
                ("exp10", "libm.so.6"),
                ("__libc_stack_end", ld_so),
                ("__libc_single_threaded", "libc.so.6"),
            ] {
                assert!(!lib.admit(name), "{target:?} {name}");
                assert!(lib.admit_system(name), "{target:?} {name}");
                assert_eq!(
                    soname(&lib, name).as_deref(),
                    Some(want),
                    "{target:?} {name}"
                );
            }
            let c = lib.library();
            assert!(!c.data_exports.contains("ptrace"));
            let shape = c.object_sizes.get("__libc_single_threaded");
            assert_eq!(shape, Some(&(1, align)), "{target:?}");
            assert!(!lib.admit_system("__libc_version_placeholder"));
            let copies = ["__libc_single_threaded".to_string()].into_iter().collect();
            assert!(lib.copy_definitions(&copies).is_none());
        }
    }

    /// On PE a name no bundled header binds is admitted from msvcrt.dll's
    /// export list, else ucrtbase.dll's, a data export as data; a name
    /// neither exports is not.
    #[test]
    fn a_name_only_the_crt_dlls_export_is_admitted_from_their_lists() {
        for target in [Target::WindowsX64, Target::WindowsAarch64] {
            let mut lib = TargetCLibrary::new(target);
            let soname = |lib: &TargetCLibrary, name: &str| {
                (lib.libraries().find(|l| l.exports.contains(name))).map(|l| l.soname.clone())
            };
            for (name, dll) in [
                ("_getmaxstdio", MSVCRT_DLL),
                ("_abs64", MSVCRT_DLL),
                ("__mb_cur_max", MSVCRT_DLL),
                ("__fpe_flt_rounds", UCRT_DLL),
                ("_crt_atexit", UCRT_DLL),
            ] {
                assert!(!lib.admit(name), "{target:?} {name}");
                assert!(lib.admit_system(name), "{target:?} {name}");
                assert_eq!(
                    soname(&lib, name).as_deref(),
                    Some(dll),
                    "{target:?} {name}"
                );
            }
            assert!(lib.library().data_exports.contains("__mb_cur_max"));
            assert!(!lib.library().data_exports.contains("_getmaxstdio"));
            assert!(!lib.admit_system("lseek64"));
        }
    }

    /// The export list is what the `.tbd` reader takes from the SDK it was
    /// written from, less the `$ld$` directives. Skipped where the host has
    /// no SDK of that version.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_libsystem_export_list_is_the_sdks() {
        let out = std::process::Command::new("xcrun")
            .arg("--show-sdk-path")
            .output();
        let Some(sdk) = out.ok().filter(|o| o.status.success()) else {
            return;
        };
        let sdk = std::path::PathBuf::from(String::from_utf8_lossy(&sdk.stdout).trim());
        let settings = std::fs::read_to_string(sdk.join("SDKSettings.json")).unwrap_or_default();
        let version = LIBSYSTEM_EXPORTS.lines().next().and_then(|l| {
            let v = l.split("macOS ").nth(1)?;
            v.split(' ').next()
        });
        let key = alloc::format!("\"Version\":\"{}\"", version.unwrap());
        if !settings.contains(&key) {
            return;
        }
        let text = std::fs::read_to_string(sdk.join("usr/lib/libSystem.tbd")).unwrap();
        let lib = super::super::mach_o_shared::parse_tbd(&text, "arm64", "macos").unwrap();
        let mut sdk_list: Vec<&str> = (lib.exports.iter())
            .map(|n| lib.export_symbols.get(n).unwrap_or(n).as_str())
            .filter(|s| !s.starts_with("$ld$"))
            .collect();
        sdk_list.sort();
        let list: Vec<&str> = (LIBSYSTEM_EXPORTS.lines())
            .filter(|l| !l.starts_with('#'))
            .collect();
        assert_eq!(list, sdk_list);
    }

    /// A function's own library symbol is an export as well as the name a
    /// header binds to it: Darwin's errno calls `__error`, glibc's
    /// `__errno_location`, and msvcrt.dll exports `strdup` as `_strdup`.
    #[test]
    fn a_functions_library_symbol_is_admitted_as_an_export() {
        let mut mac = TargetCLibrary::new(Target::MacOSAarch64);
        assert!(mac.admit("__error"));
        assert_eq!(mac.export_symbol("__error"), Some("___error"));
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let mut lib = TargetCLibrary::new(target);
            assert!(lib.admit("__errno_location"), "{}", target.id_str());
            assert_eq!(lib.export_symbol("__errno_location"), None);
        }
        let mut win = TargetCLibrary::new(Target::WindowsX64);
        assert!(win.admit("_strdup"));
        assert_eq!(win.export_symbol("_strdup"), None);
    }

    /// The unit defining the copies compiles on both Linux targets and
    /// defines each object at the size its header declares -- a stream
    /// the header puts behind a macro included -- on the alignment the
    /// manifest records where that exceeds the type's (`optind` on 16
    /// bytes for aarch64), bound to the library's object; a name the
    /// library does not export as data asks for none.
    #[test]
    fn copy_definitions_define_each_object_at_its_declared_size() {
        use crate::c5::codegen::{NativeOptions, OutputKind};
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let mut lib = TargetCLibrary::new(target);
            for name in ["optind", "optarg", "stdout", "printf"] {
                assert!(lib.admit(name), "{}: {name}", target.id_str());
            }
            let names: BTreeSet<String> = ["optind", "optarg", "stdout", "printf"]
                .into_iter()
                .map(String::from)
                .collect();
            let src = lib
                .copy_definitions(&names)
                .expect("data objects among the names");
            assert!(!src.contains("printf"), "a function takes no copy: {src}");
            let program = crate::Compiler::with_options(
                src,
                target,
                crate::c5::compiler::CompileOptions::default().with_no_entry_point(true),
            )
            .compile()
            .expect("compile the copies");
            let opts = NativeOptions {
                output_kind: OutputKind::Relocatable,
                ..Default::default()
            };
            let bytes =
                crate::c5::object::emit_native_with_options(&program, target, opts).expect("emit");
            let obj = super::super::object::parse_native_elf(&bytes).expect("parse");
            let optind = if target.is_x86_64() { 8 } else { 16 };
            for (name, size, align) in [("optind", 4, optind), ("optarg", 8, 8), ("stdout", 8, 8)] {
                let sym = obj.symbols.iter().find(|s| s.name == name).expect(name);
                assert_eq!(
                    (
                        sym.binding,
                        sym.size,
                        sym.value % align,
                        obj.bss_align as u64 >= align
                    ),
                    (1, size, 0, true),
                    "{}: {name}",
                    target.id_str()
                );
                assert!(
                    obj.copy_relocs
                        .contains(&(name.to_string(), name.to_string())),
                    "{}: {name} is bound to the library's object",
                    target.id_str()
                );
            }
        }
        assert!(
            TargetCLibrary::new(Target::LinuxX64)
                .copy_definitions(&["optind".to_string()].into_iter().collect())
                .is_none(),
            "a name not admitted is not the library's"
        );
    }

    /// Each target's C library has its own name and its own surface.
    #[test]
    fn each_target_names_its_own_c_library() {
        let linux = full_set(Target::LinuxX64);
        let macos = full_set(Target::MacOSAarch64);
        assert_eq!(linux.lib.soname, "libc.so.6");
        assert_eq!(macos.lib.soname, "/usr/lib/libSystem.B.dylib");
        // GNU entry points libSystem lacks; the bundled sources supply
        // them where the C library does not.
        for name in ["strchrnul", "memrchr", "explicit_bzero"] {
            assert!(linux.lib.exports.contains(name), "linux exports {name}");
            assert!(!macos.lib.exports.contains(name), "macos lacks {name}");
        }
        // The Linux C library keeps `atexit` in `libc_nonshared.a`, so
        // no shared object exports it.
        assert!(!linux.lib.exports.contains("atexit"));
        assert!(macos.lib.exports.contains("atexit"));
    }

    /// A declaration without a binding is unresolvable at link time, so
    /// the socket family's entry points have to be bound one for one.
    #[test]
    fn the_linux_socket_entry_points_are_bound() {
        let mut linux = TargetCLibrary::new(Target::LinuxX64);
        for name in [
            "socket",
            "bind",
            "connect",
            "accept",
            "accept4",
            "send",
            "recv",
            "sendto",
            "recvfrom",
            "sendmsg",
            "recvmsg",
            "sendmmsg",
            "recvmmsg",
            "socketpair",
            "shutdown",
        ] {
            assert!(linux.admit(name), "linux libc exports {name}");
        }
    }

    /// The Windows C library is msvcrt, which the bundled headers bind
    /// every C library entry point through.
    #[test]
    fn a_pe_target_names_msvcrt() {
        for target in [Target::WindowsX64, Target::WindowsAarch64] {
            let mut win = TargetCLibrary::new(target);
            assert!(
                win.admit("puts"),
                "{}: msvcrt exports puts",
                target.id_str()
            );
            assert_eq!(win.lib.soname, "msvcrt.dll");
            // Declared for Windows by the bundled headers, bound to no
            // Windows library: the bundled sources supply it, so
            // admitting it would import a name msvcrt does not export.
            assert!(!win.admit("memmem"));
        }
    }

    /// A function of glibc's libm or libdl that a program declares itself,
    /// as C99 7.1.4p2 lets it, is admitted to that part under its soname;
    /// on Mach-O libSystem exports the same names.
    #[test]
    fn a_self_declared_function_of_another_part_is_admitted() {
        for target in [Target::LinuxX64, Target::LinuxAarch64] {
            let mut lib = TargetCLibrary::new(target);
            for name in ["cos", "dlopen", "puts"] {
                assert!(lib.admit(name), "{target:?} {name}");
            }
            let part = |soname: &str| lib.libraries().find(|l| l.soname == soname).unwrap();
            assert!(part("libm.so.6").exports.contains("cos"));
            assert!(part("libdl.so.2").exports.contains("dlopen"));
            assert!(part("libc.so.6").exports.contains("puts"));
        }
        let mut mac = TargetCLibrary::new(Target::MacOSAarch64);
        assert!(mac.admit("dlopen") && mac.admit("cos"));
        assert_eq!(mac.libraries().filter(|l| !l.exports.is_empty()).count(), 1);
    }

    /// On PE, a name the bundled headers bind to ucrtbase.dll, such as an
    /// entry point the UCRT's own inline functions call, joins its set; a
    /// name msvcrt.dll exports stays msvcrt's, and no name is bound to both.
    /// The UCRT's stream accessor, stream formatters, `_ftelli64`, `_getws`
    /// on arm64 and the wctype family are no DLL's: the libc sources define
    /// them over msvcrt.dll's streams and locale.
    #[test]
    fn a_pe_target_takes_ucrtbase_bindings() {
        for target in [Target::WindowsX64, Target::WindowsAarch64] {
            let mut win = TargetCLibrary::new(target);
            for name in [
                "__stdio_common_vsnwprintf_s",
                "__stdio_common_vsprintf",
                "puts",
            ] {
                assert!(win.admit(name), "{name}");
            }
            for name in [
                "__acrt_iob_func",
                "__stdio_common_vfprintf",
                "__stdio_common_vfwscanf",
                "_ftelli64",
                "iswblank",
                "wctype",
                "towctrans",
            ] {
                assert!(!win.admit(name), "{name}");
            }
            assert_eq!(win.admit("_getws"), target == Target::WindowsX64);
            let ucrt = &win.parts[0].1;
            assert_eq!(ucrt.soname, "ucrtbase.dll");
            assert!(ucrt.exports.contains("__stdio_common_vsnwprintf_s"));
            assert!(
                ucrt.exports.contains("__stdio_common_vsprintf") && !ucrt.exports.contains("puts")
            );
            let full = full_set(target);
            let ucrt = &full.parts[0].1.exports;
            assert!(full.lib.exports.iter().all(|n| !ucrt.contains(n)));
        }
    }

    /// On PE, a name the C library lacks and kernel32.dll exports joins
    /// kernel32's set, unless the image cannot load it; a C library name
    /// stays msvcrt's, and no other target has the default DLL.
    #[test]
    fn a_pe_target_takes_kernel32_by_default() {
        let names = |lib: &TargetCLibrary| -> alloc::vec::Vec<(String, alloc::vec::Vec<String>)> {
            (lib.libraries())
                .map(|l| (l.soname.clone(), l.exports.iter().cloned().collect()))
                .collect()
        };
        for target in [Target::WindowsX64, Target::WindowsAarch64] {
            let mut win = TargetCLibrary::new(target);
            for name in ["puts", "GetLastError", "lstrlenA", "GetLastError"] {
                assert!(win.admit(name), "{name}");
            }
            assert!(!win.admit("MessageBoxA"));
            let libs = names(&win);
            assert_eq!(libs.len(), 3);
            let (msvcrt, ucrt, kernel32) = (&libs[0], &libs[1], &libs[2]);
            assert!(msvcrt.0 == "msvcrt.dll" && msvcrt.1.contains(&"puts".to_string()));
            assert!(!msvcrt.1.contains(&"GetLastError".to_string()));
            assert!(ucrt.0 == "ucrtbase.dll" && !ucrt.1.contains(&"GetLastError".to_string()));
            assert_eq!(kernel32.0, "kernel32.dll");
            assert_eq!(kernel32.1, ["GetLastError", "lstrlenA"]);
            let mut native = TargetCLibrary::new(target);
            native.drop_default_dll();
            assert!(native.admit("puts") && !native.admit("GetLastError"));
            assert_eq!(names(&native).len(), 2);
        }
        let mut linux = TargetCLibrary::new(Target::LinuxX64);
        assert!(!linux.admit("GetLastError"));
        assert!(
            !names(&linux)
                .iter()
                .any(|(soname, _)| soname.ends_with(".dll"))
        );
    }

    /// A name the library ships under another symbol carries that
    /// symbol, so the import resolves: an msvcrt renaming, and the
    /// Mach-O leading underscore.
    #[test]
    fn a_renamed_entry_point_carries_the_library_symbol() {
        let mut win = TargetCLibrary::new(Target::WindowsX64);
        for (name, symbol) in [("write", "_write"), ("strdup", "_strdup")] {
            assert!(win.admit(name));
            assert_eq!(
                win.lib.export_symbols.get(name).map(String::as_str),
                Some(symbol)
            );
        }
        // A name msvcrt exports verbatim states no other symbol.
        assert!(win.admit("puts"));
        assert!(!win.lib.export_symbols.contains_key("puts"));
        let mut macos = TargetCLibrary::new(Target::MacOSAarch64);
        assert!(macos.admit("puts"));
        assert_eq!(
            macos.lib.export_symbols.get("puts").map(String::as_str),
            Some("_puts")
        );
    }
}
