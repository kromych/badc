use super::vm_debugger::{CaptureHost, debug_c, find_var};
use crate::{CompileOptions, Compiler, DebugStop, StepMode, StopReason, Target, VmDebugger};

#[test]
fn rich_variable_types_structs_bitfields_arrays_pointers_and_globals() {
    let src = "\
enum Color { RED = 0, GREEN = 1, BLUE = 2 };\n\
struct Flags {\n\
    unsigned a : 3;\n\
    int b : 4;\n\
};\n\
struct Node {\n\
    int val;\n\
    struct Node *next;\n\
};\n\
int g_counter = 77;\n\
int add(int x, int y) { return x + y; }\n\
int inspect(struct Flags fl) {\n\
    static int s_calls = 5;\n\
    _Bool ok = 1;\n\
    char ch = 'A';\n\
    float f = 1.5f;\n\
    double d = 2.25;\n\
    enum Color c = GREEN;\n\
    int arr[3] = {10, 20, 30};\n\
    int mat[2][2] = {{1, 2}, {3, 4}};\n\
    char msg[6] = \"hello\";\n\
    const char *pstr = \"world\";\n\
    struct Node n2 = { 99, 0 };\n\
    struct Node n1 = { 42, &n2 };\n\
    struct Node *head = &n1;\n\
    int (*fn_ptr)(int, int) = add;\n\
    int (*null_fn)(int, int) = 0;\n\
    _Alignas(64) int aligned_val = 1234;\n\
    return fn_ptr(fl.a + s_calls + ok + ch + (int)f + (int)d + c + arr[0] + mat[1][1] + msg[0] + pstr[0] + head->val + aligned_val, null_fn != 0);\n\
}\n\
int main(void) {\n\
    struct Flags fl = { 5, -3 };\n\
    return inspect(fl);\n\
}\n";
    let mut dbg = debug_c(src);
    let bp_line = 29u32;
    let res = dbg.set_breakpoints(&[("main.c".to_string(), bp_line)]);
    assert!(res[0].verified, "breakpoint on return line: {res:?}");

    let stop = dbg.resume(StepMode::Continue, 100_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            ..
        }
    ));

    let vars = dbg.frame_variables(0);
    // Struct-by-value parameter with signed/unsigned bitfields.
    let fl = find_var(&vars.params, "fl");
    assert_eq!(find_var(&fl.children, "a").value, "5");
    assert_eq!(find_var(&fl.children, "b").value, "-3");

    // Scalars, enum, arrays, C-strings, function pointers, over-aligned local, static local.
    assert_eq!(find_var(&vars.locals, "ok").value, "true");
    assert_eq!(find_var(&vars.locals, "ch").value, "65 ('A')");
    assert_eq!(find_var(&vars.locals, "f").value, "1.5");
    assert_eq!(find_var(&vars.locals, "d").value, "2.25");
    assert_eq!(find_var(&vars.locals, "c").value, "GREEN (1)");
    assert_eq!(find_var(&vars.locals, "arr").value, "[10, 20, 30]");
    assert_eq!(find_var(&vars.locals, "mat").value, "[[1, 2], [3, 4]]");
    assert_eq!(find_var(&vars.locals, "msg").value, "\"hello\"");
    assert!(find_var(&vars.locals, "pstr").value.contains("\"world\""));
    assert_eq!(find_var(&vars.locals, "fn_ptr").value, "&add");
    assert_eq!(find_var(&vars.locals, "fn_ptr").type_name, "int (*)(...)");
    assert_eq!(find_var(&vars.locals, "null_fn").value, "NULL");
    assert_eq!(find_var(&vars.locals, "aligned_val").value, "1234");
    assert_eq!(find_var(&vars.locals, "s_calls").value, "5");
    assert_eq!(find_var(&vars.globals, "g_counter").value, "77");

    // Lazy pointer dereference expansion along linked list head -> n1 -> n2.
    let head = find_var(&vars.locals, "head");
    let head_expand = head
        .expand
        .as_ref()
        .expect("head pointer should be expandable");
    let n1_fields = dbg.expand_value(head_expand);
    assert_eq!(find_var(&n1_fields, "val").value, "42");
    let next_ptr = find_var(&n1_fields, "next");
    let next_expand = next_ptr
        .expand
        .as_ref()
        .expect("next pointer should be expandable");
    let n2_fields = dbg.expand_value(next_expand);
    assert_eq!(find_var(&n2_fields, "val").value, "99");
    assert_eq!(find_var(&n2_fields, "next").value, "NULL");
}

#[test]
fn bitfields_of_a_128_bit_type_show_their_full_width() {
    let src = "\
struct Wide {\n\
    unsigned __int128 lo : 70;\n\
    __int128 hi : 58;\n\
};\n\
int main(void) {\n\
    struct Wide w;\n\
    w.lo = ((unsigned __int128)3 << 64) | 0x1234;\n\
    w.hi = -5;\n\
    return (int)(w.lo & 0xff) + (int)w.hi;\n\
}\n";
    let mut dbg = debug_c(src);
    let res = dbg.set_breakpoints(&[("main.c".to_string(), 9)]);
    assert!(res[0].verified);
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            ..
        }
    ));
    let vars = dbg.frame_variables(0);
    let w = find_var(&vars.locals, "w");
    let expected_lo = ((3u128 << 64) | 0x1234u128).to_string();
    assert_eq!(find_var(&w.children, "lo").value, expected_lo);
    assert_eq!(find_var(&w.children, "hi").value, "-5");
}

