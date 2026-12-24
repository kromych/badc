//! The Zig translation of C declarations and macros, against the text
//! `zig translate-c` 0.17.1 writes for the same source.

use crate::{CompileOptions, Compiler, Target};

fn translate(src: &str) -> String {
    translate_for(Target::LinuxAarch64, src)
}

fn translate_for(target: Target, src: &str) -> String {
    let opts = CompileOptions::default()
        .with_no_entry_point(true)
        .with_zig_translate(true)
        .with_source_label("t.h");
    let program = Compiler::with_options(src.to_string(), target, opts)
        .compile()
        .expect("compiles");
    program.zig_translation
}

/// Assert that `out` holds each block of `want`, its lines adjacent.
fn has(out: &str, want: &[&str]) {
    for block in want {
        assert!(out.contains(block), "missing:\n{block}\nin:\n{out}");
    }
}

#[test]
fn enumerators_take_int_unless_a_value_does_not_fit() {
    let out = translate(
        "enum neg { N1 = -1, N2 };\nenum big { B1 = 0x80000000, B2 };\n\
         typedef enum { TA, TB } tenum;\n",
    );
    has(
        &out,
        &[
            "pub const N1: c_int = -1;\npub const N2: c_int = 0;\npub const enum_neg = c_int;\n",
            "pub const B1: c_uint = 2147483648;\npub const B2: c_uint = 2147483649;\n\
             pub const enum_big = c_uint;\n",
            "pub const TA: c_int = 0;\npub const TB: c_int = 1;\npub const tenum = c_uint;\n",
            "pub const neg = enum_neg;\npub const big = enum_big;\n",
        ],
    );
    assert!(out.starts_with(
        "const __root = @This();\n\
         pub const __builtin = @import(\"std\").zig.c_translation.builtins;\n\
         pub const __helpers = @import(\"std\").zig.c_translation.helpers;\n"
    ));
}

#[test]
fn records_are_extern_with_zero_defaults() {
    let out = translate(
        "typedef struct { int x; } anon_s;\ntypedef struct named { int y; } named_t;\n\
         struct outer { struct inner { int z; } in; int w; };\n\
         struct anonm { int a; union { int u1; float u2; }; struct { char c1, c2; }; };\n\
         union un { int i; double d; };\n",
    );
    has(
        &out,
        &[
            "pub const anon_s = extern struct {\n    x: c_int = 0,\n};\n",
            "pub const struct_named = extern struct {\n    y: c_int = 0,\n};\n\
             pub const named_t = struct_named;\n",
            "pub const struct_inner_1 = extern struct {\n    z: c_int = 0,\n};\n\
             pub const struct_outer = extern struct {\n    \
             in: struct_inner_1 = @import(\"std\").mem.zeroes(struct_inner_1),\n    \
             w: c_int = 0,\n};\n",
            "const union_unnamed_2 = extern union {\n    u1: c_int,\n    u2: f32,\n};\n\
             const struct_unnamed_3 = extern struct {\n    c1: u8 = 0,\n    c2: u8 = 0,\n};\n\
             pub const struct_anonm = extern struct {\n    a: c_int = 0,\n    \
             unnamed_0: union_unnamed_2 = @import(\"std\").mem.zeroes(union_unnamed_2),\n    \
             unnamed_1: struct_unnamed_3 = @import(\"std\").mem.zeroes(struct_unnamed_3),\n};\n",
            "pub const union_un = extern union {\n    i: c_int,\n    d: f64,\n};\n",
            "pub const named = struct_named;\npub const outer = struct_outer;\n\
             pub const anonm = struct_anonm;\npub const un = union_un;\n",
        ],
    );
    assert!(
        !out.contains("pub const inner ="),
        "a tag first named in a body is not aliased"
    );
}

#[test]
fn bit_fields_and_incomplete_records_are_opaque() {
    let out = translate(
        "struct bits { int a : 3; int b : 5; };\nstruct fwd;\nstruct fwd *get_fwd(void);\n\
         typedef struct fwd fwd_t;\nvoid takes(fwd_t *p, int n);\n",
    );
    has(
        &out,
        &[
            "// t.h:1:19: warning: struct demoted to opaque type - has bitfield\n\
             pub const struct_bits = opaque {};\n",
            "pub const struct_fwd = opaque {\n    pub const takes = __root.takes;\n};\n\
             pub extern fn get_fwd() ?*struct_fwd;\npub const fwd_t = struct_fwd;\n\
             pub extern fn takes(p: ?*fwd_t, n: c_int) void;\n",
        ],
    );
}

#[test]
fn flexible_array_members_have_an_accessor() {
    let out = translate("struct flex { int n; int data[]; };\n");
    has(
        &out,
        &[
            "pub const struct_flex = extern struct {\n    n: c_int = 0,\n    \
           _data: [0]c_int = @import(\"std\").mem.zeroes([0]c_int),\n    \
           pub fn data(_self: anytype) __helpers.FlexibleArrayType(@TypeOf(_self), \
           @typeInfo(@TypeOf(_self.*._data)).array.child) {\n        \
           return @ptrCast(@alignCast(&_self.*._data));\n    }\n};\n",
        ],
    );
}

#[test]
fn pointers_arrays_and_function_types() {
    let out = translate(
        "union un { int i; };\n\
         void takes(union un *u, const char *s, char *const *v, volatile int *vi);\n\
         extern const int cval;\nextern int arr[4];\nextern int unk[];\nextern int mat[2][3];\n\
         typedef int (*fp)(int x, int y);\ntypedef void fnt(int);\nfnt *getfn(void);\n\
         int (*retfp(int a))(double);\n\
         struct cb { void (*f)(void *); int (*g)(struct cb *self, long); fp h; };\n\
         _Noreturn void die(int);\nvoid vfn();\nint restr(int *restrict p);\n",
    );
    has(
        &out,
        &[
            "pub extern fn takes(u: [*c]union_un, s: [*c]const u8, v: [*c]const [*c]u8, \
             vi: [*c]volatile c_int) void;\n",
            "pub extern const cval: c_int;\npub extern var arr: [4]c_int;\n\
             pub const unk: [*c]c_int = @extern([*c]c_int, .{\n    .name = \"unk\",\n});\n\
             pub extern var mat: [2][3]c_int;\n",
            "pub const fp = ?*const fn (x: c_int, y: c_int) callconv(.c) c_int;\n\
             pub const fnt = fn (c_int) callconv(.c) void;\n\
             pub extern fn getfn() ?*const fnt;\n\
             pub extern fn retfp(a: c_int) ?*const fn (f64) callconv(.c) c_int;\n",
            "pub const struct_cb = extern struct {\n    \
             f: ?*const fn (?*anyopaque) callconv(.c) void = null,\n    \
             g: ?*const fn (self: [*c]struct_cb, c_long) callconv(.c) c_int = null,\n    \
             h: fp = null,\n};\n",
            "pub extern fn die(c_int) noreturn;\npub extern fn vfn(...) void;\n\
             pub extern fn restr(noalias p: [*c]c_int) c_int;\n",
        ],
    );
}

#[test]
fn function_types_keep_their_parameters_names_and_typedefs() {
    let out = translate_for(
        Target::MacOSAarch64,
        "typedef long long fpos_t;\n\
         int funopen(int (*readfn)(void *, char *, int __n), \
         fpos_t (*seekfn)(void *, fpos_t, int));\n\
         typedef __builtin_va_list my_va;\nvoid takes_va(my_va ap);\n\
         struct cbs { void (*on)(fpos_t at, int (*inner)(char c)); };\n",
    );
    has(
        &out,
        &["pub const fpos_t = c_longlong;\n\
           pub extern fn funopen(readfn: ?*const fn (?*anyopaque, [*c]u8, __n: c_int) \
           callconv(.c) c_int, seekfn: ?*const fn (?*anyopaque, fpos_t, c_int) callconv(.c) \
           fpos_t) c_int;\npub const __builtin_va_list = [*c]u8;\n\
           pub const my_va = __builtin_va_list;\npub extern fn takes_va(ap: my_va) void;\n\
           pub const struct_cbs = extern struct {\n    \
           on: ?*const fn (at: fpos_t, inner: ?*const fn (c: u8) callconv(.c) c_int) \
           callconv(.c) void = null,\n};\n"],
    );
}

#[test]
fn names_zig_reserves_are_quoted() {
    let out = translate(
        "typedef unsigned int uint32_t;\ntypedef uint32_t u32;\n\
         typedef unsigned long size_t;\nsize_t sz(size_t a);\nint type;\nvoid opaque(void);\n",
    );
    has(
        &out,
        &[
            "pub const @\"u32\" = u32;\npub extern fn sz(a: usize) usize;\n\
             pub export var @\"type\": c_int = 0;\npub extern fn @\"opaque\"() void;\n",
        ],
    );
    assert!(
        !out.contains("pub const uint32_t"),
        "a fixed-width typedef is Zig's own type"
    );
}

#[test]
fn alignment_the_natural_layout_does_not_give_is_spelled() {
    let out = translate(
        "struct al { char c; int x __attribute__((aligned(8))); };\n\
         struct __attribute__((packed)) pk { char c; int x; };\n",
    );
    has(
        &out,
        &[
            "pub const struct_al = extern struct {\n    c: u8 align(8) = 0,\n    \
             x: c_int align(8) = 0,\n};\n",
            "pub const struct_pk = extern struct {\n    c: u8 align(1) = 0,\n    \
             x: c_int align(1) = 0,\n};\n",
        ],
    );
}

#[test]
fn object_like_macros_are_constants() {
    let out = translate(
        "int counter;\n#define ANSWER 42\n#define BIGHEX 0x80000000\n#define NAME \"badc\"\n\
         #define NEG (-5)\n#define FLT 1.5f\n#define SHIFTED (1u << 3)\n\
         #define CAST ((unsigned long)-1)\n#define CMP (1 > 2)\n#define DIVIDED (6 / 2)\n\
         #define MISSING undefined_thing\n#define TERN (1 ? 2 : 3)\n#define CH 'a'\n\
         #define RUNTIME counter\n#define BLANK\n",
    );
    has(
        &out,
        &[
            "pub const ANSWER = @as(c_int, 42);\n",
            "pub const BIGHEX = __helpers.promoteIntLiteral(c_int, 0x80000000, .hex);\n",
            "pub const NAME = \"badc\";\n",
            "pub const NEG = -@as(c_int, 5);\n",
            "pub const FLT = @as(f32, 1.5);\n",
            "pub const SHIFTED = @as(c_uint, 1) << @as(c_int, 3);\n",
            "pub const CAST = __helpers.cast(c_ulong, -@as(c_int, 1));\n",
            "pub const CMP = @as(c_int, 1) > @as(c_int, 2);\n",
            "pub const DIVIDED = __helpers.div(@as(c_int, 6), @as(c_int, 2));\n",
            "pub const MISSING = @compileError(\"unable to translate macro: undefined identifier \
             `undefined_thing`\");\n// t.h:11:9\n",
            "pub const TERN = if (__helpers.cast(bool, @as(c_int, 1))) @as(c_int, 2) else \
             @as(c_int, 3);\n",
            "pub const CH = 'a';\n",
            "\n// t.h:14:9: warning: macro 'RUNTIME' contains a runtime value, translated to \
             function\npub inline fn RUNTIME() @TypeOf(counter) {\n    return counter;\n}\n",
            "pub const BLANK = \"\";\n",
        ],
    );
}

/// A function-like macro is an inline function of `anytype` parameters, a
/// parameter renamed where it would shadow a file-scope name; the shapes
/// `__helpers` implements bind to it, and the rest fail as upstream's do.
#[test]
fn function_like_macros_are_inline_functions() {
    let out = translate(
        "int g;\nstruct pt { int x, y; };\n#define ADD(a, b) ((a) + (b))\n#define EMPTY(x)\n\
         #define MEMBER(p, m) ((p)->m)\n#define U32(x) (x ## U)\n#define MYCAST(T, v) (T)(v)\n\
         #define DISC(x) ((void)(x))\n#define VA(...) g(__VA_ARGS__)\n#define COMMA(a, b) (a, b)\n\
         #define GLOBP(g) (g + 1)\n#define TAGARG(x) sizeof(struct x)\n#define TOINT(v) ((int)(v))\n\
         #define MKPT(a, b) ((struct pt){ (a), (b) })\n#define STR(x) #x\n\
         #define Z1(v) ((struct pt){ .x = (v) })\n",
    );
    has(
        &out,
        &[
            "pub inline fn ADD(a: anytype, b: anytype) @TypeOf(a + b) {\n    _ = &a;\n    \
             _ = &b;\n    return a + b;\n}\n",
            "pub inline fn EMPTY(x: anytype) void {\n    _ = &x;\n    return;\n}\n",
            "pub inline fn MEMBER(p: anytype, m: anytype) @TypeOf(@field(p, m)) {\n",
            "pub const U32 = __helpers.U_SUFFIX;\npub const MYCAST = __helpers.CAST_OR_CALL;\n\
             pub const DISC = __helpers.DISCARD;\n",
            "pub const VA = @compileError(\"unable to translate C expr: unexpected token \
             '__VA_ARGS__'\");\n// t.h:9:9\n",
            "    return blk_1: {\n        _ = &a;\n        break :blk_1 b;\n    };\n",
            "pub inline fn GLOBP(g_1: anytype) @TypeOf(g_1 + @as(c_int, 1)) {\n",
            "pub const TAGARG = @compileError(\"unable to translate macro: untranslatable usage of \
             arg `x`\");\n",
            "pub inline fn TOINT(v: anytype) c_int {\n    _ = &v;\n    \
             return __helpers.cast(c_int, v);\n}\n",
            "pub inline fn MKPT(a: anytype, b: anytype) struct_pt {\n    _ = &a;\n    _ = &b;\n    \
             return @import(\"std\").mem.zeroInit(struct_pt, .{ a, b });\n}\n",
            "pub const STR = @compileError(\"unable to translate C expr: unexpected token ''\");\n",
            "    return @import(\"std\").mem.zeroInit(struct_pt, .{\n        .x = v,\n    });\n",
        ],
    );
}

