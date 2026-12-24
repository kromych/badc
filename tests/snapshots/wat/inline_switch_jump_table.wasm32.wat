(module
  (type (;0;) (func (param i32 i32) (result i32)))
  (type (;1;) (func (result i32)))
  (memory (;0;) 17)
  (global $__stack_pointer (;0;) (mut i32) (i32.const 1048576))
  (global $__data_end (;1;) i32 (i32.const 1048592))
  (global $__heap_base (;2;) i32 (i32.const 1048592))
  (export "memory" (memory 0))
  (export "__data_end" (global 1))
  (export "__heap_base" (global 2))
  (export "main" (func 1))
  (func $use (;0;) (type 0) (param i32 i32) (result i32)
    (local i32)
    (local i64 i64)
    (local i32 i32 i32 i32 i32)
    global.get $__stack_pointer
    i32.const 32
    i32.sub
    local.tee 2
    global.set $__stack_pointer
    block
      local.get 0
      i64.extend_i32_s
      local.set 3
      local.get 1
      i64.extend_i32_s
      local.tee 4
      i64.const 12
      i64.ge_u
      if
        i32.const 1000
        local.set 5
        br 1
      else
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
                                local.get 4
                                i32.wrap_i64
                                br_table 11 10 9 8 7 6 5 4 3 2 1 0 0
                              end
                              i32.const 35
                              local.set 5
                              br 12
                            end
                            i32.const 32
                            local.set 5
                            br 11
                          end
                          i32.const 29
                          local.set 5
                          br 10
                        end
                        i32.const 26
                        local.set 5
                        br 9
                      end
                      i32.const 23
                      local.set 5
                      br 8
                    end
                    i32.const 20
                    local.set 5
                    br 7
                  end
                  i32.const 17
                  local.set 5
                  br 6
                end
                i32.const 14
                local.set 5
                br 5
              end
              i32.const 11
              local.set 5
              br 4
            end
            i32.const 8
            local.set 5
            br 3
          end
          i32.const 5
          local.set 5
          br 2
        end
        i32.const 2
        local.set 5
        br 1
      end
    end
    block
      local.get 2
      local.set 9
      local.get 2
      i64.const 858993459300
      i64.store offset=16 align=8
      local.get 2
      i32.const 8
      i32.add
      local.tee 6
      local.get 2
      i32.const 16
      i32.add
      i32.const 8
      memory.copy
      local.get 3
      i64.const 12
      i64.ge_u
      if
        local.get 2
        i64.const -1
        i64.store offset=8 align=8
        local.get 9
        local.tee 7
        local.get 6
        i32.const 8
        memory.copy
        br 1
      else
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
                                  i32.wrap_i64
                                  br_table 11 10 9 8 7 6 5 4 3 2 1 0 0
                                end
                                local.get 2
                                local.get 2
                                i32.load offset=8 align=4
                                i32.const 78
                                i32.add
                                i32.store offset=8 align=4
                                br 11
                              end
                              local.get 2
                              local.get 2
                              i32.load offset=8 align=4
                              i32.const 71
                              i32.add
                              i32.store offset=8 align=4
                              br 10
                            end
                            local.get 2
                            local.get 2
                            i32.load offset=8 align=4
                            i32.const 64
                            i32.add
                            i32.store offset=8 align=4
                            br 9
                          end
                          local.get 2
                          local.get 2
                          i32.load offset=8 align=4
                          i32.const 57
                          i32.add
                          i32.store offset=8 align=4
                          br 8
                        end
                        local.get 2
                        local.get 2
                        i32.load offset=8 align=4
                        i32.const 50
                        i32.add
                        i32.store offset=8 align=4
                        br 7
                      end
                      local.get 2
                      local.get 2
                      i32.load offset=8 align=4
                      i32.const 43
                      i32.add
                      i32.store offset=8 align=4
                      br 6
                    end
                    local.get 2
                    local.get 2
                    i32.load offset=8 align=4
                    i32.const 36
                    i32.add
                    i32.store offset=8 align=4
                    br 5
                  end
                  local.get 2
                  local.get 2
                  i32.load offset=8 align=4
                  i32.const 29
                  i32.add
                  i32.store offset=8 align=4
                  br 4
                end
                local.get 2
                local.get 2
                i32.load offset=8 align=4
                i32.const 22
                i32.add
                i32.store offset=8 align=4
                br 3
              end
              local.get 2
              local.get 2
              i32.load offset=8 align=4
              i32.const 15
              i32.add
              i32.store offset=8 align=4
              br 2
            end
            local.get 2
            local.get 2
            i32.load offset=8 align=4
            i32.const 8
            i32.add
            i32.store offset=8 align=4
            br 1
          end
          local.get 2
          local.get 2
          i32.load offset=8 align=4
          i32.const 1
          i32.add
          i32.store offset=8 align=4
          br 0
        end
        local.get 2
        local.get 2
        i32.load offset=12 align=4
        local.get 3
        i32.wrap_i64
        i32.sub
        i32.store offset=12 align=4
        local.get 9
        local.tee 7
        local.get 6
        i32.const 8
        memory.copy
        br 1
      end
    end
    block
      local.get 2
      i32.load align=4
      local.set 7
      local.get 2
      i32.load offset=4 align=4
      local.set 8
      local.get 3
      i32.wrap_i64
      i32.const 1
      i32.add
      i64.extend_i32_s
      local.set 4
      local.get 2
      local.get 7
      i32.store offset=24 align=4
      local.get 2
      local.get 8
      i32.store offset=28 align=4
      local.get 6
      local.get 2
      i32.const 24
      i32.add
      i32.const 8
      memory.copy
      local.get 4
      i64.const 12
      i64.ge_u
      if
        local.get 2
        i64.const -1
        i64.store offset=8 align=8
        local.get 9
        local.get 6
        i32.const 8
        memory.copy
        br 1
      else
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
                                  local.get 4
                                  i32.wrap_i64
                                  br_table 11 10 9 8 7 6 5 4 3 2 1 0 0
                                end
                                local.get 2
                                local.get 2
                                i32.load offset=8 align=4
                                i32.const 78
                                i32.add
                                i32.store offset=8 align=4
                                br 11
                              end
                              local.get 2
                              local.get 2
                              i32.load offset=8 align=4
                              i32.const 71
                              i32.add
                              i32.store offset=8 align=4
                              br 10
                            end
                            local.get 2
                            local.get 2
                            i32.load offset=8 align=4
                            i32.const 64
                            i32.add
                            i32.store offset=8 align=4
                            br 9
                          end
                          local.get 2
                          local.get 2
                          i32.load offset=8 align=4
                          i32.const 57
                          i32.add
                          i32.store offset=8 align=4
                          br 8
                        end
                        local.get 2
                        local.get 2
                        i32.load offset=8 align=4
                        i32.const 50
                        i32.add
                        i32.store offset=8 align=4
                        br 7
                      end
                      local.get 2
                      local.get 2
                      i32.load offset=8 align=4
                      i32.const 43
                      i32.add
                      i32.store offset=8 align=4
                      br 6
                    end
                    local.get 2
                    local.get 2
                    i32.load offset=8 align=4
                    i32.const 36
                    i32.add
                    i32.store offset=8 align=4
                    br 5
                  end
                  local.get 2
                  local.get 2
                  i32.load offset=8 align=4
                  i32.const 29
                  i32.add
                  i32.store offset=8 align=4
                  br 4
                end
                local.get 2
                local.get 2
                i32.load offset=8 align=4
                i32.const 22
                i32.add
                i32.store offset=8 align=4
                br 3
              end
              local.get 2
              local.get 2
              i32.load offset=8 align=4
              i32.const 15
              i32.add
              i32.store offset=8 align=4
              br 2
            end
            local.get 2
            local.get 2
            i32.load offset=8 align=4
            i32.const 8
            i32.add
            i32.store offset=8 align=4
            br 1
          end
          local.get 2
          local.get 2
          i32.load offset=8 align=4
          i32.const 1
          i32.add
          i32.store offset=8 align=4
          br 0
        end
        local.get 2
        local.get 2
        i32.load offset=12 align=4
        local.get 4
        i32.wrap_i64
        i32.sub
        i32.store offset=12 align=4
        local.get 9
        local.get 2
        i32.const 8
        i32.add
        i32.const 8
        memory.copy
        br 1
      end
    end
    block
      block
        local.get 5
        local.get 7
        i32.const 1000
        i32.mul
        i32.add
        local.get 8
        i32.add
        local.get 2
        i32.load align=4
        i32.const 10
        i32.mul
        i32.add
        local.tee 5
        local.get 2
        i32.load offset=4 align=4
        i32.add
        local.set 5
        local.get 3
        i64.const 12
        i64.ge_u
        br_if 0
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
                                i32.wrap_i64
                                br_table 11 10 9 8 7 6 5 4 3 2 1 0 0
                              end
                              br 11
                            end
                            i32.const 110
                            local.set 6
                            br 11
                          end
                          i32.const 109
                          local.set 6
                          br 10
                        end
                        i32.const 108
                        local.set 6
                        br 9
                      end
                      i32.const 107
                      local.set 6
                      br 8
                    end
                    i32.const 106
                    local.set 6
                    br 7
                  end
                  i32.const 105
                  local.set 6
                  br 6
                end
                i32.const 104
                local.set 6
                br 5
              end
              i32.const 103
              local.set 6
              br 4
            end
            i32.const 102
            local.set 6
            br 3
          end
          i32.const 101
          local.set 6
          br 2
        end
        i32.const 100
        local.set 6
        br 1
      end
      i32.const -1
      local.set 6
      br 0
    end
    local.get 5
    local.get 6
    i32.add
    local.get 2
    i32.const 32
    i32.add
    global.set $__stack_pointer
    return
    unreachable
  )
  (func $main (;1;) (type 1) (result i32)
    (local i32 i32 i32 i32 i32 i32 i32 i32)
    i32.const -2
    local.set 0
    loop
      local.get 0
      i32.const 15
      i32.ge_s
      if
        i32.const 0
        return
      else
        i32.const -2
        local.set 1
        loop
          local.get 1
          i32.const 15
          i32.ge_s
          if
            local.get 0
            i32.const 1
            i32.add
            local.set 0
            br 3
          else
            block
              block
                local.get 0
                local.get 1
                call $use
                local.set 2
                local.get 1
                i32.const 0
                i32.lt_s
                br_if 0
                local.get 1
                i32.const 12
                i32.ge_s
                br_if 0
                local.get 1
                i32.const 3
                i32.mul
                i32.const 2
                i32.add
                local.set 3
                br 1
              end
              i32.const 1000
              local.set 3
              br 0
            end
            block
              block
                local.get 0
                i32.const 1
                i32.add
                local.set 4
                local.get 0
                i32.const 0
                i32.lt_s
                br_if 0
                local.get 0
                i32.const 12
                i32.ge_s
                br_if 0
                local.get 0
                i32.const 7
                i32.mul
                i32.const 100
                i32.add
                i32.const 1
                i32.add
                local.set 6
                i32.const 200
                local.get 0
                i32.sub
                local.set 5
                br 1
              end
              i32.const -1
              local.set 5
              i32.const -1
              local.set 6
              br 0
            end
            block
              block
                local.get 4
                i32.const 0
                i32.lt_s
                br_if 0
                local.get 4
                i32.const 12
                i32.ge_s
                br_if 0
                local.get 6
                local.get 4
                i32.const 7
                i32.mul
                i32.add
                i32.const 1
                i32.add
                local.set 7
                local.get 5
                local.get 4
                i32.sub
                local.set 4
                br 1
              end
              i32.const -1
              local.set 4
              i32.const -1
              local.set 7
              br 0
            end
            block
              block
                local.get 3
                local.get 6
                i32.const 1000
                i32.mul
                i32.add
                local.get 5
                i32.add
                local.get 7
                i32.const 10
                i32.mul
                i32.add
                local.get 4
                i32.add
                local.set 3
                local.get 0
                i32.const 0
                i32.lt_s
                br_if 0
                local.get 0
                i32.const 10
                i32.gt_s
                br_if 0
                local.get 0
                i32.const 100
                i32.add
                local.set 4
                br 1
              end
              i32.const -1
              local.set 4
              br 0
            end
            local.get 2
            local.get 3
            local.get 4
            i32.add
            i32.eq
            if
              local.get 1
              i32.const 1
              i32.add
              local.set 1
              br 2
            else
              i32.const 1
              return
            end
          end
        end
      end
    end
    unreachable
  )
  (data (;0;) (i32.const 1048576) "\00\00\00\00\00\00\00\00d\00\00\00\c8\00\00\00") ;; 16 bytes
)