#[test]
fn pointer_to_array_fn_ptr_array_flex_member_anon_enum_and_vla() {
    let src = "\
struct Packet {\n\
    int len;\n\
    int data[];\n\
};\n\
int add(int a, int b) { return a + b; }\n\
int sub(int a, int b) { return a - b; }\n\
int main(void) {\n\
    int row[3] = { 10, 20, 30 };\n\
    int (*prow)[3] = &row;\n\
    int (*ops[2])(int, int) = { add, sub };\n\
    enum { K_ZERO = 0, K_TWO = 2 } kind = K_TWO;\n\
    struct Packet pkt = { 0 };\n\
    int n = 3;\n\
    int vla[n];\n\
    vla[0] = 7; vla[1] = 8; vla[2] = 9;\n\
    return (*prow)[1] + ops[0](1, 2) + kind + pkt.len + vla[2];\n\
}\n";
    let mut dbg = debug_c(src);
    let res = dbg.set_breakpoints(&[("main.c".to_string(), 16)]);
    assert!(res[0].verified);
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            ..
        }
    ));

    let vars = dbg.frame_variables(0);
    // Pointer to array expands directly to [0], [1], [2].
    let prow = find_var(&vars.locals, "prow");
    let prow_ex = prow.expand.as_ref().expect("prow should be expandable");
    let prow_elems = dbg.expand_value(prow_ex);
    assert_eq!(prow_elems.len(), 3);
    assert_eq!(find_var(&prow_elems, "[0]").value, "10");
    assert_eq!(find_var(&prow_elems, "[2]").value, "30");

    // Array of function pointers displays array dimension and target symbols.
    let ops = find_var(&vars.locals, "ops");
    assert_eq!(ops.type_name, "int (*[2])(...)");
    assert_eq!(find_var(&ops.children, "[0]").value, "&add");
    assert_eq!(find_var(&ops.children, "[1]").value, "&sub");

    // Anonymous enum decodes constant name.
    assert_eq!(find_var(&vars.locals, "kind").value, "K_TWO (2)");

    // Flexible array member renders as [] without out-of-bounds read.
    let pkt = find_var(&vars.locals, "pkt");
    assert_eq!(find_var(&pkt.children, "data").value, "[]");

    // VLA decodes runtime-sized array elements.
    let vla = find_var(&vars.locals, "vla");
    assert_eq!(vla.value, "[7, 8, 9]");
}

#[test]
fn block_scoped_shadowed_and_exited_locals() {
    let src = "\
int main(void) {\n\
    int total = 0;\n\
    {\n\
        int x = 11;\n\
        total += x;\n\
    }\n\
    {\n\
        int x = 22;\n\
        total += x;\n\
    }\n\
    return total;\n\
}\n";
    let mut dbg = debug_c(src);
    let res = dbg.set_breakpoints(&[
        ("main.c".to_string(), 5),
        ("main.c".to_string(), 9),
        ("main.c".to_string(), 11),
    ]);
    assert!(res.iter().all(|r| r.verified));

    // Inside first block: only first x == 11.
    let _ = dbg.resume(StepMode::Continue, 10_000).unwrap();
    let v1 = dbg.frame_variables(0);
    let xs1: Vec<_> = v1.locals.iter().filter(|v| v.name == "x").collect();
    assert_eq!(xs1.len(), 1);
    assert_eq!(xs1[0].value, "11");

    // Inside second block: first x exited, only second x == 22.
    let _ = dbg.resume(StepMode::Continue, 10_000).unwrap();
    let v2 = dbg.frame_variables(0);
    let xs2: Vec<_> = v2.locals.iter().filter(|v| v.name == "x").collect();
    assert_eq!(xs2.len(), 1);
    assert_eq!(xs2[0].value, "22");

    // After both blocks: neither x is visible.
    let _ = dbg.resume(StepMode::Continue, 10_000).unwrap();
    let v3 = dbg.frame_variables(0);
    assert!(v3.locals.iter().all(|v| v.name != "x"));
}

#[test]
fn deeply_nested_unions_and_multidim_arrays_stay_bounded() {
    let mut union_src = String::from("union U0 { int x; };\n");
    for i in 1..=10 {
        union_src.push_str(&format!("union U{i} {{ union U{} a, b, c, d; }};\n", i - 1));
    }
    union_src.push_str(
        "int main(void) {\n    union U10 u = {0};\n    return u.a.a.a.a.a.a.a.a.a.a.x;\n}\n",
    );

    let mut dbg = debug_c(&union_src);
    let stop = dbg.resume(StepMode::StartPaused, 1000).unwrap();
    assert!(matches!(stop, DebugStop::Paused { .. }));
    let vars = dbg.frame_variables(0);
    let u = vars.locals.iter().find(|v| v.name == "u").expect("u local");
    assert!(
        u.value.len() < 8192,
        "deep union summary exploded: {} bytes",
        u.value.len()
    );
    let d3 = &u.children[0].children[0].children[0];
    assert_eq!(d3.value, "{...}");
    let exp = d3
        .expand
        .as_ref()
        .expect("depth-3 union should be lazily expandable");
    let expanded = dbg.expand_value(exp);
    assert_eq!(expanded.len(), 4);

    let arr_src = "int main(void) {\n    char a[2][2][2][2][2][2][2][2][2][2][2][2][2][2][2][2];\n    a[0][0][0][0][0][0][0][0][0][0][0][0][0][0][0][0] = 7;\n    return a[0][0][0][0][0][0][0][0][0][0][0][0][0][0][0][0];\n}\n";
    let mut adbg = debug_c(arr_src);
    adbg.set_breakpoints(&[("main.c".to_string(), 4)]);
    let astop = adbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(astop, DebugStop::Paused { .. }));
    let avars = adbg.frame_variables(0);
    let a = avars
        .locals
        .iter()
        .find(|v| v.name == "a")
        .expect("a local");
    assert!(
        a.value.len() < 4096,
        "16D array summary exploded: {} bytes",
        a.value.len()
    );
    let ad3 = &a.children[0].children[0].children[0];
    assert_eq!(ad3.value, "[... (2)]");
    let aexp = ad3
        .expand
        .as_ref()
        .expect("depth-3 array should be lazily expandable");
    let wide = crate::badc_backend::vm::ExpandRef {
        unit_idx: aexp.unit_idx,
        type_tag: aexp.type_tag,
        addr: aexp.addr,
        array_dims: vec![6; 16],
        fn_ptr_indirection: 0,
    };
    let expanded_wide = adbg.expand_value(&wide);
    assert_eq!(expanded_wide.len(), 6);
}

