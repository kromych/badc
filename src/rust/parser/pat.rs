//! Rust pattern parsing: wildcards, bindings, `@` subpatterns, literals,
//! ranges, structs, tuple structs, tuples, slices, references, and OR-patterns.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::Parser;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;
use crate::rust::token::{FragGroup, Kw, TokenKind};

impl<'a> Parser<'a> {
    /// Parse a top-level pattern, allowing a leading `|` and `p1 | p2` OR-patterns.
    pub(crate) fn parse_pat(&mut self) -> Result<Pat, RustError> {
        let start = self.cur().span;
        self.enter_nesting(start)?;
        let res = self.parse_pat_or();
        self.leave_nesting();
        res
    }

    fn parse_pat_or(&mut self) -> Result<Pat, RustError> {
        let _ = self.eat(&TokenKind::Or);
        let first = self.parse_pat_no_or()?;
        if !self.at(&TokenKind::Or) {
            return Ok(first);
        }
        let start = first.span;
        let mut alts = vec![first];
        while self.eat(&TokenKind::Or) {
            alts.push(self.parse_pat_no_or()?);
        }
        let end = alts.last().map_or(start, |p| p.span);
        Ok(Pat {
            kind: PatKind::Or(alts),
            span: start.merge(end),
        })
    }

    pub(crate) fn parse_pat_no_or(&mut self) -> Result<Pat, RustError> {
        let start = self.cur().span;
        if self.eat(&TokenKind::FragOpen(FragGroup::Pat)) {
            let p = self.parse_pat()?;
            self.expect(&TokenKind::FragClose(FragGroup::Pat))?;
            return Ok(p);
        }
        if self.eat(&TokenKind::FragOpen(FragGroup::Expr)) {
            let p = self.parse_pat_no_or()?;
            self.expect(&TokenKind::FragClose(FragGroup::Expr))?;
            if let Some(lo_expr) = match &p.kind {
                PatKind::Lit(lp) => Some(lit_pat_to_expr(lp, p.span)),
                PatKind::Path(segs) => Some(Expr {
                    kind: ExprKind::Path {
                        segs: segs.clone(),
                        args: PathArgs::EMPTY,
                    },
                    span: p.span,
                }),
                _ => None,
            } {
                if self.eat(&TokenKind::DotDotEq) || self.eat(&TokenKind::DotDotDot) {
                    let hi = self.parse_pat_range_bound()?;
                    let span = start.merge(hi.span);
                    return Ok(Pat {
                        kind: PatKind::Range {
                            lo: Some(Box::new(lo_expr)),
                            hi: Some(Box::new(hi)),
                            inclusive: true,
                        },
                        span,
                    });
                }
                if self.eat(&TokenKind::DotDot) {
                    let (hi, end) = if self.is_pat_range_bound_start() {
                        let h = self.parse_pat_range_bound()?;
                        let sp = h.span;
                        (Some(Box::new(h)), sp)
                    } else {
                        (None, self.tokens[self.pos.saturating_sub(1)].span)
                    };
                    return Ok(Pat {
                        kind: PatKind::Range {
                            lo: Some(Box::new(lo_expr)),
                            hi,
                            inclusive: false,
                        },
                        span: start.merge(end),
                    });
                }
            }
            return Ok(p);
        }

        // Open-start range patterns: `..=hi` or `..hi`.
        if self.eat(&TokenKind::DotDotEq) || self.eat(&TokenKind::DotDotDot) {
            let hi = self.parse_pat_range_bound()?;
            let span = start.merge(hi.span);
            return Ok(Pat {
                kind: PatKind::Range {
                    lo: None,
                    hi: Some(Box::new(hi)),
                    inclusive: true,
                },
                span,
            });
        }
        if self.eat(&TokenKind::DotDot) {
            if self.is_pat_range_bound_start() {
                let hi = self.parse_pat_range_bound()?;
                let span = start.merge(hi.span);
                return Ok(Pat {
                    kind: PatKind::Range {
                        lo: None,
                        hi: Some(Box::new(hi)),
                        inclusive: false,
                    },
                    span,
                });
            }
            return Ok(Pat {
                kind: PatKind::Wildcard,
                span: start,
            });
        }

        // Wildcard `_`.
        if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "_") {
            let sp = self.bump().span;
            return Ok(Pat {
                kind: PatKind::Wildcard,
                span: sp,
            });
        }

