use crate::{
    CompileOptions, Compiler, DebugStop, Host, Overwrite, StepMode, StopReason, Target, VmDebugger,
};

#[derive(Default)]
struct CaptureHost {
    stdout: String,
    stderr: String,
}

impl Host for CaptureHost {
    fn open(&mut self, _name: &str) -> i64 {
        -1
    }
    fn close(&mut self, _fd: i64) -> i64 {
        -1
    }
    fn read(&mut self, _fd: i64, _buf: &mut [u8]) -> i64 {
        0
    }
    fn write(&mut self, fd: i64, buf: &[u8]) -> i64 {
        let s = String::from_utf8_lossy(buf);
        if fd == 2 {
            self.stderr.push_str(&s);
        } else {
            self.stdout.push_str(&s);
        }
        buf.len() as i64
    }
    fn getenv(&mut self, _name: &str) -> Option<String> {
        None
    }
    fn setenv(&mut self, _name: &str, _value: &str, _overwrite: Overwrite) {}
    fn dlopen(&mut self, _path: Option<&str>, _flags: i64) -> i64 {
        0
    }
    fn dlsym(&mut self, _handle: i64, _name: &str) -> i64 {
        0
    }
    fn dlclose(&mut self, _handle: i64) -> i64 {
        -1
    }
    fn dlerror(&mut self) -> Option<String> {
        None
    }
}

fn debug_c(src: &str) -> VmDebugger<CaptureHost> {
    let opts = CompileOptions::default().with_source_label("main.c");
    let prog = Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
        .compile()
        .expect("compile C test source");
    VmDebugger::with_host(prog, CaptureHost::default()).with_user_files(["main.c"])
}

fn find_var<'a>(vars: &'a [crate::DebugVar], name: &str) -> &'a crate::DebugVar {
    vars.iter()
        .find(|v| v.name == name)
        .unwrap_or_else(|| panic!("variable `{name}` not found in {vars:?}"))
}

#[test]
fn step_over_multiline_for_loop_and_locals() {
    let src = "\
int main(void) {\n\
    int sum = 0;\n\
    for (int i = 1; i <= 3; i++) {\n\
        sum += i;\n\
    }\n\
    return sum;\n\
}\n";
    let mut dbg = debug_c(src);
    let stop = dbg.resume(StepMode::StartPaused, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Entry,
            location: Some(ref loc),
            ..
        } if loc.file == "main.c" && loc.line == 2
    ));

    let mut lines = vec![2u32];
    loop {
        match dbg.resume(StepMode::StepOver, 10_000).unwrap() {
            DebugStop::Paused {
                reason: StopReason::Step,
                location: Some(loc),
                ..
            } => {
                lines.push(loc.line);
                if loc.line == 6 {
                    let vars = dbg.frame_variables(0);
                    assert_eq!(find_var(&vars.locals, "sum").value, "6");
                }
            }
            DebugStop::Exited { code, .. } => {
                assert_eq!(code, 6);
                break;
            }
            other => panic!("unexpected stop: {other:?}"),
        }
    }
    // Each loop iteration visits line 3 (header/step) once and line 4 (body) once.
    assert_eq!(lines, vec![2, 3, 4, 3, 4, 3, 4, 3, 6]);
}

#[test]
fn single_line_loop_breakpoint_hits_each_iteration() {
    let src = "\
int main(void) {\n\
    int sum = 0;\n\
    for (int i = 0; i < 4; i++) sum += i;\n\
    return sum;\n\
}\n";
    let mut dbg = debug_c(src);
    let res = dbg.set_breakpoints(&[("main.c".to_string(), 3)]);
    assert!(res[0].verified);
    assert_eq!(res[0].resolved_line, Some(3));

    let mut sums = Vec::new();
    loop {
        match dbg.resume(StepMode::Continue, 10_000).unwrap() {
            DebugStop::Paused {
                reason: StopReason::Breakpoint,
                location: Some(loc),
                ..
            } => {
                assert_eq!(loc.line, 3);
                let vars = dbg.frame_variables(0);
                sums.push(find_var(&vars.locals, "sum").value.clone());
            }
            DebugStop::Exited { code, .. } => {
                assert_eq!(code, 6);
                break;
            }
            other => panic!("unexpected stop: {other:?}"),
        }
    }
    // Entry before i=0, then after each back-edge (sum = 0, 0, 1, 3, 6).
    assert!(
        sums.len() >= 4,
        "expected >=4 hits on single-line loop, got {sums:?}"
    );
    assert_eq!(sums.first().map(String::as_str), Some("0"));
}

