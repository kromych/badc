(module
  (type (;0;) (func (param i32) (result i32)))
  (type (;1;) (func (result i32)))
  (memory (;0;) 17)
  (global $__stack_pointer (;0;) (mut i32) (i32.const 1048576))
  (global $__data_end (;1;) i32 (i32.const 1048688))
  (global $__heap_base (;2;) i32 (i32.const 1048688))
  (export "memory" (memory 0))
  (export "__data_end" (global 1))
  (export "__heap_base" (global 2))
  (export "main" (func 3))
  (func $interp_ptr_const (;0;) (type 0) (param i32) (result i32)
    (local i64)
    (local i32 i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64)
    local.get 0
    i64.extend_i32_u
    local.set 1
    i32.const 1
    local.set 2
    loop
      block
        block
          block
            block
              block
                block
                  block
                    local.get 2
                    i32.const 1
                    i32.sub
                    br_table 1 2 3 4 5 6 0
                  end
                  unreachable
                end
                i64.const 1048580
                local.set 11
                local.get 1
                i64.const 4294967295
                i64.and
                local.set 12
                local.get 12
                i32.wrap_i64
                i64.load8_u align=1
                local.set 13
                local.get 13
                i64.const 2
                i64.shl
                local.set 14
                local.get 11
                local.get 14
                i64.add
                local.set 15
                local.get 15
                i32.wrap_i64
                i64.load32_u align=4
                local.set 16
                i64.const 1
                local.set 17
                local.get 16
                local.set 19
                i64.const 0
                local.set 18
                i32.const 2
                local.set 2
                br 5
              end
              local.get 19
              i32.wrap_i64
              local.set 2
              br 4
            end
            local.get 18
            i32.wrap_i64
            return
          end
          local.get 18
          local.get 18
          i64.add
          local.set 44
          i64.const 1048580
          local.set 45
          local.get 1
          i64.const 4294967295
          i64.and
          local.set 46
          local.get 17
          i64.const 1
          i64.add
          local.set 47
          local.get 46
          local.get 17
          i64.add
          local.set 48
          local.get 48
          i32.wrap_i64
          i64.load8_u align=1
          local.set 49
          local.get 49
          i64.const 2
          i64.shl
          local.set 50
          local.get 45
          local.get 50
          i64.add
          local.set 51
          local.get 51
          i32.wrap_i64
          i64.load32_u align=4
          local.set 52
          local.get 47
          local.set 17
          local.get 52
          local.set 19
          local.get 44
          local.set 18
          i32.const 2
          local.set 2
          br 2
        end
        local.get 1
        i64.const 4294967295
        i64.and
        local.set 32
        local.get 17
        i64.const 1
        i64.add
        local.set 33
        local.get 32
        local.get 17
        i64.add
        local.set 34
        local.get 34
        i32.wrap_i64
        i64.load8_u align=1
        local.set 35
        local.get 18
        local.get 35
        i64.sub
        local.set 36
        i64.const 1048580
        local.set 37
        local.get 33
        i64.const 1
        i64.add
        local.set 38
        local.get 32
        local.get 33
        i64.add
        local.set 39
        local.get 39
        i32.wrap_i64
        i64.load8_u align=1
        local.set 40
        local.get 40
        i64.const 2
        i64.shl
        local.set 41
        local.get 37
        local.get 41
        i64.add
        local.set 42
        local.get 42
        i32.wrap_i64
        i64.load32_u align=4
        local.set 43
        local.get 38
        local.set 17
        local.get 43
        local.set 19
        local.get 36
        local.set 18
        i32.const 2
        local.set 2
        br 1
      end
      local.get 1
      i64.const 4294967295
      i64.and
      local.set 20
      local.get 17
      i64.const 1
      i64.add
      local.set 21
      local.get 20
      local.get 17
      i64.add
      local.set 22
      local.get 22
      i32.wrap_i64
      i64.load8_u align=1
      local.set 23
      local.get 18
      local.get 23
      i64.add
      local.set 24
      i64.const 1048580
      local.set 25
      local.get 21
      i64.const 1
      i64.add
      local.set 26
      local.get 20
      local.get 21
      i64.add
      local.set 27
      local.get 27
      i32.wrap_i64
      i64.load8_u align=1
      local.set 28
      local.get 28
      i64.const 2
      i64.shl
      local.set 29
      local.get 25
      local.get 29
      i64.add
      local.set 30
      local.get 30
      i32.wrap_i64
      i64.load32_u align=4
      local.set 31
      local.get 26
      local.set 17
      local.get 31
      local.set 19
      local.get 24
      local.set 18
      i32.const 2
      local.set 2
      br 0
    end
    unreachable
  )
  (func $interp_decl_const (;1;) (type 0) (param i32) (result i32)
    (local i64)
    (local i32 i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64)
    local.get 0
    i64.extend_i32_u
    local.set 1
    i32.const 1
    local.set 2
    loop
      block
        block
          block
            block
              block
                block
                  block
                    local.get 2
                    i32.const 1
                    i32.sub
                    br_table 1 2 3 4 5 6 0
                  end
                  unreachable
                end
                i64.const 1048596
                local.set 11
                local.get 1
                i64.const 4294967295
                i64.and
                local.set 12
                local.get 12
                i32.wrap_i64
                i64.load8_u align=1
                local.set 13
                local.get 13
                i64.const 2
                i64.shl
                local.set 14
                local.get 11
                local.get 14
                i64.add
                local.set 15
                local.get 15
                i32.wrap_i64
                i64.load32_u align=4
                local.set 16
                i64.const 1
                local.set 17
                local.get 16
                local.set 19
                i64.const 0
                local.set 18
                i32.const 2
                local.set 2
                br 5
              end
              local.get 19
              i32.wrap_i64
              local.set 2
              br 4
            end
            local.get 18
            i32.wrap_i64
            return
          end
          local.get 18
          local.get 18
          i64.add
          local.set 44
          i64.const 1048596
          local.set 45
          local.get 1
          i64.const 4294967295
          i64.and
          local.set 46
          local.get 17
          i64.const 1
          i64.add
          local.set 47
          local.get 46
          local.get 17
          i64.add
          local.set 48
          local.get 48
          i32.wrap_i64
          i64.load8_u align=1
          local.set 49
          local.get 49
          i64.const 2
          i64.shl
          local.set 50
          local.get 45
          local.get 50
          i64.add
          local.set 51
          local.get 51
          i32.wrap_i64
          i64.load32_u align=4
          local.set 52
          local.get 47
          local.set 17
          local.get 52
          local.set 19
          local.get 44
          local.set 18
          i32.const 2
          local.set 2
          br 2
        end
        local.get 1
        i64.const 4294967295
        i64.and
        local.set 32
        local.get 17
        i64.const 1
        i64.add
        local.set 33
        local.get 32
        local.get 17
        i64.add
        local.set 34
        local.get 34
        i32.wrap_i64
        i64.load8_u align=1
        local.set 35
        local.get 18
        local.get 35
        i64.sub
        local.set 36
        i64.const 1048596
        local.set 37
        local.get 33
        i64.const 1
        i64.add
        local.set 38
        local.get 32
        local.get 33
        i64.add
        local.set 39
        local.get 39
        i32.wrap_i64
        i64.load8_u align=1
        local.set 40
        local.get 40
        i64.const 2
        i64.shl
        local.set 41
        local.get 37
        local.get 41
        i64.add
        local.set 42
        local.get 42
        i32.wrap_i64
        i64.load32_u align=4
        local.set 43
        local.get 38
        local.set 17
        local.get 43
        local.set 19
        local.get 36
        local.set 18
        i32.const 2
        local.set 2
        br 1
      end
      local.get 1
      i64.const 4294967295
      i64.and
      local.set 20
      local.get 17
      i64.const 1
      i64.add
      local.set 21
      local.get 20
      local.get 17
      i64.add
      local.set 22
      local.get 22
      i32.wrap_i64
      i64.load8_u align=1
      local.set 23
      local.get 18
      local.get 23
      i64.add
      local.set 24
      i64.const 1048596
      local.set 25
      local.get 21
      i64.const 1
      i64.add
      local.set 26
      local.get 20
      local.get 21
      i64.add
      local.set 27
      local.get 27
      i32.wrap_i64
      i64.load8_u align=1
      local.set 28
      local.get 28
      i64.const 2
      i64.shl
      local.set 29
      local.get 25
      local.get 29
      i64.add
      local.set 30
      local.get 30
      i32.wrap_i64
      i64.load32_u align=4
      local.set 31
      local.get 26
      local.set 17
      local.get 31
      local.set 19
      local.get 24
      local.set 18
      i32.const 2
      local.set 2
      br 0
    end
    unreachable
  )
  (func $interp_long (;2;) (type 0) (param i32) (result i32)
    (local i64)
    (local i32 i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64)
    local.get 0
    i64.extend_i32_u
    local.set 1
    i32.const 1
    local.set 2
    loop
      block
        block
          block
            block
              block
                block
                  block
                    local.get 2
                    i32.const 1
                    i32.sub
                    br_table 1 2 3 4 5 6 0
                  end
                  unreachable
                end
                i64.const 1048616
                local.set 11
                local.get 1
                i64.const 4294967295
                i64.and
                local.set 12
                local.get 12
                i32.wrap_i64
                i64.load8_u align=1
                local.set 13
                local.get 13
                i64.const 3
                i64.shl
                local.set 14
                local.get 11
                local.get 14
                i64.add
                local.set 15
                local.get 15
                i32.wrap_i64
                i64.load align=8
                local.set 16
                local.get 16
                i64.const 4294967295
                i64.and
                local.set 17
                i64.const 1
                local.set 18
                local.get 17
                local.set 20
                i64.const 0
                local.set 19
                i32.const 2
                local.set 2
                br 5
              end
              local.get 20
              i32.wrap_i64
              local.set 2
              br 4
            end
            local.get 19
            i32.wrap_i64
            return
          end
          local.get 19
          local.get 19
          i64.add
          local.set 47
          i64.const 1048616
          local.set 48
          local.get 1
          i64.const 4294967295
          i64.and
          local.set 49
          local.get 18
          i64.const 1
          i64.add
          local.set 50
          local.get 49
          local.get 18
          i64.add
          local.set 51
          local.get 51
          i32.wrap_i64
          i64.load8_u align=1
          local.set 52
          local.get 52
          i64.const 3
          i64.shl
          local.set 53
          local.get 48
          local.get 53
          i64.add
          local.set 54
          local.get 54
          i32.wrap_i64
          i64.load align=8
          local.set 55
          local.get 55
          i64.const 4294967295
          i64.and
          local.set 56
          local.get 50
          local.set 18
          local.get 56
          local.set 20
          local.get 47
          local.set 19
          i32.const 2
          local.set 2
          br 2
        end
        local.get 1
        i64.const 4294967295
        i64.and
        local.set 34
        local.get 18
        i64.const 1
        i64.add
        local.set 35
        local.get 34
        local.get 18
        i64.add
        local.set 36
        local.get 36
        i32.wrap_i64
        i64.load8_u align=1
        local.set 37
        local.get 19
        local.get 37
        i64.sub
        local.set 38
        i64.const 1048616
        local.set 39
        local.get 35
        i64.const 1
        i64.add
        local.set 40
        local.get 34
        local.get 35
        i64.add
        local.set 41
        local.get 41
        i32.wrap_i64
        i64.load8_u align=1
        local.set 42
        local.get 42
        i64.const 3
        i64.shl
        local.set 43
        local.get 39
        local.get 43
        i64.add
        local.set 44
        local.get 44
        i32.wrap_i64
        i64.load align=8
        local.set 45
        local.get 45
        i64.const 4294967295
        i64.and
        local.set 46
        local.get 40
        local.set 18
        local.get 46
        local.set 20
        local.get 38
        local.set 19
        i32.const 2
        local.set 2
        br 1
      end
      local.get 1
      i64.const 4294967295
      i64.and
      local.set 21
      local.get 18
      i64.const 1
      i64.add
      local.set 22
      local.get 21
      local.get 18
      i64.add
      local.set 23
      local.get 23
      i32.wrap_i64
      i64.load8_u align=1
      local.set 24
      local.get 19
      local.get 24
      i64.add
      local.set 25
      i64.const 1048616
      local.set 26
      local.get 22
      i64.const 1
      i64.add
      local.set 27
      local.get 21
      local.get 22
      i64.add
      local.set 28
      local.get 28
      i32.wrap_i64
      i64.load8_u align=1
      local.set 29
      local.get 29
      i64.const 3
      i64.shl
      local.set 30
      local.get 26
      local.get 30
      i64.add
      local.set 31
      local.get 31
      i32.wrap_i64
      i64.load align=8
      local.set 32
      local.get 32
      i64.const 4294967295
      i64.and
      local.set 33
      local.get 27
      local.set 18
      local.get 33
      local.set 20
      local.get 25
      local.set 19
      i32.const 2
      local.set 2
      br 0
    end
    unreachable
  )
  (func $main (;3;) (type 1) (result i32)
    (local i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64)
    i64.const 1048668
    local.set 8
    local.get 8
    i32.wrap_i64
    call $interp_ptr_const
    i64.extend_i32_u
    local.set 9
    local.get 9
    i32.wrap_i64
    i32.const 7
    i32.ne
    i64.extend_i32_u
    local.set 10
    local.get 10
    i64.eqz
    if
      i64.const 1048674
      local.set 11
      local.get 11
      i32.wrap_i64
      call $interp_ptr_const
      i64.extend_i32_u
      local.set 12
      local.get 12
      i32.wrap_i64
      i32.const 10
      i32.ne
      i64.extend_i32_u
      local.set 13
      local.get 13
      i64.eqz
      if
        i64.const 1048668
        local.set 14
        local.get 14
        i32.wrap_i64
        call $interp_ptr_const
        i64.extend_i32_u
        local.set 15
        local.get 15
        i32.wrap_i64
        i32.const 7
        i32.ne
        i64.extend_i32_u
        local.set 16
        local.get 16
        i64.eqz
        if
          i64.const 1048668
          local.set 17
          local.get 17
          i32.wrap_i64
          call $interp_decl_const
          i64.extend_i32_u
          local.set 18
          local.get 18
          i32.wrap_i64
          i32.const 7
          i32.ne
          i64.extend_i32_u
          local.set 19
          local.get 19
          i64.eqz
          if
            i64.const 1048674
            local.set 20
            local.get 20
            i32.wrap_i64
            call $interp_decl_const
            i64.extend_i32_u
            local.set 21
            local.get 21
            i32.wrap_i64
            i32.const 10
            i32.ne
            i64.extend_i32_u
            local.set 22
            local.get 22
            i64.eqz
            if
              i64.const 1048668
              local.set 23
              local.get 23
              i32.wrap_i64
              call $interp_long
              i64.extend_i32_u
              local.set 24
              local.get 24
              i32.wrap_i64
              i32.const 7
              i32.ne
              i64.extend_i32_u
              local.set 25
              local.get 25
              i64.eqz
              if
                i64.const 1048674
                local.set 26
                local.get 26
                i32.wrap_i64
                call $interp_long
                i64.extend_i32_u
                local.set 27
                local.get 27
                i32.wrap_i64
                i32.const 10
                i32.ne
                i64.extend_i32_u
                local.set 28
                local.get 28
                i64.eqz
                if
                  i64.const 1048664
                  local.set 29
                  local.get 29
                  i32.wrap_i64
                  i64.load32_u align=4
                  local.set 30
                  local.get 30
                  i32.wrap_i64
                  i64.load32_u align=4
                  local.set 31
                  local.get 31
                  i32.wrap_i64
                  i64.load32_s align=4
                  local.set 32
                  local.get 32
                  i32.wrap_i64
                  i32.const 1
                  i32.ne
                  i64.extend_i32_u
                  local.set 33
                  local.get 33
                  i64.eqz
                  if
                    i64.const 1048660
                    local.set 34
                    local.get 29
                    i32.wrap_i64
                    local.get 34
                    i64.store32 align=4
                    local.get 34
                    i64.const 4294967295
                    i64.and
                    local.set 35
                    local.get 35
                    i32.wrap_i64
                    i64.load32_u align=4
                    local.set 36
                    local.get 36
                    i32.wrap_i64
                    i64.load32_s align=4
                    local.set 37
                    local.get 37
                    i32.wrap_i64
                    i32.const 2
                    i32.ne
                    i64.extend_i32_u
                    local.set 38
                    local.get 38
                    i64.eqz
                    if
                      i32.const 0
                      return
                    else
                      i32.const 9
                      return
                    end
                  else
                    i32.const 8
                    return
                  end
                else
                  i32.const 7
                  return
                end
              else
                i32.const 6
                return
              end
            else
              i32.const 5
              return
            end
          else
            i32.const 4
            return
          end
        else
          i32.const 3
          return
        end
      else
        i32.const 2
        return
      end
    else
      i32.const 1
      return
    end
    unreachable
  )
  (data (;0;) (i32.const 1048576) "\00\00\00\00\06\00\00\00\05\00\00\00\04\00\00\00\03\00\00\00\06\00\00\00\05\00\00\00\04\00\00\00\03\00\00\00\00\00\00\00\06\00\00\00\00\00\00\00\05\00\00\00\00\00\00\00\04\00\00\00\00\00\00\00\03\00\00\00\00\00\00\00\01\00\00\00\02\00\00\00H\00\10\00L\00\10\00P\00\10\00\00\05\02\01\03\03\00\09\01\04\02\03") ;; 104 bytes
)