#[cfg(feature = "modula2")]
#[test]
fn modula2_cyclic_pointer_and_internal_stdlib_filter() {
    use crate::m2;
    let src = "\
MODULE Cyc;\n\
FROM InOut IMPORT WriteLn;\n\
TYPE\n\
  SelfPtr = POINTER TO SelfPtr;\n\
  Empty = RECORD END;\n\
  HugeZero = ARRAY [1..1000000000], [1..1000000000] OF Empty;\n\
VAR\n\
  p: SelfPtr;\n\
  z: HugeZero;\n\
BEGIN\n\
  p := NIL;\n\
  WriteLn\n\
END Cyc.\n";
    let mut opts = m2::CompileOptions {
        target: Target::LinuxX64,
        ..Default::default()
    };
    opts.source_names.push((1, "Cyc.mod".to_string()));
    let unit = m2::parse_with_options(src, opts.parse.clone().with_unit(1)).expect("parse m2");
    let prog = m2::compile_parsed_modules(&[], &[], Some(&unit), opts).expect("compile m2");
    let p_sym = prog
        .symbols
        .iter()
        .find(|s| s.name == "Cyc.p")
        .expect("Cyc.p symbol");
    assert!(
        !crate::badc_codegen::types::is_struct_ty(p_sym.type_),
        "cyclic pointer tag escaped into struct band: {}",
        p_sym.type_
    );
    let mut dbg = VmDebugger::with_host(prog, CaptureHost::default()).with_user_files(["Cyc.mod"]);
    let res = dbg.set_breakpoints(&[("Cyc.mod".to_string(), 12)]);
    assert!(res[0].verified, "breakpoint: {res:?}");
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Paused { .. }));
    let vars = dbg.frame_variables(0);
    let pv = find_var(&vars.globals, "Cyc.p");
    assert_eq!(pv.type_name, "void*");
    assert_eq!(pv.value, "NULL");
    let zv = find_var(&vars.globals, "Cyc.z");
    assert_eq!(zv.value, "[]");
    assert_eq!(
        vars.globals.len(),
        2,
        "only the two declared globals should be visible: {:?}",
        vars.globals
    );
}

#[cfg(feature = "hare")]
#[test]
fn hare_cyclic_ptr_u64_enum_and_static_local() {
    use crate::hare;
    let src = "\
type selfptr = nullable *selfptr;\n\
type big = enum u64 { TOP = 9223372036854775808u64 };\n\
type color = enum u8 { RED = 0, GREEN = 1, BLUE = 2 };\n\
let g_cyc: selfptr = null;\n\
let g_top: big = big::TOP;\n\
let g_empty: [0]int = [];\n\
let g_colors: [2]color = [color::RED, color::BLUE];\n\
@test fn dropped_test() void = {\n\
\tstatic let test_only: int = 777;\n\
\tlet _ = test_only;\n\
};\n\
fn helper() int = {\n\
\tstatic let hidden: int = 123;\n\
\tlet cp: *color = &g_colors[0];\n\
\thidden += 1;\n\
\treturn hidden + (*cp: int);\n\
};\n\
export fn main() void = {\n\
\tlet _ = helper();\n\
\tlet _ = g_top;\n\
\tlet _ = len(g_empty);\n\
};\n";
    let mut opts = hare::CheckOptions::new(Target::LinuxX64);
    opts.emit_native_init_funcs = true;
    opts.runtime_fallback = true;
    let out = hare::compile(&[("main.ha", src)], opts).expect("compile hare");
    let cyc_sym = out
        .program
        .symbols
        .iter()
        .find(|s| s.name == "g_cyc")
        .expect("g_cyc symbol");
    assert!(
        !crate::badc_codegen::types::is_struct_ty(cyc_sym.type_),
        "cyclic pointer tag escaped into struct band: {}",
        cyc_sym.type_
    );
    // A static local of a function the unit does not lower keeps its
    // storage, and no debugger lists it.
    let test_only = (out.program.symbols.iter())
        .find(|s| s.name == "test_only")
        .expect("test_only symbol");
    assert!(
        test_only.defined_here && test_only.artificial,
        "{test_only:?}"
    );
    assert!(test_only.link_name().starts_with(".static.test_only."));
    let mut dbg =
        VmDebugger::with_host(out.program, CaptureHost::default()).with_user_files(["main.ha"]);
    let res = dbg.set_breakpoints(&[("main.ha".to_string(), 16), ("main.ha".to_string(), 20)]);
    assert!(res[0].verified && res[1].verified, "breakpoints: {res:?}");

    // Stop inside helper() at `return hidden + (*cp: int);` (line 16).
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Paused { .. }));
    let hvars = dbg.frame_variables(0);
    let hidden = find_var(&hvars.locals, "hidden");
    assert_eq!(hidden.value, "124");
    assert!(
        hidden.type_name.starts_with("static "),
        "expected static local type prefix, got {}",
        hidden.type_name
    );
    assert!(
        hvars
            .globals
            .iter()
            .all(|g| g.name != "hidden" && g.name != "test_only"),
        "static local leaked into globals: {:?}",
        hvars.globals
    );
    // A pointer to and an array of an 8-bit enumeration show its constants.
    let cp = find_var(&hvars.locals, "cp");
    assert!(
        cp.value.contains("(-> RED (0))"),
        "8-bit enum pointer misdecoded as string: {:?}",
        cp
    );
    let g_colors = find_var(&hvars.globals, "g_colors");
    assert_eq!(g_colors.value, "[RED (0), BLUE (2)]");
    // A zero-length global array shows no element.
    let g_empty = find_var(&hvars.globals, "g_empty");
    assert_eq!(g_empty.value, "[]");
    assert_eq!(find_var(&hvars.globals, "g_cyc").type_name, "selfptr");
    assert_eq!(find_var(&hvars.globals, "g_cyc").value, "NULL");
    assert_eq!(
        find_var(&hvars.globals, "g_top").value,
        "TOP (9223372036854775808)"
    );

    // The caller's frame lists no static local of `helper`.
    let mvars = dbg.frame_variables(1);
    assert!(
        mvars.locals.iter().all(|v| v.name != "hidden"),
        "helper static local leaked into main: {:?}",
        mvars.locals
    );

    // Continue to main() line 20 and exit cleanly.
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Paused { .. }));
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Exited { code: 0, .. }));
}

