/// The interface of procedural macros. A program that the compiler makes runs the macros of a
/// crate; it gets their tokens and asks its questions through [`bridge`].
#[cfg(any(unix, windows))]
pub mod proc_macro {
    use crate::error::Error;
    use crate::ffi::CStr;
    use crate::fmt;
    use crate::ops::{Bound, Range, RangeBounds};
    use crate::path::PathBuf;
    use crate::rc::Rc;
    use crate::str::FromStr;

    /// Whether the compiler runs the program.
    pub fn is_available() -> bool {
        __pipe::is_open()
    }

    #[derive(Clone, Default)]
    pub struct TokenStream(Option<Rc<Vec<TokenTree>>>);

    impl !Send for TokenStream {}
    impl !Sync for TokenStream {}

    #[derive(Debug)]
    pub struct LexError(String);

    impl fmt::Display for LexError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    impl Error for LexError {}
    impl !Send for LexError {}
    impl !Sync for LexError {}

    #[non_exhaustive]
    #[derive(Debug)]
    pub struct ExpandError;

    impl fmt::Display for ExpandError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("macro expansion failed")
        }
    }

    impl Error for ExpandError {}
    impl !Send for ExpandError {}
    impl !Sync for ExpandError {}

    impl TokenStream {
        pub fn new() -> TokenStream {
            TokenStream(None)
        }

        pub fn is_empty(&self) -> bool {
            match &self.0 {
                Some(trees) => trees.is_empty(),
                None => true,
            }
        }

        /// The literal that the expression stands for after the expansion of its macros.
        #[unstable(feature = "proc_macro_expand")]
        pub fn expand_expr(&self) -> Result<TokenStream, ExpandError> {
            let mut question = bridge::Writer::new(bridge::EXPAND);
            question.stream(self);
            let mut answer = __pipe::ask(question);
            while let Some((&bridge::NESTED, request)) = answer.split_first() {
                bridge::expand(request);
                answer = __pipe::answer();
            }
            let mut answer = bridge::Reader::new(&answer);
            match answer.byte() {
                1 => Ok(answer.stream()),
                _ => Err(ExpandError),
            }
        }

        fn __trees(&mut self) -> &mut Vec<TokenTree> {
            if self.0.is_none() {
                self.0 = Some(Rc::new(Vec::new()));
            }
            match &mut self.0 {
                Some(trees) => Rc::make_mut(trees),
                None => unreachable!(),
            }
        }

        fn __push(&mut self, tree: TokenTree) {
            // A negative number is two tokens.
            if let TokenTree::Literal(l) = &tree {
                if let Some(number) = l.text.strip_prefix('-') {
                    let mut minus = Punct::new('-', Spacing::Alone);
                    minus.span = l.span;
                    let number = Literal {
                        text: Rc::from(number),
                        span: l.span,
                        touches: l.touches,
                    };
                    let trees = self.__trees();
                    trees.push(TokenTree::Punct(minus));
                    trees.push(TokenTree::Literal(number));
                    return;
                }
            }
            self.__trees().push(tree);
        }
    }

    impl FromStr for TokenStream {
        type Err = LexError;

        fn from_str(src: &str) -> Result<TokenStream, LexError> {
            let mut question = bridge::Writer::new(bridge::LEX);
            question.text(src);
            let answer = __pipe::ask(question);
            let mut answer = bridge::Reader::new(&answer);
            match answer.byte() {
                1 => Ok(answer.stream()),
                _ => Err(LexError(String::from(answer.text()))),
            }
        }
    }

    impl fmt::Display for TokenStream {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            if self.is_empty() {
                return Ok(());
            }
            let mut question = bridge::Writer::new(bridge::PRINT);
            question.stream(self);
            let answer = __pipe::ask(question);
            f.write_str(bridge::Reader::new(&answer).text())
        }
    }

    impl fmt::Debug for TokenStream {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("TokenStream ")?;
            f.debug_list().entries(self.clone()).finish()
        }
    }

    impl From<TokenTree> for TokenStream {
        fn from(tree: TokenTree) -> TokenStream {
            let mut stream = TokenStream::new();
            stream.__push(tree);
            stream
        }
    }

    impl FromIterator<TokenTree> for TokenStream {
        fn from_iter<I: IntoIterator<Item = TokenTree>>(trees: I) -> Self {
            let mut stream = TokenStream::new();
            stream.extend(trees);
            stream
        }
    }

    impl FromIterator<TokenStream> for TokenStream {
        fn from_iter<I: IntoIterator<Item = TokenStream>>(streams: I) -> Self {
            let mut stream = TokenStream::new();
            stream.extend(streams);
            stream
        }
    }

    impl Extend<TokenTree> for TokenStream {
        fn extend<I: IntoIterator<Item = TokenTree>>(&mut self, trees: I) {
            for tree in trees {
                self.__push(tree);
            }
        }
    }

    impl Extend<TokenStream> for TokenStream {
        fn extend<I: IntoIterator<Item = TokenStream>>(&mut self, streams: I) {
            for stream in streams {
                if self.is_empty() {
                    *self = stream;
                } else if let Some(trees) = stream.0 {
                    self.__trees().extend(Rc::unwrap_or_clone(trees));
                }
            }
        }
    }

    macro_rules! __extend_items {
        ($($item:ident)*) => {
            $(
                impl Extend<$item> for TokenStream {
                    fn extend<I: IntoIterator<Item = $item>>(&mut self, items: I) {
                        for item in items {
                            self.__push(TokenTree::$item(item));
                        }
                    }
                }
            )*
        };
    }

    __extend_items!(Group Literal Punct Ident);

    pub mod token_stream {
        use super::{Rc, TokenStream, TokenTree};

        #[derive(Clone)]
        pub struct IntoIter(crate::vec::IntoIter<TokenTree>);

        impl Iterator for IntoIter {
            type Item = TokenTree;

            fn next(&mut self) -> Option<TokenTree> {
                self.0.next().map(TokenTree::__alone)
            }

            fn size_hint(&self) -> (usize, Option<usize>) {
                self.0.size_hint()
            }

            fn count(self) -> usize {
                self.0.count()
            }
        }

        impl IntoIterator for TokenStream {
            type Item = TokenTree;
            type IntoIter = IntoIter;

            fn into_iter(self) -> IntoIter {
                let trees: Vec<TokenTree> = match self.0 {
                    Some(trees) => Rc::unwrap_or_clone(trees),
                    None => Vec::new(),
                };
                IntoIter(trees.into_iter())
            }
        }
    }

    /// A number that the compiler gives to a place in the source text and the names in scope
    /// there.
    #[derive(Copy, Clone)]
    pub struct Span(u32);

    impl !Send for Span {}
    impl !Sync for Span {}

    macro_rules! __diagnostic_method {
        ($name:ident, $level:expr) => {
            pub fn $name<T: Into<String>>(self, message: T) -> Diagnostic {
                Diagnostic::spanned(self, $level, message)
            }
        };
    }

    impl Span {
        pub fn call_site() -> Span {
            Span(0)
        }

        pub fn mixed_site() -> Span {
            Span(1)
        }

        pub fn def_site() -> Span {
            Span(2)
        }

        #[unstable(feature = "proc_macro_span")]
        pub fn parent(&self) -> Option<Span> {
            bridge::span(bridge::PARENT, *self)
        }

        #[unstable(feature = "proc_macro_span")]
        pub fn source(&self) -> Span {
            bridge::span(bridge::SOURCE, *self).unwrap_or(*self)
        }

        #[unstable(feature = "proc_macro_span")]
        pub fn byte_range(&self) -> Range<usize> {
            let (start, end) = bridge::numbers(bridge::BYTE_RANGE, *self);
            start..end
        }

        pub fn start(&self) -> Span {
            bridge::span(bridge::START, *self).unwrap_or(*self)
        }

        pub fn end(&self) -> Span {
            bridge::span(bridge::END, *self).unwrap_or(*self)
        }

        pub fn line(&self) -> usize {
            bridge::numbers(bridge::LINE_COLUMN, *self).0
        }

        pub fn column(&self) -> usize {
            bridge::numbers(bridge::LINE_COLUMN, *self).1
        }

        pub fn file(&self) -> String {
            bridge::span_text(bridge::FILE, *self).unwrap_or_default()
        }

        pub fn local_file(&self) -> Option<PathBuf> {
            bridge::span_text(bridge::LOCAL_FILE, *self).map(PathBuf::from)
        }

        #[unstable(feature = "proc_macro_span")]
        pub fn join(&self, other: Span) -> Option<Span> {
            let mut question = bridge::Writer::new(bridge::JOIN);
            question.number(self.0);
            question.number(other.0);
            bridge::ask_span(question)
        }

        pub fn resolved_at(&self, other: Span) -> Span {
            if self.0 == other.0 {
                return *self;
            }
            let mut question = bridge::Writer::new(bridge::RESOLVED_AT);
            question.number(self.0);
            question.number(other.0);
            bridge::ask_span(question).unwrap_or(*self)
        }

        pub fn located_at(&self, other: Span) -> Span {
            other.resolved_at(*self)
        }

        #[unstable(feature = "proc_macro_span")]
        pub fn eq(&self, other: &Span) -> bool {
            let mut question = bridge::Writer::new(bridge::SAME_SPAN);
            question.number(self.0);
            question.number(other.0);
            self.0 == other.0 || bridge::ask_span(question).is_some()
        }

        pub fn source_text(&self) -> Option<String> {
            bridge::span_text(bridge::SOURCE_TEXT, *self)
        }

        __diagnostic_method!(error, Level::Error);
        __diagnostic_method!(warning, Level::Warning);
        __diagnostic_method!(note, Level::Note);
        __diagnostic_method!(help, Level::Help);
    }

    impl fmt::Debug for Span {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let text = bridge::span_text(bridge::DEBUG_SPAN, *self);
            f.write_str(&text.unwrap_or_default())
        }
    }

    #[derive(Clone)]
    pub enum TokenTree {
        Group(Group),
        Ident(Ident),
        Punct(Punct),
        Literal(Literal),
    }

    impl !Send for TokenTree {}
    impl !Sync for TokenTree {}

    impl TokenTree {
        // A stream knows which of its tokens touch in the source text. A single token does not,
        // so what a macro builds of single ones is printed with spaces.
        fn __alone(mut self) -> TokenTree {
            match &mut self {
                TokenTree::Group(t) => t.touches = (false, false),
                TokenTree::Ident(t) => t.touches = false,
                TokenTree::Punct(t) => t.touches = false,
                TokenTree::Literal(t) => t.touches = false,
            }
            self
        }

        pub fn span(&self) -> Span {
            match self {
                TokenTree::Group(t) => t.span(),
                TokenTree::Ident(t) => t.span(),
                TokenTree::Punct(t) => t.span(),
                TokenTree::Literal(t) => t.span(),
            }
        }

        pub fn set_span(&mut self, span: Span) {
            match self {
                TokenTree::Group(t) => t.set_span(span),
                TokenTree::Ident(t) => t.set_span(span),
                TokenTree::Punct(t) => t.set_span(span),
                TokenTree::Literal(t) => t.set_span(span),
            }
        }
    }

    impl fmt::Debug for TokenTree {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                TokenTree::Group(t) => fmt::Debug::fmt(t, f),
                TokenTree::Ident(t) => fmt::Debug::fmt(t, f),
                TokenTree::Punct(t) => fmt::Debug::fmt(t, f),
                TokenTree::Literal(t) => fmt::Debug::fmt(t, f),
            }
        }
    }

    impl fmt::Display for TokenTree {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                TokenTree::Group(t) => fmt::Display::fmt(t, f),
                TokenTree::Ident(t) => fmt::Display::fmt(t, f),
                TokenTree::Punct(t) => fmt::Display::fmt(t, f),
                TokenTree::Literal(t) => fmt::Display::fmt(t, f),
            }
        }
    }

    impl From<Group> for TokenTree {
        fn from(g: Group) -> TokenTree {
            TokenTree::Group(g)
        }
    }

    impl From<Ident> for TokenTree {
        fn from(i: Ident) -> TokenTree {
            TokenTree::Ident(i)
        }
    }

    impl From<Punct> for TokenTree {
        fn from(p: Punct) -> TokenTree {
            TokenTree::Punct(p)
        }
    }

    impl From<Literal> for TokenTree {
        fn from(l: Literal) -> TokenTree {
            TokenTree::Literal(l)
        }
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub enum Delimiter {
        Parenthesis,
        Brace,
        Bracket,
        None,
    }

    #[derive(Clone)]
    pub struct Group {
        delimiter: Delimiter,
        stream: TokenStream,
        open: Span,
        close: Span,
        entire: Span,
        // Whether nothing separates the delimiters from the next token.
        touches: (bool, bool),
    }

    impl !Send for Group {}
    impl !Sync for Group {}

    impl Group {
        pub fn new(delimiter: Delimiter, stream: TokenStream) -> Group {
            let span = Span::call_site();
            Group {
                delimiter,
                stream,
                open: span,
                close: span,
                entire: span,
                touches: (false, false),
            }
        }

        pub fn delimiter(&self) -> Delimiter {
            self.delimiter
        }

        pub fn stream(&self) -> TokenStream {
            self.stream.clone()
        }

        pub fn span(&self) -> Span {
            self.entire
        }

        pub fn span_open(&self) -> Span {
            self.open
        }

        pub fn span_close(&self) -> Span {
            self.close
        }

        pub fn set_span(&mut self, span: Span) {
            self.open = span;
            self.close = span;
            self.entire = span;
        }
    }

    impl fmt::Display for Group {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let tree = TokenTree::Group(self.clone());
            fmt::Display::fmt(&TokenStream::from(tree), f)
        }
    }

    impl fmt::Debug for Group {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Group")
                .field("delimiter", &self.delimiter)
                .field("stream", &self.stream)
                .field("span", &self.entire)
                .finish()
        }
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub enum Spacing {
        Joint,
        Alone,
    }

    #[derive(Clone)]
    pub struct Punct {
        ch: char,
        spacing: Spacing,
        span: Span,
        touches: bool,
    }

    impl !Send for Punct {}
    impl !Sync for Punct {}

    impl Punct {
        pub fn new(ch: char, spacing: Spacing) -> Punct {
            if !"=<>!~+-*/%^&|@.,;:#$?'".contains(ch) {
                panic!("unsupported character `{:?}`", ch);
            }
            Punct {
                ch,
                spacing,
                span: Span::call_site(),
                touches: false,
            }
        }

        pub fn as_char(&self) -> char {
            self.ch
        }

        pub fn spacing(&self) -> Spacing {
            self.spacing
        }

        pub fn span(&self) -> Span {
            self.span
        }

        pub fn set_span(&mut self, span: Span) {
            self.span = span;
        }
    }

    impl fmt::Display for Punct {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            fmt::Write::write_char(f, self.ch)
        }
    }

    impl fmt::Debug for Punct {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Punct")
                .field("ch", &self.ch)
                .field("spacing", &self.spacing)
                .field("span", &self.span)
                .finish()
        }
    }

    impl PartialEq<char> for Punct {
        fn eq(&self, rhs: &char) -> bool {
            self.ch == *rhs
        }
    }

    impl PartialEq<Punct> for char {
        fn eq(&self, rhs: &Punct) -> bool {
            *self == rhs.ch
        }
    }

    #[derive(Clone)]
    pub struct Ident {
        name: Rc<str>,
        is_raw: bool,
        span: Span,
        touches: bool,
    }

    impl !Send for Ident {}
    impl !Sync for Ident {}

    impl Ident {
        pub fn new(string: &str, span: Span) -> Ident {
            Ident {
                name: bridge::identifier(string),
                is_raw: false,
                span,
                touches: false,
            }
        }

        pub fn new_raw(string: &str, span: Span) -> Ident {
            let is_path = matches!(string, "_" | "super" | "self" | "Self" | "crate" | "$crate");
            if is_path {
                panic!("`{}` cannot be a raw identifier", string);
            }
            Ident {
                is_raw: true,
                ..Ident::new(string, span)
            }
        }

        pub fn span(&self) -> Span {
            self.span
        }

        pub fn set_span(&mut self, span: Span) {
            self.span = span;
        }
    }

    impl fmt::Display for Ident {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            if self.is_raw {
                f.write_str("r#")?;
            }
            f.write_str(&self.name)
        }
    }

    impl fmt::Debug for Ident {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Ident")
                .field("ident", &self.to_string())
                .field("span", &self.span)
                .finish()
        }
    }

    #[derive(Clone)]
    pub struct Literal {
        text: Rc<str>,
        span: Span,
        touches: bool,
    }

    impl !Send for Literal {}
    impl !Sync for Literal {}

    macro_rules! __integers {
        ($($suffixed:ident $unsuffixed:ident $int:ident,)*) => {
            $(
                pub fn $suffixed(n: $int) -> Literal {
                    let mut text = n.to_string();
                    text.push_str(stringify!($int));
                    Literal::__new(&text)
                }

                pub fn $unsuffixed(n: $int) -> Literal {
                    Literal::__new(&n.to_string())
                }
            )*
        };
    }

    macro_rules! __floats {
        ($($suffixed:ident $unsuffixed:ident $float:ident,)*) => {
            $(
                pub fn $suffixed(n: $float) -> Literal {
                    if !n.is_finite() {
                        panic!("Invalid float literal {n}");
                    }
                    let mut text = n.to_string();
                    text.push_str(stringify!($float));
                    Literal::__new(&text)
                }

                pub fn $unsuffixed(n: $float) -> Literal {
                    if !n.is_finite() {
                        panic!("Invalid float literal {n}");
                    }
                    let mut text = n.to_string();
                    if !text.contains('.') {
                        text.push_str(".0");
                    }
                    Literal::__new(&text)
                }
            )*
        };
    }

    impl Literal {
        fn __new(text: &str) -> Literal {
            Literal {
                text: Rc::from(text),
                span: Span::call_site(),
                touches: false,
            }
        }

        __integers! {
            u8_suffixed u8_unsuffixed u8,
            u16_suffixed u16_unsuffixed u16,
            u32_suffixed u32_unsuffixed u32,
            u64_suffixed u64_unsuffixed u64,
            u128_suffixed u128_unsuffixed u128,
            usize_suffixed usize_unsuffixed usize,
            i8_suffixed i8_unsuffixed i8,
            i16_suffixed i16_unsuffixed i16,
            i32_suffixed i32_unsuffixed i32,
            i64_suffixed i64_unsuffixed i64,
            i128_suffixed i128_unsuffixed i128,
            isize_suffixed isize_unsuffixed isize,
        }

        __floats! {
            f32_suffixed f32_unsuffixed f32,
            f64_suffixed f64_unsuffixed f64,
        }

        pub fn string(string: &str) -> Literal {
            let mut text = String::from("\"");
            for ch in string.chars() {
                __escape_char(ch, '\'', &mut text);
            }
            text.push('"');
            Literal::__new(&text)
        }

        pub fn character(ch: char) -> Literal {
            let mut text = String::from("'");
            __escape_char(ch, '"', &mut text);
            text.push('\'');
            Literal::__new(&text)
        }

        pub fn byte_character(byte: u8) -> Literal {
            let mut text = String::from("b'");
            __escape_byte(byte, b'"', &mut text);
            text.push('\'');
            Literal::__new(&text)
        }

        pub fn byte_string(bytes: &[u8]) -> Literal {
            let mut text = String::from("b\"");
            for byte in bytes {
                __escape_byte(*byte, b'\'', &mut text);
            }
            text.push('"');
            Literal::__new(&text)
        }

        pub fn c_string(string: &CStr) -> Literal {
            let mut text = String::from("c\"");
            for chunk in string.to_bytes().utf8_chunks() {
                for ch in chunk.valid().chars() {
                    __escape_char(ch, '\'', &mut text);
                }
                for byte in chunk.invalid() {
                    __escape_byte(*byte, b'\'', &mut text);
                }
            }
            text.push('"');
            Literal::__new(&text)
        }

        pub fn span(&self) -> Span {
            self.span
        }

        pub fn set_span(&mut self, span: Span) {
            self.span = span;
        }

        #[unstable(feature = "proc_macro_span")]
        pub fn subspan<R: RangeBounds<usize>>(&self, range: R) -> Option<Span> {
            let start = match range.start_bound() {
                Bound::Included(n) => *n,
                Bound::Excluded(n) => n.checked_add(1)?,
                Bound::Unbounded => 0,
            };
            let end = match range.end_bound() {
                Bound::Included(n) => n.checked_add(1)?,
                Bound::Excluded(n) => *n,
                Bound::Unbounded => usize::MAX,
            };
            let mut question = bridge::Writer::new(bridge::SUBSPAN);
            question.number(self.span.0);
            question.number(u32::try_from(start).ok()?);
            question.number(u32::try_from(end).unwrap_or(u32::MAX));
            bridge::ask_span(question)
        }

        /// The kind, the text between the quotes or the digits, and the suffix.
        fn __parts(&self) -> (String, &str, &str) {
            let text: &str = &self.text;
            let Some(open) = text.find(['"', '\'']) else {
                let digits = text.strip_prefix('-').unwrap_or(text);
                let is_radix = digits.starts_with("0x")
                    || digits.starts_with("0o")
                    || digits.starts_with("0b");
                let is_hex = digits.starts_with("0x");
                let is_suffix = |c: char| match c {
                    'e' | 'E' => is_radix && !is_hex,
                    'x' | 'o' | 'b' => !is_radix,
                    'a'..='f' | 'A'..='F' => !is_hex,
                    _ => c.is_alphabetic(),
                };
                let start = if is_radix { 2 } else { 0 };
                let sign = text.len() - digits.len();
                let end = match digits[start..].find(is_suffix) {
                    Some(i) => sign + start + i,
                    None => text.len(),
                };
                let (symbol, suffix) = text.split_at(end);
                let is_float = suffix.starts_with('f')
                    || !is_radix && symbol.contains(['.', 'e', 'E']);
                let kind = if is_float { "Float" } else { "Integer" };
                return (String::from(kind), symbol, suffix);
            };
            let (prefix, rest) = text.split_at(open);
            let quote = if rest.starts_with('"') { '"' } else { '\'' };
            let hashes = prefix.bytes().filter(|b| *b == b'#').count();
            let close = rest.rfind(quote).unwrap_or(0);
            let symbol = rest.get(1..close).unwrap_or("");
            let suffix = rest.get(close + 1 + hashes..).unwrap_or("");
            let name = match (prefix.trim_end_matches('#'), quote) {
                ("", '\'') => "Char",
                ("b", '\'') => "Byte",
                ("", _) => "Str",
                ("r", _) => "StrRaw",
                ("b", _) => "ByteStr",
                ("br", _) => "ByteStrRaw",
                ("c", _) => "CStr",
                _ => "CStrRaw",
            };
            let mut kind = String::from(name);
            if name.ends_with("Raw") {
                kind.push('(');
                kind.push_str(&hashes.to_string());
                kind.push(')');
            }
            (kind, symbol, suffix)
        }
    }

    impl FromStr for Literal {
        type Err = LexError;

        fn from_str(src: &str) -> Result<Self, LexError> {
            let mut question = bridge::Writer::new(bridge::LEX_LITERAL);
            question.text(src);
            let answer = __pipe::ask(question);
            let mut answer = bridge::Reader::new(&answer);
            match answer.byte() {
                1 => Ok(Literal::__new(src)),
                _ => Err(LexError(String::from(answer.text()))),
            }
        }
    }

    impl fmt::Display for Literal {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.text)
        }
    }

    impl fmt::Debug for Literal {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let (kind, symbol, suffix) = self.__parts();
            let suffix = if suffix.is_empty() { None } else { Some(suffix) };
            f.debug_struct("Literal")
                .field("kind", &format_args!("{}", kind))
                .field("symbol", &symbol)
                .field("suffix", &format_args!("{:?}", suffix))
                .field("span", &self.span)
                .finish()
        }
    }

    /// Adds a character of a literal in which the quote `other` stands for itself.
    fn __escape_char(ch: char, other: char, out: &mut String) {
        if ch == other {
            out.push(ch);
        } else {
            for c in ch.escape_debug() {
                out.push(c);
            }
        }
    }

    fn __escape_byte(byte: u8, other: u8, out: &mut String) {
        if byte == 0 {
            out.push_str("\\0");
        } else if byte == other {
            out.push(byte as char);
        } else {
            for b in byte.escape_ascii() {
                out.push(b as char);
            }
        }
    }

    #[derive(Copy, Clone, Debug)]
    #[non_exhaustive]
    pub enum Level {
        Error,
        Warning,
        Note,
        Help,
    }

    pub trait MultiSpan {
        fn into_spans(self) -> Vec<Span>;
    }

    impl MultiSpan for Span {
        fn into_spans(self) -> Vec<Span> {
            vec![self]
        }
    }

    impl MultiSpan for Vec<Span> {
        fn into_spans(self) -> Vec<Span> {
            self
        }
    }

    impl<'a> MultiSpan for &'a [Span] {
        fn into_spans(self) -> Vec<Span> {
            self.to_vec()
        }
    }

    #[derive(Clone, Debug)]
    pub struct Diagnostic {
        level: Level,
        message: String,
        spans: Vec<Span>,
        children: Vec<Diagnostic>,
    }

    macro_rules! __child_methods {
        ($($spanned:ident $regular:ident $level:expr;)*) => {
            $(
                pub fn $spanned<S: MultiSpan, T: Into<String>>(
                    mut self,
                    spans: S,
                    message: T,
                ) -> Diagnostic {
                    self.children.push(Diagnostic::spanned(spans, $level, message));
                    self
                }

                pub fn $regular<T: Into<String>>(mut self, message: T) -> Diagnostic {
                    self.children.push(Diagnostic::new($level, message));
                    self
                }
            )*
        };
    }

    mod children {
        use super::Diagnostic;

        #[derive(Debug, Clone)]
        pub struct Children<'a>(pub(super) crate::slice::Iter<'a, Diagnostic>);

        impl<'a> Iterator for Children<'a> {
            type Item = &'a Diagnostic;

            fn next(&mut self) -> Option<Self::Item> {
                self.0.next()
            }
        }
    }
    use self::children::Children;

    impl Diagnostic {
        #[unstable(feature = "proc_macro_diagnostic")]
        pub fn new<T: Into<String>>(level: Level, message: T) -> Diagnostic {
            Diagnostic {
                level,
                message: message.into(),
                spans: Vec::new(),
                children: Vec::new(),
            }
        }

        #[unstable(feature = "proc_macro_diagnostic")]
        pub fn spanned<S: MultiSpan, T: Into<String>>(
            spans: S,
            level: Level,
            message: T,
        ) -> Diagnostic {
            Diagnostic {
                spans: spans.into_spans(),
                ..Diagnostic::new(level, message)
            }
        }

        __child_methods! {
            span_error error Level::Error;
            span_warning warning Level::Warning;
            span_note note Level::Note;
            span_help help Level::Help;
        }

        #[unstable(feature = "proc_macro_diagnostic")]
        pub fn level(&self) -> Level {
            self.level
        }

        #[unstable(feature = "proc_macro_diagnostic")]
        pub fn set_level(&mut self, level: Level) {
            self.level = level;
        }

        #[unstable(feature = "proc_macro_diagnostic")]
        pub fn message(&self) -> &str {
            &self.message
        }

        #[unstable(feature = "proc_macro_diagnostic")]
        pub fn set_message<T: Into<String>>(&mut self, message: T) {
            self.message = message.into();
        }

        #[unstable(feature = "proc_macro_diagnostic")]
        pub fn spans(&self) -> &[Span] {
            &self.spans
        }

        #[unstable(feature = "proc_macro_diagnostic")]
        pub fn set_spans<S: MultiSpan>(&mut self, spans: S) {
            self.spans = spans.into_spans();
        }

        #[unstable(feature = "proc_macro_diagnostic")]
        pub fn children(&self) -> Children<'_> {
            Children(self.children.iter())
        }

        #[unstable(feature = "proc_macro_diagnostic")]
        pub fn emit(self) {
            let mut question = bridge::Writer::new(bridge::REPORT);
            self.__write(&mut question);
            question.number(self.children.len() as u32);
            for child in &self.children {
                child.__write(&mut question);
            }
            __pipe::ask(question);
        }

        fn __write(&self, out: &mut bridge::Writer) {
            out.number(match self.level {
                Level::Error => 0,
                Level::Warning => 1,
                Level::Note => 2,
                Level::Help => 3,
            });
            out.text(&self.message);
            out.number(self.spans.len() as u32);
            for span in &self.spans {
                out.number(span.0);
            }
        }
    }

    /// What the macros read apart from their tokens.
    pub mod tracked {
        use crate::env::VarError;
        use crate::ffi::OsStr;
        use crate::path::Path;

        pub fn env_var<K: AsRef<OsStr> + AsRef<str>>(key: K) -> Result<String, VarError> {
            let key: &str = key.as_ref();
            crate::env::var(key)
        }

        // TODO: the driver does not know the paths yet.
        pub fn path<P: AsRef<Path>>(path: P) {
            let _ = path.as_ref();
        }
    }

    /// The exchange with the compiler. A message is its length, four bytes, and its contents:
    /// a byte that tells its kind, and fields. A number has seven bits in each byte, the lowest
    /// ones first, and the high bit in all but its last byte. A text is its length and its
    /// bytes. A stream is its tokens and a zero.
    pub mod bridge {
        use super::*;
        use crate::sync::OnceLock;

        pub(super) const DONE: u8 = 0;
        pub(super) const LEX: u8 = 1;
        pub(super) const LEX_LITERAL: u8 = 2;
        pub(super) const PRINT: u8 = 3;
        pub(super) const EXPAND: u8 = 4;
        pub(super) const NORMALIZE: u8 = 5;
        pub(super) const REPORT: u8 = 6;
        pub(super) const JOIN: u8 = 7;
        pub(super) const RESOLVED_AT: u8 = 8;
        pub(super) const SAME_SPAN: u8 = 9;
        pub(super) const SUBSPAN: u8 = 10;
        pub(super) const PARENT: u8 = 11;
        pub(super) const SOURCE: u8 = 12;
        pub(super) const START: u8 = 13;
        pub(super) const END: u8 = 14;
        pub(super) const BYTE_RANGE: u8 = 15;
        pub(super) const LINE_COLUMN: u8 = 16;
        pub(super) const FILE: u8 = 17;
        pub(super) const LOCAL_FILE: u8 = 18;
        pub(super) const SOURCE_TEXT: u8 = 19;
        pub(super) const DEBUG_SPAN: u8 = 20;

        const GROUP: u8 = 1;
        const PUNCT: u8 = 2;
        const IDENT: u8 = 3;
        const LITERAL: u8 = 4;
        /// Nothing separates the token from the next one.
        const TOUCHES: u8 = 8;
        /// A punctuation character that the next one can continue, a raw identifier.
        const FLAG: u8 = 16;

        /// Begins an answer to `EXPAND` that is a request for another macro of the crate. The
        /// next answer comes after its expansion.
        pub(super) const NESTED: u8 = 2;

        /// Gets the name of a function, the arguments, and what an attribute applies to.
        type Run = fn(&str, TokenStream, TokenStream) -> TokenStream;

        static RUN: OnceLock<Run> = OnceLock::new();

        /// Expands macros with `run` until the compiler has no more.
        #[unstable(feature = "proc_macro_internals")]
        pub fn serve(run: Run) {
            let _ = RUN.set(run);
            __pipe::open();
            while let Some(request) = __pipe::receive() {
                expand(&request);
            }
        }

        pub(super) fn expand(request: &[u8]) {
            let mut request = Reader::new(request);
            let name = request.text();
            let args = request.stream();
            let item = request.stream();
            let mut answer = Writer::new(DONE);
            answer.stream(&RUN.get().unwrap()(name, args, item));
            __pipe::send(&answer.0);
        }

        pub(super) struct Writer(pub(super) Vec<u8>);

        impl Writer {
            pub(super) fn new(kind: u8) -> Writer {
                Writer(vec![kind])
            }

            pub(super) fn number(&mut self, n: u32) {
                let mut n = n;
                while n > 127 {
                    self.0.push((n & 127) as u8 | 128);
                    n >>= 7;
                }
                self.0.push(n as u8);
            }

            pub(super) fn text(&mut self, text: &str) {
                self.number(text.len() as u32);
                self.0.extend_from_slice(text.as_bytes());
            }

            pub(super) fn stream(&mut self, stream: &TokenStream) {
                if let Some(trees) = &stream.0 {
                    for tree in trees.iter() {
                        self.tree(tree);
                    }
                }
                self.0.push(0);
            }

            fn tree(&mut self, tree: &TokenTree) {
                let touch = |touches: bool| if touches { TOUCHES } else { 0 };
                match tree {
                    TokenTree::Group(g) => {
                        self.0.push(GROUP | touch(g.touches.0));
                        self.0.push(match g.delimiter {
                            Delimiter::Parenthesis => 0,
                            Delimiter::Bracket => 1,
                            Delimiter::Brace => 2,
                            Delimiter::None => 3,
                        });
                        self.number(g.open.0);
                        self.stream(&g.stream);
                        self.0.push(touch(g.touches.1));
                        self.number(g.close.0);
                        self.number(g.entire.0);
                    }
                    TokenTree::Punct(p) => {
                        let is_joint = p.spacing == Spacing::Joint;
                        let joint = if is_joint { FLAG } else { 0 };
                        self.0.push(PUNCT | joint | touch(p.touches));
                        self.0.push(p.ch as u8);
                        self.number(p.span.0);
                    }
                    TokenTree::Ident(i) => {
                        let raw = if i.is_raw { FLAG } else { 0 };
                        self.0.push(IDENT | raw | touch(i.touches));
                        self.text(&i.name);
                        self.number(i.span.0);
                    }
                    TokenTree::Literal(l) => {
                        self.0.push(LITERAL | touch(l.touches));
                        self.text(&l.text);
                        self.number(l.span.0);
                    }
                }
            }
        }

        pub(super) struct Reader<'a> {
            bytes: &'a [u8],
        }

        impl<'a> Reader<'a> {
            pub(super) fn new(bytes: &'a [u8]) -> Reader<'a> {
                Reader { bytes }
            }

            pub(super) fn byte(&mut self) -> u8 {
                let (first, rest) = self.bytes.split_first().expect("a message ends early");
                self.bytes = rest;
                *first
            }

            pub(super) fn number(&mut self) -> u32 {
                let mut n = 0u32;
                let mut shift = 0u32;
                loop {
                    let byte = self.byte();
                    n |= u32::from(byte & 127) << shift;
                    if byte < 128 {
                        return n;
                    }
                    shift += 7;
                }
            }

            pub(super) fn text(&mut self) -> &'a str {
                let len = self.number() as usize;
                let (text, rest) = self.bytes.split_at(len);
                self.bytes = rest;
                crate::str::from_utf8(text).expect("a message has invalid text")
            }

            fn span(&mut self) -> Span {
                Span(self.number())
            }

            pub(super) fn stream(&mut self) -> TokenStream {
                let mut trees: Vec<TokenTree> = Vec::new();
                loop {
                    let tag = self.byte();
                    if tag == 0 {
                        break;
                    }
                    trees.push(self.tree(tag));
                }
                if trees.is_empty() {
                    TokenStream(None)
                } else {
                    TokenStream(Some(Rc::new(trees)))
                }
            }

            fn tree(&mut self, tag: u8) -> TokenTree {
                let touches = tag & TOUCHES != 0;
                let flag = tag & FLAG != 0;
                match tag & 7 {
                    GROUP => {
                        let delimiter = match self.byte() {
                            0 => Delimiter::Parenthesis,
                            1 => Delimiter::Bracket,
                            2 => Delimiter::Brace,
                            _ => Delimiter::None,
                        };
                        let open = self.span();
                        let stream = self.stream();
                        let after = self.byte() != 0;
                        let close = self.span();
                        let entire = self.span();
                        TokenTree::Group(Group {
                            delimiter,
                            stream,
                            open,
                            close,
                            entire,
                            touches: (touches, after),
                        })
                    }
                    PUNCT => {
                        let ch = self.byte() as char;
                        let spacing = if flag { Spacing::Joint } else { Spacing::Alone };
                        let span = self.span();
                        TokenTree::Punct(Punct {
                            ch,
                            spacing,
                            span,
                            touches,
                        })
                    }
                    IDENT => {
                        let name = Rc::from(self.text());
                        let span = self.span();
                        TokenTree::Ident(Ident {
                            name,
                            is_raw: flag,
                            span,
                            touches,
                        })
                    }
                    _ => {
                        let text = Rc::from(self.text());
                        let span = self.span();
                        TokenTree::Literal(Literal {
                            text,
                            span,
                            touches,
                        })
                    }
                }
            }
        }

        /// The number of a span after a one, or a zero.
        pub(super) fn ask_span(question: Writer) -> Option<Span> {
            let answer = __pipe::ask(question);
            let mut answer = Reader::new(&answer);
            match answer.byte() {
                1 => Some(answer.span()),
                _ => None,
            }
        }

        fn about(kind: u8, span: Span) -> Writer {
            let mut question = Writer::new(kind);
            question.number(span.0);
            question
        }

        pub(super) fn span(kind: u8, span: Span) -> Option<Span> {
            ask_span(about(kind, span))
        }

        pub(super) fn numbers(kind: u8, span: Span) -> (usize, usize) {
            let answer = __pipe::ask(about(kind, span));
            let mut answer = Reader::new(&answer);
            let first = answer.number() as usize;
            (first, answer.number() as usize)
        }

        pub(super) fn span_text(kind: u8, span: Span) -> Option<String> {
            let answer = __pipe::ask(about(kind, span));
            let mut answer = Reader::new(&answer);
            match answer.byte() {
                1 => Some(String::from(answer.text())),
                _ => None,
            }
        }

        /// The name of an identifier. Panics if `string` is none.
        pub(super) fn identifier(string: &str) -> Rc<str> {
            let is_start = |b: u8| b == b'_' || b.is_ascii_alphabetic();
            let bytes = string.as_bytes();
            if string.is_ascii() || string == "$crate" {
                let is_name = !bytes.is_empty()
                    && is_start(bytes[0])
                    && bytes.iter().all(|b| is_start(*b) || b.is_ascii_digit());
                if is_name || string == "$crate" {
                    return Rc::from(string);
                }
            } else {
                let mut question = Writer::new(NORMALIZE);
                question.text(string);
                let answer = __pipe::ask(question);
                let mut answer = Reader::new(&answer);
                if answer.byte() == 1 {
                    return Rc::from(answer.text());
                }
            }
            panic!("`{:?}` is not a valid identifier", string)
        }
    }

    /// The pipes to the compiler. What the macros print goes to the standard error, and they
    /// read nothing from the standard input.
    mod __pipe {
        use super::bridge::Writer;
        use crate::sync::atomic::{AtomicI32, Ordering};

        static INPUT: AtomicI32 = AtomicI32::new(-1);
        static OUTPUT: AtomicI32 = AtomicI32::new(-1);

        #[cfg(not(windows))]
        mod c {
            unsafe extern "C" {
                pub fn dup(fd: i32) -> i32;
                pub fn dup2(from: i32, to: i32) -> i32;
                pub fn close(fd: i32) -> i32;
                pub fn open(path: *const u8, flags: i32, ...) -> i32;
                pub fn fcntl(fd: i32, command: i32, ...) -> i32;
                pub fn read(fd: i32, bytes: *mut u8, len: usize) -> isize;
                pub fn write(fd: i32, bytes: *const u8, len: usize) -> isize;
            }

            pub const NOTHING: &[u8] = b"/dev/null\0";

            /// Programs that the macros start do not get the pipe.
            pub unsafe fn keep(fd: i32) {
                const F_SETFD: i32 = 2;
                const FD_CLOEXEC: i32 = 1;
                unsafe { fcntl(fd, F_SETFD, FD_CLOEXEC) };
            }
        }

        #[cfg(windows)]
        mod c {
            unsafe extern "C" {
                #[link_name = "_dup"]
                pub fn dup(fd: i32) -> i32;
                #[link_name = "_dup2"]
                pub fn dup2(from: i32, to: i32) -> i32;
                #[link_name = "_close"]
                pub fn close(fd: i32) -> i32;
                #[link_name = "_open"]
                pub fn open(path: *const u8, flags: i32, ...) -> i32;
                #[link_name = "_setmode"]
                fn set_mode(fd: i32, mode: i32) -> i32;
                #[link_name = "_read"]
                fn read_u32(fd: i32, bytes: *mut u8, len: u32) -> i32;
                #[link_name = "_write"]
                fn write_u32(fd: i32, bytes: *const u8, len: u32) -> i32;
            }

            pub const NOTHING: &[u8] = b"NUL\0";

            const MOST: usize = 1 << 20;

            pub unsafe fn read(fd: i32, bytes: *mut u8, len: usize) -> isize {
                let len = if len < MOST { len } else { MOST };
                unsafe { read_u32(fd, bytes, len as u32) as isize }
            }

            pub unsafe fn write(fd: i32, bytes: *const u8, len: usize) -> isize {
                let len = if len < MOST { len } else { MOST };
                unsafe { write_u32(fd, bytes, len as u32) as isize }
            }

            pub unsafe fn keep(fd: i32) {
                const O_BINARY: i32 = 0x8000;
                unsafe { set_mode(fd, O_BINARY) };
            }
        }

        pub fn is_open() -> bool {
            OUTPUT.load(Ordering::Relaxed) >= 0
        }

        pub fn open() {
            // SAFETY: the calls get descriptors of this program and a path that ends with a zero.
            unsafe {
                let (input, output) = (c::dup(0), c::dup(1));
                c::keep(input);
                c::keep(output);
                c::dup2(2, 1);
                let nothing = c::open(c::NOTHING.as_ptr(), 0);
                if nothing > 0 {
                    c::dup2(nothing, 0);
                    c::close(nothing);
                }
                INPUT.store(input, Ordering::Relaxed);
                OUTPUT.store(output, Ordering::Relaxed);
            }
        }

        /// Fills `bytes`; false at the end of the input.
        fn fill(bytes: &mut [u8]) -> bool {
            let fd = INPUT.load(Ordering::Relaxed);
            let mut done = 0;
            while done < bytes.len() {
                let rest = &mut bytes[done..];
                // SAFETY: the pointer and the length are those of `rest`.
                let n = unsafe { c::read(fd, rest.as_mut_ptr(), rest.len()) };
                if n > 0 {
                    done += n as usize;
                } else if n == 0 || !is_interrupted() {
                    return false;
                }
            }
            true
        }

        fn is_interrupted() -> bool {
            crate::io::Error::last_os_error().kind() == crate::io::ErrorKind::Interrupted
        }

        pub fn receive() -> Option<Vec<u8>> {
            let mut len = [0u8; 4];
            if !fill(&mut len) {
                return None;
            }
            let mut message = vec![0u8; u32::from_le_bytes(len) as usize];
            if !fill(&mut message) {
                return None;
            }
            Some(message)
        }

        pub fn send(message: &[u8]) {
            let fd = OUTPUT.load(Ordering::Relaxed);
            let mut bytes = (message.len() as u32).to_le_bytes().to_vec();
            bytes.extend_from_slice(message);
            let mut done = 0;
            while done < bytes.len() {
                let rest = &bytes[done..];
                // SAFETY: the pointer and the length are those of `rest`.
                let n = unsafe { c::write(fd, rest.as_ptr(), rest.len()) };
                if n > 0 {
                    done += n as usize;
                } else if n == 0 || !is_interrupted() {
                    // The compiler has ended.
                    crate::process::exit(1);
                }
            }
        }

        pub fn ask(question: Writer) -> Vec<u8> {
            if !is_open() {
                panic!("procedural macro API is used outside of a procedural macro");
            }
            send(&question.0);
            answer()
        }

        pub fn answer() -> Vec<u8> {
            receive().unwrap_or_else(|| crate::process::exit(1))
        }
    }
}
