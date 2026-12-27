//! Splatting compile-time slices.

use super::{analyze, run_all};

#[test]
fn splat_const_slice_and_suffix_in_initializers_and_function_calls() {
    let src = r#"
        const char[] DATA = x"01020304";
        fn int pair(char a, char b) => a + b;
        fn int main() {
            char[] copy = { ...DATA };
            char[] tail = { 0, ...DATA[1..] };
            copy[1] = 12;
            return copy[1] + tail[1] + tail[2] + DATA[1] + pair(...DATA[2..]);
        }
    "#;
    assert_eq!(run_all(src), 26);
}

#[test]
fn a_slice_splat_with_a_constant_length_evaluates_its_base_once() {
    let src = r#"
        int calls;
        char[] data = x"010203";
        fn char* once() { calls++; return data.ptr; }
        fn int pair(char a, char b) => a + b;
        fn int main() {
            char[] copy = { ...once()[:2] };
            int value = pair(...once()[:2]);
            return calls * 10 + value + copy[1];
        }
    "#;
    assert_eq!(run_all(src), 25);
}

#[test]
fn splats_cannot_infer_length_from_a_mutable_slice_initializer() {
    for statement in ["char[] copy = { ...data };", "pair(...data);"] {
        let src = format!(
            r#"char[] data = x"0102";
               fn int pair(char a, char b) => a + b;
               fn void test() {{ {statement} }}"#
        );
        let errors = analyze(&src).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("length known at compile time")),
            "{errors:?}"
        );
    }
}
