//! Format integer, string and floating-point arguments for printf.

use super::{
    C5Error, Libc, Memory, Round, StoreKind, Varargs, Vec, format, host_index, read_cstring_bytes,
    store_to_memory,
};
use crate::badc_codegen::{bigint::BigInt, softfloat::F128};

/// Argument-width selector from a conversion spec's length
/// modifier (C99 7.19.6.1p7). The variadic tail holds one i64
/// per argument; the modifier decides how many low bits carry
/// the value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ArgLen {
    Char,  // hh
    Short, // h
    Int,   // (none)
    Long,  // 64-bit: ll / j / z / t / L, and l where `long` is 64 bits
}

/// One parsed conversion specification (C99 7.19.6.1p4).
struct PrintfSpec {
    minus: bool,
    plus: bool,
    space: bool,
    alt: bool,
    zero: bool,
    width: Option<usize>,
    precision: Option<usize>,
    len: ArgLen,
    /// `L`: a floating conversion's argument is a `long double`.
    long_double: bool,
    conv: u8,
}

/// printf formatter (C99 7.19.6.1). Parses the full spec grammar
/// -- flags, width (incl. `*`), precision (incl. `.*`), length
/// modifiers -- and pulls arguments from `args` as each
/// conversion requires. Returns the raw output bytes for the
/// caller to hand to `host.write`. An unrecognized conversion
/// emits its spec text verbatim without consuming an argument
/// (undefined per 7.19.6.1p9).
/// A conversion's width or precision written as digits, saturated past
/// `INT_MAX`, which no count of characters `printf` returns can reach.
fn printf_field(fmt: &[u8], i: &mut usize) -> usize {
    let mut v = 0usize;
    while let Some(d) = fmt.get(*i).filter(|d| d.is_ascii_digit()) {
        v = v
            .saturating_mul(10)
            .saturating_add((d - b'0') as usize)
            .min(PRINTF_LIMIT + 1);
        *i += 1;
    }
    v
}

/// The most characters a `printf` call can produce: it returns their count
/// as an `int` (C17 7.21.6.1p14), and fails with `EOVERFLOW` past it (POSIX).
const PRINTF_LIMIT: usize = i32::MAX as usize;

