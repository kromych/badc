pub mod fmt {
    use crate::result::Result as CoreResult;

    #[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
    pub struct Error;
    pub type Result = CoreResult<(), Error>;

    pub trait Write {
        fn write_str(&mut self, s: &str) -> Result;

        fn write_char(&mut self, c: char) -> Result {
            __write_char(self, c)
        }
    }

    pub struct Formatter {
        pub __ctx: *mut u8,
        pub __write_fn: fn(*mut u8, &str) -> Result,
        pub __alt: bool,
        pub __indent: usize,
    }

    impl Write for Formatter {
        fn write_str(&mut self, s: &str) -> Result {
            (self.__write_fn)(self.__ctx, s)
        }
    }

    impl<W: Write> Write for &mut W {
        fn write_str(&mut self, s: &str) -> Result {
            <W as Write>::write_str(*self, s)
        }
    }

    pub struct DebugStruct {
        pub fmt: *mut Formatter,
        pub has_fields: bool,
    }

    impl DebugStruct {
        pub fn field<T: Debug>(&mut self, name: &str, value: &T) -> &mut DebugStruct {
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
                    let _ = Debug::fmt(value, f);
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
                    let _ = Debug::fmt(value, f);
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
    }

    pub struct DebugTuple {
        pub fmt: *mut Formatter,
        pub has_fields: bool,
    }

    impl DebugTuple {
        pub fn field<T: Debug>(&mut self, value: &T) -> &mut DebugTuple {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("(\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = Debug::fmt(value, f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        let _ = f.write_str("(");
                        self.has_fields = true;
                    }
                    let _ = Debug::fmt(value, f);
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
    }

    pub struct DebugList {
        pub fmt: *mut Formatter,
        pub has_fields: bool,
    }

    impl DebugList {
        pub fn entry<T: Debug>(&mut self, value: &T) -> &mut DebugList {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = Debug::fmt(value, f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        self.has_fields = true;
                    }
                    let _ = Debug::fmt(value, f);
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
        pub fn entry<K: Debug, V: Debug>(&mut self, key: &K, value: &V) -> &mut DebugMap {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = Debug::fmt(key, f);
                    let _ = f.write_str(": ");
                    let _ = Debug::fmt(value, f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        self.has_fields = true;
                    }
                    let _ = Debug::fmt(key, f);
                    let _ = f.write_str(": ");
                    let _ = Debug::fmt(value, f);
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
        pub fn entry<T: Debug>(&mut self, value: &T) -> &mut DebugSet {
            unsafe {
                let f = &mut *self.fmt;
                if f.__alt {
                    if !self.has_fields {
                        let _ = f.write_str("\n");
                        self.has_fields = true;
                    }
                    f.__indent += 4;
                    let _ = f.__write_indent();
                    let _ = Debug::fmt(value, f);
                    f.__indent -= 4;
                    let _ = f.write_str(",\n");
                } else {
                    if self.has_fields {
                        let _ = f.write_str(", ");
                    } else {
                        self.has_fields = true;
                    }
                    let _ = Debug::fmt(value, f);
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

    pub fn __make_formatter_alt<W: Write>(w: &mut W, alt: bool) -> Formatter {
        Formatter {
            __ctx: (w as *mut W) as *mut u8,
            __write_fn: __trampoline::<W>,
            __alt: alt,
            __indent: 0,
        }
    }

    pub fn __make_formatter<W: Write>(w: &mut W) -> Formatter {
        __make_formatter_alt(w, false)
    }

    pub trait Display {
        fn fmt(&self, f: &mut Formatter) -> Result;
    }

    pub trait Debug {
        fn fmt(&self, f: &mut Formatter) -> Result;
    }

    const ASCII_PRINT: &str =
        " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";
    const DIGITS_LO: &str = "0123456789abcdef";
    const DIGITS_HI: &str = "0123456789ABCDEF";

    pub fn __write_char<W: Write>(w: &mut W, c: char) -> Result {
        let mut buf: [u8; 4] = [0u8; 4];
        let s = c.encode_utf8(&mut buf);
        w.write_str(s)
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
        if val < 0 {
            w.write_str("-")?;
            let mag = (0u64).wrapping_sub(val as u64);
            let rem_w = if width > 1 { width - 1 } else { 0 };
            __write_u64_dec(w, mag, rem_w, zero_pad)
        } else {
            __write_u64_dec(w, val as u64, width, zero_pad)
        }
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
            if upper {
                w.write_str("0X")?;
            } else {
                w.write_str("0x")?;
            }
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
        if prec < 0 && val >= 1.0e18 {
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
        if prec >= 0 {
            let mut scale: f64 = 1.0;
            let mut k: i32 = 0;
            while k < prec {
                scale *= 10.0;
                k += 1;
            }
            let rounded = (val * scale + 0.5).floor();
            let scaled_int = rounded as u64;
            let iscale = scale as u64;
            let int_part = if prec == 0 { scaled_int } else { scaled_int / iscale };
            __write_u64_dec(w, int_part, 0, false)?;
            if prec > 0 {
                w.write_str(".")?;
                let frac = scaled_int % iscale;
                __write_u64_dec(w, frac, prec as usize, true)?;
            }
            return CoreResult::Ok(());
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
        __write_f64(w, vd, -1)
    }

    pub struct Arguments<'a> {
        pub fmt: crate::string::String,
        pub _marker: crate::marker::PhantomData<&'a ()>,
    }

    impl<'a> Arguments<'a> {
        pub fn as_str(&self) -> crate::option::Option<&'static str> {
            crate::option::Option::None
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
}

