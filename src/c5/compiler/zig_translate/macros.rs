//! Macros as Zig declarations: an object-like macro whose body is a C
//! expression becomes a constant, one naming a mutable object an inline
//! function, anything else a `@compileError` naming why.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::expr::E;
use super::{Tr, builtin_typedef, names};
use crate::c5::preprocessor::MacroDef;
use crate::hash::HashSet;

/// A token of a macro body.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Tok {
    Ident(String),
    Keyword(String),
    Num(String),
    Char(String),
    Str(String),
    Punct(&'static str),
    /// A function-like macro's parameter, by position.
    Param(usize),
    /// `#` and the parameter it spells as a string.
    Stringify,
}

impl Tok {
    /// How a diagnostic names the token.
    fn symbol(&self) -> String {
        match self {
            Tok::Ident(_) => "an identifier".to_string(),
            Tok::Num(_) => "a number".to_string(),
            Tok::Char(_) => "a character literal".to_string(),
            Tok::Str(_) => "a string literal".to_string(),
            Tok::Keyword(k) => k.clone(),
            Tok::Punct(p) => p.to_string(),
            Tok::Param(_) | Tok::Stringify => String::new(),
        }
    }
}

/// The C keywords and the GNU ones a GNU C17 front end reserves.
const KEYWORDS: &[&str] = &[
    "auto",
    "break",
    "case",
    "char",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extern",
    "float",
    "for",
    "goto",
    "if",
    "int",
    "long",
    "register",
    "return",
    "short",
    "signed",
    "__signed",
    "__signed__",
    "sizeof",
    "static",
    "struct",
    "switch",
    "typedef",
    "union",
    "unsigned",
    "void",
    "volatile",
    "while",
    "__typeof__",
    "__typeof",
    "_Bool",
    "_Complex",
    "_Imaginary",
    "inline",
    "restrict",
    "_Alignas",
    "_Alignof",
    "_Atomic",
    "_Generic",
    "_Noreturn",
    "_Static_assert",
    "_Thread_local",
    "_BitInt",
    "typeof",
    "_Float16",
    "__func__",
    "__FUNCTION__",
    "__PRETTY_FUNCTION__",
    "__auto_type",
    "__const",
    "__const__",
    "__inline",
    "__inline__",
    "__volatile",
    "__volatile__",
    "__restrict",
    "__restrict__",
    "__alignof",
    "__alignof__",
    "__attribute",
    "__attribute__",
    "__extension__",
    "asm",
    "__asm",
    "__asm__",
    "__float128",
    "__int128",
    "__imag",
    "__imag__",
    "__real",
    "__real__",
    "__thread",
    "__fp16",
    "__bf16",
    "_Nonnull",
    "_Nullable",
    "_Nullable_result",
    "_Null_unspecified",
];

/// The punctuators, longest first.
const PUNCTS: &[&str] = &[
    "...", "<<=", ">>=", "->", "++", "--", "<<", ">>", "<=", ">=", "==", "!=", "&&", "||", "*=",
    "/=", "%=", "+=", "-=", "&=", "^=", "|=", "##", "(", ")", "[", "]", "{", "}", ".", "&", "*",
    "+", "-", "~", "!", "/", "%", "<", ">", "^", "|", "?", ":", ";", "=", ",", "#",
];

/// The `__builtin_*` names `__builtin` (`std.zig.c_translation.builtins`)
/// implements, and their names there.
const BUILTINS: &[(&str, &str)] = &[
    ("__builtin_abs", "abs"),
    ("__builtin_add_overflow", "add_overflow"),
    ("__builtin_assume", "assume"),
    ("__builtin_bswap16", "bswap16"),
    ("__builtin_bswap32", "bswap32"),
    ("__builtin_bswap64", "bswap64"),
    ("__builtin_ceilf", "ceilf"),
    ("__builtin_ceil", "ceil"),
    ("__builtin_clz", "clz"),
    ("__builtin_constant_p", "constant_p"),
    ("__builtin_cosf", "cosf"),
    ("__builtin_cos", "cos"),
    ("__builtin_ctz", "ctz"),
    ("__builtin_exp2f", "exp2f"),
    ("__builtin_exp2", "exp2"),
    ("__builtin_expf", "expf"),
    ("__builtin_exp", "exp"),
    ("__builtin_expect", "expect"),
    ("__builtin_fabsf", "fabsf"),
    ("__builtin_fabs", "fabs"),
    ("__builtin_floorf", "floorf"),
    ("__builtin_floor", "floor"),
    ("__builtin_elementwise_clzg", "elementwise_clzg"),
    ("__builtin_elementwise_ctzg", "elementwise_ctzg"),
    ("__builtin_elementwise_fshl", "elementwise_fshl"),
    ("__builtin_elementwise_fshr", "elementwise_fshr"),
    ("__builtin_huge_valf", "huge_valf"),
    ("__builtin_inff", "inff"),
    ("__builtin_isinf_sign", "isinf_sign"),
    ("__builtin_isinf", "isinf"),
    ("__builtin_isnan", "isnan"),
    ("__builtin_labs", "labs"),
    ("__builtin_llabs", "llabs"),
    ("__builtin_log10f", "log10f"),
    ("__builtin_log10", "log10"),
    ("__builtin_log2f", "log2f"),
    ("__builtin_log2", "log2"),
    ("__builtin_logf", "logf"),
    ("__builtin_log", "log"),
    ("__builtin___memcpy_chk", "memcpy_chk"),
    ("__builtin_memcpy", "memcpy"),
    ("__builtin___memset_chk", "memset_chk"),
    ("__builtin_memset", "memset"),
    ("__builtin_mul_overflow", "mul_overflow"),
    ("__builtin_nanf", "nanf"),
    ("__builtin_object_size", "object_size"),
    ("__builtin_popcount", "popcount"),
    ("__builtin_roundf", "roundf"),
    ("__builtin_round", "round"),
    ("__builtin_signbitf", "signbitf"),
    ("__builtin_signbit", "signbit"),
    ("__builtin_sinf", "sinf"),
    ("__builtin_sin", "sin"),
    ("__builtin_sqrtf", "sqrtf"),
    ("__builtin_sqrt", "sqrt"),
    ("__builtin_strcmp", "strcmp"),
    ("__builtin_strlen", "strlen"),
    ("__builtin_sub_overflow", "sub_overflow"),
    ("__builtin_truncf", "truncf"),
    ("__builtin_trunc", "trunc"),
    ("__builtin_unreachable", "unreachable"),
    ("__has_builtin", "has_builtin"),
];

