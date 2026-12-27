/// Values as text.
pub mod fmt {
    use crate::cell::Cell;
    use crate::iter::{IntoIterator, Iterator};
    use crate::marker::PhantomData;
    use crate::mem::{self, MaybeUninit};
    use crate::ops::{Fn, FnOnce};
    use crate::option::Option::{self, None, Some};
    use crate::result::Result::{Err, Ok};

    pub type Result = crate::result::Result<(), Error>;

    #[derive(Copy, Clone, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
    pub struct Error;

    impl Display for Error {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            f.pad("an error occurred when formatting an argument")
        }
    }

    pub trait Write {
        fn write_str(&mut self, s: &str) -> Result;
        fn write_char(&mut self, c: char) -> Result {
            self.write_str(c.encode_utf8(&mut [0; 4]))
        }
        fn write_fmt(mut self: &mut Self, args: Arguments<'_>) -> Result {
            write(&mut self, args)
        }
    }

    impl<W: Write + ?Sized> Write for &mut W {
        fn write_str(&mut self, s: &str) -> Result {
            (**self).write_str(s)
        }
        fn write_char(&mut self, c: char) -> Result {
            (**self).write_char(c)
        }
        fn write_fmt(&mut self, args: Arguments<'_>) -> Result {
            (**self).write_fmt(args)
        }
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub enum Alignment {
        Left,
        Right,
        Center,
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub enum Sign {
        Plus,
        Minus,
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub enum DebugAsHex {
        Lower,
        Upper,
    }

    // The bits of `FormattingOptions::flags`, which the compiler also uses in templates.
    const FILL: u32 = (1 << 21) - 1;
    const SIGN_PLUS: u32 = 1 << 21;
    const SIGN_MINUS: u32 = 1 << 22;
    const ALTERNATE: u32 = 1 << 23;
    const ZERO_PAD: u32 = 1 << 24;
    const DEBUG_LOWER_HEX: u32 = 1 << 25;
    const DEBUG_UPPER_HEX: u32 = 1 << 26;
    const HAS_WIDTH: u32 = 1 << 27;
    const HAS_PRECISION: u32 = 1 << 28;
    const ALIGN_LEFT: u32 = 0 << 29;
    const ALIGN_RIGHT: u32 = 1 << 29;
    const ALIGN_CENTER: u32 = 2 << 29;
    const NO_ALIGN: u32 = 3 << 29;

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct FormattingOptions {
        flags: u32,
        width: u16,
        precision: u16,
    }

    impl FormattingOptions {
        #[unstable(feature = "formatting_options")]
        pub const fn new() -> Self {
            FormattingOptions { flags: ' ' as u32 | NO_ALIGN, width: 0, precision: 0 }
        }

        const fn set(&mut self, mask: u32, bits: u32) -> &mut Self {
            self.flags = self.flags & !mask | bits;
            self
        }
        const fn has(&self, flag: u32) -> bool {
            self.flags & flag != 0
        }

        #[unstable(feature = "formatting_options")]
        pub const fn sign(&mut self, sign: Option<Sign>) -> &mut Self {
            let bits = match sign {
                None => 0,
                Some(Sign::Plus) => SIGN_PLUS,
                Some(Sign::Minus) => SIGN_MINUS,
            };
            self.set(SIGN_PLUS | SIGN_MINUS, bits)
        }
        #[unstable(feature = "formatting_options")]
        pub const fn sign_aware_zero_pad(&mut self, sign_aware_zero_pad: bool) -> &mut Self {
            self.set(ZERO_PAD, if sign_aware_zero_pad { ZERO_PAD } else { 0 })
        }
        #[unstable(feature = "formatting_options")]
        pub const fn alternate(&mut self, alternate: bool) -> &mut Self {
            self.set(ALTERNATE, if alternate { ALTERNATE } else { 0 })
        }
        #[unstable(feature = "formatting_options")]
        pub const fn fill(&mut self, fill: char) -> &mut Self {
            self.set(FILL, fill as u32)
        }
        #[unstable(feature = "formatting_options")]
        pub const fn align(&mut self, align: Option<Alignment>) -> &mut Self {
            let bits = match align {
                Some(Alignment::Left) => ALIGN_LEFT,
                Some(Alignment::Right) => ALIGN_RIGHT,
                Some(Alignment::Center) => ALIGN_CENTER,
                None => NO_ALIGN,
            };
            self.set(NO_ALIGN, bits)
        }
        #[unstable(feature = "formatting_options")]
        pub const fn width(&mut self, width: Option<u16>) -> &mut Self {
            let (flag, value) = match width {
                Some(width) => (HAS_WIDTH, width),
                None => (0, 0),
            };
            self.width = value;
            self.set(HAS_WIDTH, flag)
        }
        #[unstable(feature = "formatting_options")]
        pub const fn precision(&mut self, precision: Option<u16>) -> &mut Self {
            let (flag, value) = match precision {
                Some(precision) => (HAS_PRECISION, precision),
                None => (0, 0),
            };
            self.precision = value;
            self.set(HAS_PRECISION, flag)
        }
        #[unstable(feature = "formatting_options")]
        pub const fn debug_as_hex(&mut self, debug_as_hex: Option<DebugAsHex>) -> &mut Self {
            let bits = match debug_as_hex {
                None => 0,
                Some(DebugAsHex::Lower) => DEBUG_LOWER_HEX,
                Some(DebugAsHex::Upper) => DEBUG_UPPER_HEX,
            };
            self.set(DEBUG_LOWER_HEX | DEBUG_UPPER_HEX, bits)
        }

        #[unstable(feature = "formatting_options")]
        pub const fn get_sign(&self) -> Option<Sign> {
            if self.has(SIGN_PLUS) {
                Some(Sign::Plus)
            } else if self.has(SIGN_MINUS) {
                Some(Sign::Minus)
            } else {
                None
            }
        }
        #[unstable(feature = "formatting_options")]
        pub const fn get_sign_aware_zero_pad(&self) -> bool {
            self.has(ZERO_PAD)
        }
        #[unstable(feature = "formatting_options")]
        pub const fn get_alternate(&self) -> bool {
            self.has(ALTERNATE)
        }
        #[unstable(feature = "formatting_options")]
        pub const fn get_fill(&self) -> char {
            // SAFETY: the bits come from a character.
            unsafe { char::from_u32_unchecked(self.flags & FILL) }
        }
        #[unstable(feature = "formatting_options")]
        pub const fn get_align(&self) -> Option<Alignment> {
            match self.flags & NO_ALIGN {
                ALIGN_LEFT => Some(Alignment::Left),
                ALIGN_RIGHT => Some(Alignment::Right),
                ALIGN_CENTER => Some(Alignment::Center),
                _ => None,
            }
        }
        #[unstable(feature = "formatting_options")]
        pub const fn get_width(&self) -> Option<u16> {
            if self.has(HAS_WIDTH) { Some(self.width) } else { None }
        }
        #[unstable(feature = "formatting_options")]
        pub const fn get_precision(&self) -> Option<u16> {
            if self.has(HAS_PRECISION) { Some(self.precision) } else { None }
        }
        #[unstable(feature = "formatting_options")]
        pub const fn get_debug_as_hex(&self) -> Option<DebugAsHex> {
            if self.has(DEBUG_LOWER_HEX) {
                Some(DebugAsHex::Lower)
            } else if self.has(DEBUG_UPPER_HEX) {
                Some(DebugAsHex::Upper)
            } else {
                None
            }
        }
        #[unstable(feature = "formatting_options")]
        pub const fn create_formatter<'a>(self, write: &'a mut (dyn Write + 'a)) -> Formatter<'a> {
            Formatter { options: self, buf: write }
        }
    }

    impl Default for FormattingOptions {
        fn default() -> Self {
            FormattingOptions::new()
        }
    }

    /// What the expansion of `format_args!` names.
    pub(crate) mod rt {
        use super::*;

        #[derive(Copy, Clone)]
        pub struct Argument<'a> {
            value: *const (),
            /// `None` for a width or a precision, which is `value` itself.
            formatter: Option<unsafe fn(*const (), &mut Formatter<'_>) -> Result>,
            lifetime: PhantomData<&'a ()>,
        }

        macro_rules! constructors {
            ($($name:ident $trait:ident;)*) => { $(
                #[inline]
                pub const fn $name<T: $trait>(value: &T) -> Argument<'_> {
                    let formatter: fn(&T, &mut Formatter<'_>) -> Result = <T as $trait>::fmt;
                    Argument {
                        value: value as *const T as *const (),
                        // SAFETY: the function gets the address of a `T`.
                        formatter: Some(unsafe { mem::transmute(formatter) }),
                        lifetime: PhantomData,
                    }
                }
            )* };
        }

        impl Argument<'_> {
            constructors! {
                new_display Display;
                new_debug Debug;
                new_octal Octal;
                new_lower_hex LowerHex;
                new_upper_hex UpperHex;
                new_pointer Pointer;
                new_binary Binary;
                new_lower_exp LowerExp;
                new_upper_exp UpperExp;
            }

            #[track_caller]
            pub const fn from_usize(count: &usize) -> Argument<'_> {
                if *count > u16::MAX as usize {
                    panic!("Formatting argument out of range");
                }
                let value = crate::ptr::without_provenance(*count);
                Argument { value, formatter: None, lifetime: PhantomData }
            }

            pub(super) fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                match self.formatter {
                    // SAFETY: the function and the address were given together.
                    Some(formatter) => unsafe { formatter(self.value, f) },
                    None => Ok(()),
                }
            }
            pub(super) fn count(&self) -> u16 {
                self.value.addr() as u16
            }
        }
    }

    /// The bytes that the compiler makes of a format string:
    /// - 0: the end;
    /// - 1 to 127: a text of this length;
    /// - 128: the length of a text in two bytes, and the text;
    /// - 192 and more: a placeholder. The bits 1, 2, 4, and 8 stand for the fields that follow:
    ///   the flags (four bytes), the width, the precision, and the index of the argument (two
    ///   bytes each). With the bits 16 and 32 the width and the precision are the indices of
    ///   the arguments that hold them. Without an index it is the next argument.
    struct Template(*const u8);

    // SAFETY of the calls: the compiler ends each template with a zero.
    impl Template {
        unsafe fn bytes<const N: usize>(&mut self) -> [u8; N] {
            unsafe {
                let bytes = (self.0 as *const [u8; N]).read();
                self.0 = self.0.add(N);
                bytes
            }
        }
        unsafe fn u16(&mut self) -> u16 {
            u16::from_le_bytes(unsafe { self.bytes() })
        }
        /// The text that starts with the byte `n`, or `None` for a placeholder.
        unsafe fn text(&mut self, n: u8) -> Option<&'static str> {
            let len = match n {
                0..=127 => n as usize,
                128 => unsafe { self.u16() as usize },
                _ => return None,
            };
            unsafe {
                let bytes = crate::slice::from_raw_parts(self.0, len);
                self.0 = self.0.add(len);
                Some(crate::str::from_utf8_unchecked(bytes))
            }
        }
    }

    #[derive(Copy, Clone)]
    pub struct Arguments<'a> {
        /// The template, or the text if there are no arguments.
        template: *const u8,
        /// The first argument, or twice the length of the text plus one.
        args: *const rt::Argument<'a>,
    }

    impl<'a> Arguments<'a> {
        #[inline]
        pub const unsafe fn new<const N: usize, const M: usize>(
            template: &'a [u8; N],
            args: &'a [rt::Argument<'a>; M],
        ) -> Arguments<'a> {
            Arguments {
                template: template as *const [u8; N] as *const u8,
                args: args as *const [rt::Argument<'a>; M] as *const rt::Argument<'a>,
            }
        }
        #[inline]
        #[unstable(feature = "fmt_arguments_from_str")]
        pub const fn from_str(s: &'static str) -> Arguments<'a> {
            let args = crate::ptr::without_provenance(s.len() << 1 | 1);
            Arguments { template: s.as_ptr(), args }
        }

        #[inline]
        pub const fn as_str(&self) -> Option<&'static str> {
            let bits = self.args.addr();
            if bits & 1 == 0 {
                return None;
            }
            // SAFETY: `from_str` made the address and the length of a text.
            unsafe {
                let bytes = crate::slice::from_raw_parts(self.template, bits >> 1);
                Some(crate::str::from_utf8_unchecked(bytes))
            }
        }

        /// The capacity with which a buffer for the whole text starts.
        pub fn estimated_capacity(&self) -> usize {
            if let Some(s) = self.as_str() {
                return s.len();
            }
            let mut template = Template(self.template);
            let mut len = 0;
            let mut starts_with_placeholder = false;
            loop {
                let [n] = unsafe { template.bytes() };
                if n == 0 {
                    break;
                }
                if let Some(text) = unsafe { template.text(n) } {
                    len += text.len();
                    continue;
                }
                starts_with_placeholder |= len == 0;
                let fields = (n & 1) * 4 + ((n >> 1 & 1) + (n >> 2 & 1) + (n >> 3 & 1)) * 2;
                template.0 = unsafe { template.0.add(fields as usize) };
            }
            if starts_with_placeholder && len < 16 { 0 } else { len.wrapping_mul(2) }
        }
    }

    impl Debug for Arguments<'_> {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            write(f.buf, *self)
        }
    }
    impl Display for Arguments<'_> {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            write(f.buf, *self)
        }
    }

    pub fn write(output: &mut dyn Write, args: Arguments<'_>) -> Result {
        if let Some(s) = args.as_str() {
            return output.write_str(s);
        }
        let mut template = Template(args.template);
        // SAFETY: the compiler gives the arguments that the template refers to.
        let arg = |i: usize| unsafe { &*args.args.add(i) };
        let mut next = 0;
        loop {
            let [n] = unsafe { template.bytes() };
            if n == 0 {
                return Ok(());
            }
            if let Some(text) = unsafe { template.text(n) } {
                output.write_str(text)?;
                continue;
            }
            let mut options = FormattingOptions::new();
            unsafe {
                if n & 1 != 0 {
                    options.flags = u32::from_le_bytes(template.bytes());
                }
                if n & 2 != 0 {
                    options.width = template.u16();
                }
                if n & 4 != 0 {
                    options.precision = template.u16();
                }
                if n & 8 != 0 {
                    next = template.u16() as usize;
                }
            }
            if n & 16 != 0 {
                options.width = arg(options.width as usize).count();
            }
            if n & 32 != 0 {
                options.precision = arg(options.precision as usize).count();
            }
            arg(next).fmt(&mut Formatter { options, buf: &mut *output })?;
            next += 1;
        }
    }

    macro_rules! traits {
        ($($trait:ident)*) => { $(
            pub trait $trait: crate::marker::PointeeSized {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result;
            }
        )* };
    }
    traits!(Debug Display Octal LowerHex UpperHex Pointer Binary LowerExp UpperExp);

    /// A piece of a number.
    #[derive(Copy, Clone)]
    enum Part<'a> {
        Text(&'a str),
        Zeros(usize),
    }

    pub struct Formatter<'a> {
        options: FormattingOptions,
        buf: &'a mut (dyn Write + 'a),
    }

    impl<'a> Formatter<'a> {
        #[unstable(feature = "formatting_options")]
        pub const fn new(write: &'a mut (dyn Write + 'a), options: FormattingOptions) -> Self {
            Formatter { options, buf: write }
        }
        #[unstable(feature = "formatting_options")]
        pub const fn with_options<'b>(&'b mut self, options: FormattingOptions) -> Formatter<'b> {
            Formatter { options, buf: self.buf }
        }

        fn repeat(&mut self, c: char, n: usize) -> Result {
            for _ in 0..n {
                self.buf.write_char(c)?;
            }
            Ok(())
        }

        /// Puts the output of `write` between `n` fill characters.
        pub(crate) fn __padded(
            &mut self,
            n: usize,
            default: Alignment,
            write: impl FnOnce(&mut Self) -> Result,
        ) -> Result {
            let before = match self.options.get_align().unwrap_or(default) {
                Alignment::Left => 0,
                Alignment::Right => n,
                Alignment::Center => n / 2,
            };
            let fill = self.fill();
            self.repeat(fill, before)?;
            write(self)?;
            self.repeat(fill, n - before)
        }

        /// Writes a number. Zeros for the width go after its sign and prefix.
        fn pad_number(&mut self, sign: &str, prefix: &str, parts: &[Part<'_>]) -> Result {
            fn write_parts(f: &mut Formatter<'_>, parts: &[Part<'_>]) -> Result {
                for part in parts {
                    match *part {
                        Part::Text(s) => f.buf.write_str(s)?,
                        Part::Zeros(n) => f.repeat('0', n)?,
                    }
                }
                Ok(())
            }
            let mut len = sign.len() + prefix.chars().count();
            for part in parts {
                len += match part {
                    Part::Text(s) => s.len(),
                    Part::Zeros(n) => *n,
                };
            }
            let missing = (self.options.width as usize).saturating_sub(len);
            if missing > 0 && !self.sign_aware_zero_pad() {
                return self.__padded(missing, Alignment::Right, |f| {
                    f.buf.write_str(sign)?;
                    f.buf.write_str(prefix)?;
                    write_parts(f, parts)
                });
            }
            if !sign.is_empty() {
                self.buf.write_str(sign)?;
            }
            if !prefix.is_empty() {
                self.buf.write_str(prefix)?;
            }
            self.repeat('0', missing)?;
            write_parts(self, parts)
        }

        fn sign_of(&self, is_negative: bool) -> &'static str {
            match is_negative {
                true => "-",
                false if self.sign_plus() => "+",
                false => "",
            }
        }

        pub fn pad_integral(&mut self, is_nonnegative: bool, prefix: &str, buf: &str) -> Result {
            let sign = self.sign_of(!is_nonnegative);
            let prefix = if self.alternate() { prefix } else { "" };
            self.pad_number(sign, prefix, &[Part::Text(buf)])
        }

        pub fn pad(&mut self, s: &str) -> Result {
            if !self.options.has(HAS_WIDTH | HAS_PRECISION) {
                return self.buf.write_str(s);
            }
            let max = self.precision().unwrap_or(usize::MAX);
            let mut count = 0;
            let mut end = s.len();
            for (at, _) in s.char_indices() {
                if count == max {
                    end = at;
                    break;
                }
                count += 1;
            }
            let missing = (self.options.width as usize).saturating_sub(count);
            self.__padded(missing, Alignment::Left, |f| f.buf.write_str(&s[..end]))
        }

        pub fn write_str(&mut self, data: &str) -> Result {
            self.buf.write_str(data)
        }
        pub fn write_fmt(&mut self, args: Arguments<'_>) -> Result {
            write(self.buf, args)
        }

        pub fn flags(&self) -> u32 {
            self.options.flags >> 21 & 0x3f
        }
        pub fn fill(&self) -> char {
            self.options.get_fill()
        }
        pub fn align(&self) -> Option<Alignment> {
            self.options.get_align()
        }
        pub fn width(&self) -> Option<usize> {
            self.options.get_width().map(usize::from)
        }
        pub fn precision(&self) -> Option<usize> {
            self.options.get_precision().map(usize::from)
        }
        pub fn sign_plus(&self) -> bool {
            self.options.has(SIGN_PLUS)
        }
        pub fn sign_minus(&self) -> bool {
            self.options.has(SIGN_MINUS)
        }
        pub fn alternate(&self) -> bool {
            self.options.has(ALTERNATE)
        }
        pub fn sign_aware_zero_pad(&self) -> bool {
            self.options.has(ZERO_PAD)
        }
        #[unstable(feature = "formatting_options")]
        pub const fn sign(&self) -> Option<Sign> {
            self.options.get_sign()
        }
        #[unstable(feature = "formatting_options")]
        pub const fn options(&self) -> FormattingOptions {
            self.options
        }

        pub fn debug_struct<'b>(&'b mut self, name: &str) -> DebugStruct<'b, 'a> {
            DebugStruct(Entries::new(self, name))
        }
        pub fn debug_tuple<'b>(&'b mut self, name: &str) -> DebugTuple<'b, 'a> {
            let is_unnamed = name.is_empty();
            DebugTuple { entries: Entries::new(self, name), is_unnamed, fields: 0 }
        }
        pub fn debug_list<'b>(&'b mut self) -> DebugList<'b, 'a> {
            DebugList(Entries::new(self, "["))
        }
        pub fn debug_set<'b>(&'b mut self) -> DebugSet<'b, 'a> {
            DebugSet(Entries::new(self, "{"))
        }
        pub fn debug_map<'b>(&'b mut self) -> DebugMap<'b, 'a> {
            DebugMap { entries: Entries::new(self, "{"), has_key: false, on_newline: true }
        }
    }

    impl Write for Formatter<'_> {
        fn write_str(&mut self, s: &str) -> Result {
            self.buf.write_str(s)
        }
        fn write_char(&mut self, c: char) -> Result {
            self.buf.write_char(c)
        }
        fn write_fmt(&mut self, args: Arguments<'_>) -> Result {
            write(self.buf, args)
        }
    }

    /// Indents each line.
    struct Indented<'a, 'b> {
        buf: &'a mut (dyn Write + 'a),
        on_newline: &'b mut bool,
    }

    impl Write for Indented<'_, '_> {
        fn write_str(&mut self, s: &str) -> Result {
            for line in s.split_inclusive('\n') {
                if *self.on_newline {
                    self.buf.write_str("    ")?;
                }
                *self.on_newline = line.ends_with('\n');
                self.buf.write_str(line)?;
            }
            Ok(())
        }
    }

    /// The fields or elements that a builder has written so far.
    struct Entries<'a, 'b: 'a> {
        fmt: &'a mut Formatter<'b>,
        result: Result,
        has_fields: bool,
    }

    /// The text around the fields: after the name, inside the braces, and at the end.
    type Braces = (&'static str, &'static str, &'static str);

    impl<'a, 'b: 'a> Entries<'a, 'b> {
        fn new(fmt: &'a mut Formatter<'b>, start: &str) -> Self {
            let result = fmt.write_str(start);
            Entries { fmt, result, has_fields: false }
        }

        fn indented(
            &mut self,
            on_newline: &mut bool,
            write: impl FnOnce(&mut Formatter<'_>) -> Result,
        ) -> Result {
            let mut buf = Indented { buf: &mut *self.fmt.buf, on_newline };
            write(&mut Formatter { options: self.fmt.options, buf: &mut buf })
        }

        /// The text before an entry.
        fn begin(&mut self, (open, space, _): Braces) -> Result {
            if self.fmt.alternate() {
                if self.has_fields {
                    return Ok(());
                }
                self.fmt.write_str(open)?;
                return self.fmt.write_str("\n");
            }
            if self.has_fields {
                return self.fmt.write_str(", ");
            }
            self.fmt.write_str(open)?;
            self.fmt.write_str(space)
        }

        fn entry(&mut self, braces: Braces, write: impl FnOnce(&mut Formatter<'_>) -> Result) {
            if self.result.is_ok() {
                self.result = self.begin(braces).and_then(|_| {
                    if !self.fmt.alternate() {
                        return write(self.fmt);
                    }
                    self.indented(&mut true, |f| {
                        write(f)?;
                        f.write_str(",\n")
                    })
                });
            }
            self.has_fields = true;
        }

        fn end(&mut self, text: &str) -> Result {
            self.result = self.result.and_then(|_| self.fmt.write_str(text));
            self.result
        }

        /// The end of an output that leaves something out.
        fn end_with_rest(&mut self, (open, space, close): Braces) -> Result {
            self.result = self.result.and_then(|_| {
                if self.has_fields && self.fmt.alternate() {
                    self.indented(&mut true, |f| f.write_str("..\n"))?;
                    return self.fmt.write_str(close);
                }
                if self.has_fields {
                    self.fmt.write_str(", ")?;
                } else {
                    self.fmt.write_str(open)?;
                    self.fmt.write_str(space)?;
                }
                self.fmt.write_str("..")?;
                self.fmt.write_str(space)?;
                self.fmt.write_str(close)
            });
            self.result
        }
    }

    /// The output of a function that can be called once.
    struct Once<F>(Cell<Option<F>>);

    impl<F: FnOnce(&mut Formatter<'_>) -> Result> Once<F> {
        fn new(f: F) -> Self {
            Once(Cell::new(Some(f)))
        }
    }

    impl<F: FnOnce(&mut Formatter<'_>) -> Result> Debug for Once<F> {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            match self.0.take() {
                Some(write) => write(f),
                None => panic!("formatting closure called more than once"),
            }
        }
    }

    const STRUCT: Braces = (" {", " ", "}");
    const TUPLE: Braces = ("(", "", ")");
    const LIST: Braces = ("", "", "]");
    const SET: Braces = ("", "", "}");

    // What a derived `Debug` calls.

    pub fn __write_name(f: &mut Formatter<'_>, name: &str) -> Result {
        f.write_str(name)
    }
    pub fn __debug_tuple(f: &mut Formatter<'_>, name: &str, fields: &[&dyn Debug]) -> Result {
        let mut all = f.debug_tuple(name);
        for field in fields {
            all.field(*field);
        }
        all.finish()
    }
    pub fn __debug_struct(
        f: &mut Formatter<'_>,
        name: &str,
        names: &[&str],
        fields: &[&dyn Debug],
    ) -> Result {
        let mut all = f.debug_struct(name);
        for (name, field) in names.iter().zip(fields) {
            all.field(name, *field);
        }
        all.finish()
    }

    pub struct DebugStruct<'a, 'b: 'a>(Entries<'a, 'b>);

    impl<'a, 'b: 'a> DebugStruct<'a, 'b> {
        pub fn field(&mut self, name: &str, value: &dyn Debug) -> &mut Self {
            self.0.entry(STRUCT, |f| {
                f.write_str(name)?;
                f.write_str(": ")?;
                value.fmt(f)
            });
            self
        }
        #[unstable(feature = "debug_closure_helpers")]
        pub fn field_with<F>(&mut self, name: &str, value_fmt: F) -> &mut Self
        where
            F: FnOnce(&mut Formatter<'_>) -> Result,
        {
            self.field(name, &Once::new(value_fmt))
        }
        pub fn finish_non_exhaustive(&mut self) -> Result {
            self.0.end_with_rest(STRUCT)
        }
        pub fn finish(&mut self) -> Result {
            match self.0.has_fields {
                true => self.0.end(if self.0.fmt.alternate() { "}" } else { " }" }),
                false => self.0.result,
            }
        }
    }

    pub struct DebugTuple<'a, 'b: 'a> {
        entries: Entries<'a, 'b>,
        is_unnamed: bool,
        fields: usize,
    }

    impl<'a, 'b: 'a> DebugTuple<'a, 'b> {
        pub fn field(&mut self, value: &dyn Debug) -> &mut Self {
            self.entries.entry(TUPLE, |f| value.fmt(f));
            self.fields += 1;
            self
        }
        #[unstable(feature = "debug_closure_helpers")]
        pub fn field_with<F>(&mut self, value_fmt: F) -> &mut Self
        where
            F: FnOnce(&mut Formatter<'_>) -> Result,
        {
            self.field(&Once::new(value_fmt))
        }
        pub fn finish_non_exhaustive(&mut self) -> Result {
            self.entries.end_with_rest(TUPLE)
        }
        pub fn finish(&mut self) -> Result {
            match self.fields {
                0 => self.entries.result,
                // `(1)` is not a tuple.
                1 if self.is_unnamed && !self.entries.fmt.alternate() => self.entries.end(",)"),
                _ => self.entries.end(")"),
            }
        }
    }

    macro_rules! sequences {
        ($($name:ident $braces:ident;)*) => { $(
            pub struct $name<'a, 'b: 'a>(Entries<'a, 'b>);

            impl<'a, 'b: 'a> $name<'a, 'b> {
                pub fn entry(&mut self, entry: &dyn Debug) -> &mut Self {
                    self.0.entry($braces, |f| entry.fmt(f));
                    self
                }
                pub fn entry_with<F>(&mut self, entry_fmt: F) -> &mut Self
                where
                    F: FnOnce(&mut Formatter<'_>) -> Result,
                {
                    self.entry(&Once::new(entry_fmt))
                }
                pub fn entries<D: Debug, I: IntoIterator<Item = D>>(
                    &mut self,
                    entries: I,
                ) -> &mut Self {
                    for entry in entries {
                        self.entry(&entry);
                    }
                    self
                }
                pub fn finish_non_exhaustive(&mut self) -> Result {
                    self.0.end_with_rest($braces)
                }
                pub fn finish(&mut self) -> Result {
                    self.0.end($braces.2)
                }
            }
        )* };
    }
    sequences! {
        DebugList LIST;
        DebugSet SET;
    }

    pub struct DebugMap<'a, 'b: 'a> {
        entries: Entries<'a, 'b>,
        has_key: bool,
        on_newline: bool,
    }

    impl<'a, 'b: 'a> DebugMap<'a, 'b> {
        /// One of the two halves of an entry.
        fn half(&mut self, value: &dyn Debug, after: &str) -> Result {
            if !self.entries.fmt.alternate() {
                return value.fmt(self.entries.fmt);
            }
            self.entries.indented(&mut self.on_newline, |f| {
                value.fmt(f)?;
                f.write_str(after)
            })
        }

        pub fn entry(&mut self, key: &dyn Debug, value: &dyn Debug) -> &mut Self {
            self.key(key).value(value)
        }
        pub fn key(&mut self, key: &dyn Debug) -> &mut Self {
            self.entries.result = self.entries.result.and_then(|_| {
                assert!(
                    !self.has_key,
                    "attempted to begin a new map entry without completing the previous one"
                );
                self.entries.begin(SET)?;
                self.on_newline = true;
                self.half(key, ": ")?;
                if !self.entries.fmt.alternate() {
                    self.entries.fmt.write_str(": ")?;
                }
                self.has_key = true;
                Ok(())
            });
            self
        }
        #[unstable(feature = "debug_closure_helpers")]
        pub fn key_with<F>(&mut self, key_fmt: F) -> &mut Self
        where
            F: FnOnce(&mut Formatter<'_>) -> Result,
        {
            self.key(&Once::new(key_fmt))
        }
        pub fn value(&mut self, value: &dyn Debug) -> &mut Self {
            self.entries.result = self.entries.result.and_then(|_| {
                assert!(self.has_key, "attempted to format a map value before its key");
                self.half(value, ",\n")?;
                self.has_key = false;
                Ok(())
            });
            self.entries.has_fields = true;
            self
        }
        #[unstable(feature = "debug_closure_helpers")]
        pub fn value_with<F>(&mut self, value_fmt: F) -> &mut Self
        where
            F: FnOnce(&mut Formatter<'_>) -> Result,
        {
            self.value(&Once::new(value_fmt))
        }
        pub fn entries<K: Debug, V: Debug, I: IntoIterator<Item = (K, V)>>(
            &mut self,
            entries: I,
        ) -> &mut Self {
            for (key, value) in entries {
                self.entry(&key, &value);
            }
            self
        }
        fn check_complete(&self) {
            let is_complete = self.entries.result.is_err() || !self.has_key;
            assert!(is_complete, "attempted to finish a map with a partial entry");
        }
        pub fn finish_non_exhaustive(&mut self) -> Result {
            self.check_complete();
            self.entries.end_with_rest(SET)
        }
        pub fn finish(&mut self) -> Result {
            self.check_complete();
            self.entries.end("}")
        }
    }

    pub struct FromFn<F>(F);

    pub const fn from_fn<F: Fn(&mut Formatter<'_>) -> Result>(f: F) -> FromFn<F> {
        FromFn(f)
    }

    macro_rules! from_fn {
        ($($trait:ident)*) => { $(
            impl<F: Fn(&mut Formatter<'_>) -> Result> $trait for FromFn<F> {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    (self.0)(f)
                }
            }
        )* };
    }
    from_fn!(Debug Display);

    /// The decimal digits of an integer, at the end of a buffer.
    struct Digits {
        buf: [u8; 39],
        start: usize,
    }

    impl Digits {
        fn new(mut n: u128) -> Digits {
            // The largest power of ten in 64 bits.
            const CHUNK: usize = 19;
            const LIMIT: u128 = 10_000_000_000_000_000_000;
            let mut out = Digits { buf: [b'0'; 39], start: 39 };
            while n > u64::MAX as u128 {
                let end = out.start;
                out.push((n % LIMIT) as u64);
                out.start = end - CHUNK;
                n /= LIMIT;
            }
            out.push(n as u64);
            if out.start == out.buf.len() {
                out.start -= 1;
            }
            out
        }
        fn push(&mut self, mut n: u64) {
            while n > 0 {
                self.start -= 1;
                self.buf[self.start] = b'0' + (n % 10) as u8;
                n /= 10;
            }
        }
        fn as_str(&self) -> &str {
            text(&self.buf[self.start..])
        }
    }

    /// Digits as text.
    fn text(digits: &[u8]) -> &str {
        // SAFETY: digits are ASCII characters.
        unsafe { crate::str::from_utf8_unchecked(digits) }
    }

    /// Writes an integer with digits of `bits` bits.
    fn write_radix(f: &mut Formatter<'_>, mut n: u128, bits: u32, prefix: &str, ten: u8) -> Result {
        let mut buf = [0; 128];
        let mut start = buf.len();
        loop {
            let digit = n as u8 & ((1 << bits) - 1);
            start -= 1;
            buf[start] = if digit < 10 { b'0' + digit } else { ten + digit - 10 };
            n >>= bits;
            if n == 0 {
                return f.pad_integral(true, prefix, text(&buf[start..]));
            }
        }
    }

    macro_rules! integers {
        ($($t:ident $unsigned:ident)*) => { $(
            impl Display for $t {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    let digits = Digits::new(__magnitude!($t *self) as u128);
                    f.pad_integral(*self >= 0, "", digits.as_str())
                }
            }
            impl Debug for $t {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    if f.options.has(DEBUG_LOWER_HEX) {
                        LowerHex::fmt(self, f)
                    } else if f.options.has(DEBUG_UPPER_HEX) {
                        UpperHex::fmt(self, f)
                    } else {
                        Display::fmt(self, f)
                    }
                }
            }
            integers! { @radix $t $unsigned
                Binary 1 "0b" b'a';
                Octal 3 "0o" b'a';
                LowerHex 4 "0x" b'a';
                UpperHex 4 "0x" b'A';
            }
            integers!(@exp $t LowerExp "e" UpperExp "E");
        )* };
        (@radix $t:ident $unsigned:ident $($trait:ident $bits:literal $prefix:literal $ten:literal;)*) => { $(
            impl $trait for $t {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    write_radix(f, *self as $unsigned as u128, $bits, $prefix, $ten)
                }
            }
        )* };
        (@exp $t:ident $($trait:ident $e:literal)*) => { $(
            impl $trait for $t {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    let mut digits = Digits::new(__magnitude!($t *self) as u128);
                    let digits = &mut digits.buf[digits.start..];
                    let mut len = match digits.iter().rposition(|d| *d != b'0') {
                        Some(last) => last + 1,
                        None => 1,
                    };
                    let mut point = digits.len() as i32;
                    let min_len = f.precision().map_or(0, |p| p + 1);
                    if min_len > 0 {
                        (len, point) = round(digits, min_len, point);
                    }
                    let sign = f.sign_of(*self < 0);
                    write_exp(f, sign, text(&digits[..len]), point, min_len, $e)
                }
            }
        )* };
    }
    macro_rules! __magnitude {
        (u8 $n:expr) => { $n };
        (u16 $n:expr) => { $n };
        (u32 $n:expr) => { $n };
        (u64 $n:expr) => { $n };
        (usize $n:expr) => { $n };
        (u128 $n:expr) => { $n };
        ($t:ident $n:expr) => { $n.unsigned_abs() };
    }
    integers!(u8 u8 u16 u16 u32 u32 u64 u64 usize usize u128 u128);
    integers!(i8 u8 i16 u16 i32 u32 i64 u64 isize usize i128 u128);

    /// The integers, with room for the decimal digits of all their values and a sign.
    pub trait NumBufferTrait {
        type Buf: AsMut<[MaybeUninit<u8>]>;
        const DEFAULT: Self::Buf;
    }

    /// Memory for the text of an integer.
    pub struct NumBuffer<T: NumBufferTrait> {
        buf: T::Buf,
    }
    impl<T: NumBufferTrait> NumBuffer<T> {
        pub const fn new() -> Self {
            NumBuffer { buf: T::DEFAULT }
        }
    }
    impl<T: NumBufferTrait> Debug for NumBuffer<T> {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            f.debug_struct("NumBuffer").finish()
        }
    }

    macro_rules! num_buffers {
        ($($sign:literal: $($t:ident)*;)*) => { $($(
            impl NumBufferTrait for $t {
                type Buf = [MaybeUninit<u8>; $t::MAX.ilog10() as usize + 1 + $sign];
                const DEFAULT: Self::Buf = [MaybeUninit::uninit(); _];
            }
            impl $t {
                pub fn format_into(self, buf: &mut NumBuffer<Self>) -> &str {
                    let digits = Digits::new(__magnitude!($t self) as u128);
                    let digits = digits.as_str().as_bytes();
                    let buf = buf.buf.as_mut();
                    let mut start = buf.len() - digits.len();
                    buf[start..].write_copy_of_slice(digits);
                    if $sign == 1 && (self as i128) < 0 {
                        start -= 1;
                        buf[start].write(b'-');
                    }
                    // SAFETY: the bytes from `start` on are written.
                    text(unsafe { buf[start..].assume_init_ref() })
                }
            }
        )*)* };
    }
    num_buffers! {
        0: u8 u16 u32 u64 usize u128;
        1: i8 i16 i32 i64 isize i128;
    }

    /// Rounds the number `0.DIGITS * 10^point` to `len` digits, a tie to an even last digit.
    /// Returns how many digits are left without zeros at the end of a carry, and the point.
    fn round(digits: &mut [u8], len: usize, point: i32) -> (usize, i32) {
        if len >= digits.len() {
            return (digits.len(), point);
        }
        let is_tie = digits[len] == b'5' && digits[len + 1..].iter().all(|d| *d == b'0');
        let is_up = match is_tie {
            true => len > 0 && digits[len - 1] % 2 == 1,
            false => digits[len] >= b'5',
        };
        if is_up { increment(digits, len, point) } else { (len, point) }
    }

    /// Adds one to the last of the first `len` digits.
    fn increment(digits: &mut [u8], len: usize, point: i32) -> (usize, i32) {
        match digits[..len].iter().rposition(|d| *d != b'9') {
            Some(i) => {
                digits[i] += 1;
                (i + 1, point)
            }
            None => {
                digits[0] = b'1';
                (1, point + 1)
            }
        }
    }

    /// Writes `0.DIGITS * 10^point` with `min_frac` digits or more after the decimal point.
    fn write_fixed(
        f: &mut Formatter<'_>,
        sign: &str,
        digits: &str,
        point: i32,
        min_frac: usize,
    ) -> Result {
        let mut int = digits;
        let mut frac = "";
        let mut int_zeros = 0;
        let mut frac_zeros = 0;
        if point <= 0 {
            (int, frac) = ("0", digits);
            frac_zeros = -point as usize;
        } else if (point as usize) < digits.len() {
            (int, frac) = digits.split_at(point as usize);
        } else {
            int_zeros = point as usize - digits.len();
        }
        let frac_len = if frac.is_empty() { 0 } else { frac_zeros + frac.len() };
        let end = min_frac.saturating_sub(frac_len);
        let dot = if frac_len + end > 0 { "." } else { "" };
        if frac_len == 0 {
            frac_zeros = 0;
        }
        f.pad_number(
            sign,
            "",
            &[
                Part::Text(int),
                Part::Zeros(int_zeros),
                Part::Text(dot),
                Part::Zeros(frac_zeros),
                Part::Text(frac),
                Part::Zeros(end),
            ],
        )
    }

    /// Writes `0.DIGITS * 10^point` in the form `D.IGITSe5` with `min_len` digits or more.
    fn write_exp(
        f: &mut Formatter<'_>,
        sign: &str,
        digits: &str,
        point: i32,
        min_len: usize,
        e: &str,
    ) -> Result {
        let (first, rest) = digits.split_at(1);
        let zeros = min_len.saturating_sub(digits.len());
        let exp = point - 1;
        f.pad_number(
            sign,
            "",
            &[
                Part::Text(first),
                Part::Text(if rest.len() + zeros > 0 { "." } else { "" }),
                Part::Text(rest),
                Part::Zeros(zeros),
                Part::Text(e),
                Part::Text(if exp < 0 { "-" } else { "" }),
                Part::Text(Digits::new(exp.unsigned_abs() as u128).as_str()),
            ],
        )
    }

    /// Digits by arithmetic in 64 bits, of which the last ones are not certain. Without a result
    /// they do not decide; then [`Finite`] has to compute with exact numbers. This is the
    /// algorithm Grisu3 of Loitsch, "Printing Floating-Point Numbers Quickly and Accurately with
    /// Integers" (2010).
    mod __fast_digits {
        /// The mantissas, with the highest bit set, of the powers of ten from -348 on, each 8
        /// more than the one before.
        const POWERS: [u64; 87] = [
            0xfa8fd5a0081c0288, 0xbaaee17fa23ebf76, 0x8b16fb203055ac76, 0xcf42894a5dce35ea,
            0x9a6bb0aa55653b2d, 0xe61acf033d1a45df, 0xab70fe17c79ac6ca, 0xff77b1fcbebcdc4f,
            0xbe5691ef416bd60c, 0x8dd01fad907ffc3c, 0xd3515c2831559a83, 0x9d71ac8fada6c9b5,
            0xea9c227723ee8bcb, 0xaecc49914078536d, 0x823c12795db6ce57, 0xc21094364dfb5637,
            0x9096ea6f3848984f, 0xd77485cb25823ac7, 0xa086cfcd97bf97f4, 0xef340a98172aace5,
            0xb23867fb2a35b28e, 0x84c8d4dfd2c63f3b, 0xc5dd44271ad3cdba, 0x936b9fcebb25c996,
            0xdbac6c247d62a584, 0xa3ab66580d5fdaf6, 0xf3e2f893dec3f126, 0xb5b5ada8aaff80b8,
            0x87625f056c7c4a8b, 0xc9bcff6034c13053, 0x964e858c91ba2655, 0xdff9772470297ebd,
            0xa6dfbd9fb8e5b88f, 0xf8a95fcf88747d94, 0xb94470938fa89bcf, 0x8a08f0f8bf0f156b,
            0xcdb02555653131b6, 0x993fe2c6d07b7fac, 0xe45c10c42a2b3b06, 0xaa242499697392d3,
            0xfd87b5f28300ca0e, 0xbce5086492111aeb, 0x8cbccc096f5088cc, 0xd1b71758e219652c,
            0x9c40000000000000, 0xe8d4a51000000000, 0xad78ebc5ac620000, 0x813f3978f8940984,
            0xc097ce7bc90715b3, 0x8f7e32ce7bea5c70, 0xd5d238a4abe98068, 0x9f4f2726179a2245,
            0xed63a231d4c4fb27, 0xb0de65388cc8ada8, 0x83c7088e1aab65db, 0xc45d1df942711d9a,
            0x924d692ca61be758, 0xda01ee641a708dea, 0xa26da3999aef774a, 0xf209787bb47d6b85,
            0xb454e4a179dd1877, 0x865b86925b9bc5c2, 0xc83553c5c8965d3d, 0x952ab45cfa97a0b3,
            0xde469fbd99a05fe3, 0xa59bc234db398c25, 0xf6c69a72a3989f5c, 0xb7dcbf5354e9bece,
            0x88fcf317f22241e2, 0xcc20ce9bd35c78a5, 0x98165af37b2153df, 0xe2a0b5dc971f303a,
            0xa8d9d1535ce3b396, 0xfb9b7cd9a4a7443c, 0xbb764c4ca7a44410, 0x8bab8eefb6409c1a,
            0xd01fef10a657842c, 0x9b10a4e5e9913129, 0xe7109bfba19c0c9d, 0xac2820d9623bf429,
            0x80444b5e7aa7cf85, 0xbf21e44003acdd2d, 0x8e679c2f5e44ff8f, 0xd433179d9c8cb841,
            0x9e19db92b4e31ba9, 0xeb96bf6ebadf77d9, 0xaf87023b9bf0ee6b,
        ];

        /// `mant * 2^exp`, times a power of ten, as an integer and a fraction of `bits` bits.
        struct Scaled {
            bits: u32,
            /// The power of ten.
            exp10: i32,
            power: u64,
        }

        impl Scaled {
            /// For numbers `m * 2^exp` whose `m` has the highest bit set. The integer part then has
            /// 4 to 32 bits.
            fn of(exp: i32) -> Scaled {
                // The least power of ten for which the exponent of the product is -60 or more.
                let least = ((-61 - exp) as i64 * 1_292_913_986 >> 32) as i32 + 1;
                let index = (least + 348 + 7) / 8;
                let exp10 = 8 * index - 348;
                let power_exp = (exp10 * 217_706 >> 16) - 63;
                let bits = -(exp + power_exp + 64) as u32;
                Scaled { bits, exp10, power: POWERS[index as usize] }
            }
            /// The product, which is less than one unit off.
            fn mul(&self, m: u64) -> u64 {
                let product = m as u128 * self.power as u128;
                ((product + (1 << 63)) >> 64) as u64
            }
        }

        /// The greatest power of ten that is not greater than `n`, and its number of digits.
        fn first_place(n: u32) -> (u32, i32) {
            let digits = (32 - (n | 1).leading_zeros()) * 1233 >> 12;
            let place = 10u32.pow(digits);
            if place > n && digits > 0 { (place / 10, digits as i32) } else { (place, digits as i32 + 1) }
        }

        /// The shortest digits of a number between `low` and `high`, both times `2^exp`, and of
        /// these the ones nearest to `mant`. Returns their number, and the point `p` of
        /// `0.DIGITS * 10^p`.
        pub fn shortest(low: u64, mant: u64, high: u64, exp: i32, buf: &mut [u8]) -> Option<(usize, i32)> {
            let shift = high.leading_zeros();
            let scaled = Scaled::of(exp - shift as i32);
            let [low, mant, high] = [low, mant, high].map(|m| scaled.mul(m << shift));
            // The bounds are less than one unit off, too: the digits have to be between the
            // inner ones to be certain, and between the outer ones to be possible.
            let (outer_low, outer_high) = (low - 1, high + 1);
            let mut width = outer_high - outer_low;
            // The distance from the upper bound.
            let mut wanted = outer_high - mant;
            let mut unit = 1;
            let mut whole = (outer_high >> scaled.bits) as u32;
            let mut rest = outer_high & ((1 << scaled.bits) - 1);
            let (mut place, digits) = first_place(whole);
            let point = digits - scaled.exp10;
            let mut len = 0;
            loop {
                buf[len] = b'0' + (whole / place) as u8;
                whole %= place;
                len += 1;
                let left = ((whole as u64) << scaled.bits) + rest;
                if left < width {
                    let step = (place as u64) << scaled.bits;
                    return nearest(&mut buf[..len], left, step, wanted, width, unit).then_some((len, point));
                }
                if place == 1 {
                    break;
                }
                place /= 10;
            }
            loop {
                (rest, width, wanted, unit) = (rest * 10, width * 10, wanted * 10, unit * 10);
                buf[len] = b'0' + (rest >> scaled.bits) as u8;
                rest &= (1 << scaled.bits) - 1;
                len += 1;
                if rest < width {
                    let step = 1 << scaled.bits;
                    return nearest(&mut buf[..len], rest, step, wanted, width, unit).then_some((len, point));
                }
            }
        }

        /// Lowers the last digit, each time by `step`, until the number is nearest to the wanted
        /// one. All are given by their distances from the upper bound: that of the digits, that of
        /// the wanted number, and that of the lower bound; `unit` is by how much they can be off.
        /// Returns whether the result is certain.
        fn nearest(digits: &mut [u8], mut at: u64, step: u64, wanted: u64, width: u64, unit: u64) -> bool {
            let is_lower_better = |at: u64, wanted: u64| {
                at < wanted
                    && width - at >= step
                    && (at + step < wanted || wanted - at >= at + step - wanted)
            };
            let last = digits.len() - 1;
            while is_lower_better(at, wanted - unit) {
                digits[last] -= 1;
                at += step;
            }
            // It must not matter where in its range the wanted number is.
            !is_lower_better(at, wanted + unit) && at >= 2 * unit && at <= width - 4 * unit
        }

        /// The digits of `mant * 2^exp` rounded to the number of them that `len` gives for the
        /// point.
        pub fn exact(mant: u64, exp: i32, buf: &mut [u8], len: impl FnOnce(i32) -> i32) -> Option<(usize, i32)> {
            let shift = mant.leading_zeros();
            let scaled = Scaled::of(exp - shift as i32);
            let number = scaled.mul(mant << shift);
            let mut whole = (number >> scaled.bits) as u32;
            let mut rest = number & ((1 << scaled.bits) - 1);
            let (mut place, digits) = first_place(whole);
            let point = digits - scaled.exp10;
            let wanted = len(point);
            // More digits than these are never certain.
            if wanted <= 0 || wanted > 17 {
                return None;
            }
            let (wanted, mut len, mut unit) = (wanted as usize, 0, 1);
            loop {
                buf[len] = b'0' + (whole / place) as u8;
                whole %= place;
                len += 1;
                if len == wanted {
                    let left = ((whole as u64) << scaled.bits) + rest;
                    return rounded(&mut buf[..len], left, (place as u64) << scaled.bits, unit, point);
                }
                if place == 1 {
                    break;
                }
                place /= 10;
            }
            loop {
                (rest, unit) = (rest * 10, unit * 10);
                buf[len] = b'0' + (rest >> scaled.bits) as u8;
                rest &= (1 << scaled.bits) - 1;
                len += 1;
                if len == wanted {
                    return rounded(&mut buf[..len], rest, 1 << scaled.bits, unit, point);
                }
            }
        }

        /// Rounds the digits, of which `left` of a `step` of the last one are cut off.
        fn rounded(digits: &mut [u8], left: u64, step: u64, unit: u64, point: i32) -> Option<(usize, i32)> {
            if unit >= step || step - unit <= unit {
                return None;
            }
            if left < step - left && step - 2 * left >= 2 * unit {
                return Some((digits.len(), point));
            }
            if left > unit && step - (left - unit) <= left - unit {
                let len = digits.len();
                return Some(super::increment(digits, len, point));
            }
            None
        }
    }

    /// An unsigned integer of at most 1,280 bits.
    #[derive(Copy, Clone)]
    struct Big {
        limbs: [u32; 40],
        /// How many of the limbs are in use; the others are zero.
        len: usize,
    }

    impl Big {
        fn new(n: u64) -> Big {
            let mut limbs = [0; 40];
            limbs[0] = n as u32;
            limbs[1] = (n >> 32) as u32;
            Big { limbs, len: 2 }
        }
        fn mul(&mut self, factor: u32) {
            let mut carry = 0;
            for limb in &mut self.limbs[..self.len] {
                carry += *limb as u64 * factor as u64;
                *limb = carry as u32;
                carry >>= 32;
            }
            if carry > 0 {
                self.limbs[self.len] = carry as u32;
                self.len += 1;
            }
        }
        fn shl(&mut self, bits: usize) {
            let limbs = bits / 32;
            self.limbs.copy_within(..self.len, limbs);
            self.limbs[..limbs].fill(0);
            self.len += limbs;
            self.mul(1 << (bits % 32));
        }
        fn mul_pow10(&mut self, n: usize) {
            // The largest power of five in 32 bits.
            const STEP: usize = 13;
            for _ in 0..n / STEP {
                self.mul(5u32.pow(STEP as u32));
            }
            self.mul(5u32.pow((n % STEP) as u32));
            self.shl(n);
        }
        fn plus(&self, other: &Big) -> Big {
            let mut out = *self;
            out.len = self.len.max(other.len);
            let mut carry = 0;
            for i in 0..out.len {
                carry += self.limbs[i] as u64 + other.limbs[i] as u64;
                out.limbs[i] = carry as u32;
                carry >>= 32;
            }
            if carry > 0 {
                out.limbs[out.len] = carry as u32;
                out.len += 1;
            }
            out
        }
        /// Subtracts a number that is not larger.
        fn sub(&mut self, other: &Big) {
            let mut borrow = false;
            for i in 0..self.len {
                let (a, under) = self.limbs[i].overflowing_sub(other.limbs[i]);
                let (b, under_again) = a.overflowing_sub(borrow as u32);
                self.limbs[i] = b;
                borrow = under || under_again;
            }
            while self.len > 0 && self.limbs[self.len - 1] == 0 {
                self.len -= 1;
            }
        }
        fn cmp(&self, other: &Big) -> crate::cmp::Ordering {
            let len = self.len.max(other.len);
            self.limbs[..len].iter().rev().cmp(other.limbs[..len].iter().rev())
        }
        fn is_zero(&self) -> bool {
            self.limbs[..self.len].iter().all(|limb| *limb == 0)
        }
    }

    /// The numerator and the denominator of what is left of a number after some digits.
    struct Quotient {
        rest: Big,
        /// Eight, four, two times the denominator, and the denominator.
        multiples: [Big; 4],
    }

    impl Quotient {
        fn new(rest: Big, scale: Big) -> Quotient {
            let mut multiples = [scale; 4];
            for i in 0..3 {
                multiples[i].mul(8 >> i);
            }
            Quotient { rest, multiples }
        }
        /// The integer part, which is less than ten; the rest stays.
        fn digit(&mut self) -> u8 {
            let mut digit = b'0';
            for (i, multiple) in self.multiples.iter().enumerate() {
                if self.rest.cmp(multiple).is_ge() {
                    self.rest.sub(multiple);
                    digit += 8 >> i;
                }
            }
            digit
        }
    }

    /// The number `mant * 2^exp`. The numbers between `mant - below` and `mant + above` round
    /// to it, and these two as well if `is_even`.
    struct Finite {
        mant: u64,
        below: u64,
        above: u64,
        exp: i32,
        is_even: bool,
    }

    impl Finite {
        /// Puts `numerators * 2^exp` over a scale so that `first`, the first of them, is a
        /// number `0.DIGITS * 10^point`, or ten times that. Returns the scale and the point.
        fn scale(&self, first: u64, numerators: &mut [&mut Big]) -> (Big, i32) {
            // This is the point or one less: `log10(2)` in 32 bits is rounded down.
            let bits = 64 - (first - 1).leading_zeros() as i64;
            let point = ((bits + self.exp as i64) * 1_292_913_986 >> 32) as i32;
            let mut scale = Big::new(1);
            if self.exp < 0 {
                scale.shl(-self.exp as usize);
            }
            if point >= 0 {
                scale.mul_pow10(point as usize);
            }
            for n in numerators {
                if self.exp > 0 {
                    n.shl(self.exp as usize);
                }
                if point < 0 {
                    n.mul_pow10(-point as usize);
                }
            }
            (scale, point)
        }

        /// What [`Finite::shortest`] or [`Finite::exact`] finds, if fast arithmetic is certain of it.
        fn fast_digits(
            &self,
            precision: Option<usize>,
            notation: Notation,
            buf: &mut [u8],
        ) -> Option<(usize, i32)> {
            let (mant, exp) = (self.mant, self.exp);
            match (precision, notation) {
                (None, _) => {
                    let (low, high) = (mant - self.below, mant + self.above);
                    __fast_digits::shortest(low, mant, high, exp, buf)
                }
                (Some(p), Notation::Fixed(_)) => {
                    __fast_digits::exact(mant, exp, buf, |point| point.saturating_add(p as i32))
                }
                (Some(p), Notation::Exp(_)) => {
                    __fast_digits::exact(mant, exp, buf, |_| (p as i32).saturating_add(1))
                }
            }
        }

        /// The shortest digits that no other number rounds to; the nearest ones of these.
        fn shortest(&self, buf: &mut [u8]) -> (usize, i32) {
            let mut rest = Big::new(self.mant);
            let mut below = Big::new(self.below);
            let mut above = Big::new(self.above);
            let top = self.mant + self.above;
            let (scale, mut point) = self.scale(top, &mut [&mut rest, &mut below, &mut above]);
            let is_within = |a: &Big, b: &Big| match self.is_even {
                true => a.cmp(b).is_le(),
                false => a.cmp(b).is_lt(),
            };
            let is_ten_times = is_within(&scale, &rest.plus(&above));
            point += is_ten_times as i32;
            let mut quotient = Quotient::new(rest, scale);
            let mut len = 0;
            loop {
                if len > 0 || !is_ten_times {
                    quotient.rest.mul(10);
                    below.mul(10);
                    above.mul(10);
                }
                buf[len] = quotient.digit();
                len += 1;
                let is_down = is_within(&quotient.rest, &below);
                let is_up = is_within(&scale, &quotient.rest.plus(&above));
                if is_down || is_up {
                    quotient.rest.mul(2);
                    if is_up && (!is_down || quotient.rest.cmp(&scale).is_ge()) {
                        return increment(buf, len, point);
                    }
                    return (len, point);
                }
            }
        }

        /// The digits rounded to the number of them that `len` gives for the point.
        fn exact(&self, buf: &mut [u8; 768], len: impl FnOnce(i32) -> i32) -> (usize, i32) {
            let mut rest = Big::new(self.mant);
            let (scale, mut point) = self.scale(self.mant, &mut [&mut rest]);
            if rest.cmp(&scale).is_ge() {
                point += 1;
            } else {
                rest.mul(10);
            }
            let len = len(point);
            if len < 0 {
                return (0, 0);
            }
            let len = len as usize;
            let mut quotient = Quotient::new(rest, scale);
            let mut n = 0;
            while n <= len && !quotient.rest.is_zero() {
                buf[n] = quotient.digit();
                quotient.rest.mul(10);
                n += 1;
            }
            if !quotient.rest.is_zero() {
                // Another digit stands for all that follow.
                buf[n] = b'1';
                n += 1;
            }
            match round(&mut buf[..n], len, point) {
                (0, _) => (0, 0),
                rounded => rounded,
            }
        }
    }

    enum Class {
        Nan,
        Infinite,
        Zero,
        Finite(Finite),
    }

    /// How a floating-point number is written without a precision.
    #[derive(Copy, Clone, PartialEq)]
    enum Notation {
        /// With this many digits or more after the decimal point.
        Fixed(usize),
        Exp(&'static str),
    }

    fn write_float(f: &mut Formatter<'_>, is_neg: bool, n: Class, notation: Notation) -> Result {
        let precision = f.precision();
        let mut buf = [0; 20];
        let (len, point) = match n {
            Class::Nan => return f.pad_number("", "", &[Part::Text("NaN")]),
            Class::Infinite => return f.pad_number(f.sign_of(is_neg), "", &[Part::Text("inf")]),
            Class::Zero => match notation {
                Notation::Fixed(_) => (0, 0),
                Notation::Exp(_) => {
                    buf[0] = b'0';
                    (1, 1)
                }
            },
            Class::Finite(n) => match n.fast_digits(precision, notation, &mut buf) {
                Some(found) => found,
                None => return write_exactly(f, is_neg, n, notation),
            },
        };
        write_digits(f, is_neg, text(&buf[..len]), point, notation)
    }

    /// Writes a number whose digits need exact arithmetic.
    #[cold]
    fn write_exactly(f: &mut Formatter<'_>, is_neg: bool, n: Finite, notation: Notation) -> Result {
        let mut buf = [0; 768];
        let (len, point) = match (f.precision(), notation) {
            (None, _) => n.shortest(&mut buf),
            (Some(p), Notation::Fixed(_)) => n.exact(&mut buf, |point| point + p as i32),
            (Some(p), Notation::Exp(_)) => n.exact(&mut buf, |_| p as i32 + 1),
        };
        write_digits(f, is_neg, text(&buf[..len]), point, notation)
    }

    /// Writes `0.DIGITS * 10^point`.
    fn write_digits(
        f: &mut Formatter<'_>,
        is_neg: bool,
        digits: &str,
        point: i32,
        notation: Notation,
    ) -> Result {
        let (sign, precision) = (f.sign_of(is_neg), f.precision());
        match notation {
            Notation::Fixed(min) => write_fixed(f, sign, digits, point, precision.unwrap_or(min)),
            Notation::Exp(e) => {
                write_exp(f, sign, digits, point, precision.map_or(0, |p| p + 1), e)
            }
        }
    }

    macro_rules! floats {
        ($($t:ident $classify:ident)*) => { $(
            fn $classify(n: $t) -> Class {
                let bits = n.to_bits() as u64;
                let frac_bits = $t::MANTISSA_DIGITS - 1;
                let frac = bits & ((1 << frac_bits) - 1);
                let max_exp = 2 * $t::MAX_EXP - 1;
                let exp = (bits >> frac_bits) as i32 & max_exp;
                // The exponent of the last bit.
                let last = exp.max(1) - ($t::MAX_EXP - 1) - frac_bits as i32;
                let is_even = frac % 2 == 0;
                if exp == max_exp {
                    if frac == 0 { Class::Infinite } else { Class::Nan }
                } else if exp == 0 && frac == 0 {
                    Class::Zero
                } else if frac == 0 {
                    // The number below is only half as far away as the one above.
                    let mant = 4 << frac_bits;
                    Class::Finite(Finite { mant, below: 1, above: 2, exp: last - 2, is_even })
                } else {
                    let mant = 2 * (frac | ((exp > 0) as u64) << frac_bits);
                    Class::Finite(Finite { mant, below: 1, above: 1, exp: last - 1, is_even })
                }
            }
            impl Debug for $t {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    let abs = self.abs();
                    let is_extreme = abs != 0.0 && abs < 1e-4 || abs >= 1e16;
                    let notation = match f.precision() {
                        None if is_extreme && abs.is_finite() => Notation::Exp("e"),
                        _ => Notation::Fixed(1),
                    };
                    write_float(f, self.is_sign_negative(), $classify(*self), notation)
                }
            }
            floats!(@ $t $classify
                Display Notation::Fixed(0);
                LowerExp Notation::Exp("e");
                UpperExp Notation::Exp("E"););
        )* };
        (@ $t:ident $classify:ident $($trait:ident $notation:expr;)*) => { $(
            impl $trait for $t {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    write_float(f, self.is_sign_negative(), $classify(*self), $notation)
                }
            }
        )* };
    }
    floats!(f32 classify_f32 f64 classify_f64);

    macro_rules! references {
        ($($trait:ident)*) => { $(
            impl<T: ?Sized + $trait> $trait for &T {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    $trait::fmt(&**self, f)
                }
            }
            impl<T: ?Sized + $trait> $trait for &mut T {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    $trait::fmt(&**self, f)
                }
            }
        )* };
    }
    references!(Debug Display Octal Binary LowerHex UpperHex LowerExp UpperExp);

    /// Writes an address, in the alternate form with all its digits.
    pub(crate) fn write_address(f: &mut Formatter<'_>, addr: usize) -> Result {
        let options = f.options;
        if options.get_alternate() {
            f.options.sign_aware_zero_pad(true);
            if options.get_width().is_none() {
                f.options.width(Some((usize::BITS / 4) as u16 + 2));
            }
        }
        f.options.alternate(true);
        let result = LowerHex::fmt(&addr, f);
        f.options = options;
        result
    }

    macro_rules! pointers {
        ($($ptr:ty)*) => { $(
            impl<T: ?Sized> Pointer for $ptr {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    let ptr = &raw const **self;
                    let addr = ptr as *const () as usize;
                    if mem::size_of::<*const T>() == mem::size_of::<usize>() {
                        return write_address(f, addr);
                    }
                    // TODO: the metadata of an object is a `DynMetadata`.
                    let metadata = unsafe { *(&raw const ptr as *const usize).add(1) };
                    f.debug_struct("Pointer")
                        .field_with("addr", |f| write_address(f, addr))
                        .field("metadata", &metadata)
                        .finish()
                }
            }
        )* };
    }
    pointers!(&T &mut T);

    macro_rules! raw_pointers {
        ($($ptr:ty)*) => { $(
            impl<T: ?Sized> Pointer for $ptr {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    // SAFETY: the reference is only taken apart into its address and metadata.
                    Pointer::fmt(unsafe { &*(self as *const $ptr as *const &T) }, f)
                }
            }
            impl<T: ?Sized> Debug for $ptr {
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    Pointer::fmt(self, f)
                }
            }
        )* };
    }
    raw_pointers!(*const T *mut T);

    impl Debug for ! {
        fn fmt(&self, _: &mut Formatter<'_>) -> Result {
            *self
        }
    }
    impl Display for ! {
        fn fmt(&self, _: &mut Formatter<'_>) -> Result {
            *self
        }
    }
    impl Debug for () {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            f.pad("()")
        }
    }
    impl Debug for bool {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            Display::fmt(self, f)
        }
    }
    impl Display for bool {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            f.pad(if *self { "true" } else { "false" })
        }
    }
    impl Display for str {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            f.pad(self)
        }
    }
    impl Debug for str {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            f.write_str("\"")?;
            let mut written = 0;
            for (at, c) in self.char_indices() {
                if matches!(c, ' '..='~') && c != '"' && c != '\\' {
                    continue;
                }
                let escape = crate::char::EscapeDebug::__of(c, false, true);
                if escape.clone().count() == 1 {
                    continue;
                }
                f.write_str(&self[written..at])?;
                escape.fold(Ok(()), |result: Result, c| result.and_then(|_| f.write_char(c)))?;
                written = at + c.len_utf8();
            }
            f.write_str(&self[written..])?;
            f.write_str("\"")
        }
    }
    impl Display for char {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            f.pad(self.encode_utf8(&mut [0; 4]))
        }
    }
    impl Debug for char {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            f.write_str("'")?;
            for c in crate::char::EscapeDebug::__of(*self, true, false) {
                f.write_char(c)?;
            }
            f.write_str("'")
        }
    }
    impl<T: Debug> Debug for [T] {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            f.debug_list().entries(self.iter()).finish()
        }
    }
    impl<T: Debug, const N: usize> Debug for [T; N] {
        fn fmt(&self, f: &mut Formatter<'_>) -> Result {
            Debug::fmt(&self[..], f)
        }
    }

    macro_rules! tuples {
        () => {};
        ($first:ident $($name:ident)*) => {
            impl<$first: Debug, $($name: Debug),*> Debug for ($first, $($name,)*) {
                #[allow(non_snake_case)]
                fn fmt(&self, f: &mut Formatter<'_>) -> Result {
                    let ($first, $($name,)*) = self;
                    let mut builder = f.debug_tuple("");
                    builder.field($first);
                    $(builder.field($name);)*
                    builder.finish()
                }
            }
            tuples!($($name)*);
        };
    }
    tuples!(A B C D E F G H I J K L);

    /// The formatted text as a string.
    pub fn format(args: Arguments<'_>) -> crate::string::String {
        if let Some(s) = args.as_str() {
            return crate::string::String::from(s);
        }
        let mut out = crate::string::String::with_capacity(args.estimated_capacity());
        write(&mut out, args).expect(
            "a formatting trait implementation returned an error when the underlying stream did not",
        );
        out
    }
}
mod __fmt_impls {
    impl crate::error::Error for crate::fmt::Error {}
    impl<F: crate::ops::FnPtr> crate::fmt::Debug for F {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            crate::fmt::write_address(f, self.addr())
        }
    }
    impl<F: crate::ops::FnPtr> crate::fmt::Pointer for F {
        fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
            crate::fmt::write_address(f, self.addr())
        }
    }
    macro_rules! boxes {
        ($($trait:ident)*) => { $(
            impl<T: crate::fmt::$trait + ?Sized> crate::fmt::$trait for crate::boxed::Box<T> {
                fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                    crate::fmt::$trait::fmt(&**self, f)
                }
            }
        )* };
    }
    boxes!(Debug Display);
}
