/* Functions called through tables, by their addresses in the program's data, that change a variable the loop around the call reads. */
#include <stdio.h>

static int count = 1;
static int over = 0;
static long long total = 0;

static void inc(void) { count++; total += count; }
static void twice(void) { count *= 2; if (count > 1000) over = 1; }

typedef struct { const char *name; void (*run)(void); } Op;

static void (*const table[])(void) = { inc, twice };
static Op ops[] = { { "inc", inc }, { "twice", twice } };
static const Op *const both[] = { &ops[0], &ops[1] };

__attribute__((noinline)) static int by_table(int n, int k) {
    int s = 0;
    for (int i = 0; i < n; i++) { s += count; table[(i + k) & 1](); }
    return s;
}

__attribute__((noinline)) static int by_struct(int n, const Op *o) {
    int s = 0;
    for (int i = 0; i < n; i++) { s += count; o->run(); }
    return s;
}

/* (a flag one of them sets: waited for) */
__attribute__((noinline)) static int until(const Op *o) {
    int n = 0;
    while (!over) {
        o->run();
        if (++n > 100000) return -1;
    }
    return n;
}

__attribute__((noinline)) static long long summed(int n, const Op *const *o) {
    long long s = 0;
    for (int i = 0; i < n; i++) { s += total; (*o[i & 1]).run(); s ^= total; }
    return s;
}

int main(int argc, char **argv) {
    int a = by_table(6, argc);
    printf("%d %d\n", a, count);
    a = by_struct(5, &ops[argc & 1]);
    printf("%d %d\n", a, count);
    count = 1;
    a = until(&ops[argc & 1]);
    printf("%d %d %s\n", a, count, ops[argc & 1].name);
    count = 3;
    long long b = summed(9, both);
    printf("%lld %lld %d\n", b, total, count);
    return 0;
}
