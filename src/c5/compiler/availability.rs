//! The `availability` attribute of clang and Darwin GCC, checked on the
//! target's platform against the deployment target as clang checks it.

use super::Compiler;
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::symbol::Disuse;
use crate::badc_codegen::target::BinaryFormat;
use crate::c5::token::Token;
use alloc::format;
use alloc::string::String;

/// A version as written, `10.15.4` or `10_15`: up to three numbers.
fn version(text: &str) -> Option<[u32; 3]> {
    let mut v = [0u32; 3];
    let mut parts = text.trim_end_matches(['.', '_']).split(['.', '_']);
    for slot in &mut v {
        match parts.next() {
            Some(p) => *slot = p.parse().ok()?,
            None => break,
        }
    }
    parts.next().is_none().then_some(v)
}

/// A version clause: the version and its spelling with dots.
type Clause = Option<([u32; 3], String)>;

impl Compiler {
    /// `availability(platform, clause, ...)`, at its `(`.
    pub(super) fn parse_availability(&mut self) -> Result<(), C5Error> {
        self.next()?;
        if self.lex.tk != Token::Id {
            let text = "`availability` takes a platform name first";
            return Err(self.compile_err(Code::INVALID_DECLARATION, text));
        }
        let platform = self.symbols[self.lex.curr_id_idx].name.clone();
        let mine = self.target.binary_format() == BinaryFormat::MachO
            && matches!(platform.as_str(), "macos" | "macosx");
        self.next()?;
        let (mut introduced, mut deprecated, mut obsoleted): (Clause, Clause, Clause) =
            (None, None, None);
        let (mut unavailable, mut strict, mut message) = (false, false, String::new());
        while self.lex.tk == ',' {
            self.next()?;
            let clause = match self.lex.tk == Token::Id {
                true => self.symbols[self.lex.curr_id_idx].name.clone(),
                false => String::new(),
            };
            self.next()?;
            match clause.as_str() {
                "unavailable" => unavailable = true,
                "strict" => strict = true,
                "introduced" | "deprecated" | "obsoleted" => {
                    let parsed = self.availability_version(&clause)?;
                    *match clause.as_str() {
                        "introduced" => &mut introduced,
                        "deprecated" => &mut deprecated,
                        _ => &mut obsoleted,
                    } = Some(parsed);
                }
                "message" | "replacement" | "environment" => {
                    self.availability_assign(&clause)?;
                    self.next()?;
                    if clause == "environment" && self.lex.tk == Token::Id {
                        self.next()?;
                    } else {
                        let text = self.parse_attribute_string_operand(&clause)?;
                        if clause == "message" {
                            message = text;
                        }
                    }
                }
                _ => {
                    let text = format!("`{clause}` is not an `availability` clause");
                    return Err(self.compile_err(Code::INVALID_DECLARATION, text));
                }
            }
        }
        if self.lex.tk != ')' {
            let text = "`)` expected after `availability` operands";
            return Err(self.compile_err(Code::SYNTAX, text));
        }
        self.next()?;
        if !mine {
            return Ok(());
        }
        let min = [
            self.macos_min >> 16,
            (self.macos_min >> 8) & 0xff,
            self.macos_min & 0xff,
        ];
        let tail = match message.is_empty() {
            true => String::new(),
            false => format!(" - {message}"),
        };
        let at_or_below = |c: &Clause| c.as_ref().filter(|(v, _)| *v <= min).map(|c| c.1.clone());
        let why = if unavailable {
            Some(format!("not available on macOS{tail}"))
        } else if let Some(v) = at_or_below(&obsoleted) {
            Some(format!("obsoleted in macOS {v}{tail}"))
        } else if let Some((_, v)) = introduced.filter(|(v, _)| strict && *v > min) {
            Some(format!("introduced in macOS {v}{tail}"))
        } else {
            None
        };
        let why = match why {
            Some(why) => Disuse {
                unavailable: true,
                message: why.into(),
            },
            None => match at_or_below(&deprecated) {
                Some(v) => Disuse {
                    unavailable: false,
                    message: format!("first deprecated in macOS {v}{tail}").into(),
                },
                None => return Ok(()),
            },
        };
        self.note_disuse(why);
        Ok(())
    }

    /// The `= version` of the clause `clause`, past its name.
    fn availability_version(&mut self, clause: &str) -> Result<([u32; 3], String), C5Error> {
        self.availability_assign(clause)?;
        let text = self.lex.take_version().unwrap_or_default();
        let Some(v) = version(&text) else {
            let text = format!("`{clause}` takes a version, as `10.15` or `10.15.4`");
            return Err(self.compile_err(Code::INVALID_DECLARATION, text));
        };
        self.next()?;
        Ok((v, text.trim_end_matches(['.', '_']).replace('_', ".")))
    }

    /// Whether the current token is the `=` after the clause `clause`.
    fn availability_assign(&self, clause: &str) -> Result<(), C5Error> {
        match self.lex.tk == Token::Assign {
            true => Ok(()),
            false => Err(self.compile_err(Code::SYNTAX, format!("`=` expected after `{clause}`"))),
        }
    }
}
