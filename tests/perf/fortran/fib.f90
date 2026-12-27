function bench(n) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: n
  real(c_double) :: bench
  bench = dble(fib(n))
contains
  recursive function fib(i) result(f)
    integer, intent(in) :: i
    integer(c_int64_t) :: f
    if (i < 2) then
      f = i
    else
      f = fib(i-1) + fib(i-2)
    end if
  end function
end function
