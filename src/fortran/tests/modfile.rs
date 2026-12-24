//! Module files: serialization round trips and refusal of malformed text.

use super::*;
use alloc::string::String;

#[test]
fn modfile_roundtrip() {
    let src = r#"
        module math_mod
          implicit none
          integer, parameter :: ANSWER = 42
          real(8) :: scale_val = 2.5d0
          type :: vec2
            real(8) :: x, y
          end type vec2
        contains
          function add2(a, b) result(r)
            integer, intent(in) :: a, b
            integer :: r
            r = a + b
          end function add2
        end module math_mod
    "#;
    let file = parse(src, SourceForm::Free).expect("parse ok");
    let unit = SourceUnit {
        file_name: String::from("math_mod.f90"),
        external_only: false,
        file,
    };
    let (_, mods) = analyze_units(&[unit], SemaOptions::default()).expect("sema ok");
    assert_eq!(mods.len(), 1);
    let encoded = serialize_mod(&mods[0]);
    assert!(encoded.starts_with("!BADC_F90_MOD v1"));
    let decoded = deserialize_mod(&encoded).expect("decode ok");
    assert_eq!(decoded.name, "math_mod");
    assert!(decoded.constants.contains_key("answer"));
    assert!(decoded.vars.contains_key("scale_val"));
    assert!(decoded.procs.contains_key("add2"));
    assert!(decoded.derived_types.contains_key("vec2"));
}

#[test]
fn modfile_roundtrip_array_parameter_and_implied_shape() {
    use crate::fortran::types::ConstVal;
    let src = r#"
        module arr_param_mod
          implicit none
          integer, parameter :: wp = kind(1.0d0)
          real(wp), parameter :: vals(*) = real([2, 3, 5, 7], wp)
        end module arr_param_mod
    "#;
    let file = parse(src, SourceForm::Free).expect("parse module");
    let unit = SourceUnit {
        file_name: String::from("arr_param_mod.f90"),
        external_only: false,
        file,
    };
    let (_hir, emitted) = analyze_units(&[unit], SemaOptions::default()).expect("analyze module");
    let iface = emitted
        .iter()
        .find(|m| m.name == "arr_param_mod")
        .expect("emitted mod");
    let text = serialize_mod(iface);
    let back = deserialize_mod(&text).expect("deserialize mod");
    match back.constants.get("vals") {
        Some(ConstVal::Array { dims, elems, .. }) => {
            assert_eq!(dims, &[(1, 4)]);
            assert_eq!(elems.len(), 4);
            assert_eq!(elems[0].as_f64(), Some(2.0));
            assert_eq!(elems[3].as_f64(), Some(7.0));
        }
        other => panic!("expected ConstVal::Array, got {other:?}"),
    }
}

#[test]
fn submodule_inherits_private_parameter_from_parent_mod() {
    // A separately compiled submodule sees the PRIVATE constants of its parent's `.mod`.
    let parent_src = r#"
module m_sep_priv_parent
  implicit none
  private
  integer, parameter :: wp = 8
  interface
    module function double_it(x) result(y)
      real(wp), intent(in) :: x
      real(wp) :: y
    end function double_it
  end interface
  public :: double_it
end module m_sep_priv_parent
"#;
    let parsed_parent = parse(parent_src, SourceForm::Free).unwrap();
    let (_, parent_mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("sep_parent.f90"),
            external_only: false,
            file: parsed_parent,
        }],
        SemaOptions::default(),
    )
    .expect("parent sema");
    let encoded = serialize_mod(&parent_mods[0]);
    let decoded = deserialize_mod(&encoded).expect("decode parent mod");
    let submod_src = r#"
submodule (m_sep_priv_parent) sm_child
  implicit none
contains
  module function double_it(x) result(y)
    real(wp), intent(in) :: x
    real(wp) :: y
    y = 2.0_wp * x
  end function double_it
end submodule sm_child
"#;
    let parsed_sub = parse(submod_src, SourceForm::Free).unwrap();
    let mut sub_opts = SemaOptions::default();
    sub_opts.external_modules.push(decoded);
    analyze_units(
        &[SourceUnit {
            file_name: String::from("sep_child.f90"),
            external_only: false,
            file: parsed_sub,
        }],
        sub_opts,
    )
    .expect("submodule must inherit PRIVATE parameter wp from .mod");
}

#[test]
fn deserialize_refuses_malformed_mod_text() {
    assert!(deserialize_mod("!BADC_F90_MOD v1\nMODULE m\nTYPE 0 t 0 0\n").is_none());
    assert!(deserialize_mod("!BADC_F90_MOD v1\nMODULE m\nBOGUS foo\nEND\n").is_none());
    assert!(deserialize_mod("!BADC_F90_MOD v1\nMODULE \nEND\n").is_none());
    assert!(deserialize_mod("MODULE m2;\nBEGIN\nEND m2.\n").is_none());
}

#[test]
fn private_types_reached_from_public_procedures_round_trip() {
    // Private derived types referenced by public procedures must serialize transitively,
    // along with parameter intents and field default initializers.
    let mod_src = r#"
        module priv_closure_mod
          implicit none
          private
          public :: use_box
          type :: inner_t
            integer :: tag = 7
          end type inner_t
          type :: box_t
            type(inner_t) :: inner
          end type box_t
        contains
          subroutine use_box(b, outv)
            type(box_t), intent(in) :: b
            integer, intent(out) :: outv
            outv = b%inner%tag
          end subroutine use_box
        end module priv_closure_mod
    "#;
    let file = parse(mod_src, SourceForm::Free).expect("parse priv_closure_mod");
    let unit = SourceUnit {
        file_name: String::from("priv_closure_mod.f90"),
        external_only: false,
        file,
    };
    let (_hir, emitted) = analyze_units(&[unit], SemaOptions::default()).expect("analyze");
    let text = serialize_mod(&emitted[0]);
    let back = deserialize_mod(&text).expect("roundtrip priv_closure_mod");
    assert!(back.derived_types.contains_key("inner_t"));
    assert!(back.derived_types.contains_key("box_t"));
    assert!(back.private_names.contains("inner_t"));
    assert!(
        back.derived_types["inner_t"].fields[0]
            .default_init
            .is_some()
    );
    assert_eq!(
        back.procs["use_box"].params[0].intent,
        Some(ast::IntentKind::In)
    );
    assert_eq!(
        back.procs["use_box"].params[1].intent,
        Some(ast::IntentKind::Out)
    );
}

#[test]
fn structure_constant_and_generic_interfaces_round_trip() {
    // A structure constant and the explicit-interface flag of generic specifics survive a round trip.
    let mod_src = r#"
module struct_gen_mod
  implicit none
  type :: empty_t
  end type empty_t
  type :: pair_t
    type(empty_t) :: tag
    integer :: a
    real(8) :: b
  end type pair_t
  type(pair_t), parameter :: P_VAL = pair_t(empty_t(), 13, 2.5d0)
  integer :: m_arr(4)
  data (m_arr(i), i=1,4) / 2, 4, 6, 8 /
  private
  public :: pair_t, P_VAL, m_arr, gen_fn
  interface gen_fn
    module procedure gen_scalar, gen_vec
  end interface gen_fn
contains
  integer function gen_scalar(x)
    integer, intent(in) :: x
    gen_scalar = x + 1
  end function gen_scalar
  integer function gen_vec(x)
    integer, intent(in) :: x(:)
    gen_vec = sum(x)
  end function gen_vec
end module struct_gen_mod
"#;
    let mod_file = parse(mod_src, SourceForm::Free).expect("struct_gen_mod parse");
    let mod_unit = SourceUnit {
        file_name: String::from("struct_gen_mod.f90"),
        external_only: false,
        file: mod_file,
    };
    let (_, mods) =
        analyze_units(&[mod_unit], SemaOptions::default()).expect("struct_gen_mod sema");
    let encoded = serialize_mod(&mods[0]);
    let decoded = deserialize_mod(&encoded).expect("struct_gen_mod decode");
    assert!(decoded.constants.contains_key("p_val"));
    assert!(!decoded.procs.contains_key("gen_scalar"));
    assert_eq!(decoded.generics["gen_fn"].len(), 2);
    assert!(decoded.generics["gen_fn"][0].has_explicit_interface);
}

