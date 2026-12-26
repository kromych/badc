//! On-demand bundled C3 standard-library modules (`std::io`, `std::math`,
//! `std::core::mem`, `std::collections::list`, `std::sort`, `std::os`).

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::ModuleFile;
use super::parser::parse;
use super::sema::SourceUnit;

const STD_IO_SRC: &str = r#"
module std::io;
import std::io::file;

alias File = file::File;
faultdef EOF, IO_ERROR, FILE_NOT_FOUND;

extern fn int __c3_libc_printf(char* fmt, ...) @cname("printf");
extern fn int putchar(int c);
extern fn int puts(char* s);
extern fn int fflush(void* stream);
extern fn void* fopen(char* path, char* mode);
extern fn int fclose(void* f);
extern fn usz fread(void* ptr, usz size, usz nmemb, void* f);
extern fn usz fwrite(void* ptr, usz size, usz nmemb, void* f);

File __c3_stdout_file = { null };
fn File* stdout() => &__c3_stdout_file;

fn void print(String s) {
    for (usz i = 0; i < s.len; i++) {
        putchar((int)s.ptr[i]);
    }
}

fn void __c3_printn_str(String s) {
    print(s);
    putchar(10);
}

macro void printn(x = "") {
    $if $Typeof(x) == String:
        __c3_printn_str(x);
    $else
        printfn("%s", x);
    $endif
}

// The C3 library's printf formatting: conversions, flags and per-type
// dispatch follow std::io::Formatter; floats print their exact decimal
// expansion rounded half to even, as musl's printf does.
struct FmtState @private {
    bool left;
    bool plus;
    bool space;
    bool zeropad;
    bool hash;
    bool upper;
    bool has_prec;
    bool dry;
    int width;
    int prec;
    long count;
}

fn void FmtState.put(&self, char c) @private {
    self.count++;
    if (!self.dry) putchar((int)c);
}

fn void FmtState.pad(&self, char c, long width, long len) @private {
    for (long i = len; i < width; i++) self.put(c);
}

fn void FmtState.substr(&self, String s) @private {
    int prec = self.prec;
    foreach (c : s) {
        if ((c & 0xC0) != 0x80 && self.has_prec && !prec--) break;
        self.put(c);
    }
}

fn void FmtState.reset(&self) @private {
    self.left = false;
    self.plus = false;
    self.space = false;
    self.zeropad = false;
    self.hash = false;
    self.upper = false;
    self.has_prec = false;
    self.width = 0;
}

fn void fmt_set_signed(int128 v, uint128* out, bool* neg) @private {
    *neg = v < 0;
    *out = *neg ? ~(uint128)v + 1 : (uint128)v;
}

fn bool fmt_int_of(any arg, uint128* out, bool* neg) @private {
    *neg = false;
    TypeKind kind = arg.type.kind;
    if (kind == FUNC || kind == POINTER) {
        *out = (uint128)(uptr)*(void**)arg.ptr;
        return true;
    }
    if (kind == TYPEDEF || kind == CONSTDEF) return fmt_int_of($$any_make(arg.ptr, arg.type.inner), out, neg);
    switch (arg.type) {
        case bool: *out = *(bool*)arg.ptr ? 1 : 0;
        case ichar: fmt_set_signed(*(ichar*)arg.ptr, out, neg);
        case short: fmt_set_signed(*(short*)arg.ptr, out, neg);
        case int: fmt_set_signed(*(int*)arg.ptr, out, neg);
        case long: fmt_set_signed(*(long*)arg.ptr, out, neg);
        case int128: fmt_set_signed(*(int128*)arg.ptr, out, neg);
        case char: *out = *(char*)arg.ptr;
        case ushort: *out = *(ushort*)arg.ptr;
        case uint: *out = *(uint*)arg.ptr;
        case ulong: *out = *(ulong*)arg.ptr;
        case uint128: *out = *(uint128*)arg.ptr;
        case float:
            float f = *(float*)arg.ptr;
            *neg = f < 0;
            *out = (uint128)(*neg ? -f : f);
        case double:
            double d = *(double*)arg.ptr;
            *neg = d < 0;
            *out = (uint128)(*neg ? -d : d);
        default: return false;
    }
    return true;
}

fn bool fmt_float_of(any arg, double* out) @private {
    TypeKind kind = arg.type.kind;
    if (kind == TYPEDEF || kind == CONSTDEF) return fmt_float_of($$any_make(arg.ptr, arg.type.inner), out);
    switch (arg.type) {
        case bool: *out = *(bool*)arg.ptr ? 1.0 : 0.0;
        case ichar: *out = *(ichar*)arg.ptr;
        case short: *out = *(short*)arg.ptr;
        case int: *out = *(int*)arg.ptr;
        case long: *out = *(long*)arg.ptr;
        case int128: *out = *(int128*)arg.ptr;
        case char: *out = *(char*)arg.ptr;
        case ushort: *out = *(ushort*)arg.ptr;
        case uint: *out = *(uint*)arg.ptr;
        case ulong: *out = *(ulong*)arg.ptr;
        case uint128: *out = *(uint128*)arg.ptr;
        case float: *out = *(float*)arg.ptr;
        case double: *out = *(double*)arg.ptr;
        case bfloat: *out = *(bfloat*)arg.ptr;
        case float16: *out = *(float16*)arg.ptr;
        default: return false;
    }
    return true;
}

// Digits are built in reverse; a field wider than the buffer ends the call.
fn bool FmtState.ntoa(&self, uint128 value, bool negative, uint base) @private {
    char[256] buf;
    int len = 0;
    if (!value) self.hash = false;
    if (!self.has_prec || value) {
        char past_10 = (self.upper ? 'A' : 'a') - 10;
        do {
            char digit = (char)(value % base);
            buf[len++] = digit + (digit < 10 ? '0' : past_10);
            value /= base;
        } while (value);
    }
    if (!self.left) {
        if (self.width && self.zeropad && (negative || self.plus || self.space)) self.width--;
        while (len < self.prec) {
            if (len >= buf.len) return false;
            buf[len++] = '0';
        }
        while (self.zeropad && len < self.width) {
            if (len >= buf.len) return false;
            buf[len++] = '0';
        }
    }
    if (self.hash && base != 10) {
        if (!self.has_prec && len && len == self.prec && len == self.width) {
            len--;
            if (len) len--;
        }
        if (len >= buf.len - 1) return false;
        char tag = base == 16 ? 'x' : base == 8 ? 'o' : 'b';
        buf[len++] = self.upper ? tag - 32 : tag;
        buf[len++] = '0';
    }
    if (negative || self.plus || self.space) {
        if (len >= buf.len) return false;
        buf[len++] = negative ? '-' : self.plus ? '+' : ' ';
    }
    if (!len) return true;
    if (!self.zeropad && !self.left) self.pad(' ', self.width, len);
    for (int i = len; i > 0; i--) self.put(buf[i - 1]);
    if (self.left) self.pad(' ', self.width, len);
    return true;
}

// The exact decimal expansion of y > 0 as digits without trailing zeros;
// *exp10 is the power of ten of the first digit.
fn int fmt_float_digits(double y, char* digs, int* exp10) @private {
    ulong bits = *(ulong*)&y;
    int be = (int)((bits >> 52) & 0x7FF);
    ulong m = bits & 0xFFFFFFFFFFFFF;
    int e2 = -1074;
    if (be) {
        m |= 1UL << 52;
        e2 = be - 1075;
    }
    uint[96] big;
    int n = 0;
    for (; m; m /= 1000000000) big[n++] = (uint)(m % 1000000000);
    int k = e2 < 0 ? -e2 : 0;
    for (int r = e2 < 0 ? -e2 : e2; r > 0;) {
        int step = e2 < 0 ? (r < 13 ? r : 13) : (r < 29 ? r : 29);
        ulong f = 1;
        for (int i = 0; i < step; i++) f *= e2 < 0 ? 5 : 2;
        ulong carry = 0;
        for (int i = 0; i < n; i++) {
            ulong x = big[i] * f + carry;
            big[i] = (uint)(x % 1000000000);
            carry = x / 1000000000;
        }
        for (; carry; carry /= 1000000000) big[n++] = (uint)(carry % 1000000000);
        r -= step;
    }
    int len = 0;
    for (int i = n - 1; i >= 0; i--) {
        char[9] tmp;
        uint v = big[i];
        for (int j = 8; j >= 0; j--, v /= 10) tmp[j] = (char)('0' + v % 10);
        int j = 0;
        if (i == n - 1) {
            while (j < 8 && tmp[j] == '0') j++;
        }
        for (; j < 9; j++) digs[len++] = tmp[j];
    }
    *exp10 = len - 1 - k;
    while (len > 0 && digs[len - 1] == '0') len--;
    return len;
}

// Keeps the first `keep` digits, rounding half to even; returns 1 when a
// carry adds a leading digit.
fn int fmt_round_digits(char* d, int* n, int keep) @private {
    if (keep >= *n) return 0;
    if (keep < 0) {
        *n = 0;
        return 0;
    }
    char next = d[keep];
    bool up = next > '5' || (next == '5' && (keep + 1 < *n || (keep > 0 && (d[keep - 1] - '0') % 2 == 1)));
    *n = keep;
    if (!up) return 0;
    int i = keep - 1;
    while (i >= 0 && d[i] == '9') d[i--] = '0';
    if (i >= 0) {
        d[i]++;
        return 0;
    }
    d[0] = '1';
    if (keep == 0) *n = 1;
    return 1;
}

fn char fmt_digit_at(char* d, int n, int i) @private => i >= 0 && i < n ? d[i] : '0';


fn double fmt_frexp(double y, int* e) @private {
    ulong bits = *(ulong*)&y;
    int be = (int)((bits >> 52) & 0x7FF);
    if (!be) {
        if (y == 0) {
            *e = 0;
            return y;
        }
        y *= 0x1p64;
        bits = *(ulong*)&y;
        be = (int)((bits >> 52) & 0x7FF) - 64;
    }
    *e = be - 1022;
    bits = (bits & ~(0x7FFUL << 52)) | (1022UL << 52);
    return *(double*)&bits;
}

fn void FmtState.float_hex(&self, double y, bool is_neg) @private {
    long p = self.has_prec ? self.prec : -1;
    long pl = is_neg || self.plus ? 3 : 2;
    if (p > 0 && p < 12) {
        double round = 16.0;
        for (long re = 12 - p; re > 0; re--) round *= 16;
        if (is_neg) {
            y = -y;
            y -= round;
            y += round;
            y = -y;
        } else {
            y += round;
            y -= round;
        }
    }
    int e2;
    y = fmt_frexp(y, &e2) * 2;
    if (y != 0) e2--;
    String xdigits = self.upper ? "0123456789ABCDEF" : "0123456789abcdef";
    char[22] buf;
    int outlen = 0;
    do {
        int xd = (int)y;
        buf[outlen++] = xdigits[xd];
        y = 16 * (y - xd);
        if (outlen == 1 && (y != 0 || p > 0 || self.hash)) buf[outlen++] = '.';
        if (p >= 0 && outlen >= 2 + p) break;
    } while (y != 0);
    char[12] ebuf;
    int el = 0;
    for (int e = e2 < 0 ? -e2 : e2; e; e /= 10) ebuf[el++] = (char)('0' + e % 10);
    if (!el) ebuf[el++] = '0';
    long explen = (long)el + 2;
    long l = p && (long)outlen - 2 < p ? explen + p + 2 : outlen + explen;
    if (!self.left && !self.zeropad) self.pad(' ', self.width, pl + l);
    if (is_neg || self.plus) self.put(is_neg ? '-' : '+');
    self.put('0');
    self.put(self.upper ? 'X' : 'x');
    if (self.zeropad) self.pad('0', self.width, pl + l);
    for (int i = 0; i < outlen; i++) self.put(buf[i]);
    self.pad('0', l - outlen - explen, 0);
    self.put(self.upper ? 'P' : 'p');
    self.put(e2 < 0 ? '-' : '+');
    while (el) self.put(ebuf[--el]);
    if (self.left) self.pad(' ', self.width, pl + l);
}

