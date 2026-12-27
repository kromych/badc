//! Recognize Modula-2 sources even when the driver cannot compile them.
//! Windows module definitions also use .def, so an extension is not enough.

use std::io::Read;
use std::path::Path;

/// Unambiguous Modula-2 program/implementation source extensions
/// (case-insensitive): `.mod`, `.m2`, and `.mi`.
pub(crate) fn is_modula2_impl_ext(ext: &str) -> bool {
    ext.eq_ignore_ascii_case("mod")
        || ext.eq_ignore_ascii_case("m2")
        || ext.eq_ignore_ascii_case("mi")
}

/// Definition-module extensions that can overlap with non-Modula-2 files
/// (Windows PE `.def`, Markdown `.md`).
pub(crate) fn is_modula2_def_ext(ext: &str) -> bool {
    ext.eq_ignore_ascii_case("def") || ext.eq_ignore_ascii_case("md")
}

/// Return `true` when `path`'s extension selects the Modula-2 frontend
/// (inspecting leading keywords for `.def`/`.md` to avoid matching Windows PE
/// module-definition files or Markdown documents).
pub(crate) fn is_modula2_path(path: &str) -> bool {
    let Some(ext) = Path::new(path).extension().and_then(|s| s.to_str()) else {
        return false;
    };
    if is_modula2_impl_ext(ext) {
        true
    } else if is_modula2_def_ext(ext) {
        is_modula2_def_file(path)
    } else {
        false
    }
}

fn skip_m2_trivia(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'(' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'(' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b')' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if b == b'<' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'>') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        break;
    }
    i
}

fn read_leading_m2_keywords(path: &str) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    let mut file = std::fs::File::open(Path::new(path)).ok()?;
    let mut buf = [0u8; 16_384];
    let n = file.read(&mut buf).ok()?;
    let bytes = &buf[..n];
    let mut i = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };
    i = skip_m2_trivia(bytes, i);
    let start1 = i;
    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
        i += 1;
    }
    if i == start1 {
        return None;
    }
    let kw1 = bytes[start1..i].to_vec();
    i = skip_m2_trivia(bytes, i);
    let start2 = i;
    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
        i += 1;
    }
    let kw2 = (i > start2).then(|| bytes[start2..i].to_vec());
    Some((kw1, kw2))
}

/// Distinguish a Modula-2 `DEFINITION MODULE` or `FOREIGN MODULE` `.def`/`.md`
/// file from a Windows PE module-definition or Markdown file by inspecting its
/// leading keywords.
pub(crate) fn is_modula2_def_file(path: &str) -> bool {
    matches!(
        read_leading_m2_keywords(path),
        Some((kw1, Some(kw2)))
            if (kw1.as_slice() == b"DEFINITION" || kw1.as_slice() == b"FOREIGN")
                && kw2.as_slice() == b"MODULE"
    )
}

/// Check that an existing file starts with a Modula-2 compilation-unit header
/// (`MODULE`, `DEFINITION MODULE`, `IMPLEMENTATION MODULE`, or `FOREIGN MODULE`).
#[cfg(feature = "modula2")]
pub(crate) fn is_modula2_source_file(path: &str) -> bool {
    match read_leading_m2_keywords(path) {
        Some((kw1, _)) if kw1.as_slice() == b"MODULE" => true,
        Some((kw1, Some(kw2)))
            if matches!(
                kw1.as_slice(),
                b"DEFINITION" | b"IMPLEMENTATION" | b"FOREIGN"
            ) && kw2.as_slice() == b"MODULE" =>
        {
            true
        }
        _ => false,
    }
}