/// The output of `fmt` over `args`, or `None` when its length, or a width or
/// precision of one of its conversions, is past [`PRINTF_LIMIT`].
pub(super) fn format_printf(
    fmt: &[u8],
    mut args: Varargs<'_>,
    mem: &mut Memory,
) -> Result<Option<Vec<u8>>, C5Error> {
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    while i < fmt.len() {
        let c = fmt[i];
        i += 1;
        if c != b'%' {
            out.push(c);
            continue;
        }
        let spec_start = i;
        let mut s = PrintfSpec {
            minus: false,
            plus: false,
            space: false,
            alt: false,
            zero: false,
            width: None,
            precision: None,
            len: ArgLen::Int,
            long_double: false,
            conv: 0,
        };
        while let Some(&f) = fmt.get(i) {
            match f {
                b'-' => s.minus = true,
                b'+' => s.plus = true,
                b' ' => s.space = true,
                b'#' => s.alt = true,
                b'0' => s.zero = true,
                _ => break,
            }
            i += 1;
        }
        if fmt.get(i) == Some(&b'*') {
            i += 1;
            // A negative `*` width means `-` flag plus the
            // absolute value (7.19.6.1p5).
            let w = args.next(mem)? as i32;
            s.width = Some(w.unsigned_abs() as usize);
            s.minus |= w < 0;
        } else if fmt.get(i).is_some_and(u8::is_ascii_digit) {
            s.width = Some(printf_field(fmt, &mut i));
        }
        if fmt.get(i) == Some(&b'.') {
            i += 1;
            if fmt.get(i) == Some(&b'*') {
                i += 1;
                // A negative `*` precision reads as omitted (p5).
                let p = args.next(mem)? as i32;
                s.precision = (p >= 0).then_some(p as usize);
            } else {
                s.precision = Some(printf_field(fmt, &mut i));
            }
        }
        if s.width.max(s.precision).is_some_and(|n| n > PRINTF_LIMIT) {
            return Ok(None);
        }
        match fmt.get(i) {
            Some(b'h') => {
                i += 1;
                s.len = ArgLen::Short;
                if fmt.get(i) == Some(&b'h') {
                    i += 1;
                    s.len = ArgLen::Char;
                }
            }
            Some(b'l') => {
                i += 1;
                // `l` names the target's `long`, 32 bits under LLP64.
                s.len = if mem.target.long_width_bytes() == 4 {
                    ArgLen::Int
                } else {
                    ArgLen::Long
                };
                if fmt.get(i) == Some(&b'l') {
                    i += 1;
                    s.len = ArgLen::Long;
                }
            }
            Some(b'z' | b't') => {
                i += 1;
                s.len = if mem.ptr_width() == 4 {
                    ArgLen::Int
                } else {
                    ArgLen::Long
                };
            }
            Some(b'j' | b'L') => {
                s.long_double = fmt[i] == b'L';
                i += 1;
                s.len = ArgLen::Long;
            }
            _ => {}
        }
        let Some(&conv) = fmt.get(i) else {
            // Incomplete trailing spec: emit verbatim.
            out.push(b'%');
            out.extend_from_slice(&fmt[spec_start..]);
            break;
        };
        i += 1;
        s.conv = conv;
        match conv {
            b'%' => out.push(b'%'),
            b'd' | b'i' => {
                let raw = args.next(mem)?;
                let v = match s.len {
                    ArgLen::Char => raw as i8 as i64,
                    ArgLen::Short => raw as i16 as i64,
                    ArgLen::Int => raw as i32 as i64,
                    ArgLen::Long => raw,
                };
                let sign = if v < 0 {
                    "-"
                } else if s.plus {
                    "+"
                } else if s.space {
                    " "
                } else {
                    ""
                };
                let digits = format!("{}", v.unsigned_abs());
                push_int(&mut out, &s, sign, &digits, v == 0);
            }
            b'u' | b'o' | b'x' | b'X' => {
                let raw = args.next(mem)?;
                let v = match s.len {
                    ArgLen::Char => raw as u8 as u64,
                    ArgLen::Short => raw as u16 as u64,
                    ArgLen::Int => raw as u32 as u64,
                    ArgLen::Long => raw as u64,
                };
                let digits = match conv {
                    b'u' => format!("{v}"),
                    b'o' => format!("{v:o}"),
                    b'x' => format!("{v:x}"),
                    _ => format!("{v:X}"),
                };
                // `#`: force a leading 0 on octal; prefix 0x / 0X
                // on a nonzero hex value (7.19.6.1p6).
                let (prefix, digits) = match conv {
                    b'o' if s.alt && !digits.starts_with('0') => ("", format!("0{digits}")),
                    b'x' if s.alt && v != 0 => ("0x", digits),
                    b'X' if s.alt && v != 0 => ("0X", digits),
                    _ => ("", digits),
                };
                push_int(&mut out, &s, prefix, &digits, v == 0);
            }
            b'c' => {
                let v = args.next(mem)?;
                push_padded(&mut out, &s, &[v as u8]);
            }
            b's' => {
                let val = args.next(mem)?;
                if val < 0 {
                    return Err(C5Error::Runtime(format!(
                        "vm_ssa: printf %s: bad ptr 0x{val:x}",
                    )));
                }
                let mut bytes = read_cstring_bytes(mem, host_index(val))?;
                if let Some(p) = s.precision {
                    bytes.truncate(p);
                }
                push_padded(&mut out, &s, &bytes);
            }
            b'p' => {
                // The text is implementation-defined (7.19.6.1p8): glibc
                // writes a null pointer as `(nil)`, the UCRT every pointer
                // as 16 upper-case digits.
                let raw = args.next(mem)?;
                let v = if mem.ptr_width() == 4 {
                    u64::from(raw as u32)
                } else {
                    raw as u64
                };
                let text = match Libc::of(mem.target) {
                    Libc::Glibc if v == 0 => "(nil)".into(),
                    Libc::Ucrt => format!("{v:016X}"),
                    _ => format!("0x{v:x}"),
                };
                push_padded(&mut out, &s, text.as_bytes());
            }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A' => {
                let raw = args.next_float(mem, s.long_double)?;
                let (v, hex) = float_arg(mem, raw, s.long_double)?;
                let libc = Libc::of(mem.target);
                let sign = if v.is_nan() {
                    nan_sign(v.is_sign_negative(), &s, libc)
                } else if v.is_sign_negative() {
                    "-"
                } else if s.plus {
                    "+"
                } else if s.space {
                    " "
                } else {
                    ""
                };
                let (prefix, body) = match hex {
                    _ if v.is_nan() => (sign.into(), nan_body(v.to_f64(), conv, libc)),
                    Some(h) if matches!(conv, b'a' | b'A') => {
                        let radix = if conv == b'A' { "0X" } else { "0x" };
                        let style = Libc::of(mem.target);
                        let neg = v.is_sign_negative();
                        let body = format_hex(h, &s, style, mem.fp.round, neg);
                        (format!("{sign}{radix}"), body)
                    }
                    Some(h) => (sign.into(), format_float(h, v, &s, mem.fp.round)),
                    None => (
                        sign.into(),
                        if conv.is_ascii_uppercase() {
                            "INF".into()
                        } else {
                            "inf".into()
                        },
                    ),
                };
                // The `0` flag does not pad an infinity or NaN (7.19.6.1p6).
                s.zero &= v.is_finite();
                push_int(&mut out, &s, &prefix, &body, false);
            }
            b'n' => {
                // Store the byte count written so far (7.19.6.1p8).
                let addr = args.next(mem)?;
                if addr < 0 {
                    return Err(C5Error::Runtime(format!(
                        "vm_ssa: printf %n: bad ptr 0x{addr:x}",
                    )));
                }
                let kind = match s.len {
                    ArgLen::Char => StoreKind::I8,
                    ArgLen::Short => StoreKind::I16,
                    ArgLen::Int => StoreKind::I32,
                    ArgLen::Long => StoreKind::I64,
                };
                store_to_memory(mem, host_index(addr), out.len() as i64, kind)?;
            }
            _ => {
                out.push(b'%');
                out.extend_from_slice(&fmt[spec_start..i]);
            }
        }
    }
    Ok((out.len() <= PRINTF_LIMIT).then_some(out))
}

