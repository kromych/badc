use std::ffi::{OsStr, OsString};
use std::io::{IsTerminal, Read};
use std::path::Path;

use badc::Target;
#[cfg(feature = "rust")]
use badc::rust::links::{LinkKind, NativeLink};

use super::args::{Cli, LinkMarker};
use super::options::Mode;
use super::paths::sysroot_library_paths;
use super::script_link::LinkInputCli;

use super::diag::eprint_diagnostic;

/// The C library a hosted executable of `cli`'s target links implicitly, as a
/// compiler driver's `-lc` does; none for wasm or a freestanding link.
pub(crate) fn executable_c_library(cli: &Cli) -> Option<badc::TargetCLibrary> {
    (!cli.target.is_wasm() && !cli.target.is_freestanding() && !cli.freestanding)
        .then(|| badc::TargetCLibrary::new(cli.target))
}

/// The relocation machine `target`'s objects use, for selecting a
/// universal (fat) Mach-O container's slice.
pub(crate) fn target_machine(target: Target) -> badc::NativeMachine {
    match target {
        badc::Target::ElfX64(_) | badc::Target::PeX64(_) => badc::NativeMachine::X86_64,
        _ => badc::NativeMachine::Aarch64,
    }
}

pub(crate) fn machine_label(machine: badc::NativeMachine) -> &'static str {
    match machine {
        badc::NativeMachine::X86_64 => "x86_64",
        badc::NativeMachine::Aarch64 => "arm64",
    }
}

/// The platform half of a `.tbd` `<arch>-<platform>` target.
pub(crate) fn target_platform(target: Target) -> &'static str {
    match target {
        badc::Target::MacOSAarch64 => "macos",
        badc::Target::LinuxAarch64 | badc::Target::LinuxX64 => "linux",
        badc::Target::CorgosAarch64 | badc::Target::CorgosX64 => "corgos",
        badc::Target::WindowsAarch64 | badc::Target::WindowsX64 => "windows",
        badc::Target::UefiAarch64 | badc::Target::UefiX64 => "uefi",
        badc::Target::Wasm32 => "wasm32",
        badc::Target::Wasm64 => "wasm64",
        badc::Target::Wasm32Wasi | badc::Target::Wasm64Wasi => "wasi",
    }
}

/// Substitute a universal (fat) Mach-O container by its slice for
/// `target`; anything else passes through unchanged. The caller's
/// format checks then see the slice, so a wrapped archive, object or
/// dylib is handled as if it had been thin.
pub(crate) fn fat_slice_for_target(bytes: Vec<u8>, target: Target) -> Vec<u8> {
    match badc::mach_o_fat_slice(&bytes, target_machine(target)) {
        Some(s) => s.to_vec(),
        None => bytes,
    }
}

/// Why the linker cannot read `bytes` as an input object, phrased in
/// the detected format's own terms. badc's relocatable format is ELF
/// on every target -- the target's container appears only in the final
/// image -- so a foreign object is named by what it is.
pub(crate) fn unreadable_object_reason(bytes: &[u8], target: Target) -> String {
    let reads = "badc links ELF relocatable objects on every target, \
                 arm64 Mach-O relocatable objects, and x86-64 and arm64 COFF objects \
                 into a PE image";
    // The call sites substitute a fat container by its slice first, so
    // a fat container reaching this point has no slice for the target.
    if badc::is_mach_o_fat(bytes) {
        return format!(
            "is a universal (fat) Mach-O with no {} slice; {reads}",
            machine_label(target_machine(target)),
        );
    }
    match badc::detect_binary_format(bytes) {
        Some(badc::BinaryFormat::Elf) => format!("is an ELF file but not ET_REL; {reads}"),
        Some(badc::BinaryFormat::MachO) => format!("is a Mach-O file but not MH_OBJECT; {reads}"),
        Some(f) => {
            let image = target.binary_format();
            let mut s = format!("is a {} object; {reads}", f.name());
            if image != badc::BinaryFormat::Elf {
                s.push_str(&format!(
                    " -- --target={} writes a {} image from ELF inputs",
                    target.id_str(),
                    image.name()
                ));
            }
            s
        }
        None => format!("is not an object file in any format badc recognizes; {reads}"),
    }
}

/// Why an object cannot join a link for `target`: COFF outside PE, or another machine.
pub(crate) fn foreign_object_reason(
    bytes: &[u8],
    obj: &badc::NativeObject,
    target: Target,
) -> Option<String> {
    if badc::is_coff_object(bytes) && target.binary_format() != badc::BinaryFormat::Pe {
        return Some(format!(
            "is a COFF object, which links into a PE image only; --target={} writes a {} image",
            target.id_str(),
            target.binary_format().name()
        ));
    }
    (obj.machine != target_machine(target)).then(|| {
        format!(
            "is an {} object; the link targets {}",
            machine_label(obj.machine),
            machine_label(target_machine(target))
        )
    })
}

/// The file names `-l<name>` looks for on `target`, in `ld`'s order:
/// the unversioned shared library first, then the static archive. The
/// shared spelling follows the target's container format -- `.so` for
/// ELF, `.dylib` for Mach-O, `.dll` for PE.
pub(crate) fn library_spellings(name: &str, target: Target) -> [String; 2] {
    let ext = target.binary_format().shared_lib_ext();
    [format!("lib{name}.{ext}"), format!("lib{name}.a")]
}

/// What `-l<name>` looks for in each directory on PE, in GNU ld's order for
/// Windows (the Cygwin `cyg` spelling aside).
fn pe_library_spellings(name: &str) -> [String; 7] {
    [
        format!("lib{name}.dll.a"),
        format!("{name}.dll.a"),
        format!("lib{name}.a"),
        format!("{name}.lib"),
        format!("lib{name}.lib"),
        format!("lib{name}.dll"),
        format!("{name}.dll"),
    ]
}

/// The file of a library for a PE link: in the first directory that has one of `names`, the
/// first of them. File names on Windows do not distinguish case, so where the host's do, a
/// name in another case will do.
pub(crate) fn find_pe_file(dirs: &[String], names: &[String]) -> Option<String> {
    let found = dirs.iter().map(Path::new).find_map(|dir| {
        let file = |name: &OsStr| Some(dir.join(name)).filter(|p| p.is_file());
        let exact = names.iter().find_map(|name| file(name.as_ref()));
        if exact.is_some() || cfg!(windows) {
            return exact;
        }
        let empty = dir.as_os_str().is_empty();
        let entries = std::fs::read_dir(if empty { Path::new(".") } else { dir }).ok()?;
        let entries: Vec<OsString> = entries.flatten().map(|e| e.file_name()).collect();
        let in_any_case = |name| entries.iter().find(|e| e.eq_ignore_ascii_case(name));
        names
            .iter()
            .filter_map(in_any_case)
            .find_map(|name| file(name))
    });
    found.map(|p| p.to_string_lossy().into_owned())
}

