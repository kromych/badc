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
    (local i64 i64 i64)
    (local i32 i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64)
    local.get 0
    i64.extend_i32_u
    local.set 3
    local.get 1
    i64.extend_i32_u
    local.set 4
    local.get 2
    i64.extend_i32_u
    local.set 5
    i32.const 1
    local.set 6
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
                                                local.get 6
                                                i32.const 1
                                                i32.sub
                                                br_table 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 0
                                              end
                                              unreachable
                                            end
                                            local.get 5
                                            i64.extend32_s
                                            local.set 15
                                            local.get 15
                                            i64.const 7
                                            i64.add
                                            local.set 16
                                            local.get 16
                                            i64.extend32_s
                                            local.set 17
                                            local.get 17
                                            i64.const 61
                                            i64.shr_u
                                            local.set 18
                                            local.get 17
                                            local.get 18
                                            i64.add
                                            local.set 19
                                            local.get 19
                                            i64.const 3
                                            i64.shr_s
                                            local.set 20
                                            local.get 15
                                            i64.const 61
                                            i64.shr_u
                                            local.set 21
                                            local.get 15
                                            local.get 21
                                            i64.add
                                            local.set 22
                                            local.get 22
                                            i64.const 7
                                            i64.and
                                            local.set 23
                                            local.get 23
                                            local.get 21
                                            i64.sub
                                            local.set 24
                                            local.get 24
                                            i64.const 8
                                            i64.lt_u
                                            i64.extend_i32_u
                                            local.set 25
                                            local.get 25
                                            i64.eqz
                                            if
                                              i32.const 20
                                              local.set 6
                                              br 20
                                            else
                                              i32.const 2
                                              local.set 6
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
                                                          local.get 24
                                                          i32.wrap_i64
                                                          br_table 0 1 2 3 4 5 6 7 7
                                                        end
                                                        i32.const 10
                                                        local.set 6
                                                        br 25
                                                      end
                                                      i32.const 9
                                                      local.set 6
                                                      br 24
                                                    end
                                                    i32.const 8
                                                    local.set 6
                                                    br 23
                                                  end
                                                  i32.const 7
                                                  local.set 6
                                                  br 22
                                                end
                                                i32.const 6
                                                local.set 6
                                                br 21
                                              end
                                              i32.const 5
                                              local.set 6
                                              br 20
                                            end
                                            i32.const 4
                                            local.set 6
                                            br 19
                                          end
                                          i32.const 3
                                          local.set 6
                                          br 18
                                        end
                                        local.get 20
                                        local.set 26
                                        i32.const 12
                                        local.set 6
                                        br 17
                                      end
                                      local.get 20
                                      local.set 32
                                      i32.const 13
                                      local.set 6
                                      br 16
                                    end
                                    local.get 20
                                    local.set 38
                                    i32.const 14
                                    local.set 6
                                    br 15
                                  end
                                  local.get 20
                                  local.set 44
                                  i32.const 15
                                  local.set 6
                                  br 14
                                end
                                local.get 20
                                local.set 50
                                i32.const 16
                                local.set 6
                                br 13
                              end
                              local.get 20
                              local.set 56
                              i32.const 17
                              local.set 6
                              br 12
                            end
                            local.get 20
                            local.set 62
                            i32.const 18
                            local.set 6
                            br 11
                          end
                          local.get 20
                          local.set 70
                          i32.const 11
                          local.set 6
                          br 10
                        end
                        local.get 3
                        i64.const 4294967295
                        i64.and
                        local.set 71
                        local.get 71
                        i64.const 1
                        i64.add
                        local.set 72
                        local.get 72
                        local.set 3
                        local.get 4
                        i64.const 4294967295
                        i64.and
                        local.set 73
                        local.get 73
                        i64.const 1
                        i64.add
                        local.set 74
                        local.get 74
                        local.set 4
                        local.get 73
                        i32.wrap_i64
                        i64.load8_s align=1
                        local.set 75
                        local.get 71
                        i32.wrap_i64
                        local.get 75
                        i64.store8 align=1
                        local.get 70
                        local.set 26
                        i32.const 12
                        local.set 6
                        br 9
                      end
                      local.get 3
                      i64.const 4294967295
                      i64.and
                      local.set 27
                      local.get 27
                      i64.const 1
                      i64.add
                      local.set 28
                      local.get 28
                      local.set 3
                      local.get 4
                      i64.const 4294967295
                      i64.and
                      local.set 29
                      local.get 29
                      i64.const 1
                      i64.add
                      local.set 30
                      local.get 30
                      local.set 4
                      local.get 29
                      i32.wrap_i64
                      i64.load8_s align=1
                      local.set 31
                      local.get 27
                      i32.wrap_i64
                      local.get 31
                      i64.store8 align=1
                      local.get 26
                      local.set 32
                      i32.const 13
                      local.set 6
                      br 8
                    end
                    local.get 3
                    i64.const 4294967295
                    i64.and
                    local.set 33
                    local.get 33
                    i64.const 1
                    i64.add
                    local.set 34
                    local.get 34
                    local.set 3
                    local.get 4
                    i64.const 4294967295
                    i64.and
                    local.set 35
                    local.get 35
                    i64.const 1
                    i64.add
                    local.set 36
                    local.get 36
                    local.set 4
                    local.get 35
                    i32.wrap_i64
                    i64.load8_s align=1
                    local.set 37
                    local.get 33
                    i32.wrap_i64
                    local.get 37
                    i64.store8 align=1
                    local.get 32
                    local.set 38
                    i32.const 14
                    local.set 6
                    br 7
                  end
                  local.get 3
                  i64.const 4294967295
                  i64.and
                  local.set 39
                  local.get 39
                  i64.const 1
                  i64.add
                  local.set 40
                  local.get 40
                  local.set 3
                  local.get 4
                  i64.const 4294967295
                  i64.and
                  local.set 41
                  local.get 41
                  i64.const 1
                  i64.add
                  local.set 42
                  local.get 42
                  local.set 4
                  local.get 41
                  i32.wrap_i64
                  i64.load8_s align=1
                  local.set 43
                  local.get 39
                  i32.wrap_i64
                  local.get 43
                  i64.store8 align=1
                  local.get 38
                  local.set 44
                  i32.const 15
                  local.set 6
                  br 6
                end
                local.get 3
                i64.const 4294967295
                i64.and
                local.set 45
                local.get 45
                i64.const 1
                i64.add
                local.set 46
                local.get 46
                local.set 3
                local.get 4
                i64.const 4294967295
                i64.and
                local.set 47
                local.get 47
                i64.const 1
                i64.add
                local.set 48
                local.get 48
                local.set 4
                local.get 47
                i32.wrap_i64
                i64.load8_s align=1
                local.set 49
                local.get 45
                i32.wrap_i64
                local.get 49
                i64.store8 align=1
                local.get 44
                local.set 50
                i32.const 16
                local.set 6
                br 5
              end
              local.get 3
              i64.const 4294967295
              i64.and
              local.set 51
              local.get 51
              i64.const 1
              i64.add
              local.set 52
              local.get 52
              local.set 3
              local.get 4
              i64.const 4294967295
              i64.and
              local.set 53
              local.get 53
              i64.const 1
              i64.add
              local.set 54
              local.get 54
              local.set 4
              local.get 53
              i32.wrap_i64
              i64.load8_s align=1
              local.set 55
              local.get 51
              i32.wrap_i64
              local.get 55
              i64.store8 align=1
              local.get 50
              local.set 56
              i32.const 17
              local.set 6
              br 4
            end
            local.get 3
            i64.const 4294967295
            i64.and
            local.set 57
            local.get 57
            i64.const 1
            i64.add
            local.set 58
            local.get 58
            local.set 3
            local.get 4
            i64.const 4294967295
            i64.and
            local.set 59
            local.get 59
            i64.const 1
            i64.add
            local.set 60
            local.get 60
            local.set 4
            local.get 59
            i32.wrap_i64
            i64.load8_s align=1
            local.set 61
            local.get 57
            i32.wrap_i64
            local.get 61
            i64.store8 align=1
            local.get 56
            local.set 62
            i32.const 18
            local.set 6
            br 3
          end
          local.get 3
          i64.const 4294967295
          i64.and
          local.set 63
          local.get 63
          i64.const 1
          i64.add
          local.set 64
          local.get 64
          local.set 3
          local.get 4
          i64.const 4294967295
          i64.and
          local.set 65
          local.get 65
          i64.const 1
          i64.add
          local.set 66
          local.get 66
          local.set 4
          local.get 65
          i32.wrap_i64
          i64.load8_s align=1
          local.set 67
          local.get 63
          i32.wrap_i64
          local.get 67
          i64.store8 align=1
          local.get 62
          i64.const -1
          i64.add
          local.set 68
          local.get 68
          i32.wrap_i64
          i32.const 0
          i32.gt_s
          i64.extend_i32_u
          local.set 69
          local.get 69
          i64.const 0
          i64.ne
          if
            i32.const 19
            local.set 6
            br 3
          else
            i32.const 20
            local.set 6
            br 3
          end
        end
        local.get 68
        local.set 70
        i32.const 11
        local.set 6
        br 1
      end
      i32.const 0
      return
    end
    unreachable
  )
  (func $main (;1;) (type 1) (result i32)
    (local i32 i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64)
    global.get $__stack_pointer
    i32.const 80
    i32.sub
    local.tee 0
    global.set $__stack_pointer
    i64.const 0
    local.set 9
    loop
      local.get 9
      i32.wrap_i64
      i32.const 39
      i32.lt_s
      i64.extend_i32_u
      local.set 10
      local.get 10
      i64.eqz
      if
        local.get 0
        i32.const 40
        i32.add
        i64.extend_i32_u
        local.set 16
        local.get 0
        i64.extend_i32_u
        local.set 17
        local.get 16
        i32.wrap_i64
        local.get 17
        i32.wrap_i64
        i32.const 39
        call $send
        i64.extend_i32_u
        drop
        i64.const 0
        local.set 18
        loop
          local.get 18
          i32.wrap_i64
          i32.const 39
          i32.lt_s
          i64.extend_i32_u
          local.set 19
          local.get 19
          i64.eqz
          if
            i32.const 0
            local.get 0
            i32.const 80
            i32.add
            global.set $__stack_pointer
            return
          else
            local.get 16
            local.get 18
            i64.add
            local.set 21
            local.get 21
            i32.wrap_i64
            i64.load8_s align=1
            local.set 22
            local.get 17
            local.get 18
            i64.add
            local.set 23
            local.get 23
            i32.wrap_i64
            i64.load8_s align=1
            local.set 24
            local.get 22
            i32.wrap_i64
            local.get 24
            i32.wrap_i64
            i32.ne
            i64.extend_i32_u
            local.set 25
            local.get 25
            i64.eqz
            if
              local.get 18
              i64.const 1
              i64.add
              local.set 20
              local.get 20
              local.set 18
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
        i64.extend_i32_u
        local.set 11
        local.get 11
        local.get 9
        i64.add
        local.set 12
        local.get 12
        i32.wrap_i64
        local.get 9
        i64.store8 align=1
        local.get 0
        i32.const 40
        i32.add
        i64.extend_i32_u
        local.set 13
        local.get 13
        local.get 9
        i64.add
        local.set 14
        local.get 14
        i32.wrap_i64
        i64.const 0
        i64.store8 align=1
        local.get 9
        i64.const 1
        i64.add
        local.set 15
        local.get 15
        local.set 9
        br 1
      end
    end
    unreachable
  )
  (data (;0;) (i32.const 1048576) "\00") ;; 1 bytes
)
