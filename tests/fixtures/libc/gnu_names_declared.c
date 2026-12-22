/* A program that declares the GNU and BSD names itself, as one written
** against glibc or libSystem may, and includes no header (C17 7.1.4p2). */

double exp10(double);
float exp10f(float);
long double exp10l(long double);
char *index(const char *, int);
char *rindex(const char *, int);
int isnan(double);
int printf(const char *, ...);

int main(void) {
    const char *s = "a/b/c";
    volatile double zero = 0, three = 3;
    printf("%g %g %g %s %s %d %d\n", exp10(three), (double)exp10f(2), (double)exp10l(-2),
           index(s, '/'), rindex(s, '/'), isnan(zero / zero) != 0, isnan(three));
    return 0;
}