#[test]
fn private_types_hidden_and_pointer_allocatable_results_round_trip() {
    let mod_src = r#"
module vis_mod
  implicit none
  private
  type, public :: pub_t
    integer :: x = 5
  end type pub_t
  type :: priv_t
    integer :: y = 9
  end type priv_t
  integer, target :: backing(3) = [10, 20, 30]
  public :: get_ptr, make_alloc
contains
  function get_ptr() result(p)
    integer, pointer :: p(:)
    p => backing
  end function get_ptr
  function make_alloc() result(a)
    integer, allocatable :: a(:)
    allocate(a(2))
    a = [7, 8]
  end function make_alloc
end module vis_mod
"#;
    let sf = parse(mod_src, SourceForm::Free).unwrap();
    let unit = SourceUnit {
        file_name: String::from("vis_mod.f90"),
        external_only: false,
        file: sf,
    };
    let (_, mods) = analyze_units(&[unit], SemaOptions::default()).unwrap();
    let raw = serialize_mod(&mods[0]);
    let decoded = deserialize_mod(&raw).unwrap();
    assert!(decoded.derived_types.contains_key("pub_t"));
    assert!(!decoded.derived_types.contains_key("priv_t"));
    assert!(decoded.procs["get_ptr"].ret_is_pointer);
    assert!(!decoded.procs["get_ptr"].ret_is_allocatable);
    assert!(decoded.procs["make_alloc"].ret_is_allocatable);
}

#[test]
fn deserialize_refuses_unknown_kind_tags() {
    assert!(
        deserialize_mod("!BADC_F90_MOD v1\nMODULE badk\nVAR x I255 S 0 0 0 badk_x\nEND\n")
            .is_none()
    );
    assert!(
        deserialize_mod("!BADC_F90_MOD v1\nMODULE badr\nVAR x R16 S 0 0 0 badr_x\nEND\n").is_none()
    );
}

#[test]
fn defined_operator_and_kind_suffixes_in_dummy_specs_round_trip() {
    // Dummy bounds and lengths using a defined operator, `d` exponents, and kind suffixes survive a
    // round trip; local array bounds and lengths are not part of the procedure's interface.
    let mod_src = r#"
module m_specs
  implicit none
  interface operator(.bump.)
    module procedure bump_i
  end interface
contains
  pure integer function bump_i(x, y)
    integer, intent(in) :: x, y
    bump_i = x + y
  end function bump_i

  subroutine sub_meta(n, a, s)
    integer, intent(in) :: n
    real(8), intent(in) :: a(n .bump. int(1.0d0) + int(1.0_8) + merge(1, 0, .true._1))
    character(len=n .bump. 2), intent(in) :: s
    real(8) :: local_only(10)
    character(len=7) :: local_str
    local_only = a(1)
    local_str = s
  end subroutine sub_meta
end module m_specs
"#;
    let file = parse(mod_src, SourceForm::Free).unwrap();
    let (_, mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("m_specs.f90"),
            external_only: false,
            file,
        }],
        SemaOptions::default(),
    )
    .unwrap();
    assert_eq!(mods.len(), 1);
    let sig = &mods[0].procs["sub_meta"];
    assert!(sig.param_dim_specs.contains_key("a"));
    assert!(!sig.param_dim_specs.contains_key("local_only"));
    assert!(sig.param_char_lens.contains_key("s"));
    assert!(!sig.param_char_lens.contains_key("local_str"));
    let encoded = serialize_mod(&mods[0]);
    let decoded = deserialize_mod(&encoded).expect("round-trip .mod with defined op & kinds");
    let dsig = &decoded.procs["sub_meta"];
    assert!(dsig.param_dim_specs.contains_key("a"));
    assert!(dsig.param_char_lens.contains_key("s"));
}

#[test]
fn deserialize_refuses_oversized_constant_array_bounds() {
    assert!(
        deserialize_mod("!BADC_F90_MOD v1\nMODULE m\nCONST a A I4 1:9223372036854775807 0\n")
            .is_none()
    );
    assert!(
        deserialize_mod(
            "!BADC_F90_MOD v1\nMODULE m\nCONST a A I4 1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1 1 I 4 0\n"
        )
        .is_none()
    );
}

#[test]
fn deserialize_refuses_oversized_lengths_and_bounds() {
    assert!(
        deserialize_mod(
            "!BADC_F90_MOD v1\nMODULE m\nVAR s __m_MOD_s 0 0 C8\nCONST a A I4 1:1 1 I 4 0\n"
        )
        .is_some()
    );
    for bad_mod in [
        "!BADC_F90_MOD v1\nMODULE m\nVAR s __m_MOD_s 0 0 C9223372036854775807\n",
        "!BADC_F90_MOD v1\nMODULE m\nVAR a __m_MOD_a 0 0 I4@E1:1000000000\n",
        "!BADC_F90_MOD v1\nMODULE m\nVAR a __m_MOD_a 0 0 I4@E1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1\n",
        "!BADC_F90_MOD v1\nMODULE m\nCONST a A I4 - 1 I 4 0\n",
    ] {
        assert!(
            deserialize_mod(bad_mod).is_none(),
            "corrupted mod must be rejected:\n{bad_mod}"
        );
    }
}

#[test]
fn imported_oversized_derived_type_rejected() {
    let huge_dt_mod = concat!(
        "!BADC_F90_MOD v1\nMODULE m_big\n",
        "TYPE 0 big 0 0 m_big big\n",
        "FIELD f1 0 0 I4@E1:10000000\n",
        "FIELD f2 0 0 I4@E1:10000000\n",
        "FIELD f3 0 0 I4@E1:10000000\n",
        "FIELD f4 0 0 I4@E1:10000000\n",
        "FIELD f5 0 0 I4@E1:10000000\n",
        "FIELD f6 0 0 I4@E1:10000000\n",
        "FIELD f7 0 0 I4@E1:10000000\n",
        "FIELD f8 0 0 I4@E1:10000000\n",
        "ENDTYPE\n",
    );
    let parsed_big = deserialize_mod(huge_dt_mod).expect("deserialize huge dt mod");
    let use_big = parse(
        "program p\n  use m_big\n  type(big) :: b\nend program p\n",
        SourceForm::Free,
    )
    .expect("parse");
    let mut opts_big = SemaOptions::default();
    opts_big.external_modules.push(parsed_big);
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("big_dt.f90"),
                external_only: false,
                file: use_big,
            }],
            opts_big,
        )
        .is_err(),
        "oversized imported derived type must be rejected"
    );
}

#[test]
fn deserialize_refuses_constant_array_over_byte_limit() {
    // A crafted `.mod` CONST character array past the 16 MiB constant limit.
    let hex_chunk: String = core::iter::repeat_n("61", 100_000).collect();
    let mut big_const_mod =
        String::from("!BADC_F90_MOD v1\nMODULE m_cbig\nCONST big A S100000 1:200 200");
    for _ in 0..200 {
        big_const_mod.push_str(" S ");
        big_const_mod.push_str(&hex_chunk);
    }
    big_const_mod.push('\n');
    assert!(
        deserialize_mod(&big_const_mod).is_none(),
        "oversized .mod CONST array must be rejected"
    );
}

#[test]
fn imported_structure_constant_over_storage_limit_rejected() {
    // Crafted .mod with a CONST array of derived structs whose storage exceeds 256 MiB.
    let mut struct_const_mod = String::from(concat!(
        "!BADC_F90_MOD v1\nMODULE m_sbig\n",
        "TYPE 0 bigs 0 0 m_sbig bigs\n",
        "FIELD buf 0 0 I4@E1:10000000\n",
        "ENDTYPE\n",
        "CONST sc A T0 1:10 10",
    ));
    for _ in 0..10 {
        struct_const_mod.push_str(" U 0 1 I 4 0");
    }
    struct_const_mod.push('\n');
    let parsed_sbig = deserialize_mod(&struct_const_mod).expect("deserialize small payload");
    let use_sbig = parse(
        "program p\n  use m_sbig\n  integer :: x\n  x = 1\nend program p\n",
        SourceForm::Free,
    )
    .expect("parse");
    let mut opts_sbig = SemaOptions::default();
    opts_sbig.external_modules.push(parsed_sbig);
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("sbig.f90"),
                external_only: false,
                file: use_sbig,
            }],
            opts_sbig,
        )
        .is_err(),
        "oversized imported CONST struct array must be rejected"
    );
}

