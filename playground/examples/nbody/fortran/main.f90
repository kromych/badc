! N-body: Sun and four outer planets integrated with symplectic Euler (dt = 0.01).
program nbody
    implicit none
    integer, parameter :: STEPS = 20000
    integer, parameter :: NBODIES = 5
    real(8), parameter :: PI = 3.141592653589793d0
    real(8), parameter :: SOLAR_MASS = 4.0d0 * PI * PI
    real(8), parameter :: DAYS_PER_YEAR = 365.24d0

    type :: body
        real(8) :: x, y, z
        real(8) :: vx, vy, vz
        real(8) :: mass
    end type body

    type(body) :: bodies(NBODIES)
    integer :: s

    bodies(1) = body(0.0d0, 0.0d0, 0.0d0, 0.0d0, 0.0d0, 0.0d0, SOLAR_MASS)
    bodies(2) = body(4.84143144246472090d0, -1.16032004402742839d0, -1.03622044471123109d-1, &
                     1.66007664274403694d-3 * DAYS_PER_YEAR, &
                     7.69901118419740425d-3 * DAYS_PER_YEAR, &
                    -6.90460016972063023d-5 * DAYS_PER_YEAR, &
                     9.54791938424326609d-4 * SOLAR_MASS)
    bodies(3) = body(8.34336671824457987d0, 4.12479856412430479d0, -4.03523417114321381d-1, &
                    -2.76742510726862411d-3 * DAYS_PER_YEAR, &
                     4.99852801234917238d-3 * DAYS_PER_YEAR, &
                     2.30417297573763929d-5 * DAYS_PER_YEAR, &
                     2.85885980666130812d-4 * SOLAR_MASS)
    bodies(4) = body(1.28943695621391310d1, -1.51111514016986312d1, -2.23307578892655734d-1, &
                     2.96460137564761618d-3 * DAYS_PER_YEAR, &
                     2.37847173959480950d-3 * DAYS_PER_YEAR, &
                    -2.96589568540237556d-5 * DAYS_PER_YEAR, &
                     4.36624404335156298d-5 * SOLAR_MASS)
    bodies(5) = body(1.53796971148509165d1, -2.59193146099879641d1, 1.79258772950371181d-1, &
                     2.68067772490389322d-3 * DAYS_PER_YEAR, &
                     1.62824170038242295d-3 * DAYS_PER_YEAR, &
                    -9.51592254519715870d-5 * DAYS_PER_YEAR, &
                     5.15138902046611451d-5 * SOLAR_MASS)

    call offset_momentum()
    print '(A,F12.9)', 'energy before: ', energy()
    do s = 1, STEPS
        call advance(0.01d0)
    end do
    print '(A,I0,A,F12.9)', 'energy after ', STEPS, ' steps: ', energy()
contains
    subroutine offset_momentum()
        real(8) :: px, py, pz
        integer :: i
        px = 0.0d0
        py = 0.0d0
        pz = 0.0d0
        do i = 1, NBODIES
            px = px + bodies(i)%vx * bodies(i)%mass
            py = py + bodies(i)%vy * bodies(i)%mass
            pz = pz + bodies(i)%vz * bodies(i)%mass
        end do
        bodies(1)%vx = -px / SOLAR_MASS
        bodies(1)%vy = -py / SOLAR_MASS
        bodies(1)%vz = -pz / SOLAR_MASS
    end subroutine offset_momentum

    real(8) function energy() result(e)
        integer :: i, j
        real(8) :: dx, dy, dz
        e = 0.0d0
        do i = 1, NBODIES
            e = e + 0.5d0 * bodies(i)%mass * ( &
                bodies(i)%vx * bodies(i)%vx + &
                bodies(i)%vy * bodies(i)%vy + &
                bodies(i)%vz * bodies(i)%vz)
            do j = i + 1, NBODIES
                dx = bodies(i)%x - bodies(j)%x
                dy = bodies(i)%y - bodies(j)%y
                dz = bodies(i)%z - bodies(j)%z
                e = e - bodies(i)%mass * bodies(j)%mass / sqrt(dx*dx + dy*dy + dz*dz)
            end do
        end do
    end function energy

    subroutine advance(dt)
        real(8), intent(in) :: dt
        integer :: i, j
        real(8) :: dx, dy, dz, d2, mag, mi, mj
        do i = 1, NBODIES
            do j = i + 1, NBODIES
                dx = bodies(i)%x - bodies(j)%x
                dy = bodies(i)%y - bodies(j)%y
                dz = bodies(i)%z - bodies(j)%z
                d2 = dx*dx + dy*dy + dz*dz
                mag = dt / (d2 * sqrt(d2))
                mi = bodies(i)%mass * mag
                mj = bodies(j)%mass * mag
                bodies(i)%vx = bodies(i)%vx - dx * mj
                bodies(i)%vy = bodies(i)%vy - dy * mj
                bodies(i)%vz = bodies(i)%vz - dz * mj
                bodies(j)%vx = bodies(j)%vx + dx * mi
                bodies(j)%vy = bodies(j)%vy + dy * mi
                bodies(j)%vz = bodies(j)%vz + dz * mi
            end do
        end do
        do i = 1, NBODIES
            bodies(i)%x = bodies(i)%x + dt * bodies(i)%vx
            bodies(i)%y = bodies(i)%y + dt * bodies(i)%vy
            bodies(i)%z = bodies(i)%z + dt * bodies(i)%vz
        end do
    end subroutine advance
end program nbody
