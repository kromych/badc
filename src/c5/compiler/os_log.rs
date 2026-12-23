//! clang's `__builtin_os_log_format_buffer_size` and `__builtin_os_log_format`:
//! the buffer the Darwin logging functions read, laid out from a printf
//! format string and its arguments as clang lays it out.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::ast::{Expr, ExprId, MemTransferOp, UnOp};
use super::super::lexer::LexerSnapshot;
use super::super::token::Token;
use super::Compiler;
use crate::badc_codegen::diag::{Code, Diagnostic};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{
    add_ptr_level, argument_promotion, is_pointer_ty, is_struct_ty, is_vector_ty,
    unqualified_version_ty, unsigned_ty, void_ptr_ty,
};

/// An item's kind, the high nibble of its descriptor byte.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Scalar = 0,
    Count = 1,
    String = 2,
    Pointer = 3,
    Object = 4,
    WideString = 5,
    Errno = 6,
    Mask = 7,
}

/// The privacy flags, the low nibble of a descriptor byte.
const PRIVATE: u8 = 1;
const PUBLIC: u8 = 2;
const SENSITIVE: u8 = 4 | PRIVATE;

/// Where an item's bytes come from.
#[derive(Clone, Copy)]
enum Data {
    Arg(usize),
    Int(u32),
    Mask(u64),
    Nothing,
}

#[derive(Clone, Copy)]
struct Item {
    kind: Kind,
    flags: u8,
    size: u8,
    data: Data,
}

/// A precision: none, a constant, or the argument a `*` names.
#[derive(Clone, Copy)]
enum Precision {
    None,
    Const(u32),
    Arg(usize),
}

/// The digits at `*i`, consumed, as a number.
fn digits(fmt: &[u8], i: &mut usize) -> Option<u32> {
    let start = *i;
    while fmt.get(*i).is_some_and(u8::is_ascii_digit) {
        *i += 1;
    }
    let text = core::str::from_utf8(&fmt[start..*i]).ok()?;
    text.parse().ok()
}

/// The argument an `n$` at `*i` names, consumed, else `None` with `*i` kept.
fn position(fmt: &[u8], i: &mut usize) -> Option<usize> {
    let mut j = *i;
    let n = digits(fmt, &mut j).filter(|&n| n > 0)?;
    (fmt.get(j) == Some(&b'$')).then(|| {
        *i = j + 1;
        n as usize - 1
    })
}

/// The argument a `*` past `*i` takes: its own `m$`, else the next one.
fn star(fmt: &[u8], i: &mut usize, next: &mut usize) -> usize {
    position(fmt, i).unwrap_or_else(|| {
        *next += 1;
        *next - 1
    })
}

/// The privacy flags and the mask an annotation such as `{public, mask.x}`
/// gives; the strongest privacy holds, the last mask, and an unknown word
/// is a type decoration.
fn annotation(text: &[u8]) -> Result<(u8, Option<u64>), String> {
    let (mut flags, mut mask) = (0, None);
    for word in text.split(|&b| b == b',') {
        let word = word.trim_ascii();
        match word {
            b"sensitive" => flags |= SENSITIVE,
            b"private" => flags |= PRIVATE,
            b"public" => flags |= PUBLIC,
            _ => {
                let Some(name) = word.strip_prefix(b"mask.") else {
                    continue;
                };
                if name.is_empty() || name.len() > 8 {
                    return Err("an os_log mask type is 1 to 8 characters".into());
                }
                let value = (name.iter().rev()).fold(0u64, |v, &b| v << 8 | u64::from(b));
                mask = Some(value);
            }
        }
    }
    let flags = if flags & 4 != 0 {
        SENSITIVE
    } else if flags & PRIVATE != 0 {
        PRIVATE
    } else {
        flags
    };
    Ok((flags, mask))
}

