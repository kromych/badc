//! Source values as presented by the SSA VM debugger.

use super::{CompileOptions, compile_parsed_modules, parse_with_options};
use crate::{DebugStop, DebugVar, FrameVariables, StepMode, Target, VmDebugger};

fn variables_at(src: &str, statement: &str) -> FrameVariables {
    let mut opts = CompileOptions::for_target(Target::LinuxX64);
    opts.source_names.push((1, "Main.mod".into()));
    let unit = parse_with_options(src, opts.parse.clone().with_unit(1)).expect("parse");
    let program = compile_parsed_modules(&[], &[], Some(&unit), opts).expect("compile");
    let mut dbg = VmDebugger::new(program).with_user_files(["Main.mod"]);
    let line = src.lines().position(|l| l.contains(statement)).unwrap() as u32 + 1;
    let resolved = dbg.set_breakpoints(&[("Main.mod".into(), line)]);
    assert!(resolved[0].verified, "{resolved:?}");
    let stop = dbg.resume(StepMode::Continue, 100_000).expect("resume");
    assert!(matches!(stop, DebugStop::Paused { .. }), "{stop:?}");
    dbg.frame_variables(0)
}

fn named<'a>(vars: &'a [DebugVar], name: &str) -> &'a DebugVar {
    vars.iter()
        .find(|v| v.name == name)
        .unwrap_or_else(|| panic!("missing {name} in {vars:?}"))
}

#[test]
fn open_array_dimensions_follow_each_high_including_captured_parameters() {
    let src = "MODULE Main;
TYPE Matrix = ARRAY [0..1], [0..2] OF INTEGER;
VAR m: Matrix; result: INTEGER;
PROCEDURE Read(a: ARRAY OF ARRAY OF INTEGER; VAR b: ARRAY OF ARRAY OF INTEGER);
  PROCEDURE First(): INTEGER;
  BEGIN RETURN b[0, 0] END First;
BEGIN
  a[1, 2] := 9;
  result := a[1, 2] + First()
END Read;
BEGIN
  m[0, 0] := 3; m[1, 0] := 5; m[1, 2] := 7;
  Read(m, m)
END Main.";
    let vars = variables_at(src, "result :=");
    let a = named(&vars.params, "a");
    let b = named(&vars.params, "b");
    assert_eq!(a.type_name, "int[2][3]");
    assert_eq!(b.type_name, a.type_name);
    assert_eq!(a.value, "[[3, 0, 0], [5, 0, 9]]");
    assert_eq!(b.value, "[[3, 0, 0], [5, 0, 7]]");
    assert_eq!(b.children[1].children[2].value, "7");
}