#[test]
fn modfile_abstract_interface_round_trip_and_abstract_generic_member_refused() {
    let abs_mod_src = r#"
module abs_iface_mod
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  procedure(proto) :: concrete_p
end module abs_iface_mod
"#;
    let abs_sf = parse(abs_mod_src, SourceForm::Free).expect("parse abs_mod_src");
    let (_, mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("abs_iface_mod.f90"),
            external_only: false,
            file: abs_sf,
        }],
        SemaOptions::default(),
    )
    .expect("sema abs_mod_src");
    let iface = mods
        .iter()
        .find(|m| m.name == "abs_iface_mod")
        .expect("abs_iface_mod");
    assert!(iface.procs["proto"].is_abstract);
    assert!(!iface.procs["concrete_p"].is_abstract);
    let mod_txt = serialize_mod(iface);
    assert!(
        mod_txt.contains("ABSTRACT\n"),
        "missing ABSTRACT:\n{mod_txt}"
    );
    let decoded = deserialize_mod(&mod_txt).expect("deserialize abs_iface_mod");
    assert!(decoded.procs["proto"].is_abstract);
    assert!(!decoded.procs["concrete_p"].is_abstract);
    // A generic interface whose specific is an abstract interface.
    let bad_gen_mod = "!BADC_F90_MOD v1\nMODULE m_bad_abs\nGENERIC g proto proto_ S 0 0 1 0 0 - V\nABSTRACT\nENDPROC\n";
    assert!(deserialize_mod(bad_gen_mod).is_none());
}

#[test]
fn modfile_separate_external_and_intrinsic_entries_round_trip() {
    let mod_src = r#"
module sep_ext_intr_mod
  implicit none
  private
  public :: ext_s, ext_s2, dsin, sep_s, plain_s, pub_g
  external :: ext_s
  procedure() :: ext_s2
  intrinsic :: dsin
  interface
    module subroutine sep_s(x)
      integer, intent(inout) :: x
    end subroutine
  end interface
  interface pub_g
    module subroutine priv_sep(x)
      integer, intent(inout) :: x
    end subroutine
  end interface
contains
  subroutine plain_s()
  end subroutine
end module
"#;
    let parsed_m = parse(mod_src, SourceForm::Free).expect("parse sep_ext_intr_mod");
    let (_, mods_m) = analyze_units(
        &[SourceUnit {
            file_name: String::from("sep_ext_intr_mod.f90"),
            external_only: false,
            file: parsed_m,
        }],
        SemaOptions::default(),
    )
    .expect("sema sep_ext_intr_mod");
    let iface = mods_m
        .iter()
        .find(|m| m.name == "sep_ext_intr_mod")
        .expect("sep_ext_intr_mod iface");
    let txt = serialize_mod(iface);
    assert!(
        txt.contains("SEPARATE\n"),
        "expected SEPARATE in .mod:\n{txt}"
    );
    assert!(
        txt.contains("PRIV priv_sep\n"),
        "expected PRIV priv_sep in .mod:\n{txt}"
    );
    assert!(
        txt.contains("EXT ext_s\n"),
        "expected EXT ext_s in .mod:\n{txt}"
    );
    assert!(
        txt.contains("EXT ext_s2\n"),
        "expected EXT ext_s2 in .mod:\n{txt}"
    );
    assert!(
        txt.contains("INTR dsin\n"),
        "expected INTR dsin in .mod:\n{txt}"
    );
    let rt = deserialize_mod(&txt).expect("deserialize sep_ext_intr_mod");
    assert!(rt.procs["sep_s"].is_separate_iface);
    assert!(rt.procs["priv_sep"].is_separate_iface);
    assert!(rt.private_names.contains("priv_sep"));
    assert!(!rt.procs["plain_s"].is_separate_iface);
    assert!(rt.external_names.contains_key("ext_s"));
    assert!(rt.external_names.contains_key("ext_s2"));
    assert!(rt.intrinsic_names.contains_key("dsin"));

    // A submodule compiled against the read `.mod` defines its public and private
    // separate module procedures and cannot define a module procedure of the parent.
    let sub_ok = parse(
        "submodule (sep_ext_intr_mod) sm_ok\ncontains\n  module subroutine sep_s(x)\n    integer, intent(inout) :: x\n    x = x + 1\n  end subroutine\n  module procedure priv_sep\n    x = x + 2\n  end procedure\nend submodule\n",
        SourceForm::Free,
    )
    .unwrap();
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("sm_ok.f90"),
                external_only: false,
                file: sub_ok,
            }],
            SemaOptions {
                external_modules: vec![rt.clone()],
                ..Default::default()
            },
        )
        .is_ok(),
        "separate submodule implementing SEPARATE proc via .mod should succeed"
    );
    let sub_bad = parse(
        "submodule (sep_ext_intr_mod) sm_bad\ncontains\n  module procedure plain_s\n  end procedure\nend submodule\n",
        SourceForm::Free,
    )
    .unwrap();
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("sm_bad.f90"),
                external_only: false,
                file: sub_bad,
            }],
            SemaOptions {
                external_modules: vec![rt.clone()],
                ..Default::default()
            },
        )
        .is_err(),
        "separate submodule redefining CONTAINS proc via .mod must fail"
    );
    // A name both EXT and INTR; an abstract interface and a generic of the same name.
    let bad_ext_intr = format!("{txt}INTR ext_s\n");
    assert!(deserialize_mod(&bad_ext_intr).is_none());
    let bad_abs_gen = format!(
        "{}\nMODULE m_bad_ag\nIMPLICIT NONE\nPROC f f f_ S 0 0 1 0 0 - V\nABSTRACT\nENDPROC\nGENERIC f impl __m_bad_ag_MOD_impl S 0 0 1 0 0 - V\nENDPROC\n",
        MOD_MAGIC
    );
    assert!(deserialize_mod(&bad_abs_gen).is_none());
}

#[test]
fn modfile_use_renamed_external_and_intrinsic_entries_round_trip() {
    let mod_rt_src = r#"
module ext_intr_base
  external :: real_sub
  procedure() :: real_sub2
  intrinsic :: dsin
end module
module ext_intr_reexport
  use ext_intr_base, only: aliased_sub => real_sub, aliased_sub2 => real_sub2, aliased_sin => dsin
end module
"#;
    let parsed_rt = parse(mod_rt_src, SourceForm::Free).expect("parse ext_intr_reexport");
    let (_, mods_rt) = analyze_units(
        &[SourceUnit {
            file_name: String::from("ext_intr_reexport.f90"),
            external_only: false,
            file: parsed_rt,
        }],
        SemaOptions::default(),
    )
    .expect("sema ext_intr_reexport");
    let iface_re = mods_rt
        .iter()
        .find(|m| m.name == "ext_intr_reexport")
        .expect("ext_intr_reexport iface");
    let txt_re = serialize_mod(iface_re);
    assert!(
        txt_re.contains("EXT aliased_sub real_sub R4\n"),
        "expected renamed EXT in .mod:\n{txt_re}"
    );
    assert!(
        txt_re.contains("EXT aliased_sub2 real_sub2 R4\n"),
        "expected renamed bare PROCEDURE EXT in .mod:\n{txt_re}"
    );
    assert!(
        txt_re.contains("INTR aliased_sin dsin\n"),
        "expected renamed INTR in .mod:\n{txt_re}"
    );
    let rt_re = deserialize_mod(&txt_re).expect("deserialize ext_intr_reexport");
    assert_eq!(
        rt_re
            .external_names
            .get("aliased_sub")
            .map(|i| i.target.as_str()),
        Some("real_sub")
    );
    assert_eq!(
        rt_re
            .external_names
            .get("aliased_sub")
            .and_then(|i| i.implicit_ret),
        Some(crate::fortran::types::BaseType::Real(4))
    );
    assert_eq!(
        rt_re
            .external_names
            .get("aliased_sub2")
            .map(|i| i.target.as_str()),
        Some("real_sub2")
    );
    assert_eq!(
        rt_re.intrinsic_names.get("aliased_sin").map(String::as_str),
        Some("dsin")
    );
}

