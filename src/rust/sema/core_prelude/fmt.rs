#[cfg(not(badc_next))]
pub mod fmt {
    use crate::result::Result as CoreResult;

    unsafe extern "C" {
        fn snprintf(s: *mut u8, n: usize, fmt: *const u8, ...) -> i32;
        fn malloc(size: usize) -> *mut u8;
        fn free(ptr: *mut u8);
        fn strtod(nptr: *const u8, endptr: *mut *mut u8) -> f64;
    }

    #[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
    pub struct Error;
    impl Display for Error {
        fn fmt(&self, f: &mut Formatter) -> Result {
            f.write_str("an error occurred when formatting an argument")
        }
    }
    impl crate::error::Error for Error {}
    pub type Result = CoreResult<(), Error>;

    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    pub enum Alignment {
        Left,
        Right,
        Center,
    }

    pub trait Write {
        fn write_str(&mut self, s: &str) -> Result;

        fn write_char(&mut self, c: char) -> Result {
            __write_char(self, c)
        }

        fn write_fmt(&mut self, args: Arguments) -> Result {
            self.write_str(args.fmt.as_str())
        }
    }

    pub struct Formatter {
        pub __ctx: *mut u8,
        pub __write_fn: fn(*mut u8, &str) -> Result,
        pub __alt: bool,
        pub __sign_plus: bool,
        pub __zero_pad: bool,
        pub __indent: usize,
        pub __width: usize,
        pub __align: u8,
        pub __fill: char,
    }

    impl Write for Formatter {
        fn write_str(&mut self, s: &str) -> Result {
            (self.__write_fn)(self.__ctx, s)
        }
    }

    pub fn __fn_ptr_debug_fmt(_p: *const u8, f: &mut Formatter) -> Result {
        f.write_str("<fn>")
    }

    impl<W: Write + ?Sized> Write for &mut W {
        fn write_str(&mut self, s: &str) -> Result {
            <W as Write>::write_str(*self, s)
        }
    }

    pub struct DebugStruct {
        pub fmt: *mut Formatter,
        pub has_fields: bool,
    }