#[test]
fn c_literal_storage_is_not_listed_and_zero_length_arrays_show_empty() {
    let src = "\
const char *g_str = \"hello\";\n\
int *g_cl = (int[]){ 10, 20 };\n\
int g_zero[0];\n\
int main(void) {\n\
    const char *fn_name = __func__;\n\
    int local_zero[0];\n\
    return (int)g_str[0] + g_cl[1] + (int)fn_name[0] + (int)(local_zero == g_zero);\n\
}\n";
    let mut dbg = debug_c(src);
    let res = dbg.set_breakpoints(&[("main.c".to_string(), 7)]);
    assert!(res[0].verified);
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Paused { .. }));
    let vars = dbg.frame_variables(0);
    assert!(
        vars.globals
            .iter()
            .all(|g| !g.name.starts_with("__compound")
                && !g.name.starts_with("__func__")
                && !g.name.starts_with("__FUNCTION__")),
        "synthetic C literal leaked into globals: {:?}",
        vars.globals
    );
    assert_eq!(find_var(&vars.globals, "g_zero").value, "[]");
    assert_eq!(find_var(&vars.locals, "local_zero").value, "[]");
}

#[test]
fn c_static_locals_over_shadowed_names_and_huge_arrays_show_their_own_types() {
    let src = "\
struct Empty {};\n\
int x[0];\n\
int s_zero = 42;\n\
struct Empty g_huge[4294967296LL];\n\
struct Empty g_huge1[4294967297LL];\n\
int take_param(int x) {\n\
    return x;\n\
}\n\
int check_shadow_local(void) {\n\
    int x = (int)sizeof(x);\n\
    return x;\n\
}\n\
int main(void) {\n\
    static int s_zero[0];\n\
    static int x = 42;\n\
    struct Empty l_huge[4294967296LL];\n\
    struct Empty l_huge1[4294967297LL];\n\
    struct Empty m_huge[2][4294967296LL];\n\
    int (*p_unsized)[] = 0;\n\
    int p = take_param(77);\n\
    int sz = check_shadow_local();\n\
    return p + sz + x + (int)(s_zero != 0) + (int)(l_huge == g_huge) + (int)(l_huge1 == g_huge1) + (int)(m_huge[0] == g_huge) + (int)(p_unsized == 0);\n\
}\n";
    let mut dbg = debug_c(src);
    let res = dbg.set_breakpoints(&[("main.c".to_string(), 22)]);
    assert!(res[0].verified, "breakpoint: {res:?}");
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Paused { .. }));

    let vars = dbg.frame_variables(0);
    // A static zero-length array shadowing a global `int` shows as an array.
    let sz_var = find_var(&vars.locals, "s_zero");
    assert_eq!(sz_var.value, "[]");
    assert_eq!(sz_var.type_name, "static int[]");
    // A static `int` shadowing a file-scope `int x[0]` shows as an `int`.
    let x_var = find_var(&vars.locals, "x");
    assert_eq!(x_var.value, "42");
    assert_eq!(x_var.type_name, "static int");
    // A parameter and a local shadowing `int x[0]` have their own types.
    assert_eq!(find_var(&vars.locals, "p").value, "77");
    assert_eq!(find_var(&vars.locals, "sz").value, "4");
    // An array of more than `u32::MAX` empty structs shows its extent as unknown.
    for name in ["g_huge", "g_huge1"] {
        let gv = find_var(&vars.globals, name);
        assert_eq!(gv.value, "[]", "{name}: {gv:?}");
        assert_eq!(gv.type_name, "struct Empty[]", "{name}: {gv:?}");
    }
    for name in ["l_huge", "l_huge1", "m_huge"] {
        let lv = find_var(&vars.locals, name);
        assert_eq!(lv.value, "[]", "{name}: {lv:?}");
        assert_eq!(lv.type_name, "struct Empty[]", "{name}: {lv:?}");
    }

    // A pointer to an array of unknown size dereferences to `int[]`.
    let p_unsized_src = "\
int arr[2] = { 1, 2 };\n\
int main(void) {\n\
    int (*pu)[] = &arr;\n\
    return (*pu)[0];\n\
}\n";
    let prog = Compiler::with_options(
        p_unsized_src.to_string(),
        Target::LinuxX64,
        CompileOptions::default().with_source_label("main.c"),
    )
    .compile()
    .expect("compile unsized ptr");
    let pu_pointee = prog.quals.pointee_ty(
        prog.variables
            .iter()
            .find(|v| v.name == "pu")
            .expect("pu var")
            .type_tag,
    );
    let mut udbg = VmDebugger::with_host(prog, CaptureHost::default()).with_user_files(["main.c"]);
    udbg.set_breakpoints(&[("main.c".to_string(), 4)]);
    let _ = udbg.resume(StepMode::Continue, 10_000).unwrap();
    let uvars = udbg.frame_variables(0);
    let arr_addr = find_var(&uvars.globals, "arr").addr.expect("arr addr");
    let pu_children = udbg.expand_value(&crate::badc_backend::vm::ExpandRef {
        unit_idx: 0,
        type_tag: pu_pointee,
        addr: arr_addr,
        array_dims: Vec::new(),
        fn_ptr_indirection: 0,
    });
    assert_eq!(pu_children.len(), 1);
    assert_eq!(pu_children[0].type_name, "int[]");
    assert_eq!(pu_children[0].value, "[]");
}

/// Debug `src` compiled for `target`, its source named `main.c`.
fn debug_c_for(src: &str, target: Target) -> VmDebugger<CaptureHost> {
    let opts = CompileOptions::default().with_source_label("main.c");
    let prog = Compiler::with_options(src.to_string(), target, opts)
        .compile()
        .expect("compile C test source");
    VmDebugger::with_host(prog, CaptureHost::default()).with_user_files(["main.c"])
}

const SVE_PARAMETERS: &str = "\
#include <arm_sve.h>\n\
static svint32_t scale(svint32_t v, svbool_t keep, int k) {\n\
    svint32_t local = svmul_n_s32_x(keep, v, k);\n\
    return local;\n\
}\n\
int main(void) {\n\
    svbool_t all = svptrue_b32();\n\
    svint32_t r = scale(svindex_s32(1, 1), all, 3);\n\
    return (int)svaddv_s32(all, r);\n\
}\n";