        // Qualified path pattern: `<T as Trait>::ASSOC` or `<T>::ASSOC`.
        if self.eat_opening_angle() {
            let self_ty = self.parse_type()?;
            let mut trait_args = Vec::new();
            let trait_path = if self.eat_kw(Kw::As) {
                let wrapped_ty = self.eat(&TokenKind::FragOpen(FragGroup::Ty));
                let (segs, _) = self.parse_simple_path()?;
                if self.at(&TokenKind::ColonColon)
                    && matches!(self.peek(1).kind, TokenKind::Lt | TokenKind::Shl)
                {
                    self.bump();
                }
                if self.at_opening_angle() {
                    trait_args = self.parse_type_generic_args()?;
                }
                if wrapped_ty {
                    self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
                }
                Some(segs)
            } else {
                None
            };
            self.expect_closing_angle()?;
            self.expect(&TokenKind::ColonColon)?;
            let (mut item, mut end) = self.expect_ident()?;
            let mut cur_self_ty = self_ty;
            let mut cur_trait_path = trait_path;
            let mut cur_trait_args = trait_args;
            while self.at(&TokenKind::ColonColon)
                && matches!(self.peek(1).kind, TokenKind::Ident(_))
            {
                self.bump();
                let (next_item, nend) = self.expect_ident()?;
                let prev_as_ty = TypeExpr {
                    kind: TypeExprKind::Qualified(Box::new(QualifiedTypeExpr {
                        self_ty: Box::new(cur_self_ty),
                        trait_path: cur_trait_path,
                        trait_args: cur_trait_args,
                        assoc: item,
                        args: Vec::new(),
                    })),
                    span: start.merge(end),
                };
                cur_self_ty = prev_as_ty;
                cur_trait_path = None;
                cur_trait_args = Vec::new();
                item = next_item;
                end = nend;
            }
            let qspan = start.merge(end);
            if self.at(&TokenKind::DotDotEq)
                || self.at(&TokenKind::DotDotDot)
                || self.at(&TokenKind::DotDot)
            {
                let inclusive = self.at(&TokenKind::DotDotEq) || self.at(&TokenKind::DotDotDot);
                self.bump();
                let lo = Expr {
                    kind: ExprKind::QualifiedPath(Box::new(QualifiedPathExpr {
                        self_ty: Box::new(cur_self_ty),
                        trait_path: cur_trait_path,
                        trait_args: cur_trait_args,
                        item,
                        ty_args: Vec::new(),
                    })),
                    span: qspan,
                };
                let (hi, rend) = if self.is_pat_range_bound_start() {
                    let h = self.parse_pat_range_bound()?;
                    let sp = h.span;
                    (Some(Box::new(h)), sp)
                } else {
                    (None, self.tokens[self.pos.saturating_sub(1)].span)
                };
                return Ok(Pat {
                    kind: PatKind::Range {
                        lo: Some(Box::new(lo)),
                        hi,
                        inclusive,
                    },
                    span: qspan.merge(rend),
                });
            }
            return Ok(Pat {
                kind: PatKind::QualifiedPath(Box::new(QualifiedPathPat {
                    self_ty: Box::new(cur_self_ty),
                    trait_path: cur_trait_path,
                    trait_args: cur_trait_args,
                    item,
                })),
                span: qspan,
            });
        }

