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

#[test]
fn sets_show_members_in_ordinal_order_within_the_declared_range() {
    let src = "MODULE Main;
TYPE Color = (Red, Green, Blue);
     Palette = SET OF Color;
     Small = PACKEDSET OF [-3..3];
     Wide = SET OF [5..99];
     Letters = SET OF CHAR;
     Box = RECORD colors: Palette; flags: Small END;
VAR boxes: ARRAY [0..1] OF Box; wide: Wide; letters: Letters; result: BOOLEAN;
BEGIN
  boxes[1].colors := Palette{Blue, Red};
  boxes[1].flags := Small{-3, 0, 3};
  wide := Wide{99, 68, 69, 5};
  letters := Letters{'z', 'a'};
  result := Red IN boxes[1].colors
END Main.";
    let vars = variables_at(src, "result :=");
    let wide = named(&vars.globals, "Main.wide");
    assert_eq!(wide.type_name, "Wide");
    assert_eq!(wide.value, "{5, 68, 69, 99}");
    assert_eq!(named(&vars.globals, "Main.letters").value, "{'a', 'z'}");
    let boxes = &named(&vars.globals, "Main.boxes").children;
    assert_eq!(named(&boxes[0].children, "colors").value, "{}");
    assert_eq!(named(&boxes[1].children, "colors").value, "{Red, Blue}");
    assert_eq!(named(&boxes[1].children, "flags").value, "{-3, 0, 3}");
}

#[test]
fn set_parameters_and_locals_keep_previews_bounded() {
    let src = "MODULE Main;
TYPE Wide = SET OF [5..99]; Switches = SET OF BOOLEAN;
VAR result: BOOLEAN;
PROCEDURE Check(s: Wide);
VAR flags: Switches;
BEGIN
  flags := Switches{TRUE};
  result := 42 IN s
END Check;
BEGIN Check(Wide{5..99}) END Main.";
    let vars = variables_at(src, "result :=");
    let s = named(&vars.params, "s");
    assert_eq!(s.value, "{5, 6, 7, 8, 9, 10, ... (95)}");
    assert_eq!(s.children.len(), 65);
    assert_eq!(s.children[63].value, "68");
    assert_eq!(s.children[64].name, "... (31 more)");
    assert_eq!(named(&vars.locals, "flags").value, "{TRUE}");
}
