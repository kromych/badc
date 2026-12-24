(module
  (type (;0;) (func (param i32) (result i32)))
  (type (;1;) (func (result i32)))
  (memory (;0;) 17)
  (global $__stack_pointer (;0;) (mut i32) (i32.const 1048576))
  (global $__data_end (;1;) i32 (i32.const 1048592))
  (global $__heap_base (;2;) i32 (i32.const 1048592))
  (export "memory" (memory 0))
  (export "__data_end" (global 1))
  (export "__heap_base" (global 2))
  (export "main" (func 1))
  (func $fib (;0;) (type 0) (param i32) (result i32)
    (local i32 i32 i32 i32 i32 i32 i32 i32 i32)
    local.get 0
    local.set 1
    i32.const 0
    local.set 2
    loop
      local.get 1
      i32.const 2
      i32.ge_s
      if
        local.get 1
        i32.const 1
        i32.sub
        local.set 3
        i32.const 0
        local.set 4
        loop
          local.get 3
          i32.const 2
          i32.ge_s
          if
            local.get 3
            i32.const 1
            i32.sub
            local.set 5
            i32.const 0
            local.set 6
            loop
              local.get 5
              i32.const 2
              i32.ge_s
              if
                local.get 5
                i32.const 1
                i32.sub
                local.set 8
                i32.const 0
                local.set 9
                loop
                  local.get 8
                  i32.const 2
                  i32.ge_s
                  if
                    local.get 8
                    i32.const 1
                    i32.sub
                    call $fib
                    local.set 7
                    local.get 8
                    i32.const 2
                    i32.sub
                    local.set 8
                    local.get 9
                    local.get 7
                    i32.add
                    local.set 9
                    br 1
                  else
                    local.get 5
                    i32.const 2
                    i32.sub
                    local.set 5
                    local.get 6
                    local.get 9
                    local.get 8
                    i32.add
                    i32.add
                    local.set 6
                    br 3
                  end
                end
              else
                local.get 3
                i32.const 2
                i32.sub
                local.set 3
                local.get 4
                local.get 6
                local.get 5
                i32.add
                i32.add
                local.set 4
                br 3
              end
            end
          else
            local.get 1
            i32.const 2
            i32.sub
            local.set 1
            local.get 2
            local.get 4
            local.get 3
            i32.add
            i32.add
            local.set 2
            br 3
          end
        end
      else
        local.get 2
        local.get 1
        i32.add
        return
      end
    end
    unreachable
  )
  (func $main (;1;) (type 1) (result i32)
    i32.const 20
    call $fib
    i32.const 6765
    i32.eq
    if
      i32.const 0
      return
    else
      i32.const 1
      return
    end
    unreachable
  )
  (data (;0;) (i32.const 1048576) "\00") ;; 1 bytes
)