/// The directories `-framework` searches: the `-F` ones, then the SDK's
/// `System/Library/Frameworks` and `Library/Frameworks` under a declared
/// sysroot, as ld64 searches them under `-syslibroot`.
pub(crate) fn framework_dirs(flags: &[String], sysroot: Option<&std::path::Path>) -> Vec<String> {
    let mut dirs = flags.to_vec();
    if let Some(root) = sysroot {
        let std_dirs = [
            "System/Library/Frameworks".to_string(),
            "Library/Frameworks".to_string(),
        ];
        dirs.extend(super::paths::existing_dirs(root, &std_dirs));
    }
    dirs
}

/// Locate `-framework <name>`: `<name>.framework` in the first directory
/// holding one, its `.tbd` text stub preferred over its library as ld64
/// prefers it.
pub(crate) fn find_framework(name: &str, dirs: &[String]) -> Option<String> {
    dirs.iter().find_map(|dir| {
        let fw = std::path::Path::new(dir).join(format!("{name}.framework"));
        [fw.join(format!("{name}.tbd")), fw.join(name)]
            .into_iter()
            .find(|p| p.is_file())
            .map(|p| p.to_string_lossy().into_owned())
    })
}

/// Locate a `-l<name>` library on the search path. Prefers the
/// unversioned shared library, then a versioned one (shortest match --
/// the bare SONAME version), then the static archive. ELF spells the
/// version after the extension (`libfoo.so.3`), Mach-O and PE before
/// it (`libfoo.3.dylib`). On Mach-O a `.tbd` text stub stands in for
/// the dylib and is preferred over one, as ld64 prefers it: the SDK
/// ships only the stub, and where both exist they describe the same
/// library. PE takes [`pe_library_spellings`].
pub(crate) fn find_library(name: &str, search_paths: &[String], target: Target) -> Option<String> {
    let fmt = target.binary_format();
    // `-l:<file>` names the file itself.
    if let Some(file) = name.strip_prefix(':') {
        if fmt == badc::BinaryFormat::Pe {
            return find_pe_file(search_paths, &[file.to_string()]);
        }
        return (search_paths.iter())
            .map(|d| std::path::Path::new(d).join(file))
            .find(|p| p.is_file())
            .map(|p| p.to_string_lossy().into_owned());
    }
    if fmt == badc::BinaryFormat::Wasm {
        let archive = format!("lib{name}.a");
        return (search_paths.iter())
            .map(|d| std::path::Path::new(d).join(&archive))
            .find(|p| p.is_file())
            .map(|p| p.to_string_lossy().into_owned());
    }
    if fmt == badc::BinaryFormat::Pe {
        return find_pe_file(search_paths, &pe_library_spellings(name));
    }
    let [shared, archive] = library_spellings(name, target);
    for dir in search_paths {
        if fmt == badc::BinaryFormat::MachO {
            let tbd = std::path::Path::new(dir).join(format!("lib{name}.tbd"));
            if tbd.exists() {
                return Some(tbd.to_string_lossy().into_owned());
            }
        }
        let so = std::path::Path::new(dir).join(&shared);
        if so.exists() {
            return Some(so.to_string_lossy().into_owned());
        }
        if let Ok(rd) = std::fs::read_dir(dir) {
            let (prefix, suffix) = if fmt.version_before_ext() {
                (format!("lib{name}."), format!(".{}", fmt.shared_lib_ext()))
            } else {
                (format!("{shared}."), String::new())
            };
            let mut best: Option<String> = None;
            for ent in rd.flatten() {
                let fname = ent.file_name().to_string_lossy().into_owned();
                // A versioned name carries at least one character
                // between the prefix and the suffix; `starts_with`
                // alone would also match the unversioned spelling.
                if fname.len() <= prefix.len() + suffix.len()
                    || !fname.starts_with(&prefix)
                    || !fname.ends_with(&suffix)
                {
                    continue;
                }
                if best.as_ref().is_none_or(|b| fname.len() < b.len()) {
                    best = Some(fname);
                }
            }
            if let Some(b) = best {
                return Some(
                    std::path::Path::new(dir)
                        .join(b)
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
        let a = std::path::Path::new(dir).join(&archive);
        if a.exists() {
            return Some(a.to_string_lossy().into_owned());
        }
    }
    None
}

/// The macOS SDK: the sysroot, the one that `SDKROOT` names, or an installed one.
#[cfg(feature = "rust")]
fn macos_sdk_root(sysroot: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    const INSTALLED: [&str; 2] = [
        "/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk",
        "/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk",
    ];
    let named = std::env::var_os("SDKROOT").filter(|sdk| !sdk.is_empty());
    let candidates = sysroot.map(PathBuf::from).into_iter();
    let candidates = candidates.chain(named.map(PathBuf::from));
    let mut candidates = candidates.chain(INSTALLED.map(PathBuf::from));
    candidates.find(|sdk| sdk.join("usr/lib").is_dir())
}

/// Resolve a Windows system DLL by reading `%SystemRoot%\System32\<stem>.dll`
/// on Windows hosts (picking up real PE exports such as `WinHvPlatform.dll`,
/// `virtdisk.dll`, `bcryptprimitives.dll`, and newer `ntdll.dll`/`kernelbase.dll`
/// APIs) and falling back to badc's bundled `.def` descriptions.
pub(crate) fn find_windows_system_dll(name: &str, target: Target) -> Option<badc::SharedLibrary> {
    if target.binary_format() != badc::BinaryFormat::Pe {
        return None;
    }
    let lower = name.to_ascii_lowercase();
    let stem = lower
        .strip_suffix(".lib")
        .or_else(|| lower.strip_suffix(".dll"))
        .unwrap_or(&lower);
    let machine = target_machine(target);
    if stem == "synchronization" || stem == "api-ms-win-core-synch-l1-2-0" {
        let mut lib = badc::SharedLibrary::described(
            String::from("api-ms-win-core-synch-l1-2-0.dll"),
            machine,
        );
        for sym in [
            "DeleteSynchronizationBarrier",
            "EnterSynchronizationBarrier",
            "InitializeSynchronizationBarrier",
            "WaitOnAddress",
            "WakeByAddressAll",
            "WakeByAddressSingle",
        ] {
            lib.exports.insert(String::from(sym));
        }
        return Some(lib);
    }
    let mut from_disk: Option<badc::SharedLibrary> = None;
    let sys_root = std::env::var_os("SystemRoot")
        .or_else(|| std::env::var_os("WINDIR"))
        .or_else(|| cfg!(windows).then(|| std::ffi::OsString::from(r"C:\Windows")));
    if let Some(root) = sys_root {
        let dll_path = std::path::PathBuf::from(root)
            .join("System32")
            .join(format!("{stem}.dll"));
        if dll_path.is_file()
            && let Ok(bytes) = std::fs::read(&dll_path)
            && let Ok(Some(mut lib)) =
                read_shared_library(&dll_path.to_string_lossy(), &bytes, target)
        {
            lib.soname = format!("{stem}.dll");
            from_disk = Some(lib);
        }
    }
    let bundled = badc::system_dll(stem, machine);
    match (from_disk, bundled) {
        (Some(mut disk), Some(b)) => {
            disk.exports.extend(b.exports);
            disk.data_exports.extend(b.data_exports);
            Some(disk)
        }
        (Some(disk), None) => Some(disk),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

/// What to say of a library that no search path has.
fn library_not_found(name: &str, search_paths: &[String], target: Target) -> String {
    let spellings: Vec<String> = if let Some(file) = name.strip_prefix(':') {
        vec![file.to_string()]
    } else if target.binary_format() == badc::BinaryFormat::Wasm {
        vec![format!("lib{name}.a")]
    } else if target.binary_format() == badc::BinaryFormat::Pe {
        pe_library_spellings(name).into()
    } else {
        library_spellings(name, target).into()
    };
    let names: Vec<String> = spellings.iter().map(|s| format!("`{s}`")).collect();
    let listed = match names.as_slice() {
        [one] => one.clone(),
        [a, b] => format!("{a} or {b}"),
        [rest @ .., last] => format!("{}, or {last}", rest.join(", ")),
        [] => unreachable!("a library has a spelling"),
    };
    format!(
        "cannot find {listed} on any search path ({} probed; -L<dir> names a directory, \
         --sysroot=<dir> the root of the target's standard ones)",
        search_paths.len()
    )
}

/// The file of a library that is no framework.
#[cfg(feature = "rust")]
pub(crate) fn find_native_link(
    link: &NativeLink,
    search_paths: &[String],
    target: Target,
) -> Option<String> {
    let name = &link.name;
    let search_paths = &[&link.folders, search_paths].concat();
    match link.kind {
        _ if link.is_verbatim => find_library(&format!(":{name}"), search_paths, target),
        LinkKind::Static { .. } => find_archive(name, search_paths, target),
        _ => find_library(name, search_paths, target),
    }
}

/// The archive of the static library `name`, or what else has the name.
#[cfg(feature = "rust")]
fn find_archive(name: &str, search_paths: &[String], target: Target) -> Option<String> {
    let [_, archive] = library_spellings(name, target);
    let is_pe = target.binary_format() == badc::BinaryFormat::Pe;
    let files = [Some(archive), is_pe.then(|| format!("{name}.lib"))];
    let mut files = files.iter().flatten();
    files
        .find_map(|file| find_library(&format!(":{file}"), search_paths, target))
        .or_else(|| find_library(name, search_paths, target))
}

/// Adds a shared library, or what it exports to one of the same name.
#[cfg(feature = "rust")]
fn merge_shared(inputs: &mut Inputs, lib: badc::SharedLibrary) {
    let is_same = |l: &&mut badc::SharedLibrary| l.soname.eq_ignore_ascii_case(&lib.soname);
    if let Some(existing) = inputs.shared_libs.iter_mut().find(is_same) {
        existing.exports.extend(lib.exports);
        existing.data_exports.extend(lib.data_exports);
        existing.export_ordinals.extend(lib.export_ordinals);
        return;
    }
    inputs.shared_lib_paths.push(lib.soname.clone());
    inputs.shared_libs.push(lib);
    let index = inputs.shared_libs.len() - 1;
    inputs.ordered.push(LinkInput::Shared(index));
}

/// Adds the libraries that the attributes `link` name, and the DLLs that only the program describes,
/// to `inputs`.
#[cfg(feature = "rust")]
pub(crate) fn ingest_rust_native_links(
    inputs: &mut Inputs,
    cli: &Cli,
    native_links: &[std::sync::Arc<NativeLink>],
    raw_dylibs: Vec<badc::SharedLibrary>,
) {
    let mut lib_paths: Vec<String> = cli.link.library_paths.clone();
    if let Some(root) = &cli.sysroot {
        lib_paths.extend(sysroot_library_paths(cli.target, root));
    }
    let is_macho = cli.target.binary_format() == badc::BinaryFormat::MachO;
    let sdk = macos_sdk_root(cli.sysroot.as_deref()).filter(|_| is_macho);
    let framework_dirs = framework_dirs(&cli.link.framework_paths, sdk.as_deref());
    if let Some(sdk) = &sdk {
        lib_paths.push(sdk.join("usr/lib").to_string_lossy().into_owned());
        if !cli.freestanding {
            let sys_tbd = sdk.join("usr/lib/libSystem.tbd");
            if let Ok(bytes) = std::fs::read(&sys_tbd)
                && let Ok(Some(lib)) =
                    read_shared_library(&sys_tbd.to_string_lossy(), &bytes, cli.target)
            {
                merge_shared(inputs, lib);
            }
        }
    }
    lib_paths.extend(super::paths::pe_lib_env_paths(cli.target));
    let is_pe = cli.target.binary_format() == badc::BinaryFormat::Pe;
    for library in raw_dylibs {
        merge_shared(inputs, library);
    }
    let fail = |message: String| -> ! {
        eprint_diagnostic(format!("badc: error: {message}"));
        std::process::exit(1);
    };
    let add = |inputs: &mut Inputs, link: &NativeLink| {
        let name = &link.name;
        let is_whole = matches!(link.kind, LinkKind::Static { is_whole: true });
        let found = match link.kind {
            LinkKind::Framework => match find_framework(name, &framework_dirs) {
                None => fail(format!("cannot find framework `{name}`")),
                found => found,
            },
            LinkKind::RawDylib => return,
            _ if !cli.freestanding && badc::c_library_part(name, cli.target) => return,
            _ => find_native_link(link, &lib_paths, cli.target),
        };
        let Some(path) = found else {
            if is_pe && let Some(lib) = find_windows_system_dll(name, cli.target) {
                return merge_shared(inputs, lib);
            }
            let name = match link.is_verbatim {
                true => format!(":{name}"),
                false => name.clone(),
            };
            let searched = [&link.folders[..], &lib_paths].concat();
            eprintln!("badc: {}", library_not_found(&name, &searched, cli.target));
            std::process::exit(1);
        };
        if inputs.shared_lib_paths.contains(&path) {
            return;
        }
        if let Err(e) = ingest_linker_input(inputs, &path, &lib_paths, cli.target, is_whole, 0) {
            fail(e);
        }
    };
    // The static libraries of a crate are parts of it (Reference, the modifier `bundle`), so
    // each finds what it needs in any other one.
    let is_static =
        |link: &&std::sync::Arc<NativeLink>| matches!(link.kind, LinkKind::Static { .. });
    let (archives, others): (Vec<_>, Vec<_>) = native_links.iter().partition(is_static);
    inputs.ordered.push(LinkInput::Group(true));
    archives.into_iter().for_each(|link| add(inputs, link));
    inputs.ordered.push(LinkInput::Group(false));
    others.into_iter().for_each(|link| add(inputs, link));
}

/// Extract the file entries of a GNU ld script's GROUP / INPUT /
/// AS_NEEDED directives. After stripping `/* ... */` comments, an
/// entry is any `/absolute` path or `-l<name>` token; the directive
/// keywords and the `OUTPUT_FORMAT` argument carry neither form.
pub(crate) fn parse_ld_script_inputs(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let mut cleaned = String::new();
    let mut rest: &str = text.as_ref();
    while let Some(start) = rest.find("/*") {
        cleaned.push_str(&rest[..start]);
        match rest[start + 2..].find("*/") {
            Some(end) => rest = &rest[start + 2 + end + 2..],
            None => {
                rest = "";
                break;
            }
        }
    }
    cleaned.push_str(rest);
    cleaned
        .split(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == ',')
        .filter(|t| t.starts_with('/') || t.starts_with("-l"))
        .map(|t| t.to_string())
        .collect()
}

/// The shared library at `path` -- an ELF shared object, a Mach-O dylib or
/// `.tbd` text stub, or a PE DLL -- for a link to `target`; `None` when the
/// bytes are none of those.
pub(crate) fn read_shared_library(
    path: &str,
    bytes: &[u8],
    target: Target,
) -> Result<Option<badc::SharedLibrary>, String> {
    // Substitute an empty canonical name by the file's base name, the
    // way `ld` falls back for a `.so` with no `DT_SONAME`.
    let named = |mut lib: badc::SharedLibrary| -> badc::SharedLibrary {
        if lib.soname.is_empty() {
            lib.soname = std::path::Path::new(path)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.to_string());
        }
        lib
    };
    // A shared library resolves a reference into a load-time import of
    // the library the image names as a dependency, which the loader can
    // only satisfy when the library is the target's own container and
    // architecture. Admitting a foreign one would bind the reference to
    // a library the image never loads.
    let compatible = |lib: badc::SharedLibrary, fmt: badc::BinaryFormat| -> Result<_, String> {
        if fmt != target.binary_format() {
            return Err(format!(
                "`{path}` is a shared library in the {} container; a {} link cannot import from it",
                fmt.name(),
                target.binary_format().name(),
            ));
        }
        if lib.machine != target_machine(target) {
            return Err(format!(
                "`{path}` is a shared library for {}; the link targets {}",
                machine_label(lib.machine),
                machine_label(target_machine(target)),
            ));
        }
        Ok(named(lib))
    };
    let lib = if bytes.starts_with(b"\x7fELF") {
        let lib = badc::parse_shared_library(bytes)
            .map_err(|e| format!("reading `{path}` as a shared library: {e}"))?;
        compatible(lib, badc::BinaryFormat::Elf)?
    } else if badc::is_mach_o_dylib(bytes) {
        let lib = badc::parse_mach_o_dylib(bytes)
            .map_err(|e| format!("reading `{path}` as a dylib: {e}"))?;
        compatible(lib, badc::BinaryFormat::MachO)?
    } else if badc::is_pe_dll(bytes) {
        let lib =
            badc::parse_pe_dll(bytes).map_err(|e| format!("reading `{path}` as a DLL: {e}"))?;
        compatible(lib, badc::BinaryFormat::Pe)?
    } else if badc::is_tbd(bytes) {
        let text =
            core::str::from_utf8(bytes).map_err(|_| format!("`{path}` is not UTF-8 text"))?;
        let sdk_root = path
            .find("/System/Library/")
            .or_else(|| path.find("/usr/lib/"))
            .map(|idx| &path[..idx]);
        let lib = badc::parse_tbd_with_reexports(
            text,
            machine_label(target_machine(target)),
            target_platform(target),
            |install_name| {
                let root = sdk_root?;
                let rel = install_name.strip_prefix('/')?;
                let stem = rel.strip_suffix(".dylib").unwrap_or(rel);
                let cand = std::path::Path::new(root).join(format!("{stem}.tbd"));
                std::fs::read_to_string(cand).ok()
            },
        )
        .map_err(|e| format!("reading `{path}` as a text stub: {e}"))?;
        compatible(lib, badc::BinaryFormat::MachO)?
    } else {
        return Ok(None);
    };
    Ok(Some(lib))
}

/// Whether the file at `path` has compiled resources.
fn holds_resources(path: &str) -> bool {
    use std::io::Read;
    let mut head = [0u8; 32];
    let file = std::fs::File::open(path);
    file.is_ok_and(|mut file| file.read_exact(&mut head).is_ok()) && badc::is_resource_file(&head)
}

/// Ingest one resolved `-l` / positional linker input, following GNU
/// ld scripts. A static archive (`!<arch>` / `!<thin>`) is recorded
/// positionally; an ELF shared object, a Mach-O dylib, a `.tbd` text stub
/// and a PE DLL are parsed for their canonical name + exports; compiled
/// resources join the objects; a binary in another container is rejected by name, since the fallthrough
/// would read it as a linker script and resolve to no inputs at all;
/// anything else is treated as a linker script whose GROUP / INPUT /
/// AS_NEEDED file list is resolved recursively, as one group. Each
/// input takes its place in the link's order.
fn ingest_linker_input(
    inputs: &mut Inputs,
    path: &str,
    search_paths: &[String],
    target: Target,
    whole: bool,
    depth: usize,
) -> Result<(), String> {
    if depth > 16 {
        return Err(format!("linker-script nesting too deep at `{path}`"));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read `{path}`: {e}"))?;
    // A universal (fat) container is classified by its slice for the
    // target. Only the path is recorded for an archive, so the archive
    // reader re-selects the slice when it reads the path.
    let bytes: &[u8] = match badc::mach_o_fat_slice(&bytes, target_machine(target)) {
        Some(s) => s,
        None => &bytes,
    };
    let mut lib = if bytes.starts_with(b"!<arch>\n") || bytes.starts_with(b"!<thin>\n") {
        inputs.archives.push(path.to_string());
        inputs.ordered.push(LinkInput::Archive {
            path: path.to_string(),
            whole,
        });
        return Ok(());
    } else if badc::is_resource_file(bytes) {
        inputs.ordered.push(LinkInput::Object(path.to_string()));
        return Ok(());
    } else if let Some(lib) = read_shared_library(path, bytes, target)? {
        lib
    } else if let Some(f) = badc::detect_binary_format(bytes) {
        return Err(format!(
            "`{path}` is a {} binary badc cannot link against; the shared-library inputs \
             badc reads are ELF shared objects, Mach-O dylibs, .tbd text stubs and PE DLLs, \
             plus static archives",
            f.name()
        ));
    } else {
        inputs.ordered.push(LinkInput::Group(true));
        for entry in parse_ld_script_inputs(bytes) {
            let resolved = match entry.strip_prefix("-l") {
                Some(n) => find_library(n, search_paths, target)
                    .ok_or_else(|| format!("linker script `{path}`: cannot find `-l{n}`"))?,
                None => entry,
            };
            ingest_linker_input(inputs, &resolved, search_paths, target, whole, depth + 1)?;
        }
        inputs.ordered.push(LinkInput::Group(false));
        return Ok(());
    };
    lib.load = badc::DylibLoad::Always;
    inputs.shared_libs.push(lib);
    inputs.shared_lib_paths.push(path.to_string());
    inputs
        .ordered
        .push(LinkInput::Shared(inputs.shared_libs.len() - 1));
    Ok(())
}

/// The names a relocatable object's entries in an archive's symbol
/// index list, each resolving to the member that holds it. An ELF
/// object of either class lists what GNU ar lists, a Mach-O object what
/// `ranlib` lists; another format its `STB_GLOBAL` definitions in a
/// section. `Err` is the parse diagnostic.
pub(crate) fn native_defined_globals(
    bytes: &[u8],
    path: &str,
    target: Target,
) -> Result<Vec<String>, String> {
    if badc::is_elf_object(bytes) {
        return badc::elf_archive_symbols(bytes).map_err(|e| format!("badc: {path}: {e}"));
    }
    if badc::is_mach_o_object(bytes) {
        return badc::mach_o_archive_symbols(bytes).map_err(|e| format!("badc: {path}: {e}"));
    }
    if badc::is_wasm_object(bytes) {
        return badc::wasm_archive_symbols(bytes).map_err(|e| format!("badc: {path}: {e}"));
    }
    let obj = badc::parse_native_object_for(bytes, target_machine(target))
        .map_err(|e| format!("badc: {path}: {e}"))?;
    Ok(obj
        .symbols
        .into_iter()
        .filter(|s| {
            s.binding == 1
                && !matches!(
                    s.section,
                    badc::NativeSymSection::Undef | badc::NativeSymSection::Abs
                )
        })
        .map(|s| s.name)
        .collect())
}

/// A link input in command-line order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum LinkInput {
    /// `sources[i]`, which the link compiles.
    Source(usize),
    Object(String),
    /// A static archive, every member included under `--whole-archive`.
    Archive {
        path: String,
        whole: bool,
    },
    /// `shared_libs[i]`.
    Shared(usize),
    /// A group opens (true) or closes: its archives rescan together.
    Group(bool),
}

/// A link input as the command line names it, before `-l` is resolved.
enum Named {
    Input(LinkInput),
    Lib {
        name: String,
        whole: bool,
        is_weak: bool,
    },
    /// A shared library given by its path, read as `-l` reads one.
    SharedPath {
        path: String,
        is_weak: bool,
    },
    /// `-framework <name>`.
    Framework {
        name: String,
        is_weak: bool,
    },
}

/// The positional inputs classified by extension, the libraries `-l`
/// resolved, and the C library a hosted link imports from.
pub(crate) struct Inputs {
    pub(crate) sources: Vec<String>,
    pub(crate) objects: Vec<String>,
    /// Every static archive the link reads, `-l` ones included.
    pub(crate) archives: Vec<String>,
    /// Objects and archives in command-line order for the script link.
    pub(crate) link_inputs: Vec<LinkInputCli>,
    /// Every link input in command-line order once `-l` is resolved.
    pub(crate) ordered: Vec<LinkInput>,
    named: Vec<Named>,
    /// Index into `Cli::positional` where the program's own argv starts;
    /// only `--jit` / `--interp` have one.
    pub(crate) prog_args_start: usize,
    pub(crate) shared_libs: Vec<badc::SharedLibrary>,
    /// The path each of `shared_libs` was found at.
    pub(crate) shared_lib_paths: Vec<String>,
    pub(crate) target_libc: Option<badc::TargetCLibrary>,
}

fn source_extensions(_cli: &Cli) -> String {
    let groups: &[&[&str]] = &[
        &["c", "i", "s", "S", "sx"],
        #[cfg(feature = "modula2")]
        &["mod", "m2", "mi", "md", "def"],
        #[cfg(feature = "hare")]
        &["ha"],
        #[cfg(feature = "c3")]
        &["c3", "c3i"],
        #[cfg(feature = "zig")]
        &["zig"],
    ];
    let extensions = groups.iter().flat_map(|group| group.iter().copied());
    #[cfg(feature = "zig")]
    let extensions = extensions.chain(_cli.front.zig_translate_c.then_some("h"));
    #[cfg(feature = "fortran")]
    let extensions = extensions.chain(badc::fortran::SourceForm::extensions());
    extensions
        .map(|ext| format!("`.{ext}`"))
        .collect::<Vec<_>>()
        .join(" / ")
}

/// Recognize optional languages independently of the filename the driver
/// was installed under. An explicit -x takes precedence over a suffix.
fn missing_driver(path: &str, ext: &str) -> Option<(&'static str, &'static str)> {
    match ext {
        "ha" if !cfg!(feature = "hare") => Some(("Hare", "badh")),
        "c3" | "c3i" if !cfg!(feature = "c3") => Some(("C3", "badc3")),
        "zig" if !cfg!(feature = "zig") => Some(("Zig", "badz")),
        "rs" if !cfg!(feature = "rust") => Some(("Rust", "badr")),
        "f" | "F" | "for" | "FOR" | "f77" | "F77" | "ftn" | "FTN" | "f90" | "F90" | "f95"
        | "F95" | "f03" | "F03" | "f08" | "F08"
            if !cfg!(feature = "fortran") =>
        {
            Some(("Fortran", "badf"))
        }
        _ if !cfg!(feature = "modula2") && super::m2_paths::is_modula2_path(path) => {
            Some(("Modula-2", "badm2"))
        }
        _ => None,
    }
}

enum InputKind {
    Source,
    Object,
    Archive,
    /// A shared library, a linker script or another image, as `-l` reads one.
    Shared,
}

/// A link input's kind by its content: a relocatable object, an archive, or a
/// binary or `.tbd` stub [`ingest_linker_input`] reads; `Err` says why not.
fn linker_input_kind(path: &str, target: Target) -> Result<InputKind, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read it: {e}"))?;
    let bytes = badc::mach_o_fat_slice(&bytes, target_machine(target)).unwrap_or(&bytes);
    if badc::is_native_object(bytes) {
        Ok(InputKind::Object)
    } else if bytes.starts_with(b"!<arch>\n") || bytes.starts_with(b"!<thin>\n") {
        Ok(InputKind::Archive)
    } else if badc::detect_binary_format(bytes).is_some() || badc::is_tbd(bytes) {
        Ok(InputKind::Shared)
    } else {
        Err("its content is none of them".to_string())
    }
}

impl Inputs {
    #[cfg(any(feature = "c3", feature = "zig", feature = "fortran"))]
    pub(super) fn take_sources(&mut self, take: impl Fn(&str) -> bool) -> Vec<String> {
        let mut selected = Vec::new();
        let mut remap = Vec::with_capacity(self.sources.len());
        for src in std::mem::take(&mut self.sources) {
            if take(&src) {
                remap.push(None);
                selected.push(src);
            } else {
                remap.push(Some(self.sources.len()));
                self.sources.push(src);
            }
        }
        self.remap_sources(&remap);
        selected
    }

    #[cfg(any(
        feature = "modula2",
        feature = "c3",
        feature = "zig",
        feature = "fortran"
    ))]
    pub(super) fn remap_sources(&mut self, remap: &[Option<usize>]) {
        self.ordered.retain_mut(|item| {
            if let LinkInput::Source(index) = item {
                let Some(new) = remap[*index] else {
                    return false;
                };
                *index = new;
            }
            true
        });
    }

    /// Classify every positional input by extension, unless a `-x` names
    /// its language: `.c`, and a name
    /// with no extension, is a C source; `.s` / `.S` / `.sx` an
    /// assembler source; `.o` / `.obj` a relocatable object; `.a` /
    /// `.lib` a static archive; `.so` / `.dylib` / `.tbd` / `.dll` a shared
    /// library; `-` the stdin source. Under `--jit` / `--interp` the
    /// first unrecognized entry starts the program's own argv; every
    /// other mode reads it by content.
    pub(crate) fn classify(cli: &Cli) -> Self {
        let mut sources: Vec<String> = Vec::new();
        let mut objects: Vec<String> = Vec::new();
        let mut archives: Vec<String> = Vec::new();
        // Objects and archives in command-line order for the script link.
        let mut link_inputs: Vec<LinkInputCli> = Vec::new();
        let mut named: Vec<Named> = Vec::new();
        let inputs_end = cli.program_args_from.unwrap_or(cli.positional.len());
        let mut prog_args_start: usize = inputs_end;
        // Program argv is consumed only by --jit / --interp; every other
        // mode links or preprocesses its inputs and has no argv tail.
        let takes_prog_args = matches!(cli.mode, Mode::Jit | Mode::Interp);
        let mut markers = cli.link.markers.iter().peekable();
        let mut whole = false;
        let mut take_markers = |upto: usize, named: &mut Vec<Named>, whole: &mut bool| {
            while let Some((_, m)) = markers.next_if(|(at, _)| *at <= upto) {
                match m.clone() {
                    LinkMarker::Lib { name, is_weak } => named.push(Named::Lib {
                        name,
                        whole: *whole,
                        is_weak,
                    }),
                    LinkMarker::Group(open) => named.push(Named::Input(LinkInput::Group(open))),
                    LinkMarker::WholeArchive(on) => *whole = on,
                    LinkMarker::Framework { name, is_weak } => {
                        named.push(Named::Framework { name, is_weak });
                    }
                    LinkMarker::WeakPath(path) => named.push(Named::SharedPath {
                        path,
                        is_weak: true,
                    }),
                }
            }
        };
        for (i, a) in cli.positional[..inputs_end].iter().enumerate().skip(1) {
            take_markers(i, &mut named, &mut whole);
            let ext = std::path::Path::new(a)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            // Link markers can already be in `named` before the first
            // positional input. Only a later argument can belong to main.
            if (!takes_prog_args || i == 1)
                && !cli.front.languages.contains_key(a)
                && let Some((language, bin)) = missing_driver(a, ext)
            {
                eprint_diagnostic(format!(
                    "badc: error: this build lacks the {language} frontend for `{a}`. Use `{bin}` or `badx`."
                ));
                std::process::exit(1);
            }
            let kind = match ext {
                _ if a == "-" || cli.front.languages.contains_key(a) => InputKind::Source,
                "c" | "i" | "" | "s" | "S" | "sx" => InputKind::Source,
                #[cfg(feature = "modula2")]
                _ if super::m2::is_modula2_path(a) => InputKind::Source,
                #[cfg(feature = "hare")]
                "ha" => InputKind::Source,
                #[cfg(feature = "c3")]
                "c3" | "c3i" => InputKind::Source,
                #[cfg(feature = "zig")]
                "zig" => InputKind::Source,
                #[cfg(feature = "rust")]
                "rs" => InputKind::Source,
                #[cfg(feature = "zig")]
                "h" if cli.front.zig_translate_c => InputKind::Source,
                #[cfg(feature = "fortran")]
                ext if super::fortran::is_fortran_ext(ext) => InputKind::Source,
                // link.exe takes rc.exe's compiled resources and module-definition
                // files among the objects.
                "o" | "obj" | "res" | "def" => InputKind::Object,
                "so" | "dylib" | "tbd" | "dll" if !takes_prog_args || cli.mode == Mode::Jit => {
                    InputKind::Shared
                }
                // Build tools name rc.exe's output `.lib` as well, and link.exe
                // goes by what is in the file.
                "a" | "lib" if holds_resources(a) => InputKind::Object,
                "a" | "lib" => InputKind::Archive,
                // In --jit / --interp the first unrecognized entry starts the
                // program's argv (`badc --jit foo.c arg1 arg2`).
                _ if takes_prog_args => {
                    prog_args_start = i;
                    break;
                }
                // Any other suffix goes to the linker, which reads its content.
                _ => linker_input_kind(a, cli.target).unwrap_or_else(|why| {
                    let src_exts = source_extensions(cli);
                    eprint_diagnostic(format!(
                        "badc: error: unrecognized input file extension: `{a}` \
                         (expected a {src_exts} source, `.o` / `.obj` / `.res` / `.def` \
                         object, `.a` / `.lib` archive, or `.so` / `.dylib` / `.tbd` / `.dll` \
                         shared library); {why}"
                    ));
                    std::process::exit(1);
                }),
            };
            match kind {
                InputKind::Source => {
                    named.push(Named::Input(LinkInput::Source(sources.len())));
                    sources.push(a.clone());
                }
                InputKind::Object => {
                    objects.push(a.clone());
                    link_inputs.push(LinkInputCli::Object(a.clone()));
                    named.push(Named::Input(LinkInput::Object(a.clone())));
                }
                InputKind::Shared => {
                    link_inputs.push(LinkInputCli::Shared(a.clone()));
                    named.push(Named::SharedPath {
                        path: a.clone(),
                        is_weak: false,
                    });
                }
                InputKind::Archive => {
                    archives.push(a.clone());
                    link_inputs.push(LinkInputCli::Archive {
                        path: a.clone(),
                        whole,
                    });
                    named.push(Named::Input(LinkInput::Archive {
                        path: a.clone(),
                        whole,
                    }));
                }
            }
        }
        take_markers(usize::MAX, &mut named, &mut whole);
        Self {
            sources,
            objects,
            archives,
            link_inputs,
            ordered: Vec::new(),
            named,
            prog_args_start,
            shared_libs: Vec::new(),
            shared_lib_paths: Vec::new(),
            target_libc: None,
        }
    }

    /// Resolve `-l<name>` against the `-L<dir>` paths, then the standard
    /// directories under the declared sysroot; no directory the command
    /// line or the environment did not name, so a native link reads the
    /// host's libraries only where it was told to. A shared library
    /// (`lib<name>.so` / `.dylib` / `.tbd`) is preferred over a static
    /// archive (`lib<name>.a`), matching `ld`'s default search order:
    /// the shared library becomes a load-time dependency whose exports
    /// resolve otherwise-undefined references, the `.a` a positional
    /// archive whose members are pulled on demand. Each takes the `-l`'s
    /// place in [`Self::ordered`].
    pub(crate) fn resolve_libraries(&mut self, cli: &Cli) {
        let mut search_paths: Vec<String> = cli.link.library_paths.clone();
        if let Some(root) = &cli.sysroot {
            search_paths.extend(sysroot_library_paths(cli.target, root));
        }
        search_paths.extend(super::paths::pe_lib_env_paths(cli.target));
        // `--jit` and `--interp` run against the process's C library and link
        // nothing else for C-only runs: a part of it passes, any other library
        // is refused. Modula-2 `--jit` runs resolve user libraries so prebuilt
        // archives and shared libraries can be loaded in-process.
        #[cfg(feature = "modula2")]
        let m2_jit_links = cli.mode == Mode::Jit
            && self
                .sources
                .iter()
                .any(|s| cli.front.source_kind(s).is_modula2());
        #[cfg(not(feature = "modula2"))]
        let m2_jit_links = false;
        let in_process = matches!(cli.mode, Mode::Jit | Mode::Interp) && !m2_jit_links;
        let refuse = |what: String| -> ! {
            eprintln!(
                "badc: error: {} links no library but the C library's: {what}",
                cli.mode.flag_name()
            );
            std::process::exit(1);
        };
        for entry in core::mem::take(&mut self.named) {
            let first = self.shared_libs.len();
            let (name, whole, is_weak) = match entry {
                Named::Input(input) => {
                    self.ordered.push(input);
                    continue;
                }
                Named::Lib {
                    name,
                    whole,
                    is_weak,
                } => (name, whole, is_weak),
                Named::Framework { name, .. } if in_process => {
                    refuse(format!("`-framework {name}`"))
                }
                Named::Framework { name, is_weak } => {
                    if cli.target.binary_format() != badc::BinaryFormat::MachO {
                        eprintln!("badc: error: `-framework {name}` names a Mach-O framework");
                        std::process::exit(1);
                    }
                    let dirs = framework_dirs(&cli.link.framework_paths, cli.sysroot.as_deref());
                    let Some(path) = find_framework(&name, &dirs) else {
                        eprintln!(
                            "badc: error: cannot find framework `{name}` ({} directories \
                             probed; -F<dir> names a directory, --sysroot=<dir> the SDK)",
                            dirs.len()
                        );
                        std::process::exit(1);
                    };
                    if let Err(e) =
                        ingest_linker_input(self, &path, &search_paths, cli.target, false, 0)
                    {
                        eprintln!("badc: error: {e}");
                        std::process::exit(1);
                    }
                    self.mark_weak(first, is_weak);
                    continue;
                }
                Named::SharedPath { path, .. } if in_process => refuse(format!("`{path}`")),
                Named::SharedPath { path, is_weak } => {
                    if let Err(e) =
                        ingest_linker_input(self, &path, &search_paths, cli.target, false, 0)
                    {
                        eprintln!("badc: error: {e}");
                        std::process::exit(1);
                    }
                    self.mark_weak(first, is_weak);
                    continue;
                }
            };
            if (in_process || m2_jit_links)
                && !cli.freestanding
                && badc::c_library_part(&name, cli.target)
            {
                continue;
            }
            match find_library(&name, &search_paths, cli.target) {
                Some(p) if in_process => refuse(format!("`-l{name}` is `{p}`")),
                Some(p) => {
                    if let Err(e) =
                        ingest_linker_input(self, &p, &search_paths, cli.target, whole, 0)
                    {
                        eprintln!("badc: error: {e}");
                        std::process::exit(1);
                    }
                    self.mark_weak(first, is_weak);
                }
                None if !cli.freestanding && badc::c_library_part(&name, cli.target) => {}
                // A Windows system DLL badc describes needs no file: on a host
                // without the Windows SDK, `-luser32` is its description.
                None if !in_process
                    && let Some(lib) = find_windows_system_dll(&name, cli.target) =>
                {
                    self.shared_lib_paths.push(lib.soname.clone());
                    self.shared_libs.push(lib);
                    self.ordered
                        .push(LinkInput::Shared(self.shared_libs.len() - 1));
                }
                None => {
                    let message = library_not_found(&name, &search_paths, cli.target);
                    eprintln!("badc: {message}");
                    std::process::exit(1);
                }
            }
        }
        // A hosted executable link resolves undefined references against the
        // C library implicitly, the way a compiler driver's implicit `-lc`
        // (or ld64's `-lSystem`) does: a reference from a foreign object, or
        // one C99 7.1.4p2 let the source declare without its header, becomes
        // a load-time import rather than a link error. The library is the
        // target's, described by the bundled headers' binding set rather
        // than read off the link host (see `TargetCLibrary`), so the image
        // is a function of the sources, the flags and the target alone. The
        // set is materialized during symbol selection below, once the
        // undefined names are known. An ELF shared library leaves such a
        // name to the loader's global scope; a DLL's import names its DLL,
        // and ld64 reports a reference a dylib leaves unresolved, so a PE
        // or Mach-O shared link takes the library.
        let hosted = match cli.mode {
            Mode::NativeExecutable => true,
            Mode::SharedLibrary => cli.target.binary_format() != badc::BinaryFormat::Elf,
            _ => false,
        };
        // clang's Darwin driver ends every hosted link with `-lSystem`. Under
        // a declared sysroot its `usr/lib/libSystem.tbd` resolves the exports
        // no bundled header declares; without one the bundled list of them
        // does (`TargetCLibrary::admit_system`).
        if hosted
            && !cli.freestanding
            && cli.target.binary_format() == badc::BinaryFormat::MachO
            && let Some(root) = &cli.sysroot
            && let Some(p) = find_library(
                "System",
                &sysroot_library_paths(cli.target, root),
                cli.target,
            )
            && !self.shared_lib_paths.contains(&p)
            && let Err(e) = ingest_linker_input(self, &p, &search_paths, cli.target, false, 0)
        {
            eprintln!("badc: error: {e}");
            std::process::exit(1);
        }
        self.target_libc = executable_c_library(cli).filter(|_| hosted);
    }

    /// The option that has named the shared libraries from `first` on says
    /// whether they may be missing when the program starts.
    fn mark_weak(&mut self, first: usize, is_weak: bool) {
        for lib in self.shared_libs[first..].iter_mut().filter(|_| is_weak) {
            lib.load = badc::DylibLoad::Weak;
        }
    }

    /// Append a library name (as from a C3 manifest's `linked-libraries`) to be
    /// resolved on the next [`Self::resolve_libraries`] pass.
    #[cfg(feature = "c3")]
    pub(crate) fn push_linked_library(&mut self, name: String) {
        self.named.push(Named::Lib {
            name,
            whole: false,
            is_weak: false,
        });
    }

    /// Fall back to stdin when no positional source was given
    /// and stdin isn't a terminal -- the `cat foo.c | badc`
    /// pipeline.
    pub(crate) fn fall_back_to_stdin(&mut self) {
        if self.sources.is_empty()
            && self.objects.is_empty()
            && self.archives.is_empty()
            && !std::io::stdin().is_terminal()
        {
            self.ordered
                .insert(0, LinkInput::Source(self.sources.len()));
            self.sources.push("-".to_string());
        }
        if self.sources.is_empty() && self.objects.is_empty() && self.archives.is_empty() {
            eprint_diagnostic("badc: error: no files");
            std::process::exit(1);
        }
    }
}