/// An SVE parameter or local lives in storage of the vector length the
/// frame reaches through a slot; it shows as its type with one value per
/// lane, a predicate one byte per byte of a vector's eight.
#[cfg(feature = "headers")]
#[test]
fn sve_parameters_and_locals_show_their_lanes() {
    let mut dbg = debug_c_for(SVE_PARAMETERS, Target::LinuxAarch64).with_sve_vector_bits(128);
    stop_at_in(&mut dbg, "main.c", 4);
    let vars = dbg.frame_variables(0);
    let v = find_var(&vars.params, "v");
    assert_eq!(
        (v.type_name.as_str(), v.value.as_str()),
        ("__SVInt32_t", "[1, 2, 3, 4]")
    );
    let keep = find_var(&vars.params, "keep");
    assert_eq!(keep.type_name, "__SVBool_t");
    assert_eq!(keep.value, "[0x11, 0x11]");
    assert_eq!(find_var(&vars.params, "k").value, "3");
    let local = find_var(&vars.locals, "local");
    assert_eq!(local.value, "[3, 6, 9, 12]");
    assert_eq!(find_var(&local.children, "[3]").value, "12");
}

/// DWARF describes each parameter of a function with SVE parameters, in
/// order, so a debugger reading it shows the function's arity.
#[cfg(feature = "debuginfo")]
#[test]
fn sve_parameters_are_formal_parameters_in_dwarf() {
    let prog = Compiler::with_options(
        SVE_PARAMETERS.to_string(),
        Target::LinuxAarch64,
        CompileOptions::default().with_source_label("main.c"),
    )
    .compile()
    .expect("compile");
    let info = crate::badc_backend::elf_debug_info(&prog, Target::LinuxAarch64);
    let scale = (info.units.iter())
        .flat_map(|u| u.functions.iter())
        .find(|f| f.name == "scale")
        .expect("`scale` subprogram");
    let params: Vec<&str> = (scale.scope.variables.iter())
        .filter(|v| v.is_parameter)
        .map(|v| v.name.as_str())
        .collect();
    assert_eq!(params, ["v", "keep", "k"]);
}

/// The values of the locals named `name` the frame lists, in order.
fn values_of(vars: &[crate::DebugVar], name: &str) -> Vec<String> {
    (vars.iter())
        .filter(|v| v.name == name)
        .map(|v| v.value.clone())
        .collect()
}

/// The frame lists the bindings in scope at its line (C99 6.2.1p4): a
/// block's local from its declaration to the block's end, and of a name
/// declared again in an inner block only the inner binding, static
/// locals alike.
#[test]
fn c_frame_lists_the_bindings_in_scope_at_the_line() {
    let src = "\
int main(void) {\n\
    int x = 1;\n\
    int total = 0;\n\
    {\n\
        total += x;\n\
        int x = 2;\n\
        static int s = 5;\n\
        int y = x + s;\n\
        total += y;\n\
    }\n\
    total += x;\n\
    return total;\n\
}\n";
    let mut dbg = debug_c(src);
    let seen: Vec<_> = (locals_at(&mut dbg, "main.c", &[5, 9, 11]).iter())
        .map(|l| (values_of(l, "x"), values_of(l, "y"), values_of(l, "s")))
        .collect();
    let v = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(
        seen[0],
        (v(&["1"]), v(&[]), v(&[])),
        "before the inner declarations"
    );
    assert_eq!(
        seen[1],
        (v(&["2"]), v(&["7"]), v(&["5"])),
        "in the inner block"
    );
    assert_eq!(
        seen[2],
        (v(&["1"]), v(&[]), v(&[])),
        "after the inner block"
    );
}

#[cfg(feature = "hare")]
fn hare_program(src: &str) -> crate::Program {
    let mut opts = crate::hare::CheckOptions::new(Target::LinuxX64);
    opts.emit_native_init_funcs = true;
    opts.runtime_fallback = true;
    crate::hare::compile(&[("main.ha", src)], opts)
        .expect("compile hare")
        .program
}

#[cfg(feature = "hare")]
fn debug_hare(src: &str) -> VmDebugger<CaptureHost> {
    VmDebugger::with_host(hare_program(src), CaptureHost::default()).with_user_files(["main.ha"])
}

#[cfg(feature = "c3")]
fn c3_program(sources: &[(&str, &str)]) -> crate::Program {
    use crate::c3::{self, LineMap, SourceUnit};
    let units: Vec<SourceUnit> = (sources.iter())
        .map(|(name, src)| SourceUnit {
            default_module: name.trim_end_matches(".c3").to_string(),
            file_name: name.to_string(),
            external_only: false,
            is_stdlib: false,
            is_interface: false,
            file: c3::parse(src).expect("parse c3"),
        })
        .collect();
    let maps = (sources.iter())
        .map(|(name, src)| (name.to_string(), LineMap::new(src)))
        .collect();
    let texts = sources.iter().map(|(_, src)| src.to_string()).collect();
    let opts = c3::CompileOptions::default()
        .with_target(Target::LinuxX64)
        .with_stdlib(false)
        .with_debug_sources(maps)
        .with_debug_texts(texts);
    c3::compile_units(&units, &opts).expect("compile c3")
}

#[cfg(feature = "c3")]
fn debug_c3(src: &str) -> VmDebugger<CaptureHost> {
    let prog = c3_program(&[("main.c3", src)]);
    VmDebugger::with_host(prog, CaptureHost::default()).with_user_files(["main.c3"])
}

#[cfg(feature = "modula2")]
fn m2_program(src: &str) -> crate::Program {
    let mut opts = crate::m2::CompileOptions {
        target: Target::LinuxX64,
        ..Default::default()
    };
    opts.source_names.push((1, "Main.mod".to_string()));
    let unit = crate::m2::parse_with_options(src, opts.parse.clone().with_unit(1)).expect("parse");
    crate::m2::compile_parsed_modules(&[], &[], Some(&unit), opts).expect("compile m2")
}

#[cfg(feature = "modula2")]
fn debug_m2(src: &str) -> VmDebugger<CaptureHost> {
    VmDebugger::with_host(m2_program(src), CaptureHost::default()).with_user_files(["Main.mod"])
}

