//! The arguments of `asm!`, `naked_asm!`, and `global_asm!`.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::Parser;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::token::{Kw, Token, TokenKind};

impl Parser<'_> {
    /// The arguments of `asm!`, or of the macro `fixed`, whose code cannot depend on registers.
    pub(super) fn parse_asm(
        &self,
        args: Vec<Token>,
        fixed: Option<&str>,
    ) -> Result<InlineAsmExpr, RustError> {
        let mut sub = self.sub_parser(args);
        let (mut asm, mut disabled) = (InlineAsmExpr::default(), InlineAsmExpr::default());
        let mut has_operands = false;
        while !sub.at_eof() {
            let first = sub.cursor.mark();
            let attrs = sub.parse_outer_attrs()?;
            let is_there = sub.is_enabled(&attrs)?;
            let into = match is_there {
                true => &mut asm,
                false => &mut disabled,
            };
            has_operands |= sub.at_asm_operand();
            sub.parse_configured(first, is_there, |p| {
                if has_operands {
                    return p.parse_asm_operand(into, fixed).map(Some);
                }
                let template = p.parse_expr()?;
                let ExprKind::StrLit(text) = template.kind else {
                    let message = "asm template must be a string literal";
                    return Err(RustError::new(Phase::Macro, template.span, message));
                };
                into.templates.push(text);
                Ok(Some(()))
            })?;
            if !sub.eat(&TokenKind::Comma) {
                break;
            }
        }
        if !sub.at_eof() {
            sub.expect(&TokenKind::Comma)?;
        }
        Ok(asm)
    }

    /// The arguments of `name!`, which is `naked_asm` or `global_asm`.
    pub(super) fn parse_fixed_asm(
        &self,
        name: &str,
        args: Vec<Token>,
        span: Span,
    ) -> Result<Box<NakedAsmExpr>, RustError> {
        let asm = self.parse_asm(args, Some(name))?;
        Ok(Box::new(NakedAsmExpr {
            templates: asm.templates,
            operands: asm.operands,
            options: asm.options,
            span,
        }))
    }

    /// Whether what follows is not a template string.
    fn at_asm_operand(&self) -> bool {
        let next = &self.peek(1).kind;
        match &self.cur().kind {
            TokenKind::Kw(Kw::In | Kw::Const) => true,
            TokenKind::Ident(_) if *next == TokenKind::Eq => true,
            TokenKind::Ident(word) => match word.as_str() {
                "out" | "lateout" | "inout" | "inlateout" | "options" | "clobber_abi" => {
                    *next == TokenKind::LParen
                }
                "label" => *next == TokenKind::LBrace,
                "sym" => *next != TokenKind::Bang,
                _ => false,
            },
            _ => false,
        }
    }

    fn asm_error<T>(&self, expected: &str) -> Result<T, RustError> {
        let found = self.cur().kind.to_source_string();
        let message = format!("expected {expected}, found `{found}`");
        Err(RustError::new(Phase::Macro, self.cur().span, message))
    }

    /// A word that is a keyword only in these macros, or the name of an operand.
    fn asm_word(&self) -> Option<String> {
        match &self.cur().kind {
            TokenKind::Ident(word) => Some(word.clone()),
            _ => None,
        }
    }

    fn parse_asm_operand(
        &mut self,
        asm: &mut InlineAsmExpr,
        fixed: Option<&str>,
    ) -> Result<(), RustError> {
        const EXPECTED: &str = "an operand, `clobber_abi`, or `options`";
        let start = self.cur().span;
        let mut name = None;
        if self.peek(1).kind == TokenKind::Eq {
            name = self.asm_word();
            self.cursor.skip(2);
        }
        let word = match self.cur().kind {
            TokenKind::Kw(Kw::In) => String::from("in"),
            TokenKind::Kw(Kw::Const) => String::from("const"),
            _ => match self.asm_word() {
                Some(word) => word,
                None => return self.asm_error(EXPECTED),
            },
        };
        if let Some(fixed) = fixed
            && !matches!(word.as_str(), "const" | "sym" | "options")
        {
            // The code is all of a function or a file (Reference, `asm.operand-type`).
            let message = match word.as_str() {
                "clobber_abi" => format!("`clobber_abi` cannot be used with `{fixed}!`"),
                word => format!("the `{word}` operand cannot be used with `{fixed}!`"),
            };
            return Err(RustError::new(Phase::Macro, self.cur().span, message));
        }
        let kind = match word.as_str() {
            "options" if name.is_none() => {
                self.advance();
                return self.parse_asm_options(&mut asm.options, fixed);
            }
            "clobber_abi" if name.is_none() => {
                self.advance();
                self.expect(&TokenKind::LParen)?;
                while !self.eat(&TokenKind::RParen) {
                    let abi = self.parse_expr()?;
                    let ExprKind::StrLit(text) = abi.kind else {
                        let message = "expected the name of an ABI in a string literal";
                        return Err(RustError::new(Phase::Macro, abi.span, message));
                    };
                    asm.clobber_abis.push(text);
                    if !self.at(&TokenKind::RParen) {
                        self.expect(&TokenKind::Comma)?;
                    }
                }
                return Ok(());
            }
            "in" => {
                self.advance();
                let reg = self.parse_asm_reg()?;
                let expr = Box::new(self.parse_expr()?);
                AsmOperandKind::In { reg, expr }
            }
            "out" | "lateout" => {
                self.advance();
                AsmOperandKind::Out {
                    late: word == "lateout",
                    reg: self.parse_asm_reg()?,
                    expr: self.parse_asm_output()?,
                }
            }
            "inout" | "inlateout" => {
                self.advance();
                let reg = self.parse_asm_reg()?;
                let in_expr = Box::new(self.parse_expr()?);
                let output = match self.eat(&TokenKind::FatArrow) {
                    true => match self.parse_asm_output()? {
                        Some(e) => AsmOutput::Place(e),
                        None => AsmOutput::Discarded,
                    },
                    false => AsmOutput::Same,
                };
                AsmOperandKind::InOut {
                    reg,
                    late: word == "inlateout",
                    in_expr,
                    output,
                }
            }
            "const" => {
                self.advance();
                AsmOperandKind::Const(Box::new(self.parse_expr()?))
            }
            "sym" => {
                self.advance();
                let path = self.parse_expr()?;
                if !matches!(
                    path.kind,
                    ExprKind::Path { .. } | ExprKind::QualifiedPath(_)
                ) {
                    let message = "expected a path for argument to `sym`";
                    return Err(RustError::new(Phase::Macro, path.span, message));
                }
                AsmOperandKind::Sym(Box::new(path))
            }
            "label" => {
                self.advance();
                AsmOperandKind::Label(self.parse_block()?)
            }
            _ => return self.asm_error(EXPECTED),
        };
        let span = start.merge(self.prev_span());
        asm.operands.push(AsmOperandSpec { name, kind, span });
        Ok(())
    }

    /// `(class)` or `("register")`
    fn parse_asm_reg(&mut self) -> Result<String, RustError> {
        self.expect(&TokenKind::LParen)?;
        let reg = match self.asm_word() {
            Some(class) => {
                self.advance();
                class
            }
            None => {
                let reg = self.parse_expr()?;
                let ExprKind::StrLit(name) = reg.kind else {
                    let message = "expected register class or explicit register";
                    return Err(RustError::new(Phase::Macro, reg.span, message));
                };
                name
            }
        };
        self.expect(&TokenKind::RParen)?;
        Ok(reg)
    }

    /// The place of an output; `_` discards it.
    fn parse_asm_output(&mut self) -> Result<Option<Box<Expr>>, RustError> {
        if self.asm_word().as_deref() == Some("_") {
            self.advance();
            return Ok(None);
        }
        Ok(Some(Box::new(self.parse_expr()?)))
    }

    fn parse_asm_options(
        &mut self,
        options: &mut AsmOptions,
        fixed: Option<&str>,
    ) -> Result<(), RustError> {
        self.expect(&TokenKind::LParen)?;
        while !self.eat(&TokenKind::RParen) {
            let word = self.asm_word();
            if let (Some(fixed), Some(word)) = (fixed, &word)
                && !matches!(word.as_str(), "att_syntax" | "raw")
            {
                // They say something about the code around it (Reference, `asm.options`).
                let message = format!("the `{word}` option cannot be used with `{fixed}!`");
                return Err(RustError::new(Phase::Macro, self.cur().span, message));
            }
            match word.as_deref() {
                Some("pure") => options.pure_asm = true,
                Some("nomem") => options.nomem = true,
                Some("readonly") => options.readonly = true,
                Some("preserves_flags") => options.preserves_flags = true,
                Some("noreturn") => options.noreturn = true,
                Some("nostack") => options.nostack = true,
                Some("att_syntax") => options.att_syntax = true,
                Some("raw") => options.raw = true,
                Some("may_unwind") => {}
                _ => return self.asm_error("an option of the assembly"),
            }
            self.advance();
            if !self.at(&TokenKind::RParen) {
                self.expect(&TokenKind::Comma)?;
            }
        }
        Ok(())
    }
}
