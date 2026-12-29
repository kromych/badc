/* Declarations with one asm label are one function. What the calls through one
 * of them agree about the parameters does not hold for the others, and the
 * definition stays though only another one is called. */
#if defined(__APPLE__)
#define LABEL(name) __asm__("_two_names_" #name)
#else
#define LABEL(name) __asm__("two_names_" #name)
#endif
#define OUT_OF_LINE __attribute__((noinline))

/* Every call of `twice` passes 3. */
static int twice(int x) LABEL(twice);
static OUT_OF_LINE int twice(int x) { return x * 2 + 1; }
extern int twice_too(int x) LABEL(twice);

/* Every call of `low` passes less than 16. */
static int low(unsigned x) LABEL(low);
static OUT_OF_LINE int low(unsigned x) { return x < 16 ? 1 : 2; }
extern int low_too(unsigned x) LABEL(low);

/* The address of an object that holds the value. */
static int first(const int *p) LABEL(first);
static OUT_OF_LINE int first(const int *p) { return *p + 1; }
extern int first_too(const int *p) LABEL(first);

/* No call of `lone`, one of `once`, which takes its body. */
static int lone(int x) LABEL(lone);
static int lone(int x) { return x + 5; }
extern int lone_too(int x) LABEL(lone);
static int once(int x) LABEL(once);
static int once(int x) { return x - 5; }
extern int once_too(int x) LABEL(once);

/* An initializer and an expression with the address of the other name. */
static int held(int x) LABEL(held);
static OUT_OF_LINE int held(int x) { return x * 3; }
extern int held_too(int x) LABEL(held);
static int (*const table[])(int) = { held_too };
static int taken(int x) LABEL(taken);
static OUT_OF_LINE int taken(int x) { return x * 5; }
extern int taken_too(int x) LABEL(taken);
static OUT_OF_LINE int through(int (*f)(int), int x) { return f(x); }

/* A declaration in a block, and one of an object. */
static int inner(int x) LABEL(inner);
static OUT_OF_LINE int inner(int x) { return x * 7; }
static int in_block(int x)
{
    extern int inner_too(int x) LABEL(inner);
    return inner_too(x);
}
static int code(int x) LABEL(code);
static OUT_OF_LINE int code(int x) { return x * 9; }
extern char code_too[] LABEL(code);

/* A weak reference, and an alias. */
static int soft(int x) LABEL(soft);
static OUT_OF_LINE int soft(int x) { return x * 11; }
#ifdef __ELF__
extern int soft_too(int x) LABEL(soft) __attribute__((weak));
int soft_alias(int x) __attribute__((alias("two_names_soft")));
#else
extern int soft_too(int x) LABEL(soft);
#define soft_alias soft_too
#endif

int main(void)
{
    volatile int four = 4;
    int six = 6;
    if (twice(3) + twice(3) != 14 || twice_too(four) != 9)
        return 1;
    if (low(3) + low(four & 7) != 2 || low_too(four * 10) != 2)
        return 2;
    if (first(&six) != 7 || first_too((int[]){ four }) != 5)
        return 3;
    if (lone_too(four) != 9 || once(four) != -1 || once_too(9) != 4)
        return 4;
    if (held(2) != 6 || table[four - 4](four) != 12)
        return 5;
    if (taken(2) != 10 || through(taken_too, four) != 20)
        return 6;
    if (inner(2) != 14 || in_block(four) != 28)
        return 7;
    if (code(2) != 18 || ((int (*)(int))(void *)code_too)(four) != 36)
        return 8;
    if (soft(2) != 22 || !soft_too || soft_too(four) != 44 || soft_alias(four + 1) != 55)
        return 9;
    return 0;
}
