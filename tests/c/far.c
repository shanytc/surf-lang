// Addresses far from any variable, as far as an instruction can say and farther, and back.
#include <stdio.h>
#include <limits.h>
static char global[16];
static long long far(char *p) { return (p + INT_MAX) - p; }
static int before(char *a, char *b) { return a < b; }
int main(void) {
    char local[16]; int i[8]; local[0] = 1; global[0] = 2; i[1] = 7;
    char *a = local + 0x7fffffff, *b = global + 0x7fffffff, *c = local - 0x7fffffff, *d = global - 0x70000000;
    int *e = i + 0x1fffffff;
    printf("%d %d %d %d %d\n", before(local, a), before(global, b), before(c, local), before(d, global), e > i);
    printf("%d %d %d\n", *(a - 0x7fffffff), b[-0x7fffffffLL], *(c + 0x7fffffff));
    printf("%lld %d\n", far(local), *(e - 0x1ffffffe));
    return 0;
}
