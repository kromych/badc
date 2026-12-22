/* A program that defines index and exp10 itself and calls the library's
** rindex and exp10f, which are defined beside them where the C library
** lacks them: its own definitions answer its calls. */

char *rindex(const char *, int);
float exp10f(float);
int printf(const char *, ...);

char *index(const char *s, int c) {
    (void)c;
    return (char *)s + 2;
}

double exp10(double x) {
    return x;
}

int main(void) {
    volatile double two = 2;
    printf("%s %s %g %g\n", index("a/b/c", '/'), rindex("a/b/c", '/'), exp10(two),
           (double)exp10f(2));
    return 0;
}
