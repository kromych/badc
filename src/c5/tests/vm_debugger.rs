use crate::{
    CompileOptions, Compiler, DebugStop, Host, Overwrite, StepMode, StopReason, Target, VmDebugger,
};

#[derive(Default)]
pub(super) struct CaptureHost {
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

pub(super) fn debug_c(src: &str) -> VmDebugger<CaptureHost> {
    let opts = CompileOptions::default().with_source_label("main.c");
    let prog = Compiler::with_options(src.to_string(), Target::LinuxX64, opts)
        .compile()
        .expect("compile C test source");
    VmDebugger::with_host(prog, CaptureHost::default()).with_user_files(["main.c"])
}

pub(super) fn find_var<'a>(vars: &'a [crate::DebugVar], name: &str) -> &'a crate::DebugVar {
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
    assert_eq!(find_var(&vars.globals, "main::g_bonus").value, "7");
    let gpt = find_var(&vars.globals, "main::g_pt");
    assert_eq!(find_var(&gpt.children, "x").value, "3");
    assert_eq!(find_var(&gpt.children, "y").value, "2.5");
    let gbuf = find_var(&vars.globals, "main::g_buf");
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
    assert_eq!(find_var(&inc_vars.globals, "Main.gCol").value, "Blue (2)");
    let gpt = find_var(&inc_vars.globals, "Main.gPt");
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
    assert_eq!(find_var(&vars.globals, "Main.g").value, "42");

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
