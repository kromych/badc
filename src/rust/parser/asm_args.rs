//! The arguments of inline assembly as a whole: the rules for them (Reference, `asm.ts-args` and
//! `asm.options`), and the template.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::{SourceMap, Span};

type Checked<T> = Result<T, RustError>;

fn fail<T>(span: Span, message: impl Into<String>) -> Checked<T> {
    Err(RustError::new(Phase::Macro, span, message.into()))
}

/// The arguments of one invocation.
#[derive(Default)]
pub(super) struct AsmArgs {
    /// The strings of the template.
    pub texts: Vec<(String, Span)>,
    pub operands: Vec<AsmOperandSpec>,
    pub clobber_abis: Vec<String>,
    pub options: AsmOptions,
    /// The first `options(...)`.
    pub options_at: Option<Span>,
}

/// What stands between the braces of a placeholder, and what follows it.
struct Placeholder<'s> {
    /// The name or the number of an operand, or nothing for the next one.
    operand: &'s str,
    modifier: &'s str,
    rest: &'s str,
}

impl<'s> Placeholder<'s> {
    /// Parses what follows an opening brace. An error has the text that is wrong.
    fn parse(source: &'s str) -> Result<Self, (&'s str, String)> {
        let word = |rest: &'s str| {
            let is_number = rest.starts_with(|c: char| c.is_ascii_digit());
            let ends = |c: char| match is_number {
                true => !c.is_ascii_digit(),
                false => !c.is_alphanumeric() && c != '_',
            };
            rest.split_at(rest.find(ends).unwrap_or(rest.len()))
        };
        let (operand, mut rest) = word(source.trim_start());
        if operand == "r" && rest.starts_with('#') {
            return Err((operand, "raw identifiers are not supported".into()));
        }
        rest = rest.trim_start();
        let mut modifier = "";
        if let Some(after) = rest.strip_prefix(':') {
            (modifier, rest) = word(after);
            rest = rest.trim_start();
        }
        match rest.chars().next() {
            Some('}') => Ok(Self {
                operand,
                modifier,
                rest: &rest[1..],
            }),
            Some(c) => {
                let found = &rest[..c.len_utf8()];
                Err((found, format!("expected `}}`, found `{c}`")))
            }
            None => Err((rest, "expected `}` but string was terminated".into())),
        }
    }
}

impl AsmOperandSpec {
    fn is_explicit(&self) -> bool {
        matches!(self.kind.reg(), Some(AsmReg::Named(_)))
    }

    /// Whether a placeholder refers to it by its number.
    fn is_positional(&self) -> bool {
        self.name.is_none() && !self.is_explicit()
    }

    fn is_output(&self) -> bool {
        matches!(
            self.kind,
            AsmOperandKind::Out { .. } | AsmOperandKind::InOut { .. }
        )
    }

    /// Whether it is an output with a value that something gets.
    fn is_kept(&self) -> bool {
        match &self.kind {
            AsmOperandKind::Out { expr, .. } => expr.is_some(),
            AsmOperandKind::InOut { output, .. } => !matches!(output, AsmOutput::Discarded),
            _ => false,
        }
    }
}

impl AsmArgs {
    /// The template, with the operands in place of the placeholders.
    pub fn template(&self, sources: &SourceMap) -> Checked<Vec<AsmPiece>> {
        self.check_names()?;
        self.check_options()?;
        let operands = &self.operands;
        let mut template = Template {
            operands,
            sources,
            next: 0,
            is_used: vec![false; operands.len()],
            pieces: Vec::new(),
            text: String::new(),
        };
        for (i, (source, span)) in self.texts.iter().enumerate() {
            if i > 0 {
                template.text.push('\n');
            }
            match self.options.raw {
                true => template.text.push_str(source),
                false => template.literal(source, *span)?,
            }
        }
        template.finish()
    }

    /// The rules for the names and the order of the operands.
    fn check_names(&self) -> Checked<()> {
        for (i, o) in self.operands.iter().enumerate() {
            let before = &self.operands[..i];
            if let Some(name) = &o.name {
                if o.is_explicit() {
                    return fail(o.span, "explicit register arguments cannot have names");
                }
                if before.iter().any(|b| b.name.as_ref() == Some(name)) {
                    return fail(o.span, format!("duplicate argument named `{name}`"));
                }
            } else if o.is_positional() && !before.iter().all(AsmOperandSpec::is_positional) {
                let message = "positional arguments cannot follow named arguments or explicit \
                               register arguments";
                return fail(o.span, message);
            }
        }
        Ok(())
    }