#[test]
fn step_into_out_over_recursion_and_call_stack() {
    let src = "\
int fact(int n) {\n\
    if (n <= 1)\n\
        return 1;\n\
    int sub = fact(n - 1);\n\
    return n * sub;\n\
}\n\
int main(void) {\n\
    int x = fact(3);\n\
    return x;\n\
}\n";
    let mut dbg = debug_c(src);
    let res = dbg.set_breakpoints(&[("main.c".to_string(), 3)]);
    assert!(res[0].verified);

    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            location: Some(ref loc),
            ..
        } if loc.line == 3
    ));

    // At fact(1) base case: stack should be fact(1) -> fact(2) -> fact(3) -> main.
    let frames = dbg.stack_frames();
    assert_eq!(frames.len(), 4);
    assert_eq!(frames[0].function, "fact");
    assert_eq!(frames[0].line, 3);
    assert_eq!(frames[1].function, "fact");
    assert_eq!(frames[1].line, 4);
    assert_eq!(frames[2].function, "fact");
    assert_eq!(frames[2].line, 4);
    assert_eq!(frames[3].function, "main");
    assert_eq!(frames[3].line, 8);

    // Inspect each frame's `n` parameter.
    assert_eq!(find_var(&dbg.frame_variables(0).params, "n").value, "1");
    assert_eq!(find_var(&dbg.frame_variables(1).params, "n").value, "2");
    assert_eq!(find_var(&dbg.frame_variables(2).params, "n").value, "3");

    // Step Out from fact(1) -> lands in fact(2) on line 5 with `sub == 1`.
    let stop = dbg.resume(StepMode::StepOut, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Step,
            location: Some(ref loc),
            ..
        } if loc.line == 5
    ));
    let vars = dbg.frame_variables(0);
    assert_eq!(find_var(&vars.params, "n").value, "2");
    assert_eq!(find_var(&vars.locals, "sub").value, "1");

    // Step Out from fact(2) -> lands in fact(3) on line 5 with `sub == 2`.
    let stop = dbg.resume(StepMode::StepOut, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Step,
            location: Some(ref loc),
            ..
        } if loc.line == 5
    ));
    let vars = dbg.frame_variables(0);
    assert_eq!(find_var(&vars.params, "n").value, "3");
    assert_eq!(find_var(&vars.locals, "sub").value, "2");

    // Step Out from fact(3) -> lands in main on line 9 with `x == 6`.
    let stop = dbg.resume(StepMode::StepOut, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Step,
            location: Some(ref loc),
            ..
        } if loc.line == 9
    ));
    assert_eq!(find_var(&dbg.frame_variables(0).locals, "x").value, "6");

    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Exited { code: 6, .. }));
}

#[test]
fn breakpoint_snapping_and_dynamic_toggle() {
    let src = "\
int main(void) {\n\
    // comment line\n\
    int a = 10;\n\
    int b = 20;\n\
    return a + b;\n\
}\n";
    let mut dbg = debug_c(src);
    // Line 2 is a comment; it should snap to line 3. Line 99 is unverified.
    let res = dbg.set_breakpoints(&[("main.c".to_string(), 2), ("main.c".to_string(), 99)]);
    assert!(res[0].verified);
    assert_eq!(res[0].resolved_line, Some(3));
    assert!(!res[1].verified);
    assert_eq!(res[1].resolved_line, None);

    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            location: Some(ref loc),
            ..
        } if loc.line == 3
    ));

    // Dynamically move breakpoint to line 5 while paused.
    let res2 = dbg.set_breakpoints(&[("main.c".to_string(), 5)]);
    assert!(res2[0].verified);
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            location: Some(ref loc),
            ..
        } if loc.line == 5
    ));
    let vars = dbg.frame_variables(0);
    assert_eq!(find_var(&vars.locals, "a").value, "10");
    assert_eq!(find_var(&vars.locals, "b").value, "20");
}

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
fn fault_preserves_stack_and_variables_for_postmortem() {
    let src = "\
int crash_here(int k) {\n\
    int *p = 0;\n\
    return *p + k;\n\
}\n\
int main(void) {\n\
    return crash_here(17);\n\
}\n";
    let mut dbg = debug_c(src);
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    match stop {
        DebugStop::Faulted {
            error,
            location: Some(loc),
            ..
        } => {
            assert!(error.contains("null pointer"), "unexpected error: {error}");
            assert_eq!(loc.file, "main.c");
            assert_eq!(loc.line, 3);
        }
        other => panic!("expected Faulted, got {other:?}"),
    }
    let frames = dbg.stack_frames();
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].function, "crash_here");
    assert_eq!(frames[1].function, "main");
    let vars = dbg.frame_variables(0);
    assert_eq!(find_var(&vars.params, "k").value, "17");
    assert_eq!(find_var(&vars.locals, "p").value, "NULL");
}