fn void FmtState.float_out(&self, char conv, double y) @private {
    ulong bits = *(ulong*)&y;
    bool is_neg = (bits >> 63) != 0;
    if (is_neg) y = -y;
    long pl = is_neg || self.plus ? 1 : 0;
    if (((bits >> 52) & 0x7FF) == 0x7FF) {
        bool nan = (bits & 0xFFFFFFFFFFFFF) != 0;
        if (!self.left) self.pad(' ', self.width, 3 + pl);
        if (pl) self.put(is_neg ? '-' : '+');
        String s = nan ? (self.upper ? "NAN" : "nan") : (self.upper ? "INF" : "inf");
        foreach (c : s) self.put(c);
        if (self.left) self.pad(' ', self.width, 3 + pl);
        return;
    }
    if (conv == 'a') {
        self.float_hex(y, is_neg);
        return;
    }
    char[800] digs;
    int x = 0;
    int n = y == 0 ? 0 : fmt_float_digits(y, &digs, &x);
    long p = self.has_prec ? self.prec : 6;
    bool exp_form = conv == 'e';
    if (conv == 'g') {
        if (!p) p = 1;
        x += fmt_round_digits(&digs, &n, (int)p);
        while (n > 0 && digs[n - 1] == '0') n--;
        if (n == 0) x = 0;
        exp_form = !(p > x && x >= -4);
        p = exp_form ? p - 1 : p - 1 - x;
        if (!self.hash) {
            long sig = exp_form ? (long)n - 1 : (long)n - 1 - x;
            if (p > sig) p = sig < 0 ? 0 : sig;
        }
    }
    bool dot = p || self.hash;
    x += fmt_round_digits(&digs, &n, exp_form ? (int)p + 1 : x + 1 + (int)p);
    if (n == 0) x = 0;
    char[8] ebuf;
    int el = 0;
    long l = (dot ? 2 : 1) + p;
    if (exp_form) {
        for (int e = x < 0 ? -x : x; e || el < 2; e /= 10) ebuf[el++] = (char)('0' + e % 10);
        l += (long)el + 2;
    } else if (x > 0) {
        l += x;
    }
    if (!self.left && !self.zeropad) self.pad(' ', self.width, pl + l);
    if (pl) self.put(is_neg ? '-' : '+');
    if (self.zeropad) self.pad('0', self.width, pl + l);
    if (exp_form) {
        self.put(fmt_digit_at(&digs, n, 0));
        if (dot) self.put('.');
        for (long i = 1; i <= p; i++) self.put(fmt_digit_at(&digs, n, (int)i));
        self.put(self.upper ? 'E' : 'e');
        self.put(x < 0 ? '-' : '+');
        while (el) self.put(ebuf[--el]);
    } else {
        for (int i = 0; i <= (x > 0 ? x : 0); i++) self.put(x < 0 ? '0' : fmt_digit_at(&digs, n, i));
        if (dot) self.put('.');
        for (long i = 1; i <= p; i++) self.put(fmt_digit_at(&digs, n, x + (int)i));
    }
    if (self.left) self.pad(' ', self.width, pl + l);
}

fn void FmtState.out_char(&self, any arg) @private {
    if (!arg.type.kind.is_int()) {
        self.substr("<NOT CHAR>");
        return;
    }
    if (!self.left) self.pad(' ', self.width, 1);
    uint128 v;
    bool neg;
    uint c = 0xFFFD;
    if (fmt_int_of(arg, &v, &neg) && !neg && v <= uint::max) c = (uint)v;
    if (c <= 0x7F) {
        self.put((char)c);
    } else if (c <= 0x7FF) {
        self.put((char)(0xC0 | (c >> 6)));
        self.put((char)(0x80 | (c & 0x3F)));
    } else if (c <= 0xFFFF) {
        self.put((char)(0xE0 | (c >> 12)));
        self.put((char)(0x80 | ((c >> 6) & 0x3F)));
        self.put((char)(0x80 | (c & 0x3F)));
    } else {
        self.put((char)(0xF0 | (c >> 18)));
        self.put((char)(0x80 | ((c >> 12) & 0x3F)));
        self.put((char)(0x80 | ((c >> 6) & 0x3F)));
        self.put((char)(0x80 | (c & 0x3F)));
    }
    if (self.left) self.pad(' ', self.width, 1);
}

fn void FmtState.hex_buffer(&self, any arg) @private {
    typeid t = arg.type;
    bool bytes = t.kind == SLICE || t.kind == ARRAY;
    if (bytes) bytes = t.inner == char::typeid || t.inner == ichar::typeid;
    char[] out;
    if (bytes && t.kind == SLICE) {
        out = *(char[]*)arg.ptr;
    } else if (bytes) {
        out = ((char*)arg.ptr)[:t.size];
    } else if (t.kind == POINTER) {
        out = (*(char**)arg.ptr)[:t.inner.size];
    } else {
        self.substr("<INVALID>");
        return;
    }
    String xdigits = self.upper ? "0123456789ABCDEF" : "0123456789abcdef";
    long len = (long)out.len * 2;
    if (!self.left && self.width) self.pad(' ', self.width, len);
    foreach (c : out) {
        self.put(xdigits[c >> 4]);
        self.put(xdigits[c & 0xF]);
    }
    if (self.left) self.pad(' ', self.width, len);
}

fn void FmtState.restore(&self, FmtState saved) @private {
    saved.count = self.count;
    saved.dry = self.dry;
    *self = saved;
}

fn bool FmtState.out_number(&self, any arg) @private {
    FmtState saved = *self;
    self.reset();
    bool ok = true;
    uint128 v;
    bool neg;
    switch (arg.type.kind) {
        case SIGNED_INT:
        case UNSIGNED_INT:
            if (fmt_int_of(arg, &v, &neg)) {
                ok = self.ntoa(v, neg, 10);
            } else {
                self.substr("<INVALID>");
            }
        case FLOAT:
            double d;
            if (fmt_float_of(arg, &d)) {
                self.float_out('f', d);
            } else {
                self.substr("ERR");
            }
        default:
            self.substr("0x");
            fmt_int_of(arg, &v, &neg);
            ok = self.ntoa(v, false, 16);
    }
    self.restore(saved);
    return ok;
}

fn bool FmtState.out_unknown(&self, String category, any arg) @private {
    self.substr("<");
    self.substr(category);
    self.substr(" type:");
    if (!self.ntoa((uptr)arg.type, false, 16)) return false;
    self.substr(", addr:");
    if (!self.ntoa((uptr)arg.ptr, false, 16)) return false;
    self.substr(">");
    return true;
}

fn bool FmtState.out_collection(&self, any arg, String open, String close) @private {
    typeid inner = arg.type.inner;
    if (inner == void::typeid) inner = char::typeid;
    sz size = inner.size;
    char* data = arg.ptr;
    long alen = arg.type.len;
    if (arg.type.kind == SLICE) {
        char[]* s = arg.ptr;
        data = s.ptr;
        alen = s.len;
    }
    FmtState saved = *self;
    self.reset();
    bool ok = true;
    self.substr(open);
    for (long i = 0; ok && i < alen; i++) {
        if (i) self.substr(", ");
        ok = self.out_str($$any_make(data, inner));
        data += size;
    }
    if (ok) self.substr(close);
    self.restore(saved);
    return ok;
}

fn bool FmtState.out_str(&self, any arg) @private {
    typeid t = arg.type;
    if (t == String::typeid) {
        self.substr(*(String*)arg.ptr);
        return true;
    }
    if (t == ZString::typeid) {
        char* z = *(char**)arg.ptr;
        usz n = 0;
        if (z) {
            while (z[n]) n++;
        }
        self.substr(z ? (String)z[:n] : "(null)");
        return true;
    }
    if (t == DString::typeid) {
        self.substr((*(DString*)arg.ptr).str_view());
        return true;
    }
    switch (t.kind) {
        case VOID:
            self.substr("void");
        case FAULT:
            fault f = *(fault*)arg.ptr;
            self.substr(f ? f.description : "(empty-fault)");
        case INTERFACE:
        case ANY:
            any a = *(any*)arg.ptr;
            if (a) return self.out_str(a);
            self.substr(t.kind == ANY ? "(empty-any)" : "(empty-interface)");
        case SIGNED_INT:
        case UNSIGNED_INT:
        case FLOAT:
        case FUNC:
        case POINTER:
            return self.out_number(arg);
        case BOOL:
            self.substr(*(bool*)arg.ptr ? "true" : "false");
        case TYPEID:
            self.substr("typeid[");
            if (!self.ntoa((uptr)*(typeid*)arg.ptr, false, 16)) return false;
            self.substr("]");
        case ENUM:
            uint128 ord;
            bool neg;
            fmt_int_of($$any_make(arg.ptr, t.inner), &ord, &neg);
            assert(ord < (uint128)t.names.len, "Illegal enum value found");
            self.substr(t.names[(usz)ord]);
        case STRUCT:
            return self.out_unknown("struct", arg);
        case UNION:
            return self.out_unknown("union", arg);
        case BITSTRUCT:
            return self.out_unknown("bitstruct", arg);
        case CONSTDEF:
        case TYPEDEF:
            return self.out_str($$any_make(arg.ptr, t.inner));
        case ARRAY:
            return self.out_collection(arg, "[", "]");
        case VECTOR:
            return self.out_collection(arg, "[<", ">]");
        case SLICE:
            return self.out_collection(arg, "[", "]");
        default:
            self.substr("Invalid type");
    }
    return true;
}

fn bool FmtState.out_str_pad(&self, any arg) @private {
    if (self.width && !self.left) {
        bool dry = self.dry;
        long count = self.count;
        self.dry = true;
        bool ok = self.out_str(arg);
        long n = self.count - count;
        self.dry = dry;
        self.count = count;
        if (!ok) return false;
        self.pad(' ', self.width, n);
    }
    long start = self.count;
    if (!self.out_str(arg)) return false;
    if (self.left) self.pad(' ', self.width, self.count - start);
    return true;
}

// A width or precision: digits, or `*` taking an int argument.
fn bool fmt_field(String fmt, usz* i, any[] args, usz* ai, int* out) @private {
    *out = 0;
    char c = fmt[*i];
    if (c >= '0' && c <= '9') {
        int v = 0;
        for (; *i < fmt.len && fmt[*i] >= '0' && fmt[*i] <= '9'; (*i)++) {
            if (v >= 0) v = v * 10 + (fmt[*i] - '0');
        }
        *out = v < 0 ? int::max : v;
        return *i < fmt.len;
    }
    if (c != '*') return true;
    *i += 1;
    if (*i >= fmt.len || *ai >= args.len) return false;
    any val = args[(*ai)++];
    if (!val.type.kind.is_int()) return false;
    uint128 mag;
    bool neg;
    fmt_int_of(val, &mag, &neg);
    if (mag > (neg ? (uint128)int::max + 1 : (uint128)int::max)) return false;
    *out = neg ? (int)(0 - (long)mag) : (int)mag;
    return true;
}