/// Continue to each of `lines` in `file` in turn and take the frame's
/// locals there.
fn locals_at(
    dbg: &mut VmDebugger<CaptureHost>,
    file: &str,
    lines: &[u32],
) -> Vec<Vec<crate::DebugVar>> {
    let bps: Vec<(String, u32)> = lines.iter().map(|&l| (file.to_string(), l)).collect();
    let res = dbg.set_breakpoints(&bps);
    assert!(res.iter().all(|r| r.verified), "{res:?}");
    (lines.iter())
        .map(|_| {
            let stop = dbg.resume(StepMode::Continue, 100_000).unwrap();
            assert!(matches!(stop, DebugStop::Paused { .. }), "{stop:?}");
            dbg.frame_variables(0).locals
        })
        .collect()
}

/// A Hare binding is in scope from its declaration to the end of its
/// block; one declared again hides the outer for the rest of the block.
#[cfg(feature = "hare")]
#[test]
fn hare_frame_lists_the_bindings_in_scope_at_the_line() {
    let src = "\
export fn main() void = {\n\
\tlet x = 1;\n\
\tlet total = 0;\n\
\t{\n\
\t\ttotal += x;\n\
\t\tlet x = 2;\n\
\t\tstatic let s: int = 5;\n\
\t\tlet y = x + s;\n\
\t\ttotal += y;\n\
\t};\n\
\ttotal += x;\n\
\tassert(total == 9);\n\
};\n";
    let mut dbg = debug_hare(src);
    let seen = locals_at(&mut dbg, "main.ha", &[5, 9, 11]);
    let names = |vars: &[crate::DebugVar]| -> Vec<(String, String)> {
        (vars.iter())
            .filter(|v| ["x", "y", "s"].contains(&v.name.as_str()))
            .map(|v| (v.name.clone(), v.value.clone()))
            .collect()
    };
    let pairs = |p: &[(&str, &str)]| -> Vec<(String, String)> {
        p.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    };
    assert_eq!(names(&seen[0]), pairs(&[("x", "1")]));
    let mut inner = names(&seen[1]);
    inner.sort();
    assert_eq!(inner, pairs(&[("s", "5"), ("x", "2"), ("y", "7")]));
    assert_eq!(names(&seen[2]), pairs(&[("x", "1")]));
}

/// A C3 local is in scope from its declaration to the end of its block,
/// so of two sibling blocks declaring a name only the enclosing one's
/// binding is listed.
#[cfg(feature = "c3")]
#[test]
fn c3_frame_lists_the_bindings_in_scope_at_the_line() {
    let src = "\
module main;\n\
fn int main() {\n\
    int total = 0;\n\
    {\n\
        total += 1;\n\
        int y = 10;\n\
        total += y;\n\
    }\n\
    {\n\
        int y = 20;\n\
        total += y;\n\
    }\n\
    return total;\n\
}\n";
    let mut dbg = debug_c3(src);
    let seen = locals_at(&mut dbg, "main.c3", &[5, 7, 11, 13]);
    let ys: Vec<Vec<String>> = seen.iter().map(|l| values_of(l, "y")).collect();
    let v = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(ys, [v(&[]), v(&["10"]), v(&["20"]), v(&[])]);
}

/// A Hare value shows the type its declaration names: an alias as
/// written, structurally equal aliases apart, a primitive by its own name
/// whatever aliases it, a tuple, slice or function pointer by its
/// structure; a tagged union shows the member its tag selects.
#[cfg(feature = "hare")]
#[test]
fn hare_values_show_their_declared_types() {
    let src = "\
type myint = int;\n\
type a = struct { x: int };\n\
type b = struct { x: int };\n\
type pair = (int, str);\n\
type num = (int | f64 | str);\n\
type u = union { i: i32, f: f32 };\n\
type sel = enum { ONE = 1, TWO = 2 };\n\
fn add(x: int, y: int) int = x + y;\n\
let g_fn: *fn(x: int, y: int) int = &add;\n\
@threadlocal let g_tls: int = 42;\n\
export fn main() void = {\n\
\tlet i: int = 3;\n\
\tlet m: myint = 4;\n\
\tlet va = a { x = 1 };\n\
\tlet vb = b { x = 2 };\n\
\tlet t: (int, str) = (7, \"seven\");\n\
\tlet p: pair = (8, \"eight\");\n\
\tlet n: num = 9.5;\n\
\tlet un = u { i = 10 };\n\
\tlet f: *fn(x: int, y: int) int = &add;\n\
\tlet s: []int = [1, 2, 3];\n\
\tlet arr: [3]u8 = [1, 2, 3];\n\
\tlet e = sel::TWO;\n\
\tassert(f(i, m) + g_fn(va.x, vb.x) + t.0 + p.0 + un.i: int + len(s): int + arr[0]: int + e: int + g_tls > 0);\n\
\tassert(n is f64);\n\
};\n";
    let mut dbg = debug_hare(src);
    let vars = {
        stop_at_in(&mut dbg, "main.ha", 24);
        dbg.frame_variables(0)
    };
    let ty = |name: &str| find_var(&vars.locals, name).type_name.clone();
    let val = |name: &str| find_var(&vars.locals, name).value.clone();
    assert_eq!((ty("i"), val("i")), ("int".into(), "3".into()));
    assert_eq!((ty("m"), val("m")), ("myint".into(), "4".into()));
    assert_eq!((ty("va"), ty("vb")), ("a".into(), "b".into()));
    assert_eq!(ty("t"), "(int, str)");
    let t = find_var(&vars.locals, "t");
    assert_eq!(find_var(&t.children, "1").value, "\"seven\"");
    assert_eq!(ty("p"), "pair");
    assert_eq!(ty("n"), "num");
    let n = find_var(&vars.locals, "n");
    let members: Vec<&str> = n.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(members, ["tag", "f64"]);
    assert_eq!(find_var(&n.children, "f64").value, "9.5");
    assert_eq!(ty("un"), "u");
    assert_eq!(ty("f"), "int (*)(...)");
    assert_eq!(val("f"), "&add");
    assert_eq!(ty("s"), "[]int");
    assert_eq!(
        find_var(&find_var(&vars.locals, "s").children, "length").value,
        "3"
    );
    assert_eq!(
        (ty("arr"), val("arr")),
        ("u8[3]".into(), "[1, 2, 3]".into())
    );
    assert_eq!((ty("e"), val("e")), ("sel".into(), "TWO (2)".into()));
    let g_fn = find_var(&vars.globals, "g_fn");
    assert_eq!(g_fn.type_name, "int (*)(...)");
    assert_eq!(g_fn.value, "&add");
    let g_tls = find_var(&vars.globals, "g_tls");
    assert_eq!(
        (g_tls.type_name.as_str(), g_tls.value.as_str()),
        ("_Thread_local int", "42")
    );
}

