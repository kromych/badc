//! The C library each target's bundled headers describe: `src/badc_codegen/bindings/<target>.txt`,
//! which build.rs embeds and a linker test holds in step with the headers.

use core::cmp::Ordering;

use crate::badc_codegen::target::Target;

/// An entry point of a target's C library: its library's `#pragma dylib` name and
/// path, the symbol the library exports (`_puts` on Mach-O, `_strdup` for msvcrt's
/// `strdup`), and whether it is a data object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CExport {
    pub dylib: &'static str,
    pub path: &'static str,
    pub symbol: &'static str,
    pub data: bool,
}

/// A target's libraries, and a line `<name> <symbol> <library index>[d]` per
/// name, sorted by name, `d` marking an object.
struct Table {
    libraries: &'static [(&'static str, &'static str)],
    rows: &'static str,
}

mod tables {
    include!(concat!(env!("BADC_TABLES"), "/c_library.rs"));
}

impl Target {
    /// The entry point a reference to `name` binds to where no header declares
    /// it (C17 7.1.4p2), as the bundled headers bind it; `None` where they bind
    /// it to no part of the C library, which leaves the definition to the link.
    pub fn c_library_binding(self, name: &str) -> Option<CExport> {
        let table = self.c_library_table();
        let mut fields = find(table.rows, name)?.split(' ').skip(1);
        let (symbol, library) = (fields.next()?, fields.next()?);
        let (index, data) = match library.strip_suffix('d') {
            Some(index) => (index, true),
            None => (library, false),
        };
        let &(dylib, path) = table.libraries.get(index.parse::<usize>().ok()?)?;
        Some(CExport {
            dylib,
            path,
            symbol,
            data,
        })
    }

    /// The names the table lists.
    #[cfg(test)]
    pub(crate) fn c_library_names(self) -> impl Iterator<Item = &'static str> {
        (self.c_library_table().rows.lines()).filter_map(|line| line.split(' ').next())
    }

    fn c_library_table(self) -> &'static Table {
        match self {
            Target::MacOSAarch64 => &tables::MACOS_AARCH64,
            Target::LinuxAarch64 => &tables::LINUX_AARCH64,
            Target::LinuxX64 => &tables::LINUX_X64,
            Target::CorgosAarch64 => &tables::CORGOS_AARCH64,
            Target::CorgosX64 => &tables::CORGOS_X64,
            Target::UefiAarch64 => &tables::UEFI_AARCH64,
            Target::UefiX64 => &tables::UEFI_X64,
            Target::WindowsX64 => &tables::WINDOWS_X64,
            Target::WindowsAarch64 => &tables::WINDOWS_ARM64,
            Target::Wasm32 => &tables::WASM32,
            Target::Wasm32Wasi => &tables::WASM32_WASI,
            Target::Wasm64 => &tables::WASM64,
            Target::Wasm64Wasi => &tables::WASM64_WASI,
        }
    }
}

/// The line of `rows`, sorted by their first field, whose first field is `name`.
fn find(rows: &'static str, name: &str) -> Option<&'static str> {
    let (mut lo, mut hi) = (0, rows.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let start = rows[..mid].rfind('\n').map_or(0, |i| i + 1);
        let end = start + rows[start..].find('\n')?;
        let line = &rows[start..end];
        match line.split(' ').next()?.cmp(name) {
            Ordering::Equal => return Some(line),
            Ordering::Less => lo = end + 1,
            Ordering::Greater => hi = start,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_is_found_by_its_name() {
        for target in Target::ALL {
            let rows = target.c_library_table().rows;
            for line in rows.lines() {
                let name = line.split(' ').next().unwrap();
                let found = target.c_library_binding(name).map(|e| e.symbol);
                assert_eq!(found, line.split(' ').nth(1), "{line}");
                assert_eq!(find(rows, &alloc::format!("{name}\u{1}")), None);
            }
        }
    }

    #[test]
    fn a_name_binds_as_the_targets_headers_bind_it() {
        let at = |t: Target, n| t.c_library_binding(n);
        let (libc, libm) = (at(Target::LinuxX64, "printf"), at(Target::LinuxX64, "sin"));
        assert_eq!(
            libc.map(|e| (e.path, e.symbol)),
            Some(("libc.so.6", "printf"))
        );
        assert_eq!(libm.map(|e| (e.path, e.symbol)), Some(("libm.so.6", "sin")));
        assert_eq!(
            at(Target::LinuxAarch64, "stdout").map(|e| e.data),
            Some(true)
        );
        let error = at(Target::MacOSAarch64, "__error").map(|e| (e.path, e.symbol));
        assert_eq!(error, Some(("/usr/lib/libSystem.B.dylib", "___error")));
        assert_eq!(
            at(Target::WindowsX64, "strdup").map(|e| e.symbol),
            Some("_strdup")
        );
        assert_eq!(
            at(Target::WindowsAarch64, "pow").map(|e| e.dylib),
            Some("ucrtbase")
        );
        assert_eq!(at(Target::WindowsX64, "printf"), None);
        assert_eq!(at(Target::LinuxX64, "GetFileType"), None);
    }
}