fn void __c3_format_out(String fmt, any[] args) {
    FmtState f;
    usz ai = 0;
    usz len = fmt.len;
    for (usz i = 0; i < len; i++) {
        char c = fmt[i];
        if (c != '%') {
            f.put(c);
            continue;
        }
        if (++i >= len) {
            f.substr("%ERR");
            return;
        }
        c = fmt[i];
        if (c == '%') {
            f.put(c);
            continue;
        }
        f.reset();
        while (c == '0' || c == '-' || c == '+' || c == ' ' || c == '#') {
            switch (c) {
                case '0': f.zeropad = true;
                case '-': f.left = true;
                case '+': f.plus = true;
                case ' ': f.space = true;
                default: f.hash = true;
            }
            if (++i >= len) {
                f.substr("%ERR");
                return;
            }
            c = fmt[i];
        }
        int w;
        if (!fmt_field(fmt, &i, args, &ai, &w)) {
            f.substr("%ERR");
            return;
        }
        c = fmt[i];
        if (w < 0) {
            f.left = true;
            w = -w;
        }
        f.width = w;
        f.prec = 0;
        if (c == '.') {
            f.has_prec = true;
            int p;
            if (++i >= len || !fmt_field(fmt, &i, args, &ai, &p)) {
                f.substr("<BAD FORMAT>");
                return;
            }
            f.prec = p < 0 ? 0 : p;
            c = fmt[i];
        }
        if (ai >= args.len) {
            f.substr("<MISSING>");
            continue;
        }
        any cur = args[ai++];
        char conv = c;
        if (c == 'X' || c == 'O' || c == 'B' || c == 'A' || c == 'F' || c == 'E' || c == 'G' || c == 'H') {
            f.upper = true;
            conv = c + 32;
        }
        uint base = 16;
        switch (conv) {
            case 'd':
                base = 10;
                f.hash = false;
            case 'x':
                base = 16;
            case 'o':
                base = 8;
            case 'b':
                base = 2;
            case 'a':
            case 'f':
            case 'e':
            case 'g':
                double y;
                if (!fmt_float_of(cur, &y)) {
                    f.substr("<INVALID>");
                    return;
                }
                f.float_out(conv, y);
                continue;
            case 'c':
                f.out_char(cur);
                continue;
            case 'h':
                f.hex_buffer(cur);
                continue;
            case 's':
                if (!f.out_str_pad(cur)) return;
                continue;
            case 'p':
                f.zeropad = true;
                f.hash = true;
            default:
                f.substr("<BAD FORMAT>");
                continue;
        }
        if (base != 10) {
            f.plus = false;
            f.space = false;
        }
        if (f.has_prec) f.zeropad = false;
        uint128 v;
        bool neg;
        if (!fmt_int_of(cur, &v, &neg)) {
            f.substr("<INVALID>");
            return;
        }
        if (!f.ntoa(v, neg, base)) return;
    }
}

fn void printf(String fmt, args...) {
    __c3_format_out(fmt, args);
}

fn void printfn(String fmt, args...) {
    __c3_format_out(fmt, args);
    putchar(10);
}

fn void print_int(long v) {
    __c3_libc_printf("%lld", v);
}

fn void println_int(long v) {
    __c3_libc_printf("%lld\n", v);
}

fn void print_double(double v) {
    __c3_libc_printf("%.6f", v);
}

fn void println_double(double v) {
    __c3_libc_printf("%.6f\n", v);
}
"#;

const STD_CORE_STRING_SRC: &str = r#"
module std::core::string;

typedef String @constinit @weak = inline char[];
typedef ZString @constinit = inline char*;

extern fn int __c3_bi_strcmp(char* a, char* b) @cname("strcmp");

fn bool ZString.eq(self, ZString other) @operator(==) {
    char* a = (char*)self;
    char* b = (char*)other;
    if (a == b) return true;
    if (a == null || b == null) return false;
    return __c3_bi_strcmp(a, b) == 0;
}
"#;

const STD_CORE_BUILTIN_SRC: &str = r#"
module std::core::builtin;

faultdef NOT_FOUND @builtin, TYPE_MISMATCH @builtin, OVERFLOW @builtin, UNDERFLOW @builtin, INVALID_ARG @builtin, OUT_OF_BOUNDS @builtin, FORMAT_ERROR @builtin, IO_ERROR @builtin, MALFORMED_UTF8 @builtin;
faultdef NO_MORE_ELEMENT @builtin, CAPACITY_EXCEEDED @builtin, NOT_IMPLEMENTED @builtin, TIMEOUT @builtin;

alias Allocator = void*;
void* mem @builtin = null;
void* tmem @builtin = null;

extern fn void* __c3_bi_malloc(usz size) @cname("malloc");
extern fn void* __c3_bi_calloc(usz n, usz size) @cname("calloc");
extern fn void __c3_bi_free(void* p) @cname("free");
extern fn double __c3_bi_strtod(char* s, char** end) @cname("strtod");