        // Reference patterns: `&pat`, `&mut pat`, `&&pat`.
        if self.eat(&TokenKind::And) {
            let mutable = self.eat_kw(Kw::Mut);
            let inner = self.parse_pat_no_or()?;
            let span = start.merge(inner.span);
            return Ok(Pat {
                kind: PatKind::Ref {
                    mutable,
                    inner: Box::new(inner),
                },
                span,
            });
        }
        if self.eat(&TokenKind::AndAnd) {
            let mutable = self.eat_kw(Kw::Mut);
            let inner = self.parse_pat_no_or()?;
            let span = start.merge(inner.span);
            let inner_ref = Pat {
                kind: PatKind::Ref {
                    mutable,
                    inner: Box::new(inner),
                },
                span,
            };
            return Ok(Pat {
                kind: PatKind::Ref {
                    mutable: false,
                    inner: Box::new(inner_ref),
                },
                span,
            });
        }

        // Binding modifiers: `ref [mut] ident [@ pat]` or `mut ident [@ pat]`.
        if self.at_kw(Kw::Ref) || self.at_kw(Kw::Mut) {
            let by_ref = self.eat_kw(Kw::Ref);
            let is_mut = self.eat_kw(Kw::Mut);
            let (name, mut end) = self.expect_ident()?;
            let subpat = if self.eat(&TokenKind::At) {
                let sub = self.parse_pat_no_or()?;
                end = sub.span;
                Some(Box::new(sub))
            } else {
                None
            };
            return Ok(Pat {
                kind: PatKind::Ident {
                    is_mut,
                    by_ref,
                    name,
                    subpat,
                },
                span: start.merge(end),
            });
        }

