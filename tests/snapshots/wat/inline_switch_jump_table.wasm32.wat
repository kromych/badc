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
    (local i64 i64)
    (local i32 i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64)
    global.get $__stack_pointer
    i32.const 32
    i32.sub
    local.tee 4
    global.set $__stack_pointer
    local.get 0
    i64.extend_i32_u
    local.set 2
    local.get 1
    i64.extend_i32_u
    local.set 3
    block
      local.get 3
      i64.extend32_s
      local.set 13
      local.get 13
      i64.const 12
      i64.lt_u
      i64.extend_i32_u
      local.set 14
      local.get 14
      i64.eqz
      if
        i64.const 1000
        local.set 15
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
                                local.get 13
                                i32.wrap_i64
                                br_table 11 10 9 8 7 6 5 4 3 2 1 0 0
                              end
                              i64.const 35
                              local.set 15
                              br 12
                            end
                            i64.const 32
                            local.set 15
                            br 11
                          end
                          i64.const 29
                          local.set 15
                          br 10
                        end
                        i64.const 26
                        local.set 15
                        br 9
                      end
                      i64.const 23
                      local.set 15
                      br 8
                    end
                    i64.const 20
                    local.set 15
                    br 7
                  end
                  i64.const 17
                  local.set 15
                  br 6
                end
                i64.const 14
                local.set 15
                br 5
              end
              i64.const 11
              local.set 15
              br 4
            end
            i64.const 8
            local.set 15
            br 3
          end
          i64.const 5
          local.set 15
          br 2
        end
        i64.const 2
        local.set 15
        br 1
      end
    end
    block
      local.get 4
      i64.extend_i32_u
      local.set 16
      local.get 2
      i64.extend32_s
      local.set 17
      local.get 4
      i32.const 16
      i32.add
      i64.extend_i32_u
      local.set 18
      local.get 4
      i64.const 858993459300
      i64.store offset=16 align=8
      local.get 4
      i32.const 8
      i32.add
      i64.extend_i32_u
      local.set 19
      local.get 18
      i64.const 4294967295
      i64.and
      local.set 20
      local.get 19
      i32.wrap_i64
      local.get 20
      i32.wrap_i64
      i32.const 8
      memory.copy
      local.get 17
      i64.const 12
      i64.lt_u
      i64.extend_i32_u
      local.set 21
      local.get 21
      i64.eqz
      if
        local.get 4
        i64.const -1
        i64.store offset=8 align=8
        local.get 16
        i64.const 4294967295
        i64.and
        local.set 49
        local.get 49
        i32.wrap_i64
        local.get 19
        i32.wrap_i64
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
                                  local.get 17
                                  i32.wrap_i64
                                  br_table 11 10 9 8 7 6 5 4 3 2 1 0 0
                                end
                                local.get 4
                                i64.load32_s offset=8 align=4
                                local.set 47
                                local.get 47
                                i64.const 78
                                i64.add
                                local.set 48
                                local.get 4
                                local.get 48
                                i64.store32 offset=8 align=4
                                br 11
                              end
                              local.get 4
                              i64.load32_s offset=8 align=4
                              local.set 45
                              local.get 45
                              i64.const 71
                              i64.add
                              local.set 46
                              local.get 4
                              local.get 46
                              i64.store32 offset=8 align=4
                              br 10
                            end
                            local.get 4
                            i64.load32_s offset=8 align=4
                            local.set 43
                            local.get 43
                            i64.const 64
                            i64.add
                            local.set 44
                            local.get 4
                            local.get 44
                            i64.store32 offset=8 align=4
                            br 9
                          end
                          local.get 4
                          i64.load32_s offset=8 align=4
                          local.set 41
                          local.get 41
                          i64.const 57
                          i64.add
                          local.set 42
                          local.get 4
                          local.get 42
                          i64.store32 offset=8 align=4
                          br 8
                        end
                        local.get 4
                        i64.load32_s offset=8 align=4
                        local.set 39
                        local.get 39
                        i64.const 50
                        i64.add
                        local.set 40
                        local.get 4
                        local.get 40
                        i64.store32 offset=8 align=4
                        br 7
                      end
                      local.get 4
                      i64.load32_s offset=8 align=4
                      local.set 37
                      local.get 37
                      i64.const 43
                      i64.add
                      local.set 38
                      local.get 4
                      local.get 38
                      i64.store32 offset=8 align=4
                      br 6
                    end
                    local.get 4
                    i64.load32_s offset=8 align=4
                    local.set 35
                    local.get 35
                    i64.const 36
                    i64.add
                    local.set 36
                    local.get 4
                    local.get 36
                    i64.store32 offset=8 align=4
                    br 5
                  end
                  local.get 4
                  i64.load32_s offset=8 align=4
                  local.set 33
                  local.get 33
                  i64.const 29
                  i64.add
                  local.set 34
                  local.get 4
                  local.get 34
                  i64.store32 offset=8 align=4
                  br 4
                end
                local.get 4
                i64.load32_s offset=8 align=4
                local.set 31
                local.get 31
                i64.const 22
                i64.add
                local.set 32
                local.get 4
                local.get 32
                i64.store32 offset=8 align=4
                br 3
              end
              local.get 4
              i64.load32_s offset=8 align=4
              local.set 29
              local.get 29
              i64.const 15
              i64.add
              local.set 30
              local.get 4
              local.get 30
              i64.store32 offset=8 align=4
              br 2
            end
            local.get 4
            i64.load32_s offset=8 align=4
            local.set 27
            local.get 27
            i64.const 8
            i64.add
            local.set 28
            local.get 4
            local.get 28
            i64.store32 offset=8 align=4
            br 1
          end
          local.get 4
          i64.load32_s offset=8 align=4
          local.set 25
          local.get 25
          i64.const 1
          i64.add
          local.set 26
          local.get 4
          local.get 26
          i64.store32 offset=8 align=4
          br 0
        end
        local.get 4
        i64.load32_s offset=12 align=4
        local.set 22
        local.get 22
        local.get 17
        i64.sub
        local.set 23
        local.get 4
        local.get 23
        i64.store32 offset=12 align=4
        local.get 16
        i64.const 4294967295
        i64.and
        local.set 24
        local.get 24
        i32.wrap_i64
        local.get 19
        i32.wrap_i64
        i32.const 8
        memory.copy
        br 1
      end
    end
    block
      local.get 4
      i64.load32_u align=4
      local.set 50
      local.get 4
      i64.load32_u offset=4 align=4
      local.set 51
      local.get 2
      i64.extend32_s
      local.set 52
      local.get 52
      i64.const 1
      i64.add
      local.set 53
      local.get 53
      i64.extend32_s
      local.set 54
      local.get 4
      i32.const 24
      i32.add
      i64.extend_i32_u
      local.set 55
      local.get 4
      local.get 50
      i64.store32 offset=24 align=4
      local.get 4
      local.get 51
      i64.store32 offset=28 align=4
      local.get 55
      i64.const 4294967295
      i64.and
      local.set 56
      local.get 19
      i32.wrap_i64
      local.get 56
      i32.wrap_i64
      i32.const 8
      memory.copy
      local.get 54
      i64.const 12
      i64.lt_u
      i64.extend_i32_u
      local.set 57
      local.get 57
      i64.eqz
      if
        local.get 4
        i64.const -1
        i64.store offset=8 align=8
        local.get 16
        i64.const 4294967295
        i64.and
        local.set 86
        local.get 86
        i32.wrap_i64
        local.get 19
        i32.wrap_i64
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
                                  local.get 54
                                  i32.wrap_i64
                                  br_table 11 10 9 8 7 6 5 4 3 2 1 0 0
                                end
                                local.get 4
                                i64.load32_s offset=8 align=4
                                local.set 84
                                local.get 84
                                i64.const 78
                                i64.add
                                local.set 85
                                local.get 4
                                local.get 85
                                i64.store32 offset=8 align=4
                                br 11
                              end
                              local.get 4
                              i64.load32_s offset=8 align=4
                              local.set 82
                              local.get 82
                              i64.const 71
                              i64.add
                              local.set 83
                              local.get 4
                              local.get 83
                              i64.store32 offset=8 align=4
                              br 10
                            end
                            local.get 4
                            i64.load32_s offset=8 align=4
                            local.set 80
                            local.get 80
                            i64.const 64
                            i64.add
                            local.set 81
                            local.get 4
                            local.get 81
                            i64.store32 offset=8 align=4
                            br 9
                          end
                          local.get 4
                          i64.load32_s offset=8 align=4
                          local.set 78
                          local.get 78
                          i64.const 57
                          i64.add
                          local.set 79
                          local.get 4
                          local.get 79
                          i64.store32 offset=8 align=4
                          br 8
                        end
                        local.get 4
                        i64.load32_s offset=8 align=4
                        local.set 76
                        local.get 76
                        i64.const 50
                        i64.add
                        local.set 77
                        local.get 4
                        local.get 77
                        i64.store32 offset=8 align=4
                        br 7
                      end
                      local.get 4
                      i64.load32_s offset=8 align=4
                      local.set 74
                      local.get 74
                      i64.const 43
                      i64.add
                      local.set 75
                      local.get 4
                      local.get 75
                      i64.store32 offset=8 align=4
                      br 6
                    end
                    local.get 4
                    i64.load32_s offset=8 align=4
                    local.set 72
                    local.get 72
                    i64.const 36
                    i64.add
                    local.set 73
                    local.get 4
                    local.get 73
                    i64.store32 offset=8 align=4
                    br 5
                  end
                  local.get 4
                  i64.load32_s offset=8 align=4
                  local.set 70
                  local.get 70
                  i64.const 29
                  i64.add
                  local.set 71
                  local.get 4
                  local.get 71
                  i64.store32 offset=8 align=4
                  br 4
                end
                local.get 4
                i64.load32_s offset=8 align=4
                local.set 68
                local.get 68
                i64.const 22
                i64.add
                local.set 69
                local.get 4
                local.get 69
                i64.store32 offset=8 align=4
                br 3
              end
              local.get 4
              i64.load32_s offset=8 align=4
              local.set 66
              local.get 66
              i64.const 15
              i64.add
              local.set 67
              local.get 4
              local.get 67
              i64.store32 offset=8 align=4
              br 2
            end
            local.get 4
            i64.load32_s offset=8 align=4
            local.set 64
            local.get 64
            i64.const 8
            i64.add
            local.set 65
            local.get 4
            local.get 65
            i64.store32 offset=8 align=4
            br 1
          end
          local.get 4
          i64.load32_s offset=8 align=4
          local.set 62
          local.get 62
          i64.const 1
          i64.add
          local.set 63
          local.get 4
          local.get 63
          i64.store32 offset=8 align=4
          br 0
        end
        local.get 4
        i32.const 8
        i32.add
        i64.extend_i32_u
        local.set 58
        local.get 4
        i64.load32_s offset=12 align=4
        local.set 59
        local.get 59
        local.get 54
        i64.sub
        local.set 60
        local.get 4
        local.get 60
        i64.store32 offset=12 align=4
        local.get 16
        i64.const 4294967295
        i64.and
        local.set 61
        local.get 61
        i32.wrap_i64
        local.get 58
        i32.wrap_i64
        i32.const 8
        memory.copy
        br 1
      end
    end
    block
      block
        local.get 4
        i64.load32_u align=4
        local.set 87
        local.get 4
        i64.load32_u offset=4 align=4
        local.set 88
        local.get 50
        i64.const 1000
        i64.mul
        local.set 89
        local.get 15
        local.get 89
        i64.add
        local.set 90
        local.get 90
        local.get 51
        i64.add
        local.set 91
        local.get 87
        i64.const 10
        i64.mul
        local.set 92
        local.get 91
        local.get 92
        i64.add
        local.set 93
        local.get 93
        local.get 88
        i64.add
        local.set 94
        local.get 2
        i64.extend32_s
        local.set 95
        local.get 95
        i64.const 12
        i64.lt_u
        i64.extend_i32_u
        local.set 96
        local.get 96
        i64.eqz
        if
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
                                  local.get 95
                                  i32.wrap_i64
                                  br_table 11 10 9 8 7 6 5 4 3 2 1 0 0
                                end
                                br 12
                              end
                              i64.const 110
                              local.set 97
                              br 12
                            end
                            i64.const 109
                            local.set 97
                            br 11
                          end
                          i64.const 108
                          local.set 97
                          br 10
                        end
                        i64.const 107
                        local.set 97
                        br 9
                      end
                      i64.const 106
                      local.set 97
                      br 8
                    end
                    i64.const 105
                    local.set 97
                    br 7
                  end
                  i64.const 104
                  local.set 97
                  br 6
                end
                i64.const 103
                local.set 97
                br 5
              end
              i64.const 102
              local.set 97
              br 4
            end
            i64.const 101
            local.set 97
            br 3
          end
          i64.const 100
          local.set 97
          br 2
        end
      end
      i64.const -1
      local.set 97
      br 0
    end
    local.get 94
    local.get 97
    i64.add
    local.set 98
    local.get 98
    i32.wrap_i64
    local.get 4
    i32.const 32
    i32.add
    global.set $__stack_pointer
    return
    unreachable
  )
  (func $main (;1;) (type 1) (result i32)
    (local i32 i32 i32)
    (local i64 i64 i64)
    (local f32)
    (local f64)
    (local i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64)
    i64.const -2
    local.set 8
    loop
      local.get 8
      i32.wrap_i64
      i32.const 15
      i32.lt_s
      i64.extend_i32_u
      local.set 9
      local.get 9
      i64.eqz
      if
        i32.const 0
        return
      else
        i64.const -2
        local.set 11
        loop
          local.get 11
          i32.wrap_i64
          i32.const 15
          i32.lt_s
          i64.extend_i32_u
          local.set 12
          local.get 12
          i64.eqz
          if
            local.get 8
            i64.const 1
            i64.add
            local.set 10
            local.get 10
            local.set 8
            br 3
          else
            block
              block
                local.get 8
                i32.wrap_i64
                local.get 11
                i32.wrap_i64
                call $use
                i64.extend_i32_u
                local.set 14
                local.get 11
                i32.wrap_i64
                i32.const 0
                i32.ge_s
                i64.extend_i32_u
                local.set 15
                local.get 15
                i64.eqz
                if
                  br 1
                else
                  local.get 11
                  i32.wrap_i64
                  i32.const 12
                  i32.lt_s
                  i64.extend_i32_u
                  local.set 16
                  local.get 16
                  i64.eqz
                  if
                    br 2
                  else
                    local.get 11
                    i64.const 3
                    i64.mul
                    local.set 17
                    local.get 17
                    i64.const 2
                    i64.add
                    local.set 18
                    local.get 18
                    local.set 19
                    br 3
                  end
                end
              end
              i64.const 1000
              local.set 19
              br 0
            end
            block
              block
                local.get 8
                i64.const 1
                i64.add
                local.set 20
                local.get 8
                i32.wrap_i64
                i32.const 0
                i32.ge_s
                i64.extend_i32_u
                local.set 21
                local.get 21
                i64.eqz
                if
                  br 1
                else
                  local.get 8
                  i32.wrap_i64
                  i32.const 12
                  i32.lt_s
                  i64.extend_i32_u
                  local.set 22
                  local.get 22
                  i64.eqz
                  if
                    br 2
                  else
                    local.get 8
                    i64.const 7
                    i64.mul
                    local.set 23
                    local.get 23
                    i64.const 100
                    i64.add
                    local.set 24
                    local.get 24
                    i64.const 1
                    i64.add
                    local.set 25
                    i64.const 200
                    local.get 8
                    i64.sub
                    local.set 26
                    local.get 26
                    local.set 27
                    local.get 25
                    local.set 28
                    br 3
                  end
                end
              end
              i64.const -1
              local.set 27
              i64.const -1
              local.set 28
              br 0
            end
            block
              block
                local.get 20
                i32.wrap_i64
                i32.const 0
                i32.ge_s
                i64.extend_i32_u
                local.set 29
                local.get 29
                i64.eqz
                if
                  br 1
                else
                  local.get 20
                  i32.wrap_i64
                  i32.const 12
                  i32.lt_s
                  i64.extend_i32_u
                  local.set 30
                  local.get 30
                  i64.eqz
                  if
                    br 2
                  else
                    local.get 20
                    i64.const 7
                    i64.mul
                    local.set 31
                    local.get 28
                    local.get 31
                    i64.add
                    local.set 32
                    local.get 32
                    i64.const 1
                    i64.add
                    local.set 33
                    local.get 27
                    local.get 20
                    i64.sub
                    local.set 34
                    local.get 34
                    local.set 35
                    local.get 33
                    local.set 36
                    br 3
                  end
                end
              end
              i64.const -1
              local.set 35
              i64.const -1
              local.set 36
              br 0
            end
            block
              block
                local.get 28
                i64.const 1000
                i64.mul
                local.set 37
                local.get 19
                local.get 37
                i64.add
                local.set 38
                local.get 38
                local.get 27
                i64.add
                local.set 39
                local.get 36
                i64.const 10
                i64.mul
                local.set 40
                local.get 39
                local.get 40
                i64.add
                local.set 41
                local.get 41
                local.get 35
                i64.add
                local.set 42
                local.get 8
                i32.wrap_i64
                i32.const 0
                i32.ge_s
                i64.extend_i32_u
                local.set 43
                local.get 43
                i64.eqz
                if
                  br 1
                else
                  local.get 8
                  i32.wrap_i64
                  i32.const 10
                  i32.le_s
                  i64.extend_i32_u
                  local.set 44
                  local.get 44
                  i64.eqz
                  if
                    br 2
                  else
                    local.get 8
                    i64.const 100
                    i64.add
                    local.set 45
                    local.get 45
                    local.set 46
                    br 3
                  end
                end
              end
              i64.const -1
              local.set 46
              br 0
            end
            local.get 42
            local.get 46
            i64.add
            local.set 47
            local.get 14
            i32.wrap_i64
            local.get 47
            i32.wrap_i64
            i32.ne
            i64.extend_i32_u
            local.set 48
            local.get 48
            i64.eqz
            if
              local.get 11
              i64.const 1
              i64.add
              local.set 13
              local.get 13
              local.set 11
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