/// The items of `fmt` over arguments of the promoted sizes `sizes`, as
/// clang's printf parser reads `%[n$][{annotation}][flags][width]
/// [.precision][length]conversion`. A conversion past the arguments, a `%P`
/// with no precision, or an incomplete one ends the layout; an unknown
/// conversion takes no argument. clang's format check, which only the
/// format builtin makes, rejects a `%n` there.
fn layout(fmt: &[u8], sizes: &[u8], checked: bool) -> Result<Vec<Item>, String> {
    let mut items = Vec::new();
    let (mut i, mut next) = (0, 0);
    while let Some(at) = fmt[i..].iter().position(|&b| b == b'%') {
        i += at + 1;
        let pos = position(fmt, &mut i);
        let (mut flags, mut mask) = (0, None);
        if fmt.get(i) == Some(&b'{') {
            let Some(len) = fmt[i..].iter().position(|&b| b == b'}') else {
                break;
            };
            (flags, mask) = annotation(&fmt[i + 1..i + len])?;
            i += len + 1;
        }
        while fmt.get(i).is_some_and(|b| b"-+ #0'".contains(b)) {
            i += 1;
        }
        let width = match fmt.get(i) {
            Some(b'*') => {
                i += 1;
                Some(star(fmt, &mut i, &mut next))
            }
            _ => {
                digits(fmt, &mut i);
                None
            }
        };
        let mut precision = Precision::None;
        if fmt.get(i) == Some(&b'.') {
            i += 1;
            precision = match fmt.get(i) {
                Some(b'*') => {
                    i += 1;
                    Precision::Arg(star(fmt, &mut i, &mut next))
                }
                _ => Precision::Const(digits(fmt, &mut i).unwrap_or(0)),
            };
        }
        for length in [&b"hh"[..], b"ll", b"h", b"l", b"j", b"z", b"t", b"L", b"q"] {
            if fmt[i..].starts_with(length) {
                i += length.len();
                break;
            }
        }
        let Some(&conv) = fmt.get(i) else {
            break;
        };
        i += 1;
        let kind = match conv {
            b's' => Kind::String,
            b'S' => Kind::WideString,
            b'P' => Kind::Pointer,
            b'@' => Kind::Object,
            b'm' => Kind::Errno,
            b'n' if checked => return Err("`%n` is not allowed in an os_log format".into()),
            b'd' | b'i' | b'o' | b'u' | b'x' | b'X' | b'D' | b'O' | b'U' | b'c' | b'C' | b'p'
            | b'n' => Kind::Scalar,
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A' => Kind::Scalar,
            _ => continue,
        };
        let size = |k: usize| sizes.get(k).copied();
        let arg = match kind {
            Kind::Errno => None,
            _ => Some(pos.unwrap_or_else(|| {
                next += 1;
                next - 1
            })),
        };
        let main_size = match arg.map(size) {
            None => 0,
            Some(Some(s)) => s,
            Some(None) => break,
        };
        let main = |flags| Item {
            kind,
            flags,
            size: main_size,
            data: arg.map_or(Data::Nothing, Data::Arg),
        };
        if kind == Kind::Pointer && matches!(precision, Precision::None) {
            items.push(main(0));
            break;
        }
        let referenced = [
            width,
            Some(precision).and_then(|p| match p {
                Precision::Arg(k) => Some(k),
                _ => None,
            }),
        ];
        if referenced.into_iter().flatten().any(|k| size(k).is_none()) {
            break;
        }
        if let Some(value) = mask {
            let data = Data::Mask(value);
            items.push(Item {
                kind: Kind::Mask,
                flags: 0,
                size: 8,
                data,
            });
        }
        let scalar = |k: usize, kind| Item {
            kind,
            flags: 0,
            size: sizes[k],
            data: Data::Arg(k),
        };
        if let Some(k) = width {
            items.push(scalar(k, Kind::Scalar));
        }
        let counted = matches!(kind, Kind::String | Kind::WideString | Kind::Pointer);
        match precision {
            Precision::Arg(k) if counted => items.push(scalar(k, Kind::Count)),
            Precision::Arg(k) => items.push(scalar(k, Kind::Scalar)),
            Precision::Const(n) if counted => {
                let data = Data::Int(n);
                items.push(Item {
                    kind: Kind::Count,
                    flags,
                    size: 4,
                    data,
                });
            }
            _ => {}
        }
        items.push(main(flags));
    }
    Ok(items)
}

/// The number of the size builtin's first argument after its format.
const FIRST: usize = 2;

fn buffer_size(items: &[Item]) -> i64 {
    2 + items.iter().map(|it| 2 + i64::from(it.size)).sum::<i64>()
}

/// An argument after the format: the position before it, its promoted
/// type, and what its unevaluated parse reported.
struct Arg {
    at: LexerSnapshot,
    ty: i64,
    reported: Vec<Diagnostic>,
}

