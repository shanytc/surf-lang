#include <stdio.h>
#include <stdlib.h>

int main(void) {
    /* Sulfur targets 32-bit x86, so `string` (a pointer) is 4 bytes even though this
       reference build may be 64-bit */
    printf("%d %d %d\n", (int)sizeof(int), (int)sizeof(double), 4);
    int *a = malloc(3 * sizeof(int));
    a[2] = 7;
    printf("%d\n", a[2]);
    free(a);
    return 0;
}