/// Pad `body` to the spec's field width (7.19.6.1p5): spaces on
/// the left by default, on the right under `-`.
fn push_padded(out: &mut Vec<u8>, s: &PrintfSpec, body: &[u8]) {
    let pad = s.width.unwrap_or(0).saturating_sub(body.len());
    if !s.minus {
        out.resize(out.len() + pad, b' ');
    }
    out.extend_from_slice(body);
    if s.minus {
        out.resize(out.len() + pad, b' ');
    }
}

/// Assemble a numeric conversion: precision zero-extends the
/// digit string (and suppresses a zero value at precision 0);
/// the `0` flag zero-pads between the sign / base prefix and the
/// digits unless `-` or an explicit precision overrides it
/// (7.19.6.1p6).
fn push_int(out: &mut Vec<u8>, s: &PrintfSpec, prefix: &str, digits: &str, is_zero: bool) {
    let mut digits = alloc::string::String::from(digits);
    let floating = matches!(
        s.conv,
        b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A'
    );
    if let Some(p) = s.precision
        && !floating
    {
        if is_zero && p == 0 {
            digits.clear();
        }
        while digits.len() < p {
            digits.insert(0, '0');
        }
    }
    let body_len = prefix.len() + digits.len();
    let pad = s.width.unwrap_or(0).saturating_sub(body_len);
    let zero_pad = s.zero && !s.minus && (floating || s.precision.is_none());
    if zero_pad {
        out.extend_from_slice(prefix.as_bytes());
        out.resize(out.len() + pad, b'0');
        out.extend_from_slice(digits.as_bytes());
        return;
    }
    if !s.minus {
        out.resize(out.len() + pad, b' ');
    }
    out.extend_from_slice(prefix.as_bytes());
    out.extend_from_slice(digits.as_bytes());
    if s.minus {
        out.resize(out.len() + pad, b' ');
    }
}