pub(super) fn builtin(name: &str) -> Option<&'static str> {
    BUILTINS.iter().find(|(c, _)| *c == name).map(|&(_, z)| z)
}

/// `#define FOO FOO`, which the translation leaves out of the names the
/// unit declares.
pub(super) fn self_defined(m: &MacroDef) -> bool {
    m.params.is_none()
        && matches!(tokenize(m).ok().map(|b| b.0).as_deref(), Some([Tok::Ident(n), ..]) if *n == m.name)
}

/// The tokens of a macro's body, and whether whitespace precedes each, as
/// a function-like macro's definition records it.
pub(super) fn tokenize(m: &MacroDef) -> Result<(Vec<Tok>, Vec<bool>), String> {
    let (mut toks, mut ws) = (Vec::new(), Vec::new());
    let mut it = body_tokens(m)?.into_iter().peekable();
    while let Some((mut t, space)) = it.next() {
        if t == Tok::Punct("#") && m.params.is_some() {
            let va = Tok::Keyword("__VA_ARGS__".to_string());
            if !matches!(it.peek(), Some((p, _)) if matches!(p, Tok::Param(_)) || *p == va) {
                return Err("'#' is not followed by a macro parameter".to_string());
            }
            it.next();
            t = Tok::Stringify;
        }
        ws.push(space && !toks.is_empty() && t != Tok::Punct("##"));
        toks.push(t);
    }
    Ok((toks, ws))
}

/// The tokens of a macro's body, each with whether whitespace precedes it;
/// a variadic macro's `__VA_OPT__(...)` is one token.
fn body_tokens(m: &MacroDef) -> Result<Vec<(Tok, bool)>, String> {
    let (body, params) = (m.body.as_str(), m.params.as_deref().unwrap_or_default());
    let b = body.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut space = false;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
            space = true;
            continue;
        }
        let start = i;
        let before = core::mem::take(&mut space);
        let mut push = |t: Tok| out.push((t, before));
        let quote = match c {
            b'\'' | b'"' => Some(c),
            b'L' | b'U' | b'u' => {
                let after = if b[i..].starts_with(b"u8") { 2 } else { 1 };
                b.get(i + after)
                    .copied()
                    .filter(|&q| q == b'\'' || q == b'"')
            }
            _ => None,
        };
        if let Some(q) = quote {
            while b[i] != q {
                i += 1;
            }
            i += 1;
            while i < b.len() && b[i] != q {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            if i >= b.len() {
                return Err("unterminated literal".to_string());
            }
            i += 1;
            let text = body[start..i].to_string();
            push(if q == b'"' {
                Tok::Str(text)
            } else {
                Tok::Char(text)
            });
            continue;
        }
        if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            i += 1;
            while i < b.len() {
                let d = b[i];
                let exp = matches!(b[i - 1], b'e' | b'E' | b'p' | b'P');
                if d.is_ascii_alphanumeric()
                    || d == b'.'
                    || d == b'_'
                    || d == b'\''
                    || (exp && (d == b'+' || d == b'-'))
                {
                    i += 1;
                } else {
                    break;
                }
            }
            push(Tok::Num(body[start..i].to_string()));
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' || c == b'$' || c >= 0x80 {
            while i < b.len()
                && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'$' || b[i] >= 0x80)
            {
                i += 1;
            }
            let w = &body[start..i];
            let va = m.variadic && (w == "__VA_ARGS__" || m.va_name.as_deref() == Some(w));
            if m.variadic && w == "__VA_OPT__" {
                let mut depth = 0;
                while let Some(&d) = b.get(i) {
                    i += 1;
                    depth += i32::from(d == b'(') - i32::from(d == b')');
                    if d == b')' && depth == 0 {
                        break;
                    }
                }
            }
            push(match params.iter().position(|p| p == w) {
                _ if va => Tok::Keyword("__VA_ARGS__".to_string()),
                Some(k) => Tok::Param(k),
                None if KEYWORDS.contains(&w) || (m.variadic && w == "__VA_OPT__") => {
                    Tok::Keyword(w.to_string())
                }
                None => Tok::Ident(w.to_string()),
            });
            continue;
        }
        let Some(p) = PUNCTS.iter().find(|p| b[i..].starts_with(p.as_bytes())) else {
            return Err(format!("unexpected character '{}'", c as char));
        };
        i += p.len();
        push(Tok::Punct(p));
    }
    Ok(out)
}

