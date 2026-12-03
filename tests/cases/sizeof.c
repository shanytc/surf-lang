#include <stdio.h>
#include <stdlib.h>

int main(void) {
    printf("%d %d\n", (int)sizeof(int), (int)sizeof(double));
    int *a = malloc(3 * sizeof(int));
    a[2] = 7;
    printf("%d\n", a[2]);
    free(a);
    return 0;
}