/// The sign a NaN takes (7.19.6.1p8 "[-]nan") from the target's C library:
/// glibc and the UCRT write the sign bit and honor `+` and space; Apple's
/// writes none of the three.
fn nan_sign(negative: bool, s: &PrintfSpec, libc: Libc) -> &'static str {
    match libc {
        Libc::Apple => "",
        _ if negative => "-",
        _ if s.plus => "+",
        _ if s.space => " ",
        _ => "",
    }
}

/// A NaN's text after its sign: `nan`, and in the UCRT's form `nan(ind)` for
/// the x86 default NaN (sign bit, quiet bit, no payload) and `nan(snan)` for
/// a signaling one; upper-case under an upper-case conversion.
fn nan_body(v: f64, conv: u8, libc: Libc) -> alloc::string::String {
    let bits = v.to_bits();
    let text = match libc {
        Libc::Ucrt if bits == 0xFFF8_0000_0000_0000 => "nan(ind)",
        Libc::Ucrt if bits & (1 << 51) == 0 => "nan(snan)",
        _ => "nan",
    };
    if conv.is_ascii_uppercase() {
        text.to_ascii_uppercase()
    } else {
        text.into()
    }
}

/// Format the magnitude for the f / e / g conversion families
/// (7.19.6.1p8); the caller prepends the sign and applies the
/// field width. Uppercase conversions upper-case the result.
fn format_float(h: HexForm, v: F128, s: &PrintfSpec, round: Round) -> alloc::string::String {
    let upper = s.conv.is_ascii_uppercase();
    let value = if h.width == 13 && round == Round::Nearest {
        Magnitude::Binary64(v.abs().to_f64())
    } else {
        let (digits, point) = h.decimal();
        Magnitude::Exact { digits, point }
    };
    let dec = Decimal {
        value,
        neg: v.is_sign_negative(),
        round,
    };
    let p = s.precision.unwrap_or(6);
    let body = match s.conv {
        b'f' | b'F' => {
            let mut b = dec.fixed(p);
            if s.alt && p == 0 {
                b.push('.');
            }
            b
        }
        b'e' | b'E' => format_exp(&dec, p, s.alt),
        _ => {
            // g/G: precision P counts significant digits (0 reads
            // as 1). Style e when the exponent X < -4 or X >= P,
            // else style f with precision P-1-X; trailing zeros
            // drop unless `#`. X is the exponent after rounding, so a
            // value rounding up a decade takes its style from the result.
            let pp = p.max(1);
            let exp = dec.scientific(pp - 1).1;
            let mut b = if exp < -4 || exp >= pp as i32 {
                format_exp(&dec, pp - 1, s.alt)
            } else {
                dec.fixed((pp as i32 - 1 - exp).max(0) as usize)
            };
            if !s.alt && b.contains('.') {
                let frac_end = b.find(['e', 'E']).unwrap_or(b.len());
                let trimmed = b[..frac_end].trim_end_matches('0').trim_end_matches('.');
                b = format!("{}{}", trimmed, &b[frac_end..]);
            }
            b
        }
    };
    if upper { body.to_uppercase() } else { body }
}

enum Magnitude {
    // Rust's nearest-even formatting handles ordinary binary64 arguments.
    Binary64(f64),
    Exact { digits: Vec<u8>, point: usize },
}

struct Decimal {
    value: Magnitude,
    neg: bool,
    round: Round,
}

