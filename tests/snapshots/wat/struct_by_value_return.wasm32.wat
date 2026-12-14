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
    (local i32 i32)
    global.get $__stack_pointer
    i32.const 16
    i32.sub
    local.tee 1
    global.set $__stack_pointer
    local.get 1
    local.get 0
    i32.store align=4
    local.get 1
    i32.load align=4
    local.tee 2
    local.get 1
    i32.const 16
    i32.add
    global.set $__stack_pointer
    return
    unreachable
  )
  (func $make_pair (;1;) (type 1) (param i32 i32 i32)
    (local i32)
    local.get 0
    local.tee 3
    local.get 1
    i32.store align=4
    local.get 3
    local.get 2
    i32.store offset=4 align=4
    return
  )
  (func $clobber (;2;) (type 0) (param i32) (result i32)
    local.get 0
    i32.const 1185161
    i32.add
    return
    unreachable
  )
  (func $sum_pair_pair (;3;) (type 1) (param i32 i32 i32)
    (local i32 i32 i32)
    local.get 2
    i32.load align=4
    local.set 3
    local.get 2
    i32.load offset=4 align=4
    local.set 4
    local.get 1
    i32.load offset=4 align=4
    local.get 4
    i32.add
    local.set 4
    local.get 0
    local.tee 5
    local.get 1
    i32.load align=4
    local.get 3
    i32.add
    i32.store align=4
    local.get 5
    local.get 4
    i32.store offset=4 align=4
    return
  )
  (func $main (;4;) (type 2) (result i32)
    (local i32 i32 i32 i32 i32 i32)
    global.get $__stack_pointer
    i32.const 48
    i32.sub
    local.tee 0
    global.set $__stack_pointer
    i32.const 11
    call $rt
    local.set 1
    i32.const 22
    call $rt
    local.set 2
    local.get 0
    i32.const 16
    i32.add
    local.tee 3
    local.get 1
    i32.store align=4
    local.get 3
    local.get 2
    i32.store offset=4 align=4
    local.get 0
    i32.load offset=16 align=4
    local.set 1
    local.get 0
    i32.load offset=20 align=4
    local.set 2
    i32.const 7
    call $rt
    i32.const 1185161
    i32.add
    i32.const 0
    i32.ne
    if
      local.get 1
      i32.const 11
      i32.eq
      if
        local.get 2
        i32.const 22
        i32.eq
        if
          i32.const 3
          call $rt
          local.set 1
          i32.const 4
          call $rt
          local.set 2
          local.get 0
          i32.const 16
          i32.add
          local.tee 3
          local.get 1
          i32.store align=4
          local.get 3
          local.get 2
          i32.store offset=4 align=4
          local.get 0
          i32.const 16
          i32.add
          local.set 3
          local.get 0
          i32.load offset=20 align=4
          local.set 1
          local.get 0
          i32.load offset=16 align=4
          i32.const 3
          i32.eq
          if
            local.get 1
            i32.const 4
            i32.eq
            if
              i32.const 100
              call $rt
              local.set 1
              i32.const 200
              call $rt
              local.set 2
              local.get 3
              local.get 1
              i32.store align=4
              local.get 3
              local.get 2
              i32.store offset=4 align=4
              local.get 0
              i32.load offset=16 align=4
              local.set 1
              local.get 0
              i32.load offset=20 align=4
              local.set 2
              i32.const 300
              call $rt
              local.set 3
              i32.const 400
              call $rt
              local.set 4
              local.get 0
              i32.const 16
              i32.add
              local.tee 5
              local.get 3
              i32.store align=4
              local.get 5
              local.get 4
              i32.store offset=4 align=4
              local.get 0
              i32.load offset=16 align=4
              local.set 3
              local.get 0
              i32.load offset=20 align=4
              local.set 4
              local.get 1
              i32.const 100
              i32.eq
              if
                local.get 2
                i32.const 200
                i32.eq
                if
                  local.get 3
                  i32.const 300
                  i32.eq
                  if
                    local.get 4
                    i32.const 400
                    i32.eq
                    if
                      i32.const 1
                      call $rt
                      local.set 1
                      i32.const 2
                      call $rt
                      local.set 2
                      local.get 0
                      i32.const 8
                      i32.add
                      local.tee 3
                      local.get 1
                      i32.store align=4
                      local.get 3
                      local.get 2
                      i32.store offset=4 align=4
                      i32.const 3
                      call $rt
                      local.set 1
                      i32.const 4
                      call $rt
                      local.set 2
                      local.get 0
                      i32.const 16
                      i32.add
                      local.tee 3
                      local.get 1
                      i32.store align=4
                      local.get 3
                      local.get 2
                      i32.store offset=4 align=4
                      local.get 0
                      i32.const 24
                      i32.add
                      local.tee 1
                      local.get 0
                      i32.const 8
                      i32.add
                      i32.const 8
                      memory.copy
                      local.get 0
                      i32.const 32
                      i32.add
                      local.tee 2
                      local.get 0
                      i32.const 16
                      i32.add
                      i32.const 8
                      memory.copy
                      local.get 2
                      i32.load align=4
                      local.set 3
                      local.get 2
                      i32.load offset=4 align=4
                      local.set 2
                      local.get 1
                      i32.load offset=4 align=4
                      local.get 2
                      i32.add
                      local.set 2
                      local.get 0
                      local.tee 4
                      local.get 1
                      i32.load align=4
                      local.get 3
                      i32.add
                      i32.store align=4
                      local.get 4
                      local.get 2
                      i32.store offset=4 align=4
                      local.get 0
                      i32.load offset=4 align=4
                      local.set 1
                      local.get 0
                      i32.load align=4
                      i32.const 4
                      i32.eq
                      if
                        local.get 1
                        i32.const 6
                        i32.eq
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
