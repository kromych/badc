//! Fortran procedure frames and the shared slot passes.

use super::*;
use crate::badc_codegen::ir::Inst;
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::ssa;

#[test]
fn temporary_stack_scopes_follow_dynamic_storage() {
    let src = r#"
module loops
contains
  subroutine scale(a, n)
    integer :: i, n
    real(8) :: a(n)
    do i = 1, n
      a(i) = a(i) * 2.0d0
    end do
    do while (i > 1)
      i = i - 1
      a(i) = a(i) + 1.0d0
    end do
  end subroutine
  subroutine append(s, t, n)
    character(*) :: s, t
    integer :: i, n
    do i = 1, n
      select case (trim(s) // t)
      case ('x')
        n = n + 1
      case default
        n = n * 2
      end select
      s = trim(s) // t
    end do
  end subroutine
end module
program p
  use loops
  real(8) :: a(2)
  character(2) :: s
  integer :: n
  a = 8.5d0
  n = 2
  s = ''
  call scale(a, n)
  call append(s, 'x', n)
  if (s /= 'xx') stop 1
  stop int(sum(a)) + n
end program
"#;
    #[cfg(feature = "linker")]
    assert_eq!(run_all(src), 42);
    let prog = compile_source(src).unwrap();
    let funcs = ssa::bodies::prebuilt(&prog);
    // The selector needs a restore on each exit, the assignment only one.
    for (name, saves, restores) in [("__loops_MOD_scale", 0, 0), ("__loops_MOD_append", 2, 3)] {
        let f = funcs.iter().find(|f| f.name == name).unwrap();
        for (op, expected) in [
            (Intrinsic::AllocaSave, saves),
            (Intrinsic::AllocaRestore, restores),
        ] {
            let count = f
                .insts
                .iter()
                .filter(|i| matches!(i, Inst::Intrinsic { kind, .. } if *kind == op as i64))
                .count();
            assert_eq!(count, expected, "{name} {op:?}");
        }
        assert_eq!(
            f.insts.iter().any(|i| matches!(i, Inst::AllocaInit(_))),
            saves != 0
        );
    }
}

#[test]
fn ordinary_modules_reuse_cells_at_o0_and_keep_the_parameter_home() {
    let src = r#"
module arithmetic
contains
  integer function chain(n)
    integer, value :: n
    integer :: a, b, c, d
    a = n + 1
    b = a + 2
    c = b + 3
    d = c + 4
    chain = d + 5
  end function
end module
program p
  use arithmetic
  stop chain(27)
end program
"#;
    #[cfg(feature = "linker")]
    assert_eq!(run_all(src), 42);
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::WindowsX64] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).unwrap();
        let mut funcs = ssa::bodies::prebuilt(&prog).to_vec();
        assert!(funcs.iter().all(|f| f.synthetic_base == 0));
        let i = funcs
            .iter()
            .position(|f| f.name == "__arithmetic_MOD_chain")
            .unwrap();
        let (before, pc) = (funcs[i].locals, funcs[i].ent_pc);
        let n = prog
            .variables
            .iter()
            .find(|v| v.function_bc_pc as usize == pc && v.is_parameter)
            .unwrap();
        let moves = ssa::slot_coalesce::run_with_parameters(
            &mut funcs,
            false,
            Default::default(),
            &prog.variables,
        );
        assert!(funcs[i].locals < before, "{target:?}: {before} cells");
        assert_ne!(moves[&pc].get(n.fp_slot), Some(None), "{target:?}");
    }
}

#[test]
fn hidden_results_survive_host_captures_and_equivalence() {
    let src = r#"
module boxes
  type box
    integer :: a, b, c, d
  end type
contains
  function make(n) result(r)
    integer :: n
    type(box) :: r
    r = box(n, n+1, n+2, n+3)
  end function
end module
program p
  use boxes
  integer :: host, pair(2), alias
  type(box) :: x, y
  equivalence (pair(2), alias)
  host = 4
  pair(1) = 10
  x = make(host)
  call bump()
  y = make(host)
  stop x%a + y%d + pair(1) + pair(2)
contains
  subroutine bump()
    host = host + 1
    alias = 20
  end subroutine
end program
"#;
    #[cfg(feature = "linker")]
    assert_eq!(run_all(src), 42);
    let prog = compile_source(src).unwrap();
    let funcs = ssa::bodies::prebuilt(&prog);
    let make = funcs.iter().find(|f| f.name == "__boxes_MOD_make").unwrap();
    let slots: Vec<_> = funcs
        .iter()
        .flat_map(|f| &f.insts)
        .filter_map(|inst| match inst {
            Inst::Call { target_pc, call } if *target_pc == make.ent_pc => {
                Some(call.ret_slot_local)
            }
            _ => None,
        })
        .collect();
    assert_eq!(slots.len(), 2);
    assert!(slots.iter().all(|&off| off < 0));
    assert_ne!(slots[0], slots[1]);
}

#[test]
fn volatile_storage_protects_aliases_and_host_association() {
    for src in [
        "program p
           integer, volatile :: a
           call inc()
         contains
           subroutine inc()
             a = a + 1
           end subroutine
         end program",
        "subroutine share()
           integer, volatile :: x
           common /pool/ x
           x = 3
         end subroutine
         program p
           integer :: y
           common /pool/ y
           call share()
           stop y
         end program",
        "program p
           block
             integer, volatile :: x
             x = 1
           end block
         end program",
    ] {
        let prog = compile_source(src).unwrap();
        let bodies = ssa::bodies::prebuilt(&prog);
        assert!(!bodies.is_empty());
        assert!(
            bodies.iter().all(|f| f.synthetic_base < 0 && f.is_noinline),
            "{src}"
        );
    }
}

#[test]
fn lowering_without_declaration_metadata_keeps_storage_fixed() {
    let opts = CompileOptions::default();
    let module = "module state\n integer, volatile :: x\n end module";
    let (_, interfaces) = analyze_source_with_options(module, &opts).unwrap();
    let imported = compile_source_with_options(
        "program p\n use state\n stop x\n end program",
        &opts.with_external_modules(interfaces),
    )
    .unwrap();
    let (hir, _) = analyze_source_with_options(
        "program p\n integer :: n\n n = 1\n stop n\n end program",
        &CompileOptions::default(),
    )
    .unwrap();
    let direct = lower_to_program(&hir, Target::host(), LowerOptions::default());
    for prog in [imported, direct] {
        let bodies = ssa::bodies::prebuilt(&prog);
        assert!(!bodies.is_empty());
        assert!(bodies.iter().all(|f| f.synthetic_base < 0));
    }
}