#[test]
fn modfile_implicit_types_of_use_renamed_externals_round_trip_and_malformed_entries_refused() {
    let mod_rt_src = r#"
module implicit_ext_base
  type :: box_t
    integer :: v
  end type
  implicit double precision (a-h, o-z)
  implicit type(box_t) (b)
  external :: dfun, bfun
end module
module implicit_ext_reexport
  use implicit_ext_base, only: idfun => dfun, ibfun => bfun
  implicit none
end module
"#;
    let parsed_rt = parse(mod_rt_src, SourceForm::Free).expect("parse implicit_ext_reexport");
    let (_, mods_rt) = analyze_units(
        &[SourceUnit {
            file_name: String::from("implicit_ext_reexport.f90"),
            external_only: false,
            file: parsed_rt,
        }],
        SemaOptions::default(),
    )
    .expect("sema implicit_ext_reexport");
    let iface_re = mods_rt
        .iter()
        .find(|m| m.name == "implicit_ext_reexport")
        .expect("implicit_ext_reexport iface");
    let txt_re = serialize_mod(iface_re);
    assert!(
        txt_re.contains("EXT idfun dfun R8\n"),
        "expected EXT idfun dfun R8 in .mod:\n{txt_re}"
    );
    assert!(
        txt_re.contains("EXT ibfun bfun T"),
        "expected derived implicit EXT ibfun bfun T... in .mod:\n{txt_re}"
    );
    let rt_re = deserialize_mod(&txt_re).expect("deserialize implicit_ext_reexport");
    assert_eq!(
        rt_re
            .external_names
            .get("idfun")
            .map(|i| (i.target.as_str(), i.implicit_ret)),
        Some(("dfun", Some(crate::fortran::types::BaseType::Real(8))))
    );
    assert!(matches!(
        rt_re
            .external_names
            .get("ibfun")
            .and_then(|i| i.implicit_ret),
        Some(crate::fortran::types::BaseType::Derived(_))
    ));
    // EXT of a void, deferred-length character, or undefined derived type; INTR with a type.
    let bad_ext_void = format!("{txt_re}EXT bad_e bad_e V\n");
    assert!(deserialize_mod(&bad_ext_void).is_none());
    let bad_ext_def = format!("{txt_re}EXT bad_e bad_e S:\n");
    assert!(deserialize_mod(&bad_ext_def).is_none());
    let bad_ext_oob = format!("{txt_re}EXT bad_e bad_e T999\n");
    assert!(deserialize_mod(&bad_ext_oob).is_none());
    let bad_intr_3tok = format!("{txt_re}INTR a b c\n");
    assert!(deserialize_mod(&bad_intr_3tok).is_none());
}

/// An EXTERNAL statement before IMPLICIT INTEGER (a-z) records the type the IMPLICIT gives.
#[test]
fn modfile_external_declared_before_implicit_statement_round_trip() {
    let mod_ord_src = r#"
module ext_before_implicit
  external :: ifun
  implicit integer (a-z)
end module
"#;
    let parsed_ord = parse(mod_ord_src, SourceForm::Free).expect("parse ext_before_implicit");
    let (_, mods_ord) = analyze_units(
        &[SourceUnit {
            file_name: String::from("ext_before_implicit.f90"),
            external_only: false,
            file: parsed_ord,
        }],
        SemaOptions::default(),
    )
    .expect("sema ext_before_implicit");
    let iface_ord = mods_ord
        .iter()
        .find(|m| m.name == "ext_before_implicit")
        .expect("ext_before_implicit iface");
    let txt_ord = serialize_mod(iface_ord);
    assert!(
        txt_ord.contains("EXT ifun ifun I4\n"),
        "expected EXT ifun ifun I4 in .mod:\n{txt_ord}"
    );
    let rt_ord = deserialize_mod(&txt_ord).expect("deserialize ext_before_implicit");
    assert_eq!(
        rt_ord.external_names.get("ifun").map(|i| (
            i.target.as_str(),
            i.implicit_ret,
            i.fixed_implicit
        )),
        Some((
            "ifun",
            Some(crate::fortran::types::BaseType::Integer(4)),
            true
        ))
    );
}

#[test]
fn crafted_mod_procedure_and_constant_records_refused() {
    for (label, text) in [
        (
            "duplicate_dummy_names",
            "!BADC_F90_MOD v1\nMODULE m_dup\nIMPLICIT NONE\nPROC f f __m_dup_MOD_f F 0 0 1 0 0 r I4\nPARAM x 0 0 0 0 0 - I4\nPARAM x 0 0 0 0 0 - I4\nENDPROC\n",
        ),
        (
            "result_named_like_a_dummy",
            "!BADC_F90_MOD v1\nMODULE m_res\nIMPLICIT NONE\nPROC f f __m_res_MOD_f F 0 0 1 0 0 x I4\nPARAM x 0 0 0 0 0 - I4\nENDPROC\n",
        ),
        (
            "character_length_of_unknown_dummy",
            "!BADC_F90_MOD v1\nMODULE m_cl\nIMPLICIT NONE\nPROC f f __m_cl_MOD_f S 0 0 1 0 0 - V\nPARAM x 0 0 0 0 0 - I4\nPCHAR ghost C 5\nENDPROC\n",
        ),
        (
            "deferred_shape_dummy_neither_allocatable_nor_pointer",
            "!BADC_F90_MOD v1\nMODULE m_def\nIMPLICIT NONE\nPROC f f __m_def_MOD_f S 0 0 1 0 0 - V\nPARAM x 0 0 0 0 0 - I4 D(:)\nENDPROC\n",
        ),
        (
            "deferred_shape_with_lower_bound",
            "!BADC_F90_MOD v1\nMODULE m_lb\nIMPLICIT NONE\nVAR v __m_lb_MOD_v 1 0 I4 D(:2)\n",
        ),
        (
            "character_array_constant_element_shorter_than_its_length",
            "!BADC_F90_MOD v1\nMODULE m_ch\nIMPLICIT NONE\nCONST c A C4 1 1:1 1 C 2 4142\n",
        ),
    ] {
        assert!(deserialize_mod(text).is_none(), "{label}: accepted");
    }
}

#[test]
fn mod_round_trip_of_character_function_dummy() {
    let src = r#"
module m_pchar
  implicit none
contains
  subroutine caller(f, n)
    character(len=5), external :: f
    integer, intent(out) :: n
    n = len(f())
  end subroutine caller
end module m_pchar
"#;
    let (_, mods) = analyze_source_with_options(src, &CompileOptions::default()).expect("analyze");
    let iface = mods.iter().find(|m| m.name == "m_pchar").expect("m_pchar");
    let ser = serialize_mod(iface);
    assert!(
        deserialize_mod(&ser).is_some(),
        "m_pchar .mod must round-trip:\n{ser}"
    );
}

#[test]
fn mod_round_trip_of_character_function_pointers_and_sequence_constants() {
    let src = r#"
module m_proc_ptr
  implicit none
  abstract interface
    function fn_iface(n)
      integer, intent(in) :: n
      character(len=n) :: fn_iface
    end function
    integer function f_match(x)
      integer, intent(in) :: x
    end function
  end interface
  procedure(fn_iface), pointer :: fp => null()
  procedure(f_match), pointer :: x => null()
end module m_proc_ptr

module m_seq1
  implicit none
  type :: pt
    sequence
    integer :: x
  end type
end module m_seq1

module m_seq2
  use m_seq1, only: pt1 => pt
  type :: pt
    sequence
    integer :: x
  end type
  type(pt1), parameter :: a = pt1(1)
  type(pt),  parameter :: b = pt(2)
  type(pt1), parameter :: arr(2) = merge(a, b, [.true., .false.])
  type(pt1), parameter :: sc = merge(a, b, .false.)
end module m_seq2
"#;
    let (_, mods) = analyze_source_with_options(src, &CompileOptions::default()).expect("analyze");
    for name in ["m_proc_ptr", "m_seq2"] {
        let iface = mods.iter().find(|m| m.name == name).expect(name);
        let text = serialize_mod(iface);
        assert!(
            deserialize_mod(&text).is_some(),
            "{name}.mod failed round-trip:\n{text}"
        );
    }
}

#[test]
fn mod_exports_specific_interface_bodies_of_a_generic() {
    let src = r#"
module m_gen
  implicit none
  interface my_gen
    integer function ext_sum(a)
      integer, intent(in) :: a(:)
    end function
  end interface
end module m_gen
"#;
    let (_, mods) = analyze_source_with_options(src, &CompileOptions::default()).expect("analyze");
    let m = mods.iter().find(|i| i.name == "m_gen").expect("m_gen");
    assert!(
        m.procs.contains_key("ext_sum"),
        "specific body in generic INTERFACE must be exported in .mod"
    );
    let ser = serialize_mod(m);
    let decoded = deserialize_mod(&ser).expect("decode m_gen");
    assert!(decoded.procs.contains_key("ext_sum"));
}