impl Tr<'_> {
    pub(super) fn trans_macros(&mut self) {
        let z = self.z;
        let patterns = patterns();
        for m in &z.macros {
            if self.sym_table.contains(&m.name) {
                continue;
            }
            let at = (m.file.clone(), m.line, m.col);
            let (toks, ws) = match tokenize(m) {
                Ok(t) => t,
                Err(why) => {
                    self.fail_decl(&at, &m.name, &format!("macro tokenizing failed: {why}"));
                    continue;
                }
            };
            let params = m.params.as_deref();
            if let Some(n) = params.map(<[String]>::len)
                && let Some((_, imp)) = patterns.iter().find(|((k, p), _)| *k == n && *p == toks)
            {
                self.add_decl(
                    &m.name,
                    format!("pub const {} = __helpers.{imp};\n", names::id(&m.name)),
                );
                continue;
            }
            if let Some(why) = self.untranslatable(&toks, params.unwrap_or_default()) {
                self.fail_decl(&at, &m.name, &why);
                continue;
            }
            let mut p = Parser {
                t: self,
                toks: &toks,
                ws: &ws,
                i: 0,
                refs_var: false,
                scope: Vec::new(),
                params: params.unwrap_or_default(),
            };
            let text = match params {
                Some(_) => p.fn_macro(&m.name),
                None => p.object_macro(&m.name),
            };
            match text {
                Ok(text) => {
                    if p.refs_var && params.is_none() {
                        let w = format!(
                            "\n// {}:{}:{}: warning: macro '{}' contains a runtime value, translated to function\n",
                            at.0, at.1, at.2, m.name
                        );
                        self.nodes.push(super::Node::Text(w));
                    }
                    self.add_decl(&m.name, text);
                }
                Err(why) => self.fail_decl(&at, &m.name, &why),
            }
        }
    }

    /// The object-like macros whose body is one token that translates
    /// (Translator.checkLiteralMacro).
    pub(super) fn single_token_macros(&self) -> HashSet<String> {
        let one = |m: &MacroDef| match tokenize(m) {
            Ok((t, _)) => t.len() == 1 && self.untranslatable(&t, &[]).is_none(),
            Err(_) => false,
        };
        let names = self
            .z
            .macros
            .iter()
            .filter(|m| m.params.is_none() && one(m));
        names.map(|m| m.name.clone()).collect()
    }

    /// Why a macro body cannot be translated before parsing it: an
    /// identifier that names nothing the unit declares.
    fn untranslatable(&self, toks: &[Tok], params: &[String]) -> Option<String> {
        let mut i = 0;
        let mut after_tag_kw = false;
        while i < toks.len() {
            match &toks[i] {
                Tok::Punct(".") | Tok::Punct("->") => i += 1,
                Tok::Keyword(k)
                    if matches!(k.as_str(), "struct" | "union" | "enum") && !after_tag_kw =>
                {
                    after_tag_kw = true;
                    i += 1;
                    continue;
                }
                Tok::Param(k) if after_tag_kw => {
                    return Some(format!(
                        "unable to translate macro: untranslatable usage of arg `{}`",
                        params[*k]
                    ));
                }
                Tok::Ident(n) if !self.contains_global(n) && builtin(n).is_none() => {
                    return Some(format!(
                        "unable to translate macro: undefined identifier `{n}`"
                    ));
                }
                _ => {}
            }
            after_tag_kw = false;
            i += 1;
        }
        None
    }
}

/// The templates of the function-like macros `__helpers` implements, as
/// parameter counts and bodies, with the helper's name.
const TEMPLATES: &[(usize, &str, &str)] = &[
    (1, "(X ## f)", "F_SUFFIX"),
    (1, "(X ## F)", "F_SUFFIX"),
    (1, "(X ## u)", "U_SUFFIX"),
    (1, "(X ## U)", "U_SUFFIX"),
    (1, "(X ## l)", "L_SUFFIX"),
    (1, "(X ## L)", "L_SUFFIX"),
    (1, "(X ## ul)", "UL_SUFFIX"),
    (1, "(X ## uL)", "UL_SUFFIX"),
    (1, "(X ## Ul)", "UL_SUFFIX"),
    (1, "(X ## UL)", "UL_SUFFIX"),
    (1, "(X ## ll)", "LL_SUFFIX"),
    (1, "(X ## LL)", "LL_SUFFIX"),
    (1, "(X ## ull)", "ULL_SUFFIX"),
    (1, "(X ## uLL)", "ULL_SUFFIX"),
    (1, "(X ## Ull)", "ULL_SUFFIX"),
    (1, "(X ## ULL)", "ULL_SUFFIX"),
    (1, "X ## f", "F_SUFFIX"),
    (1, "X ## F", "F_SUFFIX"),
    (1, "X ## u", "U_SUFFIX"),
    (1, "X ## U", "U_SUFFIX"),
    (1, "X ## l", "L_SUFFIX"),
    (1, "X ## L", "L_SUFFIX"),
    (1, "X ## ul", "UL_SUFFIX"),
    (1, "X ## uL", "UL_SUFFIX"),
    (1, "X ## Ul", "UL_SUFFIX"),
    (1, "X ## UL", "UL_SUFFIX"),
    (1, "X ## ll", "LL_SUFFIX"),
    (1, "X ## LL", "LL_SUFFIX"),
    (1, "X ## ull", "ULL_SUFFIX"),
    (1, "X ## uLL", "ULL_SUFFIX"),
    (1, "X ## Ull", "ULL_SUFFIX"),
    (1, "X ## ULL", "ULL_SUFFIX"),
    (2, "(X)(Y)", "CAST_OR_CALL"),
    (2, "((X)(Y))", "CAST_OR_CALL"),
    (
        3,
        "(__typeof__(Y))((char *)(X) - offsetof(__typeof__(*Y), Z))",
        "WL_CONTAINER_OF",
    ),
    (1, "((void)(X))", "DISCARD"),
    (1, "(void)(X)", "DISCARD"),
    (1, "((const void)(X))", "DISCARD"),
    (1, "(const void)(X)", "DISCARD"),
    (1, "((volatile void)(X))", "DISCARD"),
    (1, "(volatile void)(X)", "DISCARD"),
    (1, "((const volatile void)(X))", "DISCARD"),
    (1, "(const volatile void)(X)", "DISCARD"),
    (1, "((volatile const void)(X))", "DISCARD"),
    (1, "(volatile const void)(X)", "DISCARD"),
];

