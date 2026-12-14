(module
  (type (;0;) (func (result i32)))
  (memory (;0;) 17)
  (global $__stack_pointer (;0;) (mut i32) (i32.const 1048576))
  (global $__data_end (;1;) i32 (i32.const 1048592))
  (global $__heap_base (;2;) i32 (i32.const 1048592))
  (export "memory" (memory 0))
  (export "__data_end" (global 1))
  (export "__heap_base" (global 2))
  (export "main" (func 0))
  (func $main (;0;) (type 0) (result i32)
    (local i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    i32.const 0
    return
    unreachable
  )
  (data (;0;) (i32.const 1048576) "\00") ;; 1 bytes
)