/// Stop at the first breakpoint on `line` of `file`.
fn stop_at_in(dbg: &mut VmDebugger<CaptureHost>, file: &str, line: u32) {
    let res = dbg.set_breakpoints(&[(file.to_string(), line)]);
    assert!(res[0].verified, "breakpoint at {file}:{line}: {res:?}");
    let stop = dbg.resume(StepMode::Continue, 100_000).unwrap();
    assert!(matches!(stop, DebugStop::Paused { .. }), "{stop:?}");
}

#[test]
fn function_labels_do_not_replace_source_names_in_the_debugger() {
    let mut dbg = debug_c(
        "static int add(int) __asm__(\"local.add.1\");\n\
         static int add(int n) {\n\
             return n + 1;\n\
         }\n\
         int (*op)(int) = add;\n\
         int main(void) { return op(4); }\n",
    );
    stop_at_in(&mut dbg, "main.c", 3);
    assert_eq!(dbg.stack_frames()[0].function, "add");
    assert_eq!(
        find_var(&dbg.frame_variables(0).globals, "op").value,
        "&add"
    );
}

#[cfg(feature = "modula2")]
const M2_VALUES: &str = "\
MODULE Main;\n\
TYPE\n\
  Color = (Red, Green, Blue);\n\
  Pt = RECORD x: INTEGER; y: LONGREAL END;\n\
  Index = [0..9];\n\
  Big = SET OF [0..99];\n\
  Shape = RECORD\n\
    CASE kind: CARDINAL OF\n\
      0: radius: INTEGER |\n\
      1: w, h: INTEGER\n\
    END\n\
  END;\n\
  BinOp = PROCEDURE(INTEGER, INTEGER): INTEGER;\n\
VAR\n\
  gPt: Pt;\n\
  gOp: BinOp;\n\
  gCol: Color;\n\
  gBig: Big;\n\
  gZ: COMPLEX;\n\
  gIdx: Index;\n\
  gShape: Shape;\n\
  gAnon: RECORD a: CHAR; b: BOOLEAN END;\n\
  gArr: ARRAY [0..2] OF INTEGER;\n\
PROCEDURE Add(a, b: INTEGER): INTEGER;\n\
BEGIN RETURN a + b END Add;\n\
PROCEDURE Sum(VAR xs: ARRAY OF INTEGER): INTEGER;\n\
VAR i, s: INTEGER;\n\
BEGIN\n\
  s := 0;\n\
  FOR i := 0 TO VAL(INTEGER, HIGH(xs)) DO s := s + xs[i] END;\n\
  RETURN s\n\
END Sum;\n\
PROCEDURE Outer(): INTEGER;\n\
VAR c: CHAR; flag: BOOLEAN; n: INTEGER;\n\
  PROCEDURE Inner(): INTEGER;\n\
  BEGIN\n\
    IF flag THEN RETURN VAL(INTEGER, ORD(c)) + n ELSE RETURN 0 END\n\
  END Inner;\n\
BEGIN\n\
  c := 'A'; flag := TRUE; n := 7;\n\
  RETURN Inner()\n\
END Outer;\n\
BEGIN\n\
  gPt.x := 3; gPt.y := 2.5; gOp := Add; gCol := Blue;\n\
  gBig := Big{1, 70}; gZ := CMPLX(1.5, -2.0); gIdx := 4;\n\
  gShape.kind := 1; gShape.w := 5; gShape.h := 6;\n\
  gAnon.a := 'z'; gAnon.b := TRUE;\n\
  gArr[0] := 10; gArr[1] := 20; gArr[2] := 30;\n\
  gIdx := Sum(gArr) + Outer() + gOp(1, 2)\n\
END Main.\n";

/// A nested procedure's captured variables live in its parent's capture
/// frame, each at the offset its type's alignment gives it; the parent's
/// frame shows them with their values.
#[cfg(feature = "modula2")]
#[test]
fn modula2_captured_variables_show_in_their_procedures_frame() {
    let mut dbg = debug_m2(M2_VALUES);
    stop_at_in(&mut dbg, "Main.mod", 37);
    let frames = dbg.stack_frames();
    assert_eq!(frames[0].function, "Inner");
    assert_eq!(frames[1].function, "Outer");
    let outer = dbg.frame_variables(1);
    assert_eq!(find_var(&outer.locals, "c").value, "65 ('A')");
    assert_eq!(find_var(&outer.locals, "flag").value, "true");
    assert_eq!(find_var(&outer.locals, "n").value, "7");
}

/// Modula-2 values show the type their declaration names: a record or
/// enumeration by its identifier, an anonymous record by its structure, a
/// procedure variable as a function pointer; a multi-word set as its
/// words, a variant record with each variant's fields, an open array
/// parameter as its elements up to its `HIGH`.
#[cfg(feature = "modula2")]
#[test]
fn modula2_values_show_their_declared_types() {
    let mut dbg = debug_m2(M2_VALUES);
    stop_at_in(&mut dbg, "Main.mod", 31);
    let vars = dbg.frame_variables(0);
    let g = |name: &str| find_var(&vars.globals, name);
    assert_eq!(g("Main.gPt").type_name, "Pt");
    assert_eq!(find_var(&g("Main.gPt").children, "y").value, "2.5");
    assert_eq!(
        (
            g("Main.gCol").type_name.as_str(),
            g("Main.gCol").value.as_str()
        ),
        ("Color", "Blue (2)")
    );
    assert_eq!(g("Main.gOp").type_name, "int (*)(...)");
    assert_eq!(g("Main.gOp").value, "&Add");
    assert_eq!(
        g("Main.gBig").value,
        format!("[{}, {}]", 1u64 << 1, 1u64 << (70 - 64))
    );
    assert_eq!(g("Main.gZ").type_name, "COMPLEX");
    assert_eq!(g("Main.gZ").value, "{ re = 1.5, im = -2 }");
    assert_eq!(g("Main.gIdx").value, "4");
    assert_eq!(g("Main.gAnon").type_name, "RECORD a: CHAR; b: BOOLEAN END");
    let shape = g("Main.gShape");
    assert_eq!(find_var(&shape.children, "w").value, "5");
    assert_eq!(find_var(&shape.children, "h").value, "6");
    let xs = find_var(&vars.params, "xs");
    assert_eq!(
        (xs.type_name.as_str(), xs.value.as_str()),
        ("int[3]", "[10, 20, 30]")
    );
}