    impl DebugStruct {
        pub fn field(&mut self, name: &str, value: &dyn Debug) -> &mut DebugStruct {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str(" {\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = f.write_str(name);
                    let _ = f.write_str(": ");
                    let _ = value.fmt(f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        let _ = f.write_str(" { ");
                        self.has_fields = true;
                    }
                    let _ = f.write_str(name);
                    let _ = f.write_str(": ");
                    let _ = value.fmt(f);
                }
            }
            self
        }
        pub fn field_with<F: crate::ops::Fn(&mut Formatter) -> Result>(
            &mut self,
            name: &str,
            value_fn: F,
        ) -> &mut DebugStruct {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str(" {\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = f.write_str(name);
                    let _ = f.write_str(": ");
                    let _ = value_fn(f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        let _ = f.write_str(" { ");
                        self.has_fields = true;
                    }
                    let _ = f.write_str(name);
                    let _ = f.write_str(": ");
                    let _ = value_fn(f);
                }
            }
            self
        }
        pub fn finish(&mut self) -> Result {
            unsafe {
                let f = &mut *self.fmt;
                if self.has_fields {
                    if f.__alt {
                        let _ = f.__write_indent();
                        f.write_str("}")
                    } else {
                        f.write_str(" }")
                    }
                } else {
                    crate::result::Result::Ok(())
                }
            }
        }
        pub fn finish_non_exhaustive(&mut self) -> Result {
            unsafe {
                let f = &mut *self.fmt;
                if self.has_fields {
                    if f.__alt {
                        f.__indent += 4;
                        let _ = f.__write_indent();
                        let _ = f.write_str("..\n");
                        f.__indent -= 4;
                        let _ = f.__write_indent();
                        f.write_str("}")
                    } else {
                        f.write_str(", .. }")
                    }
                } else {
                    f.write_str(" { .. }")
                }
            }
        }
    }

    pub struct DebugTuple {
        pub fmt: *mut Formatter,
        pub has_fields: bool,
    }

    impl DebugTuple {
        pub fn field(&mut self, value: &dyn Debug) -> &mut DebugTuple {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("(\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = value.fmt(f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        let _ = f.write_str("(");
                        self.has_fields = true;
                    }
                    let _ = value.fmt(f);
                }
            }
            self
        }
        pub fn field_with<F: crate::ops::Fn(&mut Formatter) -> Result>(
            &mut self,
            value_fn: F,
        ) -> &mut DebugTuple {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("(\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = value_fn(f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        let _ = f.write_str("(");
                        self.has_fields = true;
                    }
                    let _ = value_fn(f);
                }
            }
            self
        }
        pub fn finish(&mut self) -> Result {
            unsafe {
                let f = &mut *self.fmt;
                if self.has_fields {
                    if f.__alt {
                        let _ = f.__write_indent();
                    }
                    f.write_str(")")
                } else {
                    crate::result::Result::Ok(())
                }
            }
        }
        pub fn finish_non_exhaustive(&mut self) -> Result {
            unsafe {
                let f = &mut *self.fmt;
                if self.has_fields {
                    if f.__alt {
                        f.__indent += 4;
                        let _ = f.__write_indent();
                        let _ = f.write_str("..\n");
                        f.__indent -= 4;
                        let _ = f.__write_indent();
                        f.write_str(")")
                    } else {
                        f.write_str(", ..)")
                    }
                } else {
                    f.write_str("(..)")
                }
            }
        }
    }

    pub struct DebugList {
        pub fmt: *mut Formatter,
        pub has_fields: bool,
    }

    impl DebugList {
        pub fn entry(&mut self, value: &dyn Debug) -> &mut DebugList {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = value.fmt(f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        self.has_fields = true;
                    }
                    let _ = value.fmt(f);
                }
            }
            self
        }
        pub fn entries<D: Debug, I: crate::iter::IntoIterator<Item = D>>(&mut self, entries: I) -> &mut DebugList {
            for entry in entries {
                self.entry(&entry);
            }
            self
        }
        pub fn entry_with<F: crate::ops::Fn(&mut Formatter) -> Result>(
            &mut self,
            value_fn: F,
        ) -> &mut DebugList {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = value_fn(f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        self.has_fields = true;
                    }
                    let _ = value_fn(f);
                }
            }
            self
        }
        pub fn finish(&mut self) -> Result {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt && self.has_fields {
                    let _ = f.__write_indent();
                }
                f.write_str("]")
            }
        }
    }

    pub struct DebugMap {
        pub fmt: *mut Formatter,
        pub has_fields: bool,
    }

    impl DebugMap {
        pub fn entry(&mut self, key: &dyn Debug, value: &dyn Debug) -> &mut DebugMap {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = key.fmt(f);
                    let _ = f.write_str(": ");
                    let _ = value.fmt(f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        self.has_fields = true;
                    }
                    let _ = key.fmt(f);
                    let _ = f.write_str(": ");
                    let _ = value.fmt(f);
                }
            }
            self
        }
        pub fn entries<K: Debug, V: Debug, I: crate::iter::IntoIterator<Item = (K, V)>>(&mut self, entries: I) -> &mut DebugMap {
            for (k, v) in entries {
                self.entry(&k, &v);
            }
            self
        }
        pub fn key(&mut self, key: &dyn Debug) -> &mut DebugMap {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = key.fmt(f);
                    let _ = f.write_str(": ");
                    f.__indent -= 4;
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        self.has_fields = true;
                    }
                    let _ = key.fmt(f);
                    let _ = f.write_str(": ");
                }
            }
            self
        }
        pub fn value(&mut self, value: &dyn Debug) -> &mut DebugMap {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    f.__indent += 4;
                    let _ = value.fmt(f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    let _ = value.fmt(f);
                }
            }
            self
        }
        pub fn key_with<F: crate::ops::Fn(&mut Formatter) -> Result>(
            &mut self,
            key_fn: F,
        ) -> &mut DebugMap {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = key_fn(f);
                    let _ = f.write_str(": ");
                    f.__indent -= 4;
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        self.has_fields = true;
                    }
                    let _ = key_fn(f);
                    let _ = f.write_str(": ");
                }
            }
            self
        }
        pub fn value_with<F: crate::ops::Fn(&mut Formatter) -> Result>(
            &mut self,
            value_fn: F,
        ) -> &mut DebugMap {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    f.__indent += 4;
                    let _ = value_fn(f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    let _ = value_fn(f);
                }
            }
            self
        }
        pub fn finish(&mut self) -> Result {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt && self.has_fields {
                    let _ = f.__write_indent();
                }
                f.write_str("}")
            }
        }
    }

    pub struct DebugSet {
        pub fmt: *mut Formatter,
        pub has_fields: bool,
    }

    impl DebugSet {
        pub fn entry(&mut self, value: &dyn Debug) -> &mut DebugSet {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = value.fmt(f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        self.has_fields = true;
                    }
                    let _ = value.fmt(f);
                }
            }
            self
        }
        pub fn entries<D: Debug, I: crate::iter::IntoIterator<Item = D>>(&mut self, entries: I) -> &mut DebugSet {
            for entry in entries {
                self.entry(&entry);
            }
            self
        }
        pub fn entry_with<F: crate::ops::Fn(&mut Formatter) -> Result>(
            &mut self,
            value_fn: F,
        ) -> &mut DebugSet {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = value_fn(f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        self.has_fields = true;
                    }
                    let _ = value_fn(f);
                }
            }
            self
        }
        pub fn finish(&mut self) -> Result {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt && self.has_fields {
                    let _ = f.__write_indent();
                }
                f.write_str("}")
            }
        }
    }

    impl Formatter {
        pub fn alternate(&self) -> bool { self.__alt }
        pub fn flags(&self) -> u32 { 0 }
        pub fn width(&self) -> crate::option::Option<usize> {
            if self.__width > 0 { crate::option::Option::Some(self.__width) } else { crate::option::Option::None }
        }
        pub fn precision(&self) -> crate::option::Option<usize> { crate::option::Option::None }
        pub fn align(&self) -> crate::option::Option<Alignment> {
            if self.__align == 1 {
                crate::option::Option::Some(Alignment::Left)
            } else if self.__align == 2 {
                crate::option::Option::Some(Alignment::Right)
            } else if self.__align == 3 {
                crate::option::Option::Some(Alignment::Center)
            } else {
                crate::option::Option::None
            }
        }
        pub fn fill(&self) -> char { self.__fill }
        pub fn sign_plus(&self) -> bool { self.__sign_plus }
        pub fn sign_minus(&self) -> bool { false }
        pub fn sign_aware_zero_pad(&self) -> bool { self.__zero_pad }
        pub fn write_str(&mut self, data: &str) -> Result {
            (self.__write_fn)(self.__ctx, data)
        }
        pub fn write_fmt(&mut self, args: Arguments) -> Result {
            self.write_str(args.fmt.as_str())
        }
        pub fn pad(&mut self, s: &str) -> Result {
            __write_padded(self, s, self.__width, self.__align, self.__fill)
        }
        pub fn pad_integral(&mut self, is_nonnegative: bool, prefix: &str, buf: &str) -> Result {
            let mut pre = crate::string::String::new();
            if !is_nonnegative {
                pre.push('-');
            } else if self.__sign_plus {
                pre.push('+');
            }
            if self.__alt && !prefix.is_empty() {
                pre.push_str(prefix);
            }
            if self.__zero_pad && self.__width > 0 {
                let total = pre.len() + buf.len();
                let mut out = pre;
                let mut zeros = if self.__width > total { self.__width - total } else { 0 };
                while zeros > 0 {
                    out.push('0');
                    zeros -= 1;
                }
                out.push_str(buf);
                return self.write_str(out.as_str());
            }
            let mut out = pre;
            out.push_str(buf);
            self.pad(out.as_str())
        }
        pub fn __write_indent(&mut self) -> Result {
            let mut n = self.__indent;
            while n >= 4 {
                self.write_str("    ")?;
                n -= 4;
            }
            while n > 0 {
                self.write_str(" ")?;
                n -= 1;
            }
            CoreResult::Ok(())
        }
        pub fn debug_struct(&mut self, name: &str) -> DebugStruct {
            let _ = self.write_str(name);
            DebugStruct { fmt: self as *mut Formatter, has_fields: false }
        }
        pub fn debug_tuple(&mut self, name: &str) -> DebugTuple {
            let _ = self.write_str(name);
            DebugTuple { fmt: self as *mut Formatter, has_fields: false }
        }
        pub fn debug_list(&mut self) -> DebugList {
            let _ = self.write_str("[");
            DebugList { fmt: self as *mut Formatter, has_fields: false }
        }
        pub fn debug_set(&mut self) -> DebugSet {
            let _ = self.write_str("{");
            DebugSet { fmt: self as *mut Formatter, has_fields: false }
        }
        pub fn debug_map(&mut self) -> DebugMap {
            let _ = self.write_str("{");
            DebugMap { fmt: self as *mut Formatter, has_fields: false }
        }
    }

    pub fn __trampoline<W: Write>(ctx: *mut u8, s: &str) -> Result {
        unsafe { (*(ctx as *mut W)).write_str(s) }
    }

    pub fn __make_formatter_spec<W: Write>(
        w: &mut W,
        alt: bool,
        width: usize,
        align: u8,
        fill: char,
        sign_plus: bool,
        zero_pad: bool,
    ) -> Formatter {
        Formatter {
            __ctx: (w as *mut W) as *mut u8,
            __write_fn: __trampoline::<W>,
            __alt: alt,
            __sign_plus: sign_plus,
            __zero_pad: zero_pad,
            __indent: 0,
            __width: width,
            __align: align,
            __fill: fill,
        }
    }

    pub fn __make_formatter_alt<W: Write>(w: &mut W, alt: bool) -> Formatter {
        __make_formatter_spec(w, alt, 0, 0, ' ', false, false)
    }

    pub fn __make_formatter<W: Write>(w: &mut W) -> Formatter {
        __make_formatter_alt(w, false)
    }

    #[diagnostic::on_unimplemented(message = "`{Self}` doesn't implement `{this}`")]
    pub trait Display {
        fn fmt(&self, f: &mut Formatter) -> Result;
    }

    #[diagnostic::on_unimplemented(message = "`{Self}` doesn't implement `{this}`")]
    pub trait Debug {
        fn fmt(&self, f: &mut Formatter) -> Result;
    }

    pub trait Binary {
        fn fmt(&self, f: &mut Formatter) -> Result;
    }

    pub trait Octal {
        fn fmt(&self, f: &mut Formatter) -> Result;
    }

    pub trait LowerHex {
        fn fmt(&self, f: &mut Formatter) -> Result;
    }

    pub trait UpperHex {
        fn fmt(&self, f: &mut Formatter) -> Result;
    }

    pub trait Pointer {
        fn fmt(&self, f: &mut Formatter) -> Result;
    }

    pub trait LowerExp {
        fn fmt(&self, f: &mut Formatter) -> Result;
    }

    pub trait UpperExp {
        fn fmt(&self, f: &mut Formatter) -> Result;
    }

    impl<T: Binary + ?Sized> Binary for &T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            <T as Binary>::fmt(*self, f)
        }
    }
    impl<T: Binary + ?Sized> Binary for &mut T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            <T as Binary>::fmt(*self, f)
        }
    }
    impl<T: Octal + ?Sized> Octal for &T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            <T as Octal>::fmt(*self, f)
        }
    }
    impl<T: Octal + ?Sized> Octal for &mut T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            <T as Octal>::fmt(*self, f)
        }
    }
    impl<T: LowerHex + ?Sized> LowerHex for &T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            <T as LowerHex>::fmt(*self, f)
        }
    }
    impl<T: LowerHex + ?Sized> LowerHex for &mut T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            <T as LowerHex>::fmt(*self, f)
        }
    }
    impl<T: UpperHex + ?Sized> UpperHex for &T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            <T as UpperHex>::fmt(*self, f)
        }
    }
    impl<T: UpperHex + ?Sized> UpperHex for &mut T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            <T as UpperHex>::fmt(*self, f)
        }
    }
    impl<T: LowerExp + ?Sized> LowerExp for &T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            <T as LowerExp>::fmt(*self, f)
        }
    }
    impl<T: LowerExp + ?Sized> LowerExp for &mut T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            <T as LowerExp>::fmt(*self, f)
        }
    }
    impl<T: UpperExp + ?Sized> UpperExp for &T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            <T as UpperExp>::fmt(*self, f)
        }
    }
    impl<T: UpperExp + ?Sized> UpperExp for &mut T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            <T as UpperExp>::fmt(*self, f)
        }
    }
    impl<T: ?Sized> Pointer for *const T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            __write_u64_hex(f, (*self) as *const () as usize as u64, true, false, 0, false)
        }
    }
    impl<T: ?Sized> Pointer for *mut T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            __write_u64_hex(f, (*self) as *const () as usize as u64, true, false, 0, false)
        }
    }
    impl<T: ?Sized> Pointer for &T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            __write_u64_hex(f, ((*self) as *const T) as *const () as usize as u64, true, false, 0, false)
        }
    }
    impl<T: ?Sized> Pointer for &mut T {
        fn fmt(&self, f: &mut Formatter) -> Result {
            __write_u64_hex(f, ((*self) as *const T) as *const () as usize as u64, true, false, 0, false)
        }
    }
    impl Debug for ! {
        fn fmt(&self, _f: &mut Formatter) -> Result {
            match *self {}
        }
    }
    impl Display for ! {
        fn fmt(&self, _f: &mut Formatter) -> Result {
            match *self {}
        }
    }
    pub fn __write_u64_exp<W: Write>(w: &mut W, mut v: u64, neg: bool, upper: bool) -> Result {
        if neg {
            w.write_str("-")?;
        }
        if v == 0 {
            return w.write_str(if upper { "0E0" } else { "0e0" });
        }
        let mut digits: [u8; 20] = [0u8; 20];
        let mut n: usize = 0;
        while v > 0 {
            digits[n] = b'0' + ((v % 10) as u8);
            v /= 10;
            n += 1;
        }
        let exp = n - 1;
        let mut last: usize = 0;
        while last < n - 1 && digits[last] == b'0' {
            last += 1;
        }
        let mut buf: [u8; 24] = [0u8; 24];
        let mut pos: usize = 0;
        buf[pos] = digits[n - 1];
        pos += 1;
        if n - 1 > last {
            buf[pos] = b'.';
            pos += 1;
            let mut k = n - 1;
            while k > last {
                k -= 1;
                buf[pos] = digits[k];
                pos += 1;
            }
        }
        buf[pos] = if upper { b'E' } else { b'e' };
        pos += 1;
        let s = unsafe { crate::str::from_utf8_unchecked(&buf[..pos]) };
        w.write_str(s)?;
        __write_u64_dec(w, exp as u64, 0, false)
    }
    macro_rules! __impl_exp_signed {
        ($($t:ty),*) => {$(
            impl LowerExp for $t {
                fn fmt(&self, f: &mut Formatter) -> Result {
                    let v = (*self) as i64;
                    let neg = v < 0;
                    let mag = if neg { (0i64).wrapping_sub(v) as u64 } else { v as u64 };
                    __write_u64_exp(f, mag, neg, false)
                }
            }
            impl UpperExp for $t {
                fn fmt(&self, f: &mut Formatter) -> Result {
                    let v = (*self) as i64;
                    let neg = v < 0;
                    let mag = if neg { (0i64).wrapping_sub(v) as u64 } else { v as u64 };
                    __write_u64_exp(f, mag, neg, true)
                }
            }
        )*};
    }
    macro_rules! __impl_exp_unsigned {
        ($($t:ty),*) => {$(
            impl LowerExp for $t {
                fn fmt(&self, f: &mut Formatter) -> Result {
                    __write_u64_exp(f, (*self) as u64, false, false)
                }
            }
            impl UpperExp for $t {
                fn fmt(&self, f: &mut Formatter) -> Result {
                    __write_u64_exp(f, (*self) as u64, false, true)
                }
            }
        )*};
    }
    __impl_exp_signed!(i8, i16, i32, i64, isize);
    __impl_exp_unsigned!(u8, u16, u32, u64, usize);
    impl LowerExp for f64 {
        fn fmt(&self, f: &mut Formatter) -> Result {
            __write_f64_exp(f, *self, -1, false)
        }
    }
    impl UpperExp for f64 {
        fn fmt(&self, f: &mut Formatter) -> Result {
            __write_f64_exp(f, *self, -1, true)
        }
    }
    impl LowerExp for f32 {
        fn fmt(&self, f: &mut Formatter) -> Result {
            __write_f64_exp(f, (*self) as f64, -1, false)
        }
    }
    impl UpperExp for f32 {
        fn fmt(&self, f: &mut Formatter) -> Result {
            __write_f64_exp(f, (*self) as f64, -1, true)
        }
    }
    macro_rules! __impl_radix_fmt {
        ($($t:ty),*) => {
            $(
                impl Binary for $t {
                    fn fmt(&self, f: &mut Formatter) -> Result {
                        __write_u64_bin(f, (*self) as u64, f.__alt, f.__width, f.__zero_pad)
                    }
                }
                impl Octal for $t {
                    fn fmt(&self, f: &mut Formatter) -> Result {
                        __write_u64_oct(f, (*self) as u64, f.__alt, f.__width, f.__zero_pad)
                    }
                }
                impl LowerHex for $t {
                    fn fmt(&self, f: &mut Formatter) -> Result {
                        __write_u64_hex(f, (*self) as u64, f.__alt, false, f.__width, f.__zero_pad)
                    }
                }
                impl UpperHex for $t {
                    fn fmt(&self, f: &mut Formatter) -> Result {
                        __write_u64_hex(f, (*self) as u64, f.__alt, true, f.__width, f.__zero_pad)
                    }
                }
            )*
        };
    }
    __impl_radix_fmt!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize);
    macro_rules! __impl_radix_fmt_128 {
        ($($t:ty),*) => {
            $(
                impl Binary for $t {
                    fn fmt(&self, f: &mut Formatter) -> Result {
                        __write_u128_bin(f, (*self) as u128, f.__alt, f.__width, f.__zero_pad)
                    }
                }
                impl Octal for $t {
                    fn fmt(&self, f: &mut Formatter) -> Result {
                        __write_u128_oct(f, (*self) as u128, f.__alt, f.__width, f.__zero_pad)
                    }
                }
                impl LowerHex for $t {
                    fn fmt(&self, f: &mut Formatter) -> Result {
                        __write_u128_hex(f, (*self) as u128, f.__alt, false, f.__width, f.__zero_pad)
                    }
                }
                impl UpperHex for $t {
                    fn fmt(&self, f: &mut Formatter) -> Result {
                        __write_u128_hex(f, (*self) as u128, f.__alt, true, f.__width, f.__zero_pad)
                    }
                }
            )*
        };
    }
    __impl_radix_fmt_128!(u128, i128);

    const ASCII_PRINT: &str =
        " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
    const DIGITS_LO: &str = "0123456789abcdef";
    const DIGITS_HI: &str = "0123456789ABCDEF";

    pub fn __write_padded<W: Write>(
        w: &mut W,
        s: &str,
        width: usize,
        align: u8,
        fill: char,
    ) -> Result {
        if width == 0 {
            return w.write_str(s);
        }
        let len = s.chars().count();
        if len >= width {
            return w.write_str(s);
        }
        let pad = width - len;
        let (left, right) = if align == 2 {
            (pad, 0usize)
        } else if align == 3 {
            let l = pad / 2;
            (l, pad - l)
        } else {
            (0usize, pad)
        };
        let mut i = 0usize;
        while i < left {
            __write_char(w, fill)?;
            i += 1;
        }
        w.write_str(s)?;
        let mut j = 0usize;
        while j < right {
            __write_char(w, fill)?;
            j += 1;
        }
        CoreResult::Ok(())
    }

    pub fn __write_char<W: Write>(w: &mut W, c: char) -> Result {
        let mut buf: [u8; 4] = [0u8; 4];
        let s = c.encode_utf8(&mut buf);
        w.write_str(s)
    }

    pub fn __write_str_debug<W: Write>(w: &mut W, s: &str) -> Result {
        w.write_str("\"")?;
        let mut seg_start: usize = 0;
        let mut it = crate::str::char_indices(s);
        while let crate::option::Option::Some((idx, c)) = it.next() {
            let esc = match c {
                '\t' => crate::option::Option::Some("\\t"),
                '\r' => crate::option::Option::Some("\\r"),
                '\n' => crate::option::Option::Some("\\n"),
                '\\' => crate::option::Option::Some("\\\\"),
                '"' => crate::option::Option::Some("\\\""),
                '\0' => crate::option::Option::Some("\\0"),
                _ => crate::option::Option::None,
            };
            if let crate::option::Option::Some(e) = esc {
                if idx > seg_start {
                    w.write_str(&s[seg_start..idx])?;
                }
                w.write_str(e)?;
                seg_start = idx + c.len_utf8();
            } else {
                let cp = c as u32;
                if cp < 0x20 || cp == 0x7F {
                    if idx > seg_start {
                        w.write_str(&s[seg_start..idx])?;
                    }
                    w.write_str("\\u{")?;
                    __write_u64_hex(w, cp as u64, false, false, 0, false)?;
                    w.write_str("}")?;
                    seg_start = idx + c.len_utf8();
                }
            }
        }
        if seg_start < s.len() {
            w.write_str(&s[seg_start..])?;
        }
        w.write_str("\"")
    }

    pub fn __write_char_debug<W: Write>(w: &mut W, c: char) -> Result {
        w.write_str("'")?;
        match c {
            '\t' => w.write_str("\\t")?,
            '\r' => w.write_str("\\r")?,
            '\n' => w.write_str("\\n")?,
            '\\' => w.write_str("\\\\")?,
            '\'' => w.write_str("\\'")?,
            '\0' => w.write_str("\\0")?,
            _ => {
                let cp = c as u32;
                if cp < 0x20 || cp == 0x7F {
                    w.write_str("\\u{")?;
                    __write_u64_hex(w, cp as u64, false, false, 0, false)?;
                    w.write_str("}")?;
                } else {
                    __write_char(w, c)?;
                }
            }
        }
        w.write_str("'")
    }

    pub fn __write_bool<W: Write>(w: &mut W, b: bool) -> Result {
        if b {
            w.write_str("true")
        } else {
            w.write_str("false")
        }
    }

    pub fn __write_u64_dec<W: Write>(
        w: &mut W,
        mut val: u64,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        let mut buf: [u8; 24] = [0u8; 24];
        let mut len: usize = 0;
        if val == 0 {
            buf[0] = 0;
            len = 1;
        } else {
            while val > 0 {
                buf[len] = (val % 10) as u8;
                val /= 10;
                len += 1;
            }
        }
        let mut pad = if width > len { width - len } else { 0 };
        while pad > 0 {
            if zero_pad {
                w.write_str("0")?;
            } else {
                w.write_str(" ")?;
            }
            pad -= 1;
        }
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = buf[i] as usize;
            w.write_str(&DIGITS_LO[d..d + 1])?;
        }
        CoreResult::Ok(())
    }

    pub fn __write_i64_dec<W: Write>(
        w: &mut W,
        val: i64,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        if val >= 0 {
            return __write_u64_dec(w, val as u64, width, zero_pad);
        }
        let mut mag = (0u64).wrapping_sub(val as u64);
        let mut buf: [u8; 24] = [0u8; 24];
        let mut len: usize = 0;
        while mag > 0 {
            buf[len] = (mag % 10) as u8;
            mag /= 10;
            len += 1;
        }
        let total = len + 1;
        let mut pad = if width > total { width - total } else { 0 };
        if !zero_pad {
            while pad > 0 {
                w.write_str(" ")?;
                pad -= 1;
            }
        }
        w.write_str("-")?;
        if zero_pad {
            while pad > 0 {
                w.write_str("0")?;
                pad -= 1;
            }
        }
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = buf[i] as usize;
            w.write_str(&DIGITS_LO[d..d + 1])?;
        }
        CoreResult::Ok(())
    }

    pub fn __write_u64_dec_sign<W: Write>(
        w: &mut W,
        mut val: u64,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        let mut buf: [u8; 24] = [0u8; 24];
        let mut len: usize = 0;
        if val == 0 {
            buf[0] = 0;
            len = 1;
        } else {
            while val > 0 {
                buf[len] = (val % 10) as u8;
                val /= 10;
                len += 1;
            }
        }
        let total = len + 1;
        let mut pad = if width > total { width - total } else { 0 };
        if !zero_pad {
            while pad > 0 {
                w.write_str(" ")?;
                pad -= 1;
            }
        }
        w.write_str("+")?;
        if zero_pad {
            while pad > 0 {
                w.write_str("0")?;
                pad -= 1;
            }
        }
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = buf[i] as usize;
            w.write_str(&DIGITS_LO[d..d + 1])?;
        }
        CoreResult::Ok(())
    }

    pub fn __write_i64_dec_sign<W: Write>(
        w: &mut W,
        val: i64,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        if val >= 0 {
            __write_u64_dec_sign(w, val as u64, width, zero_pad)
        } else {
            __write_i64_dec(w, val, width, zero_pad)
        }
    }

    pub fn __write_u128_dec_sign<W: Write>(
        w: &mut W,
        mut val: u128,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        let mut buf: [u8; 40] = [0u8; 40];
        let mut len: usize = 0;
        if val == 0 {
            buf[0] = 0;
            len = 1;
        } else {
            while val > 0 {
                buf[len] = (val % 10) as u8;
                val /= 10;
                len += 1;
            }
        }
        let total = len + 1;
        let mut pad = if width > total { width - total } else { 0 };
        if !zero_pad {
            while pad > 0 {
                w.write_str(" ")?;
                pad -= 1;
            }
        }
        w.write_str("+")?;
        if zero_pad {
            while pad > 0 {
                w.write_str("0")?;
                pad -= 1;
            }
        }
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = buf[i] as usize;
            w.write_str(&DIGITS_LO[d..d + 1])?;
        }
        CoreResult::Ok(())
    }

    pub fn __write_i128_dec_sign<W: Write>(
        w: &mut W,
        val: i128,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        if val >= 0 {
            __write_u128_dec_sign(w, val as u128, width, zero_pad)
        } else {
            __write_i128_dec(w, val, width, zero_pad)
        }
    }

    pub fn __write_f64_sign<W: Write>(w: &mut W, val: f64, prec: i32) -> Result {
        if val == val && (val.to_bits() >> 63) == 0 {
            w.write_str("+")?;
        }
        __write_f64(w, val, prec)
    }

    pub fn __write_f32_sign<W: Write>(w: &mut W, val: f32, prec: i32) -> Result {
        if val == val && (val.to_bits() >> 31) == 0 {
            w.write_str("+")?;
        }
        __write_f32(w, val, prec)
    }

    pub fn __write_f64_exp_sign<W: Write>(
        w: &mut W,
        val: f64,
        prec: i32,
        upper: bool,
    ) -> Result {
        if val == val && (val.to_bits() >> 63) == 0 {
            w.write_str("+")?;
        }
        __write_f64_exp(w, val, prec, upper)
    }

    pub fn __write_u64_oct<W: Write>(
        w: &mut W,
        mut val: u64,
        alt: bool,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        let mut buf: [u8; 24] = [0u8; 24];
        let mut len: usize = 0;
        if val == 0 {
            buf[0] = 0;
            len = 1;
        } else {
            while val > 0 {
                buf[len] = (val & 7) as u8;
                val >>= 3;
                len += 1;
            }
        }
        let pref_len: usize = if alt { 2 } else { 0 };
        let mut pad = if width > len + pref_len { width - len - pref_len } else { 0 };
        if !zero_pad {
            while pad > 0 {
                w.write_str(" ")?;
                pad -= 1;
            }
        }
        if alt {
            w.write_str("0o")?;
        }
        if zero_pad {
            while pad > 0 {
                w.write_str("0")?;
                pad -= 1;
            }
        }
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = buf[i] as usize;
            w.write_str(&DIGITS_LO[d..d + 1])?;
        }
        CoreResult::Ok(())
    }

    pub fn __write_u64_bin<W: Write>(
        w: &mut W,
        mut val: u64,
        alt: bool,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        let mut buf: [u8; 64] = [0u8; 64];
        let mut len: usize = 0;
        if val == 0 {
            buf[0] = 0;
            len = 1;
        } else {
            while val > 0 {
                buf[len] = (val & 1) as u8;
                val >>= 1;
                len += 1;
            }
        }
        let pref_len: usize = if alt { 2 } else { 0 };
        let mut pad = if width > len + pref_len { width - len - pref_len } else { 0 };
        if !zero_pad {
            while pad > 0 {
                w.write_str(" ")?;
                pad -= 1;
            }
        }
        if alt {
            w.write_str("0b")?;
        }
        if zero_pad {
            while pad > 0 {
                w.write_str("0")?;
                pad -= 1;
            }
        }
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = buf[i] as usize;
            w.write_str(&DIGITS_LO[d..d + 1])?;
        }
        CoreResult::Ok(())
    }

    pub fn __write_u64_hex<W: Write>(
        w: &mut W,
        mut val: u64,
        alt: bool,
        upper: bool,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        let mut buf: [u8; 20] = [0u8; 20];
        let mut len: usize = 0;
        if val == 0 {
            buf[0] = 0;
            len = 1;
        } else {
            while val > 0 {
                buf[len] = (val & 0xf) as u8;
                val >>= 4;
                len += 1;
            }
        }
        let prefix_len: usize = if alt { 2 } else { 0 };
        let total = len + prefix_len;
        let mut pad = if width > total { width - total } else { 0 };
        if !zero_pad {
            while pad > 0 {
                w.write_str(" ")?;
                pad -= 1;
            }
        }
        if alt {
            w.write_str("0x")?;
        }
        if zero_pad {
            while pad > 0 {
                w.write_str("0")?;
                pad -= 1;
            }
        }
        let digits = if upper { DIGITS_HI } else { DIGITS_LO };
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = buf[i] as usize;
            w.write_str(&digits[d..d + 1])?;
        }
        CoreResult::Ok(())
    }

    pub fn __write_u128_oct<W: Write>(
        w: &mut W,
        mut val: u128,
        alt: bool,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        let mut buf: [u8; 44] = [0u8; 44];
        let mut len: usize = 0;
        if val == 0 {
            buf[0] = 0;
            len = 1;
        } else {
            while val > 0 {
                buf[len] = (val & 7) as u8;
                val >>= 3;
                len += 1;
            }
        }
        let pref_len: usize = if alt { 2 } else { 0 };
        let mut pad = if width > len + pref_len { width - len - pref_len } else { 0 };
        if !zero_pad {
            while pad > 0 {
                w.write_str(" ")?;
                pad -= 1;
            }
        }
        if alt {
            w.write_str("0o")?;
        }
        if zero_pad {
            while pad > 0 {
                w.write_str("0")?;
                pad -= 1;
            }
        }
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = buf[i] as usize;
            w.write_str(&DIGITS_LO[d..d + 1])?;
        }
        CoreResult::Ok(())
    }

    pub fn __write_u128_bin<W: Write>(
        w: &mut W,
        mut val: u128,
        alt: bool,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        let mut buf: [u8; 128] = [0u8; 128];
        let mut len: usize = 0;
        if val == 0 {
            buf[0] = 0;
            len = 1;
        } else {
            while val > 0 {
                buf[len] = (val & 1) as u8;
                val >>= 1;
                len += 1;
            }
        }
        let pref_len: usize = if alt { 2 } else { 0 };
        let mut pad = if width > len + pref_len { width - len - pref_len } else { 0 };
        if !zero_pad {
            while pad > 0 {
                w.write_str(" ")?;
                pad -= 1;
            }
        }
        if alt {
            w.write_str("0b")?;
        }
        if zero_pad {
            while pad > 0 {
                w.write_str("0")?;
                pad -= 1;
            }
        }
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = buf[i] as usize;
            w.write_str(&DIGITS_LO[d..d + 1])?;
        }
        CoreResult::Ok(())
    }

    pub fn __write_u128_hex<W: Write>(
        w: &mut W,
        mut val: u128,
        alt: bool,
        upper: bool,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        let mut buf: [u8; 32] = [0u8; 32];
        let mut len: usize = 0;
        if val == 0 {
            buf[0] = 0;
            len = 1;
        } else {
            while val > 0 {
                buf[len] = (val & 0xf) as u8;
                val >>= 4;
                len += 1;
            }
        }
        let prefix_len: usize = if alt { 2 } else { 0 };
        let total = len + prefix_len;
        let mut pad = if width > total { width - total } else { 0 };
        if !zero_pad {
            while pad > 0 {
                w.write_str(" ")?;
                pad -= 1;
            }
        }
        if alt {
            w.write_str("0x")?;
        }
        if zero_pad {
            while pad > 0 {
                w.write_str("0")?;
                pad -= 1;
            }
        }
        let digits = if upper { DIGITS_HI } else { DIGITS_LO };
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = buf[i] as usize;
            w.write_str(&digits[d..d + 1])?;
        }
        CoreResult::Ok(())
    }

    pub fn __write_u128_dec<W: Write>(
        w: &mut W,
        mut val: u128,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        let mut buf: [u8; 40] = [0u8; 40];
        let mut len: usize = 0;
        if val == 0 {
            buf[0] = 0;
            len = 1;
        } else {
            while val > 0 {
                buf[len] = (val % 10) as u8;
                val /= 10;
                len += 1;
            }
        }
        let mut pad = if width > len { width - len } else { 0 };
        let pad_s = if zero_pad { "0" } else { " " };
        while pad > 0 {
            w.write_str(pad_s)?;
            pad -= 1;
        }
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = buf[i] as usize;
            w.write_str(&DIGITS_LO[d..d + 1])?;
        }
        CoreResult::Ok(())
    }

    pub fn __write_i128_dec<W: Write>(
        w: &mut W,
        val: i128,
        width: usize,
        zero_pad: bool,
    ) -> Result {
        let neg = val < 0;
        let mag: u128 = if neg {
            (0u128).wrapping_sub(val as u128)
        } else {
            val as u128
        };
        if !neg {
            return __write_u128_dec(w, mag, width, zero_pad);
        }
        let mut buf: [u8; 40] = [0u8; 40];
        let mut len: usize = 0;
        let mut tmp = mag;
        while tmp > 0 {
            buf[len] = (tmp % 10) as u8;
            tmp /= 10;
            len += 1;
        }
        let total = len + 1;
        let mut pad = if width > total { width - total } else { 0 };
        if !zero_pad {
            while pad > 0 {
                w.write_str(" ")?;
                pad -= 1;
            }
        }
        w.write_str("-")?;
        if zero_pad {
            while pad > 0 {
                w.write_str("0")?;
                pad -= 1;
            }
        }
        let mut i = len;
        while i > 0 {
            i -= 1;
            let d = buf[i] as usize;
            w.write_str(&DIGITS_LO[d..d + 1])?;
        }
        CoreResult::Ok(())
    }

    fn __write_rust_exp_bytes<W: Write>(w: &mut W, bytes: &[u8], trim_frac: bool) -> Result {
        let mut e_pos: usize = bytes.len();
        let mut i: usize = 0;
        while i < bytes.len() {
            if bytes[i] == b'e' || bytes[i] == b'E' {
                e_pos = i;
                break;
            }
            i += 1;
        }
        let mut m_end = e_pos;
        if trim_frac {
            let mut has_dot = false;
            let mut k: usize = 0;
            while k < m_end {
                if bytes[k] == b'.' {
                    has_dot = true;
                    break;
                }
                k += 1;
            }
            if has_dot {
                while m_end > 0 && bytes[m_end - 1] == b'0' {
                    m_end -= 1;
                }
                if m_end > 0 && bytes[m_end - 1] == b'.' {
                    m_end -= 1;
                }
            }
        }
        let mant = unsafe { crate::str::from_utf8_unchecked(&bytes[..m_end]) };
        w.write_str(mant)?;
        if e_pos >= bytes.len() {
            return CoreResult::Ok(());
        }
        let echar = unsafe { crate::str::from_utf8_unchecked(&bytes[e_pos..e_pos + 1]) };
        w.write_str(echar)?;
        let mut pos = e_pos + 1;
        if pos < bytes.len() && bytes[pos] == b'-' {
            w.write_str("-")?;
            pos += 1;
        } else if pos < bytes.len() && bytes[pos] == b'+' {
            pos += 1;
        }
        while pos + 1 < bytes.len() && bytes[pos] == b'0' {
            pos += 1;
        }
        let exp_str = unsafe { crate::str::from_utf8_unchecked(&bytes[pos..]) };
        w.write_str(exp_str)
    }

    pub fn __write_f64_exp<W: Write>(w: &mut W, mut val: f64, prec: i32, upper: bool) -> Result {
        if val != val {
            return w.write_str("NaN");
        }
        let bits = val.to_bits();
        if (bits >> 63) != 0 {
            w.write_str("-")?;
            val = -val;
        }
        if (bits & 0x7fff_ffff_ffff_ffffu64) == 0x7ff0_0000_0000_0000u64 {
            return w.write_str("inf");
        }
        let fmt_c = if upper { b"%.*E\0".as_ptr() } else { b"%.*e\0".as_ptr() };
        let use_prec = if prec < 0 { 16i32 } else { prec };
        let trim_frac = prec < 0;
        let mut stack_buf: [u8; 128] = [0u8; 128];
        let n = unsafe { snprintf(stack_buf.as_mut_ptr(), 128, fmt_c, use_prec, val) };
        if n >= 0 && (n as usize) < 128 {
            return __write_rust_exp_bytes(w, &stack_buf[..(n as usize)], trim_frac);
        }
        let mut cap: usize = if n >= 0 { (n as usize) + 1 } else { 512 };
        while cap <= 65536 {
            let heap = unsafe { malloc(cap) };
            if (heap as usize) == 0 {
                return CoreResult::Ok(());
            }
            let n2 = unsafe { snprintf(heap, cap, fmt_c, use_prec, val) };
            if n2 >= 0 && (n2 as usize) < cap {
                let sl = unsafe { crate::slice::from_raw_parts(heap as *const u8, n2 as usize) };
                let res = __write_rust_exp_bytes(w, sl, trim_frac);
                unsafe { free(heap) };
                return res;
            }
            unsafe { free(heap) };
            cap = if n2 >= 0 && (n2 as usize) + 1 > cap {
                (n2 as usize) + 1
            } else {
                cap * 2
            };
        }
        CoreResult::Ok(())
    }

    pub fn __write_f64<W: Write>(w: &mut W, mut val: f64, prec: i32) -> Result {
        if val != val {
            return w.write_str("NaN");
        }
        let bits = val.to_bits();
        let neg = (bits >> 63) != 0;
        if neg {
            w.write_str("-")?;
            val = -val;
        }
        if (bits & 0x7fff_ffff_ffff_ffffu64) == 0x7ff0_0000_0000_0000u64 {
            return w.write_str("inf");
        }
        if prec >= 0 {
            let fmt_c = b"%.*f\0".as_ptr();
            let mut stack_buf: [u8; 128] = [0u8; 128];
            let n = unsafe { snprintf(stack_buf.as_mut_ptr(), 128, fmt_c, prec, val) };
            if n >= 0 && (n as usize) < 128 {
                let s = unsafe { crate::str::from_utf8_unchecked(&stack_buf[..(n as usize)]) };
                return w.write_str(s);
            }
            let mut cap: usize = if n >= 0 { (n as usize) + 1 } else { 512 };
            while cap <= 65536 {
                let heap = unsafe { malloc(cap) };
                if (heap as usize) == 0 {
                    return CoreResult::Ok(());
                }
                let n2 = unsafe { snprintf(heap, cap, fmt_c, prec, val) };
                if n2 >= 0 && (n2 as usize) < cap {
                    let sl =
                        unsafe { crate::slice::from_raw_parts(heap as *const u8, n2 as usize) };
                    let s = unsafe { crate::str::from_utf8_unchecked(sl) };
                    let res = w.write_str(s);
                    unsafe { free(heap) };
                    return res;
                }
                unsafe { free(heap) };
                cap = if n2 >= 0 && (n2 as usize) + 1 > cap {
                    (n2 as usize) + 1
                } else {
                    cap * 2
                };
            }
            return CoreResult::Ok(());
        }
        if val >= 1.0e18 {
            let mut exp10: usize = 0;
            let mut m = val;
            while m >= 1.0e100 {
                m /= 1.0e100;
                exp10 += 100;
            }
            while m >= 1.0e10 {
                m /= 1.0e10;
                exp10 += 10;
            }
            while m >= 10.0 {
                m /= 10.0;
                exp10 += 1;
            }
            let mut scaled = (m * 1.0e14 + 0.5).floor() as u64;
            if scaled >= 1_000_000_000_000_000u64 {
                scaled /= 10;
                exp10 += 1;
            }
            let mut buf: [u8; 20] = [0u8; 20];
            let mut n: usize = 0;
            let mut tmp = scaled;
            while tmp > 0 {
                buf[n] = (tmp % 10) as u8;
                tmp /= 10;
                n += 1;
            }
            let mut trim: usize = 0;
            while trim + 1 < n && buf[trim] == 0 {
                trim += 1;
            }
            let sig = n - trim;
            let mut k = n;
            while k > trim {
                k -= 1;
                let ch = [b'0' + buf[k]];
                let s = unsafe { crate::str::from_utf8_unchecked(&ch) };
                w.write_str(s)?;
            }
            let mut zeros = if exp10 + 1 > sig { exp10 + 1 - sig } else { 0 };
            while zeros > 0 {
                w.write_str("0")?;
                zeros -= 1;
            }
            return CoreResult::Ok(());
        }
        if val > 1.0e18 {
            return w.write_str("inf");
        }
        let mut scale: f64 = 1.0;
        let mut iscale: u64 = 1;
        let mut d: usize = 0;
        while d <= 15 && val * scale < 9.0e18 {
            let rounded = (val * scale + 0.5).floor();
            if rounded / scale == val {
                let scaled_int = rounded as u64;
                let int_part = if d == 0 { scaled_int } else { scaled_int / iscale };
                __write_u64_dec(w, int_part, 0, false)?;
                if d > 0 {
                    let mut frac = scaled_int % iscale;
                    let mut width = d;
                    while width > 0 && (frac % 10) == 0 {
                        frac /= 10;
                        width -= 1;
                    }
                    if width > 0 {
                        w.write_str(".")?;
                        __write_u64_dec(w, frac, width, true)?;
                    }
                }
                return CoreResult::Ok(());
            }
            scale *= 10.0;
            iscale *= 10;
            d += 1;
        }
        let fmt_e = b"%.*e\0".as_ptr();
        let mut ebuf: [u8; 64] = [0u8; 64];
        let mut sig: i32 = 1;
        while sig <= 17 {
            let n = unsafe { snprintf(ebuf.as_mut_ptr(), 64, fmt_e, sig - 1, val) };
            if n > 0 && (n as usize) < 63 {
                let len = n as usize;
                ebuf[len] = 0;
                let parsed = unsafe { strtod(ebuf.as_ptr(), 0 as *mut *mut u8) };
                if parsed == val || sig == 17 {
                    let mut mdigs: [u8; 24] = [0u8; 24];
                    let mut mlen: usize = 0;
                    let mut pos: usize = 0;
                    while pos < len && ebuf[pos] != b'e' && ebuf[pos] != b'E' {
                        let ch = ebuf[pos];
                        if ch >= b'0' && ch <= b'9' && mlen < 24 {
                            mdigs[mlen] = ch;
                            mlen += 1;
                        }
                        pos += 1;
                    }
                    let mut exp_neg = false;
                    let mut exp_abs: i32 = 0;
                    if pos < len && (ebuf[pos] == b'e' || ebuf[pos] == b'E') {
                        pos += 1;
                        if pos < len && ebuf[pos] == b'-' {
                            exp_neg = true;
                            pos += 1;
                        } else if pos < len && ebuf[pos] == b'+' {
                            pos += 1;
                        }
                        while pos < len && ebuf[pos] >= b'0' && ebuf[pos] <= b'9' {
                            exp_abs = exp_abs * 10 + ((ebuf[pos] - b'0') as i32);
                            pos += 1;
                        }
                    }
                    let exp10: i32 = if exp_neg { -exp_abs } else { exp_abs };
                    while mlen > 1 && mdigs[mlen - 1] == b'0' {
                        mlen -= 1;
                    }
                    if mlen > 0 {
                        if exp10 < 0 {
                            w.write_str("0.")?;
                            let mut z: i32 = -exp10 - 1;
                            while z > 0 {
                                w.write_str("0")?;
                                z -= 1;
                            }
                            let s = unsafe { crate::str::from_utf8_unchecked(&mdigs[..mlen]) };
                            return w.write_str(s);
                        }
                        let int_len = (exp10 as usize) + 1;
                        if int_len >= mlen {
                            let s = unsafe { crate::str::from_utf8_unchecked(&mdigs[..mlen]) };
                            w.write_str(s)?;
                            let mut z = int_len - mlen;
                            while z > 0 {
                                w.write_str("0")?;
                                z -= 1;
                            }
                            return CoreResult::Ok(());
                        }
                        let s_int = unsafe { crate::str::from_utf8_unchecked(&mdigs[..int_len]) };
                        w.write_str(s_int)?;
                        w.write_str(".")?;
                        let s_frac =
                            unsafe { crate::str::from_utf8_unchecked(&mdigs[int_len..mlen]) };
                        return w.write_str(s_frac);
                    }
                }
            }
            sig += 1;
        }
        let int_part = val.floor();
        let ip = int_part as u64;
        __write_u64_dec(w, ip, 0, false)?;
        let mut frac = val - int_part;
        if frac > 1.0e-12 {
            w.write_str(".")?;
            let mut digs: [u8; 16] = [0u8; 16];
            let mut count: usize = 0;
            while count < 12 && frac > 1.0e-12 {
                frac *= 10.0;
                let dg = frac.floor() as u8;
                digs[count] = dg;
                frac -= (dg as f64);
                count += 1;
            }
            while count > 0 && digs[count - 1] == 0 {
                count -= 1;
            }
            let mut i: usize = 0;
            while i < count {
                let dg = digs[i] as usize;
                w.write_str(&DIGITS_LO[dg..dg + 1])?;
                i += 1;
            }
        }
        CoreResult::Ok(())
    }

    pub fn __write_f32<W: Write>(w: &mut W, mut val: f32, prec: i32) -> Result {
        if prec >= 0 {
            return __write_f64(w, val as f64, prec);
        }
        if val != val {
            return w.write_str("NaN");
        }
        let bits = val.to_bits();
        if (bits >> 31) != 0 {
            w.write_str("-")?;
            val = -val;
        }
        if (bits & 0x7fff_ffffu32) == 0x7f80_0000u32 {
            return w.write_str("inf");
        }
        let vd = val as f64;
        if vd >= 1.0e18 {
            return __write_f64(w, vd, -1);
        }
        let mut scale: f64 = 1.0;
        let mut iscale: u64 = 1;
        let mut d: usize = 0;
        while d <= 9 && vd * scale < 9.0e18 {
            let rounded = (vd * scale + 0.5).floor();
            if ((rounded / scale) as f32) == val {
                let mut scaled_int = rounded as u64;
                if d == 0 && scaled_int >= 10_000_000 {
                    let mut p: u64 = 10;
                    while p <= 1_000_000_000_000_000_000 && p <= scaled_int {
                        let cand = (scaled_int + p / 2) / p * p;
                        if (cand as f64 as f32) == val {
                            scaled_int = cand;
                        } else {
                            break;
                        }
                        if p > 100_000_000_000_000_000 {
                            break;
                        }
                        p *= 10;
                    }
                }
                let int_part = if d == 0 { scaled_int } else { scaled_int / iscale };
                __write_u64_dec(w, int_part, 0, false)?;
                if d > 0 {
                    let mut frac = scaled_int % iscale;
                    let mut width = d;
                    while width > 0 && (frac % 10) == 0 {
                        frac /= 10;
                        width -= 1;
                    }
                    if width > 0 {
                        w.write_str(".")?;
                        __write_u64_dec(w, frac, width, true)?;
                    }
                }
                return CoreResult::Ok(());
            }
            scale *= 10.0;
            iscale *= 10;
            d += 1;
        }
        __write_f64(w, vd, -1)
    }

    pub struct Arguments<'a> {
        pub fmt: crate::string::String,
        pub __lit: crate::option::Option<&'static str>,
        pub _marker: crate::marker::PhantomData<&'a ()>,
    }

    impl<'a> Arguments<'a> {
        pub const fn as_str(&self) -> crate::option::Option<&'static str> {
            self.__lit
        }
        pub fn __from_string(fmt: crate::string::String) -> Arguments<'a> {
            Arguments {
                fmt,
                __lit: crate::option::Option::None,
                _marker: crate::marker::PhantomData,
            }
        }
    }

    impl<'a> Display for Arguments<'a> {
        fn fmt(&self, f: &mut Formatter) -> Result {
            f.write_str(self.fmt.as_str())
        }
    }

    impl<'a> Debug for Arguments<'a> {
        fn fmt(&self, f: &mut Formatter) -> Result {
            f.write_str(self.fmt.as_str())
        }
    }

    impl<'a> crate::clone::Clone for Arguments<'a> {
        fn clone(&self) -> Arguments<'a> {
            Arguments {
                fmt: self.fmt.clone(),
                __lit: self.__lit,
                _marker: crate::marker::PhantomData,
            }
        }
    }

    pub fn write(output: &mut dyn Write, args: Arguments<'_>) -> Result {
        output.write_str(args.fmt.as_str())
    }

    pub fn format(args: Arguments<'_>) -> crate::string::String {
        args.fmt
    }

    pub struct FromFn<F>(pub F);

    impl<F: crate::ops::Fn(&mut Formatter) -> Result> Display for FromFn<F> {
        fn fmt(&self, f: &mut Formatter) -> Result {
            (self.0)(f)
        }
    }

    impl<F: crate::ops::Fn(&mut Formatter) -> Result> Debug for FromFn<F> {
        fn fmt(&self, f: &mut Formatter) -> Result {
            (self.0)(f)
        }
    }

    pub fn from_fn<F: crate::ops::Fn(&mut Formatter) -> Result>(f: F) -> FromFn<F> {
        FromFn(f)
    }
}