        // Tuple pattern `(a, b)` or grouped `(a | b)` or `(a, .., z)`.
        if self.eat(&TokenKind::LParen) {
            if self.at(&TokenKind::RParen) {
                let end = self.bump().span;
                return Ok(Pat {
                    kind: PatKind::Tuple {
                        elems: Vec::new(),
                        rest_pos: None,
                    },
                    span: start.merge(end),
                });
            }
            if self.eat(&TokenKind::DotDot) {
                let mut elems = Vec::new();
                if self.eat(&TokenKind::Comma) {
                    while !self.at(&TokenKind::RParen) && !self.at_eof() {
                        elems.push(self.parse_pat()?);
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                }
                let end = self.expect(&TokenKind::RParen)?;
                return Ok(Pat {
                    kind: PatKind::Tuple {
                        elems,
                        rest_pos: Some(0),
                    },
                    span: start.merge(end),
                });
            }
            let first = self.parse_pat()?;
            if self.eat(&TokenKind::Comma) {
                let mut elems = vec![first];
                let mut rest_pos = None;
                while !self.at(&TokenKind::RParen) && !self.at_eof() {
                    if self.eat(&TokenKind::DotDot) {
                        if rest_pos.is_none() {
                            rest_pos = Some(elems.len() as u32);
                        }
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                        continue;
                    }
                    elems.push(self.parse_pat()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let end = self.expect(&TokenKind::RParen)?;
                return Ok(Pat {
                    kind: PatKind::Tuple { elems, rest_pos },
                    span: start.merge(end),
                });
            }
            let end = self.expect(&TokenKind::RParen)?;
            return Ok(Pat {
                kind: first.kind,
                span: start.merge(end),
            });
        }

        // Slice / array pattern `[a, rest @ .., b]`.
        if self.eat(&TokenKind::LBracket) {
            let mut prefix = Vec::new();
            let mut rest: Option<Option<String>> = None;
            let mut suffix = Vec::new();
            while !self.at(&TokenKind::RBracket) && !self.at_eof() {
                if self.eat(&TokenKind::DotDot) {
                    rest = Some(None);
                } else {
                    let mut off = 0usize;
                    if self.peek(off).kind == TokenKind::Kw(Kw::Ref) {
                        off += 1;
                    }
                    if self.peek(off).kind == TokenKind::Kw(Kw::Mut) {
                        off += 1;
                    }
                    if matches!(self.peek(off).kind, TokenKind::Ident(_))
                        && self.peek(off + 1).kind == TokenKind::At
                        && self.peek(off + 2).kind == TokenKind::DotDot
                    {
                        let _ = self.eat_kw(Kw::Ref);
                        let _ = self.eat_kw(Kw::Mut);
                        let (bname, _) = self.expect_ident()?;
                        self.bump(); // `@`
                        self.bump(); // `..`
                        rest = Some(Some(bname));
                    } else {
                        let p = self.parse_pat()?;
                        if rest.is_some() {
                            suffix.push(p);
                        } else {
                            prefix.push(p);
                        }
                    }
                }
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            let end = self.expect(&TokenKind::RBracket)?;
            return Ok(Pat {
                kind: PatKind::Slice(Box::new(SlicePat {
                    prefix,
                    rest,
                    suffix,
                })),
                span: start.merge(end),
            });
        }

        // Literals and literal range patterns: `1`, `-5`, `'a'..='z'`, `0..10`, `true`, `"hi"`.
        if let Some(lit_pat) = self.try_parse_lit_pat()? {
            if self.at(&TokenKind::DotDotEq)
                || self.at(&TokenKind::DotDotDot)
                || self.at(&TokenKind::DotDot)
            {
                let inclusive = self.at(&TokenKind::DotDotEq) || self.at(&TokenKind::DotDotDot);
                self.bump();
                let lo = lit_pat_to_expr(&lit_pat, start);
                let (hi, end) = if self.is_pat_range_bound_start() {
                    let h = self.parse_pat_range_bound()?;
                    let sp = h.span;
                    (Some(Box::new(h)), sp)
                } else {
                    (None, self.tokens[self.pos.saturating_sub(1)].span)
                };
                return Ok(Pat {
                    kind: PatKind::Range {
                        lo: Some(Box::new(lo)),
                        hi,
                        inclusive,
                    },
                    span: start.merge(end),
                });
            }
            let end = self.tokens[self.pos.saturating_sub(1)].span;
            return Ok(Pat {
                kind: PatKind::Lit(Box::new(lit_pat)),
                span: start.merge(end),
            });
        }

        // Path, tuple struct, struct, range-from-const, macro call, or bare ident binding
        // (including `macro_rules!` `$t:ty` fragments like `$t::Variant(...)` or `$t { ... }`).
        if self.is_path_start() || self.at(&TokenKind::FragOpen(FragGroup::Ty)) {
            let (mut segs, mut pspan, mut pat_ty_args) =
                if self.eat(&TokenKind::FragOpen(FragGroup::Ty)) {
                    let ty = self.parse_type()?;
                    let close_sp = self.expect(&TokenKind::FragClose(FragGroup::Ty))?;
                    let TypeExprKind::Path { mut segs, args } = ty.kind else {
                        return Err(RustError::new(
                            Phase::Parse,
                            start.merge(close_sp),
                            "expected path type fragment in pattern",
                        ));
                    };
                    let mut pspan = start.merge(close_sp);
                    let mut pat_ty_args = args.into_vec();
                    while self.at(&TokenKind::ColonColon) && self.peek(1).kind != TokenKind::Lt {
                        self.bump();
                        let (seg, ssp) = self.expect_path_seg()?;
                        segs.push(seg);
                        pspan = pspan.merge(ssp);
                        pat_ty_args.clear();
                    }
                    (segs, pspan, pat_ty_args)
                } else {
                    let (segs, pspan) = self.parse_simple_path()?;
                    (segs, pspan, Vec::new())
                };
            // Optional turbofish inside patterns: `Option::<i32>::Some(x)`,
            // `Pair::<i32> { .. }`, or `Tagged::<()>::NAME`.
            let mut parent_ty_args: Vec<GenericArg> = Vec::new();
            while self.at(&TokenKind::ColonColon) && self.peek(1).kind == TokenKind::Lt {
                self.bump(); // `::`
                let gargs = self.parse_type_generic_args()?;
                let end = self.tokens[self.pos.saturating_sub(1)].span;
                pspan = pspan.merge(end);
                let mut had_more = false;
                while self.at(&TokenKind::ColonColon) && self.peek(1).kind != TokenKind::Lt {
                    self.bump();
                    let (seg, ssp) = self.expect_path_seg()?;
                    segs.push(seg);
                    pspan = pspan.merge(ssp);
                    had_more = true;
                }
                if !had_more {
                    pat_ty_args = gargs;
                } else {
                    parent_ty_args = gargs;
                }
            }

            // Pattern macro invocation `my_pat!(...)` or `path::my_pat!(...)`.
            if self.at(&TokenKind::Bang) {
                self.bump();
                let (_delim, arg_toks, grp_span) = self.parse_delim_group()?;
                let full_span = pspan.merge(grp_span);
                if self.skip_macros {
                    return Ok(Pat {
                        kind: PatKind::Wildcard,
                        span: full_span,
                    });
                }
                if let Some(def) = self.lookup_macro_path(&segs) {
                    let expanded = self.expand_user_macro(&def, &arg_toks, full_span)?;
                    let mut sub = self.sub_parser_for_macro(expanded, &def);
                    return sub.parse_pat();
                }
                let mname = segs.last().map(String::as_str).unwrap_or("");
                if let Some(expr) =
                    self.eval_builtin_macro_expr(mname, arg_toks.clone(), full_span)?
                {
                    let lit = match expr.kind {
                        ExprKind::StrLit(s) => Some(LitPat::Str(s)),
                        ExprKind::ByteStrLit(b) => Some(LitPat::ByteStr(b)),
                        ExprKind::BoolLit(b) => Some(LitPat::Bool(b)),
                        ExprKind::CharLit(c) => Some(LitPat::Char(c)),
                        ExprKind::ByteLit(b) => Some(LitPat::Byte(b)),
                        ExprKind::IntLit { value, suffix } => Some(LitPat::Int {
                            neg: false,
                            value: value.get(),
                            suffix,
                        }),
                        _ => None,
                    };
                    if let Some(lp) = lit {
                        return Ok(Pat {
                            kind: PatKind::Lit(Box::new(lp)),
                            span: full_span,
                        });
                    }
                }
                if let Some(expanded) =
                    self.try_expand_func_proc_macro(&segs, &arg_toks, full_span)?
                {
                    let mut sub = self.sub_parser_for_proc_macro(expanded);
                    return sub.parse_pat();
                }
                return Err(RustError::new(
                    Phase::Macro,
                    full_span,
                    format!("unknown macro `{}!` in pattern position", segs.join("::")),
                ));
            }

            // Range pattern starting with a constant path: `MIN..=MAX`.
            if self.at(&TokenKind::DotDotEq)
                || self.at(&TokenKind::DotDotDot)
                || self.at(&TokenKind::DotDot)
            {
                let inclusive = self.at(&TokenKind::DotDotEq) || self.at(&TokenKind::DotDotDot);
                self.bump();
                let lo = Expr {
                    kind: ExprKind::Path {
                        segs,
                        args: PathArgs::EMPTY,
                    },
                    span: pspan,
                };
                let (hi, end) = if self.is_pat_range_bound_start() {
                    let h = self.parse_pat_range_bound()?;
                    let sp = h.span;
                    (Some(Box::new(h)), sp)
                } else {
                    (None, self.tokens[self.pos.saturating_sub(1)].span)
                };
                return Ok(Pat {
                    kind: PatKind::Range {
                        lo: Some(Box::new(lo)),
                        hi,
                        inclusive,
                    },
                    span: pspan.merge(end),
                });
            }

            // Tuple struct / tuple variant pattern: `Some(x)`, `Pair(a, .., z)`.
            if self.eat(&TokenKind::LParen) {
                let mut elems = Vec::new();
                let mut rest_pos = None;
                while !self.at(&TokenKind::RParen) && !self.at_eof() {
                    if self.eat(&TokenKind::DotDot) {
                        if rest_pos.is_none() {
                            rest_pos = Some(elems.len());
                        }
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                        continue;
                    }
                    elems.push(self.parse_pat()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let end = self.expect(&TokenKind::RParen)?;
                return Ok(Pat {
                    kind: PatKind::TupleStruct(Box::new(TupleStructPat {
                        path: segs,
                        elems,
                        rest_pos,
                    })),
                    span: pspan.merge(end),
                });
            }

            // Struct / struct-variant pattern: `Point { x, y: 0, .. }`.
            if self.eat(&TokenKind::LBrace) {
                let mut fields = Vec::new();
                let mut rest = false;
                while !self.at(&TokenKind::RBrace) && !self.at_eof() {
                    let fattrs = self.parse_outer_attrs()?;
                    if self.eat(&TokenKind::DotDot) {
                        rest = true;
                        let _ = self.eat(&TokenKind::Comma);
                        break;
                    }
                    let fstart = self.cur().span;
                    let by_ref = self.eat_kw(Kw::Ref);
                    let is_mut = self.eat_kw(Kw::Mut);
                    let (fname, fspan) = if !by_ref
                        && !is_mut
                        && let TokenKind::IntLit {
                            value,
                            suffix: None,
                            ..
                        } = self.cur().kind
                    {
                        let sp = self.cur().span;
                        self.pos += 1;
                        (alloc::format!("{value}"), sp)
                    } else {
                        self.expect_ident()?
                    };
                    let pat = if !by_ref && !is_mut && self.eat(&TokenKind::Colon) {
                        self.parse_pat()?
                    } else {
                        Pat {
                            kind: PatKind::Ident {
                                is_mut,
                                by_ref,
                                name: fname.clone(),
                                subpat: None,
                            },
                            span: fstart.merge(fspan),
                        }
                    };
                    let fend = pat.span;
                    if self.cfg.attrs_enabled(&fattrs) {
                        fields.push(FieldPat {
                            name: fname,
                            pat,
                            span: fstart.merge(fend),
                        });
                    }
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let end = self.expect(&TokenKind::RBrace)?;
                return Ok(Pat {
                    kind: PatKind::Struct(Box::new(StructPat {
                        path: segs,
                        ty_args: pat_ty_args,
                        fields,
                        rest,
                    })),
                    span: pspan.merge(end),
                });
            }

            // Single identifier with optional `@ subpat`.
            if segs.len() == 1 {
                let name = segs.into_iter().next().unwrap();
                let (subpat, end) = if self.eat(&TokenKind::At) {
                    let sub = self.parse_pat_no_or()?;
                    let sp = sub.span;
                    (Some(Box::new(sub)), sp)
                } else {
                    (None, pspan)
                };
                return Ok(Pat {
                    kind: PatKind::Ident {
                        is_mut: false,
                        by_ref: false,
                        name,
                        subpat,
                    },
                    span: pspan.merge(end),
                });
            }

            if !parent_ty_args.is_empty() && segs.len() >= 2 {
                let mut parent_segs = segs;
                let item = parent_segs.pop().unwrap();
                return Ok(Pat {
                    kind: PatKind::QualifiedPath(Box::new(QualifiedPathPat {
                        self_ty: Box::new(TypeExpr {
                            kind: TypeExprKind::Path {
                                segs: parent_segs,
                                args: parent_ty_args.into(),
                            },
                            span: pspan,
                        }),
                        trait_path: None,
                        trait_args: Vec::new(),
                        item,
                    })),
                    span: pspan,
                });
            }

            return Ok(Pat {
                kind: PatKind::Path(segs),
                span: pspan,
            });
        }

        Err(RustError::new(
            Phase::Parse,
            self.cur().span,
            format!(
                "expected pattern, found `{}`",
                self.cur().kind.to_source_string()
            ),
        ))
    }

    fn try_parse_lit_pat(&mut self) -> Result<Option<LitPat>, RustError> {
        let neg = if self.at(&TokenKind::Minus)
            && matches!(
                self.peek(1).kind,
                TokenKind::IntLit { .. } | TokenKind::FloatLit { .. }
            ) {
            self.bump();
            true
        } else {
            false
        };
        let pat = match self.cur().kind.clone() {
            TokenKind::IntLit { value, suffix, .. } => {
                self.bump();
                LitPat::Int { neg, value, suffix }
            }
            TokenKind::FloatLit { value, suffix, .. } => {
                self.bump();
                LitPat::Float { neg, value, suffix }
            }
            TokenKind::Kw(Kw::True) if !neg => {
                self.bump();
                LitPat::Bool(true)
            }
            TokenKind::Kw(Kw::False) if !neg => {
                self.bump();
                LitPat::Bool(false)
            }
            TokenKind::CharLit(c) if !neg => {
                self.bump();
                LitPat::Char(c)
            }
            TokenKind::ByteLit(b) if !neg => {
                self.bump();
                LitPat::Byte(b)
            }
            TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) if !neg => {
                self.bump();
                LitPat::Str(s)
            }
            TokenKind::ByteStrLit(b) if !neg => {
                self.bump();
                LitPat::ByteStr(b)
            }
            _ => return Ok(None),
        };
        Ok(Some(pat))
    }

    fn is_pat_range_bound_start(&self) -> bool {
        matches!(
            self.cur().kind,
            TokenKind::IntLit { .. }
                | TokenKind::FloatLit { .. }
                | TokenKind::CharLit(_)
                | TokenKind::ByteLit(_)
                | TokenKind::Minus
                | TokenKind::Ident(_)
                | TokenKind::ColonColon
                | TokenKind::Kw(Kw::Super | Kw::Crate | Kw::SelfLower | Kw::SelfUpper)
                | TokenKind::FragOpen(FragGroup::Expr)
        )
    }

    fn parse_pat_range_bound(&mut self) -> Result<Expr, RustError> {
        let start = self.cur().span;
        if self.eat(&TokenKind::FragOpen(FragGroup::Expr)) {
            let e = self.parse_pat_range_bound()?;
            self.expect(&TokenKind::FragClose(FragGroup::Expr))?;
            return Ok(e);
        }
        if let Some(lp) = self.try_parse_lit_pat()? {
            let end = self.tokens[self.pos.saturating_sub(1)].span;
            return Ok(lit_pat_to_expr(&lp, start.merge(end)));
        }
        if self.is_path_start() {
            let (segs, span) = self.parse_simple_path()?;
            return Ok(Expr {
                kind: ExprKind::Path {
                    segs,
                    args: PathArgs::EMPTY,
                },
                span,
            });
        }
        Err(RustError::new(
            Phase::Parse,
            self.cur().span,
            "expected range pattern bound",
        ))
    }
}

fn lit_pat_to_expr(lp: &LitPat, span: Span) -> Expr {
    match lp {
        LitPat::Int { neg, value, suffix } => {
            let lit = Expr {
                kind: ExprKind::IntLit {
                    value: IntLitVal::new(*value),
                    suffix: *suffix,
                },
                span,
            };
            if *neg {
                Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::Neg,
                        expr: Box::new(lit),
                    },
                    span,
                }
            } else {
                lit
            }
        }
        LitPat::Float { neg, value, suffix } => {
            let lit = Expr {
                kind: ExprKind::FloatLit(Box::new(FloatLitExpr {
                    value: *value,
                    suffix: *suffix,
                    raw: String::new(),
                })),
                span,
            };
            if *neg {
                Expr {
                    kind: ExprKind::Unary {
                        op: UnaryOp::Neg,
                        expr: Box::new(lit),
                    },
                    span,
                }
            } else {
                lit
            }
        }
        LitPat::Bool(b) => Expr {
            kind: ExprKind::BoolLit(*b),
            span,
        },
        LitPat::Char(c) => Expr {
            kind: ExprKind::CharLit(*c),
            span,
        },
        LitPat::Byte(b) => Expr {
            kind: ExprKind::ByteLit(*b),
            span,
        },
        LitPat::Str(s) => Expr {
            kind: ExprKind::StrLit(s.clone()),
            span,
        },
        LitPat::ByteStr(b) => Expr {
            kind: ExprKind::ByteStrLit(b.clone()),
            span,
        },
    }
}