#[test]
fn infinite_loop_yields_and_pauses_cleanly() {
    let src = "\
int main(void) {\n\
    int n = 0;\n\
    while (1) {\n\
        n++;\n\
    }\n\
    return n;\n\
}\n";
    let mut dbg = debug_c(src);
    let stop = dbg.resume(StepMode::Continue, 500).unwrap();
    assert!(matches!(stop, DebugStop::Yielded { .. }));

    let paused = dbg.pause_now().unwrap();
    assert!(matches!(
        paused,
        DebugStop::Paused {
            reason: StopReason::Pause,
            location: Some(ref loc),
            ..
        } if loc.file == "main.c" && (loc.line == 3 || loc.line == 4)
    ));
    let n_val: i64 = find_var(&dbg.frame_variables(0).locals, "n")
        .value
        .parse()
        .expect("n is an integer");
    assert!(n_val > 0, "loop should have advanced n, got {n_val}");
}

#[cfg(feature = "linker")]
#[test]
fn multi_file_c_stepping_and_stack() {
    let helper_src = "\
int helper_global = 5;\n\
int double_plus(int x) {\n\
    int r = x * 2 + helper_global;\n\
    return r;\n\
}\n";
    let main_src = "\
int double_plus(int x);\n\
int main(void) {\n\
    int ans = double_plus(10);\n\
    return ans;\n\
}\n";
    let target = Target::LinuxX64;
    let copts_h = CompileOptions::default()
        .with_no_entry_point(true)
        .with_source_label("helper.c");
    let helper_prog = Compiler::with_options(helper_src.to_string(), target, copts_h)
        .compile()
        .expect("compile helper.c");
    let copts_m = CompileOptions::default()
        .with_no_entry_point(true)
        .with_source_label("main.c");
    let main_prog = Compiler::with_options(main_src.to_string(), target, copts_m)
        .compile()
        .expect("compile main.c");

    let sources = crate::OnDemandSources::new(target, CompileOptions::default())
        .with_programs(vec![helper_prog]);
    let mut dbg = VmDebugger::with_sources(main_prog, CaptureHost::default(), &sources)
        .with_user_files(["main.c", "helper.c"]);

    // Start at main.c:3 and Step Into helper.c:3.
    let stop = dbg.resume(StepMode::StartPaused, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            location: Some(ref loc),
            ..
        } if loc.file == "main.c" && loc.line == 3
    ));
    let stop = dbg.resume(StepMode::StepInto, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            location: Some(ref loc),
            ..
        } if loc.file == "helper.c" && loc.line == 3
    ));
    let frames = dbg.stack_frames();
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].file, "helper.c");
    assert_eq!(frames[0].function, "double_plus");
    assert_eq!(frames[1].file, "main.c");
    assert_eq!(frames[1].function, "main");
    assert_eq!(frames[1].line, 3);

    let vars = dbg.frame_variables(0);
    assert_eq!(find_var(&vars.params, "x").value, "10");
    assert_eq!(find_var(&vars.globals, "helper_global").value, "5");

    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Exited { code: 25, .. }));
}