type Pattern = ((usize, Vec<Tok>), &'static str);

/// [`TEMPLATES`] tokenized, a body naming its parameters `X`, `Y` and `Z`.
fn patterns() -> Vec<Pattern> {
    TEMPLATES
        .iter()
        .filter_map(|&(n, body, imp)| {
            let def = MacroDef {
                params: Some(["X", "Y", "Z"][..n].iter().map(|p| p.to_string()).collect()),
                body: body.to_string(),
                ..MacroDef::default()
            };
            Some(((n, tokenize(&def).ok()?.0), imp))
        })
        .collect()
}

/// A recursive-descent parse of a macro body as a C expression.
struct Parser<'p, 't, 'c> {
    t: &'p mut Tr<'c>,
    toks: &'t [Tok],
    /// Whether whitespace precedes each token.
    ws: &'t [bool],
    i: usize,
    /// The body reads an object that is not constant.
    refs_var: bool,
    /// The names the enclosing blocks declare and what each is spelled as:
    /// the parameters, then each block's label under the name `blk`.
    scope: Vec<(String, String)>,
    params: &'t [String],
}

type P<T> = Result<T, String>;

fn unexpected(t: &Tok) -> String {
    format!(
        "unable to translate C expr: unexpected token '{}'",
        t.symbol()
    )
}

