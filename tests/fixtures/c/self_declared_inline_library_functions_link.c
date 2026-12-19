// C17 7.1.4p2: a program may declare a library function itself, when the
// declaration names no type a header defines, instead of including its
// header. The bundled headers define these inline; the link takes their
// external definitions from the C library's sources.
long labs(long);
long long llabs(long long);
double copysign(double, double);
double fdim(double, double);
double scalbn(double, int);
double fma(double, double, double);
float fmaf(float, float, float);
float fabsf(float);

int main(void) {
    if (labs(-3) != 3 || llabs(-4) != 4)
        return 1;
    if (copysign(2.0, -1.0) != -2.0 || fdim(5.0, 3.0) != 2.0)
        return 2;
    if (scalbn(1.5, 3) != 12.0)
        return 3;
    if (fma(2.0, 3.0, 1.0) != 7.0 || fmaf(2.0f, 3.0f, 1.0f) != 7.0f)
        return 4;
    if (fabsf(-2.5f) != 2.5f)
        return 5;
    return 0;
}
