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

fn void __c3_format_out(String fmt, any[] args) {
    usz arg_i = 0;
    usz i = 0;
    while (i < fmt.len) {
        char c = fmt.ptr[i];
        if (c != '%' || i + 1 >= fmt.len) {
            putchar((int)c);
            i++;
            continue;
        }
        if (fmt.ptr[i + 1] == '%') {
            putchar('%');
            i += 2;
            continue;
        }
        usz start = i;
        i++;
        while (i < fmt.len) {
            char ch = fmt.ptr[i];
            if (ch == '-' || ch == '+' || ch == ' ' || ch == '#' || ch == '0'
                || ch == '.' || (ch >= '0' && ch <= '9')) {
                i++;
            } else {
                break;
            }
        }
        usz prefix_end = i;
        while (i < fmt.len && (fmt.ptr[i] == 'l' || fmt.ptr[i] == 'h' || fmt.ptr[i] == 'z')) {
            i++;
        }
        if (i >= fmt.len) {
            for (usz k = start; k < fmt.len; k++) { putchar((int)fmt.ptr[k]); }
            break;
        }
        char conv = fmt.ptr[i];
        i++;
        if (arg_i >= args.len) {
            for (usz k = start; k < i; k++) { putchar((int)fmt.ptr[k]); }
            continue;
        }
        any arg = args[arg_i];
        arg_i++;
        char[32] spec;
        usz sp = 0;
        for (usz k = start; k < prefix_end && sp < 26; k++) {
            spec[sp++] = fmt.ptr[k];
        }
        if (conv == 's') {
            if (arg.ptr == null) {
                spec[sp++] = 's';
                spec[sp] = 0;
                __c3_libc_printf(&spec[0], "(null)");
            } else if (arg.type == String.typeid) {
                String* sv = (String*)arg.ptr;
                if (sp == 1) {
                    print(*sv);
                } else {
                    // Check for explicit `.N` precision in spec and clamp `sv.len` to it.
                    usz out_len = sv.len;
                    usz dot_pos = sp;
                    for (usz k = 1; k < sp; k++) {
                        if (spec[k] == '.') {
                            dot_pos = k;
                            usz prec = 0;
                            for (usz j = k + 1; j < sp; j++) {
                                if (spec[j] >= '0' && spec[j] <= '9') {
                                    prec = prec * 10 + (usz)(spec[j] - '0');
                                }
                            }
                            if (prec < out_len) out_len = prec;
                            break;
                        }
                    }
                    sp = dot_pos;
                    spec[sp++] = '.';
                    spec[sp++] = '*';
                    spec[sp++] = 's';
                    spec[sp] = 0;
                    __c3_libc_printf(&spec[0], (int)out_len, sv.ptr);
                }
            } else if (arg.type == int.typeid) {
                __c3_libc_printf("%d", *(int*)arg.ptr);
            } else if (arg.type == long.typeid) {
                __c3_libc_printf("%lld", *(long*)arg.ptr);
            } else if (arg.type == uint.typeid) {
                __c3_libc_printf("%u", *(uint*)arg.ptr);
            } else if (arg.type == ulong.typeid) {
                __c3_libc_printf("%llu", *(ulong*)arg.ptr);
            } else if (arg.type == double.typeid) {
                __c3_libc_printf("%g", *(double*)arg.ptr);
            } else if (arg.type == float.typeid) {
                __c3_libc_printf("%g", (double)(*(float*)arg.ptr));
            } else if (arg.type == bool.typeid) {
                print(*(bool*)arg.ptr ? "true" : "false");
            } else if (arg.type == char*.typeid || arg.type == ZString.typeid) {
                char* cstr = *(char**)arg.ptr;
                spec[sp++] = 's';
                spec[sp] = 0;
                __c3_libc_printf(&spec[0], cstr != null ? cstr : "(null)");
            } else {
                spec[sp++] = 's';
                spec[sp] = 0;
                __c3_libc_printf(&spec[0], (char*)arg.ptr);
            }
        } else if (conv == 'd' || conv == 'i') {
            long val = 0;
            if (arg.ptr != null) {
                if (arg.type == int.typeid) { val = (long)(*(int*)arg.ptr); }
                else if (arg.type == long.typeid) { val = *(long*)arg.ptr; }
                else if (arg.type == short.typeid) { val = (long)(*(short*)arg.ptr); }
                else if (arg.type == ichar.typeid) { val = (long)(*(ichar*)arg.ptr); }
                else if (arg.type == char.typeid) { val = (long)(*(char*)arg.ptr); }
                else if (arg.type == uint.typeid) { val = (long)(*(uint*)arg.ptr); }
                else if (arg.type == ulong.typeid) { val = (long)(*(ulong*)arg.ptr); }
                else if (arg.type == ushort.typeid) { val = (long)(*(ushort*)arg.ptr); }
                else if (arg.type == bool.typeid) { val = *(bool*)arg.ptr ? 1L : 0L; }
                else { val = (long)(*(int*)arg.ptr); }
            }
            spec[sp++] = 'l';
            spec[sp++] = 'l';
            spec[sp++] = conv;
            spec[sp] = 0;
            __c3_libc_printf(&spec[0], val);
        } else if (conv == 'u' || conv == 'x' || conv == 'X' || conv == 'o') {
            ulong val = 0;
            if (arg.ptr != null) {
                if (arg.type == uint.typeid) { val = (ulong)(*(uint*)arg.ptr); }
                else if (arg.type == ulong.typeid) { val = *(ulong*)arg.ptr; }
                else if (arg.type == int.typeid) { val = (ulong)(uint)(*(int*)arg.ptr); }
                else if (arg.type == long.typeid) { val = (ulong)(*(long*)arg.ptr); }
                else if (arg.type == ushort.typeid) { val = (ulong)(*(ushort*)arg.ptr); }
                else if (arg.type == short.typeid) { val = (ulong)(ushort)(*(short*)arg.ptr); }
                else if (arg.type == char.typeid) { val = (ulong)(*(char*)arg.ptr); }
                else if (arg.type == ichar.typeid) { val = (ulong)(char)(*(ichar*)arg.ptr); }
                else if (arg.type == bool.typeid) { val = *(bool*)arg.ptr ? 1UL : 0UL; }
                else { val = (ulong)(*(uint*)arg.ptr); }
            }
            spec[sp++] = 'l';
            spec[sp++] = 'l';
            spec[sp++] = conv;
            spec[sp] = 0;
            __c3_libc_printf(&spec[0], val);
        } else if (conv == 'f' || conv == 'F' || conv == 'e' || conv == 'E' || conv == 'g' || conv == 'G') {
            double val = 0.0;
            if (arg.ptr != null) {
                if (arg.type == double.typeid) { val = *(double*)arg.ptr; }
                else if (arg.type == float.typeid) { val = (double)(*(float*)arg.ptr); }
                else if (arg.type == int.typeid) { val = (double)(*(int*)arg.ptr); }
                else if (arg.type == long.typeid) { val = (double)(*(long*)arg.ptr); }
            }
            spec[sp++] = conv;
            spec[sp] = 0;
            __c3_libc_printf(&spec[0], val);
        } else if (conv == 'c') {
            int chv = 0;
            if (arg.ptr != null) {
                if (arg.type == char.typeid) { chv = (int)(*(char*)arg.ptr); }
                else if (arg.type == ichar.typeid) { chv = (int)(*(ichar*)arg.ptr); }
                else if (arg.type == short.typeid) { chv = (int)(*(short*)arg.ptr); }
                else if (arg.type == ushort.typeid) { chv = (int)(*(ushort*)arg.ptr); }
                else if (arg.type == long.typeid) { chv = (int)(*(long*)arg.ptr); }
                else if (arg.type == ulong.typeid) { chv = (int)(*(ulong*)arg.ptr); }
                else { chv = *(int*)arg.ptr; }
            }
            putchar(chv);
        } else if (conv == 'b') {
            bool bv = false;
            if (arg.ptr != null) {
                if (arg.type == bool.typeid) { bv = *(bool*)arg.ptr; }
                else if (arg.type == int.typeid || arg.type == uint.typeid) { bv = *(int*)arg.ptr != 0; }
                else if (arg.type == long.typeid || arg.type == ulong.typeid) { bv = *(long*)arg.ptr != 0; }
                else if (arg.type == short.typeid || arg.type == ushort.typeid) { bv = *(short*)arg.ptr != 0; }
                else if (arg.type == char.typeid || arg.type == ichar.typeid) { bv = *(char*)arg.ptr != 0; }
                else { bv = *(bool*)arg.ptr; }
            }
            print(bv ? "true" : "false");
        } else if (conv == 'p') {
            // A pointer passed to `any...` is the `any`'s own `ptr`. The C3
            // library's formatter writes it as lowercase hex digits after
            // `0x`, zero-padded to the field width, and a null pointer as
            // `0`, on every host.
            ulong pv = (ulong)(uptr)arg.ptr;
            int width = 0;
            for (usz k = 1; k < sp && spec[k] != '.'; k++) {
                if (spec[k] >= '0' && spec[k] <= '9') { width = width * 10 + (int)(spec[k] - '0'); }
            }
            if (pv == 0) {
                for (int k = 1; k < width; k++) { putchar('0'); }
                putchar('0');
            } else {
                __c3_libc_printf("0x%0*llx", width, pv);
            }
        } else {
            for (usz k = start; k < i; k++) { putchar((int)fmt.ptr[k]); }
        }
    }
}