#[test]
#[cfg(feature = "std")]
fn mod_specification_expressions_with_constructors_complex_and_boz_reach_a_submodule() {
    let src = r#"
module m_spec
  implicit none
  interface
    module subroutine fill(n, a, s, b, c)
      integer, intent(in) :: n
      integer, intent(out) :: a(sum([(i, i = 1, n)]))
      character(len=int(real((2.0, 3.0))) + int(z'4')), intent(out) :: s
      integer, intent(out) :: b(int(z'3'))
      integer, intent(out) :: c(int(real((4.0, 1.0))))
    end subroutine
  end interface
end module
"#;
    let (_, mods) = analyze_source_with_options(src, &CompileOptions::default()).expect("analyze");
    let iface = mods.iter().find(|m| m.name == "m_spec").expect("m_spec");
    let mod_text = serialize_mod(iface);
    assert!(
        mod_text.contains("PDIM a ") && mod_text.contains("PCLEN s "),
        "PDIM/PCLEN must be serialized for array constructor, complex, and BOZ bounds:\n{mod_text}"
    );
    assert!(
        mod_text.contains("PDIM b ") && mod_text.contains("PDIM c "),
        "PDIM b/c must be serialized for BOZ and complex bounds:\n{mod_text}"
    );
    let decoded = deserialize_mod(&mod_text).expect("deserialize m_spec");
    let opts = CompileOptions {
        external_modules: alloc::vec![decoded],
        ..CompileOptions::default()
    };
    assert_eq!(
        run_all_opts(
            r#"
submodule (m_spec) sm_spec
contains
  module procedure fill
    integer :: i
    do i = 1, size(a)
      a(i) = i * 10
    end do
    s = 'abcdef'
    b = [1, 2, 3]
    c = [4, 5, 6, 7]
  end procedure
end submodule

program spec_submodule
  use m_spec
  implicit none
  integer :: a(6), b(3), c(4)
  character(len=6) :: s
  call fill(3, a, s, b, c)
  if (sum(a) /= 210) stop 1
  if (len(s) /= 6 .or. s /= 'abcdef') stop 2
  if (sum(b) /= 6 .or. sum(c) /= 22) stop 3
  stop 421
end program
"#,
            &opts
        ),
        421
    );
}

#[test]
#[cfg(feature = "std")]
fn mod_member_inquiries_serialized_without_parentheses() {
    let src = r#"
module m_mem
  implicit none
  type :: box
    integer, allocatable :: a(:)
    integer, pointer :: p => null()
    character(len=5) :: s
  end type
  interface
    module subroutine mem_sub(b, y, z, out_s)
      type(box), intent(in) :: b
      integer, intent(out) :: y(merge(2, 1, allocated(b%a)))
      integer, intent(out) :: z(merge(3, 1, associated(b%p)))
      character(len=len(b%s(2:4))), intent(out) :: out_s
    end subroutine
  end interface
end module
"#;
    let (_, mods) = analyze_source_with_options(src, &CompileOptions::default()).expect("analyze");
    let iface = mods.iter().find(|m| m.name == "m_mem").expect("m_mem");
    let text = serialize_mod(iface);
    assert!(
        text.contains("allocated(b%a)")
            && text.contains("associated(b%p)")
            && text.contains("len(b%s(2:4))"),
        "Member expressions must not be wrapped in parentheses in .mod:\n{text}"
    );
    let decoded = deserialize_mod(&text).expect("deserialize m_mem");
    let opts = CompileOptions {
        external_modules: alloc::vec![decoded],
        ..CompileOptions::default()
    };
    assert_eq!(
        run_all_opts(
            r#"
submodule (m_mem) sm_mem
contains
  module procedure mem_sub
    y = size(y) * 10
    z = size(z) * 100
    out_s = b%s(2:4)
  end procedure
end submodule

program mem_submodule
  use m_mem
  implicit none
  type(box) :: b
  integer, target :: t = 5
  integer :: y(2), z(3)
  character(len=3) :: s3
  allocate(b%a(4))
  b%p => t
  b%s = 'abcde'
  call mem_sub(b, y, z, s3)
  if (sum(y) /= 40 .or. sum(z) /= 900 .or. s3 /= 'bcd') stop 1
  stop 431
end program
"#,
            &opts
        ),
        431
    );
}

#[test]
#[cfg(feature = "std")]
fn mod_specification_expressions_starting_with_format() {
    let src = r#"
module m_fmt
  implicit none
  interface
    module function fmt_f(format) result(r)
      integer, intent(in) :: format(2)
      character(len=format(1)) :: r
    end function
    module subroutine fmt_s(format, a)
      integer, intent(in) :: format(2)
      integer, intent(out) :: a(format(1))
    end subroutine
  end interface
end module
"#;
    let (_, mods) = analyze_source_with_options(src, &CompileOptions::default()).expect("analyze");
    let iface = mods.iter().find(|m| m.name == "m_fmt").expect("m_fmt");
    let text = serialize_mod(iface);
    assert!(
        text.contains("PCLEN r format(1)") && text.contains("PDIM a format(1)"),
        "expected format(1) in PCLEN/PDIM:\n{text}"
    );
    let decoded = deserialize_mod(&text).expect("deserialize m_fmt");
    let labeled_pclen = text.replace("PCLEN r format(1)", "PCLEN r 10 format(1)");
    assert!(
        deserialize_mod(&labeled_pclen).is_none(),
        "PCLEN with a leading label must be refused"
    );
    let labeled_pdim = text.replace("PDIM a format(1)", "PDIM a 10 format(1)");
    assert!(
        deserialize_mod(&labeled_pdim).is_none(),
        "PDIM with a leading label must be refused"
    );
    let opts = CompileOptions {
        external_modules: alloc::vec![decoded],
        ..CompileOptions::default()
    };
    assert_eq!(
        run_all_opts(
            r#"
submodule (m_fmt) sm_fmt
contains
  module procedure fmt_f
    r = 'abcd'
  end procedure
  module procedure fmt_s
    integer :: i
    do i = 1, size(a)
      a(i) = i * 5
    end do
  end procedure
end submodule

program fmt_submodule
  use m_fmt
  implicit none
  integer :: fmt(2), a(4)
  character(len=4) :: s
  fmt = [4, 9]
  s = fmt_f(fmt)
  call fmt_s(fmt, a)
  if (s /= 'abcd' .or. sum(a) /= 50) stop 1
  stop 441
end program
"#,
            &opts
        ),
        441
    );
}

#[test]
fn crafted_mod_specification_expressions_with_trailing_comments_refused() {
    let src = r#"
module m_spec
  implicit none
  interface
    module function spec_f(n) result(r)
      integer, intent(in) :: n
      character(len=n) :: r
    end function
    module subroutine spec_s(n, a)
      integer, intent(in) :: n
      integer, intent(out) :: a(1:n)
    end subroutine
  end interface
end module
"#;
    let (_, mods) = analyze_source_with_options(src, &CompileOptions::default()).expect("analyze");
    let iface = mods.iter().find(|m| m.name == "m_spec").expect("m_spec");
    let text = serialize_mod(iface);
    assert!(
        deserialize_mod(&text).is_some(),
        "valid m_spec .mod should deserialize"
    );
    let bad_pdim = text.replace("PDIM a 1:n", "PDIM a 1:n) ! garbage");
    assert_ne!(bad_pdim, text);
    assert!(
        deserialize_mod(&bad_pdim).is_none(),
        "PDIM with an inline comment should be refused"
    );
    let bad_pclen = text.replace("PCLEN r n", "PCLEN r n) ! garbage");
    assert_ne!(bad_pclen, text);
    assert!(
        deserialize_mod(&bad_pclen).is_none(),
        "PCLEN with an inline comment should be refused"
    );
}

