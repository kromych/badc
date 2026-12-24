//! Debug information and diagnostic options.

use super::{DEBUG_LEVEL_MAX, DWARF_VERSIONS, ParseError, Parser, byte_size};

impl Parser {
    /// The `-g` family: whether debug information is emitted, and which
    /// DWARF it is asked to be. One rule covers every spelling. A
    /// request the emitter satisfies is honored and silent; one it does
    /// not is accepted and reported through `dwarf-output`, because a
    /// build system passes `-gdwarf-<n>` unconditionally and rejecting
    /// it fails the compile rather than writing another version. A
    /// spelling that names no request is rejected. `-gdwarf<32|64>` and
    /// `-g<no->strict-dwarf` do not turn debug information on by
    /// themselves.
    pub(super) fn debug_option(&mut self, arg: &str) -> Result<bool, ParseError> {
        match arg {
            "--debug" => {
                self.codegen.emit_debug_info = true;
                return Ok(true);
            }
            "--no-debug" => {
                self.codegen.emit_debug_info = false;
                return Ok(true);
            }
            _ => {}
        }
        let Some(rest) = arg.strip_prefix("-g") else {
            return Ok(false);
        };
        // `-g`, `-g<level>`, `-ggdb`, `-ggdb<level>`. Level 0 is off and
        // any other level is on: badc emits one amount of detail, and no
        // field of the output states which.
        let digits = rest.strip_prefix("gdb").unwrap_or(rest);
        if digits.bytes().all(|b| b.is_ascii_digit()) {
            self.codegen.emit_debug_info = match digits.parse::<u32>() {
                // `-g` and `-ggdb` name no level.
                Err(_) => true,
                Ok(0) => false,
                Ok(n) if n <= DEBUG_LEVEL_MAX => true,
                Ok(n) => {
                    return Err(ParseError::diag(format!(
                        "badc: error: debug output level `{n}` is too high \
                         (0 .. {DEBUG_LEVEL_MAX})"
                    )));
                }
            };
            return Ok(true);
        }
        let Some(dwarf) = rest.strip_prefix("dwarf") else {
            // The emitter uses only constructs of the version it
            // declares, so both settings are already satisfied.
            return Ok(matches!(rest, "strict-dwarf" | "no-strict-dwarf"));
        };
        match dwarf {
            // `-gdwarf` selects DWARF debug information, not a version: a
            // version named earlier on the line stands.
            "" => self.codegen.emit_debug_info = true,
            "32" | "64" => {
                let bits = if dwarf == "64" { 64 } else { 32 };
                self.dwarf.format_bits = Some((bits, arg.to_string()));
            }
            _ => {
                // `-gdwarf<junk>` names nothing in the family and stays
                // an unknown option.
                let Some(digits) = dwarf.strip_prefix('-') else {
                    return Ok(false);
                };
                if digits.is_empty() {
                    return Err(ParseError::diag(
                        "badc: error: missing argument to `-gdwarf-`",
                    ));
                }
                if !digits.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(ParseError::diag(
                        "badc: error: argument to `-gdwarf-` should be a \
                         non-negative integer",
                    ));
                }
                let Some(version) = digits
                    .parse::<u16>()
                    .ok()
                    .filter(|v| DWARF_VERSIONS.contains(v))
                else {
                    // Leading zeros are digits; the message names the
                    // number they spell.
                    let named = digits.trim_start_matches('0');
                    return Err(ParseError::diag(format!(
                        "badc: error: dwarf version {} is not supported \
                         (supported: {} .. {})",
                        if named.is_empty() { "0" } else { named },
                        DWARF_VERSIONS.start(),
                        DWARF_VERSIONS.end()
                    )));
                };
                self.dwarf.version = Some((version, arg.to_string()));
                self.codegen.emit_debug_info = true;
            }
        }
        Ok(true)
    }

    /// The `-W` family, as [`badc::diag::Config::apply_option`] reads it,
    /// and the C driver's own spellings: `-pedantic`, `-pedantic-errors`,
    /// `-fpermissive` and the `-W` options that take an operand. An
    /// unknown selector is refused by name, as every other option the
    /// driver does not implement is. Consulted last, so a family that
    /// takes an exact `-W` spelling (`-Wa,`, `-Wp,`) keeps it.
    pub(super) fn diagnostic_option(&mut self, arg: &str) -> Result<bool, ParseError> {
        use badc::diag::{Level, WarningOption};
        let effect = match arg {
            // The original spellings of `-Wpedantic` and `-Werror=pedantic`.
            "-pedantic" => self.front.diag.apply_level("pedantic", arg, Level::Warning),
            "-pedantic-errors" => self.front.diag.apply_error("pedantic", arg, true),
            // The diagnostics that are errors by default for C99 constraint
            // violations become warnings.
            "-fpermissive" | "-fno-permissive" => {
                self.front.diag.permissive(arg == "-fpermissive");
                Ok(WarningOption::Applied)
            }
            // The bound is the option's operand; the row's level follows
            // the `-W` grammar from there, so a later `-Wno-` still
            // silences it and `-Werror=` raises it.
            s if s.starts_with("-Wframe-larger-than=") => {
                let Some(bound) = byte_size(&s["-Wframe-larger-than=".len()..]) else {
                    return Err(ParseError::diag(format!(
                        "badc: error: `{s}` takes a byte size: \
                         -Wframe-larger-than=<n>[kB|KiB|MB|MiB|GB|GiB]"
                    )));
                };
                self.codegen.frame_larger_than = Some(bound);
                self.front
                    .diag
                    .set_level(badc::diag::Code::FRAME_LARGER_THAN, Level::Warning);
                Ok(WarningOption::Applied)
            }
            s if s.starts_with("-Wvla-larger-than=") => {
                let Some(bound) = byte_size(&s["-Wvla-larger-than=".len()..]) else {
                    return Err(ParseError::diag(format!(
                        "badc: error: `{s}` takes a byte size: \
                         -Wvla-larger-than=<n>[kB|KiB|MB|MiB|GB|GiB]"
                    )));
                };
                self.front.vla_larger_than = Some(bound);
                self.front
                    .diag
                    .set_level(badc::diag::Code::VLA_LARGER_THAN, Level::Warning);
                Ok(WarningOption::Applied)
            }
            s if s == "-Wimplicit-fallthrough"
                || s == "-Wno-implicit-fallthrough"
                || s.starts_with("-Wimplicit-fallthrough=") =>
            {
                self.fallthrough_level(s)?;
                Ok(WarningOption::Applied)
            }
            "-Wframe-larger-than" => {
                return Err(ParseError::diag(
                    "badc: error: `-Wframe-larger-than` takes a byte size: \
                     -Wframe-larger-than=<n>",
                ));
            }
            _ => self.front.diag.apply_option(arg),
        };
        match effect.map_err(|e| ParseError::diag(format!("badc: error: {e}")))? {
            WarningOption::Other => return Ok(false),
            WarningOption::Unimplemented => self.unimplemented_warnings.push(arg.to_string()),
            WarningOption::Applied => {}
        }
        Ok(true)
    }

    /// gcc's `-Wimplicit-fallthrough[=N]` is one setting, the last level
    /// winning. badc implements level 5, where only the `fallthrough`
    /// attribute annotates; levels 1 to 4 also read comments, which the
    /// preprocessor drops.
    fn fallthrough_level(&mut self, arg: &str) -> Result<(), ParseError> {
        let level = match arg {
            "-Wno-implicit-fallthrough" => 0,
            "-Wimplicit-fallthrough" => 3,
            s => match s["-Wimplicit-fallthrough=".len()..].parse::<u8>() {
                Ok(n) if n <= 5 => n,
                _ => {
                    return Err(ParseError::diag(format!(
                        "badc: error: `{s}`: the level is not between 0 and 5"
                    )));
                }
            },
        };
        let on = if level == 5 {
            badc::diag::Level::Warning
        } else {
            badc::diag::Level::Ignore
        };
        self.front
            .diag
            .set_level(badc::diag::Code::IMPLICIT_FALLTHROUGH, on);
        if (1..=4).contains(&level) {
            self.unimplemented_warnings.push(arg.to_string());
        }
        Ok(())
    }
}