fn void printf(String fmt, any... args) {
    __c3_format_out(fmt, args);
}

fn void printfn(String fmt, any... args) {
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

const STD_CORE_BUILTIN_SRC: &str = r#"
module std::core::builtin;

faultdef NOT_FOUND @builtin, TYPE_MISMATCH @builtin, OVERFLOW @builtin, UNDERFLOW @builtin, INVALID_ARG @builtin, OUT_OF_BOUNDS @builtin, FORMAT_ERROR @builtin, IO_ERROR @builtin, MALFORMED_UTF8 @builtin;

alias Allocator = void*;
void* mem @builtin = null;
void* tmem @builtin = null;

extern fn void* __c3_bi_malloc(usz size) @cname("malloc");
extern fn void* __c3_bi_calloc(usz n, usz size) @cname("calloc");
extern fn void __c3_bi_free(void* p) @cname("free");
extern fn double __c3_bi_strtod(char* s, char** end) @cname("strtod");
extern fn int __c3_bi_strcmp(char* a, char* b) @cname("strcmp");

typedef ZString @constinit = inline char*;
fn bool ZString.eq(self, ZString other) @operator(==) {
    char* a = (char*)self;
    char* b = (char*)other;
    if (a == b) return true;
    if (a == null || b == null) return false;
    return __c3_bi_strcmp(a, b) == 0;
}

macro fault @catch(#expr) @builtin {
    if (catch f = #expr) return f;
    return {};
}

macro bool @ok(#expr) @builtin {
    if (catch #expr) return false;
    return true;
}

macro void? @try(#v, #expr) @builtin {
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

macro @swap(#a, #b) @builtin {
    var tmp = #a;
    #a = #b;
    #b = tmp;
}

macro min(a, b) @builtin => a < b ? a : b;
macro max(a, b) @builtin => a > b ? a : b;
macro @min(#a, #b) @builtin { var a = #a; var b = #b; return a < b ? a : b; }
macro @max(#a, #b) @builtin { var a = #a; var b = #b; return a > b ? a : b; }
macro @volatile_load(#x) @builtin => $$volatile_load(&#x);
macro @volatile_store(#x, val) @builtin => $$volatile_store(&#x, val);
macro bool @likely(bool #v, $p = 1.0) @builtin => #v;
macro bool @unlikely(bool #v, $p = 1.0) @builtin => #v;
macro swizzle(v, ...) @builtin => $$swizzle(v, ...$vaarg);
macro swizzle2(v, v2, ...) @builtin => $$swizzle2(v, v2, ...$vaarg);
macro void* tmalloc(usz size, usz align = 0) @builtin => __c3_bi_malloc(size);
macro void* tcalloc(usz size, usz align = 0) @builtin => __c3_bi_calloc(1, size);
macro @pool(void* alloc = null; @body) @builtin { @body(); }

macro any.as(self, $Type) => *($Type*)self.ptr;
macro any.to(self, $Type) {
    if (self.type != $Type.typeid) return TYPE_MISMATCH~;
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

macro alloc($Type) => ($Type*)malloc($Type.sizeof);
macro new($Type) => ($Type*)__c3_libc_calloc(1, $Type.sizeof);
macro talloc($Type) => ($Type*)malloc($Type.sizeof);
macro tnew($Type) => ($Type*)__c3_libc_calloc(1, $Type.sizeof);
macro alloc_array($Type, usz n) => (($Type*)malloc($Type.sizeof * n))[0:n];
macro new_array($Type, usz n) => (($Type*)__c3_libc_calloc(n, $Type.sizeof))[0:n];
macro talloc_array($Type, usz n) => (($Type*)malloc($Type.sizeof * n))[0:n];
macro tnew_array($Type, usz n) => (($Type*)__c3_libc_calloc(n, $Type.sizeof))[0:n];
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
extern fn usz strlen(char* s);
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
extern fn void* malloc(usz size);
extern fn void* calloc(usz nmemb, usz size);
extern fn void* realloc(void* ptr, usz size);
extern fn void free(void* ptr);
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

fn void quicksort_int_range(int* a, isz lo, isz hi) {
    if (lo >= hi) return;
    int pivot = a[(lo + hi) / 2];
    isz i = lo;
    isz j = hi;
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
    quicksort_int_range(slice.ptr, 0, (isz)slice.len - 1);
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
    self.entries = (Type*)realloc(null, initial_cap * Type.sizeof);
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
        self.entries = (Type*)realloc(self.entries, new_cap * Type.sizeof);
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

fn String DString.str_view(&self) => self.data[0:self.size];
fn char* DString.zstr_view(&self) => self.data;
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
    $if (Key.typeid == String.typeid):
        ulong h = 14695981039346656037UL;
        for (usz i = 0; i < k.len; i++) {
            h ^= (ulong)k.ptr[i];
            h *= 1099511628211UL;
        }
        return h;
    $else
        char* p = (char*)&k;
        ulong h = 14695981039346656037UL;
        for (usz i = 0; i < Key.sizeof; i++) {
            h ^= (ulong)p[i];
            h *= 1099511628211UL;
        }
        return h;
    $endif
}

fn bool keys_equal(Key a, Key b) {
    $if (Key.typeid == String.typeid):
        return a == b;
    $else
        return memcmp(&a, &b, Key.sizeof) == 0;
    $endif
}

fn void HashMap.init(&self, usz initial_cap = 16) {
    usz cap = 16;
    while (cap < initial_cap) { cap *= 2; }
    self.table = (Entry*)calloc(cap, Entry.sizeof);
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
    self.table = (Entry*)calloc(new_cap, Entry.sizeof);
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
        StmtKind::Expr(e) | StmtKind::CtEcho(e) | StmtKind::CtError(e) => {
            collect_expr_embeds(e, out)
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
        StmtKind::Assert { cond, .. } | StmtKind::CtAssert { cond, .. } => {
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
                    file,
                });
            }
        }
    }
    out
}
