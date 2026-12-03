#include <stdio.h>
#include <stdlib.h>

int main(void) {
    int *a = malloc(2 * sizeof(int)), **pa, *b;
    a[0] = 11;
    a[1] = 22;
    pa = &a;
    b = *pa;
    printf("%d %d\n", b[0], b[1]);
    free(a);
    return 0;
}
