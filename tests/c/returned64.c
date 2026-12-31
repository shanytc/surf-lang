// Numbers of 64 bits known as the program is built: given back, given to functions of the program's and of C's.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static long long five(int x) { if (x) return 5; return -1; }
static unsigned long long big(void) { return 64; }
static size_t least(size_t a, size_t b) { return a < b ? a : b; }
int main(void) {
    char *p = calloc(3, 40), *q = malloc(16);
    long long (*f)(int) = five;
    p = realloc(p, 4096);
    memset(p + 100, 'a', 200); p[300] = 0;
    strncpy(q, p + 100, 15); q[15] = 0;
    printf("%lld %lld %llu %zu %s %zu %lld\n", five(1), five(0), big(), least(3000000000u, 70), q, strlen(p + 100), f(3));
    printf("%d %d %.3s\n", memcmp(p, p + 40, 40), strncmp(q, "aaab", 3), "abcdef");
    free(p); free(q);
    return (int)big() - 64;
}