#[cfg(feature = "c3")]
#[test]
fn c3_breakpoints_stack_and_variables() {
    use crate::c3::{self, LineMap, SourceUnit};
    let src = "\
module main;\n\
enum Color { RED, GREEN, BLUE }\n\
struct Pt { int x; double y; }\n\
struct FlexBuf { int len; int[*] items; }\n\
int g_bonus = 7;\n\
Pt g_pt = { 3, 2.5 };\n\
FlexBuf g_buf = { .len = 2 };\n\
fn int square(int n) {\n\
    static int calls = 0;\n\
    calls += 1;\n\
    Color c = Color.GREEN;\n\
    int res = n * n + g_bonus;\n\
    return res + (int)c + calls + g_pt.x + g_buf.len;\n\
}\n\
fn int main() {\n\
    int v = square(6);\n\
    return v;\n\
}\n";
    let file = c3::parse(src).expect("parse c3");
    let unit = SourceUnit {
        default_module: "main".to_string(),
        file_name: "main.c3".to_string(),
        external_only: false,
        file,
    };
    let map = LineMap::new(src);
    let opts = c3::CompileOptions::default()
        .with_target(Target::LinuxX64)
        .with_stdlib(false)
        .with_debug_sources(vec![("main.c3".to_string(), map)])
        .with_debug_texts(vec![src.to_string()]);
    let prog = c3::compile_units(&[unit], &opts).expect("compile c3");
    let mut dbg = VmDebugger::with_host(prog, CaptureHost::default()).with_user_files(["main.c3"]);
    let res = dbg.set_breakpoints(&[("main.c3".to_string(), 13)]);
    assert!(res[0].verified, "c3 breakpoint: {res:?}");

    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            location: Some(ref loc),
            ..
        } if loc.file == "main.c3" && loc.line == 13
    ));
    let frames = dbg.stack_frames();
    let user_frames: Vec<_> = frames.iter().filter(|f| f.is_user).collect();
    assert_eq!(
        user_frames.len(),
        2,
        "expected 2 user frames, got {frames:?}"
    );
    let vars = dbg.frame_variables(0);
    assert_eq!(find_var(&vars.params, "n").value, "6");
    assert_eq!(find_var(&vars.locals, "res").value, "43");
    assert_eq!(find_var(&vars.locals, "c").value, "GREEN (1)");
    let calls = find_var(&vars.locals, "calls");
    assert_eq!(calls.value, "1");
    assert!(
        calls.type_name.starts_with("static "),
        "calls type: {}",
        calls.type_name
    );
    assert_eq!(find_var(&vars.globals, "g_bonus").value, "7");
    let gpt = find_var(&vars.globals, "g_pt");
    assert_eq!(find_var(&gpt.children, "x").value, "3");
    assert_eq!(find_var(&gpt.children, "y").value, "2.5");
    let gbuf = find_var(&vars.globals, "g_buf");
    assert_eq!(find_var(&gbuf.children, "len").value, "2");
    assert_eq!(find_var(&gbuf.children, "items").value, "[]");
    assert!(
        vars.globals.iter().all(|g| !g.name.starts_with("__c3_")),
        "internal __c3_ globals should be filtered: {:?}",
        vars.globals
    );

    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Exited { code: 50, .. }));
}

