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
    (local i32 i32 i32 i32 i32)
    i32.const 1
    local.set 1
    loop
      block
        block
          block
            block
              block
                block
                  block
                    local.get 1
                    i32.const 1
                    i32.sub
                    br_table 1 2 3 4 5 6 0
                  end
                  unreachable
                end
                i32.const 1048580
                local.get 0
                i32.load8_u align=1
                i32.const 2
                i32.shl
                i32.add
                i32.load align=4
                local.set 4
                i32.const 1
                local.set 2
                i32.const 0
                local.set 3
                i32.const 2
                local.set 1
                br 5
              end
              local.get 4
              local.set 1
              br 4
            end
            local.get 3
            return
          end
          local.get 3
          local.get 3
          i32.add
          local.set 3
          local.get 2
          i32.const 1
          i32.add
          local.set 5
          i32.const 1048580
          local.get 0
          local.get 2
          i32.add
          i32.load8_u align=1
          i32.const 2
          i32.shl
          i32.add
          i32.load align=4
          local.set 4
          local.get 5
          local.set 2
          i32.const 2
          local.set 1
          br 2
        end
        local.get 2
        i32.const 1
        i32.add
        local.set 4
        local.get 3
        local.get 0
        local.get 2
        i32.add
        i32.load8_u align=1
        i32.sub
        local.set 3
        local.get 4
        i32.const 1
        i32.add
        local.set 2
        i32.const 1048580
        local.get 0
        local.get 4
        i32.add
        i32.load8_u align=1
        i32.const 2
        i32.shl
        i32.add
        i32.load align=4
        local.set 4
        i32.const 2
        local.set 1
        br 1
      end
      local.get 2
      i32.const 1
      i32.add
      local.set 4
      local.get 3
      local.get 0
      local.get 2
      i32.add
      i32.load8_u align=1
      i32.add
      local.set 3
      local.get 4
      i32.const 1
      i32.add
      local.set 2
      i32.const 1048580
      local.get 0
      local.get 4
      i32.add
      i32.load8_u align=1
      i32.const 2
      i32.shl
      i32.add
      i32.load align=4
      local.set 4
      i32.const 2
      local.set 1
      br 0
    end
    unreachable
  )
  (func $interp_decl_const (;1;) (type 0) (param i32) (result i32)
    (local i32 i32 i32 i32 i32)
    i32.const 1
    local.set 1
    loop
      block
        block
          block
            block
              block
                block
                  block
                    local.get 1
                    i32.const 1
                    i32.sub
                    br_table 1 2 3 4 5 6 0
                  end
                  unreachable
                end
                i32.const 1048596
                local.get 0
                i32.load8_u align=1
                i32.const 2
                i32.shl
                i32.add
                i32.load align=4
                local.set 4
                i32.const 1
                local.set 2
                i32.const 0
                local.set 3
                i32.const 2
                local.set 1
                br 5
              end
              local.get 4
              local.set 1
              br 4
            end
            local.get 3
            return
          end
          local.get 3
          local.get 3
          i32.add
          local.set 3
          local.get 2
          i32.const 1
          i32.add
          local.set 5
          i32.const 1048596
          local.get 0
          local.get 2
          i32.add
          i32.load8_u align=1
          i32.const 2
          i32.shl
          i32.add
          i32.load align=4
          local.set 4
          local.get 5
          local.set 2
          i32.const 2
          local.set 1
          br 2
        end
        local.get 2
        i32.const 1
        i32.add
        local.set 4
        local.get 3
        local.get 0
        local.get 2
        i32.add
        i32.load8_u align=1
        i32.sub
        local.set 3
        local.get 4
        i32.const 1
        i32.add
        local.set 2
        i32.const 1048596
        local.get 0
        local.get 4
        i32.add
        i32.load8_u align=1
        i32.const 2
        i32.shl
        i32.add
        i32.load align=4
        local.set 4
        i32.const 2
        local.set 1
        br 1
      end
      local.get 2
      i32.const 1
      i32.add
      local.set 4
      local.get 3
      local.get 0
      local.get 2
      i32.add
      i32.load8_u align=1
      i32.add
      local.set 3
      local.get 4
      i32.const 1
      i32.add
      local.set 2
      i32.const 1048596
      local.get 0
      local.get 4
      i32.add
      i32.load8_u align=1
      i32.const 2
      i32.shl
      i32.add
      i32.load align=4
      local.set 4
      i32.const 2
      local.set 1
      br 0
    end
    unreachable
  )
  (func $interp_long (;2;) (type 0) (param i32) (result i32)
    (local i32 i32 i32 i32 i32)
    i32.const 1
    local.set 1
    loop
      block
        block
          block
            block
              block
                block
                  block
                    local.get 1
                    i32.const 1
                    i32.sub
                    br_table 1 2 3 4 5 6 0
                  end
                  unreachable
                end
                i32.const 1048616
                local.get 0
                i32.load8_u align=1
                i32.const 3
                i32.shl
                i32.add
                i64.load align=8
                i32.wrap_i64
                local.set 4
                i32.const 1
                local.set 2
                i32.const 0
                local.set 3
                i32.const 2
                local.set 1
                br 5
              end
              local.get 4
              local.set 1
              br 4
            end
            local.get 3
            return
          end
          local.get 3
          local.get 3
          i32.add
          local.set 3
          local.get 2
          i32.const 1
          i32.add
          local.set 5
          i32.const 1048616
          local.get 0
          local.get 2
          i32.add
          i32.load8_u align=1
          i32.const 3
          i32.shl
          i32.add
          i64.load align=8
          i32.wrap_i64
          local.set 4
          local.get 5
          local.set 2
          i32.const 2
          local.set 1
          br 2
        end
        local.get 2
        i32.const 1
        i32.add
        local.set 4
        local.get 3
        local.get 0
        local.get 2
        i32.add
        i32.load8_u align=1
        i32.sub
        local.set 3
        local.get 4
        i32.const 1
        i32.add
        local.set 2
        i32.const 1048616
        local.get 0
        local.get 4
        i32.add
        i32.load8_u align=1
        i32.const 3
        i32.shl
        i32.add
        i64.load align=8
        i32.wrap_i64
        local.set 4
        i32.const 2
        local.set 1
        br 1
      end
      local.get 2
      i32.const 1
      i32.add
      local.set 4
      local.get 3
      local.get 0
      local.get 2
      i32.add
      i32.load8_u align=1
      i32.add
      local.set 3
      local.get 4
      i32.const 1
      i32.add
      local.set 2
      i32.const 1048616
      local.get 0
      local.get 4
      i32.add
      i32.load8_u align=1
      i32.const 3
      i32.shl
      i32.add
      i64.load align=8
      i32.wrap_i64
      local.set 4
      i32.const 2
      local.set 1
      br 0
    end
    unreachable
  )
  (func $main (;3;) (type 1) (result i32)
    (local i32 i32)
    i32.const 1048668
    call $interp_ptr_const
    i32.const 7
    i32.eq
    if
      i32.const 1048674
      call $interp_ptr_const
      i32.const 10
      i32.eq
      if
        i32.const 1048668
        call $interp_ptr_const
        i32.const 7
        i32.eq
        if
          i32.const 1048668
          call $interp_decl_const
          i32.const 7
          i32.eq
          if
            i32.const 1048674
            call $interp_decl_const
            i32.const 10
            i32.eq
            if
              i32.const 1048668
              call $interp_long
              i32.const 7
              i32.eq
              if
                i32.const 1048674
                call $interp_long
                i32.const 10
                i32.eq
                if
                  i32.const 1048664
                  local.tee 0
                  i32.load align=4
                  i32.load align=4
                  i32.load align=4
                  i32.const 1
                  i32.eq
                  if
                    i32.const 1048660
                    local.set 1
                    local.get 0
                    local.get 1
                    i32.store align=4
                    local.get 1
                    i32.load align=4
                    i32.load align=4
                    i32.const 2
                    i32.eq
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
