#include <stdio.h>
#include <stdlib.h>

int main(void) {
    int *a = malloc(6 * sizeof(int)), i = 0;
    while (i < 6) {
        a[i] = i * 10;
        i += 1;
    }
    int j = 1, *q;
    q = a + (j + 2);
    printf("%d %d\n", *q, *(q - 1));
    q = a + j * 2 + 1;
    printf("%d\n", *q);
    int *r = q - (j + 1);
    printf("%d\n", *r);
    free(a);
    return 0;
}