#[cfg(feature = "modula2")]
#[test]
fn modula2_breakpoints_and_call_stack() {
    use crate::m2;
    let src = "\
MODULE Main;\n\
TYPE\n\
  Color = (Red, Green, Blue);\n\
  Pt = RECORD x: INTEGER; y: LONGREAL END;\n\
VAR\n\
  g: INTEGER;\n\
  gPt: Pt;\n\
  gCol: Color;\n\
PROCEDURE Inc(x: INTEGER; VAR outVal: INTEGER): INTEGER;\n\
VAR\n\
  localSum: INTEGER;\n\
  flag: BOOLEAN;\n\
BEGIN\n\
  localSum := x + 1;\n\
  flag := TRUE;\n\
  outVal := localSum;\n\
  RETURN localSum\n\
END Inc;\n\
BEGIN\n\
  gPt.x := 3;\n\
  gPt.y := 2.5;\n\
  gCol := Blue;\n\
  g := Inc(41, g);\n\
  g := g + 1\n\
END Main.\n";
    let mut opts = m2::CompileOptions {
        target: Target::LinuxX64,
        ..Default::default()
    };
    opts.source_names.push((1, "Main.mod".to_string()));
    let unit = m2::parse_with_options(src, opts.parse.clone().with_unit(1)).expect("parse m2");
    let prog = m2::compile_parsed_modules(&[], &[], Some(&unit), opts).expect("compile m2");
    let mut dbg = VmDebugger::with_host(prog, CaptureHost::default()).with_user_files(["Main.mod"]);
    let res = dbg.set_breakpoints(&[("Main.mod".to_string(), 17), ("Main.mod".to_string(), 24)]);
    assert!(res[0].verified, "m2 breakpoint: {res:?}");
    assert!(res[1].verified, "m2 line 24 breakpoint: {res:?}");

    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            location: Some(ref loc),
            ..
        } if loc.file == "Main.mod" && loc.line == 17
    ));
    let frames = dbg.stack_frames();
    assert!(
        frames.len() >= 2,
        "expected Inc -> main stack, got {frames:?}"
    );
    let inc_vars = dbg.frame_variables(0);
    assert_eq!(find_var(&inc_vars.params, "x").value, "41");
    assert!(
        find_var(&inc_vars.params, "outVal")
            .value
            .contains("(-> 42)"),
        "VAR param should preview pointed value: {:?}",
        find_var(&inc_vars.params, "outVal")
    );
    assert_eq!(find_var(&inc_vars.locals, "localSum").value, "42");
    assert_eq!(find_var(&inc_vars.locals, "flag").value, "true");
    assert_eq!(find_var(&inc_vars.globals, "Main__gCol").value, "Blue (2)");
    let gpt = find_var(&inc_vars.globals, "Main__gPt");
    assert_eq!(find_var(&gpt.children, "x").value, "3");
    assert_eq!(find_var(&gpt.children, "y").value, "2.5");

    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            location: Some(ref loc),
            ..
        } if loc.file == "Main.mod" && loc.line == 24
    ));
    let vars = dbg.frame_variables(0);
    assert_eq!(find_var(&vars.globals, "Main__g").value, "42");

    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Exited { code: 0, .. }));
}

#[cfg(feature = "hare")]
#[test]
fn hare_breakpoints_and_stepping() {
    use crate::hare;
    let src = "\
type color = enum u8 { RED = 0, GREEN = 1, BLUE = 2 };\n\
type pt = struct { x: int, y: f64 };\n\
let g_count: int = 7;\n\
let g_msg: str = \"hello\";\n\
let g_pt: pt = pt { x = 3, y = 1.5 };\n\
fn add(a: int, b: int, s: str) int = {\n\
\tlet sum = a + b + g_count;\n\
\tlet c = color::BLUE;\n\
\tlet val: (int | str) = sum;\n\
\treturn sum + (c: int);\n\
};\n\
export fn main() void = {\n\
\tlet x = add(20, 22, g_msg);\n\
\tg_count = x + g_pt.x;\n\
};\n";
    let mut opts = hare::CheckOptions::new(Target::LinuxX64);
    opts.emit_native_init_funcs = true;
    opts.runtime_fallback = true;
    let out = hare::compile(&[("main.ha", src)], opts).expect("compile hare");
    let mut dbg =
        VmDebugger::with_host(out.program, CaptureHost::default()).with_user_files(["main.ha"]);
    let res = dbg.set_breakpoints(&[("main.ha".to_string(), 10)]);
    assert!(res[0].verified, "hare breakpoint: {res:?}");

    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            location: Some(ref loc),
            ..
        } if loc.file == "main.ha" && loc.line == 10
    ));
    let frames = dbg.stack_frames();
    assert!(
        frames.len() >= 2,
        "expected add -> main stack, got {frames:?}"
    );
    let vars = dbg.frame_variables(0);
    assert_eq!(find_var(&vars.params, "a").value, "20");
    assert_eq!(find_var(&vars.params, "b").value, "22");
    assert_eq!(find_var(&vars.params, "s").value, "\"hello\"");
    assert_eq!(find_var(&vars.locals, "sum").value, "49");
    assert_eq!(find_var(&vars.locals, "c").value, "BLUE (2)");
    let tagged = find_var(&vars.locals, "val");
    assert!(
        find_var(&tagged.children, "tag").value.starts_with("int ("),
        "expected tagged union tag to resolve to int, got: {:?}",
        tagged.children
    );
    assert_eq!(find_var(&tagged.children, "int").value, "49");
    assert_eq!(find_var(&vars.globals, "g_count").value, "7");
    assert_eq!(find_var(&vars.globals, "g_msg").value, "\"hello\"");
    let gpt = find_var(&vars.globals, "g_pt");
    assert_eq!(find_var(&gpt.children, "x").value, "3");
    assert_eq!(find_var(&gpt.children, "y").value, "1.5");

    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Exited { code: 0, .. }));
}

