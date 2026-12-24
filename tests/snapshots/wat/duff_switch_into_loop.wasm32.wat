(module
  (type (;0;) (func (param i32 i32 i32) (result i32)))
  (type (;1;) (func (result i32)))
  (memory (;0;) 17)
  (global $__stack_pointer (;0;) (mut i32) (i32.const 1048576))
  (global $__data_end (;1;) i32 (i32.const 1048592))
  (global $__heap_base (;2;) i32 (i32.const 1048592))
  (export "memory" (memory 0))
  (export "__data_end" (global 1))
  (export "__heap_base" (global 2))
  (export "main" (func 1))
  (func $send (;0;) (type 0) (param i32 i32 i32) (result i32)
    (local i32)
    (local i64 i64 i64)
    (local i32 i32 i32 i32 i32)
    i32.const 1
    local.set 3
    loop
      block
        block
          block
            block
              block
                block
                  block
                    block
                      block
                        block
                          block
                            block
                              block
                                block
                                  block
                                    block
                                      block
                                        block
                                          block
                                            block
                                              block
                                                local.get 3
                                                i32.const 1
                                                i32.sub
                                                br_table 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 0
                                              end
                                              unreachable
                                            end
                                            local.get 2
                                            i64.extend_i32_s
                                            local.tee 4
                                            i32.wrap_i64
                                            i32.const 7
                                            i32.add
                                            i64.extend_i32_s
                                            local.tee 5
                                            local.get 5
                                            i64.const 61
                                            i64.shr_u
                                            i64.add
                                            i64.const 3
                                            i64.shr_s
                                            local.set 5
                                            local.get 4
                                            i64.const 61
                                            i64.shr_u
                                            local.set 6
                                            local.get 4
                                            i32.wrap_i64
                                            local.get 6
                                            i32.wrap_i64
                                            i32.add
                                            i32.const 7
                                            i32.and
                                            i64.extend_i32_u
                                            local.get 6
                                            i64.sub
                                            local.tee 4
                                            i64.const 8
                                            i64.ge_u
                                            if
                                              i32.const 20
                                              local.set 3
                                              br 20
                                            else
                                              i32.const 2
                                              local.set 3
                                              br 20
                                            end
                                          end
                                          block
                                            block
                                              block
                                                block
                                                  block
                                                    block
                                                      block
                                                        block
                                                          local.get 4
                                                          i32.wrap_i64
                                                          br_table 0 1 2 3 4 5 6 7 7
                                                        end
                                                        i32.const 10
                                                        local.set 3
                                                        br 25
                                                      end
                                                      i32.const 9
                                                      local.set 3
                                                      br 24
                                                    end
                                                    i32.const 8
                                                    local.set 3
                                                    br 23
                                                  end
                                                  i32.const 7
                                                  local.set 3
                                                  br 22
                                                end
                                                i32.const 6
                                                local.set 3
                                                br 21
                                              end
                                              i32.const 5
                                              local.set 3
                                              br 20
                                            end
                                            i32.const 4
                                            local.set 3
                                            br 19
                                          end
                                          i32.const 3
                                          local.set 3
                                          br 18
                                        end
                                        local.get 5
                                        i32.wrap_i64
                                        local.set 11
                                        local.get 1
                                        local.set 8
                                        local.get 0
                                        local.set 7
                                        i32.const 12
                                        local.set 3
                                        br 17
                                      end
                                      local.get 5
                                      i32.wrap_i64
                                      local.set 11
                                      local.get 1
                                      local.set 10
                                      local.get 0
                                      local.set 9
                                      i32.const 13
                                      local.set 3
                                      br 16
                                    end
                                    local.get 5
                                    i32.wrap_i64
                                    local.set 11
                                    local.get 1
                                    local.set 8
                                    local.get 0
                                    local.set 7
                                    i32.const 14
                                    local.set 3
                                    br 15
                                  end
                                  local.get 5
                                  i32.wrap_i64
                                  local.set 11
                                  local.get 1
                                  local.set 10
                                  local.get 0
                                  local.set 9
                                  i32.const 15
                                  local.set 3
                                  br 14
                                end
                                local.get 5
                                i32.wrap_i64
                                local.set 11
                                local.get 1
                                local.set 8
                                local.get 0
                                local.set 7
                                i32.const 16
                                local.set 3
                                br 13
                              end
                              local.get 5
                              i32.wrap_i64
                              local.set 11
                              local.get 1
                              local.set 10
                              local.get 0
                              local.set 9
                              i32.const 17
                              local.set 3
                              br 12
                            end
                            local.get 5
                            i32.wrap_i64
                            local.set 11
                            local.get 1
                            local.set 8
                            local.get 0
                            local.set 7
                            i32.const 18
                            local.set 3
                            br 11
                          end
                          local.get 5
                          i32.wrap_i64
                          local.set 11
                          local.get 1
                          local.set 10
                          local.get 0
                          local.set 9
                          i32.const 11
                          local.set 3
                          br 10
                        end
                        local.get 9
                        i32.const 1
                        i32.add
                        local.set 7
                        local.get 10
                        i32.const 1
                        i32.add
                        local.set 8
                        local.get 9
                        local.get 10
                        i32.load8_s align=1
                        i32.store8 align=1
                        i32.const 12
                        local.set 3
                        br 9
                      end
                      local.get 7
                      i32.const 1
                      i32.add
                      local.set 9
                      local.get 8
                      i32.const 1
                      i32.add
                      local.set 10
                      local.get 7
                      local.get 8
                      i32.load8_s align=1
                      i32.store8 align=1
                      i32.const 13
                      local.set 3
                      br 8
                    end
                    local.get 9
                    i32.const 1
                    i32.add
                    local.set 7
                    local.get 10
                    i32.const 1
                    i32.add
                    local.set 8
                    local.get 9
                    local.get 10
                    i32.load8_s align=1
                    i32.store8 align=1
                    i32.const 14
                    local.set 3
                    br 7
                  end
                  local.get 7
                  i32.const 1
                  i32.add
                  local.set 9
                  local.get 8
                  i32.const 1
                  i32.add
                  local.set 10
                  local.get 7
                  local.get 8
                  i32.load8_s align=1
                  i32.store8 align=1
                  i32.const 15
                  local.set 3
                  br 6
                end
                local.get 9
                i32.const 1
                i32.add
                local.set 7
                local.get 10
                i32.const 1
                i32.add
                local.set 8
                local.get 9
                local.get 10
                i32.load8_s align=1
                i32.store8 align=1
                i32.const 16
                local.set 3
                br 5
              end
              local.get 7
              i32.const 1
              i32.add
              local.set 9
              local.get 8
              i32.const 1
              i32.add
              local.set 10
              local.get 7
              local.get 8
              i32.load8_s align=1
              i32.store8 align=1
              i32.const 17
              local.set 3
              br 4
            end
            local.get 9
            i32.const 1
            i32.add
            local.set 7
            local.get 10
            i32.const 1
            i32.add
            local.set 8
            local.get 9
            local.get 10
            i32.load8_s align=1
            i32.store8 align=1
            i32.const 18
            local.set 3
            br 3
          end
          local.get 7
          i32.const 1
          i32.add
          local.set 9
          local.get 8
          i32.const 1
          i32.add
          local.set 10
          local.get 7
          local.get 8
          i32.load8_s align=1
          i32.store8 align=1
          local.get 11
          i32.const -1
          i32.add
          local.tee 11
          i32.const 0
          i32.gt_s
          if
            i32.const 19
            local.set 3
            br 3
          else
            i32.const 20
            local.set 3
            br 3
          end
        end
        i32.const 11
        local.set 3
        br 1
      end
      i32.const 0
      return
    end
    unreachable
  )
  (func $main (;1;) (type 1) (result i32)
    (local i32 i32 i32 i32 i32)
    global.get $__stack_pointer
    i32.const 80
    i32.sub
    local.tee 0
    global.set $__stack_pointer
    i32.const 0
    local.set 1
    loop
      local.get 1
      i32.const 39
      i32.ge_s
      if
        local.get 0
        i32.const 40
        i32.add
        local.set 1
        local.get 0
        local.set 2
        local.get 1
        local.get 2
        i32.const 39
        call $send
        drop
        i32.const 0
        local.set 3
        loop
          local.get 3
          i32.const 39
          i32.ge_s
          if
            i32.const 0
            local.get 0
            i32.const 80
            i32.add
            global.set $__stack_pointer
            return
          else
            local.get 2
            local.get 3
            i32.add
            i32.load8_s align=1
            local.set 4
            local.get 1
            local.get 3
            i32.add
            i32.load8_s align=1
            local.get 4
            i32.eq
            if
              local.get 3
              i32.const 1
              i32.add
              local.set 3
              br 2
            else
              i32.const 1
              local.get 0
              i32.const 80
              i32.add
              global.set $__stack_pointer
              return
            end
          end
        end
      else
        local.get 0
        local.get 1
        i32.add
        local.get 1
        i32.store8 align=1
        local.get 0
        i32.const 40
        i32.add
        local.get 1
        i32.add
        i32.const 0
        i32.store8 align=1
        local.get 1
        i32.const 1
        i32.add
        local.set 1
        br 1
      end
    end
    unreachable
  )
  (data (;0;) (i32.const 1048576) "\00") ;; 1 bytes
)
