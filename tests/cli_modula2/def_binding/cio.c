#include <stdio.h>

extern int cbumped;

void say(const char *s) { puts(s); }

int bump(void) { return cbumped += 40; }