#[test]
fn function_definitions_translate_their_bodies() {
    let out = translate(
        "typedef unsigned short uint16_t;\ntypedef uint16_t Mode;\nstruct pt { int x; int y; };\n\
         int ext(int a, long b);\nvoid sink(int v);\n\
         static inline _Bool mode_ansi(Mode mode) { return (mode >> 15) != 0; }\n\
         static inline int sum_to(int n) { int s = 0; for (int i = 0; i < n; i++) s += i; \
         return s; }\n\
         static inline unsigned wrap_add(unsigned a, unsigned b) { return a + b - 1u; }\n\
         static inline int sdiv(int a, int b) { return a / b + a % b; }\n\
         static inline int getx(const struct pt *p) { return p->x + p->y; }\n\
         static inline int loop(int n) { int k = 0; while (n > 0) { n--; if (n == 3) continue; \
         k++; } do { k += 2; } while (k < 10); return k; }\n\
         static inline void call_it(int v) { sink(v); (void)ext(v, 2); }\n\
         static inline int postinc(int x) { int y = x++; return y + x; }\n\
         static inline unsigned char uc(unsigned char c) { c += 1; return c; }\n\
         static inline int shadow(int ext) { return ext; }\n\
         int defined_here(const int a) { return a; }\n\
         static int jump(int a) { if (a) goto out; a = 1; out: return a; }\n",
    );
    has(
        &out,
        &[
            "pub fn mode_ansi(arg_mode: Mode) callconv(.c) bool {\n    var mode = arg_mode;\n    \
             _ = &mode;\n    \
             return (@as(c_int, mode) >> @intCast(@as(c_int, 15))) != @as(c_int, 0);\n}\n",
            "pub fn sum_to(arg_n: c_int) callconv(.c) c_int {\n    var n = arg_n;\n    _ = &n;\n    \
             var s: c_int = 0;\n    _ = &s;\n    {\n        var i: c_int = 0;\n        _ = &i;\n        \
             while (i < n) : (i += 1) {\n            s += i;\n        }\n    }\n    return s;\n}\n",
            "    return (a +% b) -% @as(c_uint, 1);\n}\n",
            "    return @divTrunc(a, b) + __helpers.signedRemainder(a, b);\n}\n",
            "pub fn getx(arg_p: [*c]const struct_pt) callconv(.c) c_int {\n    var p = arg_p;\n    \
             _ = &p;\n    return p.*.x + p.*.y;\n}\n",
            "    var k: c_int = 0;\n    _ = &k;\n    while (n > @as(c_int, 0)) {\n        n -= 1;\n        \
             if (n == @as(c_int, 3)) continue;\n        k += 1;\n    }\n    while (true) {\n        \
             k += 2;\n        if (!(k < @as(c_int, 10))) break;\n    }\n    return k;\n}\n",
            "    sink(v);\n    _ = ext(v, 2);\n}\n",
            "    var y: c_int = blk: {\n        const ref = &x;\n        const tmp = ref.*;\n        \
             ref.* += 1;\n        break :blk tmp;\n    };\n    _ = &y;\n    return y + x;\n}\n",
            "    {\n        const ref = &c;\n        \
             ref.* = @bitCast(@as(i8, @truncate(@as(c_int, ref.*) + @as(c_int, 1))));\n    }\n    \
             return c;\n}\n",
            "pub fn shadow(arg_ext_1: c_int) callconv(.c) c_int {\n    var ext_1 = arg_ext_1;\n    \
             _ = &ext_1;\n    return ext_1;\n}\n",
            "pub export fn defined_here(a: c_int) c_int {\n    _ = &a;\n    return a;\n}\n",
            "warning: unable to translate function, demoted to extern\n\
             pub extern fn jump(arg_a: c_int) callconv(.c) c_int;\n",
        ],
    );
}

/// A parenthesized constant is an expression, not a literal (C17 6.5.1p5):
/// Aro keeps no value for it where it is converted (Result.saveValue), so
/// the conversion is written out, and a coerced one keeps its type
/// (Translator.transExprCoercing).
#[test]
fn a_parenthesized_constant_is_not_a_literal() {
    let out = translate(
        "#define SH(n) (1u << (n))\nstatic int g1 = (3);\n\
         static inline int f(int v) { return v + 1; }\n\
         static inline int k(unsigned u) { unsigned a = (3); long b = (-1); int y = (5); \
         y += (7); if (u == SH(2)) return f((8)) + a + (int)b + y; return (0); }\n",
    );
    has(
        &out,
        &[
            "pub var g1: c_int = @as(c_int, 3);\n",
            "    var a: c_uint = @bitCast(@as(c_int, @as(c_int, 3)));\n    _ = &a;\n    \
             var b: c_long = -@as(c_int, 1);\n    _ = &b;\n    var y: c_int = @as(c_int, 5);\n    \
             _ = &y;\n    y += @as(c_int, 7);\n    \
             if (u == (@as(c_uint, 1) << @intCast(@as(c_uint, @bitCast(@as(c_int, @as(c_int, 2))))))) \
             return @bitCast(@as(c_uint, @truncate(((@as(c_uint, @bitCast(@as(c_int, f(@as(c_int, 8))))) +% a) \
             +% @as(c_uint, @bitCast(@as(c_int, @as(c_int, @truncate(b)))))) +% \
             @as(c_uint, @bitCast(@as(c_int, y))))));\n    return @as(c_int, 0);\n}\n",
        ],
    );
}

/// A signed subscript is converted through `isize` unless Aro knows its
/// value and the value is not negative: an integer constant expression
/// (C17 6.6p6) is indexed as written (Translator.transArrayAccess).
#[test]
fn a_subscript_of_a_known_nonnegative_value_is_not_converted() {
    let out = translate(
        "enum E { EA, EB = 5 };\nstatic int arr[8];\n\
         static inline int k(int *p) { return arr[EB - 1] + p[2 - 1] + p[1 - 2] + \
         arr[(int)2u] + arr[1 ? 2 : 3] + arr['b' - 'a'] + arr[7 / 2] + arr[~-4]; }\n",
    );
    has(
        &out,
        &[
            "    return ((((((arr[EB - @as(c_int, 1)] + p[@as(c_int, 2) - @as(c_int, 1)]) + \
           p[@bitCast(@as(isize, @intCast(@as(c_int, 1) - @as(c_int, 2))))]) + \
           arr[@as(c_int, @bitCast(@as(c_uint, @truncate(@as(c_uint, 2)))))]) + \
           arr[if (true) @as(c_int, 2) else @as(c_int, 3)]) + \
           arr[@as(c_int, 'b') - @as(c_int, 'a')]) + arr[@divTrunc(@as(c_int, 7), @as(c_int, 2))]) + \
           arr[~-@as(c_int, 4)];\n}\n",
        ],
    );
}

#[test]
fn function_bodies_translate_pointer_and_floating_operations() {
    let out = translate(
        "struct U { unsigned long long ull; unsigned ul[2]; };\n\
         struct F { int n; int data[]; };\n\
         static inline unsigned idx(unsigned *p, int i, long j) { return p[i] + p[j] + p[2]; }\n\
         static inline int *padd(int *p, int i) { return p + i; }\n\
         static inline unsigned short rd(const volatile void *base, unsigned long off) \
         { return *(volatile unsigned short *)((unsigned long)base + off); }\n\
         static inline unsigned arr(struct U *u) { return u->ul[1]; }\n\
         static inline long pdiff(int *a, int *b) { return a - b; }\n\
         static inline int flex(struct F *f, int i) { return f->data[i]; }\n\
         static inline int nonnull(int *p) { return p ? *p : -1; }\n\
         static inline unsigned bits(unsigned x) { return __builtin_bswap32(x) + __builtin_clz(x); }\n\
         static inline double fadd(double a, float b) { return a + b * 2.0f; }\n\
         static inline int f2i(double a, int n) { double t = -a; t *= n; \
         return (int)t + (a < 0.5); }\n\
         static inline double sq(double a) { return __builtin_sqrt(a) + __builtin_fabs(a); }\n",
    );
    has(
        &out,
        &[
            "    return (p[@bitCast(@as(isize, @intCast(i)))] +% p[@bitCast(@as(isize, @intCast(j)))]) \
             +% p[@as(c_int, 2)];\n}\n",
            "    return p + @as(usize, @bitCast(@as(isize, @intCast(i))));\n}\n",
            "    return @as([*c]volatile c_ushort, \
             @ptrFromInt(@as(c_ulong, @intCast(@intFromPtr(base))) +% off)).*;\n}\n",
            "    return u.*.ul[@as(c_int, 1)];\n}\n",
            "    return @divExact(@as(c_long, @bitCast(@intFromPtr(a) -% @intFromPtr(b))), \
             @sizeOf(c_int));\n}\n",
            "    return f.*.data()[@bitCast(@as(isize, @intCast(i)))];\n}\n",
            "    return if (p != null) p.* else -@as(c_int, 1);\n}\n",
            "    return @byteSwap(@as(c_uint, x)) +% @as(c_uint, @bitCast(@as(c_int, __builtin.clz(x))));\n",
            "    return a + @as(f64, @floatCast(b * @as(f32, 2.0)));\n}\n",
            "    var t: f64 = -a;\n    _ = &t;\n    t *= @floatFromInt(n);\n    \
             return @as(c_int, @intFromFloat(t)) + @intFromBool(a < @as(f64, 0.5));\n}\n",
            "    return @sqrt(@as(f64, a)) + @abs(@as(f64, a));\n}\n",
        ],
    );
}

/// An unsigned literal keeps its value where it does not fit `long long`
/// (C17 6.4.4.1p5).
#[test]
fn unsigned_literals_keep_their_value_past_the_signed_range() {
    let out = translate(
        "static inline unsigned long long top(void) { return 0x8000000000000000ULL; }\n\
         static inline unsigned long long hi(unsigned long long u) \
         { return u & 0x8000000000000000ULL; }\n\
         static inline unsigned all(void) { return 0xffffffffu; }\n\
         static inline long long neg(void) { return -9223372036854775807LL; }\n",
    );
    has(
        &out,
        &[
            "pub fn top() callconv(.c) c_ulonglong {\n    return 9223372036854775808;\n}\n",
            "    return u & @as(c_ulonglong, 9223372036854775808);\n}\n",
            "pub fn all() callconv(.c) c_uint {\n    return 4294967295;\n}\n",
            "    return -@as(c_longlong, 9223372036854775807);\n}\n",
        ],
    );
}

/// A tag a body defines is declared where it is defined, and a local is
/// spelled with its typedef and bounds, its brace initializer naming every
/// member of a struct and the one given of a union (C17 6.7.9p21).
#[test]
fn bodies_declare_their_tags_and_spell_their_locals() {
    let out = translate(
        "typedef unsigned int myu;\nstruct G { int a; double b; char *p; };\n\
         static inline unsigned long long swap(unsigned long long d) {\n\
         union { unsigned long long ull; unsigned int ul[2]; } u;\n\
         u.ul[0] = (unsigned int)d;\nreturn u.ull;\n}\n\
         static inline int pt(int a) {\nstruct P { int x, y; } p = { a }, q = p;\n\
         struct P *r = &q;\nreturn r->x + p.y;\n}\n\
         static inline int zeroed(myu n) {\nstruct G z = {0};\n\
         union { int i; float f; } u = { .f = 1.0f };\nmyu m = n;\nint buf[3];\n\
         buf[0] = u.i + (int)m;\nreturn z.a + buf[0];\n}\n\
         static inline int en(void) {\nenum E { EA, EB } e = EB;\nreturn 0;\n}\n",
    );
    has(
        &out,
        &[
            "    const union_unnamed_1 = extern union {\n        ull: c_ulonglong,\n        \
             ul: [2]c_uint,\n    };\n    _ = &union_unnamed_1;\n    \
             var u: union_unnamed_1 = undefined;\n    _ = &u;\n    \
             u.ul[@as(c_int, 0)] = @truncate(d);\n    return u.ull;\n}\n",
            "    const struct_P = extern struct {\n        x: c_int = 0,\n        y: c_int = 0,\n    \
             };\n    _ = &struct_P;\n    var p: struct_P = struct_P{\n        .x = a,\n        \
             .y = 0,\n    };\n    _ = &p;\n    var q: struct_P = p;\n    _ = &q;\n    \
             var r: [*c]struct_P = &q;\n    _ = &r;\n    return r.*.x + p.y;\n}\n",
            "    var z: struct_G = struct_G{\n        .a = 0,\n        .b = 0,\n        .p = null,\n    \
             };\n    _ = &z;\n    const union_unnamed_2 = extern union {\n        i: c_int,\n        \
             f: f32,\n    };\n    _ = &union_unnamed_2;\n    \
             var u: union_unnamed_2 = union_unnamed_2{\n        .f = 1.0,\n    };\n    _ = &u;\n    \
             var m: myu = n;\n    _ = &m;\n    var buf: [3]c_int = undefined;\n    _ = &buf;\n",
            "    const EA: c_int = 0;\n    _ = &EA;\n    const EB: c_int = 1;\n    _ = &EB;\n    \
             const enum_E = c_uint;\n    _ = &enum_E;\n    var e: enum_E = ",
        ],
    );
}

fn translate_aro(target: Target, args: crate::c5::aro::Args, src: &str) -> String {
    let opts = CompileOptions::default()
        .with_no_entry_point(true)
        .with_zig_translate(true)
        .with_aro_args(args)
        .with_source_label("t.h");
    let program = Compiler::with_options(src.to_string(), target, opts)
        .compile()
        .expect("compiles");
    program.zig_translation
}