impl Parser<'_, '_, '_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i)
    }

    fn is(&self, p: &str) -> bool {
        matches!(self.peek(), Some(Tok::Punct(q)) if *q == p)
    }

    fn eat(&mut self, p: &str) -> bool {
        let hit = self.is(p);
        self.i += usize::from(hit);
        hit
    }

    fn expect(&mut self, p: &str) -> P<()> {
        if self.eat(p) {
            return Ok(());
        }
        let got = self.peek().map(Tok::symbol).unwrap_or_default();
        Err(format!(
            "unable to translate C expr: expected '{p}' instead got '{got}'"
        ))
    }

    fn is_blank(&self, n: &str) -> bool {
        self.t.blank_macros.contains(n)
    }

    /// Whether an enclosing block or the file scope declares `n`.
    fn contains(&self, n: &str) -> bool {
        self.scope.iter().any(|(_, a)| a == n) || self.t.contains_global(n)
    }

    /// What the innermost declaration of `n` is spelled as.
    fn alias(&self, n: &str) -> String {
        let hit = self.scope.iter().rev().find(|(m, _)| m == n);
        hit.map_or_else(|| n.to_string(), |(_, a)| a.clone())
    }

    /// `base` as a new block declares it: suffixed `_N` while the name is
    /// taken, `count` numbering the block's renames.
    fn mangle(&self, base: &str, count: &mut usize) -> String {
        let mut name = base.to_string();
        while self.contains(&name) {
            *count += 1;
            name = format!("{base}_{count}");
        }
        name
    }

    /// Parameter `k` as the body spells it.
    fn param(&self, k: usize) -> E {
        E::Ident(names::id(&self.alias(&self.params[k])))
    }

    /// The declaration of function-like macro `name`: an inline function
    /// of `anytype` parameters returning the body's value.
    fn fn_macro(&mut self, name: &str) -> P<String> {
        let mut count = 0;
        let mut head = Vec::new();
        let mut discards = String::new();
        for p in self.params {
            let a = self.mangle(p, &mut count);
            self.scope.push((p.clone(), a.clone()));
            head.push(format!("{}: anytype", names::id(&a)));
            discards.push_str(&format!("    _ = &{};\n", names::id(&a)));
        }
        let (id, head) = (names::id(name), head.join(", "));
        if self.peek().is_none() {
            return Ok(format!(
                "pub inline fn {id}({head}) void {{\n{discards}    return;\n}}\n"
            ));
        }
        let e = self.expr()?;
        if let Some(t) = self.peek() {
            return Err(unexpected(t));
        }
        let value = match &e {
            E::Block(_, _, last) => last,
            e => e,
        };
        let ret = match value {
            E::Helper("cast", args) => args[0].render(0),
            E::ZeroInit(ty, _) => ty.render(0),
            v => format!("@TypeOf({})", v.render(0)),
        };
        Ok(format!(
            "pub inline fn {id}({head}) {ret} {{\n{discards}    return {};\n}}\n",
            e.render(4)
        ))
    }

    /// The declaration of object-like macro `name`.
    fn object_macro(&mut self, name: &str) -> P<String> {
        while let Some(Tok::Ident(n)) = self.peek() {
            if !self.is_blank(n) {
                break;
            }
            self.i += 1;
        }
        let id = names::id(name);
        if self.peek().is_none() {
            self.t.blank_macros.insert(name.to_string());
            return Ok(format!("pub const {id} = \"\";\n"));
        }
        let e = self.expr()?;
        if let Some(t) = self.peek() {
            return Err(unexpected(t));
        }
        if self.refs_var {
            let r = e.render(4);
            return Ok(format!(
                "pub inline fn {id}() @TypeOf({}) {{\n    return {r};\n}}\n",
                e.render(0)
            ));
        }
        Ok(format!("pub const {id} = {};\n", e.render(0)))
    }

    /// expression: conditional-expression (`,` conditional-expression)*.
    /// Each opens a block, labeled `blk` unless an enclosing one or a
    /// global claims the name, which the comma operator breaks out of.
    fn expr(&mut self) -> P<E> {
        let label = self.mangle("blk", &mut 0);
        self.scope.push(("blk".to_string(), label));
        let operands = self.comma_list();
        let (_, label) = self.scope.pop().unwrap_or_default();
        let mut operands = operands?;
        let last = operands.pop().unwrap_or(E::atom("{}"));
        Ok(match operands.is_empty() {
            true => last,
            false => E::Block(label, operands, Box::new(last)),
        })
    }

    /// The operands of a comma expression.
    fn comma_list(&mut self) -> P<Vec<E>> {
        let mut operands = alloc::vec![self.cond()?];
        while self.eat(",") {
            operands.push(self.cond()?);
        }
        Ok(operands)
    }

    fn cond(&mut self) -> P<E> {
        let c = self.binary(0)?;
        if !self.eat("?") {
            return Ok(c);
        }
        let c = E::Helper("cast", alloc::vec![E::atom("bool"), c]);
        let then = self.binary(0)?;
        self.expect(":")?;
        let other = self.cond()?;
        Ok(E::If(Box::new(c), Box::new(then), Box::new(other)))
    }

    /// The binary operators from precedence `level` up: `||`, `&&`, `|`,
    /// `^`, `&`, equality, relational, shift, additive.
    fn binary(&mut self, level: usize) -> P<E> {
        const LEVELS: &[&[(&str, &str)]] = &[
            &[("||", "or")],
            &[("&&", "and")],
            &[("|", "|")],
            &[("^", "^")],
            &[("&", "&")],
            &[("==", "=="), ("!=", "!=")],
            &[(">", ">"), (">=", ">="), ("<", "<"), ("<=", "<=")],
            &[("<<", "<<"), (">>", ">>")],
            &[("+", "+"), ("-", "-")],
        ];
        let Some(ops) = LEVELS.get(level) else {
            return self.mul();
        };
        let mut node = self.binary(level + 1)?;
        loop {
            let Some(&(c, z)) = ops.iter().find(|(c, _)| self.is(c)) else {
                return Ok(node);
            };
            let _ = c;
            self.i += 1;
            let rhs = self.binary(level + 1)?;
            node = match level {
                0 | 1 => E::bin(z, int_to_bool(node), int_to_bool(rhs)),
                _ => E::bin(z, int_from_bool(node), int_from_bool(rhs)),
            };
        }
    }

    fn mul(&mut self) -> P<E> {
        let mut node = self.cast()?;
        loop {
            if self.is("*") {
                self.i += 1;
                if self.peek().is_none() || self.is(",") || self.is(")") {
                    return Ok(E::Atom(format!("[*c]{}", node.render(0))));
                }
                let rhs = self.cast()?;
                node = E::bin("*", int_from_bool(node), int_from_bool(rhs));
            } else if self.eat("/") {
                let rhs = self.cast()?;
                node = E::Helper("div", alloc::vec![int_from_bool(node), int_from_bool(rhs)]);
            } else if self.eat("%") {
                let rhs = self.cast()?;
                node = E::Helper("rem", alloc::vec![int_from_bool(node), int_from_bool(rhs)]);
            } else {
                return Ok(node);
            }
        }
    }

    fn cast(&mut self) -> P<E> {
        if self.eat("(") {
            if let Some(ty) = self.type_name()? {
                loop {
                    if self.eat(")") {
                        break;
                    }
                    if let Some(Tok::Ident(n)) = self.peek()
                        && self.is_blank(n)
                    {
                        self.i += 1;
                        continue;
                    }
                    let got = self.peek().map(Tok::symbol).unwrap_or_default();
                    return Err(format!(
                        "unable to translate C expr: expected ')' instead got '{got}'"
                    ));
                }
                if self.is("{") {
                    return self.postfix(Some(ty));
                }
                let x = self.cast()?;
                return Ok(E::Helper("cast", alloc::vec![ty, x]));
            }
            self.i -= 1;
        }
        self.unary()
    }

    fn unary(&mut self) -> P<E> {
        let Some(t) = self.peek().cloned() else {
            return self.postfix(None);
        };
        match t {
            Tok::Punct("!") => {
                self.i += 1;
                Ok(E::Prefix("!", Box::new(int_to_bool(self.cast()?))))
            }
            Tok::Punct("-") => {
                self.i += 1;
                Ok(E::Prefix("-", Box::new(int_from_bool(self.cast()?))))
            }
            Tok::Punct("+") => {
                self.i += 1;
                self.cast()
            }
            Tok::Punct("~") => {
                self.i += 1;
                Ok(E::Prefix("~", Box::new(int_from_bool(self.cast()?))))
            }
            Tok::Punct("*") => {
                self.i += 1;
                Ok(E::Deref(Box::new(self.cast()?)))
            }
            Tok::Punct("&") => {
                self.i += 1;
                Ok(E::AddrOf(Box::new(self.cast()?)))
            }
            Tok::Keyword(k) if k == "sizeof" => {
                self.i += 1;
                let x = if self.eat("(") {
                    let inner = match self.type_name()? {
                        Some(ty) => ty,
                        None => self.unary()?,
                    };
                    self.expect(")")?;
                    inner
                } else {
                    self.unary()?
                };
                Ok(E::Helper("sizeof", alloc::vec![x]))
            }
            Tok::Keyword(k) if k == "_Alignof" => {
                self.i += 1;
                self.expect("(")?;
                let x = match self.type_name()? {
                    Some(ty) => ty,
                    None => self.unary()?,
                };
                self.expect(")")?;
                Ok(E::Builtin("alignOf", alloc::vec![x]))
            }
            Tok::Punct("++") | Tok::Punct("--") => Err("TODO unary inc/dec expr".to_string()),
            _ => self.postfix(None),
        }
    }

    /// A postfix expression, the adjacent string literals concatenated.
    fn postfix(&mut self, ty: Option<E>) -> P<E> {
        let mut node = self.postfix_inner(ty.clone())?;
        loop {
            match self.peek() {
                Some(Tok::Str(_)) | Some(Tok::Param(_)) => {}
                Some(Tok::Ident(n)) if self.is_blank(n) => {
                    self.i += 1;
                    continue;
                }
                Some(Tok::Ident(_)) => {}
                _ => return Ok(node),
            }
            let rhs = self.postfix_inner(ty.clone())?;
            node = E::Cat(Box::new(node), Box::new(rhs));
        }
    }

    fn postfix_inner(&mut self, ty: Option<E>) -> P<E> {
        let mut node = match ty {
            Some(t) => t,
            None => self.primary()?,
        };
        loop {
            if self.eat(".") || self.is("->") {
                let arrow = self.eat("->");
                if let Some(&Tok::Param(k)) = self.peek() {
                    self.i += 1;
                    node = E::Builtin("field", alloc::vec![node, self.param(k)]);
                    continue;
                }
                let Some(Tok::Ident(f)) = self.peek().cloned() else {
                    let got = self.peek().map(Tok::symbol).unwrap_or_default();
                    return Err(format!(
                        "unable to translate C expr: expected 'an identifier' instead got '{got}'"
                    ));
                };
                self.i += 1;
                let base = if arrow {
                    E::Deref(Box::new(node))
                } else {
                    node
                };
                node = E::Field(Box::new(base), f);
            } else if self.eat("[") {
                let idx = int_from_bool(self.expr()?);
                let idx = E::Builtin(
                    "as",
                    alloc::vec![E::atom("usize"), E::Builtin("intCast", alloc::vec![idx])],
                );
                node = E::Index(Box::new(node), Box::new(idx));
                self.expect("]")?;
            } else if self.eat("(") {
                node = self.call(node)?;
            } else if self.eat("{") {
                node = self.init_list(node)?;
            } else if self.is("++") || self.is("--") {
                return Err("TODO postfix inc/dec expr".to_string());
            } else {
                return Ok(node);
            }
        }
    }

    fn call(&mut self, callee: E) -> P<E> {
        let mut args = Vec::new();
        if self.eat(")") {
            return Ok(E::Call(Box::new(callee), args));
        }
        let bools = match &callee {
            E::Ident(n) => self.t.bool_params.get(n).cloned().unwrap_or_default(),
            _ => Vec::new(),
        };
        loop {
            let mut arg = self.cond()?;
            if bools.get(args.len()) == Some(&true) {
                arg = E::Helper("cast", alloc::vec![E::atom("bool"), arg]);
            }
            args.push(arg);
            if self.eat(",") {
                continue;
            }
            if self.eat(")") {
                return Ok(E::Call(Box::new(callee), args));
            }
            let got = self.peek().map(Tok::symbol).unwrap_or_default();
            return Err(format!(
                "unable to translate C expr: expected ',' or ')' instead got '{got}'"
            ));
        }
    }

    fn init_list(&mut self, ty: E) -> P<E> {
        let mut inits = Vec::new();
        loop {
            let name = if self.eat(".") {
                let Some(Tok::Ident(n)) = self.peek().cloned() else {
                    return Err("unable to translate C expr: expected 'an identifier'".to_string());
                };
                self.i += 1;
                self.expect("=")?;
                Some(n)
            } else {
                None
            };
            inits.push((name, self.cond()?));
            if self.eat(",") {
                if self.eat("}") {
                    break;
                }
                continue;
            }
            if self.eat("}") {
                break;
            }
            let got = self.peek().map(Tok::symbol).unwrap_or_default();
            return Err(format!(
                "unable to translate C expr: expected ',' or '}}' instead got '{got}'"
            ));
        }
        Ok(E::ZeroInit(Box::new(ty), inits))
    }

    fn primary(&mut self) -> P<E> {
        let Some(t) = self.peek().cloned() else {
            return Err(unexpected(&Tok::Punct("")));
        };
        match t {
            Tok::Char(s) => {
                self.i += 1;
                char_literal(&s)
            }
            Tok::Str(s) => {
                self.i += 1;
                Ok(E::Atom(zigify_escapes(&s)?))
            }
            Tok::Num(s) => {
                self.i += 1;
                number(&s)
            }
            Tok::Punct("(") => {
                self.i += 1;
                let inner = self.expr()?;
                self.expect(")")?;
                Ok(inner)
            }
            Tok::Ident(n) => {
                self.i += 1;
                let m = self.alias(&n);
                if let Some(z) = builtin_typedef(&m) {
                    return Ok(E::atom(z));
                }
                if let Some(b) = builtin(&m) {
                    return Ok(E::Atom(format!("__builtin.{}", names::field_id(b))));
                }
                if self.t.mutable_vars.contains(&n) {
                    self.refs_var = true;
                }
                Ok(E::Ident(names::id(&m)))
            }
            Tok::Param(k) => {
                self.i += 1;
                Ok(self.param(k))
            }
            _ => match self.type_name()? {
                Some(ty) => Ok(ty),
                None => Err(unexpected(&t)),
            },
        }
    }

    /// A type name: specifiers and an optional `*`.
    fn type_name(&mut self) -> P<Option<E>> {
        let Some(base) = self.specifiers()? else {
            return Ok(None);
        };
        if self.eat("*") {
            let inner = base.render(0);
            return Ok(Some(E::Atom(match inner.as_str() {
                "anyopaque" => "?*anyopaque".to_string(),
                _ => format!("[*c]{inner}"),
            })));
        }
        Ok(Some(base))
    }

    fn specifiers(&mut self) -> P<Option<E>> {
        let Some(t) = self.peek().cloned() else {
            return Ok(None);
        };
        match t {
            // A parameter is a type only as `(T)identifier`, positions
            // counted as the definition records whitespace.
            Tok::Param(k) => {
                let raw: Vec<Option<&Tok>> = (self.toks.iter().zip(self.ws))
                    .flat_map(|(t, &w)| [None, Some(t)].into_iter().skip(usize::from(!w)))
                    .collect();
                let at = |n: usize| raw.get(self.i + n).copied().flatten();
                if at(1) != Some(&Tok::Punct(")")) || !matches!(at(2), Some(Tok::Ident(_))) {
                    return Ok(None);
                }
                self.i += 1;
                Ok(Some(self.param(k)))
            }
            Tok::Ident(n) => {
                if self.is_blank(&n) {
                    self.i += 1;
                    return self.specifiers();
                }
                if !self.t.typedefs.contains(&n) {
                    return Ok(None);
                }
                self.i += 1;
                if let Some(z) = builtin_typedef(&n) {
                    return Ok(Some(E::atom(z)));
                }
                Ok(Some(E::Atom(names::id(&n))))
            }
            Tok::Keyword(k) => match k.as_str() {
                "void" => {
                    self.i += 1;
                    Ok(Some(E::atom("anyopaque")))
                }
                "_Bool" => {
                    self.i += 1;
                    Ok(Some(E::atom("bool")))
                }
                "char" | "int" | "short" | "long" | "float" | "double" | "signed" | "unsigned"
                | "_Complex" => self.numeric_type().map(Some),
                "enum" | "struct" | "union" => {
                    let Some(Tok::Ident(tag)) = self.toks.get(self.i + 1).cloned() else {
                        return Ok(None);
                    };
                    self.i += 2;
                    let name = format!("{k}_{tag}");
                    if !self.t.contains_global(&name) {
                        return Err(format!("unable to translate C expr: '{name}' not found"));
                    }
                    Ok(Some(E::Atom(names::id(&name))))
                }
                _ => Ok(None),
            },
            _ => Ok(None),
        }
    }

    /// A type the arithmetic type specifiers spell, in any order.
    fn numeric_type(&mut self) -> P<E> {
        const ORDER: [&str; 9] = [
            "double", "long", "int", "float", "short", "char", "unsigned", "signed", "_Complex",
        ];
        let mut kw = [0u8; 9];
        while let Some(Tok::Keyword(k)) = self.peek() {
            let Some(at) = ORDER.iter().position(|o| o == k) else {
                break;
            };
            kw[at] = kw[at].saturating_add(1);
            self.i += 1;
        }
        let name = match kw {
            [0, 0, 1, 0, 0, 0, 0, 0, 0]
            | [0, 0, 0, 0, 0, 0, 0, 1, 0]
            | [0, 0, 1, 0, 0, 0, 0, 1, 0] => "c_int",
            [0, 0, 0, 0, 0, 0, 1, 0, 0] | [0, 0, 1, 0, 0, 0, 1, 0, 0] => "c_uint",
            [0, 1, 0 | 1, 0, 0, 0, 0, 0 | 1, 0] => "c_long",
            [0, 1, 0 | 1, 0, 0, 0, 1, 0, 0] => "c_ulong",
            [0, 2, 0 | 1, 0, 0, 0, 0, 0 | 1, 0] => "c_longlong",
            [0, 2, 0 | 1, 0, 0, 0, 1, 0, 0] => "c_ulonglong",
            [0, 0, 0, 0, 0, 1, 0, 1, 0] => "i8",
            [0, 0, 0, 0, 0, 1, 0 | 1, 0, 0] => "u8",
            [0, 0, 0 | 1, 0, 1, 0, 0, 0 | 1, 0] => "c_short",
            [0, 0, 0 | 1, 0, 1, 0, 1, 0, 0] => "c_ushort",
            [0, 0, 0, 1, 0, 0, 0, 0, 0] => "f32",
            [1, 0, 0, 0, 0, 0, 0, 0, 0] => "f64",
            [1, 1, 0, 0, 0, 0, 0, 0, 0] => {
                return Err("unable to translate: TODO long double".to_string());
            }
            [0, 0, 0, 1, 0, 0, 0, 0, 1] | [1, 0 | 1, 0, 0, 0, 0, 0, 0, 1] => {
                return Err("unable to translate: TODO _Complex".to_string());
            }
            _ => return Err("unable to translate: invalid numeric type".to_string()),
        };
        Ok(E::atom(name))
    }
}