/// What follows an os_log builtin's buffer.
struct Operands {
    fmt: Vec<u8>,
    args: Vec<Arg>,
    end: LexerSnapshot,
}

impl Compiler {
    /// `__builtin_os_log_format_buffer_size(fmt, ...)` past its `(`: the
    /// size of the buffer, a constant; no argument is evaluated.
    pub(super) fn os_log_buffer_size(&mut self, name: &str) -> Result<i64, C5Error> {
        let ops = self.os_log_operands(name, FIRST)?;
        let items = self.os_log_layout(&ops, false);
        self.os_log_report(&ops, &[]);
        let items = items?;
        self.next()?;
        Ok(buffer_size(&items))
    }

    /// `__builtin_os_log_format(buf, fmt, ...)` past its `(`: `buf`, filled
    /// with the summary and item count bytes and each item's descriptor,
    /// size, and bytes. As in clang, each item evaluates its argument where
    /// it is stored, after `buf`, and an argument no item names is not
    /// evaluated.
    pub(super) fn parse_os_log_format(&mut self, name: &str) -> Result<(), C5Error> {
        let uchar = unsigned_ty(Ty::Char as i64);
        let bytes = add_ptr_level(uchar);
        let buf = self.parse_builtin_value(name, 0, void_ptr_ty())?;
        let buf = self.ast_node(Expr::Cast {
            child: buf,
            to_ty: bytes,
        });
        let (mut seq, b) = self.bind_temp(buf, bytes);
        if self.lex.tk != ',' {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("too few arguments to `{name}`"),
            ));
        }
        self.next()?;
        let ops = self.os_log_operands(name, FIRST + 1)?;
        let items = self
            .os_log_layout(&ops, true)
            .inspect_err(|_| self.os_log_report(&ops, &[]))?;
        let mut evaluated = alloc::vec![false; ops.args.len()];
        let int = Ty::Int as i64;
        let mut then = |c: &mut Self, e: ExprId| {
            seq = c.ast_node(Expr::Comma {
                lhs: seq,
                rhs: e,
                ty: int,
            });
        };
        let byte_at = |c: &mut Self, at: i64| {
            let array = c.temp_ident(b.0, b.1, bytes);
            let idx = c.ast_node(Expr::IntLit {
                val: at,
                ty: Ty::Long as i64,
            });
            c.ast_node(Expr::Index {
                array,
                idx,
                ty: uchar,
            })
        };
        let store = |c: &mut Self, at: i64, v: u8| {
            let lhs = byte_at(c, at);
            let rhs = c.ast_node(Expr::IntLit {
                val: i64::from(v),
                ty: uchar,
            });
            c.ast_node(Expr::Assign {
                lhs,
                rhs,
                ty: uchar,
            })
        };
        let private = items.iter().any(|it| it.flags & PRIVATE != 0);
        let scalar = items.iter().all(|it| it.kind == Kind::Scalar);
        let summary = u8::from(private) | u8::from(!scalar) << 1;
        for (at, v) in [(0, summary), (1, items.len() as u8)] {
            let e = store(self, at, v);
            then(self, e);
        }
        let mut at = 2;
        for item in &items {
            let descriptor = (item.kind as u8) << 4 | item.flags;
            for (k, v) in [(at, descriptor), (at + 1, item.size)] {
                let e = store(self, k, v);
                then(self, e);
            }
            let value = match item.data {
                Data::Nothing => None,
                Data::Int(n) => Some(u64::from(n)),
                Data::Mask(m) => Some(m),
                Data::Arg(k) => {
                    let ty = ops.args[k].ty;
                    self.restore_lex(ops.args[k].at.clone());
                    let mark = self.sink.mark();
                    self.next()?;
                    let v = self.parse_builtin_value(name, k + FIRST, ty)?;
                    if core::mem::replace(&mut evaluated[k], true) {
                        self.sink.rollback(mark);
                    }
                    let (set, t) = self.bind_temp(v, ty);
                    then(self, set);
                    let dst = byte_at(self, at + 2);
                    let dst = self.ast_node(Expr::Unary {
                        op: UnOp::AddrOf,
                        child: dst,
                        ty: bytes,
                    });
                    let src = self.temp_ident(t.0, t.1, ty);
                    let src_ty = add_ptr_level(ty);
                    let src = self.ast_node(Expr::Unary {
                        op: UnOp::AddrOf,
                        child: src,
                        ty: src_ty,
                    });
                    let (dst, src) = (
                        self.ast_cast(dst, void_ptr_ty()),
                        self.ast_cast(src, void_ptr_ty()),
                    );
                    let size = i64::from(item.size);
                    let op = MemTransferOp::Copy;
                    let copy = Expr::MemTransfer {
                        op,
                        dst,
                        src,
                        size,
                        align: 1,
                        ty: void_ptr_ty(),
                    };
                    let e = self.ast_node(copy);
                    then(self, e);
                    None
                }
            };
            for k in 0..value.map_or(0, |_| item.size) {
                let byte = (value.unwrap_or(0) >> (8 * k)) as u8;
                let e = store(self, at + 2 + i64::from(k), byte);
                then(self, e);
            }
            at += 2 + i64::from(item.size);
        }
        self.os_log_report(&ops, &evaluated);
        self.restore_lex(ops.end);
        self.next()?;
        let value = self.temp_ident(b.0, b.1, bytes);
        let value = self.ast_cast(value, void_ptr_ty());
        let node = self.ast_node(Expr::Comma {
            lhs: seq,
            rhs: value,
            ty: void_ptr_ty(),
        });
        self.mark_emit_other();
        self.drop_operand_array_decay();
        self.ast_acc = Some(node);
        self.ty = void_ptr_ty();
        Ok(())
    }

    /// Report what the unevaluated parse of each argument of `ops` not in
    /// `evaluated` reported, its evaluated parse not having reported it.
    fn os_log_report(&mut self, ops: &Operands, evaluated: &[bool]) {
        for (k, arg) in ops.args.iter().enumerate() {
            if !evaluated.get(k).copied().unwrap_or(false) {
                arg.reported
                    .iter()
                    .for_each(|d| self.sink.record(d.clone()));
            }
        }
    }

    /// The layout of `ops`, its errors at the format.
    fn os_log_layout(&self, ops: &Operands, checked: bool) -> Result<Vec<Item>, C5Error> {
        let sizes: Vec<u8> = (ops.args.iter())
            .map(|a| self.size_of_type(a.ty).min(255) as u8)
            .collect();
        layout(&ops.fmt, &sizes, checked)
            .map_err(|text| self.compile_err(Code::INVALID_ARGUMENTS, text))
    }

    /// The format literal at the cursor and the arguments after it, parsed
    /// unevaluated, up to the closing `)`, which stays current.
    fn os_log_operands(&mut self, name: &str, first: usize) -> Result<Operands, C5Error> {
        if self.lex.tk != '"' {
            let text = format!("the format of `{name}` is a string literal");
            return Err(self.compile_err(Code::INVALID_ARGUMENTS, text));
        }
        let start = self.lex.ival as usize;
        while self.lex.tk == '"' {
            self.next()?;
        }
        let mut fmt = self.data[start..].to_vec();
        self.truncate_data(start);
        while fmt.last() == Some(&0) {
            fmt.pop();
        }
        let mut args = Vec::new();
        while self.lex.tk == ',' {
            let at = self.lex.snapshot();
            let mark = self.sink.mark();
            self.next()?;
            let (ty, function) = self.discard_operand(
                |c| c.expr(Token::Assign as i64),
                |c| (c.ty, c.ast_acc.and_then(|id| c.expr_fn(id)).is_some()),
            )?;
            self.reject_void_value(ty)?;
            let ty = unqualified_version_ty(ty);
            let ty = if function {
                void_ptr_ty()
            } else {
                argument_promotion(ty).unwrap_or(ty)
            };
            if is_struct_ty(ty) && !is_pointer_ty(ty) && !is_vector_ty(&self.structs, ty) {
                let text = format!(
                    "argument {} of `{name}` is not a scalar",
                    args.len() + first
                );
                return Err(self.compile_err(Code::INVALID_ARGUMENTS, text));
            }
            let reported = self.sink.diagnostics()[mark.0..].to_vec();
            self.sink.rollback(mark);
            args.push(Arg { at, ty, reported });
        }
        if self.lex.tk != ')' {
            return Err(self.compile_err(Code::SYNTAX, format!("`)` expected to close `{name}`")));
        }
        self.truncate_data(start);
        Ok(Operands {
            fmt,
            args,
            end: self.lex.snapshot(),
        })
    }
}