/// The `#if` verdicts `src` reaches, as the names of the `int` objects
/// it declares.
fn verdicts(target: Target, src: &str) -> String {
    let out = translate_for(target, src);
    let objects = out
        .lines()
        .filter_map(|l| l.strip_prefix("pub export var "));
    objects
        .map(|l| l.split(':').next().unwrap_or(l))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn predefines_are_aros_in_its_order() {
    let out = translate_for(Target::MacOSAarch64, "");
    has(
        &out,
        &[
            "pub const __helpers = @import(\"std\").zig.c_translation.helpers;\n\
             pub const __VERSION__ = \"Aro aro-zig\";\npub const __Aro__ = \"\";\n",
            "pub const __GNUC__ = @as(c_int, 4);\npub const __GNUC_MINOR__ = @as(c_int, 2);\n",
            "pub const TARGET_OS_MAC = @as(c_int, 1);\n",
            "pub const __ENVIRONMENT_MAC_OS_X_VERSION_MIN_REQUIRED__ = \
             __helpers.promoteIntLiteral(c_int, 150000, .decimal);\n",
            "pub const __nonnull = @compileError(\"unable to translate C expr: unexpected token '_Nonnull'\");\n\
             // <builtin>:96:9\n",
            "pub const __SIZEOF_LONG_DOUBLE__ = @as(c_int, 8);\n",
            "pub const __INT64_TYPE__ = c_longlong;\n",
            "pub const __BLOCKS__ = @as(c_int, 1);\n",
        ],
    );
    let out = translate_for(Target::LinuxX64, "");
    has(
        &out,
        &[
            "pub const __GNUC__ = @as(c_int, 7);\npub const __GNUC_MINOR__ = @as(c_int, 1);\n",
            "pub const linux = @as(c_int, 1);\npub const __linux = @as(c_int, 1);\n",
            "pub const __SIZEOF_LONG_DOUBLE__ = @as(c_int, 10);\n",
            "pub const __INT64_TYPE__ = c_long;\n",
            "pub const __SIZEOF_FLOAT128__ = @as(c_int, 16);\n",
        ],
    );
    for name in [
        "TARGET_OS_MAC",
        "__BLOCKS__",
        "__pic__",
        "__GLIBC_MINOR__",
        "__OPTIMIZE__",
    ] {
        assert!(
            !out.contains(&format!("pub const {name} ")),
            "{name} in:\n{out}"
        );
    }
}

#[test]
fn translate_c_adds_the_mode_and_c_library_macros_last() {
    use crate::c5::aro::{Args, Mode};
    let args = Args {
        mode: Mode::ReleaseSmall,
        link_libc: true,
        iso: false,
    };
    let out = translate_aro(Target::LinuxX64, args, "");
    has(
        &out,
        &[
            "pub const __OPTIMIZE__ = @as(c_int, 1);\npub const __OPTIMIZE_SIZE__ = @as(c_int, 1);\n",
            "pub const NDEBUG = @as(c_int, 1);\npub const __GLIBC_MINOR__ = @as(c_int, 31);\n",
        ],
    );
    let args = Args {
        mode: Mode::ReleaseSafe,
        ..args
    };
    let out = translate_aro(Target::WindowsX64, args, "");
    has(
        &out,
        &["pub const _FORTIFY_SOURCE = @as(c_int, 2);\n\
           pub const __MSVCRT_VERSION__ = @as(c_int, 0xE00);\n\
           pub const _WIN32_WINNT = @as(c_int, 0x0a00);\npub const __CRT__NO_INLINE = @as(c_int, 1);\n"],
    );
}

#[test]
fn feature_checks_answer_as_aro() {
    let probes = "#if __has_feature(nullability) && __has_feature(__attribute_availability__)\nint feature;\n#endif\n\
         #if __has_extension(define_target_os_macros)\nint target_os_macros;\n#endif\n\
         #if __has_c_attribute(nodiscard) == 202003L && __has_c_attribute(gnu::__always_inline__)\nint c_attribute;\n#endif\n\
         #if __has_attribute(availability) && !__has_attribute(naked) && __has_attribute(dllimport)\nint attribute;\n#endif\n\
         #if __has_builtin(__builtin_expect) && !__has_builtin(__builtin_strnlen)\nint builtin;\n#endif\n\
         #ifdef __is_target_os\n#if __has_builtin(__is_target_os) && __is_target_os(ios) && __is_target_arch(arm64)\n\
         int target;\n#endif\n#endif\n\
         #if __has_warning(\"-Wall\") && !__has_warning(\"-Wnaked\") && !__has_declspec_attribute(dllimport)\nint warning;\n#endif\n\
         #if __is_identifier(bool) && !__is_identifier(_Nullable) && defined(__has_c_attribute)\nint identifier;\n#endif\n";
    assert_eq!(
        verdicts(Target::MacOSAarch64, probes),
        "feature target_os_macros c_attribute attribute builtin target warning identifier"
    );
    assert_eq!(
        verdicts(Target::LinuxX64, probes),
        "feature c_attribute attribute builtin warning identifier"
    );
}

#[test]
fn nullability_qualifiers_qualify_nothing() {
    let out = translate_for(
        Target::MacOSAarch64,
        "int *_Nullable f(int *_Nonnull p, int *_Null_unspecified q, int *_Nullable_result r);\n",
    );
    has(
        &out,
        &["pub extern fn f(p: [*c]c_int, q: [*c]c_int, r: [*c]c_int) [*c]c_int;\n"],
    );
}

// TODO(#2858): Zig's warning on the type itself, at the parameter.
#[test]
fn block_pointers_are_unsupported_types_on_darwin() {
    let src = "void qsort_b(void *base, int (^ _Nonnull compar)(const void *, const void *));\n\
               typedef void (^blk_t)(int);\nstruct S { void (^cb)(void); int x; };\n\
               int atexit_b(void (^)(void));\n";
    let out = translate_for(Target::MacOSAarch64, src);
    has(
        &out,
        &[
            "pub const qsort_b = @compileError(\"unable to resolve prototype of function\");\n",
            "pub const blk_t = @compileError(\"unable to resolve typedef child type\");\n",
            "// t.h:3:19: warning: struct demoted to opaque type - unable to translate type of field cb\n\
             pub const struct_S = opaque {};\n",
            "pub const atexit_b = @compileError(\"unable to resolve prototype of function\");\n",
        ],
    );
}

/// Aro declares `__int128_t`, `__uint128_t` and `__builtin_va_list` as
/// typedefs, translated where a declaration first names one.
#[test]
fn implicit_typedefs_are_named_where_spelled() {
    let src = "__int128_t a;\n__uint128_t b;\n__builtin_va_list c;\n\
               typedef __builtin_va_list my_va;\nvoid f(my_va x);\nvoid g(__builtin_va_list y);\n\
               struct T { __uint128_t q; __builtin_va_list v; };\ntypedef __uint128_t u128_t;\n\
               unsigned __int128 d;\n";
    let out = translate_for(Target::LinuxX64, src);
    has(
        &out,
        &[
            "pub const __int128_t = i128;\npub export var a: __int128_t = 0;\n\
           pub const __uint128_t = u128;\npub export var b: __uint128_t = 0;\n\
           pub const struct___va_list_tag_1 = extern struct {\n    unnamed_0: c_uint = 0,\n\
           \x20   unnamed_1: c_uint = 0,\n    unnamed_2: ?*anyopaque = null,\n\
           \x20   unnamed_3: ?*anyopaque = null,\n    pub const f = __root.f;\n\
           \x20   pub const g = __root.g;\n};\n\
           pub const __builtin_va_list = [1]struct___va_list_tag_1;\n\
           pub export var c: __builtin_va_list = @import(\"std\").mem.zeroes(__builtin_va_list);\n\
           pub const my_va = __builtin_va_list;\n\
           pub extern fn f(x: [*c]struct___va_list_tag_1) void;\n\
           pub extern fn g(y: [*c]struct___va_list_tag_1) void;\n\
           pub const struct_T = extern struct {\n    q: __uint128_t = 0,\n\
           \x20   v: __builtin_va_list = @import(\"std\").mem.zeroes(__builtin_va_list),\n};\n\
           pub const u128_t = __uint128_t;\npub export var d: u128 = 0;\n",
        ],
    );
    has(
        &translate_for(Target::LinuxAarch64, src),
        &[
            "pub const __builtin_va_list = struct___va_list_1;\n",
            "pub extern fn f(x: my_va) void;\npub extern fn g(y: __builtin_va_list) void;\n",
        ],
    );
    let out = translate_for(Target::MacOSAarch64, src);
    has(
        &out,
        &[
            "pub const __builtin_va_list = [*c]u8;\npub export var c: __builtin_va_list = null;\n\
           pub const my_va = __builtin_va_list;\npub extern fn f(x: my_va) void;\n\
           pub extern fn g(y: __builtin_va_list) void;\n",
        ],
    );
}

/// `==` and `!=` compare their operands in the common type (C17 6.5.9p4),
/// whatever form the comparison takes in the generated code.
#[test]
fn mixed_signedness_equality_compares_in_the_common_type() {
    let out = translate(
        "static inline int eq(unsigned x, int y) { if (x == 0) return 1; return x != y; }\n\
         static inline int ne(unsigned short s, long l) { return (unsigned)s == l; }\n",
    );
    has(
        &out,
        &[
            "    if (x == @as(c_uint, 0)) return 1;\n",
            "    return @intFromBool(x != @as(c_uint, @bitCast(@as(c_int, y))));\n",
            "    return @intFromBool(@as(c_long, @as(c_uint, s)) == l);\n",
        ],
    );
}

/// A declaration is located at its name, and a weak definition is not
/// exported, its linkage reported as Zig cannot spell it.
#[test]
fn declarations_are_located_at_their_names_and_weak_ones_not_exported() {
    let out = translate(
        "// lead\n\nint v __attribute__((weak));\n\
         __attribute__((weak)) int wf(int a) { return a; }\n\
         static inline int\nf(int a, ...) { return a; }\n",
    );
    has(
        &out,
        &[
            "// t.h:3:5: warning: TODO weak linkage ignored\npub var v: c_int = 0;\n",
            "// t.h:4:27: warning: TODO weak linkage ignored\n\
             pub fn wf(arg_a: c_int) callconv(.c) c_int {\n",
            "// t.h:6:1: warning: TODO unable to translate variadic function, demoted to extern\n\
             pub extern fn f(a: c_int, ...) c_int;\n",
        ],
    );
}

/// An enumeration constant is written by its name, and a character
/// constant as a character literal (C17 6.4.4.3, 6.4.4.4).
#[test]
fn enumeration_and_character_constants_keep_their_spelling() {
    let out = translate(
        "enum E { EA, EB = 5 };\n\
         static inline int f(int c) { enum L { LA, LB } l = LB; if (c == '\\n') return EA; \
         if (c == 'a') return LB; return c > 0 ? 'x' : EB; }\n\
         static inline char g(void) { return 'q'; }\n\
         static inline unsigned w(void) { return L'w'; }\n\
         static inline int m(void) { return 'ab' + '\\''; }\n\
         static inline enum E k(void) { return EB; }\n",
    );
    has(
        &out,
        &[
            "    var l: enum_L = LB;\n    _ = &l;\n    \
             if (c == @as(c_int, '\\n')) return EA;\n    \
             if (c == @as(c_int, 'a')) return LB;\n    \
             return if (c > @as(c_int, 0)) @as(c_int, 'x') else EB;\n}\n",
            "pub fn g() callconv(.c) u8 {\n    return 'q';\n}\n",
            "pub fn w() callconv(.c) c_uint {\n    return '\\u{77}';\n}\n",
            "    return @as(c_int, 24930) + @as(c_int, '\\'');\n",
            "pub fn k() callconv(.c) enum_E {\n    return EB;\n}\n",
        ],
    );
}

/// A cast names its type as written, a typedef included, and `!x` is the
/// negation of `x` as a condition (C17 6.5.4, 6.5.3.3p5).
#[test]
fn casts_keep_their_typedef_and_logical_not_its_operator() {
    let out = translate(
        "typedef unsigned int u32_t;\ntypedef int *ip_t;\n\
         static inline u32_t f(int x, long l, int *p) { u32_t a = (u32_t)x; ip_t q = (ip_t)p; \
         u32_t *r = (u32_t *)p; if (!x) return !p; \
         return a + (u32_t)l + (unsigned)*q + *r; }\n\
         static inline int n(long l) { return !!l; }\n",
    );
    has(
        &out,
        &[
            "    var a: u32_t = @bitCast(@as(c_int, x));\n    _ = &a;\n    \
             var q: ip_t = p;\n    _ = &q;\n    \
             var r: [*c]u32_t = @ptrCast(@alignCast(p));\n    _ = &r;\n    \
             if (!(x != 0)) return @bitCast(@as(c_int, @intFromBool(!(p != null))));\n    \
             return ((a +% @as(u32_t, @bitCast(@as(c_int, @truncate(l))))) +% \
             @as(c_uint, @bitCast(@as(c_int, q.*)))) +% r.*;\n}\n",
            "    return @intFromBool(!!(l != 0));\n}\n",
        ],
    );
}

/// An empty compound or null statement is `{}` where it is a body, and no
/// statement where it is a block item (C17 6.8.2, 6.8.3).
#[test]
fn empty_blocks_are_written_empty_and_dropped_as_items() {
    let out = translate(
        "static inline void e(void) {}\n\
         static inline void e2(int x) { if (x) {} else { ; } { } while (x) {} }\n\
         static inline void e4(int x) { do {} while (x); for (;;) { {} break; } \
         if (x) ; else x++; do { {} } while (x); }\n",
    );
    has(
        &out,
        &[
            "pub fn e() callconv(.c) void {}\n",
            "    if (x != 0) {} else {}\n    while (x != 0) {}\n}\n",
            "    while (true) {\n        if (!(x != 0)) break;\n    }\n    \
             while (true) {\n        break;\n    }\n    \
             if (x != 0) {} else {\n        x += 1;\n    }\n    \
             while (true) {\n        if (!(x != 0)) break;\n    }\n}\n",
        ],
    );
}

/// A pointer cast that drops qualifiers nests its builtins in the order
/// `zig fmt` gives a chain of casts.
#[test]
fn pointer_casts_nest_in_zig_fmt_order() {
    let out = translate(
        "static inline char *d1(const char *p) { return (char *)p; }\n\
         static inline int *d2(const volatile long *p) { return (int *)p; }\n",
    );
    has(
        &out,
        &[
            "    return @ptrCast(@alignCast(@constCast(p)));\n",
            "    return @ptrCast(@alignCast(@constCast(@volatileCast(p))));\n",
        ],
    );
}

/// A block-scope function pointer is declared with its function type, and
/// a call through a pointer unwraps it (C17 6.5.2.2p1, 6.3.2.1p4).
#[test]
fn function_pointer_locals_are_typed_and_called_unwrapped() {
    let out = translate(
        "static int add1(int a) { return a + 1; }\n\
         typedef int (*op_t)(int);\n\
         static inline int fp(int x) { int (*f)(int) = add1; int (*g)(int) = &add1; f = g; \
         return f(x) + (*g)(x); }\n\
         static inline int fp2(op_t o, int x) { op_t p = o; return p ? p(x) : 0; }\n\
         static inline int fp4(op_t *pp, int x) { return (*pp)(x) + (**pp)(x); }\n",
    );
    has(
        &out,
        &[
            "    var f: ?*const fn (c_int) callconv(.c) c_int = add1;\n    _ = &f;\n    \
             var g: ?*const fn (c_int) callconv(.c) c_int = &add1;\n    _ = &g;\n    \
             f = g;\n    return f.?(x) + g.?(x);\n}\n",
            "    var p: op_t = o;\n    _ = &p;\n    \
             return if (p != null) p.?(x) else @as(c_int, 0);\n}\n",
            "    return pp.*.?(x) + pp.*.?(x);\n}\n",
        ],
    );
}

/// A cast of a function pointer to another pointer type is a pointer cast
/// that casts the function's `const` off, and a function designator is
/// cast by its address (C17 6.3.2.3p7-8).
#[test]
fn function_pointer_casts_are_pointer_casts() {
    let out = translate(
        "typedef int (*op_t)(int);\ntypedef long (*op2_t)(int);\n\
         static int add1(int a) { return a + 1; }\n\
         static inline void *c1(op_t o) { return (void *)o; }\n\
         static inline op_t c2(void *v) { return (op_t)v; }\n\
         static inline const void *c3(void) { return (const void *)add1; }\n\
         static inline op2_t c4(op_t o) { return (op2_t)o; }\n\
         static inline void *c9(op_t *pp) { return (void *)*pp; }\n",
    );
    has(
        &out,
        &[
            "pub fn c1(arg_o: op_t) callconv(.c) ?*anyopaque {\n    var o = arg_o;\n    \
             _ = &o;\n    return @ptrCast(@alignCast(@constCast(o)));\n}\n",
            "    return @ptrCast(@alignCast(v));\n",
            "    return @ptrCast(@alignCast(&add1));\n",
            "pub fn c4(arg_o: op_t) callconv(.c) op2_t {\n    var o = arg_o;\n    \
             _ = &o;\n    return @ptrCast(@alignCast(@constCast(o)));\n}\n",
            "    return @ptrCast(@alignCast(@constCast(pp.*)));\n",
        ],
    );
}

/// A GNU statement expression's value is a labeled block that breaks with
/// its last expression statement; an unused one is a block.
#[test]
fn statement_expressions_are_labeled_blocks() {
    let out = translate(
        "static inline int se(int x) { int y = ({ int t = x * 2; t + 1; }); ({ x++; }); \
         return y + ({ x; }); }\n",
    );
    has(
        &out,
        &[
            "    var y: c_int = blk: {\n        var t: c_int = x * @as(c_int, 2);\n        \
           _ = &t;\n        break :blk t + @as(c_int, 1);\n    };\n    _ = &y;\n    \
           {\n        x += 1;\n    }\n    return y + (blk: {\n        break :blk x;\n    });\n}\n",
        ],
    );
}

/// Aro ranks an enumerated type as signed, compares it with its integer
/// type as one type, and keeps it through promotion and arithmetic at
/// `int`'s rank or above (QualType.signedness, eql, promoteInt).
#[test]
fn enumerations_convert_as_aro_types_them() {
    let out = translate(
        "enum E { EA, EB = 5 };\nenum S { SN = -1, SP = 1 };\n\
         static inline int ec(enum E e, int i) { enum E f = (enum E)i; int j = (int)e; \
         unsigned k = e; return f == e ? j + (int)k : e < EB; }\n\
         static inline int ea(enum E e, enum S s, unsigned u, long l) { int a = e + 1; \
         unsigned b = e * u; long c = s - l; return a + (int)b + (int)c + (EB > e) + (s < SP); }\n",
    );
    has(
        &out,
        &[
            "    var f: enum_E = @bitCast(i);\n    _ = &f;\n    var j: c_int = @bitCast(e);\n    \
             _ = &j;\n    var k: c_uint = e;\n    _ = &k;\n    \
             return if (f == e) j + @as(c_int, @bitCast(@as(c_uint, @truncate(k)))) \
             else @intFromBool(e < @as(enum_E, EB));\n}\n",
            "    var a: c_int = @bitCast(e +% @as(enum_E, 1));\n    _ = &a;\n    \
             var b: c_uint = e *% u;\n    _ = &b;\n    var c: c_long = @as(c_long, s) - l;\n    \
             _ = &c;\n    return (((a + @as(c_int, @bitCast(@as(c_uint, @truncate(b))))) + \
             @as(c_int, @truncate(c))) + @intFromBool(EB > @as(c_int, @bitCast(e)))) + \
             @intFromBool(s < SP);\n}\n",
        ],
    );
    // Plain `char` ranks with the target's signedness.
    let out = translate_for(
        Target::LinuxX64,
        "static inline signed char ch(char c) { return (signed char)c; }\n",
    );
    has(&out, &["    return @bitCast(c);\n"]);
}

/// Integer arithmetic has the type Aro's usual arithmetic conversions give
/// its operands' types, a shift on an enumerated operand the type Aro's
/// promotion keeps, and a compound assignment computes in the conversions'
/// type. Aro converts no constant between an enumerated type and its
/// integer type (Result.castToInt).
#[test]
fn enumerated_operands_type_their_operations_as_aro_does() {
    let out = translate(
        "enum E { EA, EB = 5 };\nenum S { SN = -1, SP = 3 };\n\
         static inline int el(enum S s, enum E e) { \
         return (s < 5) + (s + 1) + (s >> 1) + (e >> 1) + (1 + e); }\n\
         static inline int ek(int x, enum E e, enum S s) { \
         x += e; e += x; s += 1; return e ? e : s; }\n",
    );
    has(
        &out,
        &[
            "    return (((@intFromBool(s < @as(c_int, 5)) + (s + @as(c_int, 1))) + \
             (s >> @intCast(@as(c_int, 1)))) + @as(c_int, @bitCast(e >> @intCast(@as(enum_E, 1))))) + \
             (@as(c_int, 1) + @as(c_int, @bitCast(e)));\n}\n",
            "    x += @bitCast(e);\n    e +%= @bitCast(x);\n    s += 1;\n    \
             return @bitCast(if (e != 0) e else @as(enum_E, @bitCast(s)));\n}\n",
        ],
    );
}

/// A narrow string literal is a Zig string, escaped as std.zig.stringEscape
/// does; it converts as is to a pointer to its `const` element and through
/// `@constCast` otherwise, and is indexed and tested as written
/// (Translator.transNarrowStringLiteral, transImplicitCast).
#[test]
fn string_literals_are_zig_strings() {
    let out = translate(
        "int g(char *);\n\
         static inline const char *s0(void) { return \"\\xc3\\xa9|\\xc3\\x28|\\xf4\\x90\\x80\\x80|\
         \\xe2\\x80\\xa8|\\xf0\\x9f\\x98\\x80|\\xc0\\x80|\\xed\\xa0\\x80|\\xe2\\x82\"; }\n\
         static inline const char *s1(void) { return \"r\\n\\t\\\"\\\\\\x01\\x7f\\xff\"; }\n\
         static inline char *s2(void) { return \"w\"; }\n\
         static inline int s3(int k) { char *q = \"x\"; const char *p; p = \"y\"; g(\"z\"); \
         if (\"t\") k++; unsigned char *u = (unsigned char *)\"u\"; \
         const void *v = \"v\"; return q[0] + p[0] + k + u[0] + (v != 0) + \"e\"[0] + \"abc\"[k]; }\n",
    );
    has(
        &out,
        &[
            "    return \"\u{e9}|\\xc3(|\\xf4\\x90\\x80\\x80|\\xe2\\x80\\xa8|\u{1f600}|\\xc0\\x80|\
             \\xed\\xa0\\x80|\\xe2\\x82\";\n",
            "    return \"r\\n\\t\\\"\\\\\\x01\\x7f\\xff\";\n",
            "    return @constCast(\"w\");\n",
            "    var q: [*c]u8 = @constCast(\"x\");\n",
            "    p = \"y\";\n    _ = g(@constCast(\"z\"));\n    \
             if (@intFromPtr(\"t\") != 0) {\n        k += 1;\n    }\n    \
             var u: [*c]u8 = @ptrCast(@alignCast(@constCast(\"u\")));\n    _ = &u;\n    \
             var v: ?*const anyopaque = @ptrCast(@alignCast(@constCast(\"v\")));\n",
            "@as(c_int, \"e\"[@as(c_int, 0)])) + @as(c_int, \"abc\"[@bitCast(@as(isize, @intCast(k)))]);\n",
        ],
    );
}

/// An array's initializer keeps the elements as given, `[n]T{ v, ... }`, the
/// runs left out as `@splat` zero fillers, and a string literal as
/// `"s".*`, cut and padded to the array; an array of a string's length takes
/// the type `[n:0]T` (Translator.transArrayInit,
/// transStringLiteralInitializer). Zig 0.17.1 writes a string that fills a
/// row of a two-dimensional array or a member exactly as the string, here
/// `"cde".*` of type `[3:0]u8` for a `[4]u8` row, and then rejects it; the
/// translation writes the same.
#[test]
fn array_initializers_keep_their_items_and_fillers() {
    let out = translate(
        "typedef unsigned char u8t;\n\
         enum E { EA, EB };\n\
         struct P { int x, y; };\n\
         struct Q { char n[4]; int v[2]; struct P p; };\n\
         static inline void a1(int k) {\n    \
         int a[4] = {0};\n    \
         int b[3] = {1, k, 3};\n    \
         int d[5] = {[2] = 7, k};\n    \
         int z[3] = {};\n    \
         int m[2][3] = {{1}, {4, 5, 6}};\n    \
         int n[2][2] = {{k}};\n\
         }\n\
         static inline void a2(int k, int *ip) {\n    \
         enum E e[3] = {EB};\n    \
         _Bool b[2] = {1};\n    \
         int *pp[3] = {ip};\n    \
         double f[2] = {1.5};\n    \
         u8t t[4] = {1, 2};\n    \
         unsigned char u[3] = {k, 2};\n    \
         const int c[2] = {k, k};\n\
         }\n\
         static inline void a3(int k) {\n    \
         struct P ps[3] = {{1, 2}, {k}};\n    \
         struct P pq[2][2] = {{{1, 2}}, {{3}, {k}}};\n    \
         struct Q q = {\"ab\", {k}, {3, 4}};\n    \
         struct Q r = {{'x'}, {1, 2}};\n    \
         struct Q qs[2] = {{\"a\"}, {\"bc\", {k}}};\n\
         }\n\
         static inline void a4(void) {\n    \
         char s[] = \"hi\";\n    \
         char t[8] = \"ab\";\n    \
         char e[2] = \"\";\n    \
         char s1[1] = \"\";\n    \
         char s2[2] = \"ab\";\n    \
         char s3[3] = {\"ab\"};\n    \
         char m[2][4] = {\"ab\", \"cde\"};\n\
         }\n",
    );
    has(
        &out,
        &[
            "pub fn a1(arg_k: c_int) callconv(.c) void {\n    \
             var k = arg_k;\n    \
             _ = &k;\n    \
             var a: [4]c_int = [1]c_int{\n        \
             0,\n    \
             } ++ @as([3]c_int, @splat(0));\n    \
             _ = &a;\n    \
             var b: [3]c_int = [3]c_int{\n        \
             1,\n        \
             k,\n        \
             3,\n    \
             };\n    \
             _ = &b;\n    \
             var d: [5]c_int = @as([2]c_int, @splat(0)) ++ [2]c_int{\n        \
             7,\n        \
             k,\n    \
             } ++ @as([1]c_int, @splat(0));\n    \
             _ = &d;\n    \
             var z: [3]c_int = @as([3]c_int, @splat(0));\n    \
             _ = &z;\n    \
             var m: [2][3]c_int = [2][3]c_int{\n        \
             [1]c_int{\n            \
             1,\n        \
             } ++ @as([2]c_int, @splat(0)),\n        \
             [3]c_int{\n            \
             4,\n            \
             5,\n            \
             6,\n        \
             },\n    \
             };\n    \
             _ = &m;\n    \
             var n: [2][2]c_int = [1][2]c_int{\n        \
             [1]c_int{\n            \
             k,\n        \
             } ++ @as([1]c_int, @splat(0)),\n    \
             } ++ @as([1][2]c_int, @splat(@import(\"std\").mem.zeroes([2]c_int)));\n    \
             _ = &n;\n\
             }\n",
            "pub fn a2(arg_k: c_int, arg_ip: [*c]c_int) callconv(.c) void {\n    \
             var k = arg_k;\n    \
             _ = &k;\n    \
             var ip = arg_ip;\n    \
             _ = &ip;\n    \
             var e: [3]enum_E = [1]enum_E{\n        \
             EB,\n    \
             } ++ @as([2]enum_E, @splat(@import(\"std\").mem.zeroes(enum_E)));\n    \
             _ = &e;\n    \
             var b: [2]bool = [1]bool{\n        \
             @as(c_int, 1) != 0,\n    \
             } ++ @as([1]bool, @splat(false));\n    \
             _ = &b;\n    \
             var pp: [3][*c]c_int = [1][*c]c_int{\n        \
             ip,\n    \
             } ++ @as([2][*c]c_int, @splat(null));\n    \
             _ = &pp;\n    \
             var f: [2]f64 = [1]f64{\n        \
             1.5,\n    \
             } ++ @as([1]f64, @splat(0));\n    \
             _ = &f;\n    \
             var t: [4]u8t = [2]u8t{\n        \
             1,\n        \
             2,\n    \
             } ++ @as([2]u8t, @splat(0));\n    \
             _ = &t;\n    \
             var u: [3]u8 = [2]u8{\n        \
             @bitCast(@as(i8, @truncate(k))),\n        \
             2,\n    \
             } ++ @as([1]u8, @splat(0));\n    \
             _ = &u;\n    \
             const c: [2]c_int = [2]c_int{\n        \
             k,\n        \
             k,\n    \
             };\n    \
             _ = &c;\n\
             }\n",
            "pub fn a3(arg_k: c_int) callconv(.c) void {\n    \
             var k = arg_k;\n    \
             _ = &k;\n    \
             var ps: [3]struct_P = [2]struct_P{\n        \
             struct_P{\n            \
             .x = 1,\n            \
             .y = 2,\n        \
             },\n        \
             struct_P{\n            \
             .x = k,\n            \
             .y = 0,\n        \
             },\n    \
             } ++ @as([1]struct_P, @splat(@import(\"std\").mem.zeroes(struct_P)));\n    \
             _ = &ps;\n    \
             var pq: [2][2]struct_P = [2][2]struct_P{\n        \
             [1]struct_P{\n            \
             struct_P{\n                \
             .x = 1,\n                \
             .y = 2,\n            \
             },\n        \
             } ++ @as([1]struct_P, @splat(@import(\"std\").mem.zeroes(struct_P))),\n        \
             [2]struct_P{\n            \
             struct_P{\n                \
             .x = 3,\n                \
             .y = 0,\n            \
             },\n            \
             struct_P{\n                \
             .x = k,\n                \
             .y = 0,\n            \
             },\n        \
             },\n    \
             };\n    \
             _ = &pq;\n    \
             var q: struct_Q = struct_Q{\n        \
             .n = \"ab\"[0..2].* ++ @as([2]u8, @splat(0)),\n        \
             .v = [1]c_int{\n            \
             k,\n        \
             } ++ @as([1]c_int, @splat(0)),\n        \
             .p = struct_P{\n            \
             .x = 3,\n            \
             .y = 4,\n        \
             },\n    \
             };\n    \
             _ = &q;\n    \
             var r: struct_Q = struct_Q{\n        \
             .n = [1]u8{\n            \
             'x',\n        \
             } ++ @as([3]u8, @splat(0)),\n        \
             .v = [2]c_int{\n            \
             1,\n            \
             2,\n        \
             },\n        \
             .p = @import(\"std\").mem.zeroes(struct_P),\n    \
             };\n    \
             _ = &r;\n    \
             var qs: [2]struct_Q = [2]struct_Q{\n        \
             struct_Q{\n            \
             .n = \"a\"[0..1].* ++ @as([3]u8, @splat(0)),\n            \
             .v = @import(\"std\").mem.zeroes([2]c_int),\n            \
             .p = @import(\"std\").mem.zeroes(struct_P),\n        \
             },\n        \
             struct_Q{\n            \
             .n = \"bc\"[0..2].* ++ @as([2]u8, @splat(0)),\n            \
             .v = [1]c_int{\n                \
             k,\n            \
             } ++ @as([1]c_int, @splat(0)),\n            \
             .p = @import(\"std\").mem.zeroes(struct_P),\n        \
             },\n    \
             };\n    \
             _ = &qs;\n\
             }\n",
            "pub fn a4() callconv(.c) void {\n    \
             var s: [2:0]u8 = \"hi\".*;\n    \
             _ = &s;\n    \
             var t: [8]u8 = \"ab\"[0..2].* ++ @as([6]u8, @splat(0));\n    \
             _ = &t;\n    \
             var e: [2]u8 = @as([2]u8, @splat(0));\n    \
             _ = &e;\n    \
             var s1: [0:0]u8 = [0:0]u8{};\n    \
             _ = &s1;\n    \
             var s2: [2]u8 = \"ab\".*;\n    \
             _ = &s2;\n    \
             var s3: [2:0]u8 = \"ab\".*;\n    \
             _ = &s3;\n    \
             var m: [2][4]u8 = [2][4]u8{\n        \
             \"ab\"[0..2].* ++ @as([2]u8, @splat(0)),\n        \
             \"cde\"[0..3].* ++ @as([1]u8, @splat(0)),\n    \
             };\n    \
             _ = &m;\n\
             }\n",
        ],
    );
}

/// A compound literal is `@as(T, v)`, `v` alone where it is coerced, and one
/// of an array the address of its first element, `@ptrCast(@alignCast(&@as([n]T,
/// v)))`, with a string literal that initializes it as the literal
/// (Translator.transCompoundLiteral). Zig 0.17.1 rejects what zig translate-c
/// writes where it converts the address of a literal, a pointer to `const`, to a
/// pointer to a mutable type, and where a string literal is not of the array's
/// type; the translation writes the same.
#[test]
fn compound_literals_are_typed_values() {
    let out = translate(
        "struct P { int x, y; };\n\
         struct Q { char n[4]; int v[2]; };\n\
         int use(struct P *);\n\
         int usev(struct P);\n\
         static inline int c1(int k) {\n    \
         int *p = (int[]){1, k};\n    \
         int *z = (int[4]){0};\n    \
         char *t = (char[]){\"ab\"};\n    \
         char *t5 = (char[5]){\"ab\"};\n    \
         struct Q *qs = (struct Q[2]){{\"a\"}, {\"bc\", {k}}};\n    \
         struct P a = (struct P){k, 2};\n    \
         struct P *b = &(struct P){3};\n    \
         int s = (int){k};\n    \
         int u = use(&(struct P){.y = k});\n    \
         int v = usev((struct P){1});\n    \
         int m = (struct P){k, 1}.y;\n    \
         int w = ((int[]){k, 2})[1];\n    \
         return u + v;\n\
         }\n",
    );
    has(
        &out,
        &["pub fn c1(arg_k: c_int) callconv(.c) c_int {\n    \
             var k = arg_k;\n    \
             _ = &k;\n    \
             var compound_literal: [2]c_int = undefined;\n    \
             var p: [*c]c_int = @ptrCast(@alignCast(blk: {\n        \
             compound_literal = [2]c_int{\n            \
             1,\n            \
             k,\n        \
             };\n        \
             break :blk &compound_literal;\n    \
             }));\n    \
             _ = &p;\n    \
             var compound_literal_1: [4]c_int = undefined;\n    \
             var z: [*c]c_int = @ptrCast(@alignCast(blk: {\n        \
             compound_literal_1 = [1]c_int{\n            \
             0,\n        \
             } ++ @as([3]c_int, @splat(0));\n        \
             break :blk &compound_literal_1;\n    \
             }));\n    \
             _ = &z;\n    \
             var compound_literal_2: [3]u8 = undefined;\n    \
             var t: [*c]u8 = @ptrCast(@alignCast(blk: {\n        \
             compound_literal_2 = \"ab\"[0..2].* ++ @as([1]u8, @splat(0));\n        \
             break :blk &compound_literal_2;\n    \
             }));\n    \
             _ = &t;\n    \
             var compound_literal_3: [5]u8 = undefined;\n    \
             var t5: [*c]u8 = @ptrCast(@alignCast(blk: {\n        \
             compound_literal_3 = \"ab\"[0..2].* ++ @as([3]u8, @splat(0));\n        \
             break :blk &compound_literal_3;\n    \
             }));\n    \
             _ = &t5;\n    \
             var compound_literal_4: [2]struct_Q = undefined;\n    \
             var qs: [*c]struct_Q = @ptrCast(@alignCast(blk: {\n        \
             compound_literal_4 = [2]struct_Q{\n            \
             struct_Q{\n                \
             .n = \"a\"[0..1].* ++ @as([3]u8, @splat(0)),\n                \
             .v = @import(\"std\").mem.zeroes([2]c_int),\n            \
             },\n            \
             struct_Q{\n                \
             .n = \"bc\"[0..2].* ++ @as([2]u8, @splat(0)),\n                \
             .v = [1]c_int{\n                    \
             k,\n                \
             } ++ @as([1]c_int, @splat(0)),\n            \
             },\n        \
             };\n        \
             break :blk &compound_literal_4;\n    \
             }));\n    \
             _ = &qs;\n    \
             var a: struct_P = struct_P{\n        \
             .x = k,\n        \
             .y = 2,\n    \
             };\n    \
             _ = &a;\n    \
             var compound_literal_5: struct_P = undefined;\n    \
             var b: [*c]struct_P = blk: {\n        \
             compound_literal_5 = struct_P{\n            \
             .x = 3,\n            \
             .y = 0,\n        \
             };\n        \
             break :blk &compound_literal_5;\n    \
             };\n    \
             _ = &b;\n    \
             var s: c_int = k;\n    \
             _ = &s;\n    \
             var compound_literal_6: struct_P = undefined;\n    \
             var u: c_int = use(blk: {\n        \
             compound_literal_6 = struct_P{\n            \
             .x = 0,\n            \
             .y = k,\n        \
             };\n        \
             break :blk &compound_literal_6;\n    \
             });\n    \
             _ = &u;\n    \
             var v: c_int = usev(struct_P{\n        \
             .x = 1,\n        \
             .y = 0,\n    \
             });\n    \
             _ = &v;\n    \
             var m: c_int = @as(struct_P, struct_P{\n        \
             .x = k,\n        \
             .y = 1,\n    \
             }).y;\n    \
             _ = &m;\n    \
             var w: c_int = @as([2]c_int, [2]c_int{\n        \
             k,\n        \
             2,\n    \
             })[@as(c_int, 1)];\n    \
             _ = &w;\n    \
             return u + v;\n\
             }\n"],
    );
}

/// An implicit conversion of a pointer to a pointer to the same type, with the
/// same or more of `const` and `volatile`, is no cast, and an explicit cast it
/// converts is one to its type; an explicit pointer cast and any other implicit
/// one are `@ptrCast` (Result.castToPointer, Result.castType,
/// Translator.transCastExpr).
#[test]
fn implicit_pointer_conversions_gaining_qualifiers_are_no_casts() {
    let out = translate(
        "enum E { EA, EB };\n\
         struct P { int x, y; };\n\
         typedef const char *cstr;\n\
         int takes(const char *);\n\
         int takesv(const volatile void *);\n\
         static inline const char *ret(char *p) {\n    \
         return p;\n\
         }\n\
         static inline int conv(char *p, void *v, char s[4]) {\n    \
         const char *a = p;\n    \
         const char *b = (char *)v;\n    \
         const char *c = (const char *)p;\n    \
         cstr d = (cstr)p;\n    \
         const void *f = p;\n    \
         const char *h = s;\n    \
         volatile char *j = p;\n    \
         char *k = v;\n    \
         a = p;\n    \
         int e = (a == p) + (f != v);\n    \
         return takes(p) + takesv(p) + e;\n\
         }\n\
         static inline void conv2(struct P *sp, enum E *ep) {\n    \
         const unsigned *g = ep;\n    \
         const struct P *l = sp;\n\
         }\n",
    );
    has(
        &out,
        &[
            "pub fn ret(arg_p: [*c]u8) callconv(.c) [*c]const u8 {\n    \
             var p = arg_p;\n    \
             _ = &p;\n    \
             return p;\n\
             }\n",
            "pub fn conv(arg_p: [*c]u8, arg_v: ?*anyopaque, arg_s: [*c]u8) callconv(.c) c_int {\n    \
             var p = arg_p;\n    \
             _ = &p;\n    \
             var v = arg_v;\n    \
             _ = &v;\n    \
             var s = arg_s;\n    \
             _ = &s;\n    \
             var a: [*c]const u8 = p;\n    \
             _ = &a;\n    \
             var b: [*c]const u8 = @ptrCast(@alignCast(v));\n    \
             _ = &b;\n    \
             var c: [*c]const u8 = @ptrCast(@alignCast(p));\n    \
             _ = &c;\n    \
             var d: cstr = @ptrCast(@alignCast(p));\n    \
             _ = &d;\n    \
             var f: ?*const anyopaque = @ptrCast(@alignCast(p));\n    \
             _ = &f;\n    \
             var h: [*c]const u8 = s;\n    \
             _ = &h;\n    \
             var j: [*c]volatile u8 = p;\n    \
             _ = &j;\n    \
             var k: [*c]u8 = @ptrCast(@alignCast(v));\n    \
             _ = &k;\n    \
             a = p;\n    \
             var e: c_int = @intFromBool(a == p) + @intFromBool(f != v);\n    \
             _ = &e;\n    \
             return (takes(p) + takesv(@ptrCast(@alignCast(p)))) + e;\n\
             }\n",
            "pub fn conv2(arg_sp: [*c]struct_P, arg_ep: [*c]enum_E) callconv(.c) void {\n    \
             var sp = arg_sp;\n    \
             _ = &sp;\n    \
             var ep = arg_ep;\n    \
             _ = &ep;\n    \
             var g: [*c]const c_uint = ep;\n    \
             _ = &g;\n    \
             var l: [*c]const struct_P = sp;\n    \
             _ = &l;\n\
             }\n",
        ],
    );
}

#[test]
fn a_row_of_an_array_of_arrays_is_indexed() {
    // C17 6.5.2.1p3: `a[i]` of an array of arrays designates row `i`, an
    // array, which Zig indexes, decays, and takes the address of as written
    // (Translator.transArrayAccess).
    let out = translate(
        "struct S { int m[2][3]; };\n\
         static int g2[2][3];\n\
         static inline unsigned long rows(struct S *p, int i) {\n    \
         int q[2][2] = {{1, 2}, {3, 4}};\n    \
         int *r = q[1];\n    \
         int (*pr)[3] = g2;\n    \
         int (*pq)[2] = &q[1];\n    \
         q[i][1] = r[0] + *q[0] + pr[1][2] + pq[0][1];\n    \
         return p->m[1][2] + g2[i][i] + sizeof q[1] + sizeof p->m;\n\
         }\n",
    );
    has(
        &out,
        &[
            "    var r: [*c]c_int = @ptrCast(@alignCast(&q[@as(c_int, 1)]));\n",
            "    var pq: [*c][2]c_int = &q[@as(c_int, 1)];\n",
            "    q[@bitCast(@as(isize, @intCast(i)))][@as(c_int, 1)] = ((r[@as(c_int, 0)] + \
             @as([*c]c_int, @ptrCast(@alignCast(&q[@as(c_int, 0)]))).*) + \
             pr[@as(c_int, 1)][@as(c_int, 2)]) + pq[@as(c_int, 0)][@as(c_int, 1)];\n",
            "    return (@as(c_ulong, @bitCast(@as(c_long, p.*.m[@as(c_int, 1)][@as(c_int, 2)] + \
             g2[@bitCast(@as(isize, @intCast(i)))][@bitCast(@as(isize, @intCast(i)))]))) +% \
             @sizeOf(@TypeOf(q[@as(c_int, 1)]))) +% @sizeOf(@TypeOf(p.*.m));\n",
        ],
    );
}

#[test]
fn the_array_a_pointer_points_to_is_dereferenced() {
    // C17 6.5.3.2p4: `*p` of a pointer to an array designates the array,
    // which Zig writes `p.*`, indexes, decays and measures as written
    // (Translator.transUnaryOperator).
    let out = translate(
        "static int c3[2][3][4];\n\
         extern int use(int *);\n\
         static inline unsigned long derefs(int (*pr)[3], int (*pp)[2][2], int i) {\n    \
         int q[2][2] = {{1, 2}, {3, 4}};\n    \
         int *x = *pr;\n    \
         (*pr)[1] = (*q)[1] + (*c3[1])[2] + (**pp)[1] + (*pp)[1][0];\n    \
         use(*(pr + i));\n    \
         return sizeof *pr + x[0];\n\
         }\n",
    );
    has(
        &out,
        &[
            "    var x: [*c]c_int = @ptrCast(@alignCast(&pr.*));\n",
            "    pr.*[@as(c_int, 1)] = ((@as([*c][2]c_int, @ptrCast(@alignCast(&q))).*[@as(c_int, 1)] + \
             @as([*c][4]c_int, @ptrCast(@alignCast(&c3[@as(c_int, 1)]))).*[@as(c_int, 2)]) + \
             @as([*c][2]c_int, @ptrCast(@alignCast(&pp.*))).*[@as(c_int, 1)]) + \
             pp.*[@as(c_int, 1)][@as(c_int, 0)];\n",
            "    _ = use(@ptrCast(@alignCast(&(pr + @as(usize, @bitCast(@as(isize, @intCast(i))))).*)));\n",
            "    return @sizeOf(@TypeOf(pr.*)) +% @as(c_ulong, @bitCast(@as(c_long, x[@as(c_int, 0)])));\n",
        ],
    );
}

#[test]
fn a_pointer_to_an_array_of_function_pointers_keeps_their_type() {
    // C17 6.7.6.2: the elements of an array a pointer points to have the
    // type the declarator gives them, here a function pointer, spelled
    // through the typedef where one names it (Translator.transType).
    let out = translate(
        "typedef int (*fp)(void);\n\
         typedef int myint;\n\
         extern fp (*fa)[2];\n\
         extern int (*(*fb)[2])(void);\n\
         extern int (*(*fc)[2][3])(int, char *);\n\
         extern fp (**fd)[2];\n\
         extern myint (*fe)[2];\n\
         struct W { fp (*m)[2]; int (*(*n)[4])(void); };\n\
         void take(fp (*a)[2], int (*(*b)[2])(long));\n\
         static inline int call(int (*(*fx)[2])(void)) { return (*fx)[1](); }\n",
    );
    has(
        &out,
        &[
            "pub extern var fa: [*c][2]fp;\n",
            "pub extern var fb: [*c][2]?*const fn () callconv(.c) c_int;\n",
            "pub extern var fc: [*c][2][3]?*const fn (c_int, [*c]u8) callconv(.c) c_int;\n",
            "pub extern var fd: [*c][*c][2]fp;\n",
            "pub extern var fe: [*c][2]myint;\n",
            "    m: [*c][2]fp = null,\n    n: [*c][4]?*const fn () callconv(.c) c_int = null,\n",
            "pub extern fn take(a: [*c][2]fp, b: [*c][2]?*const fn (c_long) callconv(.c) c_int) void;\n",
            "pub fn call(arg_fx: [*c][2]?*const fn () callconv(.c) c_int) callconv(.c) c_int {\n",
            "    return fx.*[@as(c_int, 1)].?();\n",
        ],
    );
}

#[test]
fn a_switch_prong_takes_the_statements_its_case_falls_through() {
    // C17 6.8.4.2: control jumps to the matching label and falls through
    // the labels after it. Zig gives a prong the statements from its
    // labels to the first that does not complete, an empty `else` without
    // `default`, and a labeled block only when a `break` leaves the
    // `switch` (Translator.transSwitch).
    let out = translate(
        "enum E { EA, EB };\n\
         extern void x(void), y(void);\n\
         static inline void f(int b, enum E e, long l) {\n    \
         switch (b) { case 1: case 2: x(); case 3: y(); break; default: return; }\n    \
         switch (e) { case EA: x(); }\n    \
         switch (l) { case 1 ... 3: x(); break; case sizeof(int): break; }\n    \
         for (;;) switch (b) { case 1: continue; default: switch (e) { case EB: break; } break; }\n\
         }\n",
    );
    has(
        &out,
        &["    blk: {\n        \
           switch (b) {\n            \
           @as(c_int, 1), @as(c_int, 2) => {\n                \
           x();\n                \
           y();\n                \
           break :blk;\n            \
           },\n            \
           @as(c_int, 3) => {\n                \
           y();\n                \
           break :blk;\n            \
           },\n            \
           else => {\n                \
           return;\n            \
           },\n        \
           }\n    \
           }\n    \
           {\n        \
           switch (e) {\n            \
           @as(enum_E, EA) => {\n                \
           x();\n            \
           },\n            \
           else => {},\n        \
           }\n    \
           }\n    \
           blk: {\n        \
           switch (l) {\n            \
           @as(c_long, 1)...@as(c_long, 3) => {\n                \
           x();\n                \
           break :blk;\n            \
           },\n            \
           @as(c_long, @sizeOf(c_int)) => {\n                \
           break :blk;\n            \
           },\n            \
           else => {},\n        \
           }\n    \
           }\n    \
           while (true) {\n        \
           blk: {\n            \
           switch (b) {\n                \
           @as(c_int, 1) => {\n                    \
           continue;\n                \
           },\n                \
           else => {\n                    \
           blk_1: {\n                        \
           switch (e) {\n                            \
           @as(enum_E, EB) => {\n                                \
           break :blk_1;\n                            \
           },\n                            \
           else => {},\n                        \
           }\n                    \
           }\n                    \
           break :blk;\n                \
           },\n            \
           }\n        \
           }\n    \
           }\n"],
    );
}

#[test]
fn a_block_ends_at_a_statement_that_does_not_complete() {
    // Zig drops what follows a statement that does not complete, a block
    // or `switch` included, and the condition of a `do` whose body does
    // not complete (Node.isNoreturn, Translator.transDoWhileStmt).
    let out = translate(
        "extern void x(void);\n\
         static inline void d(int a) {\n    \
         do { x(); return; } while (a);\n    \
         switch (a) { case 1: return; default: return; }\n    \
         x();\n\
         }\n",
    );
    has(
        &out,
        &["    while (true) {\n        \
           x();\n        \
           return;\n    \
           }\n    \
           {\n        \
           switch (a) {\n            \
           @as(c_int, 1) => {\n                \
           return;\n            \
           },\n            \
           else => {\n                \
           return;\n            \
           },\n        \
           }\n    \
           }\n}\n"],
    );
}

#[test]
fn a_narrow_controlling_expression_is_promoted() {
    // Aro applies the integer promotions (C17 6.3.1.1p2) to the controlling
    // expression of a selection or iteration statement and to the operands
    // of `!`, `&&` and `||`, not to the condition of `?:`, and a `_Bool`
    // stays itself (Result.usualUnaryConversion, transBoolExpr).
    let out = translate(
        "extern void x(void);\n\
         static inline int h(unsigned char c, short s, _Bool b) {\n    \
         while (s) x();\n    \
         if (!c && b) x();\n    \
         return c ? 1 : 2;\n\
         }\n",
    );
    has(
        &out,
        &["    while (@as(c_int, s) != 0) {\n        \
           x();\n    \
           }\n    \
           if (!(@as(c_int, c) != 0) and b) {\n        \
           x();\n    \
           }\n    \
           return if (c != 0) @as(c_int, 1) else @as(c_int, 2);\n"],
    );
}

#[test]
fn a_function_whose_end_is_reachable_returns_undefined() {
    // C17 6.9.1p12 leaves the value undefined when control reaches the `}`
    // of a function that returns one, 5.1.2.2.3 makes it 0 for `main`. Aro
    // adds that `return` unless the last statement surely does not complete
    // (Parser.nodeIsNoreturn); a block keeps its braces.
    let out = translate(
        "extern void x(void);\n\
         static inline int g(int a) { if (a) return 1; }\n\
         static inline int k(void) { { return 2; } }\n\
         static inline int n(int a) { while (a) return 1; }\n\
         int main(void) { x(); }\n",
    );
    has(
        &out,
        &[
            "    if (a != 0) return 1;\n    return undefined;\n}\n",
            "pub fn k() callconv(.c) c_int {\n    {\n        return 2;\n    }\n}\n",
            "    while (a != 0) return 1;\n    return undefined;\n}\n",
            "pub export fn main() c_int {\n    x();\n    return 0;\n}\n",
        ],
    );
}

#[test]
fn a_compound_literal_is_spelled_with_its_type_name() {
    // Translator.transCompoundLiteral spells the literal's type as its type
    // name does: through a typedef, and an array of arrays row by row.
    let out = translate(
        "typedef int I;\n\
         typedef int row3[3];\n\
         struct Q { int b; };\n\
         typedef struct Q QT;\n\
         int (*rows)[2] = (int[][2]){ { 1, 2 }, { 3, 4 } };\n\
         static inline int k(void) {\n    \
         I *p = (I[]){ 1, 2 };\n    \
         int (*r)[3] = (row3[2]){ { 1 } };\n    \
         QT q = (QT){ 2 };\n    \
         return p[0] + r[1][0] + q.b;\n\
         }\n",
    );
    has(
        &out,
        &[
            "pub export var rows: [*c][2]c_int = @ptrCast(@alignCast(&struct {\n    \
             var compound_literal: [2][2]c_int = [2][2]c_int{\n        \
             [2]c_int{\n            \
             1,\n            \
             2,\n        \
             },\n        \
             [2]c_int{\n            \
             3,\n            \
             4,\n        \
             },\n    \
             };\n\
             }.compound_literal));\n",
            "    var p: [*c]I = @ptrCast(@alignCast(blk: {\n        \
             compound_literal = [2]I{\n            \
             1,\n            \
             2,\n        \
             };\n        \
             break :blk &compound_literal;\n    \
             }));\n    \
             _ = &p;\n    \
             var compound_literal_1: [2]row3 = undefined;\n    \
             var r: [*c][3]c_int = @ptrCast(@alignCast(blk: {\n        \
             compound_literal_1 = [1]row3{\n            \
             [1]c_int{\n                \
             1,\n            \
             } ++ @as([2]c_int, @splat(0)),\n        \
             } ++ @as([1]row3, @splat(@import(\"std\").mem.zeroes(row3)));\n        \
             break :blk &compound_literal_1;\n    \
             }));\n    \
             _ = &r;\n    \
             var q: QT = QT{\n        \
             .b = 2,\n    \
             };\n",
        ],
    );
}

#[test]
fn a_pointer_to_an_array_typedef_is_spelled_through_it() {
    // Aro keeps the typedef a declaration names for an array under the
    // pointers that derive from it, and in the type of a value that
    // designates the object.
    let out = translate(
        "typedef int row3[3];\n\
         typedef row3 grid[2];\n\
         grid *gp;\n\
         row3 (*pp)[2];\n\
         row3 **qq;\n\
         void e(row3 *p, row3 *q[2]);\n\
         static inline int k(row3 *p, row3 (*pq)[2]) { return (p != 0) + (pq != 0); }\n",
    );
    has(
        &out,
        &[
            "pub export var gp: [*c]grid = null;\n\
             pub export var pp: [*c][2]row3 = null;\n\
             pub export var qq: [*c][*c]row3 = null;\n\
             pub extern fn e(p: [*c]row3, q: [*c][*c]row3) void;\n\
             pub fn k(arg_p: [*c]row3, arg_pq: [*c][2]row3) callconv(.c) c_int {\n",
            "    return @intFromBool(p != @as([*c]row3, \
             @ptrFromInt(@as(usize, @intCast(@as(c_int, 0)))))) + \
             @intFromBool(pq != @as([*c][2]row3, \
             @ptrFromInt(@as(usize, @intCast(@as(c_int, 0))))));\n",
        ],
    );
}

#[test]
fn a_file_scope_compound_literal_is_a_static_variable() {
    // C17 6.5.2.5p5: outside a function body a compound literal is an
    // object of static storage duration. Zig's `&@as(T, v)` points to a
    // constant, which `@ptrCast` to a mutable pointer rejects; a
    // container-level `var` is the object.
    let out = translate(
        "typedef struct P { int x, y; } P;\n\
         int *ip = (int[]){ 1, 2 };\n\
         P *pp = &(P){ 4, 5 };\n\
         const char *sp = (char[]){ \"ab\" };\n\
         int x = (int){ 3 };\n",
    );
    has(
        &out,
        &[
            "pub export var ip: [*c]c_int = @ptrCast(@alignCast(&struct {\n    \
           var compound_literal: [2]c_int = [2]c_int{\n        \
           1,\n        \
           2,\n    \
           };\n\
           }.compound_literal));\n\
           pub export var pp: [*c]P = &struct {\n    \
           var compound_literal: P = P{\n        \
           .x = 4,\n        \
           .y = 5,\n    \
           };\n\
           }.compound_literal;\n\
           pub export var sp: [*c]const u8 = @ptrCast(@alignCast(&struct {\n    \
           var compound_literal: [3]u8 = \"ab\"[0..2].* ++ @as([1]u8, @splat(0));\n\
           }.compound_literal));\n\
           pub export var x: c_int = 3;\n",
        ],
    );
}

#[test]
fn a_converted_array_is_spelled_through_its_element_typedef() {
    // An array converts to a pointer to its first element (C17 6.3.2.1p3),
    // whose type Aro names through the typedef the array's declaration names
    // its elements with.
    let out = translate(
        "typedef int row3[3];\n\
         typedef int myint;\n\
         typedef const int crow3[3];\n\
         static row3 grid[2];\n\
         static myint mi[4];\n\
         static const row3 cg[2];\n\
         static crow3 kg[2];\n\
         struct S { row3 m[2]; myint v[2]; } s;\n\
         static inline int k(row3 *p, const int *q, int *r, const row3 *cp) {\n    \
         return (p == grid) + (q == grid[1]) + (grid == p) + (r == mi) + (p == s.m) + (r == s.v) + (cp == cg) + (cp == kg) + (q == *grid);\n\
         }\n",
    );
    has(
        &out,
        &[
            "    return (((((((@intFromBool(p == @as([*c]row3, @ptrCast(@alignCast(&grid)))) + @intFromBool(q == @as([*c]c_int, @ptrCast(@alignCast(&grid[@as(c_int, 1)]))))) + @intFromBool(@as([*c]row3, @ptrCast(@alignCast(&grid))) == p)) + @intFromBool(r == @as([*c]myint, @ptrCast(@alignCast(&mi))))) + @intFromBool(p == @as([*c]row3, @ptrCast(@alignCast(&s.m))))) + @intFromBool(r == @as([*c]myint, @ptrCast(@alignCast(&s.v))))) + @intFromBool(cp == @as([*c]const row3, @ptrCast(@alignCast(&cg))))) + @intFromBool(cp == @as([*c]crow3, @ptrCast(@alignCast(&kg))))) + @intFromBool(q == @as([*c]c_int, @ptrCast(@alignCast(&@as([*c]row3, @ptrCast(@alignCast(&grid))).*))));\n",
        ],
    );
}

#[test]
fn a_pointer_to_a_qualified_array_typedef_qualifies_the_typedef() {
    // Aro keeps the qualifiers written on an array typedef on it, where C17
    // 6.7.3p10 gives them to the elements: `const row3 *` points to a
    // `const row3`. A conversion that drops them casts them off, and one
    // between arrays whose elements differ in qualifiers alone is none
    // (Result.castToPointer).
    let out = translate(
        "typedef int row3[3];\n\
         typedef const int crow3[3];\n\
         const row3 *g1;\n\
         volatile row3 *g2;\n\
         const int (*g3)[3];\n\
         crow3 *g4;\n\
         static inline int f2(row3 *r, const int (*c)[3], crow3 *k, const row3 *cr) {\n    \
         const int (*a)[3] = r;\n    \
         const row3 *b = c;\n    \
         crow3 *d = cr;\n    \
         const row3 *e = k;\n    \
         row3 *g = (row3 *)c;\n    \
         int (*h)[3] = (int (*)[3])cr;\n    \
         const int (*i)[3] = (const int (*)[3])r;\n    \
         const row3 *j = (const row3 *)c;\n    \
         return (a == r) + (b == c) + (d == cr) + (e == k) + (g == r) + (h == r) + (i == c) + (j == cr) + (c == cr) + (k == cr);\n\
         }\n\
         static inline int f3(const row3 *cr) {\n    \
         int *m = (int *)cr;\n    \
         row3 *w = (row3 *)cr;\n    \
         const row3 *x = (const row3 *)m;\n    \
         void *v = (void *)cr;\n    \
         const void *cv = cr;\n    \
         const row3 *y = cv;\n    \
         return (w == x) + (v == y);\n\
         }\n",
    );
    has(
        &out,
        &["pub export var g1: [*c]const row3 = null;\n\
             pub export var g2: [*c]volatile row3 = null;\n\
             pub export var g3: [*c][3]c_int = null;\n\
             pub export var g4: [*c]crow3 = null;\n\
             pub fn f2(arg_r: [*c]row3, arg_c: [*c][3]c_int, arg_k: [*c]crow3, arg_cr: [*c]const row3) callconv(.c) c_int {\n    \
             var r = arg_r;\n    \
             _ = &r;\n    \
             var c = arg_c;\n    \
             _ = &c;\n    \
             var k = arg_k;\n    \
             _ = &k;\n    \
             var cr = arg_cr;\n    \
             _ = &cr;\n    \
             var a: [*c][3]c_int = r;\n    \
             _ = &a;\n    \
             var b: [*c]const row3 = c;\n    \
             _ = &b;\n    \
             var d: [*c]crow3 = @ptrCast(@alignCast(@constCast(cr)));\n    \
             _ = &d;\n    \
             var e: [*c]const row3 = k;\n    \
             _ = &e;\n    \
             var g: [*c]row3 = c;\n    \
             _ = &g;\n    \
             var h: [*c][3]c_int = @ptrCast(@alignCast(@constCast(cr)));\n    \
             _ = &h;\n    \
             var i: [*c][3]c_int = r;\n    \
             _ = &i;\n    \
             var j: [*c]const row3 = @ptrCast(@alignCast(c));\n    \
             _ = &j;\n    \
             return ((((((((@intFromBool(a == r) + @intFromBool(b == c)) + @intFromBool(d == cr)) + @intFromBool(e == k)) + @intFromBool(g == r)) + @intFromBool(h == r)) + @intFromBool(i == c)) + @intFromBool(j == cr)) + @intFromBool(c == cr)) + @intFromBool(k == cr);\n\
             }\n\
             pub fn f3(arg_cr: [*c]const row3) callconv(.c) c_int {\n    \
             var cr = arg_cr;\n    \
             _ = &cr;\n    \
             var m: [*c]c_int = @ptrCast(@alignCast(@constCast(cr)));\n    \
             _ = &m;\n    \
             var w: [*c]row3 = @ptrCast(@alignCast(@constCast(cr)));\n    \
             _ = &w;\n    \
             var x: [*c]const row3 = @ptrCast(@alignCast(m));\n    \
             _ = &x;\n    \
             var v: ?*anyopaque = @ptrCast(@alignCast(@constCast(cr)));\n    \
             _ = &v;\n    \
             var cv: ?*const anyopaque = @ptrCast(@alignCast(cr));\n    \
             _ = &cv;\n    \
             var y: [*c]const row3 = @ptrCast(@alignCast(cv));\n    \
             _ = &y;\n    \
             return @intFromBool(w == x) + @intFromBool(v == @as(?*anyopaque, @ptrCast(@alignCast(@constCast(y)))));\n\
             }\n"],
    );
}

#[test]
fn a_block_scope_compound_literal_is_a_variable_of_its_block() {
    // C17 6.5.2.5p5: in a function body a compound literal has automatic
    // storage duration in the enclosing block. Its address is that of a
    // variable declared before the statement, which each evaluation
    // assigns; Zig's `&@as(T, v)` is the address of a constant.
    let out = translate(
        "typedef struct P { int x, y; } P;\n\
         static inline int k(int n) {\n\
             P *pp = &(P){ n, 5 };\n\
             int *ip = (int[]){ n, 2 };\n\
             return pp->y + ip[1];\n\
         }\n\
         static inline int m(void) {\n\
             return ({ int compound_literal = 1; compound_literal; }) + *&(int){ 2 };\n\
         }\n",
    );
    has(
        &out,
        &[
            "    var compound_literal: P = undefined;\n    \
             var pp: [*c]P = blk: {\n        \
             compound_literal = P{\n            \
             .x = n,\n            \
             .y = 5,\n        \
             };\n        \
             break :blk &compound_literal;\n    \
             };\n    \
             _ = &pp;\n    \
             var compound_literal_1: [2]c_int = undefined;\n    \
             var ip: [*c]c_int = @ptrCast(@alignCast(blk: {\n        \
             compound_literal_1 = [2]c_int{\n            \
             n,\n            \
             2,\n        \
             };\n        \
             break :blk &compound_literal_1;\n    \
             }));\n",
            "    var compound_literal_1: c_int = undefined;\n    \
             return (blk: {\n        \
             var compound_literal: c_int = 1;\n",
        ],
    );
}

#[test]
fn a_string_that_fills_a_member_pads_its_terminator() {
    // A declared array a string fills with its terminator takes the
    // string's type, `[3:0]u8` (Translator.transStringLiteralInitializer);
    // a member or an element keeps its own, `[4]u8`, which `"xyz".*` does
    // not coerce to, so the terminator is a zero after the characters.
    let out = translate(
        "struct C { char c[4]; char d[3]; };\n\
         struct C gc = { \"xyz\", \"xyz\" };\n\
         char rows[2][4] = { \"xyz\", \"ab\" };\n\
         char own[4] = \"xyz\";\n",
    );
    has(
        &out,
        &["pub export var gc: struct_C = struct_C{\n    \
           .c = \"xyz\"[0..3].* ++ @as([1]u8, @splat(0)),\n    \
           .d = \"xyz\".*,\n\
           };\n\
           pub export var rows: [2][4]u8 = [2][4]u8{\n    \
           \"xyz\"[0..3].* ++ @as([1]u8, @splat(0)),\n    \
           \"ab\"[0..2].* ++ @as([2]u8, @splat(0)),\n\
           };\n\
           pub export var own: [3:0]u8 = \"xyz\".*;\n"],
    );
}

#[test]
fn an_anonymous_member_is_reached_through_its_unnamed_field() {
    // C17 6.7.2.1p13: the members of an anonymous structure or union are
    // members of the containing one; Aro names the anonymous member
    // `unnamed_N` and reaches and initializes them through it.
    let out = translate(
        "struct A { int tag; union { int x; float y; }; };\n\
         union M { struct { int p, q; }; long all; };\n\
         struct A ga = { .tag = 1, .y = 2.0f };\n\
         union M gm = { .q = 4 };\n\
         static inline int k(struct A *a, union M m) {\n    \
         struct A b = { a->x, { 3 } };\n    \
         return a->x + b.x + m.q;\n\
         }\n",
    );
    has(
        &out,
        &[
            "pub export var ga: struct_A = struct_A{\n    \
             .tag = 1,\n    \
             .unnamed_0 = union_unnamed_1{\n        \
             .y = 2.0,\n    \
             },\n\
             };\n\
             pub export var gm: union_M = union_M{\n    \
             .unnamed_0 = struct_unnamed_2{\n        \
             .p = 0,\n        \
             .q = 4,\n    \
             },\n\
             };\n",
            "    var b: struct_A = struct_A{\n        \
             .tag = a.*.unnamed_0.x,\n        \
             .unnamed_0 = union_unnamed_1{\n            \
             .x = 3,\n        \
             },\n    \
             };\n    \
             _ = &b;\n    \
             return (a.*.unnamed_0.x + b.unnamed_0.x) + m.unnamed_0.q;\n",
        ],
    );
}

#[test]
fn a_union_initializes_the_member_its_list_names() {
    // C17 6.7.9p17, p18: a union's list initializes its first member or the
    // one a designator names, also through a designator list; the member
    // it names is the one Translator.transInitListExprRecord spells.
    let out = translate(
        "union U { int i; float f; char c[4]; };\n\
         union V { int i; int j; struct { short lo, hi; } h; };\n\
         union W { union V v; long l; };\n\
         struct S { int a; union U u; };\n\
         union U ga[2] = { { .f = 1.5f }, { .c = \"x\" } };\n\
         union V gv = { .j = 3 };\n\
         struct S gs = { .u.c = { 9 } };\n\
         static inline int k(int x) {\n    \
         union V b = { .h = { 1, 2 } };\n    \
         union W w = { .v.j = 4 };\n    \
         union U arr[2] = { [1].f = 2.5f, [0] = { .c = { 1 } } };\n    \
         union V e = { .h.hi = x };\n    \
         return b.h.lo + (int)w.l + arr[0].c[0] + e.h.hi;\n\
         }\n",
    );
    has(
        &out,
        &[
            "pub export var ga: [2]union_U = [2]union_U{\n    \
             union_U{\n        \
             .f = 1.5,\n    \
             },\n    \
             union_U{\n        \
             .c = \"x\"[0..1].* ++ @as([3]u8, @splat(0)),\n    \
             },\n\
             };\n\
             pub export var gv: union_V = union_V{\n    \
             .j = 3,\n\
             };\n\
             pub export var gs: struct_S = struct_S{\n    \
             .a = 0,\n    \
             .u = union_U{\n        \
             .c = [1]u8{\n            \
             9,\n        \
             } ++ @as([3]u8, @splat(0)),\n    \
             },\n\
             };\n",
            "    var b: union_V = union_V{\n        \
             .h = struct_unnamed_1{\n            \
             .lo = 1,\n            \
             .hi = 2,\n        \
             },\n    \
             };\n    \
             _ = &b;\n    \
             var w: union_W = union_W{\n        \
             .v = union_V{\n            \
             .j = 4,\n        \
             },\n    \
             };\n    \
             _ = &w;\n    \
             var arr: [2]union_U = [2]union_U{\n        \
             union_U{\n            \
             .c = [1]u8{\n                \
             1,\n            \
             } ++ @as([3]u8, @splat(0)),\n        \
             },\n        \
             union_U{\n            \
             .f = 2.5,\n        \
             },\n    \
             };\n    \
             _ = &arr;\n    \
             var e: union_V = union_V{\n        \
             .h = struct_unnamed_1{\n            \
             .lo = 0,\n            \
             .hi = @truncate(x),\n        \
             },\n    \
             };\n",
        ],
    );
}

#[test]
fn a_block_scope_static_object_is_declared_in_a_struct() {
    // Translator.transVarDecl wraps the object in a struct, which keeps it
    // across calls; one without an initializer holds zero (C17 6.7.9p10).
    // A local's name is not the field's, which may not shadow it.
    let out = translate(
        "struct P { int a; const char *s; };\n\
         typedef unsigned long ul;\n\
         static inline int k(int i) {\n    \
         static int n = 7, a[3];\n    \
         static struct P p = { 3, \"x\" };\n    \
         static ul big;\n    \
         static char buf[] = \"abc\";\n    \
         static _Thread_local int t;\n    \
         static const int c = 4;\n    \
         a[i] += n++;\n    \
         { static int i = 2; i++; }\n    \
         return a[1] + p.a + (int)big + buf[0] + t + c;\n\
         }\n\
         static inline void *self(void) { static void *p = &p; return p; }\n",
    );
    has(
        &out,
        &[
            "    const static_local_n = struct {\n        \
             var n: c_int = 7;\n    \
             };\n    \
             _ = &static_local_n;\n    \
             const static_local_a = struct {\n        \
             var a: [3]c_int = @import(\"std\").mem.zeroes([3]c_int);\n    \
             };\n    \
             _ = &static_local_a;\n    \
             const static_local_p = struct {\n        \
             var p: struct_P = struct_P{\n            \
             .a = 3,\n            \
             .s = \"x\",\n        \
             };\n    \
             };\n    \
             _ = &static_local_p;\n    \
             const static_local_big = struct {\n        \
             var big: ul = 0;\n    \
             };\n    \
             _ = &static_local_big;\n    \
             const static_local_buf = struct {\n        \
             var buf: [3:0]u8 = \"abc\".*;\n    \
             };\n    \
             _ = &static_local_buf;\n    \
             const static_local_t = struct {\n        \
             threadlocal var t: c_int = 0;\n    \
             };\n    \
             _ = &static_local_t;\n    \
             const static_local_c = struct {\n        \
             const c: c_int = 4;\n    \
             };\n    \
             _ = &static_local_c;\n    \
             static_local_a.a[@bitCast(@as(isize, @intCast(i)))] += blk: {\n        \
             const ref = &static_local_n.n;\n",
            "    {\n        \
             const static_local_i = struct {\n            \
             var i_1: c_int = 2;\n        \
             };\n        \
             _ = &static_local_i;\n        \
             static_local_i.i_1 += 1;\n    \
             }\n    \
             return ((((static_local_a.a[@as(c_int, 1)] + static_local_p.p.a) + \
             @as(c_int, @bitCast(@as(c_uint, @truncate(static_local_big.big))))) + \
             @as(c_int, static_local_buf.buf[@as(c_int, 0)])) + static_local_t.t) + \
             static_local_c.c;\n",
            "pub extern fn self() callconv(.c) ?*anyopaque;\n",
        ],
    );
}

#[test]
fn a_compared_pointer_converts_as_aro_converts_it() {
    // Parser.adjustTypes: an integer converts to the pointer's type by its
    // value, a pointer to the other one's where that is `void *` or points
    // to a distinct type; a cast null pointer constant has its type.
    let out = translate(
        "struct S { int x; };\n\
         static inline int k(char *p, char *q, void *v, int *ip, struct S *s,\n\
         int (*fp)(void)) {\n    \
         int r = p == (void *)0;\n    \
         r = p != 0;\n    \
         r = (char *)0 == p;\n    \
         r = p < q;\n    \
         r = v == p;\n    \
         r = ip == (int *)p;\n    \
         r = s != 0;\n    \
         r = fp == 0;\n    \
         unsigned long u = (unsigned long)(void *)0;\n    \
         return r + (int)u;\n\
         }\n",
    );
    has(
        &out,
        &[
            "    var r: c_int = @intFromBool(@as(?*anyopaque, @ptrCast(@alignCast(p))) == \
             @as(?*anyopaque, null));\n    \
             _ = &r;\n    \
             r = @intFromBool(p != @as([*c]u8, @ptrFromInt(@as(usize, @intCast(@as(c_int, 0))))));\n    \
             r = @intFromBool(@as([*c]u8, null) == p);\n    \
             r = @intFromBool(p < q);\n    \
             r = @intFromBool(v == @as(?*anyopaque, @ptrCast(@alignCast(p))));\n    \
             r = @intFromBool(ip == @as([*c]c_int, @ptrCast(@alignCast(p))));\n    \
             r = @intFromBool(s != @as([*c]struct_S, \
             @ptrFromInt(@as(usize, @intCast(@as(c_int, 0))))));\n    \
             r = @intFromBool(fp == @as(?*const fn () callconv(.c) c_int, \
             @ptrFromInt(@as(usize, @intCast(@as(c_int, 0))))));\n    \
             var u: c_ulong = @intCast(@intFromPtr(@as(?*anyopaque, null)));\n",
        ],
    );
}

#[test]
fn a_comma_expression_statement_is_its_operands_in_turn() {
    // Translator.transCommaExpr: in a compound statement the operands are
    // statements of it; a loop step or a lone body is a block of them.
    let out = translate(
        "static inline int k(unsigned size, int n) {\n    \
         int shift, a = 0, b = 0;\n    \
         for (shift = 32; size > 1; size >>= 1, --shift) {\n        \
         continue;\n    \
         }\n    \
         a = 1, b = 2;\n    \
         if (n) a++, b--;\n    \
         return shift + a + b;\n\
         }\n",
    );
    has(
        &out,
        &["    {\n        \
             shift = 32;\n        \
             while (size > @as(c_uint, 1)) : ({\n            \
             size >>= @intCast(@as(c_uint, 1));\n            \
             shift -= 1;\n        \
             }) {\n            \
             continue;\n        \
             }\n    \
             }\n    \
             a = 1;\n    \
             b = 2;\n    \
             if (n != 0) {\n        \
             a += 1;\n        \
             b -= 1;\n    \
             }\n"],
    );
}

#[test]
fn a_bitwise_complement_is_written_as_one() {
    // `~` of any integer type is Zig's `~`; an exclusive or and a mask the
    // source writes are written as written.
    let out = translate(
        "typedef unsigned int u32t;\n\
         static inline unsigned long long k(u32t b, unsigned u, unsigned long long a,\n\
         int i, unsigned char c) {\n    \
         unsigned long long r = ~b;\n    \
         r = ~a;\n    \
         r = ~i;\n    \
         r = ~c;\n    \
         r = u ^ 0xffffffff;\n    \
         r = u & 0xffffffff;\n    \
         r = u + 1;\n    \
         return r;\n\
         }\n",
    );
    has(
        &out,
        &["    var r: c_ulonglong = ~b;\n    \
             _ = &r;\n    \
             r = ~a;\n    \
             r = @bitCast(@as(c_longlong, ~i));\n    \
             r = @bitCast(@as(c_longlong, ~@as(c_int, c)));\n    \
             r = u ^ @as(c_uint, 4294967295);\n    \
             r = u & @as(c_uint, 4294967295);\n    \
             r = u +% @as(c_uint, 1);\n"],
    );
}

#[test]
fn a_converted_operand_is_spelled_through_the_typedef_its_type_keeps() {
    // Parser.usualArithmeticConversion: the common type is the operand's
    // as declared; an integer operand is promoted before it converts.
    let out = translate(
        "typedef unsigned long long u64t;\ntypedef unsigned int u32t;\n\
         typedef double dbl;\ntypedef int i32t;\n\
         static inline u64t k(u64t a, u32t b, i32t c, dbl x, unsigned char h) {\n    \
         u64t r = a & 4294967295;\n    \
         r = b << 3;\n    \
         r = a + c;\n    \
         r = c + 1;\n    \
         r = x * 2;\n    \
         r = b + h;\n    \
         r = c ? a : 5;\n    \
         r = -a;\n    \
         return r;\n\
         }\n",
    );
    has(
        &out,
        &["    var r: u64t = a & @as(u64t, 4294967295);\n    \
             _ = &r;\n    \
             r = b << @intCast(@as(u32t, 3));\n    \
             r = a +% @as(u64t, @bitCast(@as(c_longlong, c)));\n    \
             r = @bitCast(@as(c_longlong, c + @as(c_int, 1)));\n    \
             r = @intFromFloat(x * @as(dbl, @floatFromInt(@as(c_int, 2))));\n    \
             r = b +% @as(u32t, @bitCast(@as(c_int, @as(c_int, h))));\n    \
             r = if (c != 0) a else @as(u64t, 5);\n    \
             r = -%a;\n"],
    );
}

#[test]
fn a_constant_an_object_like_macro_gives_is_written_as_its_name() {
    // Translator.checkLiteralMacro: the innermost macro, defined at the end
    // of the unit with one token; a folded negation keeps its operand.
    let out = translate(
        "#define NB 8\n#define NBX NB\n#define MASK 0x00040000L\n\
         #define PAREN (8)\n#define CH 'a'\n#define GONE 3\n#define U1 1U\n\
         static inline unsigned long k(unsigned long x, long y, int i) {\n    \
         unsigned long a = x / NB;\n    \
         long b = y & MASK;\n    \
         int c = PAREN + CH;\n    \
         int j = NBX;\n    \
         int m = GONE;\n    \
         unsigned u = -U1;\n    \
         int z = -0;\n    \
         switch (i) { case NB: return 1; }\n    \
         return a + b + c + j + m + u + z;\n\
         }\n\
         #undef GONE\n",
    );
    has(
        &out,
        &[
            "    var a: c_ulong = x / @as(c_ulong, NB);\n    \
             _ = &a;\n    \
             var b: c_long = y & MASK;\n    \
             _ = &b;\n    \
             var c: c_int = @as(c_int, 8) + CH;\n    \
             _ = &c;\n    \
             var j: c_int = NB;\n    \
             _ = &j;\n    \
             var m: c_int = 3;\n    \
             _ = &m;\n    \
             var u: c_uint = -%U1;\n    \
             _ = &u;\n    \
             var z: c_int = -@as(c_int, 0);\n",
            "            NB => {\n",
        ],
    );
}

#[test]
fn a_continue_in_a_do_loop_reaches_its_condition() {
    // C17 6.8.6.2p2: the continue expression tests the condition, where
    // upstream tests it at the end of the body, which `continue` skips.
    let out = translate(
        "static inline int f(int n) {\n    \
         int i = 0;\n    \
         do { i++; if (i < 3) continue; } while (i < n);\n    \
         return i;\n\
         }\n\
         static inline int g(int n) { int i = 0; do i++; while (i < n); return i; }\n",
    );
    has(
        &out,
        &[
            "    while (true) : (if (!(i < n)) break) {\n        \
             i += 1;\n        \
             if (i < @as(c_int, 3)) continue;\n    \
             }\n",
            "    while (true) {\n        \
             i += 1;\n        \
             if (!(i < n)) break;\n    \
             }\n",
        ],
    );
}

#[test]
fn an_explicitly_cast_constant_converts_as_written() {
    // Aro gives an implicit conversion the value of an integer constant
    // that fits, so it coerces; an explicit cast converts the constant
    // as an operand of its type (Translator.transCastExpr, `.int_cast`).
    let out = translate(
        "static inline void k(unsigned u) {\n    \
         unsigned long a = (unsigned long)0;\n    \
         int b = (int)5u;\n    \
         int c = (int)(long)0;\n    \
         int d = (int)'a';\n    \
         unsigned e = 5;\n    \
         u = (unsigned)7 + u;\n\
         }\n",
    );
    has(
        &out,
        &[
            "    var a: c_ulong = @bitCast(@as(c_long, @as(c_int, 0)));\n    \
           _ = &a;\n    \
           var b: c_int = @bitCast(@as(c_uint, @truncate(@as(c_uint, 5))));\n    \
           _ = &b;\n    \
           var c: c_int = @truncate(@as(c_long, @as(c_int, 0)));\n    \
           _ = &c;\n    \
           var d: c_int = 'a';\n    \
           _ = &d;\n    \
           var e: c_uint = 5;\n    \
           _ = &e;\n    \
           u = @as(c_uint, @bitCast(@as(c_int, @as(c_int, 7)))) +% u;\n",
        ],
    );
}

#[test]
fn a_builtin_named_by_a_keyword_is_quoted() {
    // Zig's `__builtin_unreachable` is the builtins field `@"unreachable"`,
    // as a keyword is not an identifier (Zig grammar, IDENTIFIER).
    let out = translate("#define U() __builtin_unreachable()\n");
    has(
        &out,
        &[
            "pub inline fn U() @TypeOf(__builtin.@\"unreachable\"()) {\n    \
           return __builtin.@\"unreachable\"();\n}\n",
        ],
    );
}

#[test]
fn a_braced_if_keeps_its_else() {
    // C17 6.8.4.1p3: an `else` belongs to the nearest `if` the syntax
    // allows, so the braces around an inner `if` decide which one. Zig
    // parses a nested `if` or `while` body as an expression, which ends
    // with `;` when the statement has no `else` of its own.
    let out = translate(
        "extern void x(void), y(void);\n\
         static inline void f(int a, int b) {\n    \
         if (a) { if (b) x(); } else y();\n    \
         if (a) if (b) x(); else y();\n    \
         while (a) if (b) x();\n    \
         if (a) { return; }\n\
         }\n",
    );
    has(
        &out,
        &["    if (a != 0) {\n        \
           if (b != 0) {\n            \
           x();\n        \
           }\n    \
           } else {\n        \
           y();\n    \
           }\n    \
           if (a != 0) if (b != 0) {\n        \
           x();\n    \
           } else {\n        \
           y();\n    \
           };\n    \
           while (a != 0) if (b != 0) {\n        \
           x();\n    \
           };\n    \
           if (a != 0) {\n        \
           return;\n    \
           }\n"],
    );
}

#[test]
fn an_unused_identifier_is_discarded_by_address() {
    // C17 6.8.3p2: an expression statement is evaluated for its effects.
    // Zig discards an identifier as `_ = &x` (ast.zig, .discard), and an
    // unused array without decaying it (Translator.transExpr).
    let out = translate(
        "enum E { EA, EB };\n\
         struct S { int m[2]; };\n\
         int g;\n\
         static inline void w(int i, struct S *p) {\n    \
         int x = i;\n    \
         int a[2] = {1, 2};\n    \
         (void)x;\n    \
         (void)g;\n    \
         (void)EA;\n    \
         (void)(x + 1);\n    \
         a;\n    \
         (void)p->m;\n\
         }\n",
    );
    has(
        &out,
        &["    _ = &x;\n    \
           _ = &g;\n    \
           _ = &EA;\n    \
           _ = x + @as(c_int, 1);\n    \
           _ = &a;\n    \
           _ = p.*.m;\n"],
    );
}

#[test]
fn file_scope_initializers_are_spelled_as_written() {
    // C17 6.7.9: an object of static storage duration is initialized as its
    // initializer is written, which Zig writes as it writes an automatic
    // object's (Translator.transInitListExpr, transExprCoercing).
    let out = translate(
        "enum E { EA, EB };\n\
         struct P { int x, y; };\n\
         static const int tbl[3] = {10, 20, 30};\n\
         int zs[4] = {0};\n\
         char msg[] = \"hi\";\n\
         const char *names[] = {\"a\", \"bc\"};\n\
         struct P ps[2] = {{1, 2}, {.y = 5}};\n\
         int shifted = 1 << 3;\n\
         enum E named = EB;\n\
         double neg = -2;\n\
         int *at = &zs[1];\n",
    );
    has(
        &out,
        &[
            "pub const tbl: [3]c_int = [3]c_int{\n    10,\n    20,\n    30,\n};\n",
            "pub export var zs: [4]c_int = [1]c_int{\n    0,\n} ++ @as([3]c_int, @splat(0));\n",
            "pub export var msg: [2:0]u8 = \"hi\".*;\n",
            "pub export var names: [2][*c]const u8 = [2][*c]const u8{\n    \"a\",\n    \"bc\",\n};\n",
            "pub export var ps: [2]struct_P = [2]struct_P{\n    \
             struct_P{\n        .x = 1,\n        .y = 2,\n    },\n    \
             struct_P{\n        .x = 0,\n        .y = 5,\n    },\n};\n",
            "pub export var shifted: c_int = @as(c_int, 1) << @intCast(@as(c_int, 3));\n",
            "pub export var named: enum_E = EB;\n",
            "pub export var neg: f64 = @floatFromInt(-@as(c_int, 2));\n",
            "pub export var at: [*c]c_int = &zs[@as(c_int, 1)];\n",
        ],
    );
}

#[test]
fn an_array_named_by_its_typedef_is_initialized_as_its_declaration_spells_it() {
    // C17 6.7.8p3: a typedef of an array type names that type. Zig keeps the
    // name for the object and spells the elements, and rows of an array of
    // such arrays, as the typedef's declaration does
    // (Translator.transArrayInit); a string literal retypes the object
    // (transTypeInit).
    let out = translate(
        "typedef unsigned char id16[16];\n\
         typedef int pair[2];\n\
         typedef char name4[4];\n\
         typedef void (*fpa[2])(void);\n\
         static void f0(void) {}\n\
         static inline int arrays(void) {\n    \
         id16 x = {1};\n    \
         pair q[2] = {{1}, {2, 3}};\n    \
         name4 n = \"ab\";\n    \
         fpa h = {f0};\n    \
         return x[0] + n[0];\n\
         }\n",
    );
    has(
        &out,
        &[
            "    var x: id16 = [1]u8{\n        1,\n    } ++ @as([15]u8, @splat(0));\n    \
           _ = &x;\n    \
           var q: [2]pair = [2]pair{\n        \
           [1]c_int{\n            1,\n        } ++ @as([1]c_int, @splat(0)),\n        \
           [2]c_int{\n            2,\n            3,\n        },\n    };\n    \
           _ = &q;\n    \
           var n: [4]u8 = \"ab\"[0..2].* ++ @as([2]u8, @splat(0));\n    \
           _ = &n;\n    \
           var h: fpa = [1]?*const fn () callconv(.c) void{\n        f0,\n    } \
           ++ @as([1]?*const fn () callconv(.c) void, @splat(null));\n",
        ],
    );
}

#[test]
fn a_string_literal_needs_no_cast_to_a_const_pointer_object() {
    // C17 6.3.2.1p3: a string literal converts to a pointer to its first
    // element, which Zig writes uncast where the pointee is const
    // (Translator.transImplicitCast), whatever the object's own qualifier.
    let out = translate(
        "static inline int strings(void) {\n    \
         const char *const p = \"x\";\n    \
         const char *q = \"y\";\n    \
         char *const r = \"z\";\n    \
         return p[0] + q[0] + r[0];\n\
         }\n",
    );
    has(
        &out,
        &["    const p: [*c]const u8 = \"x\";\n    \
           _ = &p;\n    \
           var q: [*c]const u8 = \"y\";\n    \
           _ = &q;\n    \
           const r: [*c]u8 = @constCast(\"z\");\n"],
    );
}

#[test]
fn sizeof_is_spelled_as_its_operand() {
    // C17 6.5.3.4p2, p5: `sizeof` is a `size_t` value of its operand's type,
    // `@sizeOf(T)` for a type name and `@sizeOf(@TypeOf(e))` for an
    // expression (Translator.transTypeInfo), converted as a value.
    let out = translate(
        "typedef unsigned short u16;\n\
         typedef int quad[4];\n\
         struct S { int v[4]; long l; };\n\
         static inline unsigned long types(void) {\n    \
         return sizeof(int) + sizeof(u16) + sizeof(const char *) + sizeof(struct S) + sizeof(quad);\n\
         }\n\
         static inline int objects(const struct S *s) {\n    \
         int x = 0;\n    \
         int k = sizeof x + sizeof s->v + sizeof *s + sizeof \"ab\";\n    \
         if (sizeof(u16)) return k;\n    \
         return x < (int)sizeof s->l;\n\
         }\n",
    );
    has(
        &out,
        &[
            "pub fn types() callconv(.c) c_ulong {\n    \
             return (((@sizeOf(c_int) +% @sizeOf(@\"u16\")) +% @sizeOf([*c]const u8)) +% @sizeOf(struct_S)) +% @sizeOf(quad);\n\
             }\n",
            "    var k: c_int = @bitCast(@as(c_uint, @truncate(((@sizeOf(@TypeOf(x)) +% @sizeOf(@TypeOf(s.*.v))) +% @sizeOf(@TypeOf(s.*))) +% @sizeOf(@TypeOf(\"ab\".*)))));\n    \
             _ = &k;\n    \
             if (@sizeOf(@\"u16\") != 0) return k;\n    \
             return @intFromBool(x < @as(c_int, @bitCast(@as(c_uint, @truncate(@sizeOf(@TypeOf(s.*.l)))))));\n\
             }\n",
        ],
    );
}

#[test]
fn arrays_convert_to_pointers_where_they_are_not_indexed() {
    // C17 6.3.2.1p3: a declared array or an array member converts to a
    // pointer to its first element (Translator's array_to_pointer cast);
    // `&a` is the array's address, and a member read through a pointer to
    // a const record is const (C17 6.5.2.3p3), where zig translate-c
    // writes `[*c]u8`, which Zig rejects as discarding the qualifier.
    let out = translate(
        "struct S { int v[4]; char name[8]; };\n\
         int take(const int *);\n\
         int g[4];\n\
         static inline int local(void) {\n    \
         int a[4] = {0};\n    \
         int *p = a;\n    \
         return take(a) + p[0] + *a;\n\
         }\n\
         static inline const char *member(const struct S *s, int i) {\n    \
         return s->name + s->v[i];\n\
         }\n\
         static inline int *assign(struct S *s) {\n    \
         int *q;\n    \
         q = s->v;\n    \
         return *s->v ? q : g;\n\
         }\n\
         static inline int (*address(void))[4] {\n    \
         return &g;\n\
         }\n",
    );
    has(
        &out,
        &[
            "pub fn local() callconv(.c) c_int {\n    \
             var a: [4]c_int = [1]c_int{\n        \
             0,\n    \
             } ++ @as([3]c_int, @splat(0));\n    \
             _ = &a;\n    \
             var p: [*c]c_int = @ptrCast(@alignCast(&a));\n    \
             _ = &p;\n    \
             return (take(@ptrCast(@alignCast(&a))) + p[@as(c_int, 0)]) + @as([*c]c_int, @ptrCast(@alignCast(&a))).*;\n\
             }\n",
            "pub fn member(arg_s: [*c]const struct_S, arg_i: c_int) callconv(.c) [*c]const u8 {\n    \
             var s = arg_s;\n    \
             _ = &s;\n    \
             var i = arg_i;\n    \
             _ = &i;\n    \
             return @as([*c]const u8, @ptrCast(@alignCast(&s.*.name))) + @as(usize, @bitCast(@as(isize, @intCast(s.*.v[@bitCast(@as(isize, @intCast(i)))]))));\n\
             }\n",
            "pub fn assign(arg_s: [*c]struct_S) callconv(.c) [*c]c_int {\n    \
             var s = arg_s;\n    \
             _ = &s;\n    \
             var q: [*c]c_int = undefined;\n    \
             _ = &q;\n    \
             q = @ptrCast(@alignCast(&s.*.v));\n    \
             return if (@as([*c]c_int, @ptrCast(@alignCast(&s.*.v))).* != 0) q else @as([*c]c_int, @ptrCast(@alignCast(&g)));\n\
             }\n",
            "pub fn address() callconv(.c) [*c][4]c_int {\n    \
             return &g;\n\
             }\n",
        ],
    );
}