/// An integer operand where Zig needs one: a `bool` through `@intFromBool`.
fn int_from_bool(e: E) -> E {
    match e.is_bool() {
        true => E::Builtin("intFromBool", alloc::vec![e]),
        false => e,
    }
}

/// A `bool` operand where Zig needs one: `x != 0`.
fn int_to_bool(e: E) -> E {
    if e.is_bool() {
        return e;
    }
    if e.is_string() {
        return E::bin("!=", E::Builtin("intFromPtr", alloc::vec![e]), E::atom("0"));
    }
    E::bin("!=", e, E::atom("0"))
}

fn char_literal(s: &str) -> P<E> {
    let b = s.as_bytes();
    if b[0] != b'\'' || b.get(1) == Some(&b'\\') || b.len() == 3 {
        return Ok(E::Atom(zigify_escapes(s)?));
    }
    let hex: String = b[1..b.len() - 1]
        .iter()
        .map(|c| format!("{c:02x}"))
        .collect();
    Ok(E::Atom(format!("0x{hex}")))
}

/// A C string or character literal as Zig writes it: the prefix dropped,
/// octal, `\\a`, `\\b`, `\\f` and `\\v` escapes as `\\xNN`, a tab as `\\t`,
/// and the bytes of a literal that is not UTF-8 as `\\xNN`.
fn zigify_escapes(s: &str) -> P<String> {
    let start = s.find(['"', '\'']).unwrap_or(0);
    let src = &s.as_bytes()[start..];
    if !src.iter().any(|&c| c == b'\\' || c == b'\t') {
        return Ok(String::from(&s[start..]));
    }
    let hex2 = |out: &mut Vec<u8>, n: u8| out.extend_from_slice(format!("{n:02x}").as_bytes());
    let (mut out, mut k) = (Vec::new(), 0);
    while k < src.len() {
        let c = src[k];
        k += 1;
        if c == b'\t' {
            out.extend_from_slice(b"\\t");
            continue;
        }
        out.push(c);
        if c != b'\\' {
            continue;
        }
        let Some(&e) = src.get(k) else {
            break;
        };
        k += 1;
        match e {
            b'n' | b'r' | b't' | b'\\' | b'\'' | b'"' => out.push(e),
            b'0'..=b'7' => {
                let (mut n, mut count) = (u32::from(e - b'0'), 1);
                while count < 3 && src.get(k).is_some_and(|d| (b'0'..=b'7').contains(d)) {
                    n = n * 8 + u32::from(src[k] - b'0');
                    k += 1;
                    count += 1;
                }
                let n = u8::try_from(n)
                    .map_err(|_| "macro tokenizing failed: octal literal overflowed".to_string())?;
                out.push(b'x');
                hex2(&mut out, n);
            }
            b'x' => {
                let mut n: u8 = 0;
                while let Some(d) = src.get(k).and_then(|d| (*d as char).to_digit(16)) {
                    n = n
                        .checked_mul(16)
                        .ok_or("macro tokenizing failed: hex literal overflowed")?
                        + d as u8;
                    k += 1;
                }
                out.push(b'x');
                hex2(&mut out, n);
            }
            b'a' => out.extend_from_slice(b"x07"),
            b'b' => out.extend_from_slice(b"x08"),
            b'f' => out.extend_from_slice(b"x0C"),
            b'v' => out.extend_from_slice(b"x0B"),
            b'?' => *out.last_mut().unwrap_or(&mut 0) = b'?',
            b'u' | b'U' => {
                return Err("macro tokenizing failed: TODO unicode escape sequences".to_string());
            }
            _ => return Err("macro tokenizing failed: unknown escape sequence".to_string()),
        }
    }
    Ok(match String::from_utf8(out) {
        Ok(s) => s,
        Err(e) => (e.as_bytes().iter())
            .map(|&c| match c {
                0x20..=0x7e => (c as char).to_string(),
                _ => format!("\\x{c:02x}"),
            })
            .collect(),
    })
}