#[test]
fn wide_128bit_bitfields_do_not_panic_or_truncate() {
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
fn step_out_midline_return_and_nested_call() {
    let src = "\
int inner(int x) {\n\
    int y = x + 1;\n\
    return y;\n\
}\n\
int outer(int x) {\n\
    return inner(x);\n\
}\n\
int add(int a, int b) {\n\
    return a + b;\n\
}\n\
int main(void) {\n\
    int r = add(outer(10), inner(20));\n\
    return r;\n\
}\n";
    let mut dbg = debug_c(src);
    let res = dbg.set_breakpoints(&[("main.c".to_string(), 2)]);
    assert!(res[0].verified);

    // Hit breakpoint inside inner() called from outer().
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            ..
        }
    ));
    assert_eq!(dbg.stack_frames()[0].function, "inner");
    assert_eq!(dbg.stack_frames()[1].function, "outer");

    // StepOut from inner() must stop inside outer() before outer() returns.
    let stop = dbg.resume(StepMode::StepOut, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Step,
            location: Some(ref loc),
            ..
        } if loc.line == 6
    ));
    assert_eq!(dbg.stack_frames()[0].function, "outer");

    // StepOut from outer() must stop back in main() on line 12 before calling inner(20)/add().
    let stop = dbg.resume(StepMode::StepOut, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Step,
            location: Some(ref loc),
            ..
        } if loc.line == 12
    ));
    assert_eq!(dbg.stack_frames()[0].function, "main");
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
fn pause_now_is_idempotent_and_node_and_stack_caps_hold() {
    let src = "\
int make_big(void) {\n\
    int big[16][16][16];\n\
    big[0][0][0] = 7;\n\
    return big[0][0][0];\n\
}\n\
int recurse(int n) {\n\
    if (n == 0) return make_big();\n\
    return recurse(n - 1);\n\
}\n\
int main(void) {\n\
    int root_val = 99;\n\
    return recurse(160) + root_val;\n\
}\n";
    let mut dbg = debug_c(src);
    let res = dbg.set_breakpoints(&[("main.c".to_string(), 4)]);
    assert!(res[0].verified);

    let stop = dbg.resume(StepMode::Continue, 200_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            ..
        }
    ));
    let steps_before = dbg.total_steps();
    let paused_again = dbg.pause_now().unwrap();
    assert!(matches!(paused_again, DebugStop::Paused { steps, .. } if steps == steps_before));

    // Deep stack (>128 frames) is capped at 128 while keeping #0 and outermost main.
    let frames = dbg.stack_frames();
    assert_eq!(frames.len(), 128);
    assert_eq!(frames[0].index, 0);
    assert_eq!(frames[0].function, "make_big");
    let main_frame = frames.last().expect("main frame");
    assert_eq!(main_frame.function, "main");
    assert_eq!(main_frame.index, 162);
    let main_vars = dbg.frame_variables(main_frame.index);
    assert_eq!(find_var(&main_vars.locals, "root_val").value, "99");

    // Large 3D array stays strictly bounded by the node budget.
    fn count_nodes(vars: &[crate::DebugVar]) -> usize {
        vars.iter().map(|v| 1 + count_nodes(&v.children)).sum()
    }
    let vars0 = dbg.frame_variables(0);
    let total_nodes = count_nodes(&vars0.locals);
    assert!(total_nodes <= 600, "node budget exceeded: {total_nodes}");
}

