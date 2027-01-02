//! Attributes: a path and its input. Who knows the attribute takes the input apart (Reference,
//! `attributes.input` and `attributes.meta`).

use alloc::collections::BTreeSet;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::SpannedName;
use super::builtin_attrs;
use super::cursor::{Cursor, Tokens};
use super::hygiene::Context;
use super::span::Span;
use super::token::{Delim, FragGroup, Kw, Token, TokenKind};

#[derive(Debug, Clone)]
pub struct Attr {
    pub path: Vec<String>,
    pub args: AttrArgs,
    /// Whether the source has it in `unsafe(..)`.
    pub is_unsafe: bool,
    pub span: Span,
    /// The place of what is in the brackets.
    pub at: Span,
    /// That of the first name.
    pub context: Context,
}

/// What follows the path.
#[derive(Debug, Clone)]
pub enum AttrArgs {
    Empty,
    /// `= value`
    Value(MetaValue),
    /// The tokens after the `=` of a documentation that begins with the call of a macro.
    Macro(Rc<[Token]>),
    /// The tokens between delimiters.
    Group(Delim, Rc<[Token]>),
    /// The traits of the library that a `derive` names, once its macros are expanded.
    Traits(Vec<&'static str>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaValue {
    Str(String),
    Int(u128),
    Bool(bool),
    /// Another literal.
    Other,
    /// Another expression, which no attribute can have.
    Expr,
}

/// An element of a list in parentheses.
#[derive(Debug, Clone)]
pub enum MetaItem {
    Path(Meta),
    Literal(MetaValue, Span),
}

/// A path and what follows it.
#[derive(Debug, Clone)]
pub struct Meta {
    pub path: Vec<String>,
    pub args: AttrArgs,
    pub span: Span,
}

impl Attr {
    /// Whether applying it can lead to undefined behavior (Reference, `attributes.safety`).
    pub fn needs_unsafe(&self) -> bool {
        match &self.path[..] {
            [name] => builtin_attrs::find(name).is_some_and(|b| b.needs_unsafe),
            _ => false,
        }
    }
}

impl AttrArgs {
    /// The text in `= "text"`.
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Value(MetaValue::Str(text)) => Some(text),
            _ => None,
        }
    }

    /// The items of a list in parentheses. The error is the place of what is none.
    pub fn items(&self) -> Result<Vec<MetaItem>, Span> {
        let Self::Group(Delim::Paren, tokens) = self else {
            return Ok(Vec::new());
        };
        let mut cursor = Cursor::of_parser(Tokens::Borrowed(tokens), Span::DUMMY);
        let mut items = Vec::new();
        while !cursor.is_at_end() {
            items.push(MetaItem::parse(&mut cursor)?);
            if !cursor.is_at_end() && !cursor.eat_first(&TokenKind::Comma) {
                return Err(cursor.cur().span);
            }
        }
        Ok(items)
    }

    /// The items that are paths.
    pub fn metas(&self) -> impl Iterator<Item = Meta> {
        let items = self.items().unwrap_or_default().into_iter();
        items.filter_map(|item| match item {
            MetaItem::Path(meta) => Some(meta),
            MetaItem::Literal(..) => None,
        })
    }

    /// The items that are names.
    pub fn words(&self) -> impl Iterator<Item = String> {
        self.metas().filter_map(Meta::into_word)
    }

    /// The items that are names, with their places.
    pub fn names(&self) -> impl Iterator<Item = SpannedName> {
        self.metas().filter_map(|meta| {
            let span = meta.span;
            let text = meta.into_word()?;
            Some(SpannedName { text, span })
        })
    }

    /// The items that are numbers.
    pub fn numbers(&self) -> impl Iterator<Item = u128> {
        let items = self.items().unwrap_or_default().into_iter();
        items.filter_map(|item| match item {
            MetaItem::Literal(MetaValue::Int(n), _) => Some(n),
            _ => None,
        })
    }

    /// The text of the item `key = "text"`.
    pub fn value_of(&self, key: &str) -> Option<String> {
        let mut metas = self.metas().filter(|m| m.path == [key]);
        metas.find_map(|m| m.args.text().map(String::from))
    }
}

impl MetaItem {
    pub fn span(&self) -> Span {
        match self {
            Self::Path(meta) => meta.span,
            Self::Literal(_, span) => *span,
        }
    }

    /// Reads one item. The error is the place of what cannot begin or continue one.
    pub(super) fn parse(cursor: &mut Cursor<'_>) -> Result<Self, Span> {
        // A fragment that a macro has put there.
        if let TokenKind::FragOpen(group @ (FragGroup::Expr | FragGroup::Ty)) = cursor.cur().kind {
            cursor.skip(1);
            let item = Self::parse(cursor)?;
            return match cursor.eat_first(&TokenKind::FragClose(group)) {
                true => Ok(item),
                false => Err(cursor.cur().span),
            };
        }
        let start = cursor.cur().span;
        if let Some(value) = literal(cursor.cur()) {
            cursor.skip(1);
            return Ok(Self::Literal(value, start));
        }
        let mut path = Vec::new();
        if cursor.eat_first(&TokenKind::ColonColon) {
            path.push(String::new());
        }
        let mut end;
        loop {
            let token = cursor.cur();
            path.push(match &token.kind {
                TokenKind::Ident(name) if !token.is_word("_") => String::from(name),
                TokenKind::Kw(kw) if kw.is_path_root() => String::from(kw.as_str()),
                _ => return Err(token.span),
            });
            end = token.span;
            cursor.skip(1);
            if !cursor.eat_first(&TokenKind::ColonColon) {
                break;
            }
        }
        let mut args = AttrArgs::Empty;
        if cursor.eat_first(&TokenKind::Eq) {
            end = cursor.cur().span;
            args = AttrArgs::Value(value(cursor)?);
        } else if let Some(delim) = cursor.cur().kind.is_open_delim()
            && let Some((tokens, close)) = cursor.eat_delimited(delim)
        {
            end = close.span;
            args = AttrArgs::Group(delim, tokens.into());
        }
        let span = start.merge(end);
        Ok(Self::Path(Meta { path, args, span }))
    }
}