/// Whether `s` is a C integer suffix.
fn int_suffix(s: &str) -> bool {
    matches!(
        s,
        "" | "u"
            | "U"
            | "l"
            | "L"
            | "ul"
            | "uL"
            | "Ul"
            | "UL"
            | "lu"
            | "lU"
            | "Lu"
            | "LU"
            | "ll"
            | "LL"
            | "ull"
            | "uLL"
            | "Ull"
            | "ULL"
            | "llu"
            | "llU"
            | "LLu"
            | "LLU"
    )
}

/// The radix prefix of a C number literal: its name, the Zig spelling,
/// and its length in the C literal.
fn prefix_of(lit: &str) -> (&'static str, &'static str, usize) {
    let b = lit.as_bytes();
    if b.len() == 1 || b[0] != b'0' {
        return ("decimal", "", 0);
    }
    match b[1] {
        b'x' | b'X' if b.len() > 2 => ("hex", "0x", 2),
        b'b' | b'B' if b.len() > 2 => ("binary", "0b", 2),
        b'x' | b'X' | b'b' | b'B' => ("decimal", "", 0),
        _ if lit.contains(['e', 'E', '.']) || int_suffix(&lit[1..]) => ("decimal", "", 0),
        _ => ("octal", "0o", 1),
    }
}

