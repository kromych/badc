function bench(reps) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: reps
  real(c_double) :: bench
  integer, parameter :: fast = 1, strict_align = 2, trace = 4, slow_crc = 8, tag_a = 16, tag_b = 32
  integer(c_int64_t), parameter :: mask32 = 4294967295_8
  type filter_config
    integer :: poly, mix_rounds, tag_mask, lane_shift, threshold
  end type
  type(filter_config), parameter :: cfg = filter_config(int(z'EDB88320'),16,int(z'00FF00FF'),5,int(z'10000000'))
  integer, save :: stream(32768)
  integer :: i, r, seed
  integer(c_int64_t) :: total_hash, total_hits, ha, hb, hash

  seed = int(z'13579BDF')
  do i = 1, size(stream)
    seed = ieor(seed,ishft(seed,13))
    seed = ieor(seed,ishft(seed,-17))
    seed = ieor(seed,ishft(seed,5))
    stream(i) = seed
  end do
  total_hash = int(z'CBF29CE484222325',8)
  total_hits = 0
  do r = 1, reps
    hash = process_stream(stream, size(stream), cfg, fast+strict_align+tag_a, 4, total_hash, ha)
    total_hash = process_stream(stream, size(stream), cfg, fast+strict_align+tag_b, 8, hash, hb)
    total_hits = total_hits + ha + hb
  end do
  bench = dble(iand(total_hash,mask32)) + dble(total_hits)
  if (total_hash /= int(z'EB87C314C51D8025',8) .or. total_hits /= 24252000) bench = -1
contains
  integer function derive_mix_key(config) result(acc)
    type(filter_config), intent(in) :: config
    integer :: r, b
    acc = ieor(int(z'811C9DC5'),config%tag_mask)
    do r = 1, config%mix_rounds
      acc = ieor(acc, r*int(z'9E3779B1'))
      do b = 1, 8
        acc = ieor(ishft(acc,-1),iand(config%poly,-iand(acc,1)))
      end do
    end do
  end function

  integer function derive_class_mask(config) result(m)
    type(filter_config), intent(in) :: config
    integer :: i, s
    m = config%tag_mask
    s = config%lane_shift
    do i = 1, 4
      m = ieor(m,ior(ishft(m,s),ishft(m,s-32)))
      m = m + int(z'10203040')
    end do
  end function

  integer function slow_crc_word(word, poly) result(x)
    integer, intent(in) :: word, poly
    integer :: b
    x = word
    do b = 1, 32
      x = ieor(ishft(x,-1),iand(poly,-iand(x,1)))
    end do
  end function

  function process_stream(words, len, config, flags, stride, init_hash, hits) result(h)
    integer, intent(in) :: words(0:*), len, flags, stride
    type(filter_config), intent(in) :: config
    integer(c_int64_t), intent(in) :: init_hash
    integer(c_int64_t), intent(out) :: hits
    integer(c_int64_t) :: h
    integer :: mix_key, class_mask, shift, threshold, i, w0, w1, w2, w3, lane, a, b

    hits = 0
    h = 0
    if (stride == 0 .or. iand(stride,3) /= 0) return
    mix_key = derive_mix_key(config)
    class_mask = derive_class_mask(config)
    shift = config%lane_shift
    threshold = config%threshold
    h = init_hash
    do i = 0, len-4, stride
      w0 = words(i)
      w1 = words(i+1)
      w2 = words(i+2)
      w3 = words(i+3)
      if (iand(flags,trace) /= 0) h = ieor(h,i*int(z'9E3779B97F4A7C15',8))
      if (iand(stride,3) /= 0) w0 = ieor(w0,w3)
      if (iand(flags,slow_crc) /= 0 .or. iand(flags,fast) == 0) then
        lane = ieor(slow_crc_word(ieor(w0,w1),config%poly),slow_crc_word(ieor(w2,w3),config%poly))
      else
        a = ieor(w0,mix_key) + ishft(w1,-shift)
        b = ieor(w2+mix_key,ishft(w3,shift))
        lane = ieor(a,b)*int(z'27D4EB2D')
      end if
      if (iand(flags,tag_a) /= 0) then
        lane = ieor(lane,class_mask)
      else
        lane = lane + class_mask
      end if
      if (iand(int(iand(lane,class_mask),8),mask32) > threshold) hits = hits + 1
      h = ieor(h,iand(int(lane,8),mask32))*int(z'100000001B3',8)
    end do
  end function
end function
