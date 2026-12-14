(module
  (type (;0;) (func (param i32) (result i32)))
  (type (;1;) (func (param i32 i32 i32)))
  (type (;2;) (func (result i32)))
  (memory (;0;) 17)
  (global $__stack_pointer (;0;) (mut i32) (i32.const 1048576))
  (global $__data_end (;1;) i32 (i32.const 1048592))
  (global $__heap_base (;2;) i32 (i32.const 1048592))
  (export "memory" (memory 0))
  (export "__data_end" (global 1))
  (export "__heap_base" (global 2))
  (export "main" (func 4))
  (func $rt (;0;) (type 0) (param i32) (result i32)
    (local i64)
    (local i32 i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64)
    global.get $__stack_pointer
    i32.const 16
    i32.sub
    local.tee 2
    global.set $__stack_pointer
    local.get 0
    i64.extend_i32_u
    local.set 1
    local.get 1
    i64.extend32_s
    local.set 11
    local.get 2
    local.get 11
    i64.store32 align=4
    local.get 2
    i64.load32_s align=4
    local.set 12
    local.get 12
    i32.wrap_i64
    local.get 2
    i32.const 16
    i32.add
    global.set $__stack_pointer
    return
    unreachable
  )
  (func $make_pair (;1;) (type 1) (param i32 i32 i32)
    (local i64 i64 i64)
    (local i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64)
    local.get 0
    i64.extend_i32_u
    local.set 3
    local.get 1
    i64.extend_i32_u
    local.set 4
    local.get 2
    i64.extend_i32_u
    local.set 5
    local.get 4
    i64.extend32_s
    local.set 14
    local.get 5
    i64.extend32_s
    local.set 15
    local.get 3
    i64.const 4294967295
    i64.and
    local.set 16
    local.get 16
    i32.wrap_i64
    local.get 14
    i64.store32 align=4
    local.get 16
    i32.wrap_i64
    local.get 15
    i64.store32 offset=4 align=4
    return
  )
  (func $clobber (;2;) (type 0) (param i32) (result i32)
    (local i64)
    (local i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64)
    local.get 0
    i64.extend_i32_u
    local.set 1
    local.get 1
    i64.extend32_s
    local.set 10
    local.get 10
    i64.const 1185161
    i64.add
    local.set 11
    local.get 11
    i32.wrap_i64
    return
    unreachable
  )
  (func $sum_pair_pair (;3;) (type 1) (param i32 i32 i32)
    (local i64 i64 i64)
    (local i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64 i64 i64 i64 i64 i64)
    local.get 0
    i64.extend_i32_u
    local.set 3
    local.get 1
    i64.extend_i32_u
    local.set 4
    local.get 2
    i64.extend_i32_u
    local.set 5
    local.get 4
    i64.const 4294967295
    i64.and
    local.set 14
    local.get 14
    i32.wrap_i64
    i64.load32_u align=4
    local.set 15
    local.get 14
    i32.wrap_i64
    i64.load32_u offset=4 align=4
    local.set 16
    local.get 5
    i64.const 4294967295
    i64.and
    local.set 17
    local.get 17
    i32.wrap_i64
    i64.load32_u align=4
    local.set 18
    local.get 17
    i32.wrap_i64
    i64.load32_u offset=4 align=4
    local.set 19
    local.get 15
    local.get 18
    i64.add
    local.set 20
    local.get 16
    local.get 19
    i64.add
    local.set 21
    local.get 3
    i64.const 4294967295
    i64.and
    local.set 22
    local.get 22
    i32.wrap_i64
    local.get 20
    i64.store32 align=4
    local.get 22
    i32.wrap_i64
    local.get 21
    i64.store32 offset=4 align=4
    return
  )
  (func $main (;4;) (type 2) (result i32)
    (local i32 i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64)
    global.get $__stack_pointer
    i32.const 48
    i32.sub
    local.tee 0
    global.set $__stack_pointer
    local.get 0
    i32.const 16
    i32.add
    i64.extend_i32_u
    local.set 9
    i32.const 11
    call $rt
    i64.extend_i32_u
    local.set 10
    i32.const 22
    call $rt
    i64.extend_i32_u
    local.set 11
    local.get 9
    i64.const 4294967295
    i64.and
    local.set 12
    local.get 12
    i32.wrap_i64
    local.get 10
    i64.store32 align=4
    local.get 12
    i32.wrap_i64
    local.get 11
    i64.store32 offset=4 align=4
    local.get 0
    i64.load32_u offset=16 align=4
    local.set 13
    local.get 0
    i64.load32_u offset=20 align=4
    local.set 14
    i32.const 7
    call $rt
    i64.extend_i32_u
    local.set 15
    local.get 15
    i64.const 1185161
    i64.add
    local.set 16
    local.get 16
    i32.wrap_i64
    i32.const 0
    i32.eq
    i64.extend_i32_u
    local.set 17
    local.get 17
    i64.eqz
    if
      local.get 13
      i32.wrap_i64
      i32.const 11
      i32.ne
      i64.extend_i32_u
      local.set 18
      local.get 18
      i64.eqz
      if
        local.get 14
        i32.wrap_i64
        i32.const 22
        i32.ne
        i64.extend_i32_u
        local.set 19
        local.get 19
        i64.eqz
        if
          local.get 0
          i32.const 16
          i32.add
          i64.extend_i32_u
          local.set 20
          i32.const 3
          call $rt
          i64.extend_i32_u
          local.set 21
          i32.const 4
          call $rt
          i64.extend_i32_u
          local.set 22
          local.get 20
          i64.const 4294967295
          i64.and
          local.set 23
          local.get 23
          i32.wrap_i64
          local.get 21
          i64.store32 align=4
          local.get 23
          i32.wrap_i64
          local.get 22
          i64.store32 offset=4 align=4
          local.get 0
          i32.const 16
          i32.add
          i64.extend_i32_u
          local.set 24
          local.get 0
          i64.load32_u offset=16 align=4
          local.set 25
          local.get 0
          i64.load32_u offset=20 align=4
          local.set 26
          local.get 25
          i32.wrap_i64
          i32.const 3
          i32.ne
          i64.extend_i32_u
          local.set 27
          local.get 27
          i64.eqz
          if
            local.get 26
            i32.wrap_i64
            i32.const 4
            i32.ne
            i64.extend_i32_u
            local.set 28
            local.get 28
            i64.eqz
            if
              i32.const 100
              call $rt
              i64.extend_i32_u
              local.set 29
              i32.const 200
              call $rt
              i64.extend_i32_u
              local.set 30
              local.get 24
              i64.const 4294967295
              i64.and
              local.set 31
              local.get 31
              i32.wrap_i64
              local.get 29
              i64.store32 align=4
              local.get 31
              i32.wrap_i64
              local.get 30
              i64.store32 offset=4 align=4
              local.get 0
              i32.const 16
              i32.add
              i64.extend_i32_u
              local.set 32
              local.get 0
              i64.load32_u offset=16 align=4
              local.set 33
              local.get 0
              i64.load32_u offset=20 align=4
              local.set 34
              i32.const 300
              call $rt
              i64.extend_i32_u
              local.set 35
              i32.const 400
              call $rt
              i64.extend_i32_u
              local.set 36
              local.get 32
              i64.const 4294967295
              i64.and
              local.set 37
              local.get 37
              i32.wrap_i64
              local.get 35
              i64.store32 align=4
              local.get 37
              i32.wrap_i64
              local.get 36
              i64.store32 offset=4 align=4
              local.get 0
              i64.load32_u offset=16 align=4
              local.set 38
              local.get 0
              i64.load32_u offset=20 align=4
              local.set 39
              local.get 33
              i32.wrap_i64
              i32.const 100
              i32.ne
              i64.extend_i32_u
              local.set 40
              local.get 40
              i64.eqz
              if
                local.get 34
                i32.wrap_i64
                i32.const 200
                i32.ne
                i64.extend_i32_u
                local.set 41
                local.get 41
                i64.eqz
                if
                  local.get 38
                  i32.wrap_i64
                  i32.const 300
                  i32.ne
                  i64.extend_i32_u
                  local.set 42
                  local.get 42
                  i64.eqz
                  if
                    local.get 39
                    i32.wrap_i64
                    i32.const 400
                    i32.ne
                    i64.extend_i32_u
                    local.set 43
                    local.get 43
                    i64.eqz
                    if
                      local.get 0
                      i64.extend_i32_u
                      local.set 44
                      local.get 0
                      i32.const 8
                      i32.add
                      i64.extend_i32_u
                      local.set 45
                      i32.const 1
                      call $rt
                      i64.extend_i32_u
                      local.set 46
                      i32.const 2
                      call $rt
                      i64.extend_i32_u
                      local.set 47
                      local.get 45
                      i64.const 4294967295
                      i64.and
                      local.set 48
                      local.get 48
                      i32.wrap_i64
                      local.get 46
                      i64.store32 align=4
                      local.get 48
                      i32.wrap_i64
                      local.get 47
                      i64.store32 offset=4 align=4
                      local.get 0
                      i32.const 8
                      i32.add
                      i64.extend_i32_u
                      local.set 49
                      local.get 0
                      i32.const 16
                      i32.add
                      i64.extend_i32_u
                      local.set 50
                      i32.const 3
                      call $rt
                      i64.extend_i32_u
                      local.set 51
                      i32.const 4
                      call $rt
                      i64.extend_i32_u
                      local.set 52
                      local.get 50
                      i64.const 4294967295
                      i64.and
                      local.set 53
                      local.get 53
                      i32.wrap_i64
                      local.get 51
                      i64.store32 align=4
                      local.get 53
                      i32.wrap_i64
                      local.get 52
                      i64.store32 offset=4 align=4
                      local.get 0
                      i32.const 16
                      i32.add
                      i64.extend_i32_u
                      local.set 54
                      local.get 0
                      i32.const 24
                      i32.add
                      i64.extend_i32_u
                      local.set 55
                      local.get 55
                      i32.wrap_i64
                      local.get 49
                      i32.wrap_i64
                      i32.const 8
                      memory.copy
                      local.get 0
                      i32.const 32
                      i32.add
                      i64.extend_i32_u
                      local.set 56
                      local.get 56
                      i32.wrap_i64
                      local.get 54
                      i32.wrap_i64
                      i32.const 8
                      memory.copy
                      local.get 55
                      i64.const 4294967295
                      i64.and
                      local.set 57
                      local.get 57
                      i32.wrap_i64
                      i64.load32_u align=4
                      local.set 58
                      local.get 57
                      i32.wrap_i64
                      i64.load32_u offset=4 align=4
                      local.set 59
                      local.get 56
                      i64.const 4294967295
                      i64.and
                      local.set 60
                      local.get 60
                      i32.wrap_i64
                      i64.load32_u align=4
                      local.set 61
                      local.get 60
                      i32.wrap_i64
                      i64.load32_u offset=4 align=4
                      local.set 62
                      local.get 58
                      local.get 61
                      i64.add
                      local.set 63
                      local.get 59
                      local.get 62
                      i64.add
                      local.set 64
                      local.get 44
                      i64.const 4294967295
                      i64.and
                      local.set 65
                      local.get 65
                      i32.wrap_i64
                      local.get 63
                      i64.store32 align=4
                      local.get 65
                      i32.wrap_i64
                      local.get 64
                      i64.store32 offset=4 align=4
                      local.get 0
                      i64.load32_u align=4
                      local.set 66
                      local.get 0
                      i64.load32_u offset=4 align=4
                      local.set 67
                      local.get 66
                      i32.wrap_i64
                      i32.const 4
                      i32.ne
                      i64.extend_i32_u
                      local.set 68
                      local.get 68
                      i64.eqz
                      if
                        local.get 67
                        i32.wrap_i64
                        i32.const 6
                        i32.ne
                        i64.extend_i32_u
                        local.set 69
                        local.get 69
                        i64.eqz
                        if
                          i32.const 0
                          local.get 0
                          i32.const 48
                          i32.add
                          global.set $__stack_pointer
                          return
                        else
                          i32.const 10
                          local.get 0
                          i32.const 48
                          i32.add
                          global.set $__stack_pointer
                          return
                        end
                      else
                        i32.const 9
                        local.get 0
                        i32.const 48
                        i32.add
                        global.set $__stack_pointer
                        return
                      end
                    else
                      i32.const 8
                      local.get 0
                      i32.const 48
                      i32.add
                      global.set $__stack_pointer
                      return
                    end
                  else
                    i32.const 7
                    local.get 0
                    i32.const 48
                    i32.add
                    global.set $__stack_pointer
                    return
                  end
                else
                  i32.const 6
                  local.get 0
                  i32.const 48
                  i32.add
                  global.set $__stack_pointer
                  return
                end
              else
                i32.const 5
                local.get 0
                i32.const 48
                i32.add
                global.set $__stack_pointer
                return
              end
            else
              i32.const 4
              local.get 0
              i32.const 48
              i32.add
              global.set $__stack_pointer
              return
            end
          else
            i32.const 3
            local.get 0
            i32.const 48
            i32.add
            global.set $__stack_pointer
            return
          end
        else
          i32.const 2
          local.get 0
          i32.const 48
          i32.add
          global.set $__stack_pointer
          return
        end
      else
        i32.const 1
        local.get 0
        i32.const 48
        i32.add
        global.set $__stack_pointer
        return
      end
    else
      i32.const 99
      local.get 0
      i32.const 48
      i32.add
      global.set $__stack_pointer
      return
    end
    unreachable
  )
  (data (;0;) (i32.const 1048576) "\00") ;; 1 bytes
)