/// A C number literal as a Zig expression of the type C gives it.
fn number(lit: &str) -> P<E> {
    let (prefix, zprefix, skip) = prefix_of(lit);
    let digit_ok = |c: u8| match prefix {
        "hex" => c.is_ascii_hexdigit(),
        "binary" => c == b'0' || c == b'1',
        "octal" => (b'0'..=b'7').contains(&c),
        _ => c.is_ascii_digit(),
    };
    let b = lit.as_bytes();
    let mut out = String::from(zprefix);
    let mut i = skip;
    let push = |out: &mut String, c: u8| out.push(if c == b'\'' { '_' } else { c as char });
    while i < b.len() {
        let c = b[i];
        if c == b'.' {
            if i == skip {
                out.push('0');
            }
            break;
        }
        let hex_e = prefix == "hex" && matches!(c, b'e' | b'E');
        if !(hex_e || c == b'\'' || (digit_ok(c) && !matches!(c, b'e' | b'E'))) {
            break;
        }
        push(&mut out, c);
        i += 1;
    }
    let int_end = i;
    if b.get(i) == Some(&b'.') {
        out.push('.');
        i += 1;
        while i < b.len() && (digit_ok(b[i]) || b[i] == b'\'') {
            push(&mut out, b[i]);
            i += 1;
        }
    }
    let exp = match b.get(i) {
        Some(b'e' | b'E') => prefix != "hex",
        Some(b'p' | b'P') => prefix == "hex",
        _ => false,
    };
    if exp {
        push(&mut out, b[i]);
        i += 1;
        while i < b.len() && (b[i].is_ascii_digit() || matches!(b[i], b'+' | b'-' | b'\'')) {
            push(&mut out, b[i]);
            i += 1;
        }
    }
    let suffix = &lit[i..];
    if i != int_end {
        let ty = match suffix {
            "" | "f64" | "F64" | "f32x" | "F32x" => "f64",
            "f" | "F" | "f32" | "F32" => "f32",
            "l" | "L" | "f64x" | "F64x" => "c_longdouble",
            "f16" | "F16" => "f16",
            "w" | "W" => "f80",
            "q" | "Q" | "f128" | "F128" => "f128",
            _ => return Err(format!("invalid number suffix: '{suffix}'")),
        };
        if out.ends_with('.') {
            out.push('0');
        } else if !out.contains(['.', 'e', 'E', 'p', 'P']) {
            out.push_str(".0");
        }
        return Ok(E::Builtin("as", alloc::vec![E::atom(ty), E::Atom(out)]));
    }
    let (ty, fits): (&str, fn(i128) -> bool) = match suffix.to_ascii_lowercase().as_str() {
        _ if !int_suffix(suffix) => return Err(format!("invalid number suffix: '{suffix}'")),
        "" => ("c_int", |v| i16::try_from(v).is_ok()),
        "u" => ("c_uint", |v| u16::try_from(v).is_ok()),
        "l" => ("c_long", |v| i32::try_from(v).is_ok()),
        "ul" | "lu" => ("c_ulong", |v| u32::try_from(v).is_ok()),
        "ll" => ("c_longlong", |v| i64::try_from(v).is_ok()),
        _ => ("c_ulonglong", |v| u64::try_from(v).is_ok()),
    };
    let digits: String = out[zprefix.len()..].chars().filter(|&c| c != '_').collect();
    let radix = match prefix {
        "hex" => 16,
        "binary" => 2,
        "octal" => 8,
        _ => 10,
    };
    let value = i128::from_str_radix(&digits, radix).unwrap_or(i128::MAX);
    if fits(value) {
        return Ok(E::Builtin("as", alloc::vec![E::atom(ty), E::Atom(out)]));
    }
    Ok(E::Helper(
        "promoteIntLiteral",
        alloc::vec![E::atom(ty), E::Atom(out), E::Atom(format!(".{prefix}"))],
    ))
}