macro fault @catch(#expr) @builtin {
    if (catch f = #expr) return f;
    return {};
}

macro bool @ok(#expr) @builtin {
    if (catch #expr) return false;
    return true;
}

macro void? @try(#v, #expr) @builtin @maydiscard {
    var res = #expr;
    if (catch err = res) return err~;
    #v = res;
}

macro bool? @try_catch(#v, #expr, fault expected_fault) @builtin {
    var res = #expr;
    if (catch err = res) {
        if (err == expected_fault) return true;
        return err~;
    }
    #v = res;
    return false;
}

macro void @swap(#a, #b) @builtin {
    var tmp = #a;
    #a = #b;
    #b = tmp;
}

// Check every candidate, including those after a match. Comparing in
// place lets a bare enum constant take its type from the needle.
macro bool @in($needle, ...) @builtin @const {
    var $found = false;
    $for var $i = 0; $i < $vaarg.len; $i++:
        $if $needle == $vaarg[$i]:
            $found = true;
        $endif
    $endfor
    return $found;
}

macro min(a, b) @builtin => a < b ? a : b;
macro max(a, b) @builtin => a > b ? a : b;
macro @min(#a, #b) @builtin { var a = #a; var b = #b; return a < b ? a : b; }
macro @max(#a, #b) @builtin { var a = #a; var b = #b; return a > b ? a : b; }
macro @volatile_load(#x) @builtin => $$volatile_load(&#x);
macro @volatile_store(#x, val) @builtin => $$volatile_store(&#x, val);
macro bool @likely(bool #value, $probability = 1.0) @builtin => #value;
macro bool @unlikely(bool #value, $probability = 1.0) @builtin => #value;
macro swizzle(v, ...) @builtin => $$swizzle(v, ...$vaarg);
macro swizzle2(v, v2, ...) @builtin => $$swizzle2(v, v2, ...$vaarg);
macro void* tmalloc(usz size, usz align = 0) @builtin => __c3_bi_malloc(size);
macro void* tcalloc(usz size, usz align = 0) @builtin => __c3_bi_calloc(1, size);
macro @pool(void* alloc = null; @body) @builtin { @body(); }

macro any.as(self, $Type) => *($Type*)self.ptr;
macro any.to(self, $Type) {
    if (self.type != $Type::typeid) return TYPE_MISMATCH~;
    return *($Type*)self.ptr;
}
macro any any.retype_to(self, typeid t) => $$any_make(self.ptr, t);

macro char char.popcount(self) => $$popcount(self);
macro ichar ichar.popcount(self) => $$popcount(self);
macro short short.popcount(self) => $$popcount(self);
macro ushort ushort.popcount(self) => $$popcount(self);
macro int int.popcount(self) => $$popcount(self);
macro uint uint.popcount(self) => $$popcount(self);
macro long long.popcount(self) => $$popcount(self);
macro ulong ulong.popcount(self) => $$popcount(self);
macro int128 int128.popcount(self) => $$popcount(self);
macro uint128 uint128.popcount(self) => $$popcount(self);

macro char char.ctz(self) => $$ctz(self);
macro ichar ichar.ctz(self) => $$ctz(self);
macro short short.ctz(self) => $$ctz(self);
macro ushort ushort.ctz(self) => $$ctz(self);
macro int int.ctz(self) => $$ctz(self);
macro uint uint.ctz(self) => $$ctz(self);
macro long long.ctz(self) => $$ctz(self);
macro ulong ulong.ctz(self) => $$ctz(self);

macro char char.clz(self) => $$clz(self);
macro ichar ichar.clz(self) => $$clz(self);
macro short short.clz(self) => $$clz(self);
macro ushort ushort.clz(self) => $$clz(self);
macro int int.clz(self) => $$clz(self);
macro uint uint.clz(self) => $$clz(self);
macro long long.clz(self) => $$clz(self);
macro ulong ulong.clz(self) => $$clz(self);

macro short short.bswap(self) => $$bswap(self);
macro ushort ushort.bswap(self) => $$bswap(self);
macro int int.bswap(self) => $$bswap(self);
macro uint uint.bswap(self) => $$bswap(self);
macro long long.bswap(self) => $$bswap(self);
macro ulong ulong.bswap(self) => $$bswap(self);

macro char char.bitreverse(self) => $$bitreverse(self);
macro ichar ichar.bitreverse(self) => $$bitreverse(self);
macro short short.bitreverse(self) => $$bitreverse(self);
macro ushort ushort.bitreverse(self) => $$bitreverse(self);
macro int int.bitreverse(self) => $$bitreverse(self);
macro uint uint.bitreverse(self) => $$bitreverse(self);
macro long long.bitreverse(self) => $$bitreverse(self);
macro ulong ulong.bitreverse(self) => $$bitreverse(self);

macro char? char.overflow_add(self, char y) { char o; if ($$overflow_add(self, y, &o)) return OVERFLOW~; return o; }
macro ichar? ichar.overflow_add(self, ichar y) { ichar o; if ($$overflow_add(self, y, &o)) return OVERFLOW~; return o; }
macro short? short.overflow_add(self, short y) { short o; if ($$overflow_add(self, y, &o)) return OVERFLOW~; return o; }
macro ushort? ushort.overflow_add(self, ushort y) { ushort o; if ($$overflow_add(self, y, &o)) return OVERFLOW~; return o; }
macro int? int.overflow_add(self, int y) { int o; if ($$overflow_add(self, y, &o)) return OVERFLOW~; return o; }
macro uint? uint.overflow_add(self, uint y) { uint o; if ($$overflow_add(self, y, &o)) return OVERFLOW~; return o; }
macro long? long.overflow_add(self, long y) { long o; if ($$overflow_add(self, y, &o)) return OVERFLOW~; return o; }
macro ulong? ulong.overflow_add(self, ulong y) { ulong o; if ($$overflow_add(self, y, &o)) return OVERFLOW~; return o; }

macro char? char.overflow_sub(self, char y) { char o; if ($$overflow_sub(self, y, &o)) return OVERFLOW~; return o; }
macro ichar? ichar.overflow_sub(self, ichar y) { ichar o; if ($$overflow_sub(self, y, &o)) return OVERFLOW~; return o; }
macro short? short.overflow_sub(self, short y) { short o; if ($$overflow_sub(self, y, &o)) return OVERFLOW~; return o; }
macro ushort? ushort.overflow_sub(self, ushort y) { ushort o; if ($$overflow_sub(self, y, &o)) return OVERFLOW~; return o; }
macro int? int.overflow_sub(self, int y) { int o; if ($$overflow_sub(self, y, &o)) return OVERFLOW~; return o; }
macro uint? uint.overflow_sub(self, uint y) { uint o; if ($$overflow_sub(self, y, &o)) return OVERFLOW~; return o; }
macro long? long.overflow_sub(self, long y) { long o; if ($$overflow_sub(self, y, &o)) return OVERFLOW~; return o; }
macro ulong? ulong.overflow_sub(self, ulong y) { ulong o; if ($$overflow_sub(self, y, &o)) return OVERFLOW~; return o; }

macro char? char.overflow_mul(self, char y) { char o; if ($$overflow_mul(self, y, &o)) return OVERFLOW~; return o; }
macro ichar? ichar.overflow_mul(self, ichar y) { ichar o; if ($$overflow_mul(self, y, &o)) return OVERFLOW~; return o; }
macro short? short.overflow_mul(self, short y) { short o; if ($$overflow_mul(self, y, &o)) return OVERFLOW~; return o; }
macro ushort? ushort.overflow_mul(self, ushort y) { ushort o; if ($$overflow_mul(self, y, &o)) return OVERFLOW~; return o; }
macro int? int.overflow_mul(self, int y) { int o; if ($$overflow_mul(self, y, &o)) return OVERFLOW~; return o; }
macro uint? uint.overflow_mul(self, uint y) { uint o; if ($$overflow_mul(self, y, &o)) return OVERFLOW~; return o; }
macro long? long.overflow_mul(self, long y) { long o; if ($$overflow_mul(self, y, &o)) return OVERFLOW~; return o; }
macro ulong? ulong.overflow_mul(self, ulong y) { ulong o; if ($$overflow_mul(self, y, &o)) return OVERFLOW~; return o; }

macro bool[<*>].mask_to_int(self) => $$mask_to_int(self);
macro bool bool[<*>].and(self) => $$reduce_and(self);
macro bool bool[<*>].or(self) => $$reduce_or(self);
macro bool[<*>] bool[<*>].comp_eq(bool[<*>] x, bool[<*>] y) => $$veccompeq(x, y);
macro bool[<*>] bool[<*>].comp_ne(bool[<*>] x, bool[<*>] y) => $$veccompne(x, y);
macro bool[<*>] bool[<*>].comp_lt(bool[<*>] x, bool[<*>] y) => $$veccomplt(x, y);
macro bool[<*>] bool[<*>].comp_le(bool[<*>] x, bool[<*>] y) => $$veccomple(x, y);
macro bool[<*>] bool[<*>].comp_gt(bool[<*>] x, bool[<*>] y) => $$veccompgt(x, y);
macro bool[<*>] bool[<*>].comp_ge(bool[<*>] x, bool[<*>] y) => $$veccompge(x, y);

macro bool[<*>] char[<*>].comp_eq(char[<*>] x, char[<*>] y) => $$veccompeq(x, y);
macro bool[<*>] char[<*>].comp_ne(char[<*>] x, char[<*>] y) => $$veccompne(x, y);
macro bool[<*>] char[<*>].comp_lt(char[<*>] x, char[<*>] y) => $$veccomplt(x, y);
macro bool[<*>] char[<*>].comp_le(char[<*>] x, char[<*>] y) => $$veccomple(x, y);
macro bool[<*>] char[<*>].comp_gt(char[<*>] x, char[<*>] y) => $$veccompgt(x, y);
macro bool[<*>] char[<*>].comp_ge(char[<*>] x, char[<*>] y) => $$veccompge(x, y);
macro char char[<*>].sum(self) => $$reduce_add(self);
macro char char[<*>].product(self) => $$reduce_mul(self);
macro char char[<*>].min(self) => $$reduce_min(self);
macro char char[<*>].max(self) => $$reduce_max(self);

macro bool[<*>] ichar[<*>].comp_eq(ichar[<*>] x, ichar[<*>] y) => $$veccompeq(x, y);
macro bool[<*>] ichar[<*>].comp_ne(ichar[<*>] x, ichar[<*>] y) => $$veccompne(x, y);
macro bool[<*>] ichar[<*>].comp_lt(ichar[<*>] x, ichar[<*>] y) => $$veccomplt(x, y);
macro bool[<*>] ichar[<*>].comp_le(ichar[<*>] x, ichar[<*>] y) => $$veccomple(x, y);
macro bool[<*>] ichar[<*>].comp_gt(ichar[<*>] x, ichar[<*>] y) => $$veccompgt(x, y);
macro bool[<*>] ichar[<*>].comp_ge(ichar[<*>] x, ichar[<*>] y) => $$veccompge(x, y);
macro ichar ichar[<*>].sum(self) => $$reduce_add(self);
macro ichar ichar[<*>].product(self) => $$reduce_mul(self);
macro ichar ichar[<*>].min(self) => $$reduce_min(self);
macro ichar ichar[<*>].max(self) => $$reduce_max(self);

macro bool[<*>] short[<*>].comp_eq(short[<*>] x, short[<*>] y) => $$veccompeq(x, y);
macro bool[<*>] short[<*>].comp_ne(short[<*>] x, short[<*>] y) => $$veccompne(x, y);
macro bool[<*>] short[<*>].comp_lt(short[<*>] x, short[<*>] y) => $$veccomplt(x, y);
macro bool[<*>] short[<*>].comp_le(short[<*>] x, short[<*>] y) => $$veccomple(x, y);
macro bool[<*>] short[<*>].comp_gt(short[<*>] x, short[<*>] y) => $$veccompgt(x, y);
macro bool[<*>] short[<*>].comp_ge(short[<*>] x, short[<*>] y) => $$veccompge(x, y);
macro short short[<*>].sum(self) => $$reduce_add(self);
macro short short[<*>].product(self) => $$reduce_mul(self);
macro short short[<*>].min(self) => $$reduce_min(self);
macro short short[<*>].max(self) => $$reduce_max(self);

macro bool[<*>] ushort[<*>].comp_eq(ushort[<*>] x, ushort[<*>] y) => $$veccompeq(x, y);
macro bool[<*>] ushort[<*>].comp_ne(ushort[<*>] x, ushort[<*>] y) => $$veccompne(x, y);
macro bool[<*>] ushort[<*>].comp_lt(ushort[<*>] x, ushort[<*>] y) => $$veccomplt(x, y);
macro bool[<*>] ushort[<*>].comp_le(ushort[<*>] x, ushort[<*>] y) => $$veccomple(x, y);
macro bool[<*>] ushort[<*>].comp_gt(ushort[<*>] x, ushort[<*>] y) => $$veccompgt(x, y);
macro bool[<*>] ushort[<*>].comp_ge(ushort[<*>] x, ushort[<*>] y) => $$veccompge(x, y);
macro ushort ushort[<*>].sum(self) => $$reduce_add(self);
macro ushort ushort[<*>].product(self) => $$reduce_mul(self);
macro ushort ushort[<*>].min(self) => $$reduce_min(self);
macro ushort ushort[<*>].max(self) => $$reduce_max(self);

macro bool[<*>] int[<*>].comp_eq(int[<*>] x, int[<*>] y) => $$veccompeq(x, y);
macro bool[<*>] int[<*>].comp_ne(int[<*>] x, int[<*>] y) => $$veccompne(x, y);
macro bool[<*>] int[<*>].comp_lt(int[<*>] x, int[<*>] y) => $$veccomplt(x, y);
macro bool[<*>] int[<*>].comp_le(int[<*>] x, int[<*>] y) => $$veccomple(x, y);
macro bool[<*>] int[<*>].comp_gt(int[<*>] x, int[<*>] y) => $$veccompgt(x, y);
macro bool[<*>] int[<*>].comp_ge(int[<*>] x, int[<*>] y) => $$veccompge(x, y);
macro int int[<*>].sum(self) => $$reduce_add(self);
macro int int[<*>].product(self) => $$reduce_mul(self);
macro int int[<*>].min(self) => $$reduce_min(self);
macro int int[<*>].max(self) => $$reduce_max(self);
macro int int[<*>].and(self) => $$reduce_and(self);
macro int int[<*>].or(self) => $$reduce_or(self);
macro int int[<*>].xor(self) => $$reduce_xor(self);

macro bool[<*>] uint[<*>].comp_eq(uint[<*>] x, uint[<*>] y) => $$veccompeq(x, y);
macro bool[<*>] uint[<*>].comp_ne(uint[<*>] x, uint[<*>] y) => $$veccompne(x, y);
macro bool[<*>] uint[<*>].comp_lt(uint[<*>] x, uint[<*>] y) => $$veccomplt(x, y);
macro bool[<*>] uint[<*>].comp_le(uint[<*>] x, uint[<*>] y) => $$veccomple(x, y);
macro bool[<*>] uint[<*>].comp_gt(uint[<*>] x, uint[<*>] y) => $$veccompgt(x, y);
macro bool[<*>] uint[<*>].comp_ge(uint[<*>] x, uint[<*>] y) => $$veccompge(x, y);
macro uint uint[<*>].sum(self) => $$reduce_add(self);
macro uint uint[<*>].product(self) => $$reduce_mul(self);
macro uint uint[<*>].min(self) => $$reduce_min(self);
macro uint uint[<*>].max(self) => $$reduce_max(self);

macro bool[<*>] long[<*>].comp_eq(long[<*>] x, long[<*>] y) => $$veccompeq(x, y);
macro bool[<*>] long[<*>].comp_ne(long[<*>] x, long[<*>] y) => $$veccompne(x, y);
macro bool[<*>] long[<*>].comp_lt(long[<*>] x, long[<*>] y) => $$veccomplt(x, y);
macro bool[<*>] long[<*>].comp_le(long[<*>] x, long[<*>] y) => $$veccomple(x, y);
macro bool[<*>] long[<*>].comp_gt(long[<*>] x, long[<*>] y) => $$veccompgt(x, y);
macro bool[<*>] long[<*>].comp_ge(long[<*>] x, long[<*>] y) => $$veccompge(x, y);
macro long long[<*>].sum(self) => $$reduce_add(self);
macro long long[<*>].product(self) => $$reduce_mul(self);
macro long long[<*>].min(self) => $$reduce_min(self);
macro long long[<*>].max(self) => $$reduce_max(self);

macro bool[<*>] ulong[<*>].comp_eq(ulong[<*>] x, ulong[<*>] y) => $$veccompeq(x, y);
macro bool[<*>] ulong[<*>].comp_ne(ulong[<*>] x, ulong[<*>] y) => $$veccompne(x, y);
macro bool[<*>] ulong[<*>].comp_lt(ulong[<*>] x, ulong[<*>] y) => $$veccomplt(x, y);
macro bool[<*>] ulong[<*>].comp_le(ulong[<*>] x, ulong[<*>] y) => $$veccomple(x, y);
macro bool[<*>] ulong[<*>].comp_gt(ulong[<*>] x, ulong[<*>] y) => $$veccompgt(x, y);
macro bool[<*>] ulong[<*>].comp_ge(ulong[<*>] x, ulong[<*>] y) => $$veccompge(x, y);
macro ulong ulong[<*>].sum(self) => $$reduce_add(self);
macro ulong ulong[<*>].product(self) => $$reduce_mul(self);
macro ulong ulong[<*>].min(self) => $$reduce_min(self);
macro ulong ulong[<*>].max(self) => $$reduce_max(self);

macro bool[<*>] float[<*>].comp_eq(float[<*>] x, float[<*>] y) => $$veccompeq(x, y);
macro bool[<*>] float[<*>].comp_ne(float[<*>] x, float[<*>] y) => $$veccompne(x, y);
macro bool[<*>] float[<*>].comp_lt(float[<*>] x, float[<*>] y) => $$veccomplt(x, y);
macro bool[<*>] float[<*>].comp_le(float[<*>] x, float[<*>] y) => $$veccomple(x, y);
macro bool[<*>] float[<*>].comp_gt(float[<*>] x, float[<*>] y) => $$veccompgt(x, y);
macro bool[<*>] float[<*>].comp_ge(float[<*>] x, float[<*>] y) => $$veccompge(x, y);
macro float float[<*>].sum(self) => $$reduce_add(self);
macro float float[<*>].product(self) => $$reduce_mul(self);
macro float float[<*>].min(self) => $$reduce_min(self);
macro float float[<*>].max(self) => $$reduce_max(self);
macro float float[<*>].dot(float[<*>] a, float[<*>] b) => $$reduce_add(a * b);
macro float float[<*>].length_sq(self) => $$reduce_add(self * self);
macro float float[<*>].length(self) => $$sqrt($$reduce_add(self * self));
macro float[<*>] float[<*>].copysign(float[<*>] mag, float[<*>] sgn) => $$copysign(mag, sgn);

macro bool[<*>] double[<*>].comp_eq(double[<*>] x, double[<*>] y) => $$veccompeq(x, y);
macro bool[<*>] double[<*>].comp_ne(double[<*>] x, double[<*>] y) => $$veccompne(x, y);
macro bool[<*>] double[<*>].comp_lt(double[<*>] x, double[<*>] y) => $$veccomplt(x, y);
macro bool[<*>] double[<*>].comp_le(double[<*>] x, double[<*>] y) => $$veccomple(x, y);
macro bool[<*>] double[<*>].comp_gt(double[<*>] x, double[<*>] y) => $$veccompgt(x, y);
macro bool[<*>] double[<*>].comp_ge(double[<*>] x, double[<*>] y) => $$veccompge(x, y);
macro double double[<*>].sum(self) => $$reduce_add(self);
macro double double[<*>].product(self) => $$reduce_mul(self);
macro double double[<*>].min(self) => $$reduce_min(self);
macro double double[<*>].max(self) => $$reduce_max(self);
macro double double[<*>].dot(double[<*>] a, double[<*>] b) => $$reduce_add(a * b);
macro double double[<*>].length_sq(self) => $$reduce_add(self * self);
macro double double[<*>].length(self) => $$sqrt($$reduce_add(self * self));
macro double[<*>] double[<*>].copysign(double[<*>] mag, double[<*>] sgn) => $$copysign(mag, sgn);

fn long? String.to_long(self) {
    if (self.len == 0) return FORMAT_ERROR~;
    usz i = 0;
    while (i < self.len && (self.ptr[i] == ' ' || self.ptr[i] == '\t' || self.ptr[i] == '\n' || self.ptr[i] == '\r')) { i++; }
    if (i >= self.len) return FORMAT_ERROR~;
    bool neg = false;
    if (self.ptr[i] == '-') { neg = true; i++; }
    else if (self.ptr[i] == '+') { i++; }
    if (i >= self.len || self.ptr[i] < '0' || self.ptr[i] > '9') return FORMAT_ERROR~;
    long acc = 0;
    while (i < self.len && self.ptr[i] >= '0' && self.ptr[i] <= '9') {
        acc = acc * 10 + (long)(self.ptr[i] - '0');
        i++;
    }
    return neg ? -acc : acc;
}

fn int? String.to_int(self) => (int)self.to_long()!;

fn double? String.to_double(self) {
    if (self.len == 0) return FORMAT_ERROR~;
    char* buf = (char*)__c3_bi_malloc(self.len + 1);
    for (usz i = 0; i < self.len; i++) { buf[i] = self.ptr[i]; }
    buf[self.len] = 0;
    char* end = null;
    double v = __c3_bi_strtod(buf, &end);
    bool ok = end != buf;
    __c3_bi_free(buf);
    if (!ok) return FORMAT_ERROR~;
    return v;
}

fn bool String.starts_with(self, String prefix) {
    if (prefix.len > self.len) return false;
    for (usz i = 0; i < prefix.len; i++) {
        if (self.ptr[i] != prefix.ptr[i]) return false;
    }
    return true;
}

fn bool String.ends_with(self, String suffix) {
    if (suffix.len > self.len) return false;
    usz off = self.len - suffix.len;
    for (usz i = 0; i < suffix.len; i++) {
        if (self.ptr[off + i] != suffix.ptr[i]) return false;
    }
    return true;
}
"#;

const STD_CORE_TEST_SRC: &str = r#"
module std::core::test;

macro eq(#left, #right) @safemacro { assert(#left == #right); }
macro ne(#left, #right) @safemacro { assert(#left != #right); }
macro gt(#left, #right) @safemacro { assert(#left > #right); }
macro ge(#left, #right) @safemacro { assert(#left >= #right); }
macro lt(#left, #right) @safemacro { assert(#left < #right); }
macro le(#left, #right) @safemacro { assert(#left <= #right); }
macro @check(#cond, String fmt = "", args...) { assert(#cond); }
macro check(bool cond, String fmt = "", args...) { assert(cond); }

macro @error(#expr, fault expected = {}) {
    if (catch err = #expr) {
        if ((bool)expected) assert(err == expected);
        return;
    }
    assert(false);
}

fn double __c3_test_eps(int places) {
    double e = 1.0;
    for (int i = 0; i < places; i++) { e *= 0.1; }
    return e;
}

macro void eq_approx(double left, double right, int places = 7, double delta = 0.0, bool equal_nan = true) {
    if (left == right) return;
    if (equal_nan && left != left && right != right) return;
    double eps = delta != 0.0 ? delta : __c3_test_eps(places);
    double diff = left - right;
    if (diff < 0.0) diff = -diff;
    assert(diff <= eps);
}
"#;

const STD_CORE_MEM_SRC: &str = r#"
module std::core::mem;

extern fn void* malloc(usz size);
extern fn void* __c3_libc_calloc(usz nmemb, usz size) @cname("calloc");
extern fn void* realloc(void* ptr, usz size);
extern fn void free(void* ptr);
extern fn void* memcpy(void* dst, void* src, usz n);
extern fn void* memmove(void* dst, void* src, usz n);
extern fn void* memset(void* dst, int c, usz n);
extern fn int memcmp(void* a, void* b, usz n);

fn void* calloc(usz size) => __c3_libc_calloc(1, size);
fn void* zero_alloc(usz size) => __c3_libc_calloc(1, size);
fn void copy(void* dst, void* src, usz len) { memcpy(dst, src, len); }
fn void move(void* dst, void* src, usz len) { memmove(dst, src, len); }
fn void set(void* dst, char val, usz len) { memset(dst, (int)val, len); }
fn void clear(void* dst, usz len) { memset(dst, 0, len); }
fn bool equals(void* a, void* b, usz len) => memcmp(a, b, len) == 0;

macro alloc($Type) => ($Type*)malloc($Type::size);
macro new($Type) => ($Type*)__c3_libc_calloc(1, $Type::size);
macro talloc($Type) => ($Type*)malloc($Type::size);
macro tnew($Type) => ($Type*)__c3_libc_calloc(1, $Type::size);
macro alloc_array($Type, usz n) => (($Type*)malloc($Type::size * n))[0:n];
macro new_array($Type, usz n) => (($Type*)__c3_libc_calloc(n, $Type::size))[0:n];
macro talloc_array($Type, usz n) => (($Type*)malloc($Type::size * n))[0:n];
macro tnew_array($Type, usz n) => (($Type*)__c3_libc_calloc(n, $Type::size))[0:n];
macro void* tmalloc(usz size, usz align = 0) => malloc(size);
macro void* tcalloc(usz size, usz align = 0) => __c3_libc_calloc(1, size);
macro @volatile_load(#x) => $$volatile_load(&#x);
macro @volatile_store(#x, val) => $$volatile_store(&#x, val);
"#;

const STD_MATH_SRC: &str = r#"
module std::math;

const double PI = 3.14159265358979323846;
const double TAU = 6.28318530717958647692;
const double E = 2.71828182845904523536;

extern fn double sin(double x);
extern fn double cos(double x);
extern fn double tan(double x);
extern fn double asin(double x);
extern fn double acos(double x);
extern fn double atan(double x);
extern fn double atan2(double y, double x);
extern fn double sinh(double x);
extern fn double cosh(double x);
extern fn double tanh(double x);
extern fn double exp(double x);
extern fn double log(double x);
extern fn double log2(double x);
extern fn double log10(double x);
extern fn double pow(double x, double y);
extern fn double fmod(double x, double y);

macro sqrt(x) => $$sqrt(x);
macro abs(x) => $$abs(x);
macro floor(x) => $$floor(x);
macro ceil(x) => $$ceil(x);
macro trunc(x) => $$trunc(x);
macro round(x) => $$round(x);
macro fma(a, b, c) => $$fma(a, b, c);
macro copysign(mag, sgn) => $$copysign(mag, sgn);
macro select(#mask, a, b) @safemacro => $$select(#mask, a, b);
macro int signbit(x) => $$copysign(1.0, (double)x) < 0.0 ? 1 : 0;
macro bool is_nan(x) => x != x;
macro bool is_finite(x) => (x - x) == 0;
macro bool is_approx(double a, double b, double eps) {
    if (a == b) return true;
    if (a != a || b != b) return false;
    double d = a - b;
    if (d < 0.0) d = -d;
    return d <= eps;
}
fn double exp10(double x) => pow(10.0, x);
macro min(a, b) => a < b ? a : b;
macro max(a, b) => a > b ? a : b;
macro clamp(x, lo, hi) => x < lo ? lo : (x > hi ? hi : x);
macro overflow_add(a, b, out) => $$overflow_add(a, b, out);
macro overflow_sub(a, b, out) => $$overflow_sub(a, b, out);
macro overflow_mul(a, b, out) => $$overflow_mul(a, b, out);
"#;

const STD_LIBC_SRC: &str = r#"
module libc;
import std::core::env;

alias CInt = int;
alias CUInt = uint;
alias CLong @if(env::ARCH_32_BIT || env::WIN32) = int;
alias CLong @if(!env::ARCH_32_BIT && !env::WIN32) = long;
alias CULong @if(env::ARCH_32_BIT || env::WIN32) = uint;
alias CULong @if(!env::ARCH_32_BIT && !env::WIN32) = ulong;
alias CShort = short;
alias CUShort = ushort;
alias CChar = ichar;
alias CFile = void*;

extern fn int printf(char* fmt, ...);
extern fn int fprintf(void* stream, char* fmt, ...);
extern fn int sprintf(char* buf, char* fmt, ...);
extern fn int snprintf(char* buf, usz size, char* fmt, ...);
extern fn int puts(char* s);
extern fn int putchar(int c);
extern fn int getchar();
extern fn usz strlen(char* s) @if(env::LIBC);
extern fn int strcmp(char* a, char* b);
extern fn int strncmp(char* a, char* b, usz n);
extern fn char* strcpy(char* dst, char* src);
extern fn char* strncpy(char* dst, char* src, usz n);
extern fn char* strcat(char* dst, char* src);
extern fn char* strchr(char* s, int c);
extern fn char* strstr(char* haystack, char* needle);
extern fn void* memcpy(void* dst, void* src, usz n);
extern fn void* memmove(void* dst, void* src, usz n);
extern fn void* memset(void* dst, int c, usz n);
extern fn int memcmp(void* a, void* b, usz n);
extern fn void* malloc(usz size) @if(env::LIBC);
extern fn void* calloc(usz nmemb, usz size) @if(env::LIBC);
extern fn void* realloc(void* ptr, usz size) @if(env::LIBC);
extern fn void free(void* ptr) @if(env::LIBC);
extern fn int atoi(char* s);
extern fn CLong atol(char* s);
extern fn double atof(char* s);
extern fn CLong strtol(char* s, char** end, int base);
extern fn double strtod(char* s, char** end);
extern fn void exit(int code) @noreturn;
extern fn void abort() @noreturn;
extern fn void qsort(void* base, usz nmemb, usz size, void* compar);
extern fn int rand();
extern fn void srand(uint seed);
extern fn void* fopen(char* path, char* mode);
extern fn int fclose(void* f);
extern fn usz fread(void* ptr, usz size, usz nmemb, void* f);
extern fn usz fwrite(void* ptr, usz size, usz nmemb, void* f);
extern fn int fseek(void* f, CLong offset, int whence);
extern fn CLong ftell(void* f);
extern fn int fflush(void* f);
extern fn char* getenv(char* name);
extern fn int system(char* cmd);

module libc @feat(NO_LIBC);
fn usz strlen(char* s) @cname("strlen") @weak @nostrip {
    usz n = 0;
    while (s[n] != 0) n++;
    return n;
}
fn void __stack_chk_fail() @cname("__stack_chk_fail") @weak @nostrip @noreturn { $$trap(); }
fn void* malloc(usz size) @cname("malloc") @weak @nostrip { $$trap(); }
fn void* calloc(usz nmemb, usz size) @cname("calloc") @weak @nostrip { $$trap(); }
fn void* realloc(void* ptr, usz size) @cname("realloc") @weak @nostrip { $$trap(); }
fn void free(void* ptr) @cname("free") @weak { $$trap(); }
"#;

const STD_ATOMIC_SRC: &str = r#"
module std::atomic;

macro load(ptr, ...) => $$atomic_load(ptr, false, 5);
macro void store(ptr, val, ...) { $$atomic_store(ptr, val, false, 5); }
macro fetch_add(ptr, val, ...) => $$atomic_fetch_add(ptr, val, false, 5, 0);
macro fetch_sub(ptr, val, ...) => $$atomic_fetch_sub(ptr, val, false, 5, 0);
macro fetch_and(ptr, val, ...) => $$atomic_fetch_and(ptr, val, false, 5, 0);
macro fetch_or(ptr, val, ...) => $$atomic_fetch_or(ptr, val, false, 5, 0);
macro fetch_xor(ptr, val, ...) => $$atomic_fetch_xor(ptr, val, false, 5, 0);
macro fetch_max(ptr, val, ...) => $$atomic_fetch_max(ptr, val, false, 5, 0);
macro fetch_min(ptr, val, ...) => $$atomic_fetch_min(ptr, val, false, 5, 0);
macro fetch_exchange(ptr, val, ...) => $$atomic_fetch_exchange(ptr, val, false, 5, 0);
"#;

const STD_SORT_SRC: &str = r#"
module std::sort;

fn void quicksort_int_range(int* a, sz lo, sz hi) {
    if (lo >= hi) return;
    int pivot = a[(lo + hi) / 2];
    sz i = lo;
    sz j = hi;
    while (i <= j) {
        while (a[i] < pivot) { i++; }
        while (a[j] > pivot) { j--; }
        if (i <= j) {
            int tmp = a[i];
            a[i] = a[j];
            a[j] = tmp;
            i++;
            j--;
        }
    }
    if (lo < j) quicksort_int_range(a, lo, j);
    if (i < hi) quicksort_int_range(a, i, hi);
}

fn void quicksort_ints(int[] slice) {
    if (slice.len <= 1) return;
    quicksort_int_range(slice.ptr, 0, (sz)slice.len - 1);
}
"#;

const STD_OS_SRC: &str = r#"
module std::os;

extern fn void exit(int code) @noreturn;
extern fn void abort() @noreturn;
extern fn char* getenv(char* name);
"#;

// The target's constants, as C3's `std::core::env` states them: the
// enumerations' ordinals are the `$$OS_TYPE` / `$$ARCH_TYPE` values.
const STD_CORE_ENV_SRC: &str = r#"
module std::core::env;

enum OsType
{
    UNKNOWN, NONE, ANANAS, CLOUD_ABI, DRAGON_FLY, FREEBSD, FUCHSIA, IOS, KFREEBSD, LINUX,
    PS3, MACOS, NETBSD, OPENBSD, SOLARIS, WIN32, HAIKU, MINIX, RTEMS, NACL, CNK, AIX, CUDA,
    NVOPENCL, AMDHSA, PS4, ELFIAMCU, TVOS, WATCHOS, MESA3D, CONTIKI, AMDPAL, HERMITCORE,
    HURD, WASI, EMSCRIPTEN, ANDROID,
}

enum ArchType
{
    UNKNOWN, ARM, ARMB, AARCH64, AARCH64_BE, AARCH64_32, ARC, AVR, BPFEL, BPFEB, HEXAGON,
    MIPS, MIPSEL, MIPS64, MIPS64EL, MSP430, PPC, PPC64, PPC64LE, R600, AMDGCN, RISCV32,
    RISCV64, SPARC, SPARCV9, SPARCEL, SYSTEMZ, TCE, TCELE, THUMB, THUMBEB, X86, X86_64,
    XCORE, NVPTX, NVPTX64, LE32, LE64, AMDIL, AMDIL64, HSAIL, HSAIL64, SPIR, SPIR64,
    KALIMBA, SHAVE, LANAI, WASM32, WASM64, RSCRIPT32, RSCRIPT64, XTENSA,
}

const OsType OS_TYPE = OsType::from_ordinal($$OS_TYPE);
const ArchType ARCH_TYPE = ArchType::from_ordinal($$ARCH_TYPE);
const bool LIBC = $feat(LIBC);
const bool NO_LIBC = $feat(NO_LIBC);
const bool LINUX = $feat(LINUX);
const bool DARWIN = $feat(DARWIN);
const bool WIN32 = $feat(WIN32);
const bool WASI = $feat(WASI);
const bool WASM = $feat(WASM);
const bool POSIX = $feat(POSIX);
const bool X86 = $feat(X86);
const bool X86_64 = $feat(X86_64);
const bool AARCH64 = $feat(AARCH64);
const bool ARCH_32_BIT = $feat(ARCH_32_BIT);
const bool ARCH_64_BIT = $feat(ARCH_64_BIT);
const bool BIG_ENDIAN = $feat(BIG_ENDIAN);
const REGISTER_SIZE = $$REGISTER_SIZE;
const MAX_VECTOR_SIZE = $$MAX_VECTOR_SIZE;
const bool TESTING = $feat(TESTING);
"#;

const STD_LIST_SRC: &str = r#"
module std::collections::list{Type};

extern fn void* realloc(void* ptr, usz size);
extern fn void free(void* ptr);

struct List {
    usz size;
    usz capacity;
    Type* entries;
}

fn void List.init_cap(&self, usz initial_cap = 8) {
    self.size = 0;
    self.capacity = initial_cap;
    self.entries = (Type*)realloc(null, initial_cap * Type::size);
}

macro void List.init(&self, arg = 8) {
    $if $Typeof(arg) == void*:
        self.init_cap(8);
    $else
        self.init_cap((usz)arg);
    $endif
}

fn void List.free(&self) {
    if (self.entries != null) {
        free(self.entries);
    }
    self.entries = null;
    self.size = 0;
    self.capacity = 0;
}

fn void List.push(&self, Type elem) {
    if (self.size >= self.capacity) {
        usz new_cap = self.capacity == 0 ? 8 : self.capacity * 2;
        self.entries = (Type*)realloc(self.entries, new_cap * Type::size);
        self.capacity = new_cap;
    }
    self.entries[self.size] = elem;
    self.size++;
}

fn Type List.pop(&self) {
    self.size--;
    return self.entries[self.size];
}

fn Type* List.get_ref(&self, usz idx) @operator(&[]) => &self.entries[idx];
fn Type List.get(&self, usz idx) @operator([]) => self.entries[idx];
fn void List.set(&self, usz idx, Type elem) @operator([]=) { self.entries[idx] = elem; }
fn usz List.len(&self) @operator(len) => self.size;
fn void List.clear(&self) { self.size = 0; }
fn Type[] List.array_view(&self) => self.entries[0:self.size];
"#;

const STD_DSTRING_SRC: &str = r#"
module std::core::dstring;

extern fn void* realloc(void* ptr, usz size);
extern fn void free(void* ptr);
extern fn void* memcpy(void* dst, void* src, usz n);
extern fn usz strlen(char* s);

struct DString {
    usz size;
    usz capacity;
    char* data;
}

fn void DString.init_cap(&self, usz initial_cap = 32) {
    usz cap = initial_cap < 16 ? 16 : initial_cap;
    self.data = (char*)realloc(null, cap);
    self.size = 0;
    self.capacity = cap;
    self.data[0] = 0;
}

macro void DString.init(&self, arg = 32) {
    $if $Typeof(arg) == void*:
        self.init_cap(32);
    $else
        self.init_cap((usz)arg);
    $endif
}

fn void DString.free(&self) {
    if (self.data != null) {
        free(self.data);
    }
    self.data = null;
    self.size = 0;
    self.capacity = 0;
}

fn void DString.reserve(&self, usz extra) {
    usz needed = self.size + extra + 1;
    if (needed <= self.capacity) return;
    usz new_cap = self.capacity == 0 ? 32 : self.capacity * 2;
    while (new_cap < needed) {
        new_cap *= 2;
    }
    self.data = (char*)realloc(self.data, new_cap);
    self.capacity = new_cap;
}

fn void DString.append_char(&self, char c) {
    self.reserve(1);
    self.data[self.size] = c;
    self.size++;
    self.data[self.size] = 0;
}

fn void DString.append_str(&self, String s) {
    if (s.len == 0) return;
    self.reserve(s.len);
    memcpy(self.data + self.size, s.ptr, s.len);
    self.size += s.len;
    self.data[self.size] = 0;
}

fn void DString.append_cstr(&self, char* s) {
    if (s == null) return;
    usz n = strlen(s);
    if (n == 0) return;
    self.reserve(n);
    memcpy(self.data + self.size, s, n);
    self.size += n;
    self.data[self.size] = 0;
}

fn void DString.append_repeat(&self, char c, usz count) {
    if (count == 0) return;
    self.reserve(count);
    for (usz i = 0; i < count; i++) {
        self.data[self.size + i] = c;
    }
    self.size += count;
    self.data[self.size] = 0;
}

fn void DString.set(&self, usz idx, char c) @operator([]=) {
    self.data[idx] = c;
}

macro void DString.append(&self, val) {
    $if $Typeof(val) == String:
        self.append_str(val);
    $else
        $if $Typeof(val) == char || $Typeof(val) == ichar:
            self.append_char((char)val);
        $else
            self.append_cstr((char*)val);
        $endif
    $endif
}

fn String DString.str_view(&self) => (String)self.data[0:self.size];
fn ZString DString.zstr_view(&self) => (ZString)self.data;
fn usz DString.len(&self) @operator(len) => self.size;
fn char DString.char_at(&self, usz idx) @operator([]) => self.data[idx];
fn char* DString.char_ref(&self, usz idx) @operator(&[]) => &self.data[idx];
fn void DString.clear(&self) {
    self.size = 0;
    if (self.data != null) self.data[0] = 0;
}
"#;

const STD_MAP_SRC: &str = r#"
module std::collections::map{Key, Value};

extern fn void* calloc(usz nmemb, usz size);
extern fn void free(void* ptr);
extern fn int memcmp(void* a, void* b, usz n);

struct Entry {
    Key key;
    Value value;
    char state; // 0 = empty, 1 = occupied, 2 = tombstone
}

struct HashMap {
    usz count;
    usz tombstones;
    usz capacity;
    Entry* table;
}

fn ulong hash_key(Key k) {
    $if (Key::typeid == String::typeid):
        ulong h = 14695981039346656037UL;
        for (usz i = 0; i < k.len; i++) {
            h ^= (ulong)k.ptr[i];
            h *= 1099511628211UL;
        }
        return h;
    $else
        char* p = (char*)&k;
        ulong h = 14695981039346656037UL;
        for (usz i = 0; i < Key::size; i++) {
            h ^= (ulong)p[i];
            h *= 1099511628211UL;
        }
        return h;
    $endif
}

fn bool keys_equal(Key a, Key b) {
    $if (Key::typeid == String::typeid):
        return a == b;
    $else
        return memcmp(&a, &b, Key::size) == 0;
    $endif
}

fn void HashMap.init(&self, usz initial_cap = 16) {
    usz cap = 16;
    while (cap < initial_cap) { cap *= 2; }
    self.table = (Entry*)calloc(cap, Entry::size);
    self.count = 0;
    self.tombstones = 0;
    self.capacity = cap;
}

fn void HashMap.free(&self) {
    if (self.table != null) {
        free(self.table);
    }
    self.table = null;
    self.count = 0;
    self.tombstones = 0;
    self.capacity = 0;
}

fn void HashMap.rehash(&self, usz new_cap) {
    Entry* old_table = self.table;
    usz old_cap = self.capacity;
    self.table = (Entry*)calloc(new_cap, Entry::size);
    self.capacity = new_cap;
    self.count = 0;
    self.tombstones = 0;
    if (old_table != null) {
        for (usz i = 0; i < old_cap; i++) {
            if (old_table[i].state == 1) {
                self.set(old_table[i].key, old_table[i].value);
            }
        }
        free(old_table);
    }
}

fn void HashMap.set(&self, Key key, Value val) {
    if (self.capacity == 0) {
        self.init(16);
    } else if ((self.count + self.tombstones + 1) * 10 >= self.capacity * 7) {
        usz next_cap = (self.count + 1) * 10 >= self.capacity * 7 ? self.capacity * 2 : self.capacity;
        self.rehash(next_cap);
    }
    usz mask = self.capacity - 1;
    usz idx = (usz)hash_key(key) & mask;
    usz first_tomb = self.capacity;
    for (usz step = 0; step < self.capacity; step++) {
        Entry* e = &self.table[idx];
        if (e.state == 0) {
            usz dst = first_tomb < self.capacity ? first_tomb : idx;
            if (first_tomb < self.capacity && self.tombstones > 0) {
                self.tombstones--;
            }
            self.table[dst].key = key;
            self.table[dst].value = val;
            self.table[dst].state = 1;
            self.count++;
            return;
        }
        if (e.state == 1 && keys_equal(e.key, key)) {
            e.value = val;
            return;
        }
        if (e.state == 2 && first_tomb == self.capacity) {
            first_tomb = idx;
        }
        idx = (idx + 1) & mask;
    }
    if (first_tomb < self.capacity) {
        if (self.tombstones > 0) self.tombstones--;
        self.table[first_tomb].key = key;
        self.table[first_tomb].value = val;
        self.table[first_tomb].state = 1;
        self.count++;
    }
}

fn Value? HashMap.get(&self, Key key) {
    if (self.capacity == 0) return NOT_FOUND?;
    usz mask = self.capacity - 1;
    usz idx = (usz)hash_key(key) & mask;
    for (usz step = 0; step < self.capacity; step++) {
        Entry* e = &self.table[idx];
        if (e.state == 0) return NOT_FOUND?;
        if (e.state == 1 && keys_equal(e.key, key)) return e.value;
        idx = (idx + 1) & mask;
    }
    return NOT_FOUND?;
}

fn bool HashMap.has_key(&self, Key key) {
    if (self.capacity == 0) return false;
    usz mask = self.capacity - 1;
    usz idx = (usz)hash_key(key) & mask;
    for (usz step = 0; step < self.capacity; step++) {
        Entry* e = &self.table[idx];
        if (e.state == 0) return false;
        if (e.state == 1 && keys_equal(e.key, key)) return true;
        idx = (idx + 1) & mask;
    }
    return false;
}

fn bool HashMap.remove(&self, Key key) {
    if (self.capacity == 0) return false;
    usz mask = self.capacity - 1;
    usz idx = (usz)hash_key(key) & mask;
    for (usz step = 0; step < self.capacity; step++) {
        Entry* e = &self.table[idx];
        if (e.state == 0) return false;
        if (e.state == 1 && keys_equal(e.key, key)) {
            e.state = 2;
            self.count--;
            self.tombstones++;
            return true;
        }
        idx = (idx + 1) & mask;
    }
    return false;
}

fn usz HashMap.len(&self) @operator(len) => self.count;
fn bool HashMap.is_empty(&self) => self.count == 0;
fn void HashMap.clear(&self) {
    for (usz i = 0; i < self.capacity; i++) {
        self.table[i].state = 0;
    }
    self.count = 0;
    self.tombstones = 0;
}
"#;

const STD_IO_FILE_SRC: &str = r#"
module std::io::file;
import std::core::env;
import libc;

extern fn void* fopen(char* path, char* mode);
extern fn int fclose(void* f);
extern fn usz fread(void* ptr, usz size, usz nmemb, void* f);
extern fn usz fwrite(void* ptr, usz size, usz nmemb, void* f);
extern fn int fseek(void* f, libc::CLong offset, int whence);
extern fn libc::CLong ftell(void* f);
extern fn void* malloc(usz size);

faultdef IO_ERROR;

struct File {
    void* handle;
}

fn File? open(char* path, char* mode) {
    void* h = fopen(path, mode);
    if (h == null) return IO_ERROR?;
    File f = { h };
    return f;
}

fn void File.close(&self) {
    if (self.handle != null) {
        fclose(self.handle);
        self.handle = null;
    }
}

fn usz File.write(&self, char[] data) {
    if (self.handle == null || data.len == 0) return 0;
    return fwrite(data.ptr, 1, data.len, self.handle);
}

fn usz File.read(&self, char[] buf) {
    if (self.handle == null || buf.len == 0) return 0;
    return fread(buf.ptr, 1, buf.len, self.handle);
}

extern fn int __c3_file_fflush(void* f) @cname("fflush");
extern fn int __c3_file_putchar(int c) @cname("putchar");
extern void* __c3_file_stdoutp @cname("__stdoutp") @if(env::DARWIN);
extern void* __c3_file_stdout @cname("stdout") @if(env::LINUX || env::WASI);
extern fn char* __c3_file_iob() @cname("__iob_func") @if(env::WIN32);

// The C library's `stdout`, which a `File` with no handle writes through:
// msvcrt's is the second 48-byte FILE of `__iob_func()`.
fn void* __c3_file_stdout_stream() {
    $if env::DARWIN:
        return __c3_file_stdoutp;
    $endif
    $if env::LINUX || env::WASI:
        return __c3_file_stdout;
    $endif
    $if env::WIN32:
        return __c3_file_iob() + 48;
    $endif
    return null;
}

fn void File.flush(&self) {
    __c3_file_fflush(self.handle == null ? __c3_file_stdout_stream() : self.handle);
}

fn void File.write_byte(&self, char c) {
    if (self.handle == null) {
        __c3_file_putchar((int)c);
    } else {
        fwrite(&c, 1, 1, self.handle);
    }
}

fn void? save(char* path, char[] data) {
    File f = open(path, "wb")!;
    defer f.close();
    if (data.len > 0) {
        usz n = f.write(data);
        if (n != data.len) return IO_ERROR?;
    }
}

fn char[]? load_new(char* path) {
    File f = open(path, "rb")!;
    defer f.close();
    fseek(f.handle, 0, 2); // SEEK_END
    long flen = (long)ftell(f.handle);
    if (flen < 0) return IO_ERROR?;
    fseek(f.handle, 0, 0); // SEEK_SET
    usz n = (usz)flen;
    char* buf = (char*)malloc(n + 1);
    if (buf == null) return IO_ERROR?;
    usz got = n > 0 ? fread(buf, 1, n, f.handle) : 0;
    buf[got] = 0;
    return buf[0:got];
}
"#;

const STD_STD_LIBC_SRC: &str = r#"
module std::libc;
import libc @public;
"#;

const STD_COMPILER_RT_SRC: &str = r#"
module compiler_rt;

fn int128 __divti3(int128 a, int128 b) => a / b;
fn uint128 __udivti3(uint128 a, uint128 b) => a / b;
fn int128 __modti3(int128 a, int128 b) => a % b;
fn uint128 __umodti3(uint128 a, uint128 b) => a % b;
fn uint128 __lshrti3(uint128 a, uint b) => a >> b;
fn int128 __ashrti3(int128 a, uint b) => a >> b;
fn int128 __ashlti3(int128 a, uint b) => a << b;
"#;

const STD_CORE_TYPES_SRC: &str = r#"
module std::core::types;

enum TypeKind : char
{
    VOID,
    BOOL,
    SIGNED_INT,
    UNSIGNED_INT,
    FLOAT,
    TYPEID,
    FAULT,
    ANY,
    ENUM,
    CONSTDEF,
    STRUCT,
    UNION,
    BITSTRUCT,
    FUNC,
    OPTIONAL,
    ARRAY,
    SLICE,
    VECTOR,
    TYPEDEF,
    POINTER,
    INTERFACE,
    UNTYPEDLIST,
}

fn bool TypeKind.is_int(kind) @inline
{
    return kind == SIGNED_INT || kind == UNSIGNED_INT;
}

fn bool typeid.is_subtype_of(self, typeid other)
{
    while (self != void)
    {
        if (self == other) return true;
        self = self.parent;
    }
    return false;
}

macro bool is_subtype_of($Type, $OtherType) @const
{
    $switch $Type:
        $case $OtherType: return true;
        $default: return false;
    $endswitch
}

macro bool is_bool($Type) @const => $Type::kind == TypeKind.BOOL;
macro bool is_int($Type) @const => $Type::kind == TypeKind.SIGNED_INT || $Type::kind == TypeKind.UNSIGNED_INT;
macro bool is_float($Type) @const => $Type::kind == TypeKind.FLOAT;
macro bool is_vector($Type) @const => $Type::kind == TypeKind.VECTOR;
macro bool is_same($TypeA, $TypeB) @const => $TypeA == $TypeB;

macro typeid flat_type($Type) @const
{
    $if $Type::kind == TYPEDEF || $Type::kind == CONSTDEF:
        return flat_type($Type::inner);
    $else
        return $Type;
    $endif
}

macro TypeKind flat_kind($Type) @const
{
    $if $Type::kind == TYPEDEF || $Type::kind == CONSTDEF:
        return flat_kind($Type::inner);
    $else
        return $Type::kind;
    $endif
}

macro typeid inner_type($Type) @const
{
    $if $Type::kind == TYPEDEF || $Type::kind == CONSTDEF:
        return inner_type($Type::inner);
    $else
        return $Type;
    $endif
}

macro TypeKind inner_kind($Type) @const
{
    return inner_type($Type).kind;
}

macro bool is_numerical($Type) @const
{
    $switch $Type::kind:
        $case TYPEDEF:
        $case CONSTDEF:
            return is_numerical($Type::inner);
        $case SIGNED_INT:
        $case UNSIGNED_INT:
        $case FLOAT:
        $case VECTOR:
            return true;
        $default:
            return false;
    $endswitch
}
"#;

const BUNDLED_MODULES: &[(&str, &str)] = &[
    ("std::core::builtin", STD_CORE_BUILTIN_SRC),
    ("std::core::types", STD_CORE_TYPES_SRC),
    ("std::core::string", STD_CORE_STRING_SRC),
    ("std::core::test", STD_CORE_TEST_SRC),
    ("std::core::mem", STD_CORE_MEM_SRC),
    ("std::core::dstring", STD_DSTRING_SRC),
    ("std::core::env", STD_CORE_ENV_SRC),
    ("std::io", STD_IO_SRC),
    ("std::io::file", STD_IO_FILE_SRC),
    ("std::math", STD_MATH_SRC),
    ("std::sort", STD_SORT_SRC),
    ("std::os", STD_OS_SRC),
    ("std::atomic", STD_ATOMIC_SRC),
    ("libc", STD_LIBC_SRC),
    ("std::libc", STD_STD_LIBC_SRC),
    ("compiler_rt", STD_COMPILER_RT_SRC),
    ("std::collections::list", STD_LIST_SRC),
    ("std::collections::map", STD_MAP_SRC),
];

pub fn is_stdlib_module(name: &str) -> bool {
    BUNDLED_MODULES.iter().any(|&(m, _)| m == name)
}

/// Resolve the synthetic file name assigned by `resolve_stdlib_units`.
pub(super) fn bundled_source(file: &str) -> Option<&'static str> {
    let module = file.strip_prefix("<stdlib:")?.strip_suffix('>')?;
    BUNDLED_MODULES
        .iter()
        .find_map(|&(name, source)| (name == module).then_some(source))
}

pub fn collect_unit_imports(file: &ModuleFile) -> Vec<String> {
    let mut out = Vec::new();
    for sec in &file.sections {
        for imp in &sec.imports {
            out.push(imp.path.join("::"));
        }
    }
    out
}

/// Collect literal file paths referenced by `$embed("...")` in a parsed file.
pub fn collect_unit_embeds(file: &ModuleFile) -> Vec<String> {
    let mut out = Vec::new();
    for sec in &file.sections {
        for decl in &sec.decls {
            collect_decl_embeds(decl, &mut out);
        }
    }
    out
}

fn collect_decl_embeds(decl: &super::ast::TopDecl, out: &mut Vec<String>) {
    use super::ast::{FnBody, TopDecl};
    match decl {
        TopDecl::GlobalVar(v) => {
            if let Some(e) = &v.init {
                collect_expr_embeds(e, out);
            }
        }
        TopDecl::Const(c) => collect_expr_embeds(&c.value, out),
        TopDecl::CtAssert {
            cond, msg, args, ..
        } => {
            for e in cond.iter().chain(msg).chain(args) {
                collect_expr_embeds(e, out);
            }
        }
        TopDecl::Fn(f) => match &f.body {
            Some(FnBody::Block(stmts, _)) => stmts.iter().for_each(|s| collect_stmt_embeds(s, out)),
            Some(FnBody::Expr(e)) => collect_expr_embeds(e, out),
            None => {}
        },
        TopDecl::Macro(m) => match &m.body {
            FnBody::Block(stmts, _) => stmts.iter().for_each(|s| collect_stmt_embeds(s, out)),
            FnBody::Expr(e) => collect_expr_embeds(e, out),
        },
        TopDecl::CtIf(ci) => {
            collect_expr_embeds(&ci.cond, out);
            ci.then_decls
                .iter()
                .for_each(|d| collect_decl_embeds(d, out));
            ci.else_decls
                .iter()
                .for_each(|d| collect_decl_embeds(d, out));
        }
        TopDecl::CtSwitch {
            expr,
            cases,
            default,
            ..
        } => {
            if let Some(e) = expr {
                collect_expr_embeds(e, out);
            }
            for (_, decls) in cases {
                decls.iter().for_each(|d| collect_decl_embeds(d, out));
            }
            default.iter().for_each(|d| collect_decl_embeds(d, out));
        }
        _ => {}
    }
}

fn collect_if_cond_embeds(cond: &super::ast::IfCond, out: &mut Vec<String>) {
    use super::ast::{IfCond, TryChainElem};
    match cond {
        IfCond::Expr(e) => collect_expr_embeds(e, out),
        IfCond::VarBind { expr, extra, .. } => {
            collect_expr_embeds(expr, out);
            if let Some(ex) = extra {
                collect_expr_embeds(ex, out);
            }
        }
        IfCond::TryBind { expr, chain, .. } => {
            collect_expr_embeds(expr, out);
            for item in chain {
                match item {
                    TryChainElem::Bind { expr: e, .. } | TryChainElem::Cond(e) => {
                        collect_expr_embeds(e, out);
                    }
                }
            }
        }
        IfCond::CatchBind {
            expr, extra_exprs, ..
        } => {
            collect_expr_embeds(expr, out);
            for ex in extra_exprs {
                collect_expr_embeds(ex, out);
            }
        }
    }
}

fn collect_stmt_embeds(stmt: &super::ast::Stmt, out: &mut Vec<String>) {
    use super::ast::StmtKind;
    match &stmt.kind {
        StmtKind::Block(stmts) => stmts.iter().for_each(|s| collect_stmt_embeds(s, out)),
        StmtKind::VarDecl(v) => {
            if let Some(e) = &v.init {
                collect_expr_embeds(e, out);
            }
        }
        StmtKind::MultiVarDecl(vs) => {
            for v in vs {
                if let Some(e) = &v.init {
                    collect_expr_embeds(e, out);
                }
            }
        }
        StmtKind::Expr(e) | StmtKind::CtEcho(e) => collect_expr_embeds(e, out),
        StmtKind::CtAssert { cond, msg, args } => {
            for e in cond.iter().chain(msg).chain(args) {
                collect_expr_embeds(e, out);
            }
        }
        StmtKind::Return(Some(e)) => collect_expr_embeds(e, out),
        StmtKind::If {
            cond,
            then_br,
            else_br,
            ..
        } => {
            collect_if_cond_embeds(cond, out);
            collect_stmt_embeds(then_br, out);
            if let Some(eb) = else_br {
                collect_stmt_embeds(eb, out);
            }
        }
        StmtKind::While { cond, body, .. } => {
            collect_if_cond_embeds(cond, out);
            collect_stmt_embeds(body, out);
        }
        StmtKind::DoWhile { body, cond, .. } => {
            collect_stmt_embeds(body, out);
            if let Some(c) = cond {
                collect_expr_embeds(c, out);
            }
        }
        StmtKind::For {
            init,
            cond,
            step,
            body,
            ..
        } => {
            if let Some(i) = init {
                collect_stmt_embeds(i, out);
            }
            if let Some(c) = cond {
                collect_expr_embeds(c, out);
            }
            if let Some(s) = step {
                collect_expr_embeds(s, out);
            }
            collect_stmt_embeds(body, out);
        }
        StmtKind::Foreach {
            collection, body, ..
        } => {
            collect_expr_embeds(collection, out);
            collect_stmt_embeds(body, out);
        }
        StmtKind::Switch { expr, cases, .. } => {
            if let Some(e) = expr {
                collect_expr_embeds(e, out);
            }
            for c in cases {
                c.stmts.iter().for_each(|s| collect_stmt_embeds(s, out));
            }
        }
        StmtKind::Defer { body, .. } => collect_stmt_embeds(body, out),
        StmtKind::Assert { cond, .. } => {
            collect_expr_embeds(cond, out);
        }
        StmtKind::CtIf {
            cond,
            then_stmts,
            else_stmts,
        } => {
            collect_expr_embeds(cond, out);
            then_stmts.iter().for_each(|s| collect_stmt_embeds(s, out));
            else_stmts.iter().for_each(|s| collect_stmt_embeds(s, out));
        }
        StmtKind::CtFor { body, .. } => {
            body.iter().for_each(|s| collect_stmt_embeds(s, out));
        }
        StmtKind::CtForeach { iterable, body, .. } => {
            collect_expr_embeds(iterable, out);
            body.iter().for_each(|s| collect_stmt_embeds(s, out));
        }
        StmtKind::CtSwitch {
            expr,
            cases,
            default,
        } => {
            if let Some(e) = expr {
                collect_expr_embeds(e, out);
            }
            for (_, stmts) in cases {
                stmts.iter().for_each(|s| collect_stmt_embeds(s, out));
            }
            default.iter().for_each(|s| collect_stmt_embeds(s, out));
        }
        _ => {}
    }
}

fn collect_expr_embeds(expr: &super::ast::Expr, out: &mut Vec<String>) {
    use super::ast::ExprKind;
    match &expr.kind {
        ExprKind::CtEmbed(p) => {
            if let ExprKind::StringLit(b) = &p.kind
                && let Ok(s) = core::str::from_utf8(b)
            {
                out.push(String::from(s));
            }
        }
        ExprKind::Unary { expr: e, .. }
        | ExprKind::Try(e)
        | ExprKind::Catch(e)
        | ExprKind::Rethrow(e)
        | ExprKind::ForceUnwrap(e)
        | ExprKind::OptionalFault(e)
        | ExprKind::Cast { expr: e, .. }
        | ExprKind::Field { base: e, .. }
        | ExprKind::Lengthof(e) => collect_expr_embeds(e, out),
        ExprKind::FieldEval { base, name_expr } => {
            collect_expr_embeds(base, out);
            collect_expr_embeds(name_expr, out);
        }
        ExprKind::TypePropEval { prop_expr, .. } => collect_expr_embeds(prop_expr, out),
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::Assign { lhs, rhs, .. }
        | ExprKind::Elvis { lhs, rhs }
        | ExprKind::OptionalOr { lhs, rhs } => {
            collect_expr_embeds(lhs, out);
            collect_expr_embeds(rhs, out);
        }
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        }
        | ExprKind::CtTernary {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_expr_embeds(cond, out);
            collect_expr_embeds(then_expr, out);
            collect_expr_embeds(else_expr, out);
        }
        ExprKind::Call {
            callee,
            args,
            trailing_body,
            ..
        } => {
            collect_expr_embeds(callee, out);
            args.iter().for_each(|a| collect_expr_embeds(&a.value, out));
            if let Some(tb) = trailing_body {
                tb.stmts.iter().for_each(|s| collect_stmt_embeds(s, out));
            }
        }
        ExprKind::Index { base, index, .. } => {
            collect_expr_embeds(base, out);
            collect_expr_embeds(index, out);
        }
        ExprKind::Slice {
            base, start, end, ..
        } => {
            collect_expr_embeds(base, out);
            if let Some(s) = start {
                collect_expr_embeds(s, out);
            }
            if let Some(e) = end {
                collect_expr_embeds(e, out);
            }
        }
        ExprKind::InitList(elems) | ExprKind::TypedInit { elems, .. } => {
            elems
                .iter()
                .for_each(|e| collect_expr_embeds(&e.value, out));
        }
        ExprKind::VectorLit(es) | ExprKind::Comma(es) | ExprKind::BuiltinCall { args: es, .. } => {
            es.iter().for_each(|e| collect_expr_embeds(e, out));
        }
        ExprKind::Lambda { body, .. } => match body.as_ref() {
            super::ast::FnBody::Block(stmts, _) => {
                stmts.iter().for_each(|s| collect_stmt_embeds(s, out))
            }
            super::ast::FnBody::Expr(e) => collect_expr_embeds(e, out),
        },
        ExprKind::StmtExpr(stmts) => stmts.iter().for_each(|s| collect_stmt_embeds(s, out)),
        _ => {}
    }
}

/// Resolve any imported bundled stdlib modules not already provided by `provided`.
pub fn resolve_stdlib_units(user_units: &[SourceUnit]) -> Vec<SourceUnit> {
    let mut provided = BTreeSet::new();
    let mut queue = Vec::new();
    for u in user_units {
        for sec in &u.file.sections {
            let mname = if sec.name.is_empty() {
                u.default_module.clone()
            } else {
                sec.name.join("::")
            };
            provided.insert(mname);
            for imp in &sec.imports {
                queue.push(imp.path.join("::"));
            }
        }
    }

    // C3 always auto-imports `std::core::*`. When user units don't supply
    // `std::core::builtin` (e.g. without `--c3-stdlib`), auto-load the bundled core prelude
    // modules so `@catch`, `@ok`, `test::eq`, `mem::*`, `DString`, and primitive/vector methods work.
    if !provided.contains("std::core::builtin") {
        for core_mod in [
            "std::core::builtin",
            "std::core::types",
            "std::core::string",
            "std::core::test",
            "std::core::mem",
            "std::core::dstring",
            "std::core::env",
        ] {
            if !provided.contains(core_mod) {
                queue.push(String::from(core_mod));
            }
        }
    }

    let mut out = Vec::new();
    let mut loaded = BTreeSet::new();
    while let Some(name) = queue.pop() {
        if provided.contains(&name) || loaded.contains(&name) {
            continue;
        }
        // Exact match or prefix match (e.g. `import std::collections;` pulls `std::collections::list`).
        for &(mname, src) in BUNDLED_MODULES {
            let matches = mname == name || mname.starts_with(&alloc::format!("{name}::"));
            if matches && !provided.contains(mname) && loaded.insert(String::from(mname)) {
                let file = parse(src).expect("bundled C3 stdlib module must parse cleanly");
                for imp in collect_unit_imports(&file) {
                    queue.push(imp);
                }
                out.push(SourceUnit {
                    default_module: String::from(mname),
                    file_name: alloc::format!("<stdlib:{mname}>"),
                    external_only: false,
                    is_stdlib: true,
                    is_interface: false,
                    file,
                });
            }
        }
    }
    out
}