    /// Whether the options fit together, and the operands to them.
    fn check_options(&self) -> Checked<()> {
        let (options, operands) = (&self.options, &self.operands);
        let kept = operands.iter().find(|o| o.is_kept());
        let mut labels = (operands.iter()).filter(|o| matches!(o.kind, AsmOperandKind::Label(_)));
        let label = labels.next();
        if let Some(at) = self.options_at {
            let wrong = match () {
                _ if options.nomem && options.readonly => {
                    "the `nomem` and `readonly` options are mutually exclusive"
                }
                _ if options.pure_asm && options.noreturn => {
                    "the `pure` and `noreturn` options are mutually exclusive"
                }
                _ if options.pure_asm && !options.nomem && !options.readonly => {
                    "the `pure` option must be combined with either `nomem` or `readonly`"
                }
                _ if options.pure_asm && kept.is_none() => {
                    "asm with the `pure` option must have at least one output"
                }
                _ => "",
            };
            if !wrong.is_empty() {
                return fail(at, wrong);
            }
        }
        let output = operands.iter().find(|o| o.is_output());
        if let (true, None, Some(output)) = (options.noreturn, label, output) {
            let message = "asm outputs are not allowed with the `noreturn` option";
            return fail(output.span, message);
        }
        if let (Some(label), Some(_)) = (label, kept) {
            let message = "using both label and output operands for inline assembly is unstable";
            return fail(label.span, message);
        }
        let mut in_class = operands
            .iter()
            .filter(|o| o.is_output() && !o.is_explicit());
        if let (false, Some(o)) = (self.clobber_abis.is_empty(), in_class.next()) {
            let message = "asm with `clobber_abi` must specify explicit registers for outputs";
            return fail(o.span, message);
        }
        Ok(())
    }
}

/// The part of a template that is parsed.
struct Template<'a> {
    operands: &'a [AsmOperandSpec],
    sources: &'a SourceMap,
    /// The operand for the next placeholder that names none.
    next: usize,
    is_used: Vec<bool>,
    pieces: Vec<AsmPiece>,
    text: String,
}

impl Template<'_> {
    fn literal(&mut self, source: &str, span: Span) -> Checked<()> {
        let sources = self.sources;
        let place = |part: &str| {
            let offset = part.as_ptr() as usize - source.as_ptr() as usize;
            sources.in_literal(span, offset, part)
        };
        let mut rest = source;
        while let Some(at) = rest.find(['{', '}']) {
            self.text.push_str(&rest[..at]);
            let whole = &rest[at..];
            let (brace, after) = whole.split_at(1);
            if let Some(after) = after.strip_prefix(brace) {
                self.text.push_str(brace);
                rest = after;
                continue;
            }
            const INVALID: &str = "invalid asm template string";
            if brace == "}" {
                return fail(place(brace), format!("{INVALID}: unmatched `}}` found"));
            }
            let found = match Placeholder::parse(after) {
                Ok(found) => found,
                Err((part, what)) => return fail(place(part), format!("{INVALID}: {what}")),
            };
            rest = found.rest;
            let whole = place(&whole[..whole.len() - rest.len()]);
            let index = self.operand(found.operand);
            let index = index.or_else(|message| match found.operand {
                name if name.starts_with(|c: char| !c.is_ascii_digit()) => {
                    fail(place(name), message)
                }
                _ => fail(whole, message),
            })?;
            let mut modifiers = found.modifier.chars();
            let modifier = modifiers.next();
            if modifiers.next().is_some() {
                let message = "asm template modifier must be a single character";
                return fail(place(found.modifier), message);
            }
            let not_in_register = match &self.operands[index].kind {
                AsmOperandKind::Const(_) => Some("const"),
                AsmOperandKind::Sym(_) => Some("sym"),
                AsmOperandKind::Label(_) => Some("label"),
                _ => None,
            };
            if let (Some(kind), Some(_)) = (not_in_register, modifier) {
                let message = "asm template modifiers are not allowed for";
                return fail(whole, format!("{message} `{kind}` arguments"));
            }
            self.is_used[index] = true;
            self.pieces
                .push(AsmPiece::Text(core::mem::take(&mut self.text)));
            self.pieces.push(AsmPiece::Operand {
                index,
                modifier,
                span: whole,
            });
        }
        self.text.push_str(rest);
        Ok(())
    }

    /// The operand that a placeholder names, or what is wrong.
    fn operand(&mut self, name: &str) -> Result<usize, String> {
        let is_positional = |o: &&AsmOperandSpec| o.is_positional();
        let count = self.operands.iter().take_while(is_positional).count();
        let number = match name {
            "" => {
                self.next += 1;
                (self.next - 1).to_string()
            }
            _ if name.starts_with(|c: char| c.is_ascii_digit()) => name.into(),
            _ => {
                let mut names = self.operands.iter().map(|o| o.name.as_deref());
                let found = names.position(|n| n == Some(name));
                return found.ok_or_else(|| format!("there is no argument named `{name}`"));
            }
        };
        let index = number.parse().ok().filter(|&n| n < count);
        index.ok_or_else(|| format!("invalid reference to argument at index {number}"))
    }

    fn finish(mut self) -> Checked<Vec<AsmPiece>> {
        self.pieces.push(AsmPiece::Text(self.text));
        let operands = self.operands.iter().zip(self.is_used);
        let mut unused = operands.filter(|(o, is_used)| !is_used && !o.is_explicit());
        let Some((o, _)) = unused.next() else {
            return Ok(self.pieces);
        };
        let message = match unused.next() {
            Some(_) => "multiple unused asm arguments",
            None if o.name.is_some() => "named argument never used",
            None => "argument never used",
        };
        fail(o.span, message)
    }
}
