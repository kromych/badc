// isnan as a function, as glibc and libSystem export it beside the macro.

#if defined(_WIN32) || defined(__wasi__)

int __c5_isnan(double x) {
    return __builtin_isnan(x);
}

extern __typeof__(__c5_isnan) isnan __attribute__((weak, alias("__c5_isnan")));

#endif