impl Meta {
    /// The path as it is written, if nothing follows it.
    fn into_word(self) -> Option<String> {
        matches!(self.args, AttrArgs::Empty).then(|| self.path.join("::"))
    }
}

/// The value of a token that is a literal.
pub fn literal(token: &Token) -> Option<MetaValue> {
    Some(match &token.kind {
        TokenKind::StrLit(text) | TokenKind::RawStrLit(text, _) => MetaValue::Str(text.into()),
        TokenKind::IntLit { value, .. } => MetaValue::Int(value.get()),
        TokenKind::Kw(Kw::True) => MetaValue::Bool(true),
        TokenKind::Kw(Kw::False) => MetaValue::Bool(false),
        TokenKind::FloatLit(_)
        | TokenKind::CharLit(_)
        | TokenKind::ByteLit(_)
        | TokenKind::ByteStrLit(_)
        | TokenKind::CStrLit(_) => MetaValue::Other,
        _ => return None,
    })
}

/// The value after `=`, which ends before the next comma or `=>`, or with the fragment around it.
fn value(cursor: &mut Cursor<'_>) -> Result<MetaValue, Span> {
    let (mut found, mut open) = (None, 0u32);
    let is_end = |t: &Token| matches!(t.kind, TokenKind::Comma | TokenKind::FatArrow);
    while !cursor.is_at_end() && !is_end(cursor.cur()) {
        let inside = match cursor.cur().kind {
            TokenKind::FragOpen(_) => Some(open + 1),
            TokenKind::FragClose(_) if open == 0 => break,
            TokenKind::FragClose(_) => Some(open - 1),
            _ => None,
        };
        if let Some(inside) = inside {
            open = inside;
            cursor.skip(1);
            continue;
        }
        found = Some(match (&found, literal(cursor.cur())) {
            (None, Some(value)) => value,
            _ => MetaValue::Expr,
        });
        cursor.skip_tree();
    }
    found.ok_or(cursor.cur().span)
}

/// The features that others turn on as well, by the marks `implied_by` in std.
const IMPLIED: [(&str, &str); 2] = [
    ("allocator_api", "allocator_ext"),
    ("c_variadic", "c_variadic_va_arg_safe"),
];

/// The unstable features that the attributes of a crate turn on.
pub fn features_of(attrs: &[Attr]) -> BTreeSet<String> {
    let attrs = attrs.iter().filter(|a| a.path == ["feature"]);
    let mut features: BTreeSet<String> = attrs.flat_map(|a| a.args.words()).collect();
    let implied = IMPLIED.iter().filter(|(by, _)| features.contains(*by));
    let implied: Vec<String> = implied.map(|(_, name)| (*name).into()).collect();
    features.extend(implied);
    features
}

/// The feature in the attribute `name`, as in `#[unstable(feature = "name")]`.
pub fn feature_of(attrs: &[Attr], name: &str) -> Option<Rc<str>> {
    let attr = attrs.iter().find(|a| a.path == [name])?;
    attr.args.value_of("feature").map(Into::into)
}

/// The positions in a call, by `rustc_legacy_const_generics`, of the arguments that stand for the
/// const parameters of the function.
pub fn legacy_const_positions(attrs: &[Attr]) -> Vec<usize> {
    let is_it = |a: &&Attr| a.path == ["rustc_legacy_const_generics"];
    let Some(attr) = attrs.iter().find(is_it) else {
        return Vec::new();
    };
    let positions = attr.args.numbers();
    positions.filter_map(|n| usize::try_from(n).ok()).collect()
}

/// The message of `diagnostic::on_unimplemented` for a type that has no impl of the trait, and the
/// notes, of which there can be several.
pub fn unimplemented(attrs: &[Attr]) -> (Option<String>, Vec<String>) {
    let is_it = |a: &&Attr| {
        a.path == ["diagnostic", "on_unimplemented"] || a.path == ["rustc_on_unimplemented"]
    };
    let mut texts = attrs.iter().filter(is_it);
    let message = texts.clone().find_map(|a| a.args.value_of("message"));
    let notes = texts
        .by_ref()
        .flat_map(|a| a.args.metas().filter(|m| m.path == ["note"]));
    let notes = notes.filter_map(|m| m.args.text().map(String::from));
    (message, notes.collect())
}

/// Whether one of the attributes is `name`.
pub fn has_attr(attrs: &[Attr], name: &str) -> bool {
    attrs.iter().any(|a| a.path == [name])
}
