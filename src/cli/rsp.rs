//! Response files as GCC (libiberty `expandargv`) and clang read them: the
//! arguments a file holds replace `@file` in place and may name response
//! files of their own; a file that cannot be read leaves `@file` as it is.
//! The splitting is GNU's on every host, as in GCC and clang's GCC driver;
//! `--rsp-quoting=windows` picks `CommandLineToArgvW`'s, as clang-cl does.

/// The expansions after which a nesting is taken as a cycle, GCC's limit.
const MAX_EXPANSIONS: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Quoting {
    Posix,
    Windows,
}

/// `args` with every readable `@file` expanded and `--rsp-quoting` taken
/// out; an error when the nesting exceeds [`MAX_EXPANSIONS`].
pub(crate) fn expand(args: Vec<String>) -> Result<Vec<String>, String> {
    expand_with(args, |path| std::fs::read(path).ok())
}

fn expand_with(
    args: Vec<String>,
    read: impl Fn(&str) -> Option<Vec<u8>>,
) -> Result<Vec<String>, String> {
    let mut quoting = Quoting::Posix;
    let mut rest = Vec::with_capacity(args.len());
    for a in args {
        match a.strip_prefix("--rsp-quoting=") {
            Some("posix") => quoting = Quoting::Posix,
            Some("windows") => quoting = Quoting::Windows,
            Some(v) => return Err(format!("invalid value '{v}' in '--rsp-quoting='")),
            None => rest.push(a),
        }
    }
    if !rest.iter().skip(1).any(|a| a.starts_with('@')) {
        return Ok(rest);
    }
    let mut pending: Vec<String> = rest.into_iter().rev().collect();
    let mut out = Vec::with_capacity(pending.len());
    let mut expansions = 0;
    if let Some(program) = pending.pop() {
        out.push(program);
    }
    while let Some(a) = pending.pop() {
        let Some(bytes) = a.strip_prefix('@').and_then(&read) else {
            out.push(a);
            continue;
        };
        expansions += 1;
        if expansions > MAX_EXPANSIONS {
            return Err(format!(
                "response files nested more than {MAX_EXPANSIONS} deep"
            ));
        }
        let text = String::from_utf8_lossy(&bytes);
        pending.extend(split(&text, quoting).into_iter().rev());
    }
    Ok(out)
}

/// The arguments `text` holds under `quoting`.
pub(crate) fn split(text: &str, quoting: Quoting) -> Vec<String> {
    match quoting {
        Quoting::Posix => split_posix(text),
        Quoting::Windows => split_windows(text),
    }
}

/// libiberty's `buildargv` and LLVM's GNU tokenizer: a backslash takes the
/// next character as it is, inside quotes too; quotes group what they enclose.
fn split_posix(text: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut arg = String::new();
    let (mut started, mut escaped, mut quote) = (false, false, None);
    for c in text.chars() {
        if escaped {
            arg.push(c);
            escaped = false;
        } else if c == '\\' {
            escaped = true;
            started = true;
        } else if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                arg.push(c);
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
            started = true;
        } else if c.is_ascii_whitespace() {
            if started {
                args.push(core::mem::take(&mut arg));
                started = false;
            }
        } else {
            arg.push(c);
            started = true;
        }
    }
    if escaped {
        arg.push('\\');
    }
    if started {
        args.push(arg);
    }
    args
}

/// `args` as the text of a response file that [`split`] takes apart to them.
#[cfg(feature = "rust")]
pub(crate) fn quoted(args: &[String]) -> String {
    let mut text = String::new();
    for arg in args {
        text.push('"');
        for c in arg.chars() {
            if matches!(c, '"' | '\\') {
                text.push('\\');
            }
            text.push(c);
        }
        text.push_str("\"\n");
    }
    text
}

/// `CommandLineToArgvW` past the first argument: 2n backslashes and a quote
/// are n and a toggle, 2n+1 are n and a quote; `""` quoted is a quote.
fn split_windows(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut args = Vec::new();
    let mut arg = String::new();
    let (mut started, mut quoted) = (false, false);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            let run = chars[i..].iter().take_while(|&&c| c == '\\').count();
            i += run;
            started = true;
            if chars.get(i) == Some(&'"') {
                arg.extend(core::iter::repeat_n('\\', run / 2));
                if run % 2 == 1 {
                    arg.push('"');
                    i += 1;
                }
            } else {
                arg.extend(core::iter::repeat_n('\\', run));
            }
            continue;
        }
        if c == '"' {
            started = true;
            if quoted && chars.get(i + 1) == Some(&'"') {
                arg.push('"');
                i += 1;
            } else {
                quoted = !quoted;
            }
        } else if !quoted && matches!(c, ' ' | '\t' | '\r' | '\n') {
            if started {
                args.push(core::mem::take(&mut arg));
                started = false;
            }
        } else {
            arg.push(c);
            started = true;
        }
        i += 1;
    }
    if started {
        args.push(arg);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn posix_quoting_groups_quotes_and_takes_escapes() {
        let text = "-DVAL=42 \"dir with space/r.c\" dir\\ two/s.c 'a \"b\"' \"c\\\"d\" -o\trsp.out\n\"\" e\\";
        assert_eq!(
            split(text, Quoting::Posix),
            args(&[
                "-DVAL=42",
                "dir with space/r.c",
                "dir two/s.c",
                "a \"b\"",
                "c\"d",
                "-o",
                "rsp.out",
                "",
                "e\\"
            ])
        );
    }

    #[cfg(feature = "rust")]
    #[test]
    fn quoted_arguments_split_to_themselves() {
        let list = args(&["a b", "", "C:\\x\\", "say \"hi\"", "it's", "-o"]);
        assert_eq!(split(&quoted(&list), Quoting::Posix), list);
    }

    #[test]
    fn windows_quoting_follows_the_backslash_and_quote_rules() {
        let text = r#"C:\dir\x.c "C:\with space\y.c" a\\\"b "c""d" e\\"f g" h\\\\"#;
        assert_eq!(
            split(text, Quoting::Windows),
            args(&[
                r"C:\dir\x.c",
                r"C:\with space\y.c",
                r#"a\"b"#,
                r#"c"d"#,
                r"e\f g",
                r"h\\\\"
            ])
        );
    }

    #[test]
    fn a_file_expands_in_place_and_nested_files_expand_in_turn() {
        let read = |p: &str| match p {
            "a.rsp" => Some(b"-DA @b.rsp last".to_vec()),
            "b.rsp" => Some(b"'x y.c' -O".to_vec()),
            _ => None,
        };
        let got = expand_with(
            args(&[
                "badc",
                "first",
                "@a.rsp",
                "@missing.rsp",
                "--rsp-quoting=posix",
            ]),
            read,
        );
        assert_eq!(
            got.unwrap(),
            args(&[
                "badc",
                "first",
                "-DA",
                "x y.c",
                "-O",
                "last",
                "@missing.rsp"
            ])
        );
    }

    #[test]
    fn a_file_naming_itself_stops_with_an_error() {
        let read = |_: &str| Some(b"@self.rsp".to_vec());
        let got = expand_with(args(&["badc", "@self.rsp"]), read);
        assert!(got.unwrap_err().contains("nested"));
    }

    #[test]
    fn an_unknown_quoting_is_refused() {
        let got = expand_with(args(&["badc", "--rsp-quoting=cmd"]), |_| None);
        assert_eq!(got.unwrap_err(), "invalid value 'cmd' in '--rsp-quoting='");
    }
}
