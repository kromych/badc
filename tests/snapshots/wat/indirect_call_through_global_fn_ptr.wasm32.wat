(module
  (type (;0;) (func (param i32 i32 i32) (result i32)))
  (type (;1;) (func (result i32)))
  (table (;0;) 2 funcref)
  (memory (;0;) 17)
  (global $__stack_pointer (;0;) (mut i32) (i32.const 1048576))
  (global $__data_end (;1;) i32 (i32.const 1048608))
  (global $__heap_base (;2;) i32 (i32.const 1048608))
  (export "memory" (memory 0))
  (export "__data_end" (global 1))
  (export "__heap_base" (global 2))
  (export "main" (func 2))
  (elem (;0;) (i32.const 1) func $do_add)
  (func $do_add (;0;) (type 0) (param i32 i32 i32) (result i32)
    (local i64 i64 i64)
    (local i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64)
    local.get 0
    i64.extend_i32_u
    local.set 3
    local.get 1
    i64.extend_i32_u
    local.set 4
    local.get 2
    i64.extend_i32_u
    local.set 5
    local.get 3
    i64.const 4294967295
    i64.and
    local.set 14
    local.get 4
    i64.extend32_s
    local.set 15
    local.get 5
    i64.extend32_s
    local.set 16
    local.get 15
    local.get 16
    i64.add
    local.set 17
    local.get 14
    i32.wrap_i64
    local.get 17
    i64.store32 align=4
    i32.const 0
    return
    unreachable
  )
  (func $driver (;1;) (type 1) (result i32)
    (local i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64 i64 i64 i64 i64)
    i64.const 1048588
    local.set 8
    local.get 8
    i32.wrap_i64
    i64.const 7
    i64.store32 align=4
    i64.const 1048592
    local.set 9
    local.get 9
    i32.wrap_i64
    i64.const 35
    i64.store32 align=4
    i64.const 1048584
    local.set 10
    local.get 8
    i32.wrap_i64
    i64.load32_s align=4
    local.set 11
    i64.const 1048580
    local.set 12
    local.get 12
    i32.wrap_i64
    i64.load32_u align=4
    local.set 13
    local.get 10
    i32.wrap_i64
    local.get 11
    i32.wrap_i64
    i32.const 35
    local.get 13
    i32.wrap_i64
    call_indirect (type 0) ;; table 0
    i64.extend_i32_u
    drop
    i64.const 1048584
    local.set 14
    local.get 14
    i32.wrap_i64
    i64.load32_s align=4
    local.set 15
    local.get 15
    i32.wrap_i64
    return
    unreachable
  )
  (func $main (;2;) (type 1) (result i32)
    (local i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64 i64 i64 i64 i64)
    i64.const 1048588
    local.set 8
    local.get 8
    i32.wrap_i64
    i64.const 7
    i64.store32 align=4
    i64.const 1048592
    local.set 9
    local.get 9
    i32.wrap_i64
    i64.const 35
    i64.store32 align=4
    i64.const 1048584
    local.set 10
    local.get 8
    i32.wrap_i64
    i64.load32_s align=4
    local.set 11
    i64.const 1048580
    local.set 12
    local.get 12
    i32.wrap_i64
    i64.load32_u align=4
    local.set 13
    local.get 10
    i32.wrap_i64
    local.get 11
    i32.wrap_i64
    i32.const 35
    local.get 13
    i32.wrap_i64
    call_indirect (type 0) ;; table 0
    i64.extend_i32_u
    drop
    i64.const 1048584
    local.set 14
    local.get 14
    i32.wrap_i64
    i64.load32_s align=4
    local.set 15
    local.get 15
    i32.wrap_i64
    return
    unreachable
  )
  (data (;0;) (i32.const 1048576) "\00\00\00\00\01\00\00\00") ;; 8 bytes
)