#[test]
fn crafted_mod_null_constant_of_non_pointer_component_refused() {
    let ok_derived = "\
!BADC_F90_MOD v1
MODULE bad_null_field
IMPLICIT NONE
TYPE 0 inner 0 0 bad_null_field inner
FIELD x 0 0 I4
ENDTYPE
TYPE 1 outer 0 0 bad_null_field outer
FIELD in 0 0 T0
ENDTYPE
CONST ok U 1 1 U 0 1 I 4 7
";
    assert!(
        deserialize_mod(ok_derived).is_some(),
        "a derived component with an integer value must parse"
    );
    let ok_c_ptr_null = "\
!BADC_F90_MOD v1
MODULE bad_null_field
IMPLICIT NONE
TYPE 0 outer 0 0 bad_null_field outer
FIELD cp 0 0 CP
ENDTYPE
CONST ok U 0 1 N
";
    assert!(
        deserialize_mod(ok_c_ptr_null).is_some(),
        "a null constant for a C_PTR component must parse"
    );
    let null_derived = "\
!BADC_F90_MOD v1
MODULE bad_null_field
IMPLICIT NONE
TYPE 0 inner 0 0 bad_null_field inner
FIELD x 0 0 I4
ENDTYPE
TYPE 1 outer 0 0 bad_null_field outer
FIELD in 0 0 T0
ENDTYPE
CONST bad U 1 1 N
";
    assert!(
        deserialize_mod(null_derived).is_none(),
        "a null constant for a non-pointer derived component must be refused"
    );
}

/// The interfaces of the modules of `src`.
fn module_interfaces(src: &str) -> Vec<ModuleInterface> {
    analyze_source_with_options(src, &CompileOptions::default())
        .unwrap_or_else(|errs| panic!("{errs:?}"))
        .1
}

/// Analysis of `src` with the modules `ifaces` available to USE.
fn analyze_with_modules(src: &str, ifaces: Vec<ModuleInterface>) -> Result<(), Vec<FortranError>> {
    let opts = CompileOptions {
        external_modules: ifaces,
        ..CompileOptions::default()
    };
    analyze_source_with_options(src, &opts).map(|_| ())
}

#[test]
fn zero_sized_arrays_with_huge_extents_round_trip() {
    for src in [
        "module m_zero_rank3\n  integer :: a(100000, 100000, 0)\nend module m_zero_rank3\n",
        "module m_zero_rank2\n  integer :: a(300000000, 0)\nend module m_zero_rank2\n",
    ] {
        let text = serialize_mod(&module_interfaces(src)[0]);
        assert!(deserialize_mod(&text).is_some(), "{text}");
    }
}

#[test]
fn private_operator_and_assignment_not_written() {
    let text = serialize_mod(
        &module_interfaces(
            r#"
module m_private_ops
  implicit none
  type :: pt
    integer :: x
  end type pt
  private :: operator(+), assignment(=)
  interface operator(+)
    module procedure add_pt
  end interface
  interface assignment(=)
    module procedure set_pt
  end interface
contains
  type(pt) function add_pt(a, b)
    type(pt), intent(in) :: a, b
    add_pt%x = a%x + b%x
  end function add_pt
  subroutine set_pt(a, n)
    type(pt), intent(out) :: a
    integer, intent(in) :: n
    a%x = n
  end subroutine set_pt
end module m_private_ops
"#,
        )[0],
    );
    assert!(!text.contains("\nOP + "), "{text}");
    assert!(!text.contains("\nASSIGN = "), "{text}");
}

#[test]
fn nan_default_initializer_of_renamed_type_round_trips() {
    let mods = module_interfaces(
        r#"
module m_nan
  implicit none
  type :: t
    real :: x = 0.0 / 0.0
  end type
end module
module m_nan_alias
  use m_nan, only: t, t2 => t
end module
"#,
    );
    let alias = mods
        .iter()
        .find(|m| m.name == "m_nan_alias")
        .expect("m_nan_alias");
    assert!(deserialize_mod(&serialize_mod(alias)).is_some());
}

/// A BIND(C) NAME= is trimmed; an empty one gives the default binding label.
#[test]
fn bind_c_names_and_interface_body_types_round_trip() {
    let mods = module_interfaces(
        r#"
module m_bind_names
  use iso_c_binding
  implicit none
  type :: t
    integer :: a
  end type t
  integer(c_int), bind(c, name="  c_var  ") :: v
  integer(c_int), bind(c, name="") :: v2
  interface
    subroutine ext_local_t(x)
      type :: t
        sequence
        real :: b
      end type t
      type(t) :: x
    end subroutine ext_local_t
  end interface
contains
  integer(c_int) function f() bind(c, name="  c_fn  ")
    f = 1
  end function f
end module m_bind_names
"#,
    );
    let m = &mods[0];
    assert_eq!(m.vars["v"].link_name, "c_var");
    assert_eq!(m.vars["v2"].link_name, "__m_bind_names_MOD_v2");
    assert_eq!(m.procs["f"].link_name, "c_fn");
    let decoded = deserialize_mod(&serialize_mod(m)).expect("round trip");
    assert_eq!(decoded.vars["v"].link_name, "c_var");
    assert_eq!(decoded.vars["v2"].link_name, "__m_bind_names_MOD_v2");
    assert_eq!(decoded.procs["f"].link_name, "c_fn");
    // The type t local to the interface body does not conflict with the module's t.
    analyze_with_modules(
        r#"
program use_bind_names
  use m_bind_names
  implicit none
  type(t) :: x
  x%a = f()
end program use_bind_names
"#,
        alloc::vec![decoded],
    )
    .expect("USE of the deserialized module");
}

#[test]
fn crafted_module_types_refused() {
    for (label, text) in [
        (
            "type_containing_itself",
            "!BADC_F90_MOD v1\nMODULE m_self_cycle\nTYPE 0 a 0 0 m_self_cycle a\nFIELD self_f 0 0 T0\nENDTYPE\n",
        ),
        (
            "types_containing_each_other",
            "!BADC_F90_MOD v1\nMODULE m_mutual_cycle\nTYPE 0 a 0 0 m_mutual_cycle a\nFIELD fb 0 0 T1\nENDTYPE\nTYPE 1 b 0 0 m_mutual_cycle b\nFIELD fa 0 0 T0\nENDTYPE\n",
        ),
        (
            "type_id_defined_twice",
            "!BADC_F90_MOD v1\nMODULE m_dup_id\nTYPE 0 a 0 0 m_dup_id a\nFIELD x 0 0 T0\nENDTYPE\nTYPE 0 b 0 0 m_dup_id b\nFIELD y 0 0 I4\nENDTYPE\n",
        ),
        (
            "component_of_void_type",
            "!BADC_F90_MOD v1\nMODULE bm1\nTYPE 0 t 0 0 bm1 t\nFIELD f 0 0 V\nENDTYPE\n",
        ),
        (
            "nonpointer_procedure_component",
            "!BADC_F90_MOD v1\nMODULE bm2\nTYPE 0 t 0 0 bm2 t\nFIELD f 0 0 P\nENDTYPE\n",
        ),
        (
            "nonallocatable_deferred_length_component",
            "!BADC_F90_MOD v1\nMODULE bm3\nTYPE 0 t 0 0 bm3 t\nFIELD f 0 0 S:\nENDTYPE\n",
        ),
        (
            "assumed_shape_component",
            "!BADC_F90_MOD v1\nMODULE bm4\nTYPE 0 t 0 0 bm4 t\nFIELD f 0 0 I4@A:\nENDTYPE\n",
        ),
        (
            "component_default_rank_differs",
            "!BADC_F90_MOD v1\nMODULE m_baddef\nTYPE 0 t 0 0 m_baddef t\nFIELD a 0 0 I4@E1:2,1:2 | A I4 1:4 4 I 4 1 I 4 2 I 4 3 I 4 4\nENDTYPE\n",
        ),
        (
            "unknown_record_in_type",
            "!BADC_F90_MOD v1\nMODULE bm1\nTYPE 0 t 0 0 bm1 t\nBOGUS 1 2 3\nENDTYPE\n",
        ),
        (
            "type_record_repeated",
            "!BADC_F90_MOD v1\nMODULE bm3\nTYPE 0 t 0 0 bm3 t\nFIELD a 0 0 I4\nENDTYPE\nTYPE 0 t 0 0 bm3 t\nFIELD b 0 0 I4\nENDTYPE\n",
        ),
        (
            "component_record_repeated",
            "!BADC_F90_MOD v1\nMODULE bm7\nTYPE 0 t 0 0 bm7 t\nFIELD a 0 0 I4\nFIELD a 0 0 I4\nENDTYPE\n",
        ),
        (
            "allocatable_pointer_component",
            "!BADC_F90_MOD v1\nMODULE bm8\nTYPE 0 t 0 0 bm8 t\nFIELD a 1 1 I4\nENDTYPE\n",
        ),
        (
            "procedure_pointer_component_array",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nTYPE 0 t 0 0 m t\nFIELD fp 0 1 P@D:?\nENDTYPE\n",
        ),
        (
            "component_default_of_other_type",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nTYPE 0 a 0 0 m a\nFIELD x 0 0 I4\nENDTYPE\nTYPE 1 b 0 0 m b\nFIELD y 0 0 I8\nENDTYPE\nTYPE 2 c 0 0 m c\nFIELD f 0 0 T0 | U 1 1 I 8 0\nENDTYPE\n",
        ),
        (
            "component_default_of_bind_c_type_with_other_name",
            "\
!BADC_F90_MOD v1
MODULE bad_bind_mod
IMPLICIT NONE
TYPE 0 a 0 1 m a
FIELD x 0 0 I4
ENDTYPE
TYPE 1 b 0 1 m b
FIELD x 0 0 I4
ENDTYPE
TYPE 2 c 0 0 m c
FIELD f 0 0 T0 | U 1 1 I 4 0
ENDTYPE
",
        ),
        (
            "component_default_of_sequence_type_with_other_component_names",
            "\
!BADC_F90_MOD v1
MODULE bad_field_mod
IMPLICIT NONE
TYPE 0 a 1 0 m a
FIELD x 0 0 I4
ENDTYPE
TYPE 1 __dep_1 1 0 m2 a
FIELD y 0 0 I4
ENDTYPE
TYPE 2 c 0 0 m c
FIELD f 0 0 T0 | U 1 1 I 4 0
ENDTYPE
",
        ),
    ] {
        assert!(deserialize_mod(text).is_none(), "{label}:\n{text}");
    }
}