#[cfg(feature = "linker")]
#[test]
fn multi_file_global_deduplication_uses_strong_definition() {
    let weak_src = "\
__attribute__((weak)) int shared_g = 11;\n\
int read_g(void) {\n\
    return shared_g;\n\
}\n";
    let main_src = "\
int shared_g = 77;\n\
int read_g(void);\n\
int main(void) {\n\
    int r = read_g();\n\
    return r;\n\
}\n";
    let target = Target::LinuxX64;
    let weak_prog = Compiler::with_options(
        weak_src.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_source_label("weak.c"),
    )
    .compile()
    .expect("compile weak.c");
    let main_prog = Compiler::with_options(
        main_src.to_string(),
        target,
        CompileOptions::default()
            .with_no_entry_point(true)
            .with_source_label("main.c"),
    )
    .compile()
    .expect("compile main.c");
    let sources = crate::OnDemandSources::new(target, CompileOptions::default())
        .with_programs(vec![weak_prog]);
    let mut dbg = VmDebugger::with_sources(main_prog, CaptureHost::default(), &sources)
        .with_user_files(["main.c", "weak.c"]);
    let _ = dbg.resume(StepMode::StartPaused, 10_000).unwrap();
    let vars = dbg.frame_variables(0);
    let matches: Vec<_> = vars
        .globals
        .iter()
        .filter(|g| g.name == "shared_g")
        .collect();
    assert_eq!(
        matches.len(),
        1,
        "expected deduplicated shared_g, got {matches:?}"
    );
    assert_eq!(matches[0].value, "77");
}

#[test]
fn terminator_only_lines_and_empty_goto_loop_yield() {
    // Trailing `return;` in a non-empty block (`block_len > 0`) must be hit by
    // both breakpoints and stepping.
    let src = "\
void finish(int *out, int v) {\n\
    *out = v;\n\
    return;\n\
}\n\
int main(void) {\n\
    int sum = 0;\n\
    finish(&sum, 20);\n\
    finish(&sum, 42);\n\
    return sum;\n\
}\n";
    let mut dbg = debug_c(src);
    let breakable = dbg.breakable_lines();
    let main_lines = breakable.get("main.c").expect("main.c breakable lines");
    assert!(
        main_lines.contains(&3),
        "expected return; line 3 breakable: {main_lines:?}"
    );

    // 1. Direct breakpoint on trailing `return;` (line 3) hits on the first call.
    let res = dbg.set_breakpoints(&[("main.c".to_string(), 3)]);
    assert!(res[0].verified, "breakpoint on line 3: {res:?}");
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            location: Some(ref loc),
            ..
        } if loc.line == 3
    ));
    assert_eq!(find_var(&dbg.frame_variables(0).params, "v").value, "20");

    // 2. Break on line 2 (`*out = v;`), then StepOver onto trailing `return;` (line 3).
    let res = dbg.set_breakpoints(&[("main.c".to_string(), 2)]);
    assert!(res[0].verified);
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Breakpoint,
            location: Some(ref loc),
            ..
        } if loc.line == 2
    ));
    let stop = dbg.resume(StepMode::StepOver, 10_000).unwrap();
    assert!(matches!(
        stop,
        DebugStop::Paused {
            reason: StopReason::Step,
            location: Some(ref loc),
            ..
        } if loc.line == 3
    ));
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Exited { code: 42, .. }));

    // 3. Zero-instruction self-loop (`loop: goto loop;`) must charge steps and yield.
    let loop_src = "int main(void) {\nloop:\n    goto loop;\n}\n";
    let mut loop_dbg = debug_c(loop_src);
    let stop = loop_dbg.resume(StepMode::Continue, 500).unwrap();
    assert!(
        matches!(stop, DebugStop::Yielded { steps } if steps >= 500),
        "expected empty goto loop to yield, got {stop:?}"
    );
    let paused = loop_dbg.pause_now().unwrap();
    assert!(matches!(
        paused,
        DebugStop::Paused {
            reason: StopReason::Pause,
            ..
        }
    ));
}

#[test]
fn memory_limit_enforced_before_initial_allocation() {
    let mut dbg = debug_c("int main(void) { return 0; }\n").with_memory_limit(128 * 1024);
    let err = dbg
        .resume(StepMode::StartPaused, 1000)
        .expect_err("memory limit below initial stack+heap should fail cleanly");
    assert!(
        err.to_string().contains("memory limit"),
        "unexpected error: {err}"
    );
}

