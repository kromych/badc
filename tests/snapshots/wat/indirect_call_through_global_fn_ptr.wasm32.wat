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
    local.get 0
    local.get 1
    local.get 2
    i32.add
    i32.store align=4
    i32.const 0
    return
    unreachable
  )
  (func $driver (;1;) (type 1) (result i32)
    (local i32 i32)
    i32.const 1048588
    local.tee 0
    i32.const 7
    i32.store align=4
    i32.const 1048592
    i32.const 35
    i32.store align=4
    i32.const 1048580
    i32.load align=4
    local.set 1
    i32.const 1048584
    local.get 0
    i32.load align=4
    i32.const 35
    local.get 1
    call_indirect (type 0) ;; table 0
    drop
    i32.const 1048584
    i32.load align=4
    return
    unreachable
  )
  (func $main (;2;) (type 1) (result i32)
    (local i32 i32)
    i32.const 1048588
    local.tee 0
    i32.const 7
    i32.store align=4
    i32.const 1048592
    i32.const 35
    i32.store align=4
    i32.const 1048580
    i32.load align=4
    local.set 1
    i32.const 1048584
    local.get 0
    i32.load align=4
    i32.const 35
    local.get 1
    call_indirect (type 0) ;; table 0
    drop
    i32.const 1048584
    i32.load align=4
    return
    unreachable
  )
  (data (;0;) (i32.const 1048576) "\00\00\00\00\01\00\00\00") ;; 8 bytes
)