#[test]
fn crafted_module_constants_variables_and_implicit_rules_refused() {
    for (label, text) in [
        (
            "constant_array_of_dynamic_length_character",
            "!BADC_F90_MOD v1\nMODULE m_bad_ca\nCONST bad A SD 1:1 1 S 61\n",
        ),
        (
            "constant_array_character_length_exceeds_limit",
            "!BADC_F90_MOD v1\nMODULE m\nCONST bad A S2000000 1:0 0\n",
        ),
        (
            "constant_array_of_void",
            "!BADC_F90_MOD v1\nMODULE m\nCONST bad A V 1:0 0\n",
        ),
        (
            "constant_array_of_procedures",
            "!BADC_F90_MOD v1\nMODULE m\nCONST bad A P 1:0 0\n",
        ),
        (
            "constant_array_nested_in_array",
            "!BADC_F90_MOD v1\nMODULE bm5\nCONST a A I4 1:1 1 A I4 1:2 2 I 4 1 I 4 2\n",
        ),
        (
            "constant_array_with_malformed_complex_element",
            "!BADC_F90_MOD v1\nMODULE bm6\nCONST a A I4 1:1 1 C 2 hi\n",
        ),
        (
            "variable_of_void_type",
            "!BADC_F90_MOD v1\nMODULE bm4\nVAR v v 0 0 V\n",
        ),
        (
            "nonpointer_procedure_variable",
            "!BADC_F90_MOD v1\nMODULE bm5\nVAR v v 0 0 P\n",
        ),
        (
            "assumed_length_variable",
            "!BADC_F90_MOD v1\nMODULE bm6\nVAR v v 0 0 S*\n",
        ),
        (
            "implicit_rule_of_void_type",
            "!BADC_F90_MOD v1\nMODULE bm11\nIMPLICIT a:V\n",
        ),
        (
            "constant_array_element_kind_differs",
            "!BADC_F90_MOD v1\nMODULE bm12\nCONST a A I4 1:1 1 I 8 1\n",
        ),
        (
            "structure_constant_missing_components",
            "!BADC_F90_MOD v1\nMODULE bm13\nTYPE 0 t 0 0 bm13 t\nFIELD a 0 0 I4\nENDTYPE\nCONST s U 0 0\n",
        ),
        (
            "structure_constant_with_malformed_complex_component",
            "!BADC_F90_MOD v1\nMODULE bm14\nTYPE 0 t 0 0 bm14 t\nFIELD a 0 0 I4\nENDTYPE\nCONST s U 0 1 C 2 hi\n",
        ),
        (
            "constant_array_element_of_complex_type",
            "!BADC_F90_MOD v1\nMODULE m\nCONST a A I4 1:1 1 C 4 0 0\n",
        ),
        (
            "constant_array_element_of_character_type",
            "!BADC_F90_MOD v1\nMODULE m\nCONST a A I4 1:1 1 S 6869\n",
        ),
        (
            "structure_constant_component_of_character_type",
            "!BADC_F90_MOD v1\nMODULE m\nTYPE 0 t 0 0 m t\nFIELD a 0 0 I4\nENDTYPE\nCONST s U 0 1 S 6869\n",
        ),
        (
            "nonallocatable_deferred_shape_variable",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nVAR a a_ 0 0 I4@D1:10\n",
        ),
        (
            "explicit_shape_variable_without_bounds",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nVAR a a_ 0 0 I4@E:?\n",
        ),
        (
            "implicit_rule_of_deferred_length",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT i:S:\n",
        ),
        (
            "pointer_variable_in_common",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nVAR p p_ 0 1 I4 COMMON=blk:0\n",
        ),
    ] {
        assert!(deserialize_mod(text).is_none(), "{label}:\n{text}");
    }
}

#[test]
fn crafted_module_procedures_refused() {
    for (label, text) in [
        (
            "procedure_header_missing_fields_before_unknown_record",
            "!BADC_F90_MOD v1\nMODULE bm2\nPROC f f F I4 0 0 0 1 0\nBOGUS 1\nENDPROC\n",
        ),
        (
            "subroutine_header_missing_fields",
            "!BADC_F90_MOD v1\nMODULE bm9\nPROC s s S I4 0 0 0 1 0\nENDPROC\n",
        ),
        (
            "function_header_missing_fields",
            "!BADC_F90_MOD v1\nMODULE bm10\nPROC f f F V 0 0 0 1 0\nENDPROC\n",
        ),
        (
            "unknown_record_in_procedure",
            "!BADC_F90_MOD v1\nMODULE m\nPROC f f f_ F 0 0 1 0 0 - I4\nBOGUS 1\nENDPROC\n",
        ),
        (
            "subroutine_with_result_type",
            "!BADC_F90_MOD v1\nMODULE m\nPROC s s s_ S 0 0 1 0 0 - I4\nENDPROC\n",
        ),
        (
            "function_returning_void",
            "!BADC_F90_MOD v1\nMODULE m\nPROC f f f_ F 0 0 1 0 0 - V\nENDPROC\n",
        ),
        (
            "alternate_return_dummy_of_undefined_type",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nPROC s s s_ S 0 0 1 0 0 - V\nPARAM * 0 0 0 0 1 - T99999\nENDPROC\n",
        ),
        (
            "alternate_return_dummy_on_function",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nPROC f f f_ F 0 0 1 0 0 - I4\nPARAM * 0 0 0 0 1 - I4\nENDPROC\n",
        ),
        (
            "function_result_nonpointer_procedure",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nPROC f f f_ F 0 0 1 0 0 - P\nENDPROC\n",
        ),
        (
            "function_result_nonallocatable_deferred_length",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nPROC f f f_ F 0 0 1 0 0 - S:\nENDPROC\n",
        ),
        (
            "allocatable_function_result_of_assumed_length",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nPROC f f f_ F 0 0 1 0 1 - S*\nENDPROC\n",
        ),
        (
            "value_procedure_dummy",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nPROC s s s_ S 0 0 1 0 0 - V\nPARAM p 0 1 0 0 0 - P\nENDPROC\n",
        ),
        (
            "dummy_bounds_rank_differs_from_type",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nPROC s s s_ S 0 0 1 0 0 - V\nPARAM a 0 0 0 0 0 - I4@E1:4\nPDIM a 1:2,1:2\nENDPROC\n",
        ),
        (
            "operator_from_subroutine",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nOP + s s_ S 0 0 1 0 0 - V\nENDPROC\n",
        ),
        (
            "assignment_from_function",
            "!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nASSIGN = f f_ F 0 0 1 0 0 - I4\nPARAM a 0 0 0 0 0 - I4\nPARAM b 0 0 0 0 0 - I4\nENDPROC\n",
        ),
        (
            "procedure_with_empty_link_name",
            "\
!BADC_F90_MOD v1
MODULE bad_lnk
IMPLICIT NONE
PROC f f  F 0 1 1 0 0 - I4
ENDPROC
",
        ),
        (
            "value_dummy_with_intent_out",
            "\
!BADC_F90_MOD v1
MODULE bad_vo
IMPLICIT NONE
PROC s s __bad_vo_MOD_s S 0 0 1 0 0 - V
PARAM x 0 1 0 0 0 O I4
ENDPROC
",
        ),
    ] {
        assert!(deserialize_mod(text).is_none(), "{label}:\n{text}");
    }
}