/// Stdin is consumed exactly once: `--dump-pp`, the VM modes and the
/// native-link path can each ask for it, so the bytes are cached and
/// every later reader sees the same source rather than an empty stream
/// off the drained pipe.
#[derive(Default)]
pub(crate) struct StdinSource {
    cache: std::sync::OnceLock<String>,
}

impl StdinSource {
    pub(crate) fn read(&self) -> String {
        let read = || {
            let mut s = String::new();
            if let Err(e) = std::io::stdin().read_to_string(&mut s) {
                eprint_diagnostic(format!("badc: error: error reading stdin: {e}"));
                std::process::exit(1);
            }
            s
        };
        self.cache.get_or_init(read).clone()
    }

    /// The pre-read bytes for a `-` among `srcs`, so a `--jobs` worker
    /// never touches the process stream.
    pub(crate) fn for_sources(&self, srcs: &[String]) -> Option<String> {
        srcs.iter().any(|s| s == "-").then(|| self.read())
    }
}

#[cfg(test)]
mod ld_script_tests {
    use super::parse_ld_script_inputs;

    #[test]
    fn parses_group_and_as_needed_file_entries() {
        // The glibc `libc.so` shape: comment, OUTPUT_FORMAT (whose
        // argument is not a path), and a GROUP with an AS_NEEDED clause.
        let script = b"/* GNU ld script */\n\
            OUTPUT_FORMAT(elf64-littleaarch64)\n\
            GROUP ( /lib64/libc.so.6 /usr/lib64/libc_nonshared.a \
            AS_NEEDED ( /lib/ld-linux-aarch64.so.1 ) )\n";
        let entries = parse_ld_script_inputs(script);
        assert_eq!(
            entries,
            vec![
                "/lib64/libc.so.6".to_string(),
                "/usr/lib64/libc_nonshared.a".to_string(),
                "/lib/ld-linux-aarch64.so.1".to_string(),
            ],
            "OUTPUT_FORMAT argument and keywords must not appear as file entries",
        );
    }
}