impl Decimal {
    /// `digits` cut to `keep` and stepped away from zero when the
    /// direction asks; true when the step carried into a new digit.
    fn cut(&self, digits: &mut Vec<u8>, keep: usize) -> bool {
        let dropped = digits
            .get(keep..)
            .is_some_and(|t| t.iter().any(|&d| d != 0));
        let away = match self.round {
            Round::Up => !self.neg && dropped,
            Round::Down => self.neg && dropped,
            Round::Zero => false,
            Round::Nearest => match digits.get(keep) {
                Some(5) => digits[keep - 1] & 1 != 0 || digits[keep + 1..].iter().any(|&d| d != 0),
                Some(&d) => d > 5,
                None => false,
            },
        };
        digits.resize(keep, 0);
        if away {
            for d in digits.iter_mut().rev() {
                if *d < 9 {
                    *d += 1;
                    return false;
                }
                *d = 0;
            }
            digits.insert(0, 1);
            return true;
        }
        false
    }

    /// `ddd.ddd` with `p` fraction digits (the f conversion).
    fn fixed(&self, p: usize) -> alloc::string::String {
        let (mut digits, mut point) = match &self.value {
            Magnitude::Binary64(v) => return format!("{v:.p$}"),
            Magnitude::Exact { digits, point } => (digits.clone(), *point),
        };
        point += usize::from(self.cut(&mut digits, point + p));
        let text: alloc::string::String = digits.iter().map(|&d| char::from(b'0' + d)).collect();
        if p == 0 {
            text
        } else {
            format!("{}.{}", &text[..point], &text[point..])
        }
    }

    /// `d.ddd` with `prec` fraction digits and the decimal exponent (the
    /// e conversion).
    fn scientific(&self, prec: usize) -> (alloc::string::String, i32) {
        let (digits, point) = match &self.value {
            Magnitude::Binary64(v) => {
                let raw = format!("{v:.prec$e}");
                let (mantissa, exp) = raw.split_once('e').unwrap_or((raw.as_str(), "0"));
                return (mantissa.into(), exp.parse().unwrap_or(0));
            }
            Magnitude::Exact { digits, point } => (digits, *point),
        };
        let lead = digits.iter().position(|&d| d != 0).unwrap_or(0);
        let mut sig = digits[lead..].to_vec();
        let mut exp = point as i32 - lead as i32 - 1;
        if self.cut(&mut sig, prec + 1) {
            exp += 1;
            sig.truncate(prec + 1);
        }
        let mut m = alloc::string::String::from(char::from(b'0' + sig[0]));
        if prec > 0 {
            m.push('.');
            m.extend(sig[1..].iter().map(|&d| char::from(b'0' + d)));
        }
        (m, exp)
    }
}

/// `d.dddde+/-dd` with `prec` fraction digits (7.19.6.1p8, the e
/// conversion), the exponent in the sign + minimum-two-digit C form.
fn format_exp(dec: &Decimal, prec: usize, alt: bool) -> alloc::string::String {
    let (mut mantissa, exp) = dec.scientific(prec);
    if alt && prec == 0 {
        mantissa.push('.');
    }
    format!(
        "{mantissa}e{}{:02}",
        if exp < 0 { '-' } else { '+' },
        exp.unsigned_abs(),
    )
}

/// A finite value as `%a` writes it: leading hex digit `sig >> 4 * width`,
/// `width` fraction digits below it, scaled by `2^exp`.
#[derive(Clone, Copy)]
struct HexForm {
    sig: u128,
    width: u32,
    exp: i32,
}

impl HexForm {
    // m * 2^-n = (m * 5^n) * 10^-n. A finite binary128 has at most
    // 16494 fractional digits, including leading zeros.
    fn decimal(self) -> (Vec<u8>, usize) {
        if self.sig == 0 {
            return (alloc::vec![0], 1);
        }
        let shift = self.sig.trailing_zeros();
        let exp = self.exp - (4 * self.width) as i32 + shift as i32;
        let mut int = BigInt::from_u128(self.sig >> shift).shl(exp.max(0) as u64);
        let places = (-exp).max(0) as usize;
        let mut n = places;
        let mut power = BigInt::from_u128(5);
        while n != 0 {
            if n & 1 != 0 {
                int = int.mul(&power);
            }
            n >>= 1;
            if n != 0 {
                power = power.mul(&power);
            }
        }
        let text = format!("{int}");
        let mut digits = alloc::vec![0; (places+1).saturating_sub(text.len())];
        digits.extend(text.bytes().map(|d| d - b'0'));
        let point = digits.len() - places;
        (digits, point)
    }
}