#[test]
fn crafted_module_files_accepted() {
    // A chain of 5000 types, each containing the next.
    let mut chain = String::from("!BADC_F90_MOD v1\nMODULE m_chain\n");
    let chain_n = 5_000usize;
    for i in 0..chain_n {
        use core::fmt::Write;
        let _ = writeln!(chain, "TYPE {i} t{i} 0 0 m_chain t{i}");
        if i + 1 < chain_n {
            let _ = writeln!(chain, "FIELD f 0 0 T{}", i + 1);
        } else {
            let _ = writeln!(chain, "FIELD f 0 0 I4");
        }
        chain.push_str("ENDTYPE\n");
    }
    let iface = deserialize_mod(&chain).expect("chain of 5000 types");
    analyze_with_modules(
        "program p\n  use m_chain\n  type(t0) :: x\n  print *, storage_size(x)\nend program\n",
        alloc::vec![iface],
    )
    .expect("USE of the chain of 5000 types");

    assert!(deserialize_mod("!BADC_F90_MOD v1\nMODULE m\nIMPLICIT NONE\nTYPE 0 t 0 0 m t\nFIELD x 0 0 I4\nENDTYPE\nPROC s s s_ S 0 0 1 0 0 - V\nPARAM a 0 0 0 0 0 - I4@E1:4\nPDIM a 1:4\nENDPROC\n").is_some());
    // The well-formed counterparts of the refused procedure and constant records.
    for text in [
        "!BADC_F90_MOD v1\nMODULE m\nPROC f f f_ F 0 0 1 0 0 - I4\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE m\nCONST a A I4 1:1 1 I 4 7\n",
        "!BADC_F90_MOD v1\nMODULE m\nTYPE 0 t 0 0 m t\nFIELD a 0 0 I4\nENDTYPE\nCONST s U 0 1 I 4 7\n",
    ] {
        assert!(deserialize_mod(text).is_some(), "{text}");
    }

    // BIND(C) types t0..t31 of module m, each with four components of the
    // next type, and the same graph again from module m2.
    let mut dag = String::from("!BADC_F90_MOD v1\nMODULE m_dag\nIMPLICIT NONE\n");
    for i in 0..31 {
        dag.push_str(&format!("TYPE {i} t{i} 0 1 m t{i}\n"));
        for k in 0..4 {
            dag.push_str(&format!("FIELD f{k} 0 1 T{}\n", i + 1));
        }
        dag.push_str("ENDTYPE\n");
    }
    dag.push_str("TYPE 31 t31 0 1 m t31\nFIELD x 0 0 I4\nENDTYPE\n");
    for i in 0..31 {
        let id = 32 + i;
        dag.push_str(&format!("TYPE {id} __dep_{id} 0 1 m2 t{i}\n"));
        for k in 0..4 {
            dag.push_str(&format!("FIELD f{k} 0 1 T{}\n", id + 1));
        }
        dag.push_str("ENDTYPE\n");
    }
    dag.push_str("TYPE 63 __dep_63 0 1 m2 t31\nFIELD x 0 0 I4\nENDTYPE\n");
    dag.push_str("TYPE 64 wrap 0 0 m wrap\nFIELD f 0 0 T0 | U 32 4 N N N N\nENDTYPE\n");
    assert!(
        deserialize_mod(&dag).is_some(),
        "BIND(C) type graph 32 levels deep"
    );

    assert!(
        deserialize_mod(
            "\
!BADC_F90_MOD v1
MODULE cyc_mod
IMPLICIT NONE
TYPE 0 node 0 1 m1 node
FIELD v 0 0 I4
FIELD next 0 1 T0
ENDTYPE
TYPE 1 __dep_1 0 1 m2 node
FIELD v 0 0 I4
FIELD next 0 1 T1
ENDTYPE
TYPE 2 holder 0 0 m1 holder
FIELD h 0 0 T0 | U 1 2 I 4 7 N
ENDTYPE
"
        )
        .is_some(),
        "BIND(C) types linked by pointer components in a cycle"
    );
}

#[test]
fn imported_module_interfaces_with_invalid_types_refused() {
    use crate::fortran::types::{BaseType, DerivedField, DerivedId, DerivedType, FType};

    // A type containing itself, built in memory.
    let mut cyclic = ModuleInterface {
        name: String::from("m_cyclic"),
        ..Default::default()
    };
    cyclic.derived_types.insert(
        String::from("cyc"),
        DerivedType {
            id: DerivedId(0),
            name: String::from("cyc"),
            module: Some(String::from("m_cyclic")),
            fields: alloc::vec![DerivedField {
                name: String::from("me"),
                ty: FType::scalar(BaseType::Derived(DerivedId(0))),
                is_allocatable: false,
                is_pointer: false,
                offset: 0,
                size: 0,
                default_init: None,
            }],
            size: 0,
            align: 1,
            is_sequence: false,
            bind_c: false,
        },
    );
    let errs = analyze_with_modules(
        "program p\n  use m_cyclic\nend program p\n",
        alloc::vec![cyclic],
    )
    .expect_err("type containing itself");
    assert!(errs.iter().any(|e| e.phase == Phase::Sema), "{errs:?}");

    // Two types with one origin module and name.
    let dup = deserialize_mod("!BADC_F90_MOD v1\nMODULE m_dup_origin\nTYPE 0 k1 0 0 m_dup_origin a\nFIELD x 0 0 I4\nENDTYPE\nTYPE 1 k2 0 0 m_dup_origin a\nFIELD y 0 0 R8\nENDTYPE\n").expect("two types of one origin");
    assert!(
        analyze_with_modules(
            "program p\n  use m_dup_origin\nend program p\n",
            alloc::vec![dup]
        )
        .is_err(),
        "two types of one origin"
    );

    // A component default of 1000 elements of a type of 60000000 elements.
    let mut big_default = String::from(
        "!BADC_F90_MOD v1\nMODULE m_big_default\nTYPE 0 big 0 0 m_big_default big\nFIELD x 0 0 I4@E1:60000000\nENDTYPE\nTYPE 1 outer 0 0 m_big_default outer\nFIELD y 0 0 T0@E1:1000 | A T0 1:1000 1000",
    );
    for _ in 0..1000 {
        big_default.push_str(" U 0 1 I 4 0");
    }
    big_default.push_str("\nENDTYPE\n");
    let big = deserialize_mod(&big_default).expect("oversized component default");
    assert!(
        analyze_with_modules(
            "program p\n  use m_big_default\n  type(outer) :: o\n  o = outer()\nend program\n",
            alloc::vec![big],
        )
        .is_err(),
        "oversized component default"
    );

    let big_var = deserialize_mod(
        "!BADC_F90_MOD v1\nMODULE m_bigvar\nVAR big __m_bigvar_big 0 0 R8@E1:200000000\n",
    )
    .expect("oversized variable");
    assert!(
        analyze_with_modules(
            "program p\n  use m_bigvar\n  print *, size(big)\nend program\n",
            alloc::vec![big_var],
        )
        .is_err(),
        "oversized variable"
    );

    // Modules m_a and m_b both export type shared of module m_orig, with different components.
    let shared_a = deserialize_mod("!BADC_F90_MOD v1\nMODULE m_a\nIMPLICIT NONE\nTYPE 0 shared 0 0 m_orig shared\nFIELD x 0 0 I4\nENDTYPE\n").expect("m_a");
    let shared_b = deserialize_mod("!BADC_F90_MOD v1\nMODULE m_b\nIMPLICIT NONE\nTYPE 0 shared 0 0 m_orig shared\nFIELD x 0 0 I8\nENDTYPE\n").expect("m_b");
    let errs = analyze_with_modules(
        "program p\n  use m_a\n  use m_b\nend program\n",
        alloc::vec![shared_a, shared_b],
    )
    .expect_err("one type of one origin with two definitions");
    assert!(errs.iter().any(|e| e.phase == Phase::Sema), "{errs:?}");
}
