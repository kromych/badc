//! The C runtime's stream interface on Windows. Each C runtime DLL has its
//! own FILE, so an image imports these names from one of them.

/// The C runtime `dll` is: the UCRT's API sets are ucrtbase.dll, and each
/// msvcrt.dll, msvcrNNN.dll and ucrtbased.dll is a runtime of its own.
pub(crate) fn c_runtime(dll: &str) -> Option<String> {
    let dll = dll.to_ascii_lowercase();
    if dll.starts_with("api-ms-win-crt-") {
        return Some("ucrtbase.dll".into());
    }
    let version = (dll.strip_prefix("msvcr")).and_then(|v| v.strip_suffix(".dll"));
    let versioned = |v: &str| {
        let digits = v.strip_suffix('d').unwrap_or(v);
        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
    };
    let crt = matches!(dll.as_str(), "ucrtbase.dll" | "ucrtbased.dll")
        || version.is_some_and(|v| v == "t" || versioned(v));
    crt.then_some(dll)
}

/// An import's name and its DLL.
pub(crate) type Import<'a> = (&'a str, &'a str);

/// The first two stream imports that come from different C runtimes.
pub(crate) fn split<'a>(
    imports: impl Iterator<Item = Import<'a>>,
) -> Option<(Import<'a>, Import<'a>)> {
    let mut first: Option<(String, Import<'a>)> = None;
    for (name, dll) in imports.filter(|(n, _)| STREAM_NAMES.binary_search(n).is_ok()) {
        let Some(crt) = c_runtime(dll) else { continue };
        match &first {
            None => first = Some((crt, (name, dll))),
            Some((seen, at)) if *seen != crt => return Some((*at, (name, dll))),
            Some(_) => {}
        }
    }
    None
}

/// The standard streams and the functions taking or returning a `FILE *`
/// that the bundled Windows headers declare, by the names they import.
#[rustfmt::skip]
const STREAM_NAMES: &[&str] = &[
    "__acrt_iob_func", "__iob_func", "__stdio_common_vfprintf", "__stdio_common_vfprintf_p",
    "__stdio_common_vfprintf_s", "__stdio_common_vfscanf", "__stdio_common_vfwprintf",
    "__stdio_common_vfwprintf_p", "__stdio_common_vfwprintf_s", "__stdio_common_vfwscanf",
    "_fdopen", "_fileno", "_fprintf_s_l", "_fscanf_s_l", "_fseeki64", "_fsopen", "_ftelli64",
    "_fwprintf_l", "_fwprintf_p", "_fwprintf_p_l", "_fwprintf_s_l", "_fwscanf_l", "_fwscanf_s_l",
    "_iob", "_lock_file", "_pclose", "_popen", "_unlock_file", "_vfprintf_s_l", "_vfwprintf_l",
    "_vfwprintf_p", "_vfwprintf_p_l", "_vfwprintf_s_l", "_wfdopen", "_wfopen", "_wfopen_s",
    "_wfreopen", "_wfreopen_s", "_wfsopen", "_wpopen", "clearerr", "fclose", "fdopen", "feof",
    "ferror", "fflush", "fgetc", "fgetpos", "fgets", "fgetwc", "fgetws", "fileno", "fmemopen",
    "fopen", "fopen_s", "fprintf", "fprintf_s", "fputc", "fputs", "fputwc", "fputws", "fread",
    "freopen", "freopen_s", "fscanf", "fscanf_s", "fseek", "fsetpos", "ftell", "fwprintf",
    "fwprintf_s", "fwrite", "fwscanf", "fwscanf_s", "getc", "getdelim", "getline", "getwc",
    "open_memstream", "pclose", "popen", "putc", "putwc", "rewind", "setbuf", "setvbuf", "tmpfile",
    "ungetc", "ungetwc", "vfprintf", "vfprintf_s", "vfscanf", "vfwprintf", "vfwprintf_s",
    "vfwscanf",
];

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "headers")]
    use alloc::{string::String, vec::Vec};

    /// The names `text` declares at file scope with the headers' FILE in
    /// the type, other than typedefs and inline definitions.
    #[cfg(feature = "headers")]
    fn file_declarations(text: &str) -> Vec<String> {
        let ident = |s: &str| {
            let words = s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
            words
                .filter(|w| !w.is_empty())
                .map(String::from)
                .collect::<Vec<_>>()
        };
        let (mut out, mut depth, mut decl) = (Vec::new(), 0i32, String::new());
        let lines = text.lines().filter(|l| !l.trim_start().starts_with('#'));
        for c in lines.flat_map(|l| l.chars().chain([' '])) {
            depth += matches!(c, '(' | '[' | '{') as i32 - matches!(c, ')' | ']' | '}') as i32;
            if depth != 0 || !matches!(c, ';' | '}') {
                decl.push(c);
                continue;
            }
            let words = ident(&decl);
            let file = words.iter().any(|w| w == "FILE" || w == "__c5_FILE");
            let skipped = matches!(
                words.first().map(String::as_str),
                Some("typedef" | "static")
            );
            let head = decl.split(['(', '[']).next().unwrap_or("");
            match ident(head).pop() {
                Some(name) if c == ';' && file && !skipped && name != "__c5_FILE" => out.push(name),
                _ => {}
            }
            decl.clear();
        }
        out
    }

    #[test]
    fn the_stream_names_are_sorted() {
        assert!(STREAM_NAMES.windows(2).all(|w| w[0] < w[1]));
    }

    /// The table holds every `FILE *` declaration of the Windows headers.
    #[cfg(feature = "headers")]
    #[test]
    fn the_table_holds_every_stream_declaration_of_the_windows_headers() {
        use crate::badc_codegen::Target;
        use crate::c5::compiler::{CompileOptions, Compiler};
        let src = "#include <stdio.h>\n#include <wchar.h>\n#include <io.h>\n                   #include <stdlib.h>\n#include <tchar.h>\n";
        for target in [Target::WindowsX64, Target::WindowsAarch64] {
            let text = Compiler::preprocess(src.into(), target, CompileOptions::default())
                .unwrap_or_else(|e| panic!("{target:?}: {e}"));
            let names = file_declarations(&text);
            assert!(names.len() > 90, "{target:?}: {names:?}");
            let missing: Vec<_> = (names.iter())
                .filter(|n| STREAM_NAMES.binary_search(&n.as_str()).is_err())
                .collect();
            assert!(missing.is_empty(), "{target:?}: {missing:?}");
        }
    }

    #[test]
    fn a_dll_is_a_c_runtime_by_its_name() {
        let cases = [
            ("MSVCRT.dll", Some("msvcrt.dll")),
            ("msvcr120.dll", Some("msvcr120.dll")),
            ("msvcr100d.dll", Some("msvcr100d.dll")),
            ("ucrtbase.dll", Some("ucrtbase.dll")),
            ("api-ms-win-crt-stdio-l1-1-0.dll", Some("ucrtbase.dll")),
            ("ucrtbased.dll", Some("ucrtbased.dll")),
            ("msvcp140.dll", None),
            ("msvcrxx.dll", None),
            ("kernel32.dll", None),
        ];
        for (dll, crt) in cases {
            assert_eq!(c_runtime(dll).as_deref(), crt, "{dll}");
        }
    }
}