/// A binary64 argument or, for wide `long double`, the target image at `raw`.
fn float_arg(
    mem: &Memory,
    raw: i64,
    long_double: bool,
) -> Result<(F128, Option<HexForm>), C5Error> {
    use crate::badc_codegen::target::LongDoubleKind;
    let kind = if long_double {
        mem.target.long_double()
    } else {
        LongDoubleKind::F64
    };
    let v = match kind {
        LongDoubleKind::F64 => F128::from_f64(f64::from_bits(raw as u64)),
        _ => super::strtox::long_double_arg(mem, raw)?,
    };
    if !v.is_finite() {
        return Ok((v, None));
    }
    let (sig, exp, width) = match kind {
        LongDoubleKind::F64 => {
            let (sig, exp) = ieee_digits(u128::from(raw as u64), 52, 11);
            (sig, exp, 13)
        }
        LongDoubleKind::X87 => {
            // The explicit integer bit leads the first digit (glibc).
            let bits = v.image(kind.format());
            let sig = u128::from(bits as u64);
            let exp = if sig == 0 {
                0
            } else {
                ((bits >> 64) as i32 & 0x7fff).max(1) - 16383 - 3
            };
            (sig, exp, 15)
        }
        LongDoubleKind::Binary128 => {
            let (sig, exp) = ieee_digits(v.to_bits(), 112, 15);
            (sig, exp, 28)
        }
    };
    Ok((v, Some(HexForm { sig, width, exp })))
}

/// Significand and exponent of an IEEE interchange encoding with `mant`
/// fraction and `ebits` exponent bits; a subnormal leads with 0 at the
/// minimum exponent.
fn ieee_digits(bits: u128, mant: u32, ebits: u32) -> (u128, i32) {
    let bias = (1 << (ebits - 1)) - 1;
    let e = ((bits >> mant) & ((1 << ebits) - 1)) as i32;
    let m = bits & ((1 << mant) - 1);
    match (e, m) {
        (0, 0) => (0, 0),
        (0, _) => (m, 1 - bias),
        _ => (1 << mant | m, e - bias),
    }
}

/// `h.hhhp[+-]d` for `%a` / `%A` (7.19.6.1p8) of a value of sign `neg`,
/// without the sign and `0x`.
fn format_hex(
    h: HexForm,
    s: &PrintfSpec,
    style: Libc,
    round: Round,
    neg: bool,
) -> alloc::string::String {
    let HexForm {
        mut sig,
        width,
        mut exp,
    } = h;
    if style == Libc::Apple && sig != 0 {
        while sig >> (4 * width) == 0 {
            sig <<= 1;
            exp -= 1;
        }
    }
    let frac = sig & ((1 << (4 * width)) - 1);
    let p = s.precision.unwrap_or(match style {
        Libc::Ucrt => width as usize,
        _ => (width - frac.trailing_zeros().min(4 * width) / 4) as usize,
    });
    let keep = width.min(p as u32);
    let shift = 4 * (width - keep);
    let mut kept = sig >> shift;
    if shift > 0 && style.rounds_up(round, neg, kept, sig & ((1 << shift) - 1), shift) {
        kept += 1;
    }
    // A carry out of a leading `f` starts a new leading digit.
    if kept >> (4 * keep) > 0xf {
        kept >>= 4;
        exp += 4;
    }
    let mut b = format!("{:x}", kept >> (4 * keep));
    if p > 0 || s.alt {
        b.push('.');
    }
    if keep > 0 {
        let digits = keep as usize;
        b += &format!("{:0digits$x}", kept & ((1 << (4 * keep)) - 1));
    }
    b.extend(core::iter::repeat_n('0', p - keep as usize));
    b += &format!("p{}{}", if exp < 0 { '-' } else { '+' }, exp.unsigned_abs());
    if s.conv == b'A' { b.to_uppercase() } else { b }
}