#[test]
fn file_scope_stmt_expr_does_not_leak_locals_or_underflow_slot_addr() {
    for src in [
        "int g = sizeof(({ int a = 1; a; })); int main(void) { return g; }\n",
        "int main(void) { int r = 0 ? ({ int a = 1; a; }) : 42; return r; }\n",
    ] {
        let mut dbg = debug_c(src);
        let stop = dbg.resume(StepMode::StartPaused, 1000).unwrap();
        assert!(matches!(stop, DebugStop::Paused { .. }), "got {stop:?}");
        let vars = dbg.frame_variables(0);
        if src.starts_with("int g") {
            assert!(
                vars.locals.iter().all(|v| v.name != "a"),
                "file-scope stmt-expr local leaked into main: {:?}",
                vars.locals
            );
        }
    }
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
    let wide = crate::c5::vm::ExpandRef {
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
        .find(|s| s.name == "Cyc__p")
        .expect("Cyc__p symbol");
    assert!(
        !crate::c5::compiler::types::is_struct_ty(p_sym.type_),
        "cyclic pointer tag escaped into struct band: {}",
        p_sym.type_
    );
    let mut dbg = VmDebugger::with_host(prog, CaptureHost::default()).with_user_files(["Cyc.mod"]);
    let res = dbg.set_breakpoints(&[("Cyc.mod".to_string(), 12)]);
    assert!(res[0].verified, "breakpoint: {res:?}");
    let stop = dbg.resume(StepMode::Continue, 10_000).unwrap();
    assert!(matches!(stop, DebugStop::Paused { .. }));
    let vars = dbg.frame_variables(0);
    let pv = find_var(&vars.globals, "Cyc__p");
    assert_eq!(pv.type_name, "void*");
    assert_eq!(pv.value, "NULL");
    let zv = find_var(&vars.globals, "Cyc__z");
    assert_eq!(zv.value, "[]");
    assert!(
        vars.globals.iter().all(|g| !g.name.starts_with("__M2")),
        "internal __M2 stdlib globals leaked: {:?}",
        vars.globals
    );
    assert_eq!(
        crate::c5::compiler::types::pack_array_dims(vec![1_000_000_000, 1_000_000_000]),
        (-1, 0, Vec::new())
    );
    assert_eq!(
        crate::c5::compiler::types::pack_array_dims(vec![i64::MAX, 2]),
        (-1, 0, Vec::new())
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
        !crate::c5::compiler::types::is_struct_ty(cyc_sym.type_),
        "cyclic pointer tag escaped into struct band: {}",
        cyc_sym.type_
    );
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
    // 8-bit enum pointer and array must decode as enum names, not C strings.
    let cp = find_var(&hvars.locals, "cp");
    assert!(
        cp.value.contains("(-> RED (0))"),
        "8-bit enum pointer misdecoded as string: {:?}",
        cp
    );
    let g_colors = find_var(&hvars.globals, "g_colors");
    assert_eq!(g_colors.value, "[RED (0), BLUE (2)]");
    // Zero-length global array renders as [] without reading past storage.
    let g_empty = find_var(&hvars.globals, "g_empty");
    assert_eq!(g_empty.value, "[]");
    assert_eq!(find_var(&hvars.globals, "g_cyc").type_name, "void*");
    assert_eq!(find_var(&hvars.globals, "g_cyc").value, "NULL");
    assert_eq!(
        find_var(&hvars.globals, "g_top").value,
        "TOP (9223372036854775808)"
    );

    // Caller frame main() must not see helper's static local.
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
fn c_filters_synthetic_literals_and_decodes_zero_len_arrays() {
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
fn c_zero_len_shadowing_static_zero_len_and_huge_empty_struct_arrays() {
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
    // Uninitialized static zero-length array shadowing global int must render as [].
    let sz_var = find_var(&vars.locals, "s_zero");
    assert_eq!(sz_var.value, "[]");
    assert_eq!(sz_var.type_name, "static int[]");
    // Static int shadowing file-scope int x[0] must decode as 42, not [].
    let x_var = find_var(&vars.locals, "x");
    assert_eq!(x_var.value, "42");
    assert_eq!(x_var.type_name, "static int");
    // Parameter and local shadowing int x[0] must work properly.
    assert_eq!(find_var(&vars.locals, "p").value, "77");
    assert_eq!(find_var(&vars.locals, "sz").value, "4");
    // > u32::MAX arrays of zero-sized struct Empty must not truncate to scalar or [1].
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

    // Dereferencing an `is_array` wrapper for `int (*)[]` renders `int[]`, not `int ()[]`.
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
    let pu_pointee = crate::c5::compiler::types::pointee_ty(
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
    let pu_children = udbg.expand_value(&crate::c5::vm::ExpandRef {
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
