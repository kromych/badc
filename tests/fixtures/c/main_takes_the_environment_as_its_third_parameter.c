// C17 J.5.1: `main` may take a third parameter, the environment vector,
// whose entries are the `name=value` strings `getenv` reads. An entry
// whose name starts with `=` (Windows keeps one per drive) is not a name
// `getenv` looks up.

#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv, char **envp) {
    (void)argc;
    (void)argv;
    if (!envp || !envp[0])
        return 1;
    for (char **e = envp; *e; e++) {
        const char *eq = strchr(*e + 1, '=');
        if (!eq)
            return 2;
        if (**e == '=')
            continue;
        char name[256];
        size_t n = (size_t)(eq - *e);
        if (n >= sizeof name)
            continue;
        memcpy(name, *e, n);
        name[n] = 0;
        const char *v = getenv(name);
        if (!v || strcmp(v, eq + 1) != 0)
            return 3;
    }
    return 0;
}