/// C3 values show the type their declaration names and their contents: a
/// distinct type and a primitive by their own names, a slice as its
/// pointer and length, `String` as text, an optional as its value and
/// fault, `any` and an interface as their pointer and type id, a
/// bitstruct by its fields, a vector by its lanes, and a function pointer
/// alike in a local, a global and a member.
#[cfg(feature = "c3")]
#[test]
fn c3_values_show_their_declared_types() {
    let src = "\
module main;\n\
typedef Meters = int;\n\
alias IntOp = fn int(int, int);\n\
bitstruct Flags : uint { uint kind : 0..3; bool active : 4; }\n\
interface Shape { fn int area(); }\n\
struct Rect (Shape) { int w; int h; }\n\
fn int Rect.area(&self) => self.w * self.h;\n\
struct Ops { IntOp op; int bias; }\n\
fn int add(int a, int b) => a + b;\n\
IntOp g_op = &add;\n\
fn int? half(int x) { if (x % 2 != 0) return NOT_EVEN?; return x / 2; }\n\
faultdef NOT_EVEN;\n\
fn int main() {\n\
    Meters m = 5;\n\
    uint u = 6;\n\
    int[3] arr = { 1, 2, 3 };\n\
    int[] sl = &arr;\n\
    String text = \"hey\";\n\
    int? opt = half(8);\n\
    Flags f;\n\
    f.kind = 5;\n\
    f.active = true;\n\
    Rect r = { 3, 4 };\n\
    Shape sh = &r;\n\
    any a = &r;\n\
    int[<4>] vec = { 1, 2, 3, 4 };\n\
    IntOp op = &add;\n\
    Ops ops = { &add, 1 };\n\
    int got = op(1, 2) + g_op(3, 4) + ops.op(5, 6) + (int)sl.len + sh.area() + vec[3] + (int)m + (int)u;\n\
    return got + (opt ?? 0) + (int)f.kind + (a.type == Rect::typeid ? 1 : 0) + (int)text.len;\n\
}\n";
    let mut dbg = debug_c3(src);
    stop_at_in(&mut dbg, "main.c3", 30);
    let vars = dbg.frame_variables(0);
    let l = |name: &str| find_var(&vars.locals, name);
    assert_eq!(
        (l("m").type_name.as_str(), l("m").value.as_str()),
        ("main::Meters", "5")
    );
    assert_eq!(
        (l("u").type_name.as_str(), l("u").value.as_str()),
        ("uint", "6")
    );
    assert_eq!(l("sl").type_name, "int[]");
    assert_eq!(find_var(&l("sl").children, "len").value, "3");
    assert_eq!(l("text").value, "\"hey\"");
    assert_eq!(find_var(&l("opt").children, "value").value, "4");
    assert_eq!(find_var(&l("opt").children, "fault").value, "0");
    assert_eq!(find_var(&l("f").children, "kind").value, "5");
    assert_eq!(find_var(&l("f").children, "active").value, "true");
    assert_eq!(l("sh").type_name, "main::Shape");
    assert!(find_var(&l("sh").children, "ptr").value.starts_with("0x"));
    assert_eq!(l("a").type_name, "any");
    assert_eq!(l("vec").value, "[1, 2, 3, 4]");
    // A function is named by its link name, as the call stack names it.
    for op in [
        l("op"),
        find_var(&l("ops").children, "op"),
        find_var(&vars.globals, "main::g_op"),
    ] {
        let shown = (op.type_name.as_str(), op.value.as_str());
        assert_eq!(shown, ("int (*)(...)", "&add"), "{op:?}");
    }
}

/// Globals of the same name in two modules are two objects, each listed
/// under the name C3 qualifies it with.
#[cfg(feature = "c3")]
#[test]
fn c3_same_named_globals_of_two_modules_are_listed_apart() {
    let a = "module alpha;\nint counter = 1;\nfn int bump() { counter += 10; return counter; }\n";
    let b = "\
module main;\n\
import alpha;\n\
int counter = 2;\n\
fn int main() {\n\
    int got = alpha::bump();\n\
    return got + counter;\n\
}\n";
    let prog = c3_program(&[("alpha.c3", a), ("main.c3", b)]);
    let mut dbg = VmDebugger::with_host(prog, CaptureHost::default())
        .with_user_files(["alpha.c3", "main.c3"]);
    stop_at_in(&mut dbg, "main.c3", 6);
    let globals = dbg.frame_variables(0).globals;
    assert_eq!(find_var(&globals, "alpha::counter").value, "11");
    assert_eq!(find_var(&globals, "main::counter").value, "2");
}

/// Each unit interns a different qualification at the same index.
#[cfg(feature = "linker")]
#[test]
fn pointer_qualifiers_are_local_to_each_debug_unit() {
    let target = Target::LinuxX64;
    let unit = |file: &str, src: &str| {
        let opts = CompileOptions::default()
            .with_no_entry_point(true)
            .with_source_label(file);
        Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .unwrap()
    };
    let main = unit(
        "main.c",
        "int ******** const *p;\nint f(void);\nint main(void) { return f(); }\n",
    );
    let helper = unit(
        "helper.c",
        "int ******** restrict *q;\n__attribute__((aligned(4096))) int f(void) { return q != 0; }\n",
    );
    let sources = crate::OnDemandSources::new(target, CompileOptions::default())
        .with_programs(vec![helper], 0);
    let mut dbg = VmDebugger::with_sources(main, CaptureHost::default(), &sources)
        .with_user_files(["main.c", "helper.c"]);
    dbg.resume(StepMode::StartPaused, 10_000).unwrap();
    let vars = dbg.frame_variables(0);
    assert_eq!(
        find_var(&vars.globals, "p").type_name,
        "int******** const *"
    );
    assert_eq!(
        find_var(&vars.globals, "q").type_name,
        "int******** restrict *"
    );
}
